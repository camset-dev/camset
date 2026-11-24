"""Acceptance tests for auto-clearing stale mode-switch records on standalone single-runner refusals.

The feature: when refuse_switched would refuse a run because a kept switch record says the camera was left in another
mode, before refusing, try to auto-clear by opening the link, downloading a fresh settings file, inferring its mode,
and checking forget_refused. If the record is stale (forget_refused returns None), rename it with a "forgotten" block
and proceed. If not stale, or if any read/parse/inference fails, refuse as before.

Safety invariants encoded:
1. Clearing requires positive fresh evidence: a settings file freshly downloaded in this session, whose inferred mode
   passes forget_refused. Never on record age, --mode argument, or old/stored files alone.
2. Fail closed: any read/parse/inference failure, missing camera data, unreadable/empty record, or forget_refused
   refusal/exception → record stays, refusal wording unchanged.
3. Clearing sends NOTHING to the camera: rename only, no upload, no key press, no restore side effect.
4. A switch that may still be in effect refuses exactly as today (forget_refused's refusal cases are the boundary).
5. The forgotten record keeps the same audit-trail shape chain.py writes.
"""
import json
import sys
from pathlib import Path
from types import SimpleNamespace

import pytest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "kit"))
sys.path.insert(0, str(ROOT / "kit" / "provers"))

import runner
from conftest import TEST_CAMERA

SAMPLE = ROOT / "editor" / "definitions" / "ILCE-1M2_fw4.00.DAT"
LIVE_MODE_KEY = "global:0x13bf"       # the ILCE-1M2's live_mode record
LIVE_MODE_VALUE_OFFSET = 19770        # where that record's value byte sits (record offset 19762 + 8)


def a_scan(root: Path, name: str, when: float, mode: str = None) -> Path:
    """A made-up page scan folder."""
    import os
    d = root / name
    d.mkdir(parents=True, exist_ok=True)
    (d / "scan_rekeyed.json").write_text("[]", encoding="utf-8")
    (d / "model.json").write_text("[]", encoding="utf-8")
    if mode:
        runner.record_mode(d, mode)
    os.utime(d / "scan_rekeyed.json", (when, when))
    return d


def a_switch(root: Path, run: str, record: dict) -> Path:
    """A kept switch record in a run folder."""
    d = root / run
    d.mkdir(parents=True, exist_ok=True)
    p = d / runner.SWITCH_KEPT
    runner.write_json(p, record)
    return p


def crafted_dat(mode_code: int) -> bytes:
    """The ILCE-1M2 sample with its live_mode record (global:0x13bf) set to mode_code, re-sealed so the
    file's checksums hold again — a camera would never hand out an unsealed file, and the probe validates."""
    from camkit import camset

    block = camset.pick(SAMPLE.read_bytes())
    data = bytearray(SAMPLE.read_bytes())
    data[LIVE_MODE_VALUE_OFFSET] = mode_code
    return block.sealed(bytes(data))


class RecordingLink:
    """A fake link that records every command it receives, as fake_camlink.py logs to FAKE_CAMLINK_LOG.
    download returns a path to a crafted .DAT file; every other command is logged but does nothing.
    screen_kind: the kind the screen reads as (for D2's screen-safety tests). None = unreadable/failed."""

    def __init__(self, run, download_bytes: bytes, fail_open: bool = False, fail_download: bool = False,
                 screen_kind: str | None = "shooting"):
        self.run = run
        self.download_bytes = download_bytes
        self.fail_open = fail_open
        self.fail_download = fail_download
        self.screen_kind = screen_kind
        self.commands: list[tuple] = []
        self.closed = False
        self._download_dir: Path | None = None

    def __enter__(self):
        if self.fail_open:
            raise RuntimeError("camera off or busy")
        return self

    def __exit__(self, *exc):
        self.closed = True
        return False

    def download(self, tag):
        self.commands.append(("download", tag))
        if self.fail_download:
            raise RuntimeError("download failed")
        if self._download_dir is None:
            import tempfile
            self._download_dir = Path(tempfile.mkdtemp(prefix="camset_test_download_"))
        p = self._download_dir / f"00001_{tag}.DAT"
        p.write_bytes(self.download_bytes)
        return p

    def upload(self, *a, **k):
        self.commands.append(("upload", a, k))

    def press(self, *a, **k):
        self.commands.append(("press", a, k))

    def set_property(self, *a, **k):
        self.commands.append(("set_property", a, k))

    def importlut(self, *a, **k):
        self.commands.append(("importlut", a, k))

    def release(self, *a, **k):
        self.commands.append(("release", a, k))

    def in_playback(self):
        """The camera's word on Playback: True when screen_kind is 'playback', False otherwise, None when unreadable."""
        self.commands.append(("in_playback",))
        if self.screen_kind is None:
            return None
        return self.screen_kind == "playback"

    def read_screen(self):
        """Read the screen's kind. Returns screen_kind (None = unreadable/failed)."""
        self.commands.append(("read_screen",))
        return self.screen_kind


@pytest.fixture
def camera_data(tmp_path, monkeypatch):
    """A tmp camera data folder for ILCE-1M2_fw4.00 with a camera file carrying live_mode.
    Follows test_coverage.py's camera fixture pattern (L86-130): monkeypatches definitions.DIR and DATA.
    Uses ILCE-1M2_fw4.00 because the crafted DAT files are modified ILCE-1M2 samples."""
    from camkit import definitions
    cam = "ILCE-1M2_fw4.00"
    ddir = tmp_path / "definitions"
    ddir.mkdir()
    doc = {"$schema": definitions.SCHEMA_REF, "definition_format": 2, "model": "ILCE-1M2",
           "firmware": "4.00", "tabs": ["Shooting"],
           "layouts": [{"signature": "0" * 16, "model": "ILCE-1M2", "firmware": "4.00"}],
           "settings": [], "menu": [],
           "camera": {"model": "ILCE-1M2", "section_counts": [1], "tab_colors": {}}}
    (ddir / f"{cam}.json").write_text(json.dumps(doc), encoding="utf-8")
    data = tmp_path / "data" / cam
    data.mkdir(parents=True)
    (data / f"camera_{cam}.json").write_text(json.dumps({
        "model": "ILCE-1M2",
        "firmware": "4.00",
        "section_counts": [1],
        "live_mode": {"key": LIVE_MODE_KEY, "modes": {"0": "Stills", "1": "Movie", "2": "S&Q"}}
    }), encoding="utf-8")
    monkeypatch.setattr(definitions, "DIR", ddir)
    monkeypatch.setattr(definitions, "DATA", tmp_path / "data")
    return SimpleNamespace(cam=cam, data=data, ddir=ddir)


class TestStaleSwitchAutoClear:
    """Auto-clearing stale mode-switch records on standalone single-runner refusals."""

    def test_stale_record_plus_fresh_download_proving_another_mode_clears_and_proceeds(
        self, own_runs, monkeypatch, camera_data
    ):
        """Invariant 1: A stale record (switch left camera in Movie) + a fresh download proving Stills → record
        renamed with forgotten block, run proceeds (no refusal). The REAL try_clear_stale_switches is called through
        refuse_switched; only the link is faked."""
        root = own_runs / TEST_CAMERA
        a_scan(root, "kit2_page_scan", 1_000, mode="Stills")
        kept = a_switch(root, "kit2_pass2", {
            "start": "/x/dat/00160_before.DAT",
            "to": "Movie",
            "title": "Program Auto",
            "scan_mode": "Movie",
            "from": "Stills",
            "t": "2026-11-09 07:09:58",
        })
        assert runner.switch_waiting() == [(root / "kit2_pass2", "Movie")]

        link = RecordingLink(root, crafted_dat(0))  # mode code 0 = Stills
        monkeypatch.setattr(runner, "Link", lambda run: link)

        result = runner.refuse_switched("Stills")

        assert result is None or result is True
        assert not kept.exists()
        forgotten = list((root / "kit2_pass2").glob("mode_switch.forgotten-*.json"))
        assert len(forgotten) == 1
        note = json.loads(forgotten[0].read_text(encoding="utf-8"))
        assert note["to"] == "Movie"
        assert note["forgotten"]["shows"] == "Stills"
        assert note["forgotten"]["t"]
        assert link.closed

    def test_switch_still_in_effect_refuses_unchanged(self, own_runs, monkeypatch, camera_data):
        """Invariant 4: A fresh download proving the switch is still in effect (download shows Movie, switch left in
        Movie) → refusal unchanged, record kept."""
        root = own_runs / TEST_CAMERA
        a_scan(root, "kit2_page_scan", 1_000, mode="Stills")
        kept = a_switch(root, "kit2_pass2", {
            "start": "/x/dat/00160_before.DAT",
            "to": "Movie",
            "scan_mode": "Movie",
            "from": "Stills",
        })

        link = RecordingLink(root, crafted_dat(1))  # mode code 1 = Movie
        monkeypatch.setattr(runner, "Link", lambda run: link)

        with pytest.raises(SystemExit) as e:
            runner.refuse_switched("Stills")

        said = str(e.value)
        assert "A mode switch is waiting" in said
        assert "left the camera in Movie mode" in said or "the screen shows Movie" in said
        assert kept.exists()
        assert link.closed

    def test_unreadable_record_kept(self, own_runs, monkeypatch, camera_data):
        """Invariant 2: An unreadable record (not valid JSON) → kept, refusal unchanged."""
        root = own_runs / TEST_CAMERA
        a_scan(root, "kit2_page_scan", 1_000, mode="Stills")
        kept = root / "kit2_pass2" / runner.SWITCH_KEPT
        (root / "kit2_pass2").mkdir(parents=True, exist_ok=True)
        kept.write_text("{not valid json", encoding="utf-8")

        link = RecordingLink(root, crafted_dat(0))
        monkeypatch.setattr(runner, "Link", lambda run: link)

        with pytest.raises(SystemExit) as e:
            runner.refuse_switched("Stills")

        said = str(e.value)
        assert "empty or cannot be read" in said or "A mode switch is waiting" in said
        assert kept.exists()

    def test_empty_record_kept(self, own_runs, monkeypatch, camera_data):
        """Invariant 2: An empty record ({}) → kept, refusal unchanged."""
        root = own_runs / TEST_CAMERA
        a_scan(root, "kit2_page_scan", 1_000, mode="Stills")
        kept = a_switch(root, "kit2_pass2", {})

        link = RecordingLink(root, crafted_dat(0))
        monkeypatch.setattr(runner, "Link", lambda run: link)

        with pytest.raises(SystemExit) as e:
            runner.refuse_switched("Stills")

        said = str(e.value)
        assert "empty or cannot be read" in said or "A mode switch is waiting" in said
        assert kept.exists()

    def test_missing_camera_data_kept(self, own_runs, monkeypatch, tmp_path):
        """Invariant 2: Missing camera data file (no live_mode) → record kept, refusal unchanged."""
        from camkit import definitions
        monkeypatch.setattr(definitions, "DATA", tmp_path / "no_such_data")

        root = own_runs / TEST_CAMERA
        a_scan(root, "kit2_page_scan", 1_000, mode="Stills")
        kept = a_switch(root, "kit2_pass2", {
            "start": "/x/dat/00160_before.DAT",
            "to": "Movie",
            "scan_mode": "Movie",
        })

        link = RecordingLink(root, crafted_dat(0))
        monkeypatch.setattr(runner, "Link", lambda run: link)

        with pytest.raises(SystemExit) as e:
            runner.refuse_switched("Stills")

        said = str(e.value)
        assert "A mode switch is waiting" in said
        assert kept.exists()

    def test_link_open_fails_kept(self, own_runs, monkeypatch, camera_data):
        """Boundary (b): Link open raises (camera off/busy) → refusal unchanged, record kept."""
        root = own_runs / TEST_CAMERA
        a_scan(root, "kit2_page_scan", 1_000, mode="Stills")
        kept = a_switch(root, "kit2_pass2", {
            "start": "/x/dat/00160_before.DAT",
            "to": "Movie",
            "scan_mode": "Movie",
        })

        link = RecordingLink(root, crafted_dat(0), fail_open=True)
        monkeypatch.setattr(runner, "Link", lambda run: link)

        with pytest.raises(SystemExit) as e:
            runner.refuse_switched("Stills")

        said = str(e.value)
        assert "A mode switch is waiting" in said
        assert kept.exists()

    def test_download_fails_kept(self, own_runs, monkeypatch, camera_data):
        """Boundary (c): Download returns ok:false (raises) → kept."""
        root = own_runs / TEST_CAMERA
        a_scan(root, "kit2_page_scan", 1_000, mode="Stills")
        kept = a_switch(root, "kit2_pass2", {
            "start": "/x/dat/00160_before.DAT",
            "to": "Movie",
            "scan_mode": "Movie",
        })

        link = RecordingLink(root, crafted_dat(0), fail_download=True)
        monkeypatch.setattr(runner, "Link", lambda run: link)

        with pytest.raises(SystemExit) as e:
            runner.refuse_switched("Stills")

        said = str(e.value)
        assert "A mode switch is waiting" in said
        assert kept.exists()

    def test_clearing_performs_no_upload_or_press(self, own_runs, monkeypatch, camera_data):
        """Invariant 3: Clearing a stale record sends NOTHING to the camera: no upload, no key press, no restore side
        effect. The link's command log shows a download and nothing else."""
        root = own_runs / TEST_CAMERA
        a_scan(root, "kit2_page_scan", 1_000, mode="Stills")
        kept = a_switch(root, "kit2_pass2", {
            "start": "/x/dat/00160_before.DAT",
            "to": "Movie",
            "scan_mode": "Movie",
            "from": "Stills",
        })

        link = RecordingLink(root, crafted_dat(0))
        monkeypatch.setattr(runner, "Link", lambda run: link)

        result = runner.refuse_switched("Stills")

        assert result is None or result is True
        assert not kept.exists()
        assert ("download", "before") in link.commands or any(c[0] == "download" for c in link.commands)
        assert not any(c[0] == "upload" for c in link.commands), "clearing must not upload"
        assert not any(c[0] == "press" for c in link.commands), "clearing must not press"
        assert not any(c[0] == "set_property" for c in link.commands), "clearing must not set properties"
        assert not any(c[0] == "release" for c in link.commands), "clearing must not release"

    def test_two_records_one_stale_one_in_effect(self, own_runs, monkeypatch, camera_data):
        """Boundary (a): TWO waiting records, one provably stale and one still in effect → only the stale one renamed,
        refusal still fires naming the other."""
        root = own_runs / TEST_CAMERA
        a_scan(root, "kit2_page_scan", 1_000, mode="Stills")
        stale = a_switch(root, "kit2_pass1", {
            "start": "/x/dat/00160_before.DAT",
            "to": "S&Q",
            "scan_mode": "S&Q",
            "from": "Stills",
        })
        in_effect = a_switch(root, "kit2_pass2", {
            "start": "/x/dat/00161_before.DAT",
            "to": "Movie",
            "scan_mode": "Movie",
            "from": "Stills",
        })

        # Movie evidence: the S&Q record is provably stale (camera left S&Q), the Movie record still in effect.
        # Stills evidence would make BOTH stale (forget_refused passes for each), so no refusal could fire.
        link = RecordingLink(root, crafted_dat(1))  # Movie
        monkeypatch.setattr(runner, "Link", lambda run: link)

        with pytest.raises(SystemExit) as e:
            runner.refuse_switched("Stills")

        said = str(e.value)
        assert "A mode switch is waiting" in said
        assert not stale.exists()
        assert in_effect.exists()
        forgotten = list((root / "kit2_pass1").glob("mode_switch.forgotten-*.json"))
        assert len(forgotten) == 1

    def test_no_waiting_record_no_link_opens(self, own_runs, monkeypatch, camera_data):
        """Boundary (e): No waiting record → refuse_switched returns without opening any link."""
        root = own_runs / TEST_CAMERA
        a_scan(root, "kit2_page_scan", 1_000, mode="Stills")

        def fail_link(run):
            pytest.fail("the link opened when no switch waits")

        monkeypatch.setattr(runner, "Link", fail_link)

        result = runner.refuse_switched("Stills")
        assert result is None

    def test_chain_py_existing_behavior_positive_path(self, own_runs, monkeypatch, tmp_path):
        """Baseline: chain.py's clear_stale_switches with a real camera data folder and an end file whose mode left the
        switch → renamed. This is the reference behavior the new function must match."""
        sys.path.insert(0, str(ROOT / "kit" / "tools"))
        import chain
        from camkit import definitions

        # The sample file is ILCE-1M2_fw4.00, so chain.py will look for that camera's data
        cam = "ILCE-1M2_fw4.00"
        ddir = tmp_path / "definitions"
        ddir.mkdir()
        doc = {"$schema": definitions.SCHEMA_REF, "definition_format": 2, "model": "ILCE-1M2",
               "firmware": "4.00", "tabs": ["Shooting"],
               "layouts": [{"signature": "0" * 16, "model": "ILCE-1M2", "firmware": "4.00"}],
               "settings": [], "menu": [],
               "camera": {"model": "ILCE-1M2", "section_counts": [1], "tab_colors": {}}}
        (ddir / f"{cam}.json").write_text(json.dumps(doc), encoding="utf-8")
        data = tmp_path / "data" / cam
        data.mkdir(parents=True)
        (data / f"camera_{cam}.json").write_text(json.dumps({
            "model": "ILCE-1M2",
            "firmware": "4.00",
            "section_counts": [1],
            "live_mode": {"key": LIVE_MODE_KEY, "modes": {"0": "Stills", "1": "Movie"}}
        }), encoding="utf-8")
        monkeypatch.setattr(definitions, "DIR", ddir)
        monkeypatch.setattr(definitions, "DATA", tmp_path / "data")

        root = own_runs / TEST_CAMERA
        (root / "kit2_pass2").mkdir(parents=True, exist_ok=True)
        kept = root / "kit2_pass2" / runner.SWITCH_KEPT
        runner.write_json(kept, {
            "start": "/x/dat/00160_before.DAT",
            "to": "Movie",
            "scan_mode": "Movie",
            "from": "Stills",
        })

        end_file = tmp_path / "end_upload.DAT"
        end_file.write_bytes(crafted_dat(0))  # Stills mode

        # Pass empty set for before - we want clear_stale_switches to find the file we just created
        say = lambda msg: None

        cleared = chain.clear_stale_switches(root, set(), end_file, say)

        assert len(cleared) == 1
        assert not kept.exists()
        forgotten = json.loads(cleared[0].read_text(encoding="utf-8"))
        assert forgotten["to"] == "Movie"
        assert forgotten["forgotten"]["shows"] == "Stills"
        assert forgotten["forgotten"]["t"]
        assert "chain" in forgotten["forgotten"]["said"].lower()


class TestProbeEvidenceAndWording:
    """D1: The probe's run folder is kept under the real runs root (evidence preserved), and the refusal wording is
    honest about what happened."""

    def test_probe_run_folder_kept_with_events_and_download(self, own_runs, monkeypatch, camera_data):
        """D1(a): After a refusal with a working fake link, a probe run folder exists under the runs root holding an
        events log and the downloaded file. The probe's run is NOT tmp-rooted and deleted."""
        root = own_runs / TEST_CAMERA
        a_scan(root, "kit2_page_scan", 1_000, mode="Stills")
        a_switch(root, "kit2_pass2", {
            "start": "/x/dat/00160_before.DAT",
            "to": "Movie",
            "scan_mode": "Movie",
            "from": "Stills",
        })

        link = RecordingLink(root, crafted_dat(1))  # Movie — still in effect, so refusal fires
        monkeypatch.setattr(runner, "Link", lambda run: link)

        with pytest.raises(SystemExit):
            runner.refuse_switched("Stills")

        # The probe's run folder must exist under the runs root with evidence
        probe_dirs = [d for d in root.iterdir() if d.is_dir() and d.name.startswith("probe")]
        assert len(probe_dirs) >= 1, "a probe run folder must exist under the runs root"
        probe_dir = probe_dirs[0]
        # Events log must exist
        events = probe_dir / "events.jsonl"
        assert events.exists() or any(probe_dir.glob("events*")), \
            "the probe's run folder must hold an events log"
        # Downloaded file must exist
        dat_files = list((probe_dir / "dat").glob("*.DAT")) if (probe_dir / "dat").is_dir() else []
        assert len(dat_files) >= 1, "the probe's run folder must hold the downloaded file"

    def test_refusal_wording_after_contact_honest(self, own_runs, monkeypatch, camera_data):
        """D1(b): The SystemExit text after contact lacks 'Nothing was sent' and mentions the read-only download."""
        root = own_runs / TEST_CAMERA
        a_scan(root, "kit2_page_scan", 1_000, mode="Stills")
        a_switch(root, "kit2_pass2", {
            "start": "/x/dat/00160_before.DAT",
            "to": "Movie",
            "scan_mode": "Movie",
            "from": "Stills",
        })

        link = RecordingLink(root, crafted_dat(1))  # Movie — still in effect
        monkeypatch.setattr(runner, "Link", lambda run: link)

        with pytest.raises(SystemExit) as e:
            runner.refuse_switched("Stills")

        said = str(e.value)
        assert "A mode switch is waiting" in said
        # After contact, the wording must NOT claim "Nothing was sent to the camera"
        assert "Nothing was sent to the camera" not in said, \
            "after the probe opened the link and downloaded, the refusal must not claim nothing was sent"
        # The wording must mention the read-only download
        assert "download" in said.lower() or "read-only" in said.lower() or "probe" in said.lower(), \
            "the refusal must mention the read-only probe download"

    def test_link_open_fails_old_wording_unchanged(self, own_runs, monkeypatch, camera_data):
        """D1(c): With link-open failing, today's wording stands unchanged (includes 'Nothing was sent')."""
        root = own_runs / TEST_CAMERA
        a_scan(root, "kit2_page_scan", 1_000, mode="Stills")
        a_switch(root, "kit2_pass2", {
            "start": "/x/dat/00160_before.DAT",
            "to": "Movie",
            "scan_mode": "Movie",
        })

        link = RecordingLink(root, crafted_dat(0), fail_open=True)
        monkeypatch.setattr(runner, "Link", lambda run: link)

        with pytest.raises(SystemExit) as e:
            runner.refuse_switched("Stills")

        said = str(e.value)
        assert "A mode switch is waiting" in said
        # When the link never opened, the old wording stands
        assert "Nothing was sent to the camera" in said


class TestProbeScreenSafety:
    """D2: The probe reads the screen before downloading and only downloads on safe screens."""

    def test_playback_screen_no_download(self, own_runs, monkeypatch, camera_data):
        """D2: Playback screen → no download command at all, record kept, refusal stands."""
        root = own_runs / TEST_CAMERA
        a_scan(root, "kit2_page_scan", 1_000, mode="Stills")
        kept = a_switch(root, "kit2_pass2", {
            "start": "/x/dat/00160_before.DAT",
            "to": "Movie",
            "scan_mode": "Movie",
        })

        link = RecordingLink(root, crafted_dat(0), screen_kind="playback")
        monkeypatch.setattr(runner, "Link", lambda run: link)

        with pytest.raises(SystemExit) as e:
            runner.refuse_switched("Stills")

        said = str(e.value)
        assert "A mode switch is waiting" in said
        assert kept.exists()
        assert not any(c[0] == "download" for c in link.commands), \
            "no download command on a playback screen"

    def test_dialog_screen_no_download(self, own_runs, monkeypatch, camera_data):
        """D2: Dialog/question screen → no download, record kept, refusal stands."""
        root = own_runs / TEST_CAMERA
        a_scan(root, "kit2_page_scan", 1_000, mode="Stills")
        kept = a_switch(root, "kit2_pass2", {
            "start": "/x/dat/00160_before.DAT",
            "to": "Movie",
            "scan_mode": "Movie",
        })

        link = RecordingLink(root, crafted_dat(0), screen_kind="dialog")
        monkeypatch.setattr(runner, "Link", lambda run: link)

        with pytest.raises(SystemExit) as e:
            runner.refuse_switched("Stills")

        said = str(e.value)
        assert "A mode switch is waiting" in said
        assert kept.exists()
        assert not any(c[0] == "download" for c in link.commands), \
            "no download command on a dialog screen"

    def test_unreadable_screen_no_download(self, own_runs, monkeypatch, camera_data):
        """D2: Unreadable/failed screen read → no download, record kept, refusal stands."""
        root = own_runs / TEST_CAMERA
        a_scan(root, "kit2_page_scan", 1_000, mode="Stills")
        kept = a_switch(root, "kit2_pass2", {
            "start": "/x/dat/00160_before.DAT",
            "to": "Movie",
            "scan_mode": "Movie",
        })

        link = RecordingLink(root, crafted_dat(0), screen_kind=None)  # None = unreadable
        monkeypatch.setattr(runner, "Link", lambda run: link)

        with pytest.raises(SystemExit) as e:
            runner.refuse_switched("Stills")

        said = str(e.value)
        assert "A mode switch is waiting" in said
        assert kept.exists()
        assert not any(c[0] == "download" for c in link.commands), \
            "no download command on an unreadable screen"


class TestProbeSignalRestore:
    """D3: Link.close restores previous signal handlers when _RUNS becomes empty."""

    def test_signal_handlers_restored_after_close(self, tmp_path, monkeypatch):
        """D3: Use the REAL Link class with the fake camlink binary. Install a sentinel SIGINT handler before, open+close
        the link, assert signal.getsignal(signal.SIGINT) is the sentinel afterwards."""
        import signal
        from camkit import link as link_mod
        from camkit.runs import Run
        import fake_camlink

        # Install a sentinel handler
        sentinel = lambda s, f: None
        old_handler = signal.signal(signal.SIGINT, sentinel)
        try:
            run = Run("probe_signal_test", root=tmp_path)
            with link_mod.Link(run, ip="192.0.2.10", binary=fake_camlink.COMMAND, catch_signals=True):
                pass  # open and close

            # After close, the sentinel handler must be restored
            current = signal.getsignal(signal.SIGINT)
            assert current is sentinel, \
                "Link.close must restore the previous SIGINT handler when _RUNS becomes empty"
        finally:
            signal.signal(signal.SIGINT, old_handler)


class TestProbeStopRequested:
    """D4: StopRequested and KeyboardInterrupt propagate; other exceptions fail closed."""

    def test_stop_requested_propagates(self, own_runs, monkeypatch, camera_data):
        """D4: With a waiting record and a STOP file where camkit.runs checks it, refuse_switched raises StopRequested
        rather than SystemExit."""
        from camkit.link import StopRequested

        root = own_runs / TEST_CAMERA
        a_scan(root, "kit2_page_scan", 1_000, mode="Stills")
        a_switch(root, "kit2_pass2", {
            "start": "/x/dat/00160_before.DAT",
            "to": "Movie",
            "scan_mode": "Movie",
        })

        # Place a STOP file at the camera's runs root (visible to the probe's run)
        (root / "STOP").write_text("", encoding="utf-8")

        link = RecordingLink(root, crafted_dat(0))
        monkeypatch.setattr(runner, "Link", lambda run: link)

        with pytest.raises(StopRequested):
            runner.refuse_switched("Stills")

    def test_stop_arriving_after_link_open_propagates(self, own_runs, monkeypatch, camera_data):
        """A stop the owner asks for WHILE the probe's link is open (one Ctrl-C, decision 15) must propagate:
        the probe's reads do not pass link._guard's CHANGES stop check, so the probe itself re-checks its run's
        stop after the download. The stop request lives in the probe's run, which close() removes — without the
        re-check the outer run would proceed into a full scan the owner asked to stop."""
        from camkit.link import StopRequested

        root = own_runs / TEST_CAMERA
        a_scan(root, "kit2_page_scan", 1_000, mode="Stills")
        kept = a_switch(root, "kit2_pass2", {
            "start": "/x/dat/00160_before.DAT",
            "to": "Movie",
            "scan_mode": "Movie",
        })

        class StoppingLink(RecordingLink):
            def download(self, tag):
                p = super().download(tag)
                self.run.request_stop("the owner asked to stop mid-probe")
                return p

        link = StoppingLink(root, crafted_dat(0))

        def fake_link(run):
            link.run = run  # the stand-in carries the probe's Run, as the real Link(run) always does
            return link

        monkeypatch.setattr(runner, "Link", fake_link)

        with pytest.raises(StopRequested):
            runner.refuse_switched("Stills")
        assert kept.exists(), "a stopped probe clears nothing"
        assert link.closed


class TestProbeChecksumValidation:
    """D5: Inference uses Reader.mode(file) which validates; a file with valid layout but invalid checksum is rejected."""

    def test_checksum_invalid_download_kept(self, own_runs, monkeypatch, camera_data):
        """D5: A download with VALID layout but INVALID checksum (trailer_checksum) → record kept, refusal stands.
        The file is crafted so camset.parse(check=False) succeeds and returns the live_mode record with a mode
        DIFFERENT from where the switch left the camera, but camset.read (check=True) / Reader.mode rejects it.
        On current code (check=False inference) this test FAILS because the record gets cleared (the inferred mode
        differs from the switch's left mode, so forget_refused returns None); after the fix (Reader.mode inference)
        it passes because Reader.mode returns None and the implementation fails closed, keeping the record."""
        from camkit import camset

        root = own_runs / TEST_CAMERA
        a_scan(root, "kit2_page_scan", 1_000, mode="Stills")
        # Switch record says the camera was left in Movie
        kept = a_switch(root, "kit2_pass2", {
            "start": "/x/dat/00160_before.DAT",
            "to": "Movie",
            "scan_mode": "Movie",
            "from": "Stills",
        })

        # Craft a file with valid layout but invalid trailer_checksum:
        # The original sample has live_mode value 0 (Stills) with a valid checksum.
        # We modify a different record (0x0018 at offset 64) to invalidate the checksum while keeping
        # the live_mode record value at 0 (Stills). This way, check=False parse infers Stills (different
        # from the switch's left mode Movie), but check=True parse rejects the file.
        download_bytes = bytearray(SAMPLE.read_bytes())
        # Modify record 0x0018 at offset 64 (value byte at offset 64 + 8 = 72)
        download_bytes[72] = (download_bytes[72] + 1) % 256  # Change the value to invalidate checksum
        download_bytes = bytes(download_bytes)

        # Distinguishing-property assertions: verify the crafted input has the right properties
        block = camset.pick(SAMPLE.read_bytes())  # get block from original (valid) file

        # 1. check=False parse succeeds and returns the live_mode record with value 0 (Stills)
        cs_false = camset.parse(download_bytes, check=False, block=block)
        rec_false = cs_false.get(0, 0x13bf)
        assert rec_false is not None, "check=False parse must find the live_mode record"
        assert rec_false.value() == 0, "check=False parse must return live_mode value 0 (Stills)"

        # 2. check=True parse (camset.read / Reader.mode semantics) rejects it
        with pytest.raises(ValueError, match="checksum mismatch"):
            camset.parse(download_bytes, check=True, block=block)

        # 3. The trailer_checksum does not hold
        assert not block.trailer_checksum.holds(download_bytes), \
            "the crafted file must have an invalid trailer_checksum"

        # Behavioral assertion: with this file as the probe's download, the waiting record is KEPT
        # On current code (check=False inference), the inferred mode is Stills (value 0), which differs from
        # the switch's left mode (Movie), so forget_refused returns None and the record is cleared → test FAILS.
        # After the fix (Reader.mode inference), Reader.mode returns None (checksum invalid), so the implementation
        # fails closed and keeps the record → test PASSES.
        link = RecordingLink(root, download_bytes)
        monkeypatch.setattr(runner, "Link", lambda run: link)

        with pytest.raises(SystemExit) as e:
            runner.refuse_switched("Stills")

        said = str(e.value)
        assert "A mode switch is waiting" in said
        assert kept.exists(), \
            "a checksum-invalid download must not clear the record (Reader.mode must reject it and fail closed)"

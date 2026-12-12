"""The session helper every runner ends through (camkit/session.py, K-33, K-26): the end download and the restore, and
waiting for a screen with a limit and an ear for STOP. Against the stand-in camlink (fake_camlink.py) and stand-in
eyes; nothing talks to a camera.
"""
import sys
from pathlib import Path
from types import SimpleNamespace

import numpy as np
import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import ROOT, camset, session  # noqa: E402
from camkit.link import Link, LinkError, StopRequested  # noqa: E402
from camkit.runs import Run  # noqa: E402

FAKE = Path(__file__).resolve().parent / "fake_camlink.py"
# the stand-in, as fake_camlink.COMMAND starts it: -X utf8, which camkit needs on Windows
CAMLINK = [sys.executable, "-X", "utf8", str(FAKE)]
SAMPLE = ROOT / "editor" / "definitions" / "ILCE-1M2_fw4.00.DAT"


@pytest.fixture
def run(tmp_path, monkeypatch):
    monkeypatch.delenv("CAMSET_USB", raising=False)
    monkeypatch.setenv("FAKE_CAMLINK_LOG", str(tmp_path / "received.txt"))
    return Run("kit2_session", root=tmp_path / "runs" / "TEST-CAM_fw9.99")


def link(run):
    return Link(run, ip="192.0.2.10", binary=CAMLINK, catch_signals=False)


def sent(tmp_path) -> str:
    return (tmp_path / "received.txt").read_text(encoding="utf-8")


def test_nothing_changed_nothing_uploaded(run, tmp_path):
    with link(run) as lk:
        start = lk.download("before")
        ending = session.finish(lk, start)
    assert ending.after.name.endswith("_after.DAT") and ending.changes == [] and not ending.uploaded
    assert "upload" not in sent(tmp_path)
    assert session.check_restore(run, ending, start) == 0


def test_a_change_puts_the_start_file_back_and_the_restore_is_checked(run, tmp_path, monkeypatch):
    """The camera's end download differs (a stand-in file with one record changed, never sent anywhere): the start
    file, a download, is uploaded, and check_restore reconnects and counts what still differs."""
    cs = camset.read(SAMPLE)
    rec = cs.get(0, 0x0489)
    changed = tmp_path / "changed.DAT"
    changed.write_bytes(camset.with_values(cs, {(0, 0x0489): bytes([(rec.raw[0] + 1) % 4]) + rec.raw[1:]}))
    monkeypatch.setenv("FAKE_CAMLINK_AFTER", str(changed))
    with link(run) as lk:
        start = lk.download("before")
        ending = session.finish(lk, start)
    assert [c.key for c in ending.changes] == ["global:0x0489"] and ending.uploaded
    assert [line for line in sent(tmp_path).splitlines() if " upload " in line and start.name in line]
    monkeypatch.delenv("FAKE_CAMLINK_AFTER")
    assert session.check_restore(run, ending, start, settle=0, ready=0, link_class=link) == 0


def test_a_download_refused_every_time_restores_nothing_and_says_so(run, capsys):
    class Refusing:
        def download(self, tag):
            raise LinkError("download: camera does not allow a settings download now")

    ending = session.finish(Refusing(), SAMPLE, tries=3, pause=0)
    assert ending.after is None and not ending.uploaded
    assert "upload_check.py" in capsys.readouterr().out
    assert session.check_restore(run, ending, SAMPLE) is None          # not known: no caller takes it for 0


class Frame:
    image = np.full((480, 640, 3), 128, np.uint8)


class Eyes:
    def grab(self, save=True):
        return Frame()


def test_wait_for_always_has_a_limit(monkeypatch):
    monkeypatch.setattr(session.screen, "read", lambda f: SimpleNamespace(kind="menu"))
    monkeypatch.setattr(session, "WAIT_LIMIT", 0.3)
    with pytest.raises(RuntimeError, match="gave up waiting"):
        session.wait_for(Eyes(), ("shooting",), "a test", grace=0, limit=None)


def test_wait_for_ends_on_a_stop_asked_for_while_it_waits(monkeypatch, tmp_path):
    monkeypatch.setattr(session.screen, "read", lambda f: SimpleNamespace(kind="menu"))
    asked = iter([False, False, True])
    with pytest.raises(StopRequested, match="while waiting"):
        session.wait_for(Eyes(), ("shooting",), "a test", grace=0, limit=5, stop=lambda: next(asked, True))
    # through the link's run: its STOP file
    r = Run("kit2_wait", root=tmp_path)
    lk = SimpleNamespace(run=r, osd=lambda p: (_ for _ in ()).throw(LinkError("no OSD")))
    t = [0]

    def read(f):
        t[0] += 1
        if t[0] == 3:
            (r.dir / "STOP").write_text("", encoding="utf-8")
        return SimpleNamespace(kind="menu")
    monkeypatch.setattr(session.screen, "read", read)
    with pytest.raises(StopRequested):
        session.wait_for(Eyes(), ("shooting",), "a test", grace=0, link=lk, limit=5)


def test_a_stopping_run_still_waits_for_its_restore(monkeypatch, tmp_path):
    """A stop already asked for when the wait began (the run cancelling on its way to its restore) does not end the
    wait: the shooting screen comes and the wait returns."""
    kinds = iter(["menu", "menu", "shooting"])
    monkeypatch.setattr(session.screen, "read", lambda f: SimpleNamespace(kind=next(kinds)))
    session.wait_for(Eyes(), ("shooting",), "the restore", grace=0, limit=5, stop=lambda: True)


def test_every_runner_ends_through_the_helper():
    """No runner keeps a restore of its own: the copied download-diff-upload block and the old verify_restore and
    restore_check are gone from every script (camkit/session.py is the one place)."""
    import re
    scripts = [p for p in sorted((ROOT / "kit").rglob("*.py")) if "tests" not in p.parts and "sdk" not in p.parts]
    for p in scripts:
        text = p.read_text(encoding="utf-8")
        if p.name == "session.py":
            continue
        assert not re.search(r"def (verify_restore|restore_check)\b", text), p
        assert not re.search(r"print\(link\.upload\((start|before)\)", text), p
    users = {p.name for p in scripts if "session" in p.read_text(encoding="utf-8")}
    assert {"crawl_run.py", "drive.py", "prove_run.py", "unblock_run.py", "help_run.py", "table_walk.py", "axis_walk.py",
            "card_actions.py", "upload_check.py", "scale_run.py", "boxes_run.py", "grid_run.py", "orient_run.py",
            "customshoot_run.py", "customshoot_values.py", "bracket_run.py", "shootmode_run.py"} <= users


def test_the_osd_check_writes_a_file_of_this_process_only(monkeypatch):
    """A black HDMI frame is checked on the SDK's own picture of the screen, written to a temporary file: one of this
    process's own, never one name every run (and every user) on the computer shares, and removed after."""
    import os
    asked = []

    def osd(p):
        asked.append(p)
        p.write_bytes(b"not a picture")                # camlink wrote it; the reader cannot read it
        return p
    lk = SimpleNamespace(osd=osd)
    assert session.osd_shooting(lk, SimpleNamespace(image=np.zeros((480, 640, 3), np.uint8))) is False
    assert asked and asked[0].name == f"camkit_osd_{os.getpid()}.png" and not asked[0].exists()
    assert session.osd_shooting(lk, SimpleNamespace(image=np.full((480, 640, 3), 90, np.uint8))) is False
    assert len(asked) == 1                             # a frame with a picture is read from HDMI itself


def test_verify_restore_retries_once_after_settle_when_ready_positive(run, tmp_path):
    """A transient diff on the first post-reboot download (e.g., accessory handshake settling) clears after one
    RESTORE_SETTLE_RETRY wait + second 'restored' download; a clean 0-diff or persistent diff behaves as before."""
    cs = camset.read(SAMPLE)
    rec = cs.get(0, 0x0489)
    transient = tmp_path / "transient.DAT"
    transient.write_bytes(camset.with_values(cs, {(0, 0x0489): bytes([(rec.raw[0] + 1) % 4]) + rec.raw[1:]}))
    start = tmp_path / "start.DAT"
    start.write_bytes(SAMPLE.read_bytes())

    class Clock:
        def __init__(self):
            self.now = 100.0
            self.sleeps = []

        def monotonic(self):
            return self.now

        def sleep(self, s):
            self.sleeps.append(float(s))
            self.now += float(s)

    def make_link_cls(seq):
        downloads = []

        class Linked:
            def __init__(self, _run):
                pass

            def __enter__(self):
                return self

            def __exit__(self, *exc):
                return False

            def download(self, tag):
                downloads.append(tag)
                return seq[len(downloads) - 1]

        return Linked, downloads

    # 1) Transient diff clears on retry download
    clk1 = Clock()
    cls1, dls1 = make_link_cls([transient, start])
    n1 = session.verify_restore(run, start, settle=0, ready=3.0, link_class=cls1, clock=clk1, say=lambda m: None)
    assert n1 == 0 and dls1 == ["restored", "restored"] and session.RESTORE_SETTLE_RETRY in clk1.sleeps

    # 2) Persistent diff still returns count after retry
    clk2 = Clock()
    cls2, dls2 = make_link_cls([transient, transient])
    n2 = session.verify_restore(run, start, settle=0, ready=3.0, link_class=cls2, clock=clk2, say=lambda m: None)
    assert n2 == 1 and dls2 == ["restored", "restored"] and session.RESTORE_SETTLE_RETRY in clk2.sleeps

    # 3) Clean 0-diff downloads once with no retry sleep
    clk3 = Clock()
    cls3, dls3 = make_link_cls([start])
    n3 = session.verify_restore(run, start, settle=0, ready=3.0, link_class=cls3, clock=clk3, say=lambda m: None)
    assert n3 == 0 and dls3 == ["restored"] and session.RESTORE_SETTLE_RETRY not in clk3.sleeps


def test_osd_shooting_and_kind_seen_ignore_non_array_images():
    """osd_shooting and kind_seen tolerate non-array test-double images (e.g. dict stubs) without raising."""
    from types import SimpleNamespace

    link = SimpleNamespace(osd=lambda p: p, in_playback=lambda: False)
    frame = SimpleNamespace(image={"state": "panel"})
    assert session.osd_shooting(link, frame) is False
    assert session.kind_seen(link, frame, SimpleNamespace(kind="submenu")) == "submenu"


def test_ended_and_to_shooting_fast_fail_on_disconnected(run, monkeypatch):
    from camkit.link import Disconnected
    from proving import nav

    calls = {"n": 0}

    class DeadLink:
        def in_playback(self):
            return False

        def download(self, tag):
            calls["n"] += 1
            raise Disconnected("dropped")

    slept = []
    monkeypatch.setattr(session.time, "sleep", slept.append)
    ending = session.ended(DeadLink(), SAMPLE, tries=4, pause=99.0)
    assert ending.after is None and calls["n"] == 1 and slept == []

    class DeadNavLink:
        def press(self, key, **kw):
            raise Disconnected("dropped")

        def in_playback(self):
            return False

    eyes = SimpleNamespace(grab=lambda save=False: Frame())
    monkeypatch.setattr(nav.screen, "read", lambda f: SimpleNamespace(kind="menu"))
    nav_slept = []
    monkeypatch.setattr(nav.time, "sleep", nav_slept.append)
    with pytest.raises(Disconnected):
        nav.to_shooting(DeadNavLink(), eyes, "fast fail check")
    assert nav_slept == []


def test_poll_thermal_and_chain_check_thermal(tmp_path):
    from tools import chain

    # 1. session.poll_thermal interval gating & PreOverheating / Overheating messages
    states = iter([{"overheating": "PreOverheating"}, {"overheating": "Overheating"}])
    says = []
    lnk = SimpleNamespace(power_thermal_status=lambda: next(states))
    t0, h0 = session.poll_thermal(lnk, last_check=0.0, interval=300.0, clock=lambda: 100.0, say=says.append)
    assert (t0, h0) == (100.0, "PreOverheating")
    assert any("PreOverheating" in m for m in says)

    t1, h1 = session.poll_thermal(lnk, last_check=100.0, interval=300.0, clock=lambda: 200.0, say=says.append)
    assert (t1, h1) == (100.0, None)

    t2, h2 = session.poll_thermal(lnk, last_check=100.0, interval=300.0, clock=lambda: 450.0, say=says.append)
    assert (t2, h2) == (450.0, "Overheating")
    assert any("Overheating" in m for m in says)

    # 2. chain.check_chain_thermal: waits on Overheating and resumes once NotOverheating arrives
    run_root = tmp_path / "runs" / "TEST-CAM_fw1.00"
    cool_states = iter(["Overheating", "NotOverheating"])
    slept = []
    now = [0.0]

    class FakeLink:
        def __init__(self, _run):
            pass

        def __enter__(self):
            return self

        def __exit__(self, *a):
            return False

        def power_thermal_status(self):
            return {"overheating": next(cool_states)}

    def fake_sleep(s):
        slept.append(s)
        now[0] += s

    assert chain.check_chain_thermal(
        run_root, cooldown_s=60.0, max_wait_s=600.0, link_class=FakeLink,
        sleep_fn=fake_sleep, clock_fn=lambda: now[0], say=lambda _m: None,
    ) is True
    assert slept == [60.0]

    # 3. Honors stop_chain during cooldown
    stop_file = tmp_path / "STOP_CHAIN"
    stop_file.write_text("stop\n", encoding="utf-8")
    hot_states = iter(["Overheating", "Overheating", "Overheating", "Overheating"])

    class HotLink(FakeLink):
        def power_thermal_status(self):
            return {"overheating": next(hot_states)}

    assert chain.check_chain_thermal(
        run_root, cooldown_s=60.0, max_wait_s=600.0, stop_chain=stop_file,
        link_class=HotLink, sleep_fn=fake_sleep, clock_fn=lambda: now[0], say=lambda _m: None,
    ) is False

    # 4. Returns False once max_wait_s expires
    now[0] = 0.0
    hot_states = iter(["Overheating", "Overheating", "Overheating", "Overheating"])
    assert chain.check_chain_thermal(
        run_root, cooldown_s=60.0, max_wait_s=100.0,
        link_class=HotLink, sleep_fn=fake_sleep, clock_fn=lambda: now[0], say=lambda _m: None,
    ) is False

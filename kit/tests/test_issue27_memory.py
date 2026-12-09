"""Offline tests for Issue #27 PR 2: memory slot body profiles, --exposure-modes, MRMemory title, and 16-bit generic fields."""
import collections
import contextlib
import importlib.util
import json
from pathlib import Path
import struct
import sys
from types import SimpleNamespace

import numpy as np
import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import ROOT, camset, definitions, memory_profile  # noqa: E402
from camkit.camset import Camset, Record  # noqa: E402
from writer import fromdata, generic, hand_facts  # noqa: E402


def _load_module(name: str, where: str):
    sys.path.insert(0, str(ROOT / "kit"))
    for sub in ("tools", "provers"):
        if str(ROOT / "kit" / sub) not in sys.path:
            sys.path.insert(1, str(ROOT / "kit" / sub))
    spec = importlib.util.spec_from_file_location(name, ROOT / "kit" / where / f"{name}.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


@pytest.fixture(scope="module")
def M():
    return _load_module("memreg_run", "provers")


@pytest.fixture(scope="module")
def F():
    return _load_module("framepos_run", "provers")


@pytest.fixture(scope="module")
def R():
    return _load_module("replay_proofs", "tools")


@pytest.fixture(scope="module")
def P2():
    return _load_module("pass2_report", "") if False else importlib.import_module("pass2_report")


def _schema_registry():
    from referencing import Registry, Resource

    return Registry().with_resources(
        (p.name, Resource.from_contents(json.loads(p.read_text(encoding="utf-8"))))
        for p in sorted((ROOT / "schemas").glob("*.json"), key=lambda p: p.name)
    )


def _u8(rid: int, val: int) -> Record:
    return Record(rid, 1, 1, bytes([val]), 0)


def _block(rid: int, size_bytes: int, pairs: dict[int, int] | None = None) -> Record:
    buf = bytearray(size_bytes)
    for off, val in (pairs or {}).items():
        struct.pack_into("<H", buf, off, val)
    return Record(rid, 2, size_bytes // 2, bytes(buf), 0)


def _slot_frame(x0: int, x1: int, y0: int = 8, y1: int = 44, *, w: int = 640, h: int = 480) -> np.ndarray:
    img = np.zeros((h, w, 3), dtype=np.uint8)
    # camkit.screen._orange requires (r > 150) & (30 < g < 140) & (b < 70) & (r - g > 70)
    img[y0 : y1 + 1, x0 : x1 + 1] = (220, 100, 10)
    return img


def test_camera_schema_and_fromdata_strip_screen():
    """camera.schema.json accepts memory_sets.screen while definition.schema.json rejects it and fromdata strips it."""
    import jsonschema

    reg = _schema_registry()
    cam_schema = json.loads((ROOT / "schemas" / "camera.schema.json").read_text(encoding="utf-8"))
    defn_schema = json.loads((ROOT / "schemas" / "definition.schema.json").read_text(encoding="utf-8"))

    screen_doc = {
        "tabs": ["1", "2", "3", "M1", "M2", "M3", "M4"],
        "body_tabs": ["1", "2", "3"],
        "tab_x": 212.5,
        "tab_step": 54.0,
        "tab_strip": 76,
        "tab_band": [6, 46],
        "tab_width": [34, 52],
        "tab_height": [24, 48],
        "tab_slack": 12.0,
        "title_pattern": r"(?:\bmr\s*|\b)memory\b",
        "not_stills_pattern": r"movie|s\s*&\s*q",
    }
    base_cam = json.loads((ROOT / "data" / "ILCE-7RM5_fw4.00" / "camera_ILCE-7RM5_fw4.00.json").read_text(
        encoding="utf-8",
    ))
    with_screen = json.loads(json.dumps(base_cam))
    with_screen["memory_sets"] = dict(with_screen["memory_sets"], screen=screen_doc)
    jsonschema.Draft202012Validator(cam_schema, registry=reg).validate(with_screen)

    stripped = fromdata.strip_camera_only(with_screen)
    assert "screen" not in stripped["memory_sets"]
    for key in fromdata.CAMERA_FILE_ONLY:
        assert key not in stripped

    sample_def = json.loads((definitions.SHIPPED / "ILCE-7RM5_fw4.00.json").read_text(encoding="utf-8"))
    sample_def["camera"] = strip = fromdata.strip_camera_only(with_screen)
    assert "screen" not in strip["memory_sets"]
    def_validator = jsonschema.Draft202012Validator(defn_schema, registry=reg)
    def_validator.validate(sample_def)

    bad_def = json.loads(json.dumps(sample_def))
    bad_def["camera"]["memory_sets"]["screen"] = screen_doc
    with pytest.raises(jsonschema.ValidationError):
        def_validator.validate(bad_def)


def test_memory_profile_and_private_seen_lit(tmp_path, monkeypatch, M):
    """load_profile resolves 12/9/custom bodies and private seen_lit stays per-camera and fail-closed."""
    p_a1ii = memory_profile.load_profile(definitions.load(definitions.SHIPPED / "ILCE-1M2_fw4.00.json"))
    assert p_a1ii.camera == "ILCE-1M2_fw4.00"
    assert len(p_a1ii.slots) == 12
    assert p_a1ii.memory_row == "Camera Set. Memory"

    p_7rm5 = memory_profile.load_profile(definitions.load(definitions.SHIPPED / "ILCE-7RM5_fw4.00.json"))
    assert p_7rm5.camera == "ILCE-7RM5_fw4.00"
    assert len(p_7rm5.slots) == 9
    assert "Time-lapse 1" not in p_7rm5.slots

    cam_file = tmp_path / "camera_TEST-3_fw1.00.json"
    cam_file.write_text(
        json.dumps({
            "model": "TEST-3",
            "memory_sets": {
                "modes": {"Stills": [1, 2], "Movie": [3, 4]},
                "screen": {
                    "tabs": ["1", "2", "M1", "M2"],
                    "body_tabs": ["1", "2"],
                    "tab_x": 180.0,
                    "tab_step": 50.0,
                    "tab_strip": 72,
                    "tab_band": [4, 48],
                    "tab_width": [32, 54],
                    "tab_height": [24, 52],
                    "tab_slack": 10.0,
                },
            },
            "text": {"memory_register_menu": "Memory Recall Set"},
        }),
        encoding="utf-8",
    )
    doc = {"model": "TEST-3", "layouts": [{"model": "TEST-3", "firmware": "1.00"}]}
    p_custom = memory_profile.load_profile(doc, camera_file=cam_file)
    assert p_custom.slots == {"1": ("Stills", "1", 1), "2": ("Stills", "2", 2),
                              "Movie 1": ("Movie", "1", 3), "Movie 2": ("Movie", "2", 4)}
    assert p_custom.screen.body_tabs == ("1", "2")
    assert p_custom.screen.tab_x == 180.0
    assert p_custom.memory_row == "Memory Recall Set"

    monkeypatch.setattr(definitions, "EVIDENCE_DIR", tmp_path / "evidence")
    assert memory_profile.load_seen_lit("ILCE-1M2_fw4.00", fallback_a1ii=M.SEEN_LIT).keys() == M.SEEN_LIT.keys()
    assert memory_profile.load_seen_lit("ILCE-7RM5_fw4.00", fallback_a1ii=M.SEEN_LIT) == {}

    out_path = memory_profile.save_seen_lit("ILCE-7RM5_fw4.00", {"1": "run1 00010.png"})
    assert out_path == tmp_path / "evidence" / "ILCE-7RM5_fw4.00.memory_tabs.json"
    memory_profile.save_seen_lit("ILCE-7RM5_fw4.00", {"2": "run1 00011.png"})
    loaded = memory_profile.load_seen_lit("ILCE-7RM5_fw4.00", fallback_a1ii=M.SEEN_LIT)
    assert loaded == {"1": "run1 00010.png", "2": "run1 00011.png"}


def test_draft_builders_validate_against_camera_schema():
    """build_screen_draft and build_not_by_file_draft produce schema-valid drafts for camera_*.json."""
    import jsonschema

    cam_schema = json.loads((ROOT / "schemas" / "camera.schema.json").read_text(encoding="utf-8"))
    screen_validator = jsonschema.Draft202012Validator(
        cam_schema["properties"]["memory_sets"]["properties"]["screen"],
    )
    nbf_validator = jsonschema.Draft202012Validator(cam_schema["properties"]["not_by_file"])

    looks = [
        {"frame": "00001.png", "tab": None, "box": [180, 224], "rect": [180, 10, 224, 42]},
        {"frame": "00002.png", "tab": None, "box": [232, 276], "rect": [232, 10, 276, 42]},
        {"frame": "00003.png", "tab": None, "box": [284, 328], "rect": [284, 10, 328, 42]},
    ]
    screen_draft = memory_profile.build_screen_draft(looks)
    assert screen_draft is not None
    assert screen_draft["tab_step"] == 52.0
    screen_validator.validate(screen_draft)

    doc = {
        "model": "ILCE-7RM5",
        "camera": {
            "memory_sets": {"modes": {"Stills": [1, 2, 3], "Movie": [4, 5, 6], "S&Q": [7, 8, 9]}},
        },
    }
    nbf_draft = memory_profile.build_not_by_file_draft(
        1,
        ["0x023c", "0x0bca", "0x11ab"],
        [{"key": "set1:0x023c", "before": 0, "after": 4}, {"key": "set1:0x0bca", "before": 0, "after": 1}],
        doc=doc,
    )
    assert nbf_draft["filled_mark"] == {"record": "0x023c", "values": [3, 4]}
    assert nbf_draft["memory_sections"] == [1, 2, 3, 4, 5, 6, 7, 8, 9]
    nbf_validator.validate(nbf_draft)


def test_mr_memory_title_and_custom_screen_geometry(M, F, tmp_path, monkeypatch):
    """MRMemory OCR collapse matches in both provers, and custom SlotScreen geometry drives look_tabs and register_slot."""
    import camkit.frames
    import camkit.live
    import camkit.runs
    import drive
    import mode_switch
    import runner

    assert M.SLOT_SCREEN.search("MRMemory 1 2 3 M1 M2 M3 M4")
    assert F.SLOT_SCREEN.search("MRMemory 1 2 3 M1 M2 M3 M4")

    cfg = memory_profile.SlotScreen(
        tabs=("1", "2", "M1", "M2"),
        body_tabs=("1", "2"),
        tab_x=160.0,
        tab_step=50.0,
        tab_strip=70,
        tab_band=(4, 48),
        tab_width=(30, 56),
        tab_height=(20, 52),
        tab_slack=10.0,
    )
    # 160 +/- 20 = 140..180; 210 +/- 20 = 190..230
    img1 = _slot_frame(140, 180)
    img2 = _slot_frame(190, 230)
    assert M.lit_tab(img1, cfg) == "1"
    assert M.lit_tab(img2, cfg) == "2"
    assert F.lit_slot(img1, cfg) == "1"
    assert F.lit_slot(img2, cfg) == "2"

    # Unplaced look_slot_tabs keeps 2-element box and optional 4-element rect, stopping at len(body_tabs) - 1
    uncalibrated_prof = memory_profile.MemoryProfile(
        camera="CUSTOM_fw1.00",
        model="CUSTOM",
        memory_row="Camera Set. Memory",
        slots={"1": ("Stills", "1", 1), "2": ("Stills", "2", 2)},
        screen=memory_profile.SlotScreen(body_tabs=("1", "2")),
    )
    frames = [
        SimpleNamespace(image=_slot_frame(140, 180), path=Path("0001_enter.png")),
        SimpleNamespace(image=_slot_frame(190, 230), path=Path("0002_right.png")),
    ]

    class LookCam:
        def __init__(self):
            self.idx = 0
            self.frame = SimpleNamespace(image=np.zeros((480, 640, 3), dtype=np.uint8), path=Path("0000_menu.png"))
            self.pressed = []
            self.run = SimpleNamespace(log=lambda *_a, **_k: None)

        def read(self):
            return SimpleNamespace(kind="menu")

        def press(self, k):
            self.pressed.append(k)
            if k == "enter":
                self.idx = 0
                self.frame = frames[0]
            elif k == "right":
                self.idx += 1
                self.frame = frames[min(self.idx, len(frames) - 1)]

        def refresh(self, _tag):
            pass

    monkeypatch.setattr(mode_switch, "open_menu", lambda cam: None)
    monkeypatch.setattr(mode_switch, "find", lambda cam, c, m, row: None)
    monkeypatch.setattr(camkit.live, "lit_text", lambda img, p: "Camera Set. Memory")
    monkeypatch.setattr(camkit.live, "text_of", lambda cam: "MRMemory 1 2 M1 M2")

    cam = LookCam()
    looked = M.look_slot_tabs(cam, None, None, "Stills", ("Camera Set. Memory",), profile=uncalibrated_prof)
    assert cam.pressed == ["enter", "right", "menu"]
    assert len(looked) == 2
    assert looked[0]["tab"] is None and len(looked[0]["box"]) == 2 and len(looked[0]["rect"]) == 4
    assert looked[1]["box"][0] > looked[0]["box"][0]

    # Without allow_unplaced=True, open_slot_screen refuses unplaced boxes before Enter
    with pytest.raises(Exception, match="could not be measured"):
        M.open_slot_screen(LookCam(), None, None, "Stills", profile=uncalibrated_prof)

    # Full look_tabs writes screen_draft and saves private seen_lit
    run_dir = tmp_path / "look_run"
    run_dir.mkdir(parents=True)
    start_p = tmp_path / "start.DAT"
    start_p.write_bytes(b"x")
    doc = {
        "model": "CUSTOM",
        "layouts": [{"model": "CUSTOM", "firmware": "1.00"}],
        "camera": {
            "live_mode": {"key": "global:0x13bf", "modes": {"0": "Stills"}},
            "memory_sets": {"modes": {"Stills": [1, 2]}},
        },
    }

    @contextlib.contextmanager
    def fake_session(run, eyes, **_kw):
        yield SimpleNamespace(cam=LookCam(), link=SimpleNamespace(), start=start_p)

    monkeypatch.setattr(definitions, "EVIDENCE_DIR", tmp_path / "ev")
    monkeypatch.setattr(camkit.runs, "Run", lambda _name: SimpleNamespace(dir=run_dir))
    monkeypatch.setattr(camkit.frames, "eyes_from_config", lambda _r: None)
    monkeypatch.setattr(runner, "load_scan", lambda _s: ([], {}))
    monkeypatch.setattr(runner, "prover_session", fake_session)
    monkeypatch.setattr(M, "in_mode", lambda s, _m: s)
    monkeypatch.setattr(camset, "read", lambda _p: Camset(model="CUSTOM", saved="", sections=[{0x13BF: _u8(0x13BF, 0)}]))

    assert M.look_tabs(SimpleNamespace(run="r", scan="s", in_mode="Stills", allow=["Camera Set. Memory"]), doc) == 0
    saved_looks = json.loads((run_dir / "tab_looks.json").read_text(encoding="utf-8"))
    assert saved_looks["screen_draft"]["tab_x"] == 160.0
    assert saved_looks["screen_draft"]["tab_step"] == 50.0
    assert memory_profile.load_seen_lit("CUSTOM_fw1.00") == {
        "1": "look_run 0001_enter.png",
        "2": "look_run 0002_right.png",
    }

    # framepos_run.register_slot uses custom SlotScreen geometry too
    monkeypatch.setattr(drive, "highlighted", lambda *_a: "Camera Set. Memory")
    monkeypatch.setattr(drive, "press_decision", lambda *_a, **_k: ("", True))
    monkeypatch.setattr(camkit.live, "text_of",
                        lambda c: "Registered." if len(c.pressed) > 1 else "MRMemory 1 2 M1 M2 MENU")
    monkeypatch.setattr(F.time, "sleep", lambda _s: None)

    class FpCam(LookCam):
        def press(self, k):
            super().press(k)
            if k == "enter" and len(self.pressed) > 1:
                self.frame = SimpleNamespace(image=img1, path=Path("0002_registered.png"))

    custom_prof = memory_profile.MemoryProfile("CUSTOM_fw1.00", "CUSTOM", "Camera Set. Memory", {"1": ("Stills", "1", 1)}, cfg)
    res = F.register_slot(FpCam(), None, None, ("Camera Set. Memory",), profile=custom_prof)
    assert res["said"] == "Registered."


def test_parse_exposure_modes_and_cli_guards(M, tmp_path, monkeypatch, capsys):
    """--exposure-modes parser, flag combinations, --list, and --allow guards fail closed."""
    assert M.parse_exposure_modes(None) == ["P", "A", "S", "M"]
    assert M.parse_exposure_modes("p, Aperture Priority, P, m") == ["P", "A", "M"]
    with pytest.raises(ValueError, match="unknown exposure mode"):
        M.parse_exposure_modes("P,X")

    for bad in (
        ["--modes", "P,A"],
        ["--exposure-modes", "--shutter"],
        ["--exposure-modes", "--aperture"],
        ["--exposure-modes", "--exposure"],
        ["--exposure-modes", "--look-tabs"],
        ["--exposure-modes", "--discover-not-by-file"],
    ):
        with pytest.raises(SystemExit):
            M.main(bad)

    monkeypatch.setattr(definitions, "EVIDENCE_DIR", tmp_path / "ev")
    memory_profile.save_seen_lit("ILCE-7RM5_fw4.00", {"1": "a.png", "2": "b.png"})
    doc_file = tmp_path / "ILCE-7RM5_fw4.00.json"
    doc = {
        "model": "ILCE-7RM5",
        "layouts": [{"model": "ILCE-7RM5", "firmware": "4.00"}],
        "camera": {
            "memory_sets": {"modes": {"Stills": [1, 2, 3], "Movie": [4, 5, 6], "S&Q": [7, 8, 9]}},
            "live_mode": {"key": "global:0x13a4", "modes": {"0": "Stills", "1": "Movie", "2": "S&Q"}},
        },
    }
    doc_file.write_text('{"model": "ILCE-7RM5"}\n', encoding="utf-8")
    monkeypatch.setattr(definitions, "active", lambda: doc_file)
    monkeypatch.setattr(definitions, "with_evidence", lambda _d, _p: doc)

    assert M.main(["--exposure-modes", "--modes", "P,M", "--list"]) == 0
    out = capsys.readouterr().out
    assert "modes ['P', 'M']" in out and "slots ['1', '2']" in out

    with pytest.raises(SystemExit, match="owner's word"):
        M.main(["--exposure-modes"])
    with pytest.raises(SystemExit, match="and no other"):
        M.main(["--exposure-modes", "--allow", "Camera Set. Memory", "--allow", "Audio Signals"])


def test_exposure_mode_lines_and_prove_to_hand_facts(M, R, P2, tmp_path, monkeypatch):
    """--exposure-modes emits mirror lines verified by replay_proofs and credited by hand_facts even without by-hand photos."""
    import camkit.frames
    import camkit.runs
    import mode_switch
    import runner

    # Unit check: even when start_cs already has mode P (code 1), base != dat holds and replay_proofs.mirror_held agrees
    start_cs = Camset(
        model="ILCE-7RM5",
        saved="",
        sections=[
            {0x13A4: _u8(0x13A4, 0), 0x0B8D: _u8(0x0B8D, 1)},
            {0x023C: _u8(0x023C, 4), 0x0BCA: _u8(0x0BCA, 1), 0x0500: _u8(0x0500, 99)},
        ],
    )
    caps = []
    files_by_name = {"00001_start.DAT": start_cs}
    for code, lbl, idx, fname in (
        ("P", "Program Auto", 1, "00002_p.DAT"),
        ("A", "Aperture Priority", 2, "00003_a.DAT"),
        ("S", "Shutter Priority", 3, "00004_s.DAT"),
        ("M", "Manual Exposure", 4, "00005_m.DAT"),
    ):
        cs = Camset(
            model="ILCE-7RM5",
            saved="",
            sections=[
                {0x13A4: _u8(0x13A4, 0), 0x0B8D: _u8(0x0B8D, idx)},
                {0x023C: _u8(0x023C, 4), 0x0BCA: _u8(0x0BCA, idx), 0x0500: _u8(0x0500, 99 if idx != 3 else 98)},
            ],
        )
        files_by_name[fname] = cs
        caps.append({"code": code, "label": lbl, "dat": fname, "cs": cs, "frames": {"slot_frame": f"{code}.png"}})

    summary_cands, lines = M.exposure_mode_lines("1", 1, "00001_start.DAT", start_cs, caps, model_name="ILCE-7RM5")
    records_cands = {c["record"]: c for c in summary_cands}
    assert records_cands["set:0x0bca"]["proved_bijective"] is True
    assert records_cands["set:0x0500"]["proved_bijective"] is False
    assert "set:0x023c" not in records_cands
    assert {line["record"] for line in lines} == {"global:0x0b8d", "set:0x0bca"}
    for line in lines:
        assert "live" not in line
        assert line["base"] != line["dat"]
        assert files_by_name[line["base"]].get(0 if line["record"].startswith("global") else 1,
                                                int(line["record"].split("0x")[1], 16)).value() != line["index"]
        assert R.mirror_held(files_by_name[line["dat"]], line) == line["index"]

    # End-to-end mocked prove_exposure_modes -> pass2_report.mirrored_values -> hand_facts.frame_proofs (not hp!)
    monkeypatch.setattr(definitions, "EVIDENCE_DIR", tmp_path / "ev")
    monkeypatch.setitem(M.FILLED_MARK, "ILCE-7RM5", (0x023C, (3, 4)))
    memory_profile.save_seen_lit("ILCE-7RM5_fw4.00", {"1": "0001.png"})
    doc = {
        "model": "ILCE-7RM5",
        "layouts": [{"model": "ILCE-7RM5", "firmware": "4.00"}],
        "camera": {
            "memory_sets": {"modes": {"Stills": [1, 2, 3], "Movie": [4, 5, 6], "S&Q": [7, 8, 9]}},
            "live_mode": {"key": "global:0x13a4", "modes": {"0": "Stills", "1": "Movie", "2": "S&Q"}},
        },
        "settings": [
            {"key": "set:0x0bca", "area": "set", "id": 0x0BCA, "name": "Exposure mode", "values": [], "modes": "Stills"},
        ],
    }
    run_dir = tmp_path / "exp_modes_run"
    dat_dir = run_dir / "dat"
    dat_dir.mkdir(parents=True)
    start_p = dat_dir / "00001_start.DAT"
    start_p.write_bytes(b"start")
    dl_files = {start_p: start_cs}
    dl_count = [0]
    cur_code = [1]
    label_to_code = {"Program Auto": 1, "Aperture Priority": 2, "Shutter Priority": 3, "Manual Exposure": 4}
    mode_events = []

    monkeypatch.setattr(camkit.runs, "Run", lambda _n: SimpleNamespace(dir=run_dir, dat=dat_dir))
    marked = []
    monkeypatch.setattr(camkit.runs, "mark_proof_run", lambda d, w: marked.append((d, w)))
    monkeypatch.setattr(camkit.frames, "eyes_from_config", lambda _r: None)
    monkeypatch.setattr(runner, "load_scan", lambda _s: ([], {}))
    monkeypatch.setattr(runner, "close_screen", lambda *_a, **_k: mode_events.append("close"))
    monkeypatch.setattr(mode_switch, "open_menu", lambda _c: mode_events.append("open_menu"))
    monkeypatch.setattr(mode_switch, "dial_by_menu", lambda *_a: mode_events.append("dial_by_menu"))

    def fake_shoot_mode(_c, _cy, _m, _fam, mode_label, _say, **_kw):
        cur_code[0] = label_to_code[mode_label]
        mode_events.append(("shoot_mode", mode_label))
        return mode_label

    monkeypatch.setattr(mode_switch, "shoot_mode", fake_shoot_mode)

    @contextlib.contextmanager
    def fake_session(run, eyes, **_kw):
        yield SimpleNamespace(cam=SimpleNamespace(), link=SimpleNamespace(), start=start_p)

    def fake_register(_cam, _cy, _m, slot, _say, _allow):
        mode_events.append(("register", slot))
        return {"slot_frame": f"{slot}_{cur_code[0]}.png"}

    def fake_dl(_cam, _link, _hdmi, tag):
        dl_count[0] += 1
        p = dat_dir / f"{dl_count[0]:05d}_{tag}.DAT"
        p.write_bytes(tag.encode())
        idx = cur_code[0]
        dl_files[p] = Camset(
            model="ILCE-7RM5",
            saved="",
            sections=[
                {0x13A4: _u8(0x13A4, 0), 0x0B8D: _u8(0x0B8D, idx)},
                {0x023C: _u8(0x023C, 4), 0x0BCA: _u8(0x0BCA, idx)},
            ],
        )
        return p

    monkeypatch.setattr(runner, "prover_session", fake_session)
    monkeypatch.setattr(M, "in_mode", lambda s, _m: s)
    monkeypatch.setattr(M, "register_slot", fake_register)
    monkeypatch.setattr(M, "download", fake_dl)
    monkeypatch.setattr(M.camset, "read", lambda p: dl_files[Path(p)])

    args = SimpleNamespace(slot="1", slots="1", in_mode="Stills", scan="s", run="exp_modes_run",
                           modes="P,A,S,M", allow=["Camera Set. Memory"])
    assert M.prove_exposure_modes(args, doc, "allow") == 0
    assert marked == [(run_dir, "kit/provers/memreg_run.py")]
    assert "dial_by_menu" in mode_events
    assert (run_dir / "exposure_mode_summary.json").is_file()

    mirrored = P2.mirrored_values(run_dir, alone=True)
    assert mirrored["set:0x0bca"]["values"] == {1: "Program Auto", 2: "Aperture Priority", 3: "Shutter Priority", 4: "Manual Exposure"}

    by_key = {s["key"]: s for s in doc["settings"]}
    tables = SimpleNamespace(
        FRAME_PROOFS={
            "set:0x0bca": {
                "note": "Exposure mode.",
                "values": [[1, "Program Auto"], [2, "Aperture Priority"], [3, "Shutter Priority"], [4, "Manual Exposure"]],
            },
        },
        VALUE_FIXES={},
        PP7_VALUES={},
        COPY_MODES_UNKNOWN=set(),
        COPIES={},
    )
    changed = []
    allowed = collections.defaultdict(set)
    over = collections.defaultdict(dict)
    hand_facts.frame_proofs(by_key, tables, {"hand_format": 2, "tables": {}}, over, changed, dict(mirrored), allowed)
    assert by_key["set:0x0bca"]["proved"]["values"] == [1, 2, 3, 4]
    assert by_key["set:0x0bca"]["proved"][hand_facts.BY_HAND] is True
    assert by_key["set:0x0bca"]["proved"]["menu"] == ["Camera Set. Memory"]

    # Idempotency check: second pass does not retract as stale or modify changed
    changed2 = []
    hand_facts.frame_proofs(by_key, tables, {"hand_format": 2, "tables": {}}, over, changed2, dict(mirrored), allowed)
    assert changed2 == []
    assert by_key["set:0x0bca"]["proved"]["values"] == [1, 2, 3, 4]


def test_generic_and_hand_facts_16bit_offsets_and_like_order(tmp_path, monkeypatch):
    """writer/generic.py and hand_facts.py handle @offset 16-bit fields, bounds, and NEW_RECORDS topological like order."""
    cs = Camset(
        model="ILCE-7RM5",
        saved="",
        sections=[
            {0x018C: _block(0x018C, 320, {288: 280}), 0x0010: _block(0x0010, 4)},
            {0x018C: _block(0x018C, 320, {288: 280})},
        ],
    )
    m = generic.GENERIC_KEY.fullmatch("global:0x018c@288")
    assert m is not None
    s = generic.menu_setting("global:0x018c@288", m, "Shooting > Exposure", cs, 5, tmp_path / "r")
    assert s is not None and s["index"] == (0x8000 | 288) and s["scalar"] is True

    # Out-of-bounds offset rejected
    m_oob = generic.GENERIC_KEY.fullmatch("global:0x0010@4")
    assert generic.menu_setting("global:0x0010@4", m_oob, "Shooting > Bad", cs, 6, tmp_path / "r") is None

    # generic() treats @offset as its own setting rather than a whole-array slot even when base record exists in by_key
    doc = {
        "settings": [
            {"key": "global:0x018c", "area": "global", "id": 0x018C, "name": "Exposure block", "tab": "Shooting",
             "group": "Exposure", "order": 1, "values": [], "scalar": False, "size": 2, "count": 160, "modes": "Stills"},
        ],
        "menu": [],
    }
    report = [
        {
            "row": "Shooting > Exposure > Mem Aperture",
            "options": 1,
            "records": {
                "global:0x018c@288": {
                    "verdict": "proved",
                    "proved": {"F2.8": 280},
                    "sampled": False,
                    "linear": False,
                },
            },
        },
    ]
    tables = generic.no_tables()
    dl_p = tmp_path / "r" / "dat" / "00001_after.DAT"
    dl_p.parent.mkdir(parents=True)
    dl_p.write_bytes(b"dl")
    monkeypatch.setattr(generic, "newest_download", lambda _r: dl_p)
    monkeypatch.setattr(camset, "read", lambda _p: cs)
    generic.generic(doc, report, tmp_path / "r", "2026-12-08", tables=tables, unresolved=[])
    keys = {x["key"]: x for x in doc["settings"]}
    assert "global:0x018c@288" in keys
    assert keys["global:0x018c@288"]["index"] == (0x8000 | 288)
    assert keys["global:0x018c@288"]["scalar"] is True

    # Topological NEW_RECORDS order (child declared before parent in NEW_RECORDS) and existing @offset index/scalar sync
    base_setting = {
        "key": "global:0x0100", "area": "global", "id": 0x0100, "name": "Anchor",
        "tab": "Shooting", "group": "G", "order": 1, "modes": "Stills", "scalar": True, "values": [],
    }
    stale_field = {
        "key": "global:0x018c@288", "area": "global", "id": 0x018C, "name": "Aperture Field",
        "source": "Derived", "tab": "Shooting", "group": "G", "order": 2, "modes": "Stills",
        "values": [[280, "F2.8"]], "note": "n", "in_sets": False, "scalar": False,
    }
    doc2 = {"settings": [base_setting, stale_field]}
    by_key2 = {x["key"]: x for x in doc2["settings"]}
    new_recs = {
        "global:0x018c@290": {"like": "global:0x018c@292", "name": "Shutter Num", "values": [], "note": "n"},
        "global:0x018c@292": {"like": "global:0x0100", "name": "Shutter Den", "values": [], "note": "n"},
        "global:0x018c@288": {"like": "global:0x0100", "name": "Aperture Field", "values": [[280, "F2.8"]], "note": "n"},
    }
    tables2 = SimpleNamespace(
        NEW_RECORDS=new_recs, HOLD_BRACKET_COPIES={}, FILTER_FLAGS={}, NEW_LIKE={}, VALUE_FIXES={}, PP7_VALUES={},
        FRAME_PROOFS={}, NEW_WHOLE_LABELS=set(), COPIES={}, COPY_MODES={}, COPY_MODES_UNKNOWN=set(), KEEPS_APART={},
        A1_PASS_ONLY={}, NO_READER={},
    )
    changed2 = []
    hand_facts.new_records(doc2, by_key2, tables2, {"hand_format": 2, "tables": {}}, cs,
                           collections.defaultdict(dict), changed2, set())
    assert "global:0x018c@292" in by_key2 and "global:0x018c@290" in by_key2
    assert stale_field["index"] == (0x8000 | 288) and stale_field["scalar"] is True

    # Refusal text keeps substring required by test_plain_hand_tables
    bad_tables = SimpleNamespace(**{**tables.__dict__, "NEW_RECORDS": {"global:0x0001[2]": {"like": "global:0x0100"}}})
    refs = hand_facts.refusals(bad_tables)
    assert any("NEW_RECORDS' 'global:0x0001[2]': a record found by hand is a whole record" in r for r in refs)

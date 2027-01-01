"""Offline unit and CLI tests for the proving upgrades, coupled-constraint provers, and data-driven helpers."""
import json
import sys
from pathlib import Path

import pytest

KIT = Path(__file__).resolve().parents[1]
PROVERS = KIT / "provers"
TOOLS = KIT / "tools"
for p in (str(KIT), str(PROVERS), str(TOOLS)):
    if p not in sys.path:
        sys.path.insert(0, p)

import customshoot_run  # noqa: E402
import dispmode_run  # noqa: E402
import greyrow_run  # noqa: E402
import hand_diff  # noqa: E402
import limits_run  # noqa: E402
import memreg_run  # noqa: E402
import separate_run  # noqa: E402
import table_walk  # noqa: E402
from camkit import camset, not_by_file, safety  # noqa: E402
from proving import prereq  # noqa: E402

SAMPLE_DAT = Path(__file__).resolve().parents[2] / "editor" / "definitions" / "ILCE-1M2_fw4.00.DAT"


def _make_record(rid: int, vals: list[int], size: int = 1) -> camset.Record:
    raw = b"".join(int(v).to_bytes(size, "little", signed=True) for v in vals)
    return camset.Record(id=rid, size=size, count=len(vals), raw=raw, offset=0)


def _sample_cs() -> camset.Camset:
    return camset.read(SAMPLE_DAT)


def _with_rec(cs: camset.Camset, updates: dict[tuple[int, int], int | bytes], tmp_path: Path, name: str) -> Path:
    raw_map: dict[tuple[int, int], bytes] = {}
    for (sec, rid), val in updates.items():
        if isinstance(val, (bytes, bytearray)):
            raw_map[(sec, rid)] = bytes(val)
        else:
            rec = cs.get(sec, rid)
            size = rec.size if rec is not None else 1
            raw_map[(sec, rid)] = int(val).to_bytes(size, "little", signed=True)
    out = tmp_path / name
    out.write_bytes(camset.with_values(cs, raw_map))
    return out


# --- Step 2: prereq & working-copy discovery ---

def test_prereq_parse_sets_validation():
    got = prereq.parse_sets(["Proxy Settings > Proxy File Format=XAVC HS HD", "Focus Mode=Manual Focus"])
    assert got == [
        (["Proxy Settings", "Proxy File Format"], "XAVC HS HD"),
        (["Focus Mode"], "Manual Focus"),
    ]
    assert prereq.parse_sets([]) == []

    for bad in ("MissingEquals", "EmptyOpt=", "=NoRow", "Sub > =Opt"):
        with pytest.raises(SystemExit):
            prereq.parse_sets([bad])

    # Identity rows are never liftable even with --allow
    for id_row in ("USB Connection Mode=MTP", "Area/Date/Time Setting=UTC", "Language=English", "Wi-Fi Connect=Off"):
        with pytest.raises(SystemExit):
            prereq.parse_sets([id_row], allowed=["USB Connection Mode", "Area/Date/Time Setting", "Language", "Wi-Fi Connect"])

    # SET_BY_HAND rows stay refused for --set even with --allow
    with pytest.raises(SystemExit):
        prereq.parse_sets(["Time Zone=UTC"], allowed=["Time Zone"])

    # Non-identity never-open rows require --allow
    with pytest.raises(SystemExit):
        prereq.parse_sets(["Reg. Custom Shoot Set=Hold 1"])
    ok_allowed = prereq.parse_sets(["Reg. Custom Shoot Set > Recall Custom hold 1=Manual"], allowed=["Reg. Custom Shoot Set"])
    assert ok_allowed == [(["Reg. Custom Shoot Set", "Recall Custom hold 1"], "Manual")]


def test_prereq_format_context_and_empty_apply(tmp_path):
    sets = [(["Select Finder/Monitor"], "VF(Manual)"), (["Viewfinder Bright.", "Brightness Setup"], "Manual")]
    assert prereq.format_context(sets, "Movie mode") == (
        "Select Finder/Monitor = VF(Manual), Viewfinder Bright. > Brightness Setup = Manual, Movie mode"
    )
    assert prereq.format_context([], "Stills mode") == "Stills mode"
    assert prereq.format_context([], "") is None
    start = tmp_path / "start.DAT"
    before_path = list(sys.path)
    assert prereq.apply_sets(None, None, None, None, None, start, []) == start
    assert sys.path == before_path


def test_find_working_copy_with_list_record_values():
    r_start = _make_record(0x18cb, [2, 2, 0, 0])
    r_hold1 = _make_record(0x18cb, [2, 2, 0, 2])
    r_hold3 = _make_record(0x18cb, [2, 2, 0, 0])
    r_const = _make_record(0x0100, [5])

    start_cs = camset.Camset(model="ILCE-1M2", saved="", sections=[{0x18cb: r_start, 0x0100: r_const}])
    cs1 = camset.Camset(model="ILCE-1M2", saved="", sections=[{0x18cb: r_hold1, 0x0100: r_const}])
    cs2 = camset.Camset(model="ILCE-1M2", saved="", sections=[{0x18cb: r_hold1, 0x0100: r_const}])
    cs3 = camset.Camset(model="ILCE-1M2", saved="", sections=[{0x18cb: r_hold3, 0x0100: r_const}])

    found = customshoot_run.find_working_copy({1: cs1, 2: cs2, 3: cs3}, start_cs)
    assert len(found) == 1
    assert found[0]["key"] == "global:0x18cb"
    assert found[0]["holds"] == {1: [2, 2, 0, 2], 2: [2, 2, 0, 2], 3: [2, 2, 0, 0]}
    assert found[0]["distinct_across_holds"] == 2
    assert json.dumps(found)


# --- Step 3: greyrow_run classify_sweep & --sweep validation ---

def test_greyrow_classify_sweep():
    res = greyrow_run.classify_sweep([
        {"option": "XAVC HS HD", "drawn_grey": False, "outcome": "not drawn grey"},
        {"option": "XAVC S HD", "drawn_grey": True, "outcome": "notice", "notice": "Proxy File Format XAVC S HD"},
    ])
    assert res["status"] == "varies"
    assert res["grey_options"] == ["XAVC S HD"]
    assert res["white_options"] == ["XAVC HS HD"]
    assert res["notices"] == ["Proxy File Format XAVC S HD"]

    assert greyrow_run.classify_sweep([
        {"option": "On", "drawn_grey": True, "help_text": "Currently disabled"},
        {"option": "Off", "drawn_grey": True},
    ])["status"] == "always_grey"
    assert greyrow_run.classify_sweep([
        {"option": "On", "drawn_grey": False},
        {"option": "Off", "drawn_grey": False},
    ])["status"] == "always_white"
    assert greyrow_run.classify_sweep([
        {"option": "On", "drawn_grey": True},
        {"option": "Off", "drawn_grey": None},
    ])["status"] == "unsure"


def test_greyrow_sweep_refuses_identity_before_connecting(monkeypatch):
    monkeypatch.setattr(
        sys,
        "argv",
        ["greyrow_run.py", "--row", "Proxy Rec. Settings", "--sweep", "USB Connection Mode", "--options", "MTP,MSC"],
    )
    with pytest.raises(SystemExit):
        greyrow_run.main()


# --- Step 4: limits_run & separate_run ---

def test_limits_judge_limit_pair():
    low_vals = ["100", "200", "400", "800"]
    high_vals = ["200", "400", "800", "1600"]
    both = limits_run.judge_limit_pair(
        low_vals,
        high_vals,
        {"set_low": "800", "high_before": "400", "high_after": "800", "records_changed": ["global:0x0dfe", "global:0x0e04"]},
        {"set_high": "200", "low_before": "800", "low_after": "200", "records_changed": ["global:0x0dfe", "global:0x0e04"]},
    )
    assert both["enforced"] is True
    assert both["low_pushes_high"] is True
    assert both["high_pushes_low"] is True
    assert both["records"] == ["global:0x0dfe", "global:0x0e04"]

    one_sided = limits_run.judge_limit_pair(
        low_vals,
        high_vals,
        {"set_low": "800", "high_before": "400", "high_after": "800", "records_changed": ["global:0x0dfe"]},
        {"set_high": "200", "low_before": "200", "low_after": "200", "records_changed": []},
    )
    assert one_sided["enforced"] is True
    assert one_sided["low_pushes_high"] is True
    assert one_sided["high_pushes_low"] is False

    uncoupled = limits_run.judge_limit_pair(
        low_vals,
        high_vals,
        {"set_low": "800", "high_before": "400", "high_after": "400", "records_changed": ["global:0x0dfe"]},
        {"set_high": "200", "low_before": "800", "low_after": "800", "records_changed": ["global:0x0e04"]},
    )
    assert uncoupled["enforced"] is False


def test_separate_judge_keeps_apart():
    off_changes = [camset.Change(0, 0x0501, 0, 1), camset.Change(0, 0x0502, 0, 1)]
    on_changes = [camset.Change(0, 0x0501, 0, 2)]
    res = separate_run.judge_keeps_apart(off_changes, on_changes, ["global:0x0502"])
    assert res["keeps_apart"] is True
    assert res["shared_when_off"] is True
    assert res["apart_when_on"] is True
    assert res["moved_when_off"] == ["global:0x0501", "global:0x0502"]
    assert res["moved_when_on"] == ["global:0x0501"]

    not_apart = separate_run.judge_keeps_apart(off_changes, off_changes, ["global:0x0502"])
    assert not_apart["keeps_apart"] is False
    assert not_apart["apart_when_on"] is False


# --- Step 5: table_walk --diff-pickers, data-driven not_by_file, memreg discover/infra-diff ---

def test_table_walk_diff_pickers_and_offline_cli(tmp_path, monkeypatch, capsys):
    tables_data = {
        "Custom Key/Dial Set.": {
            "screen": "keyset",
            "pages": [
                {
                    "tab": 1,
                    "items": [
                        {"key": "AEL Button", "opens": "picker", "options": ["AF On", "Focus Hold", "Follow Custom"]},
                        {"key": "AF-ON Button", "opens": "picker", "options": ["AF On", "Focus Hold", "Follow Custom"]},
                        {"key": "Custom Button 4", "opens": "picker", "options": ["AF On", "Enlarge Screen"]},
                    ],
                }
            ],
        },
        "Fn Menu Settings": {
            "screen": "fnmenu",
            "cells": [
                {"row_label": "Still Upper", "col_label": "1", "options": ["ISO", "White Balance"]},
                {"row_label": "Still Upper", "col_label": "2", "options": ["ISO", "White Balance", "Grid Line"]},
            ],
        },
    }
    res = table_walk.diff_pickers(tables_data)
    ks = res["Custom Key/Dial Set."]
    assert ks["baseline"] == "AEL Button"
    assert ks["differing"] == ["Custom Button 4"]
    c4 = ks["slots"]["Custom Button 4"]
    assert c4["only_here"] == ["Enlarge Screen"]
    assert c4["missing_from_baseline"] == ["Focus Hold", "Follow Custom"]

    fn = res["Fn Menu Settings"]
    assert fn["slots"]["Still Upper / 2"]["only_here"] == ["Grid Line"]

    tf = tmp_path / "tables.json"
    tf.write_text(json.dumps(tables_data), encoding="utf-8")
    monkeypatch.setattr(sys, "argv", ["table_walk.py", "--diff-pickers", "--tables-file", str(tf)])
    table_walk.main()
    out = capsys.readouterr().out
    assert "Custom Key/Dial Set.: baseline='AEL Button'" in out
    assert "Enlarge Screen" in out


def test_data_driven_not_by_file(tmp_path):
    assert not_by_file.NOT_BY_FILE["ILCE-1M2"] == (0x023c, 0x11ab, 0x11ad)
    assert not_by_file.FILLED_MARK["ILCE-1M2"] == (0x023c, (3, 4))
    assert not_by_file.MEMORY_SECTIONS["ILCE-1M2"] == tuple(range(1, 13))
    assert not_by_file.SET_EXTRA["ILCE-1M2"][7] == (0x0170,)
    assert "set7:0x0170" in not_by_file.memory_left("ILCE-1M2")

    cam_file = tmp_path / "camera_ILCE-99_fw1.00.json"
    cam_file.write_text(
        json.dumps(
            {
                "model": "ILCE-99",
                "not_by_file": {
                    "slot_records": ["0x023c", "0x11ab"],
                    "filled_mark": {"record": "0x023c", "values": [4]},
                    "memory_sections": [1, 2, 3, 4],
                    "set_extra": {"4": ["0x0170"]},
                    "user_lut": ["0x2000"],
                },
            }
        ),
        encoding="utf-8",
    )
    assert not_by_file.slot_records("ILCE-99", [cam_file]) == (0x023c, 0x11ab)
    assert not_by_file.filled_mark("ILCE-99", [cam_file]) == (0x023c, (4,))
    assert not_by_file.memory_left("ILCE-99", sections=[4], camera_files=[cam_file]) == frozenset(
        {"set4:0x023c", "set4:0x11ab", "set4:0x0170"}
    )
    assert not_by_file.user_lut("ILCE-99", [cam_file]) == ("0x2000",)

    rec_filled = _make_record(0x023c, [4])
    rec_empty = _make_record(0x023c, [2])
    cs = camset.Camset(model="ILCE-99", saved="", sections=[{}, {0x023c: rec_filled}, {0x023c: rec_empty}, {}, {}])
    assert not_by_file.is_filled(cs, 1, camera_files=[cam_file]) is True
    assert not_by_file.is_filled(cs, 2, camera_files=[cam_file]) is False
    assert not_by_file.filled_sections(cs, camera_files=[cam_file]) == (1,)


def test_memreg_discover_not_by_file_and_infra_diff(tmp_path, capsys):
    before_cs = _sample_cs()
    assert 0x023c in before_cs.sections[1]
    extra_id = next(iter(before_cs.sections[0]))
    reg_cs = camset.read(_with_rec(before_cs, {(1, 0x023c): 3, (1, 0x11ab): 4, (0, extra_id): 9}, tmp_path, "reg.DAT"))
    restored_cs = camset.read(_with_rec(before_cs, {(1, 0x023c): 3, (1, 0x11ab): 4}, tmp_path, "restored.DAT"))

    disc = memreg_run.discover_not_by_file(before_cs, reg_cs, restored_cs, section=1)
    assert "0x023c" in disc["slot_records"]
    assert "0x11ab" in disc["slot_records"]
    assert disc["other_records"] == []

    p1 = _with_rec(before_cs, {(1, 0x023c): 2}, tmp_path, "a.DAT")
    p2 = _with_rec(before_cs, {(1, 0x023c): 3}, tmp_path, "b.DAT")
    rc = memreg_run.main(["--infra-diff", str(p1), str(p2), "--infra-section", "1", "--infra-record", "0x023c"])
    assert rc == 0
    out = capsys.readouterr().out
    assert "set1:0x023c: 2 -> 3" in out


# --- Step 6: dispmode_run, hand_diff, and cross-body safety ---

def test_dispmode_analyze_disp_cycle():
    clean = dispmode_run.analyze_disp_cycle([
        {"step": 0, "value": 0},
        {"step": 1, "value": 1},
        {"step": 2, "value": 2},
        {"step": 3, "value": 3},
        {"step": 4, "value": 0},
    ])
    assert clean["wrapped"] is True
    assert clean["wrap_step"] == 4
    assert clean["restored_start"] is True
    assert clean["distinct_values"] == [0, 1, 2, 3]

    open_end = dispmode_run.analyze_disp_cycle([
        {"step": 0, "value": 0},
        {"step": 1, "value": 1},
        {"step": 2, "value": 2},
    ])
    assert open_end["wrapped"] is False
    assert open_end["wrap_step"] is None
    assert open_end["restored_start"] is False


def test_hand_diff_format_and_cli(tmp_path, capsys):
    base_cs = _sample_cs()
    p1 = _with_rec(base_cs, {(0, 0x04e5): 0}, tmp_path, "before.DAT")
    p2 = _with_rec(base_cs, {(0, 0x04e5): 5}, tmp_path, "after.DAT")
    defn = {"settings": [{"key": "global:0x04e5", "name": "DISP Mode", "values": [[0, "Display All Information"], [5, "Monitor Off"]]}]}
    rows = hand_diff.format_diff(camset.read(p1), camset.read(p2), defn)
    assert rows == [{
        "key": "global:0x04e5",
        "name": "DISP Mode",
        "before": 0,
        "after": 5,
        "before_label": "Display All Information",
        "after_label": "Monitor Off",
    }]
    rc = hand_diff.main([str(p1), str(p2)])
    assert rc == 0
    assert "global:0x04e5" in capsys.readouterr().out


def test_cross_body_safety_patterns():
    assert safety.never_open("Sensor Cleaning")
    assert safety.never_open("Pixel Mapping")
    assert safety.never_open("Auto Pixel Mapping")
    assert safety.never_open("Anti-dust Function")
    assert safety.never_open("Preset Focus/Zoom")
    assert not safety.never_open("Background and Filter")
    assert not safety.never_open("Cooling Fan Setting")


def test_fields_hex_bytes_and_sample_steps():
    from proving import fields as proving_fields
    from proving import jobs as proving_jobs

    assert proving_fields.same_value("00", "0A") is False
    assert proving_fields.same_value("05", "0A") is False
    assert proving_fields.same_value("0A", "0a") is True
    assert proving_fields.same_value("0A", "OA") is True
    assert proving_fields.same_value("00", "OA") is False
    assert proving_fields.same_value("00", "00") is True
    assert proving_fields.same_value("11 sec", "11") is True
    assert proving_jobs.sample_steps([f"{i:02X}" for i in range(256)]) == [0, 5, 9, 10, 255]


def test_side_text_preserves_auto_and_pro(monkeypatch, tmp_path):
    from types import SimpleNamespace
    from proving import sidelists

    shot = tmp_path / "shot.png"
    shot.write_bytes(b"")
    cam = SimpleNamespace(
        read=lambda: SimpleNamespace(kind="sidelist", bar=(10, 40)),
        frame=SimpleNamespace(path=shot),
    )
    for raw, expected in [
        ("• Auto", "Auto"),
        ("o Auto", "Auto"),
        ("Auto o", "Auto"),
        ("o Pro", "Pro"),
        ("Pro o", "Pro"),
    ]:
        monkeypatch.setattr(sidelists.ocr, "read", lambda _paths, shot=shot: {shot: []})
        monkeypatch.setattr(sidelists.ocr, "text_in", lambda _lines, _box, raw=raw: raw)
        assert sidelists.side_text(cam) == expected


def test_table_walk_cell_matches_within_tolerance(monkeypatch, tmp_path):
    from types import SimpleNamespace

    assert table_walk._near_pos((460, 176), {(464, 176)}) == (464, 176)
    assert table_walk._near_pos((470, 176), {(464, 176)}) == (464, 176)
    assert table_walk._near_pos((471, 176), {(464, 176)}) is None

    state = {"kind": "menu", "pos": ("cell", 460, 120)}
    opened = []

    class FakeCam:
        def __init__(self):
            self.frame = SimpleNamespace(path=tmp_path / "f.png")

        def read(self):
            if state["kind"] == "table":
                return SimpleNamespace(kind="table", focus=state["pos"][0], marker=[state["pos"][1], state["pos"][2]])
            return SimpleNamespace(kind="menu", tab=1, group=1, row=0)

        def press(self, key, **kw):
            if key == "menu":
                state["kind"] = "menu"

    def fake_explore(_cam, grid, _row_place, name=""):
        for pos in (("cell", 460, 120), ("cell", 460, 176), ("cell", 460, 228)):
            grid.seen.add(pos)
        return ("cell", 460, 176)

    def fake_open(_cam, info, _limit):
        opened.append(tuple(info["pos"]))
        info.update(opens="list", options=[{"label": "RAW Compressed"}])

    monkeypatch.setattr(table_walk, "place", lambda c: ("menu", 1, 1, 0) if state["kind"] == "menu" else None)
    monkeypatch.setattr(table_walk, "same_place", lambda a, b: a == b)
    monkeypatch.setattr(table_walk, "right_on_row", lambda c, n: state.update(kind="table", pos=("cell", 460, 120)))
    monkeypatch.setattr(table_walk, "explore", fake_explore)
    monkeypatch.setattr(table_walk.Grid, "travel", lambda self, c, here, p: (state.update(pos=p) or p))
    monkeypatch.setattr(table_walk, "cell_labels", lambda c, fn_rows=None: {"row_label": "RAW File Type", "col_label": "SLOT 1", "value": "RAW Compressed"})
    monkeypatch.setattr(table_walk, "open_and_walk", fake_open)

    had = {
        "cells": [
            {"pos": [464, 120], "row_label": "o File Format", "col_label": "SLOT 1", "opens": "list", "options": [{"label": "o JPEG"}]},
            {"pos": [464, 176], "row_label": "RAW File Type", "col_label": "SLOT 1", "opens": "notice"},
            {"pos": [464, 228], "row_label": "JPEG Quality", "col_label": "SLOT 1", "opens": "list", "options": [{"label": "Fine"}]},
        ]
    }
    res = table_walk.walk_table(FakeCam(), "Image Quality Settings", 50, only={(464, 176)}, had=had)
    assert opened == [(460, 176)]
    assert [c["pos"] for c in res["cells"]] == [[464, 120], [460, 176], [464, 228]]
    assert res["cells"][1]["opens"] == "list"


def test_prove_run_marks_non_main_proof_run(tmp_path, monkeypatch):
    import prove_run
    from camkit import models, runs

    run_root = tmp_path / "runs"
    (run_root / "kit2_side").mkdir(parents=True)
    (run_root / "kit2_pass2").mkdir(parents=True)
    monkeypatch.setattr(prove_run, "Run", lambda name: type("R", (), {"dir": run_root / name, "root": run_root})())
    monkeypatch.setattr(prove_run.models, "current", lambda r: models.A1II)
    monkeypatch.setattr(prove_run, "load_scan", lambda scan, **k: ([], {}))
    monkeypatch.setattr(prove_run, "definition", lambda: {})
    monkeypatch.setattr(prove_run, "allowed_or_exit", lambda *_a, **_kw: "")
    monkeypatch.setattr(prove_run, "row_questions_or_exit", lambda *_a, **_kw: {})
    monkeypatch.setattr(prove_run, "first_eyes_or_exit", lambda *_a, **_kw: None)
    monkeypatch.setattr(prove_run, "axis_jobs", lambda scope=None: [])
    monkeypatch.setattr(prove_run.coverage, "prove_filter", lambda todo, *_a, **_kw: todo)
    row = {"kind": "list", "path": ["Drive Mode"], "labels": ["Single Shooting", "Continuous Shooting"]}
    monkeypatch.setattr(prove_run, "jobs", lambda scope=None: [row])

    class StopBeforeSession(RuntimeError):
        pass

    monkeypatch.setattr(prove_run, "check_readers", lambda: None)
    monkeypatch.setattr(prove_run.greyed, "say_marks", lambda: (_ for _ in ()).throw(StopBeforeSession()))

    # --list never writes proof_run.json
    monkeypatch.setattr(sys, "argv", ["prove_run.py", "--run", "kit2_side", "--list"])
    prove_run.main()
    assert not (run_root / "kit2_side" / runs.PROOF_RUN).exists()

    # --help-text never writes proof_run.json
    monkeypatch.setattr(sys, "argv", ["prove_run.py", "--run", "kit2_side", "--help-text", "--context", "c"])
    with pytest.raises(StopBeforeSession):
        prove_run.main()
    assert not (run_root / "kit2_side" / runs.PROOF_RUN).exists()

    # kit2_pass2 main run is never marked with proof_run.json
    monkeypatch.setattr(sys, "argv", ["prove_run.py", "--run", "kit2_pass2"])
    with pytest.raises(StopBeforeSession):
        prove_run.main()
    assert not (run_root / "kit2_pass2" / runs.PROOF_RUN).exists()

    # Side proof run with non-empty todo marks proof_run.json
    monkeypatch.setattr(sys, "argv", ["prove_run.py", "--run", "kit2_side"])
    with pytest.raises(StopBeforeSession):
        prove_run.main()
    assert (run_root / "kit2_side" / runs.PROOF_RUN).exists()


def test_step_option_and_stepping_loops_recover_from_dropped_first_down(monkeypatch, tmp_path):
    """Short list / submenu / carousel stepping recovers cleanly from a dropped first Down press."""
    from types import SimpleNamespace
    import table_walk
    from proving import base as proving_base, nav, tables as proving_tables

    # 1. nav.step_option logs step_retry and recovers on a single dropped press
    events = []

    class FlakySigCam:
        def __init__(self):
            self.at = 0
            self.dropped = False
            self.run = SimpleNamespace(log=lambda kind, **kw: events.append((kind, kw)))

        def read(self):
            return SimpleNamespace(kind="list", signature=f"opt-{self.at}", struct=(str(self.at).encode(),))

        def press(self, key):
            if key == "down" and not self.dropped:
                self.dropped = True
                return
            self.at += 1

    fcam = FlakySigCam()
    assert nav.step_option(fcam, "down", expected_kinds=("list",), retries=1) is True
    assert fcam.at == 1 and len(events) == 1 and events[0][0] == "step_retry"
    with pytest.raises(ValueError, match="navigation keys"):
        nav.step_option(fcam, "enter")

    # 2. nav.move_to reaches target despite dropped first down
    fcam2 = FlakySigCam()
    nav.move_to(fcam2, 0, 2, 4, "list")
    assert fcam2.at == 2

    # 3. nav.enter_pp recovers when first down in PP carousel is dropped, and raises NavFailed if absent
    class FlakyPP:
        def __init__(self, labels):
            self.labels = labels
            self.kind = "menu"
            self.at = 0
            self.dropped = False
            self.frame = SimpleNamespace(path=tmp_path / "pp.png", image=None)

        def read(self):
            return SimpleNamespace(kind=self.kind)

        def press(self, key):
            if self.kind == "menu" and key == "right":
                self.kind = "dialog"
            elif self.kind == "dialog":
                if key == "down":
                    if not self.dropped:
                        self.dropped = True
                        return
                    self.at = (self.at + 1) % len(self.labels)
                elif key == "right":
                    self.kind = "submenu"

    monkeypatch.setattr(nav, "title_settled", lambda *a, **k: None)
    monkeypatch.setattr(nav, "at_label", lambda *a, **k: True)
    monkeypatch.setattr(nav, "carousel_text", lambda c: c.labels[c.at])
    monkeypatch.setattr(nav, "find_row", lambda c, lbl, at=None: lbl in ("Gamma", "Knee", "Mode"))
    pp = FlakyPP(["Off", "PP1", "PP2"])
    nav.enter_pp(pp, ["Picture Profile", "PP1", "Gamma"])
    assert pp.kind == "submenu" and pp.at == 1 and pp.dropped is True

    pp_missing = FlakyPP(["Off", "PP1", "PP2"])
    with pytest.raises(proving_base.NavFailed, match="never showed 'PP9'"):
        nav.enter_pp(pp_missing, ["Picture Profile", "PP9", "Gamma"])

    # 4. table_walk.walk_options recovers instead of returning 1-option wrapped=True
    class FlakyWalkCam:
        def __init__(self):
            self.at = 0
            self.dropped = False
            self.frame = SimpleNamespace(path=tmp_path / "tw.png", image=None)

        def read(self):
            sig = f"o{self.at}"
            return SimpleNamespace(kind="list", row=self.at, current=0, signature=sig, struct=(sig.encode(),))

        def press(self, key):
            if key == "down":
                if not self.dropped:
                    self.dropped = True
                    return
                self.at = (self.at + 1) % 3

    monkeypatch.setattr(table_walk, "bar_text", lambda c: ["JPEG", "HEIF(4:2:0)", "HEIF(4:2:2)"][c.at])
    walked = table_walk.walk_options(FlakyWalkCam(), "list", 10)
    assert walked["wrapped"] is True
    assert [o["label"] for o in walked["options"]] == ["JPEG", "HEIF(4:2:0)", "HEIF(4:2:2)"]

    # 5. proving.tables.set_table_cell selects HEIF(4:2:0) when first down is dropped
    monkeypatch.setattr(
        proving_tables,
        "_table_entry",
        lambda _name: {
            "path": ["Image Quality Settings"],
            "screen": "table",
            "commit": "ok",
            "cells": [{
                "pos": [464, 120],
                "row_label": "File Format",
                "col_label": "SLOT 1",
                "opens": "list",
                "options": [{"label": "JPEG"}, {"label": "HEIF(4:2:0)"}],
            }],
        },
    )
    monkeypatch.setattr(proving_tables, "to_cell", lambda *a, **k: None)
    monkeypatch.setattr(proving_tables, "to_ok", lambda *a, **k: None)
    monkeypatch.setattr(proving_tables, "table_button", lambda _c: "OK")
    import mode_switch
    monkeypatch.setattr(mode_switch, "grey_refused", lambda *a, **k: "")
    monkeypatch.setattr(mode_switch, "bar_names", lambda got, opt, labels=None: got == opt)

    class FlakyTableCellCam:
        def __init__(self):
            self.kind = "menu"
            self.opts = ["JPEG", "HEIF(4:2:0)"]
            self.at = 0
            self.dropped = False
            self.frame = SimpleNamespace(path=tmp_path / "tc.png", image=None)

        def read(self):
            return SimpleNamespace(kind=self.kind)

        def press(self, key):
            if self.kind == "menu" and key == "right":
                self.kind = "table"
            elif self.kind == "table" and key == "enter":
                if getattr(self, "_committed", False):
                    self.kind = "menu"
                else:
                    self.kind = "list"
                    self.at = 0
            elif self.kind == "list":
                if key == "down":
                    if not self.dropped:
                        self.dropped = True
                        return
                    self.at = (self.at + 1) % len(self.opts)
                elif key == "enter":
                    self._committed = True
                    self.kind = "table"

    monkeypatch.setattr(proving_tables, "bar_text", lambda c: c.opts[c.at])
    tcam = FlakyTableCellCam()
    chosen = []
    proving_tables.set_table_cell(tcam, [], {}, "Image Quality Settings", "File Format", "HEIF(4:2:0)", chosen.append)
    assert tcam.dropped is True and any("HEIF(4:2:0)" in s for s in chosen)


def test_find_row_recovers_from_dropped_first_down(monkeypatch, tmp_path):
    """nav.find_row recovers when a first Down press in a short submenu is dropped."""
    from types import SimpleNamespace
    from proving import nav

    class FlakySubmenu:
        def __init__(self):
            self.labels = ["Black Level", "Gamma"]
            self.at = 0
            self.dropped = False
            self.frame = SimpleNamespace(path=tmp_path / "sm.png", image=None)

        def read(self):
            return SimpleNamespace(kind="submenu", row=self.at, signature=f"r{self.at}", struct=(str(self.at).encode(),))

        def press(self, key):
            if key == "down":
                if not self.dropped:
                    self.dropped = True
                    return
                self.at = (self.at + 1) % len(self.labels)

    scam = FlakySubmenu()
    monkeypatch.setattr(nav, "bar_text", lambda c: c.labels[c.at])
    monkeypatch.setattr(nav, "at_label", lambda c, k, lbl, prev=None: c.labels[c.at] == lbl)
    monkeypatch.setattr(nav, "same_state", lambda a, b: a.signature == b.signature)
    assert nav.find_row(scam, "Gamma") is True and scam.dropped is True and scam.at == 1


def test_step_option_glances_before_retry_to_avoid_double_step_on_late_frame(monkeypatch, tmp_path):
    """If a frame arrives late during the retry pause, step_option catches it via glance+refresh instead of double-stepping."""
    from types import SimpleNamespace
    import numpy as np
    import camkit
    from camkit import frames
    from proving import nav

    sleeps = []
    monkeypatch.setattr(nav.time, "sleep", lambda s: sleeps.append(s))

    # 1. Signature-based screen arriving late over OSD (default pause 0.5 s)
    events = []
    frame0 = frames.Frame(np.zeros((480, 640, 3), np.uint8), 1.0, Path("0.png"), "osd")
    frame1 = frames.Frame(np.full((480, 640, 3), 40, np.uint8), 1.6, None, "osd")

    class LateSigCam:
        def __init__(self):
            self.hdmi = SimpleNamespace(name="osd", TOL=0.01)
            self.run = SimpleNamespace(log=lambda kind, **kw: events.append((kind, kw)))
            self.frame = frame0
            self.pressed = []
            self.glanced = 0
            self.refreshed = 0
            self.cur_sig = "opt-0"

        def read(self):
            return SimpleNamespace(kind="list", signature=self.cur_sig, struct=(self.cur_sig.encode(),))

        def press(self, key):
            self.pressed.append(key)

        def glance(self, tag):
            self.glanced += 1
            return frame1, SimpleNamespace(kind="list", signature="opt-1", struct=(b"opt-1",))

        def refresh(self, tag, frame=None):
            self.refreshed += 1
            self.frame = frame
            self.cur_sig = "opt-1"
            return self.read()

    lcam = LateSigCam()
    assert nav.step_option(lcam, "down", expected_kinds=("list",), retries=1) is True
    assert lcam.pressed == ["down"]
    assert lcam.glanced == 1 and lcam.refreshed == 1
    assert sleeps == [0.5]
    assert [e[0] for e in events] == ["step_late"]

    # 2. Label-based screen (no signature/pos) arriving late over HDMI (with timing.hdmi.step_retry_pause override,
    #    isolated from OSD timing)
    cfg = tmp_path / "config.json"
    cfg.write_text(json.dumps({"timing": {"hdmi": {"step_retry_pause": 0.35}}}), encoding="utf-8")
    monkeypatch.setattr(camkit, "CONFIG", cfg)

    # HDMI override does not leak into OSD default 0.5 s pause
    sleeps_osd = []
    monkeypatch.setattr(nav.time, "sleep", lambda s: sleeps_osd.append(s))
    lcam_isolated = LateSigCam()
    lcam_isolated.link = SimpleNamespace(connection="lan")
    assert nav.step_option(lcam_isolated, "down", expected_kinds=("list",), retries=1) is True
    assert sleeps_osd == [0.5]

    sleeps2, events2 = [], []
    monkeypatch.setattr(nav.time, "sleep", lambda s: sleeps2.append(s))
    img_before = frames.Frame(np.zeros((480, 640, 3), np.uint8), 1.0, Path("0.png"), "hdmi")
    img_after = frames.Frame(np.full((480, 640, 3), 80, np.uint8), 1.4, None, "hdmi")

    class LateLabelCam:
        def __init__(self):
            self.hdmi = SimpleNamespace(name="hdmi", TOL=0.001)
            self.run = SimpleNamespace(log=lambda kind, **kw: events2.append((kind, kw)))
            self.frame = img_before
            self.pressed = []
            self.lbl = "Off"

        def read(self):
            return SimpleNamespace(kind="dialog")

        def press(self, key):
            self.pressed.append(key)

        def glance(self, tag):
            return img_after, SimpleNamespace(kind="dialog")

        def refresh(self, tag, frame=None):
            self.frame = frame
            self.lbl = "PP1"
            return self.read()

    lbl_cam = LateLabelCam()
    assert nav.step_option(lbl_cam, "down", expected_kinds=("dialog",), label_fn=lambda c: c.lbl) is True
    assert lbl_cam.pressed == ["down"]
    assert sleeps2 == [0.35]
    assert [e[0] for e in events2] == ["step_late"]


def test_step_option_scrolling_sidelist_single_option_and_enter_pp_notice(monkeypatch):
    from types import SimpleNamespace
    import numpy as np
    from proving import nav
    from proving.base import Failed

    # 1. Scrolling sidelist with unchanged frame signature succeeds via label_fn without spurious retry
    frame0 = SimpleNamespace(image=np.zeros((480, 640, 3), np.uint8), t=0.0, path=Path("f.png"), kind="hdmi")

    class ScrollingSideListCam:
        def __init__(self):
            self.hdmi = SimpleNamespace(name="hdmi", TOL=0.001, settle=lambda b, tag, expect_change=False: (b, False))
            self.run = SimpleNamespace(log=lambda *a, **k: None)
            self.frame = frame0
            self.pressed = []
            self.lbl = "Off"

        def read(self):
            return SimpleNamespace(kind="sidelist", signature="same-sig", struct=(b"same",))

        def press(self, key):
            self.pressed.append(key)
            self.lbl = "PP1"

        def glance(self, tag):
            return self.frame, self.read()

        def refresh(self, tag, frame=None):
            return self.read()

    sc = ScrollingSideListCam()
    assert nav.step_option(sc, "down", expected_kinds=("sidelist",), label_fn=lambda c: c.lbl) is True
    assert sc.pressed == ["down"]

    # 2. Single-option unscrollable list skips retry immediately
    class SingleOptCam:
        def __init__(self):
            self.hdmi = SimpleNamespace(name="hdmi", TOL=0.001)
            self.run = SimpleNamespace(log=lambda *a, **k: None)
            self.frame = frame0
            self.pressed = []

        def read(self):
            return SimpleNamespace(kind="list", signature="only", struct=(b"only",), count=1, scroll=None)

        def press(self, key):
            self.pressed.append(key)

        def glance(self, tag):
            return self.frame, self.read()

        def refresh(self, tag, frame=None):
            return self.read()

    so = SingleOptCam()
    assert nav.step_option(so, "down", expected_kinds=("list",), retries=1) is False
    assert so.pressed == ["down"]

    # 3. enter_pp raises Failed (not NavFailed) when Right opens a notice
    class PpNoticeCam:
        def __init__(self):
            self.frame = frame0
            self.kind = "menu"

        def read(self):
            if self.kind == "menu":
                return SimpleNamespace(kind="menu", label="Picture Profile", row=0, rows=[SimpleNamespace(label="Picture Profile", highlighted=True)])
            return SimpleNamespace(kind="notice")

        def press(self, key):
            if key == "right":
                self.kind = "notice"

    monkeypatch.setattr(nav, "at_label", lambda cam, kind, lbl: lbl == "Picture Profile")
    with pytest.raises(Failed, match="notice"):
        nav.enter_pp(PpNoticeCam(), ["Picture Profile", "PP1"])

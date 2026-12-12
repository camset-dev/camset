"""Regression tests for GitHub Issue #27 Batch 1 fixes."""
import contextlib
import json
import subprocess
import sys
from pathlib import Path
from types import SimpleNamespace

import numpy as np
import pytest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "kit"))
sys.path.insert(1, str(ROOT / "kit" / "provers"))

from camkit import camset, runs, screen  # noqa: E402
from camkit.frames import Frame  # noqa: E402
import crawl_run  # noqa: E402
import page_scan  # noqa: E402
import proof_report as R  # noqa: E402
import prove_run as P  # noqa: E402
from proving import putback, tables as proving_tables  # noqa: E402
import shootmode_run  # noqa: E402
import table_walk  # noqa: E402
from tools import upload_check  # noqa: E402


def test_proof_report_runs_on_marked_side_run_without_main_proofs_jsonl(tmp_path):
    """Item #7: proof_report reads marked side proof runs even when kit2_pass2/ does not exist yet."""
    cam_root = tmp_path / "ILCE-1M2_fw4.00"
    main_run = cam_root / runs.MAIN_RUN
    side = cam_root / "kit2_side"
    (side / "dat").mkdir(parents=True)
    runs.mark_proof_run(side, "made up")

    sample = ROOT / "editor" / "definitions" / "ILCE-1M2_fw4.00.DAT"
    start_dat = side / "dat" / "00001_start.DAT"
    end_dat = side / "dat" / "00002_opt.DAT"
    start_dat.write_bytes(sample.read_bytes())
    end_dat.write_bytes(sample.read_bytes())

    line = {
        "path": ["File Format"],
        "kind": "list",
        "index": 0,
        "label": "RAW",
        "shown": "RAW",
        "vlm": "RAW",
        "chosen_frame": "00001_x.png",
        "dat": "00002_opt.DAT",
        "base": "00001_start.DAT",
        "applied": True,
        "changes": [],
    }
    (side / "proofs.jsonl").write_text(json.dumps(line) + "\n", encoding="utf-8")

    assert R.proof_runs(main_run) == [side]
    assert R.has_proofs(main_run)
    proofs, skip, *_ = R.report_proofs(main_run)
    assert len(proofs) == 1 and skip == set()

    # Run proof_report.py CLI end-to-end when kit2_pass2/ itself does not exist on disk yet
    res = subprocess.run(
        [sys.executable, str(ROOT / "kit" / "proof_report.py"), str(main_run), "--no-definition"],
        capture_output=True,
        text=True,
        check=False,
    )
    assert res.returncode == 0, res.stderr + res.stdout
    assert (main_run / "report.json").is_file()
    assert (main_run / "report.md").is_file()
    report = json.loads((main_run / "report.json").read_text(encoding="utf-8"))
    assert len(report) == 1 and report[0]["row"] == "File Format"


def test_table_two_reader_agreed_label_keys_and_checks_one_to_one(monkeypatch):
    """Item #8e: JPEG and HEIF at the same walked cell index do not collide, strip radio rings, and survive ROW_NAMES."""
    monkeypatch.setattr(R, "ROW_NAMES", {"jpegheifswitch"})
    opts = {}
    jpeg = {
        "path": ["Image Quality Settings"],
        "kind": "table",
        "option": "File Format / Slot 1",
        "opens": "list",
        "index": 2,
        "label": "JPEG",
        "shown": "JPEG",
        "vlm": "JPEG",
        "dat": "00002_j.DAT",
        "base": "00001_start.DAT",
        "applied": True,
        "changes": [{"key": "global:0x01da", "before": 0, "after": 1}],
    }
    heif = {
        "path": ["Image Quality Settings"],
        "kind": "table",
        "option": "File Format / Slot 1",
        "opens": "list",
        "index": 2,
        "label": "JPEG",
        "shown": "O HEIF",
        "vlm": "HEIF",
        "dat": "00003_h.DAT",
        "base": "00001_start.DAT",
        "applied": True,
        "changes": [{"key": "global:0x01da", "before": 0, "after": 4}],
    }
    k1 = R.option_key(jpeg, opts)
    opts[k1] = jpeg
    k2 = R.option_key(heif, opts)
    opts[k2] = heif

    assert k1 != k2
    assert len(opts) == 2
    assert R.name_of(jpeg)[:2] == ("JPEG", "two readers")
    assert R.name_of(heif)[:2] == ("HEIF", "two readers")

    # Reverse case: walked with HEIF, proof read JPEG/JPEG while ROW_NAMES has "jpegheifswitch"
    rev = {**heif, "label": "HEIF", "shown": "JPEG", "vlm": "JPEG"}
    assert R.name_of(rev)[:2] == ("JPEG", "two readers")
    assert R.effective_label(rev) == "JPEG"

    notes = R.not_one_to_one([jpeg, heif], "Image Quality Settings / File Format / Slot 1", "global:0x01da", {}, {"table"})
    assert notes == []


def _fake_picker_frame(shift_x: int = 0, other_bright: int = 200) -> np.ndarray:
    """Synthetic picker screen (640x480 RGB) with orange cursor on row 1 and white text inside it."""
    img = np.zeros((480, 640, 3), dtype=np.uint8)
    # Grey top title bar (top_bar < 0.5) and colorful left tab column (tab_sat > 20)
    img[0:40, 0:640] = [45, 45, 45]
    img[55:415, 5:45] = [230, 80, 20]
    img[65:95, 65:88] = [240, 120, 30]
    # Lighter right option panel (pick_panel True: x 341-345 median ~40 vs x 331-337 ~15)
    img[50:425, 340:636] = [40, 40, 40]
    # Radio circles for 3 options
    for i in range(3):
        cy = screen.PICK_ROW_TOP + screen.PICK_ROW_PITCH * i + 26
        cx = screen.PICK_RADIO_X
        img[cy - 9:cy + 10, cx - 9:cx + 10] = [210, 210, 210]
    # Selected option orange dot on row 0
    cy0 = screen.PICK_ROW_TOP + 26
    img[cy0 - 3:cy0 + 4, screen.PICK_RADIO_X - 4:screen.PICK_RADIO_X + 5] = [245, 130, 20]
    # Orange cursor bar on row 1 (y 105..140)
    y_bar = screen.PICK_ROW_TOP + screen.PICK_ROW_PITCH * 1
    img[y_bar + 4:y_bar + 42, 345:630] = [245, 125, 15]
    # Simulated white scrolling text inside the lit bar on row 1
    x0 = 385 + shift_x
    img[y_bar + 12:y_bar + 30, x0:x0 + 120] = [255, 255, 255]
    # Non-lit option text on row 2
    y2 = screen.PICK_ROW_TOP + screen.PICK_ROW_PITCH * 2
    img[y2 + 12:y2 + 28, 385:490] = [other_bright, other_bright, other_bright]
    # Slot title and n/N
    img[10:25, 20:140] = [220, 220, 220]
    img[10:25, 550:610] = [220, 220, 220]
    return img


def test_picker_signature_ignores_scrolling_lit_label():
    """Item #8a: horizontally scrolling white text inside s.bar keeps same_state True, while panel changes differ."""
    s1 = screen.read(Frame(image=_fake_picker_frame(shift_x=0), t=0.0))
    s2 = screen.read(Frame(image=_fake_picker_frame(shift_x=40), t=0.5))
    s3 = screen.read(Frame(image=_fake_picker_frame(shift_x=0, other_bright=40), t=1.0))
    assert s1.kind == "picker" and s2.kind == "picker" and s1.bar is not None
    assert screen.same_state(s1, s2)
    assert not screen.same_state(s1, s3)


def test_merged_tab_column_classifies_as_menu_and_navigators_recover(monkeypatch):
    """Item #8c: a single tall merged tab-icon band with expanded group column classifies as menu/groups and
    crawl_run + page_scan step Right once from tab column into group column before checking/entering rows."""
    img = np.full((480, 640, 3), 16, dtype=np.uint8)
    img[0:40, 0:640] = [10, 10, 10]         # black breadcrumb bar -> top_bar > 0.6, no bright title_line
    img[50:424, 6:46] = [210, 95, 25]       # single merged icon_tabs band (span 374 >= 250, tab_sat > 20)
    img[45:425, 360:640] = [34, 34, 34]     # expanded panel right of MENU_PANEL_GROUPS
    f = screen.features(img)
    assert f["icon_tabs"] == 1 and f["icon_tabs_span"] >= 250
    s = screen.read(Frame(image=img, t=0.0))
    assert s.kind == "menu" and s.focus == "groups"

    # Non-Main tab column recovery in crawl_run.from_tab_column / find_position
    tab_state = ("Shooting 4/59 Image Quality/Rec", "", "menu", "groups", None)
    grp_state = ("Shooting 4/59 Image Quality/Rec", "Image Quality/Rec", "menu", "groups", (98, 46, 366, 99))
    row_state = ("Shooting 4/59 Image Quality/Rec", "File Format", "menu", "rows", (140, 46, 630, 99))

    class TabWalk:
        def __init__(self, start, script):
            self.state, self.script, self.pressed = start, script, []
            self.frame = SimpleNamespace(image=None, path=Path("00001_tab.png"))

        def read(self):
            return SimpleNamespace(kind=self.state[2], focus=self.state[3])

        def press(self, key, **kw):
            self.pressed.append(key)
            self.state = self.script[self.state][key]

    cam = TabWalk(tab_state, {tab_state: {"right": grp_state}, grp_state: {"right": row_state}})
    monkeypatch.setattr(crawl_run, "menu_text", lambda c: c.state[0])
    monkeypatch.setattr(crawl_run, "lit_text", lambda image, path: cam.state[1])
    monkeypatch.setattr(crawl_run, "lit_box", lambda image, kind=None: cam.state[4])
    seen = []
    orig_fg = crawl_run.from_groups
    monkeypatch.setattr(crawl_run, "known_groups", lambda m: [])
    monkeypatch.setattr(crawl_run, "page_groups", lambda c, m: {"p1": ("Shooting", 0)})
    monkeypatch.setattr(crawl_run, "group_names", lambda c, g, m, t: ["Image Quality/Rec"])
    monkeypatch.setattr(crawl_run, "lit_group", lambda c, n, lit, near: 0)
    monkeypatch.setattr(crawl_run, "same_position", lambda s_now, scr: s_now.focus == "rows" and seen.append("rows") is None)
    got = crawl_run.find_position(cam, [{"screen": ("p1", 0)}], {})
    assert orig_fg is crawl_run.from_groups
    assert got == 0
    assert cam.pressed == ["right", "right"]

    # Non-Main tab column recovery in page_scan.Scan.into_rows
    scan = object.__new__(page_scan.Scan)
    scan.run = SimpleNamespace(log=lambda *a, **k: None)
    seq = [
        ("Shooting 4/59", "", "menu", "groups", None),
        ("Shooting 4/59", "Image Quality/Rec", "menu", "groups", (98, 46, 366, 99)),
        ("Shooting 4/59", "File Format", "menu", "rows", (140, 46, 630, 99)),
    ]
    idx = {"i": 0}
    press_calls = []
    scan.fresh = lambda key, f, why: Frame(image=None, path=Path("00001_tab.png"), t=0.0)
    def fake_press(key, f, why):
        press_calls.append((key, why))
        idx["i"] += 1
        return Frame(image=None, path=Path(f"0000{idx['i']}.png"), t=0.0), None, None
    scan.press = fake_press
    monkeypatch.setattr(page_scan.screen, "read", lambda fr: SimpleNamespace(kind=seq[idx["i"]][2], focus=seq[idx["i"]][3]))
    monkeypatch.setattr(page_scan.live, "lit_text", lambda image, path: seq[idx["i"]][1])
    monkeypatch.setattr(page_scan.live, "lit_box", lambda image, kind=None: seq[idx["i"]][4])
    monkeypatch.setattr(page_scan.live, "open_refused", lambda lit: "")
    monkeypatch.setattr(page_scan, "shows_main", lambda c: False)
    _, after_s = scan.into_rows(Frame(image=None, path=Path("00000.png"), t=0.0))
    assert press_calls == [("right", "into-tab-groups"), ("right", "into-rows")]
    assert after_s.focus == "rows"


def test_checklist_untick_merged_rule_and_side_kept(monkeypatch):
    """Item #8f: untick_merged accepts records merged when boxes untick (including final all-back), and
    proof_report.side_kept keeps those merged keys out of the next box's credit."""
    labels = ["ISO", "Focus Mode"]
    ch = lambda key, before, after: camset.Change(0, int(key.split("0x")[1], 16), before, after)  # noqa: E731
    # Visit 0: tick ISO; Visit 1: untick ISO (ISO resets 0->5) + tick Focus Mode; Visit 2: (all back) untick Focus Mode (2->1)
    flips = [{0: True}, {0: False, 1: True}, {1: False}]
    history = [{}, {"global:0x0001": 5}, {"global:0x0001": 5, "global:0x0002": 1}]
    rest = [ch("global:0x0001", 0, 5), ch("global:0x0002", 2, 1)]
    assert putback.put_back_leftovers(rest, history) is None
    assert putback.mirrored_boxes(rest, history, flips, labels) is None
    got = putback.untick_merged(rest, history, flips, labels)
    assert got == {"kept": [], "not_offered": [], "merged": {"global:0x0001": "ISO", "global:0x0002": "Focus Mode"}}

    # Tick-only change (not an untick) or reverting value must return None
    assert putback.untick_merged([ch("global:0x0003", 0, 9)], [{}, {"global:0x0003": 9}, {}], flips, labels) is None
    assert putback.untick_merged(
        [ch("global:0x0004", 0, 9)],
        [{"global:0x0004": 9}, {"global:0x0004": 9}, {"global:0x0004": 9}],
        flips,
        labels,
    ) is None

    monkeypatch.setitem(R.PUT_BACK, "att-1", got)
    assert R.side_kept({"attempt": "att-1"}) == {"global:0x0001", "global:0x0002"}


def test_registration_only_records_filtered_in_start_and_upload_check(tmp_path, monkeypatch):
    """Item #8g: filled_left_of records do not block put_start_back, upload_check.held_already, or
    shootmode_run.on_start_or_exit, while non-registration records (including KNOWN_LEFT 0x1126) still trigger upload."""
    ref = tmp_path / "start.DAT"
    got_dat = tmp_path / "got.DAT"
    ref.write_bytes(b"ref")
    got_dat.write_bytes(b"got")

    # upload_check.held_already skips upload only when differences are registration-only (not 0x1126 KNOWN_LEFT)
    link = SimpleNamespace(download=lambda tag: got_dat)
    monkeypatch.setattr(upload_check, "filled_left_of", lambda p: frozenset({"set1:0x023c"}))
    monkeypatch.setattr(upload_check, "compared", lambda f, g, say=None: [SimpleNamespace(key="set1:0x023c")])
    assert upload_check.held_already(link, ref) == got_dat
    monkeypatch.setattr(upload_check, "compared", lambda f, g, say=None: [SimpleNamespace(key="global:0x1126")])
    assert upload_check.held_already(link, ref) is None

    # prove_run.put_start_back filters filled_left_of before uploading and passes expected=filled_left_of to verify_restore
    uploads = []
    monkeypatch.setattr(P, "Link", lambda run: contextlib.nullcontext(SimpleNamespace(
        download=lambda tag: got_dat, press=lambda *a, **k: None, upload=lambda f: uploads.append(f) or "uploaded")))
    monkeypatch.setattr(P, "to_shooting", lambda *a, **k: None)
    monkeypatch.setattr(P.screen, "read", lambda f: SimpleNamespace(kind="shooting"))
    monkeypatch.setattr(P.camset, "read", lambda f: SimpleNamespace())
    monkeypatch.setattr(P, "filled_left_of", lambda p: frozenset({"set1:0x023c"}))
    monkeypatch.setattr(P.camset, "diff", lambda a, b: [SimpleNamespace(key="set1:0x023c", before=0, after=1)])
    eyes = SimpleNamespace(attach=lambda lnk: None, grab=lambda save=False: None)
    assert P.put_start_back(SimpleNamespace(), eyes, ref) is True
    assert uploads == []

    # shootmode_run.on_start_or_exit tolerates registration-only diffs and refuses real diffs
    monkeypatch.setattr(shootmode_run, "filled_left_of", lambda p: frozenset({"set1:0x023c"}))
    monkeypatch.setattr(shootmode_run.camset, "read", lambda p: SimpleNamespace())
    monkeypatch.setattr(shootmode_run.camset, "diff", lambda a, b: [SimpleNamespace(key="set1:0x023c")])
    shootmode_run.on_start_or_exit(SimpleNamespace(), got_dat, ref)
    monkeypatch.setattr(shootmode_run.camset, "diff", lambda a, b: [SimpleNamespace(key="global:0x0100")])
    with pytest.raises(SystemExit, match="1 records differ"):
        shootmode_run.on_start_or_exit(SimpleNamespace(), got_dat, ref)


def test_table_walk_single_slot_dialog_right_on_row_and_columns(monkeypatch):
    """Item #3: table_walk.explore accepts dialog/other choosers on right, handles landing on another cell, uses
    right_on_row after exit, and set_table_cell works when older tables.json lacks 'columns'."""
    g = table_walk.Grid(("cell", 464, 120))
    state = {"kind": "table", "pos": ("cell", 464, 120), "phase": 0}
    reentered = []
    monkeypatch.setattr(table_walk, "pos_of", lambda s: state["pos"] if state["kind"] == "table" else None)
    monkeypatch.setattr(table_walk, "place", lambda c: ("menu", 1) if state["kind"] == "menu" else ("table", state["pos"]))
    monkeypatch.setattr(table_walk, "same_place", lambda a, b: a == b)
    monkeypatch.setattr(table_walk, "right_on_row", lambda c, n: (reentered.append(n), state.update(kind="table", pos=("cell", 464, 174))))

    class SingleCam:
        def __init__(self):
            self.frame = SimpleNamespace(path=Path("00001.png"), image=None)

        def read(self):
            return SimpleNamespace(kind=state["kind"])

        def press(self, key):
            if state["kind"] == "table" and state["pos"] == ("cell", 464, 120):
                if key == "right":
                    state["kind"] = "dialog"
                elif key == "left":
                    state["kind"] = "menu"
                elif key == "down":
                    state["pos"] = ("cell", 464, 174)
            elif state["kind"] == "table" and state["pos"] == ("cell", 464, 174):
                if key == "up":
                    state["pos"] = ("cell", 464, 120)
            elif state["kind"] == "dialog" and key == "menu":
                state["kind"], state["pos"] = "table", ("cell", 464, 174)

    table_walk.explore(SingleCam(), g, row_place=("menu", 1), name="Image Quality Settings")
    assert reentered == ["Image Quality Settings"]
    assert g.moves[(("cell", 464, 120), "right")] == ("opens",)
    assert g.moves[(("cell", 464, 120), "left")] == ("exit",)
    assert ("cell", 464, 174) in g.seen

    # set_table_cell falls back to cell positions when tables.json entry omits "columns"
    monkeypatch.setattr(
        proving_tables,
        "_table_entry",
        lambda name: {
            "path": ["Image Quality Settings"],
            "screen": "table",
            "commit": "ok",
            "cells": [
                {"pos": [464, 120], "row_label": "File Format", "col_label": "SLOT 1", "opens": "list", "options": [{"label": "RAW"}]}
            ],
        },
    )
    seen_cols = []

    class FakeCellCam:
        def __init__(self):
            self.frame = SimpleNamespace(path=Path("00001.png"), image=None)

        def read(self):
            return SimpleNamespace(kind="table")

        def press(self, k):
            pass

    monkeypatch.setattr(proving_tables, "to_cell", lambda c, pos, columns=None: seen_cols.append(columns))
    with pytest.raises(proving_tables.Failed, match="opened table, not a list"):
        proving_tables.set_table_cell(FakeCellCam(), [], {}, "Image Quality Settings", "File Format", "RAW", lambda *a: None)
    assert seen_cols == [[464]]


def test_prove_run_tables_info_ok_without_rows_and_with_alias(tmp_path, monkeypatch):
    """Item #8b: prove_run accepts --tables --info-ok without --rows and with tables.json alias keys."""
    tables_file = tmp_path / "tables.json"
    tables_file.write_text(
        json.dumps({"Custom Key/Dial Set. (movie)": {"path": ["Custom Key/Dial Set."], "screen": "keyset", "cells": []}}),
        encoding="utf-8",
    )
    map_file = tmp_path / "map.json"
    map_file.write_text(json.dumps({"rows": [{"path": ["Custom Key/Dial Set."]}]}), encoding="utf-8")

    seen = []
    monkeypatch.setattr(P.proving.base, "MAP", P.proving.base.MAP)
    monkeypatch.setattr(P.proving.base, "TABLES", P.proving.base.TABLES)
    monkeypatch.setattr(P.proving.checklists, "INFO_OK", dict(P.proving.checklists.INFO_OK))
    monkeypatch.setattr(P, "definition", lambda: {"settings": [{"row": ["Custom Key/Dial Set."]}]})
    monkeypatch.setattr(P.models, "current", lambda r: "ILCE-7M5_fw2.00")
    monkeypatch.setattr(P, "Run", lambda name: SimpleNamespace(dir=tmp_path / name, root=tmp_path))
    monkeypatch.setattr(P, "_run_main", lambda a, net, al, sets, body: seen.append((list(P.proving.checklists.INFO_OK.keys()), a.rows)) or 0)

    for argv in (
        ["prove_run.py", "--tables", "--info-ok", "Custom Key/Dial Set.=In the next setting screen press a button"],
        [
            "prove_run.py",
            "--tables",
            "--rows",
            "Custom Key/Dial Set. (movie)",
            "--info-ok",
            "Custom Key/Dial Set.=In the next setting screen press a button",
        ],
    ):
        P.proving.checklists.INFO_OK.clear()
        monkeypatch.setattr(sys, "argv", [*argv, "--tables-file", str(tables_file), "--map", str(map_file)])
        assert P.main() == 0
    assert seen[0] == (["Custom Key/Dial Set."], None)
    assert seen[1] == (["Custom Key/Dial Set."], ["Custom Key/Dial Set. (movie)"])


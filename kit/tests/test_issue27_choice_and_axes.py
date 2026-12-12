"""Offline tests for Issue #27 PR 3: choice+folder submenus (Item 4) and default-proof carousel axes (Item 5)."""
import json
from pathlib import Path
import sys
from types import SimpleNamespace

import numpy as np
import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import crawl, screen  # noqa: E402
from camkit.camset import Camset, Record  # noqa: E402
from camkit.coverage import gates  # noqa: E402
import axis_walk  # noqa: E402
import crawl_run  # noqa: E402
import crawl_labels  # noqa: E402
import crawl_map  # noqa: E402
import proof_report  # noqa: E402
import prove_run  # noqa: E402
from proving import base, greyed, jobs, options, screens  # noqa: E402
from provers import mode_switch  # noqa: E402
import definition_update  # noqa: E402

ORANGE = (220, 100, 10)
WHITE = (230, 230, 230)
GREY_TXT = (120, 120, 120)
SEP = (80, 80, 80)


def _submenu_radio_img(
    *,
    count: int = 4,
    cursor: int = 0,
    selected: int | None = 1,
    grey_rows: set[int] | None = None,
    checkbox: bool = False,
) -> tuple[np.ndarray, list[tuple[int, int]]]:
    """Synthetic 640x480 submenu image matching Recognition Target / Auto Recog. Target geometry."""
    img = np.full((480, 640, 3), 24, dtype=np.uint8)
    rows: list[tuple[int, int]] = []
    pitch = 60
    for i in range(count):
        t = 45 + i * pitch
        b = t + pitch - 2
        rows.append((t, b))
        img[b, 70:530] = SEP
        if i == cursor:
            img[t + 1 : b, 56:537] = ORANGE
        cy = (t + b) // 2
        if checkbox:
            # 26x28 square checkbox outline at x=68..94 (exceeds circular radio <= 23x23 filter)
            img[cy - 14 : cy + 14, 68:94] = WHITE
            img[cy - 10 : cy + 10, 72:90] = 24
        else:
            # 18x18 circular radio outline centered at cx=80
            img[cy - 9 : cy + 9, 71:89] = WHITE
            img[cy - 6 : cy + 6, 74:86] = 24
            if selected == i:
                img[cy - 4 : cy + 4, 76:84] = ORANGE
        # Text block inside OPTION_X (x=120..360) with >150 pixels for _grey_band
        col = GREY_TXT if (grey_rows and i in grey_rows) else WHITE
        img[t + 14 : t + 36, 125:340] = col
    return img, rows


def test_sub_radios_and_drawn_grey_on_submenu_frames():
    """circular radio submenus are detected cleanly and separated from checkbox submenus; grey bands measure right."""
    img_radio, _rows = _submenu_radio_img(count=4, cursor=2, selected=1, grey_rows={2})
    s = screen.Screen(kind="submenu")
    screen._submenu(img_radio, s)
    assert s.kind == "submenu"
    assert s.features["sub_radios"] == 4
    assert s.current == 1
    assert s.bar is not None

    cam_grey = SimpleNamespace(read=lambda: s, frame=SimpleNamespace(image=img_radio, path=Path("sub.png")))
    is_grey, _lvl = screens.drawn_grey(cam_grey)
    assert is_grey is True
    assert greyed.choice_drawing(cam_grey)[0] is True
    rows_meas = screens.grey_rows(cam_grey)
    assert any(lit and g is True for _y0, _y1, lit, g, _p in rows_meas)

    # Checkbox submenu (like Auto Recog. Target) keeps sub_radios == 0 and kind == "submenu"
    img_chk, _ = _submenu_radio_img(count=4, cursor=0, selected=None, checkbox=True)
    s_chk = screen.Screen(kind="submenu")
    screen._submenu(img_chk, s_chk)
    assert s_chk.kind == "submenu"
    assert s_chk.features["sub_radios"] == 0
    assert s_chk.current is None


def test_choice_folder_crawl_map_and_proving_pipeline(tmp_path, monkeypatch):
    """Choice+folder submenus survive Crawl -> Map -> jobs -> prove -> proof_report alongside plain child rows."""
    import prove_run as pr

    img_sub, _ = _submenu_radio_img(count=3, cursor=0, selected=0)

    class SubFrame:
        def __init__(self, row, name, with_radios=True):
            self.kind = "submenu"
            self.row = row
            self.count = 3
            self.scroll = None
            self.bar = (45 + row * 60, 100 + row * 60)
            self.features = {"sub_radios": 3} if with_radios else {}
            self.signature = f"sub:{row}:{with_radios}"
            self.struct = (row, with_radios)
            self.glyphs = {}
            self.frame_path = name

    # Verify crawl_submenu captures frames & radios flag only when sub_radios > 0
    class FakeCam:
        def __init__(self, with_radios=True):
            self.idx = 0
            self.with_radios = with_radios
            self.presses = 0
            self.frame = SimpleNamespace(image=img_sub if with_radios else None, path=Path("f0.png"))

        def read(self):
            return SubFrame(self.idx, f"000{self.idx + 1}_down.png", self.with_radios)

        def press(self, key):
            self.presses += 1
            if key == "down":
                self.idx = (self.idx + 1) % 3
                self.frame.path = Path(f"000{self.idx + 1}_down.png")

    opts = ["Human", "Animal", "Bird"]

    def fake_labels(cam):
        return f"sub:{cam.read().row}:{cam.with_radios}", [{"label": o} for o in opts]

    monkeypatch.setattr(crawl, "visit_row", lambda cam, s, p, sl, e, l, path, par, **kw: crawl.RowResult(p["page"], sl, e["label"], "no response"))
    sc_radio = crawl.crawl_submenu(FakeCam(True), fake_labels, ("Recognition Target",), crawl.Place(SubFrame(0, "top.png"), None, -1), look=True)
    assert sc_radio.radios is True and sc_radio.frames == ["0001_down.png", "0002_down.png", "0003_down.png"]

    sc_plain = crawl.crawl_submenu(FakeCam(False), fake_labels, ("Folder Only",), crawl.Place(SubFrame(0, "top.png", False), None, -1), look=True)
    assert sc_plain.radios is False

    rr_radio = crawl.RowResult("Focus", 0, "Recognition Target", "submenu crawled", kind="submenu", walk=sc_radio)
    rr_plain = crawl.RowResult("Focus", 1, "Folder Only", "submenu crawled", kind="submenu", walk=sc_plain)
    s_radio = crawl_run.summary(rr_radio)
    s_plain = crawl_run.summary(rr_plain)
    assert s_radio["radios"] is True and s_radio["options"] == 3 and len(s_radio["frames"]) == 3
    assert "options" not in s_plain and "frames" not in s_plain

    yielded = list(crawl_labels.rows_with_frames([s_radio, s_plain]))
    assert [(p, len(r["frames"])) for p, r in yielded] == [(("Recognition Target",), 3)]

    # crawl_map + proving.jobs emits choice job for Recognition Target
    map_dir = tmp_path / "kit2_pass1"
    map_dir.mkdir(parents=True)
    (map_dir / "options.jsonl").write_text(
        "\n".join(
            json.dumps({
                "path": ["Recognition Target"], "kind": "submenu", "index": i,
                "ocr": lab, "vlm": {"selected": lab}, "agreed": True, "frame": f"000{i + 1}_down.png",
            })
            for i, lab in enumerate(opts)
        ) + "\n",
        encoding="utf-8",
    )
    (map_dir / "tiebreak.jsonl").write_text("", encoding="utf-8")
    built = crawl_map.build(map_dir)
    assert [r["path"] for r in built["rows"]] == [["Recognition Target"]]
    assert [o["label"] for o in built["rows"][0]["options"]] == opts

    (map_dir / "map_all.json").write_text(json.dumps(built), encoding="utf-8")
    (map_dir / "scope.json").write_text(json.dumps({"prove": [], "exclude": {}}), encoding="utf-8")
    monkeypatch.setattr(base, "MAP", map_dir / "map_all.json")
    monkeypatch.setattr(base, "PASS1", map_dir)
    monkeypatch.setattr(jobs, "reviewed_scope", lambda: map_dir / "scope.json")
    planned_jobs = jobs.jobs()
    assert len(planned_jobs) == 1 and planned_jobs[0]["kind"] == "submenu" and planned_jobs[0]["labels"] == opts

    # option_index for submenu resolves by label text even when rotated & count == len(labels)
    rotated_cam = SimpleNamespace(read=lambda: SubFrame(0, "rot.png", True), frame=SimpleNamespace(image=img_sub, path=Path("rot.png")))
    monkeypatch.setattr(options, "bar_text", lambda _c: "Animal")
    assert options.option_index(rotated_cam, ["Human", "Animal", "Bird"], kind="submenu") == 1

    # mode_switch.set_row accepts non-hardcoded submenu row when sub_radios > 0, refuses when 0
    class SwitchCam:
        def __init__(self, radios):
            self.radios = radios
            self.kind = "menu"
            self.row = 0
            self.frame = SimpleNamespace(image=None, path=Path("s.png"))
            self.run = SimpleNamespace(log=lambda *_a, **_k: None)

        def read(self):
            return SimpleNamespace(kind=self.kind, row=self.row, features={"sub_radios": self.radios} if self.radios else {}, bar=(50, 90))

        def press(self, k):
            if k == "right":
                self.kind = "submenu"
            elif k == "down":
                self.row = (self.row + 1) % 3
            elif k == "enter":
                self.kind = "menu"

    monkeypatch.setattr(mode_switch, "find", lambda *_a: None)
    monkeypatch.setattr(mode_switch, "row_refused", lambda *_a: None)
    monkeypatch.setattr(mode_switch, "bar_text", lambda c: opts[c.row])
    monkeypatch.setattr(mode_switch, "bar_names", lambda b, o, _l: b == o)
    monkeypatch.setattr(mode_switch.safety, "enter_refused", lambda *_a, **_k: "")
    sw = SwitchCam(3)
    mode_switch.set_row(sw, [], {}, ["Custom Radio Submenu"], "Bird", lambda _m: None)
    assert sw.row == 2 and sw.kind == "menu"

    with pytest.raises(mode_switch.Failed, match="not a list or a dialog, or a sidelist"):
        mode_switch.set_row(SwitchCam(0), [], {}, ["Custom Radio Submenu"], "Bird", lambda _m: None)

    # proof_report, definition_update, coverage.gates support "submenu"
    assert gates.SKIPPED_KINDS == ("list", "dialog", "submenu")
    p_put_back = {"path": ["Recognition Target"], "kind": "submenu", "index": 0, "label": "Human", "dat": "0003.DAT",
                  "base": "0001.DAT", "changes": [], "final": True}
    assert proof_report.put_back_only(p_put_back, {("Recognition Target", "0001.DAT"): 3}) is True
    assert proof_report.unfinished([{"path": ["Recognition Target"], "kind": "submenu", "index": 0, "frame": "0002.png", "changes": []}], set(), {}) == set()
    opts_map = {
        0: {"kind": "submenu", "label": "Human", "changes": [{"key": "global:0x03a3", "before": 2, "after": 0}]},
        1: {"kind": "submenu", "label": "Animal", "changes": [{"key": "global:0x03a3", "before": 0, "after": 0}]},
    }
    assert proof_report.two_labels_one_value(opts_map, {"global:0x03a3": {0, 1}}) != {}
    assert proof_report.start_lines({
        0: {"kind": "submenu", "dat": "0002.DAT", "base": "0001.DAT"},
        2: {"kind": "submenu", "dat": "0003.DAT", "base": "0001.DAT"},
    }) == {0, 2}

    run_p = tmp_path / "run_blk"
    run_p.mkdir()
    (run_p / "proofs.jsonl").write_text(
        json.dumps({"path": ["Recognition Target"], "kind": "submenu", "index": 2, "label": "Bird",
                    "applied": False, "notice": {"text": "blocked by mode"}, "frame": "g.png"}) + "\n",
        encoding="utf-8",
    )
    blk = definition_update.blocked(run_p)
    assert blk["Recognition Target"] == [("Bird", "blocked by mode")]
    assert pr.KINDS == ("list", "dialog", "fields", "sidelist", "checklist", "submenu")


def test_dialog_deep_alignment_and_unlit_field_boxes():
    """walk_dialog_deep aligns details keys by start_index; unlit_field_boxes leaves s.field/boxes/bar None."""
    # Unlit field boxes under dialog title
    img = np.full((480, 640, 3), 24, dtype=np.uint8)
    for x0, x1 in ((136, 346), (353, 563)):
        img[351:353, x0 : x1 + 1] = (140, 140, 140)
        img[404:406, x0 : x1 + 1] = (140, 140, 140)
        img[351:406, x0 : x0 + 2] = (140, 140, 140)
        img[351:406, x1 - 1 : x1 + 1] = (140, 140, 140)
    s = screen.Screen(kind="dialog")
    screen._dialog(img, s)
    assert s.field is None and s.boxes == [] and s.bar is None
    assert s.features["field_boxes"] == 2

    # walk_dialog_deep aligned to start_index != 0
    class DeepCam:
        def __init__(self):
            self.opt = 1  # opened on Continuous Shooting (1 of 3)
            self.presses = 0

        def read(self):
            slots = ["empty", "empty", "selected", "icon", "icon"] if self.opt == 0 else ["icon", "icon", "selected", "icon", "icon"]
            return screen.Screen(
                kind="dialog",
                slots=slots,
                glyphs={"up": True, "down": True, "sub_box": self.opt == 2},
                struct=(self.opt,),
                signature=f"d:{self.opt}",
            )

        def press(self, key):
            self.presses += 1
            if key == "down":
                self.opt = (self.opt + 1) % 3
            elif key == "up":
                self.opt = (self.opt - 1) % 3

    w = crawl.walk_dialog_deep(DeepCam(), None, ("Drive Mode",))
    assert w.main.start_index == 1 and len(w.main.options) == 3
    # Option 2 ("Cont. Bracket") has sub_box, so details MUST be keyed at index 2 (not shifted k=1)
    assert 2 in w.details and 1 not in w.details


def test_axis_walk_non_wrapping_single_ended_and_multi_map(tmp_path, monkeypatch):
    """axis_walk discovers single-ended/strip axes, walks left/right >12 values without truncation, and scopes _maps on collision."""
    # Single-ended strip axis at start (strip_right only)
    assert screen.has_axis_glyphs({"strip_right": True}) is True
    assert screen.has_axis_glyphs({}) is False

    # Non-wrapping 15-value axis starting in the middle (idx=5)
    vals = [f"{i}s" for i in range(15)]

    class BoundedAxisCam:
        def __init__(self, start_idx: int):
            self.idx = start_idx

        def read(self):
            return SimpleNamespace(
                kind="dialog",
                glyphs={"side_left": self.idx > 0, "side_right": self.idx < len(vals) - 1},
            )

        def press(self, key):
            if key == "right" and self.idx < len(vals) - 1:
                self.idx += 1
            elif key == "left" and self.idx > 0:
                self.idx -= 1

    for start in (0, 5, 14):
        cam = BoundedAxisCam(start)
        got = axis_walk.walk_option_axis(cam, lambda c=cam: vals[c.idx])
        assert got["values"] == vals
        assert got["wraps"] is False
        assert got["back"] == vals[start]
        assert cam.idx == start

    # Non-wrapping axis whose arrows remain drawn even at the rightmost end must not misclassify as wraps=True
    class AlwaysArrowsBoundedCam(BoundedAxisCam):
        def read(self):
            return SimpleNamespace(kind="dialog", glyphs={"side_left": True, "side_right": True})

    cam_end = AlwaysArrowsBoundedCam(len(vals) - 1)
    got_end = axis_walk.walk_option_axis(cam_end, lambda c=cam_end: vals[c.idx])
    assert got_end["values"] == vals
    assert got_end["wraps"] is False
    assert got_end["back"] == vals[-1]
    assert cam_end.idx == len(vals) - 1

    # Wrapping axis omits "wraps" key (preserves test_bracket_type exact shape)
    class WrapCam:
        def __init__(self):
            self.idx = 0

        def read(self):
            return SimpleNamespace(kind="dialog", glyphs={"side_left": True, "side_right": True})

        def press(self, key):
            self.idx = (self.idx + (1 if key == "right" else -1)) % 3

    w_cam = WrapCam()
    got_wrap = axis_walk.walk_option_axis(w_cam, lambda c=w_cam: ["Lo", "Mid", "Hi"][c.idx])
    assert got_wrap == {"values": ["Lo", "Mid", "Hi"], "rights": 3, "back": "Lo"}

    # save_axis_entry preserves Stills entry and scopes colliding Movie entry under _maps[mine]
    found = {"Focus Area": {"Tracking": {"values": ["S", "M", "L"]}}}
    axis_walk.save_axis_entry(found, "Focus Area", "Tracking", {"values": ["M", "L"], "map": "kit2_crawl_movie/map.json"}, "kit2_crawl_movie/map.json")
    assert found["Focus Area"]["Tracking"]["values"] == ["S", "M", "L"]
    assert found["_maps"]["kit2_crawl_movie/map.json"]["Focus Area"]["Tracking"]["values"] == ["M", "L"]


def test_default_proof_axis_discovery_and_non_wrapping_prove(tmp_path, monkeypatch):
    """prove_run discovers unwalked dialog axes from pass 1 shots when axes.json is absent, persists axes.json, and proves non-wrapping steps."""
    map_dir = tmp_path / "kit2_pass1"
    shots = map_dir / "shots"
    shots.mkdir(parents=True)
    frame_p = shots / "00001_down.png"
    frame_p.write_bytes(b"img")

    map_doc = {
        "rows": [
            {
                "path": ["Drive Mode"],
                "kind": "dialog",
                "options": [
                    {"index": 0, "label": "Single Shooting", "frame": "00002_down.png"},
                    {"index": 1, "label": "Self-timer(Single)", "frame": "00001_down.png"},
                ],
            },
        ],
    }
    (map_dir / "map_all.json").write_text(json.dumps(map_doc), encoding="utf-8")
    (map_dir / "scope.json").write_text(json.dumps({"prove": [], "exclude": {}}), encoding="utf-8")
    axes_path = tmp_path / "kit2_axes" / "axes.json"

    monkeypatch.setattr(base, "PASS1", map_dir)
    monkeypatch.setattr(base, "MAP", map_dir / "map_all.json")
    monkeypatch.setattr(base, "AXES", axes_path)
    monkeypatch.setattr(jobs, "reviewed_scope", lambda: map_dir / "scope.json")
    monkeypatch.setattr(jobs, "load", lambda p: SimpleNamespace(path=p))
    monkeypatch.setattr(jobs.screen, "read", lambda obj: SimpleNamespace(glyphs={"side_right": obj.path.name == "00001_down.png"}))

    discovered = jobs.axis_jobs()
    assert len(discovered) == 1
    job = discovered[0]
    assert job["path"] == ["Drive Mode"] and job["option"] == "Self-timer(Single)" and job["values"] is None
    assert jobs.planned(job) == {"discover"}

    # Inline walk + non-wrapping proof in prove_axis_row
    timer_vals = ["Self-timer(Single): 2 Sec", "Self-timer(Single): 5 Sec", "Self-timer(Single): 10 Sec"]

    class BoundedCarouselCam:
        def __init__(self):
            self.where = "row"
            self.opt = 0
            self.val = 1  # starts on "5 Sec" (middle of non-wrapping axis)
            self.saved_val = 1
            self.saved_opt = 0
            self.n = 0
            self.keys = []
            self.frame = SimpleNamespace(path=Path("0000_row.png"), image=np.zeros((480, 640, 3), dtype=np.uint8))

        def read(self):
            if self.where == "row":
                return SimpleNamespace(kind="menu", row=2, bar=(100, 150))
            return SimpleNamespace(
                kind="dialog",
                glyphs={"side_left": self.val > 0, "side_right": self.val < len(timer_vals) - 1},
            )

        def press(self, key):
            self.keys.append(key)
            self.n += 1
            self.frame.path = Path(f"{self.n:05d}_{key}.png")
            if self.where == "row" and key == "right":
                self.where, self.opt, self.val = "dialog", self.saved_opt, self.saved_val
            elif self.where == "dialog":
                if key == "menu":
                    self.where, self.val = "row", self.saved_val
                elif key == "down":
                    self.opt = (self.opt + 1) % 2
                elif key == "up":
                    self.opt = (self.opt - 1) % 2
                elif key == "right" and self.opt == 1 and self.val < len(timer_vals) - 1:
                    self.val += 1
                elif key == "left" and self.opt == 1 and self.val > 0:
                    self.val -= 1
                elif key == "enter":
                    self.where, self.saved_opt, self.saved_val = "row", self.opt, self.val

    cam = BoundedCarouselCam()
    run_dir = tmp_path / "run_axis"
    dat_dir = run_dir / "dat"
    dat_dir.mkdir(parents=True)
    start_p = dat_dir / "00001_before.DAT"
    start_p.write_bytes(b"0:1")
    dl_n = [0]

    def fake_title(c):
        return timer_vals[c.val] if c.opt == 1 else "Single Shooting"

    class FakeLink:
        def download(self, tag):
            dl_n[0] += 1
            p = dat_dir / f"{dl_n[0] + 1:05d}_{tag}.DAT"
            p.write_bytes(f"{cam.saved_opt}:{cam.saved_val}".encode())
            return p

    monkeypatch.setattr(prove_run, "axis_title", fake_title)
    monkeypatch.setattr(prove_run, "carousel_labels", lambda _p: [])
    monkeypatch.setattr(prove_run, "axis_at", lambda c, vs, _l: vs.index(timer_vals[c.val]) if c.opt == 1 else None)
    monkeypatch.setattr(prove_run, "axis_reading", lambda c, vs: (vs.index(timer_vals[c.val]), {"read_by": "test"}))
    monkeypatch.setattr(prove_run, "vlm_option", lambda _c: "x")
    monkeypatch.setattr(prove_run, "later", lambda f, *a: ("future", f(*a)))
    monkeypatch.setattr(prove_run, "settled", lambda x: x[1])
    monkeypatch.setattr(prove_run, "enter_chosen", lambda c, ev, _n: (c.frame.path.name, ev[1], ev[2]) if c.press("enter") is None else None)
    monkeypatch.setattr(prove_run, "after_ok", lambda c, _n, **_k: SimpleNamespace(notice=None, refused=False))
    monkeypatch.setattr(prove_run, "after_download", lambda *_a: None)
    monkeypatch.setattr(prove_run, "to_row", lambda *_a: None)
    monkeypatch.setattr(prove_run, "place", lambda _c: (0, 2))
    monkeypatch.setattr(prove_run, "same_place", lambda a, b: a == b)
    monkeypatch.setattr(prove_run, "changes_of", lambda chs: [
        {"key": ch.key, "before": ch.before.decode(), "after": ch.after.decode()} for ch in chs
    ])
    monkeypatch.setattr(prove_run.camset, "read", lambda p: Camset("T", "", [{1: Record(1, 1, 1, p.read_bytes(), 0)}]))
    monkeypatch.setattr(prove_run.camset, "diff", lambda a, b: [SimpleNamespace(key="global:0x0001", before=a.get(0, 1).raw, after=b.get(0, 1).raw)] if a.get(0, 1).raw != b.get(0, 1).raw else [])
    monkeypatch.setattr(prove_run.greyed, "NEVER_ENTER", False)
    monkeypatch.setattr(axis_walk, "title_settled", lambda _c: None)
    # Force axis_title via cam in axis_walk when called inside prove_axis_row
    monkeypatch.setattr(prove_run, "axis_title", fake_title)

    out_lines = []

    class Out:
        def write(self, s):
            out_lines.append(json.loads(s))

        def flush(self):
            pass

    prove_run.prove_axis_row(cam, FakeLink(), SimpleNamespace(dir=run_dir), job, start_p, Out(), top=(0, 0))
    assert axes_path.exists()
    saved_axes = json.loads(axes_path.read_text(encoding="utf-8"))
    assert saved_axes["Drive Mode"]["Self-timer(Single)"]["wraps"] is False
    assert saved_axes["Drive Mode"]["Self-timer(Single)"]["values"] == timer_vals
    assert [ln["label"] for ln in out_lines] == [
        "Self-timer(Single): 2 Sec",
        "Self-timer(Single): 10 Sec",
        "Self-timer(Single): 5 Sec",
    ]
    assert out_lines[-1]["final"] is True and out_lines[-1]["changes"] == []
    # Re-reading axis_jobs now uses persisted non-wrapping entry instead of discover=True
    resumed = jobs.axis_jobs()
    assert len(resumed) == 1 and resumed[0]["values"] == timer_vals and resumed[0]["wraps"] is False
    assert jobs.planned(resumed[0]) == {0, 1, 2}

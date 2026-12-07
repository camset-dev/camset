"""The pure parts of filter_run --untick: no camera, made-up screen states."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "provers"))
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import filter_run as fr  # noqa: E402


def test_box_column_state():
    # the square on a box: focus rows, a row, no bar across it (boxes empty)
    assert fr.box_column_state("checklist", "rows", 4, [], ["empty"] * 4 + ["ticked", "empty"]) is True
    assert fr.box_column_state("checklist", "rows", 2, [], ["empty"] * 4 + ["ticked", "empty"]) is False
    # the value column: a bar across the row
    assert fr.box_column_state("checklist", "rows", 4, [(20, 600)], ["empty"] * 4 + ["ticked"]) is None
    assert fr.box_column_state("list", "rows", 4, [], ["ticked"] * 5) is None
    assert fr.box_column_state("checklist", "button", None, [], ["empty"]) is None
    assert fr.box_column_state("checklist", "rows", 9, [], ["empty"]) is None


def test_box_key_and_applied():
    d = {"settings": [{"key": "global:0x1294", "name": "Playback Filter Condition: Protect (box)"},
                      {"key": "global:0x12be", "name": "Playback Filter Condition: Protect never set"}]}
    assert fr.box_key(d, "Protect") == "global:0x1294"
    assert fr.box_key(d, "Rating") is None
    ch = [{"key": "global:0x1294", "before": 1, "after": 0}, {"key": "global:0x12be", "before": 0, "after": 1}]
    assert fr.untick_applied(ch, "global:0x1294")
    assert not fr.untick_applied(ch[1:], "global:0x1294")
    assert not fr.untick_applied([{"key": "global:0x1294", "before": 0, "after": 1}], "global:0x1294")
    assert fr.untick_applied(ch, None)


class FakeFilter:
    """Playback Filter Condition as untick_item meets it, in made-up states: the menu, the checklist with its cursor in
    the box column (a square on the box: no bar) or the value column (a bar across the row), and the chooser. Left and
    Right move between the columns; Enter in the box column ticks or unticks the box, in the value column opens the
    chooser, whose Enter chooses its option in force: the box ticked, the cursor back in the value column."""

    def __init__(self, item: int, ticked: bool, column: str = "value"):
        self.item, self.ticked, self.column, self.kind, self.n = item, ticked, column, "menu", 0
        self.keys, self.held = [], {}
        self.frame = type("F", (), {"path": Path("00000.png")})()

    def read(self):
        from types import SimpleNamespace
        slots = ["empty"] * len(fr.ITEMS)
        slots[self.item] = "ticked" if self.ticked else "empty"
        return SimpleNamespace(kind=self.kind, focus="rows", row=self.item,
                               boxes=[(20, 600)] if self.column == "value" else [], slots=slots, bar=(100, 140))

    def press(self, key):
        self.keys.append(key)
        self.n += 1
        self.frame = type("F", (), {"path": Path(f"{self.n:05d}_{key}.png")})()
        if self.kind == "checklist":
            if key == "left":
                self.column = "box"
            elif key == "right" and self.column == "box":
                self.column = "value"
            elif key in ("right", "enter") and self.column == "value":
                self.kind = "list"
            elif key == "enter":
                self.ticked = not self.ticked
            elif key == "menu":
                self.kind = "menu"
        elif self.kind == "list" and key == "enter":
            self.kind, self.column, self.ticked = "checklist", "value", True


def run_untick(monkeypatch, cam):
    """untick_item on cam with the camera's other parts made up: each download holds the box's state then."""
    import io
    from types import SimpleNamespace
    held = {}

    def download(link, name, say):
        held[name] = int(cam.ticked)
        return Path(f"{len(held):05d}_{name}.DAT")

    def diff(a, b):
        before, after = held[a.stem.split("_", 1)[1]], held[b.stem.split("_", 1)[1]]
        return [SimpleNamespace(key="global:0x0001", before=before, after=after)] if before != after else []

    def open_row(c, cycle, model):
        assert c.kind == "menu"
        c.kind = "checklist"                     # it reopens in the column used last
    monkeypatch.setattr(fr, "download", download)
    monkeypatch.setattr(fr, "after_download", lambda c, t: None)
    monkeypatch.setattr(fr, "open_row", open_row)
    monkeypatch.setattr(fr, "to_box", lambda c, i: None)
    monkeypatch.setattr(fr, "box_label", lambda c: fr.ITEMS[c.item] if c.kind == "checklist" else "")
    monkeypatch.setattr(fr, "vlm_option", lambda c: "")
    monkeypatch.setattr(fr, "camset", SimpleNamespace(read=lambda path: path, diff=diff))
    finished = []
    monkeypatch.setattr(fr, "finish_attempt", lambda run, attempt, name, notes: finished.append(name))
    out = io.StringIO()
    run = SimpleNamespace(dir=Path("kit2_made_up"))
    applied = fr.untick_item(cam, None, run, None, None, cam.item, "global:0x0001", out, lambda m: None)
    import json
    return applied, [json.loads(x) for x in out.getvalue().splitlines()], held, finished


def test_untick_item_unticks_a_ticked_box_and_proves_value_0(monkeypatch):
    protect = fr.ITEMS.index("Protect")
    cam = FakeFilter(protect, ticked=True)
    applied, lines, held, finished = run_untick(monkeypatch, cam)
    assert applied and not cam.ticked and "right" not in cam.keys, "no chooser opened: the box was ticked"
    (line,) = lines
    assert (line["label"], line["index"], line["untick"], line["applied"]) == ("Not ticked", 0, True, True)
    assert line["changes"] == [{"key": "global:0x0001", "before": 1, "after": 0}] and finished


def test_untick_item_ticks_an_unticked_box_again_from_its_chooser_first(monkeypatch):
    protect = fr.ITEMS.index("Protect")
    cam = FakeFilter(protect, ticked=False)
    applied, lines, held, finished = run_untick(monkeypatch, cam)
    assert applied and not cam.ticked
    assert list(held.values()) == [0, 1, 0], "the first download unticked, the second ticked again, the last unticked"
    (line,) = lines
    assert line["base"].endswith("untick-before2.DAT") and line["changes"][0]["before"] == 1


def test_untick_item_will_not_tick_ratings_grid_again(monkeypatch):
    import pytest
    cam = FakeFilter(fr.ITEMS.index("Rating"), ticked=False)
    with pytest.raises(fr.Failed, match="Rating"):
        run_untick(monkeypatch, cam)


def test_resolve_items_and_conditional_items():
    import pytest
    default = fr.resolve_items()
    assert "Date" not in default and "Folder" not in default
    assert "Still Image File Format" not in default
    assert "Protect" in default

    all_items = fr.resolve_items(all_items=True)
    for x in ("Date", "Folder", "Still Image File Format", "Movie File Format"):
        assert x in all_items

    assert fr.resolve_items(["Still Image File Format", "Date"]) == ["Still Image File Format", "Date"]
    with pytest.raises(SystemExit, match="unknown items"):
        fr.resolve_items(["NotAnItem"])


def test_prove_folder_stops_cleanly_on_single_folder_card(tmp_path, monkeypatch):
    import io
    import json
    import numpy as np
    from types import SimpleNamespace

    start = tmp_path / "00001_before.DAT"
    start.write_bytes(b"s")
    dl1 = tmp_path / "00002_Folder-0.DAT"
    dl1.write_bytes(b"d")

    img = np.zeros((480, 640, 3), dtype=np.uint8)
    cam = SimpleNamespace(
        frame=SimpleNamespace(path=tmp_path / "f0.png", image=img),
        hdmi=None,
        read=lambda: SimpleNamespace(kind="list", focus="rows", row=0, boxes=[], slots=[]),
    )
    keys = []
    monkeypatch.setattr(fr.live, "press", lambda c, k, **kw: keys.append(k))
    monkeypatch.setattr(fr, "text", lambda c: "Folder list")
    monkeypatch.setattr(fr.screen, "_orange", lambda im: np.ones((480, 640), dtype=bool))
    monkeypatch.setattr(fr, "_close_to_filter", lambda c, n: "back.png")
    monkeypatch.setattr(fr, "_download_array", lambda c, l, n, tag, s: ("back.png", dl1, 0.0))
    monkeypatch.setattr(fr, "_open_array_chooser", lambda *a, **k: None)
    monkeypatch.setattr(fr, "after_download", lambda *a, **k: None)
    monkeypatch.setattr(fr, "finish_attempt", lambda *a, **k: None)
    monkeypatch.setattr(fr.camset, "read", lambda p: p)
    monkeypatch.setattr(fr.camset, "diff", lambda a, b: [SimpleNamespace(key="global:0x1680", before=[0], after=[1])])
    monkeypatch.setattr(fr.time, "sleep", lambda *a, **k: None)
    cam.refresh = lambda *a, **k: None

    out = io.StringIO()
    n = fr.prove_folder(cam, None, SimpleNamespace(dir=tmp_path), [], {}, fr.ITEMS.index("Folder"), start, out, lambda m: None)
    assert n == 1
    lines = [json.loads(x) for x in out.getvalue().splitlines()]
    assert [ln["label"] for ln in lines] == ["Folder 0"]
    assert keys.count("enter") == 1


def test_prove_date_stops_cleanly_on_single_date_card(tmp_path, monkeypatch):
    import io
    import json
    import numpy as np
    from types import SimpleNamespace

    start = tmp_path / "00001_before.DAT"
    start.write_bytes(b"s")
    dl1 = tmp_path / "00002_Date-0.DAT"
    dl1.write_bytes(b"d")

    img = np.zeros((480, 640, 3), dtype=np.uint8)
    cam = SimpleNamespace(
        frame=SimpleNamespace(path=tmp_path / "d0.png", image=img),
        hdmi=None,
        read=lambda: SimpleNamespace(kind="list", focus="rows", row=0, boxes=[], slots=[]),
    )
    keys = []
    monkeypatch.setattr(fr.live, "press", lambda c, k, **kw: keys.append(k))
    monkeypatch.setattr(fr, "text", lambda c: "Date calendar")
    monkeypatch.setattr(fr, "_orange_px", lambda c: 100)
    monkeypatch.setattr(fr, "_close_to_filter", lambda c, n: "back.png")
    monkeypatch.setattr(fr, "_download_array", lambda c, l, n, tag, s: ("back.png", dl1, 0.0))
    monkeypatch.setattr(fr, "_open_array_chooser", lambda *a, **k: None)
    monkeypatch.setattr(fr, "after_download", lambda *a, **k: None)
    monkeypatch.setattr(fr, "finish_attempt", lambda *a, **k: None)
    monkeypatch.setattr(fr.camset, "read", lambda p: p)
    monkeypatch.setattr(fr.camset, "diff", lambda a, b: [SimpleNamespace(key="global:0x161c", before=[0], after=[1])])
    monkeypatch.setattr(fr.time, "sleep", lambda *a, **k: None)
    cam.refresh = lambda *a, **k: None

    out = io.StringIO()
    n = fr.prove_date(cam, None, SimpleNamespace(dir=tmp_path), [], {}, fr.ITEMS.index("Date"), start, out, lambda m: None)
    assert n == 1
    lines = [json.loads(x) for x in out.getvalue().splitlines()]
    assert [ln["label"] for ln in lines] == ["1 date selected"]


def test_prove_conditional_item_writes_proofs_under_conditional_name(tmp_path, monkeypatch):
    import io
    import json
    from types import SimpleNamespace

    start = tmp_path / "00001_before.DAT"
    start.write_bytes(b"s")
    req_dat = tmp_path / "00002_prereq.DAT"
    req_dat.write_bytes(b"p")
    opt0 = tmp_path / "00003_opt0.DAT"
    opt0.write_bytes(b"o0")
    opt1 = tmp_path / "00004_opt1.DAT"
    opt1.write_bytes(b"o1")

    state = {"step": 0, "kind": "checklist"}
    cam = SimpleNamespace(frame=SimpleNamespace(path=tmp_path / "c.png"))
    cam.read = lambda: SimpleNamespace(kind=state["kind"], focus="rows", row=0, boxes=[(20, 600)], slots=["empty"])

    def press(k):
        if k == "enter" and state["kind"] == "list":
            state["kind"] = "checklist"
        elif k == "menu":
            state["kind"] = "menu"
    cam.press = press

    list_calls = {"n": 0}

    def fake_list_labels(c):
        list_calls["n"] += 1
        return ["Still Image", "Movie"] if list_calls["n"] == 1 else ["RAW", "JPEG"]

    def fake_open_chooser(c):
        state["kind"] = "list"

    dl_seq = iter([opt0, opt1])
    link = SimpleNamespace(download=lambda tag: next(dl_seq))

    monkeypatch.setattr(fr, "open_row", lambda *a, **k: state.update(kind="checklist"))
    monkeypatch.setattr(fr, "to_box", lambda *a, **k: None)
    monkeypatch.setattr(fr, "open_chooser", fake_open_chooser)
    monkeypatch.setattr(fr, "list_labels", fake_list_labels)
    monkeypatch.setattr(fr, "move_to", lambda *a, **k: None)
    monkeypatch.setattr(fr, "bar_text", lambda c: "RAW" if list_calls["n"] == 2 else "JPEG")
    monkeypatch.setattr(fr, "later", lambda fn, c: SimpleNamespace())
    monkeypatch.setattr(fr, "settled", lambda x: "RAW")
    monkeypatch.setattr(fr, "download", lambda l, t, s: req_dat)
    monkeypatch.setattr(fr, "after_download", lambda *a, **k: None)
    monkeypatch.setattr(fr, "finish_attempt", lambda *a, **k: None)
    monkeypatch.setattr(fr.camset, "read", lambda p: p)
    monkeypatch.setattr(fr.camset, "diff", lambda a, b: [SimpleNamespace(key="global:0x1371", before=0, after=1)])
    import proving.greyed as G
    monkeypatch.setattr(G, "choice_refused", lambda *a, **k: None)

    out = io.StringIO()
    n = fr.prove_conditional_item(cam, link, SimpleNamespace(dir=tmp_path), [], {},
                                  "Still Image File Format", start, out, lambda m: None)
    assert n == 2
    lines = [json.loads(x) for x in out.getvalue().splitlines()]
    assert [ln["path"] for ln in lines] == [["Playback Filter Condition", "Still Image File Format"]] * 2
    assert [ln["label"] for ln in lines] == ["RAW", "JPEG"]
    assert lines[0]["base"] == req_dat.name


def test_filter_run_main_uses_close_screen_in_finally(tmp_path, monkeypatch):
    import contextlib
    from types import SimpleNamespace

    start = tmp_path / "before.DAT"
    start.write_bytes(b"start")
    closed = []

    monkeypatch.setattr(fr, "load_scan", lambda s: ([], {}))
    monkeypatch.setattr(fr, "check_readers", lambda: None)
    monkeypatch.setattr(fr, "eyes_from_config", lambda r: SimpleNamespace(attach=lambda l: None, close=lambda: None))
    monkeypatch.setattr(fr, "Link", lambda r: contextlib.nullcontext(SimpleNamespace()))
    monkeypatch.setattr(fr, "to_shooting", lambda *a, **k: None)
    monkeypatch.setattr(fr, "download", lambda l, t, s: start)
    monkeypatch.setattr(fr, "slow_or_exit", lambda *a, **k: None)
    monkeypatch.setattr(fr, "wait_lock", lambda *a, **k: None)
    monkeypatch.setattr(fr, "LiveCamera", lambda *a, **k: SimpleNamespace(frame=SimpleNamespace(path=tmp_path / "f.png")))
    monkeypatch.setattr(fr, "open_menu", lambda c: None)
    monkeypatch.setattr(fr, "prove_item", lambda *a, **k: (_ for _ in ()).throw(fr.Failed("nope")))
    monkeypatch.setattr(fr, "close_screen", lambda c, l: closed.append(True))
    monkeypatch.setattr(fr, "end_session", lambda *a, **k: SimpleNamespace(after=start, uploaded=False))
    monkeypatch.setattr(fr, "restore_checked", lambda *a, **k: True)
    monkeypatch.setattr(sys, "argv", ["filter_run.py", "--items", "Protect", "--scan", "fake"])
    fr.main()
    assert closed == [True]

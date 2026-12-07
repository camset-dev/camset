# SPDX-License-Identifier: MIT
"""Offline unit tests for copy_send_run button/action focus guards."""
from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.path.insert(1, str(Path(__file__).resolve().parents[1] / "provers"))
sys.path.insert(2, str(Path(__file__).resolve().parent))

import copy_send_run as csr  # noqa: E402
from camkit.frames import Frame  # noqa: E402
import test_form_screen as tfs  # noqa: E402


def test_button_or_action_focused_blocks_ok_and_cancel():
    for idx in (0, 1):
        fr = Frame(path=Path("btn.png"), t=0.0, image=tfs.draw_form(focus="button", idx=idx))
        assert csr.button_or_action_focused(fr) is True


def test_button_or_action_focused_allows_parameter_rows():
    for idx in (0, 1, 2, 3):
        fr = Frame(path=Path("row.png"), t=0.0, image=tfs.draw_form(focus="rows", idx=idx))
        assert csr.button_or_action_focused(fr) is False


def test_star_grid_box_isolates_untick_when_all_start_ticked(monkeypatch):
    boxes = [True] * 6
    cam = type("Cam", (), {"frame": Frame(path=Path("grid.png"), t=0.0, image=tfs.draw_form(focus="rows", idx=0))})()

    monkeypatch.setattr(csr, "_grid_move_to", lambda _c, _name, _b: None)
    monkeypatch.setattr(csr.filter_run, "check_state", lambda _c: boxes[0])

    def fake_tick(_c, _name, idx):
        boxes[idx] = not boxes[idx]
        return boxes[idx]

    monkeypatch.setattr(csr, "_grid_tick", fake_tick)

    exp = None
    for b in range(6):
        exp = csr._prove_star_grid_box(cam, "Copy > Target Img (Rating)", b, exp)
        assert exp is False
        assert boxes == [i != b for i in range(6)]


def test_grid_move_to_recovers_after_double_step():
    screen_state = type("State", (), {"kind": "checklist", "focus": "rows", "row": 0})
    pressed = []

    class FakeCam:
        frame = Frame(path=Path("grid.png"), t=0.0, image=tfs.draw_form(focus="rows", idx=0))

        def read(self):
            return screen_state

        def press(self, key):
            pressed.append(key)
            # Simulate a 2-step skip from box 2 straight to box 4 on down, then clean recovery via up to box 3.
            if key == "down":
                screen_state.row = 4 if screen_state.row == 2 else screen_state.row + 1
            elif key == "up":
                screen_state.row = max(0, screen_state.row - 1)

    csr._grid_move_to(FakeCam(), "Copy > Target Img (Rating)", 3)
    assert screen_state.row == 3
    assert pressed == ["down", "down", "down", "up"]


def test_row_key_tolerates_icon_paren_spacing():
    assert csr._row_key("Target Movie ( S") == csr._row_key("Target Movie (S)")


def test_normalize_form_label():
    assert csr._normalize_form_label("  Target Movie ( S ") == "Target Movie (S)"
    assert csr._normalize_form_label("Target Movie (S") == "Target Movie (S)"
    assert csr._normalize_form_label("Target Movie (S)") == "Target Movie (S)"
    assert csr._normalize_form_label("Target Group") == "Target Group"


def test_prove_list_field_advances_base_and_revisits_unchanged(monkeypatch, tmp_path):
    labels = ["All", "Only (S)"]
    state = {"idx": 1, "active": 0, "seq": 0, "kind": "list"}

    class FakeCam:
        frame = Frame(path=tmp_path / "f.png", t=0.0, image=tfs.draw_form(focus="rows", idx=0))
        hdmi = None

        def read(self):
            return type("S", (), {"kind": state["kind"], "at_start": state["idx"] == 0, "at_end": state["idx"] == 1})()

        def press(self, key):
            if key == "up":
                state["idx"] = max(0, state["idx"] - 1)
            elif key == "down":
                state["idx"] = min(1, state["idx"] + 1)
            elif key == "enter":
                state["active"] = state["idx"]
                state["kind"] = "form"

    monkeypatch.setattr(csr.filter_run, "list_labels", lambda _c: list(labels))
    monkeypatch.setattr(csr.filter_run, "finish_attempt", lambda *_a, **_k: None)
    monkeypatch.setattr(csr, "bar_text", lambda _c: labels[state["idx"]])
    monkeypatch.setattr(csr, "later", lambda *_a: "later")
    monkeypatch.setattr(csr, "choice_refused", lambda *_a: None)
    monkeypatch.setattr(csr.camset, "read", lambda p: {"val": int(Path(p).stem.split("_")[-1])})
    monkeypatch.setattr(csr.camset, "diff", lambda a, b: [] if a["val"] == b["val"]
                        else [type("C", (), {"key": "global:0x12c6", "before": a["val"], "after": b["val"]})()])

    seen_calls = []

    def fake_record(_cam, _link, base, base_path, *_a, idx, tag, **_k):
        state["seq"] += 1
        dat = tmp_path / f"{state['seq']}_{state['active']}.DAT"
        dat_cs = {"val": state["active"]}
        ch = csr.camset.diff(base, dat_cs)
        seen_calls.append((idx, tag, base["val"], dat_cs["val"], Path(base_path).name, [c.after for c in ch]))
        return dat, dat_cs, {c.key for c in ch}

    monkeypatch.setattr(csr, "_record_form_choice", fake_record)

    def reopen():
        state["idx"] = state["active"]
        state["kind"] = "list"

    start_path = tmp_path / "0_0.DAT"
    start_cs = csr.camset.read(start_path)
    out = type("Out", (), {"write": lambda self, _x: None, "flush": lambda self: None})()
    run = type("Run", (), {"dir": tmp_path / "run"})()
    run.dir.mkdir()
    count, written, final_cs, final_path = csr._prove_list_field(
        FakeCam(), None, run, reopen, menu_path=["Copy"], field_label="Target Movie (S)",
        root_name="Copy", base=start_cs, base_path=start_path, out=out, say=lambda _m: None,
        row_idx=3, return_kind="form", tag_prefix="copy",
    )
    assert count == 3
    assert written == {"global:0x12c6"}
    assert [c[:4] for c in seen_calls] == [
        (0, "copy-3-0", 0, 0),
        (1, "copy-3-1", 0, 1),
        (0, "copy-3-0-revisit", 1, 0),
    ]
    assert final_cs == {"val": 0}
    assert final_path.name == "3_0.DAT"


def test_record_form_choice_writes_checklist_and_boxes(monkeypatch, tmp_path):
    import io
    import json

    class FakeLink:
        pass

    class FakeCam:
        frame = Frame(path=tmp_path / "row.png", t=0.0, image=tfs.draw_form(focus="rows", idx=0))
        hdmi = None

        def read(self):
            return type("S", (), {"kind": "menu"})()

    monkeypatch.setattr(csr.live, "press", lambda *_a, **_k: None)
    monkeypatch.setattr(csr, "to_shooting", lambda *_a, **_k: None)
    dat_path = tmp_path / "00010_dat.DAT"
    monkeypatch.setattr(csr.filter_run, "download", lambda *_a, **_k: dat_path)
    monkeypatch.setattr(csr.camset, "read", lambda p: {"val": 0 if "before" in Path(p).name else 1})
    monkeypatch.setattr(csr.camset, "diff", lambda a, b: [
        type("C", (), {"key": "global:0x1299", "before": a["val"], "after": b["val"]})()
    ])
    monkeypatch.setattr(csr, "after_download", lambda *_a, **_k: None)

    buf = io.StringIO()
    dat, dat_cs, ch_keys = csr._record_form_choice(
        FakeCam(), FakeLink(), {"val": 0}, tmp_path / "00001_before.DAT",
        ["Copy"], "Target Img (Rating)", "Copy", "Copy > Target Img (Rating)", buf, lambda _m: None,
        idx=0, label="★", shown="★", chosen="00002_enter.png", seen="★", attempt="att1", tag="copy-2-0-a",
        kind="checklist", extra={"boxes": [{"box": 0, "label": "★", "ticked": True}], "grid_box": 0, "ticked": True},
    )
    row = json.loads(buf.getvalue())
    assert dat == dat_path and dat_cs == {"val": 1} and ch_keys == {"global:0x1299"}
    assert row["kind"] == "checklist"
    assert row["boxes"] == [{"box": 0, "label": "★", "ticked": True}]
    assert row["ticked"] is True


def test_is_safe_send_pref_rejects_actions_and_allows_preferences():
    for bad in ("Send", "1Send", "Reset Transfer Status", "Pairing", "OK", "Cancel", "Connect"):
        assert csr.is_safe_send_pref(bad) is False
    for good in ("Size of Sending Image", "RAW+J/H Send Target", "Px Sending Target", "Movie with Shot Mark"):
        assert csr.is_safe_send_pref(good) is True


def test_is_safe_execute_filter_button():
    for bad in ("", "Cancel Filter", "Reset Condition", "Delete", "Format", "OK"):
        assert csr.is_safe_execute_filter_button(bad) is False
    assert csr.is_safe_execute_filter_button("Execute Filter") is True
    assert csr.is_safe_execute_filter_button("Execute Fi1ter") is True


def test_prereq_parse_sets_and_context_in_record_form_choice(monkeypatch, tmp_path):
    import io
    import json
    import pytest

    sets = csr.prereq.parse_sets(["Image Order=Folder Order"])
    assert sets == [(["Image Order"], "Folder Order")]
    assert csr.prereq.format_context(sets, given=None) == "Image Order = Folder Order"
    with pytest.raises(SystemExit):
        csr.prereq.parse_sets(["Language=English"])
    with pytest.raises(SystemExit):
        csr.prereq.parse_sets(["Audio Signal Volume=Off"])

    class FakeLink:
        pass

    class FakeCam:
        frame = Frame(path=tmp_path / "row.png", t=0.0, image=tfs.draw_form(focus="rows", idx=0))
        hdmi = None

        def read(self):
            return type("S", (), {"kind": "menu"})()

    monkeypatch.setattr(csr.live, "press", lambda *_a, **_k: None)
    monkeypatch.setattr(csr, "to_shooting", lambda *_a, **_k: None)
    dat_path = tmp_path / "00010_dat.DAT"
    monkeypatch.setattr(csr.filter_run, "download", lambda *_a, **_k: dat_path)
    monkeypatch.setattr(csr.camset, "read", lambda p: {"val": 0 if "before" in Path(p).name else 1})
    monkeypatch.setattr(csr.camset, "diff", lambda a, b: [
        type("C", (), {"key": "global:0x12c4", "before": a["val"], "after": b["val"]})()
    ])
    monkeypatch.setattr(csr, "after_download", lambda *_a, **_k: None)

    buf = io.StringIO()
    csr._record_form_choice(
        FakeCam(), FakeLink(), {"val": 0}, tmp_path / "00001_before.DAT",
        ["Copy"], "Target Group", "Copy", "Copy > Target Group", buf, lambda _m: None,
        idx=1, label="This Folder", shown="This Folder", chosen="00002_enter.png", seen="This Folder",
        attempt="att2", tag="copy-0-1", context="Image Order = Folder Order",
    )
    row = json.loads(buf.getvalue())
    assert row["context"] == "Image Order = Folder Order"

    buf_no_ctx = io.StringIO()
    csr._record_form_choice(
        FakeCam(), FakeLink(), {"val": 0}, tmp_path / "00001_before.DAT",
        ["Copy"], "Target Group", "Copy", "Copy > Target Group", buf_no_ctx, lambda _m: None,
        idx=0, label="This Date", shown="This Date", chosen="00002_enter.png", seen="This Date",
        attempt="att3", tag="copy-0-0",
    )
    assert "context" not in json.loads(buf_no_ctx.getvalue())


def test_apply_playback_filter_refuses_cancel_when_right_stays_unsafe(monkeypatch, tmp_path):
    import pytest

    class FakeCam:
        frame = Frame(path=tmp_path / "f.png", t=0.0, image=tfs.draw_form(focus="rows", idx=0))

        def read(self):
            return type("S", (), {"kind": "checklist", "focus": "button", "at_start": True, "at_end": False})()

        def press(self, _key):
            pass

    monkeypatch.setattr(csr, "open_menu", lambda _c: None)
    monkeypatch.setattr(csr.filter_run, "open_row", lambda *_a: None)
    monkeypatch.setattr(csr.filter_run, "to_box", lambda *_a: None)
    monkeypatch.setattr(csr.filter_run, "open_chooser", lambda _c: None)
    monkeypatch.setattr(csr.filter_run, "list_labels", lambda _c: ["Still Image"])
    monkeypatch.setattr(csr, "_list_to_index", lambda *_a: None)
    monkeypatch.setattr(csr, "bar_text", lambda _c: "Still Image")
    monkeypatch.setattr(csr, "choice_refused", lambda *_a: None)
    monkeypatch.setattr(csr.filter_run, "focused_button", lambda _c: "Cancel Filter")

    # Swap read() to list briefly inside chooser then back to checklist button.
    reads = [type("S", (), {"kind": "list", "focus": "rows", "at_start": True, "at_end": True})(),
             type("S", (), {"kind": "checklist", "focus": "rows"})(),
             type("S", (), {"kind": "checklist", "focus": "button"})()]
    FakeCam.read = lambda self: reads.pop(0) if reads else type("S", (), {"kind": "checklist", "focus": "button"})()

    with pytest.raises(csr.Failed, match="refusing button"):
        csr._apply_playback_filter(FakeCam(), None, None, None, None, tmp_path / "start.DAT", lambda _m: None)


def _buttons_fake_cam(tmp_path, title: str, options: list[str], *, after_enter: str | list[str] = "playback",
                      initial_row: int = 0):
    """Build a fake LiveCamera simulating menu + a 'buttons' screen with explicit row/press tracking."""
    img = tfs.draw_form(focus="rows", idx=0)

    class State:
        def __init__(self, kind, row=None):
            self.kind = kind
            self.row = row
            self.count = len(options)
            self.rows = [(176, 231), (250, 305)] if self.count == 2 else [(176 + 70 * i, 231 + 70 * i) for i in range(self.count)]
            self.boxes = [(96, 543)] * self.count
            self.bar = (100, 140)
            self.page = 0
            self.tab = 0

        def __eq__(self, other):
            return isinstance(other, State) and (self.kind, self.row) == (other.kind, other.row)

    outcomes = [after_enter] if isinstance(after_enter, str) else list(after_enter)

    class FakeRun:
        def __init__(self):
            self.dir = tmp_path / "run"
            self.dir.mkdir(exist_ok=True)
            self.logged = []

        def log(self, kind, **kw):
            self.logged.append((kind, kw))

    class FakeCam:
        def __init__(self):
            self.kind = "menu"
            self.row = initial_row
            self.frame = Frame(path=tmp_path / "f.png", t=0.0, image=img)
            self.hdmi = None
            self.run = FakeRun()
            self.answer_once = None
            self.screen = State("menu", 0)
            self.presses = []
            self.enter_answers = []

        def read(self):
            self.screen = State(self.kind, self.row if self.kind == "buttons" else None)
            return self.screen

        def refresh(self, _tag):
            return self.read()

        def press(self, key):
            ans = self.answer_once
            self.answer_once = None
            self.presses.append(key)
            if key == "right" and self.kind == "menu":
                self.kind = "buttons"
            elif key == "menu" and self.kind in ("buttons", "notice"):
                self.kind = "menu"
            elif key == "down" and self.kind == "buttons":
                self.row = min(len(options) - 1, self.row + 1)
            elif key == "up" and self.kind == "buttons":
                self.row = max(0, self.row - 1)
            elif key == "enter" and self.kind == "buttons":
                self.enter_answers.append((options[self.row], ans))
                nxt = outcomes.pop(0) if outcomes else "playback"
                self.kind = nxt

    return FakeCam()


def _patch_buttons_readers(monkeypatch, cam, title: str, options: list[str], *, body: str | None = None,
                           full: str | None = None):
    import mode_switch

    def fake_lit(_img, _path):
        return options[cam.row] if cam.kind == "buttons" else title

    fake_lines = object()
    monkeypatch.setattr(mode_switch, "lit_text", fake_lit)
    monkeypatch.setattr(mode_switch.ocr, "read", lambda paths: {paths[0]: fake_lines})
    monkeypatch.setattr(mode_switch.ocr, "text_in",
                        lambda _lines, box: title if box[3] <= 60 else (body if body is not None else " ".join(options)))
    monkeypatch.setattr(mode_switch, "text",
                        lambda _cam: full if full is not None else f"{title} {' '.join(options)}")
    monkeypatch.setattr(mode_switch.screen, "same_state", lambda a, b: (a.kind, a.row) == (b.kind, b.row))
    return mode_switch


def test_set_row_handles_allowlisted_buttons_row_and_refuses_others(monkeypatch, tmp_path):
    import pytest

    options = ["All Slots", "Follow PB Settings"]
    cam = _buttons_fake_cam(tmp_path, "Disp Set of Multi Media", options, after_enter="playback")
    ms = _patch_buttons_readers(monkeypatch, cam, "Disp Set of Multi Media", options,
                                full="Disp Set of Multi Media All Slots Follow PB Settings ? MENU")
    monkeypatch.setattr(ms, "find", lambda c, cy, m, lbl: None)
    monkeypatch.setattr(ms, "row_refused", lambda c, p: None)

    ms.set_row(cam, None, None, ["Disp Set of Multi Media"], "Follow PB Settings", lambda _m: None)
    assert cam.kind == "playback"
    assert cam.enter_answers == [("Follow PB Settings", "Disp Set of Multi Media = Follow PB Settings")]

    # Non-allowlisted row opening 'buttons' must be refused.
    other = _buttons_fake_cam(tmp_path, "Custom Grid", ["9 Tiles", "30 Tiles"])
    _patch_buttons_readers(monkeypatch, other, "Custom Grid", ["9 Tiles", "30 Tiles"])
    with pytest.raises(ms.Failed, match="not a list or a dialog"):
        ms.set_row(other, None, None, ["Custom Grid"], "30 Tiles", lambda _m: None)

    # '?' above footer refuses Enter on choose_in_buttons.
    q_cam = _buttons_fake_cam(tmp_path, "Disp Set of Multi Media", options)
    _patch_buttons_readers(monkeypatch, q_cam, "Disp Set of Multi Media", options,
                           body="Change setting? All Slots Follow PB Settings")
    q_cam.kind = "buttons"
    with pytest.raises(ms.Failed, match="shows '\\?' above footer"):
        ms.choose_in_buttons(q_cam, ["Disp Set of Multi Media"], "All Slots")

    # Confirmation word refuses Enter on choose_in_buttons.
    c_cam = _buttons_fake_cam(tmp_path, "Disp Set of Multi Media", options)
    _patch_buttons_readers(monkeypatch, c_cam, "Disp Set of Multi Media", options,
                           body="Reset setting All Slots", full="Initialize settings All Slots")
    c_cam.kind = "buttons"
    with pytest.raises(ms.Failed, match="reads as confirmation"):
        ms.choose_in_buttons(c_cam, ["Disp Set of Multi Media"], "All Slots")


def test_prove_buttons_proves_both_options_and_revisits_starting_option(monkeypatch, tmp_path):
    import io
    import json

    options = ["All Slots", "Follow PB Settings"]
    cam = _buttons_fake_cam(tmp_path, "Disp Set of Multi Media", options, after_enter="playback")
    ms = _patch_buttons_readers(monkeypatch, cam, "Disp Set of Multi Media", options)
    monkeypatch.setattr(csr, "open_menu", lambda c: setattr(c, "kind", "menu"))
    monkeypatch.setattr(csr, "find", lambda c, cy, m, lbl: None)
    monkeypatch.setattr(csr, "later", lambda *_a: "later")
    monkeypatch.setattr(csr, "settled", lambda v: v)
    left_playback = []
    monkeypatch.setattr(csr, "leave_playback", lambda lk, hdmi: left_playback.append(True))
    monkeypatch.setattr(csr, "to_shooting", lambda lk, hdmi, why: setattr(cam, "kind", "shooting"))
    monkeypatch.setattr(csr, "after_download", lambda c, done: None)
    monkeypatch.setattr(csr.filter_run, "finish_attempt", lambda *_a, **_k: None)
    monkeypatch.setattr(ms.screen, "same_state", lambda a, b: (a.kind, a.row) == (b.kind, b.row))

    state = {"active": 0, "seq": 0}
    orig_press = cam.press

    def tracked_press(key):
        orig_press(key)
        if key == "enter":
            state["active"] = cam.row
        elif key == "right":
            cam.row = state["active"]

    cam.press = tracked_press

    def fake_download(_lk, tag, _say):
        state["seq"] += 1
        p = tmp_path / f"{state['seq']:05d}_{tag}_{state['active']}.DAT"
        p.write_bytes(b"x")
        return p

    monkeypatch.setattr(csr.filter_run, "download", fake_download)
    monkeypatch.setattr(csr.camset, "read", lambda p: {"val": int(Path(p).stem.split("_")[-1])})
    monkeypatch.setattr(csr.camset, "diff", lambda a, b: [] if a["val"] == b["val"]
                        else [type("C", (), {"key": "global:0x1710", "before": a["val"], "after": b["val"]})()])

    start = tmp_path / "00001_before_0.DAT"
    start.write_bytes(b"x")
    out = io.StringIO()
    n = csr.prove_buttons(cam, None, cam.run, None, None, ["Disp Set of Multi Media"], start, out, lambda _m: None)
    rows = [json.loads(line) for line in out.getvalue().splitlines()]
    assert n == 3
    assert len(left_playback) == 3
    assert [(r["label"], r["index"], r["kind"], r["applied"]) for r in rows] == [
        ("All Slots", 0, "list", False),
        ("Follow PB Settings", 1, "list", True),
        ("All Slots", 0, "list", True),
    ]
    assert rows[1]["changes"] == [{"key": "global:0x1710", "before": 0, "after": 1}]
    assert rows[2]["changes"] == [{"key": "global:0x1710", "before": 1, "after": 0}]


def test_prove_buttons_records_notice_refusal_cleanly(monkeypatch, tmp_path):
    import io
    import json

    options = ["Slot 1", "Slot 2"]
    cam = _buttons_fake_cam(tmp_path, "Play Set of Multi. Media", options, after_enter=["playback", "notice"])
    ms = _patch_buttons_readers(monkeypatch, cam, "Play Set of Multi. Media", options)
    monkeypatch.setattr(csr, "open_menu", lambda c: setattr(c, "kind", "menu"))
    monkeypatch.setattr(csr, "find", lambda c, cy, m, lbl: None)
    monkeypatch.setattr(csr, "later", lambda *_a: "later")
    monkeypatch.setattr(csr, "settled", lambda v: v)
    monkeypatch.setattr(csr, "leave_playback", lambda lk, hdmi: None)
    monkeypatch.setattr(csr, "to_shooting", lambda lk, hdmi, why: setattr(cam, "kind", "shooting"))
    monkeypatch.setattr(csr, "after_download", lambda c, done: None)
    monkeypatch.setattr(csr.filter_run, "finish_attempt", lambda *_a, **_k: None)
    monkeypatch.setattr(ms.screen, "same_state", lambda a, b: (a.kind, a.row) == (b.kind, b.row))

    notices = []
    monkeypatch.setattr(csr.live, "text_of", lambda _c: "Insert a memory card in Slot 2.")
    monkeypatch.setattr(csr.live, "leave_notice", lambda c: (notices.append(True), setattr(c, "kind", "buttons")))

    p = tmp_path / "00002_btn-0.DAT"
    p.write_bytes(b"x")
    monkeypatch.setattr(csr.filter_run, "download", lambda _lk, tag, _say: p)
    monkeypatch.setattr(csr.camset, "read", lambda _p: {"val": 0})
    monkeypatch.setattr(csr.camset, "diff", lambda a, b: [])

    start = tmp_path / "00001_before.DAT"
    start.write_bytes(b"x")
    out = io.StringIO()
    n = csr.prove_buttons(cam, None, cam.run, None, None, ["Play Set of Multi. Media"], start, out, lambda _m: None)
    rows = [json.loads(line) for line in out.getvalue().splitlines()]
    assert n == 2
    assert len(notices) == 1
    assert rows[0]["applied"] is False
    assert rows[1]["applied"] is False
    assert rows[1]["notice"] == "Insert a memory card in Slot 2."


def test_copy_send_main_passes_in_mode_to_prereq(tmp_path, monkeypatch):
    import contextlib
    from types import SimpleNamespace

    seen = {}
    start = tmp_path / "start.DAT"
    start.write_bytes(b"x")
    monkeypatch.setattr(csr.prereq, "parse_sets", lambda s: [(["G"], "V")])

    def fake_apply(cam, link, hdmi, cycle, model, s_path, sets, mode=None):
        seen["mode"] = mode
        return s_path

    monkeypatch.setattr(csr.prereq, "apply_sets", fake_apply)
    monkeypatch.setattr(csr, "load_scan", lambda s: ([], {}))
    monkeypatch.setattr(csr, "eyes_from_config", lambda r: SimpleNamespace())
    monkeypatch.setattr(csr, "prover_session", lambda r, h: contextlib.nullcontext(
        SimpleNamespace(cam=object(), link=object(), start=start)
    ))
    monkeypatch.setattr(csr, "prove_form", lambda *a, **kw: 0)
    assert csr.main(["--in", "Movie", "--scan", "fake", "--target", "copy", "--set", "G=V"]) == 0
    assert seen["mode"] == "Movie"

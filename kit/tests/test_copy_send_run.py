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
        csr.prereq.parse_sets(["SteadyShot=Off"])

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

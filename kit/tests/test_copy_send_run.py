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


def test_is_safe_send_pref_rejects_actions_and_allows_preferences():
    for bad in ("Send", "1Send", "Reset Transfer Status", "Pairing", "OK", "Cancel", "Connect"):
        assert csr.is_safe_send_pref(bad) is False
    for good in ("Size of Sending Image", "RAW+J/H Send Target", "Px Sending Target", "Movie with Shot Mark"):
        assert csr.is_safe_send_pref(good) is True

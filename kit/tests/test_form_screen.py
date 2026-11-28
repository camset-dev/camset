# SPDX-License-Identifier: MIT
"""Pixel reader and safety tests for parameter form screens (`"form"`, e.g. Playback > Edit > Copy)."""
from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import paths, safety, screen  # noqa: E402
from camkit.frames import Frame, load  # noqa: E402

GREY_EDGE = 68
RULE_TOP = 102
RULE_BOT = 119
FILL = (170, 51, 0)
BORDER = (221, 85, 0)
WHITE = 221
A1 = paths.a1ii_root()


def _strokes(a, y0: int, y1: int, x0: int, x1: int) -> None:
    for x in range(x0, x1, 10):
        a[y0:y1, x:x + 4] = WHITE


def draw_form(*, focus: str = "button", idx: int = 0, dividers: tuple[int, ...] = (124, 173, 222, 271),
              buttons: bool = True, tabs: bool = False) -> np.ndarray:
    """Draw a synthetic Sony parameter form with parameter rows above stacked right-side OK/Cancel buttons."""
    a = np.zeros((480, 640, 3), np.uint8)
    _strokes(a, 14, 38, 20, 140)
    a[53, 5:635] = RULE_TOP
    a[426, 5:635] = RULE_BOT
    if tabs:
        a[55:420, 2:45] = (180, 40, 40)
    pitch = 49
    top0 = dividers[0] - pitch
    bands = [(top0, dividers[0]), *zip(dividers[:-1], dividers[1:], strict=True)]
    for y in dividers:
        a[y, 20:610] = GREY_EDGE
    for r_i, (t, b) in enumerate(bands):
        if focus == "rows" and r_i == idx:
            a[t + 2:b - 1, 20:610] = FILL
        _strokes(a, t + 12, b - 12, 30, 180)
        _strokes(a, t + 12, b - 12, 480, 600)
    if buttons:
        bx0, bx1 = 377, 616
        for b_i, (t, b) in enumerate(((290, 345), (356, 411))):
            if focus == "button" and b_i == idx:
                a[t:b + 1, bx0:bx1 + 1] = BORDER
                a[t + 2:b - 1, bx0 + 2:bx1 - 1] = FILL
            else:
                a[t:t + 2, bx0:bx1 + 1] = GREY_EDGE
                a[b - 1:b + 1, bx0:bx1 + 1] = GREY_EDGE
                a[t:b + 1, bx0:bx0 + 2] = GREY_EDGE
                a[t:b + 1, bx1 - 1:bx1 + 1] = GREY_EDGE
            _strokes(a, t + 14, b - 14, 460, 540)
    return a


@pytest.mark.parametrize("idx", [0, 1])
def test_form_with_button_focus(idx):
    s = screen.read(Frame(path=Path("form_btn.png"), t=0.0, image=draw_form(focus="button", idx=idx)))
    assert s.kind == "form"
    assert s.focus == "button"
    assert s.row == idx
    assert s.count == 4


@pytest.mark.parametrize("idx", [0, 1, 2, 3])
def test_form_with_row_focus(idx):
    s = screen.read(Frame(path=Path("form_row.png"), t=0.0, image=draw_form(focus="rows", idx=idx)))
    assert s.kind == "form"
    assert s.focus == "rows"
    assert s.row == idx
    assert s.count == 4


def test_form_state_differs_between_focus_positions():
    s_ok = screen.read(Frame(path=Path("a.png"), t=0.0, image=draw_form(focus="button", idx=0)))
    s_cancel = screen.read(Frame(path=Path("b.png"), t=0.0, image=draw_form(focus="button", idx=1)))
    s_row0 = screen.read(Frame(path=Path("c.png"), t=0.0, image=draw_form(focus="rows", idx=0)))
    assert not screen.same_state(s_ok, s_cancel)
    assert not screen.same_state(s_ok, s_row0)


@pytest.mark.parametrize("kw", [
    {"buttons": False},
    {"dividers": (124,)},
    {"tabs": True},
])
def test_non_form_shapes_are_rejected(kw):
    s = screen.read(Frame(path=Path("neg.png"), t=0.0, image=draw_form(**kw)))
    assert s.kind != "form"


def test_form_is_in_first_open_kinds_and_nowhere_unguarded():
    assert "form" in safety.FIRST_OPEN_KINDS
    for name in ("ENTER_KINDS", "LIST_KINDS", "OPTION_KINDS", "SHOWN_KINDS", "CONFIRM_KINDS",
                 "C4_SCREENS", "C4_HELP_SCREENS"):
        assert "form" not in getattr(safety, name), name
    assert safety.c4_refused("form")
    assert safety.enter_refused("form", "Copy Target Group OK Cancel", "OK")


def test_camera_copy_frame_reads_as_form():
    p = A1 / "kit2_recon_copy" / "shots" / "00020_after-armed.png"
    if not p.exists():
        pytest.skip(f"{p} not present")
    s = screen.read(load(p))
    assert s.kind == "form"
    assert s.focus == "button"
    assert s.row == 0
    assert s.count == 4


def test_camera_copy_row_frame_reads_as_form():
    p = A1 / "kit2_copy_send" / "shots" / "00018_up.png"
    if not p.exists():
        pytest.skip(f"{p} not present")
    s = screen.read(load(p))
    assert s.kind == "form"
    assert s.focus == "rows"
    assert s.row == 3
    assert s.count == 4


def test_form_with_rounded_button_corners():
    img = draw_form(focus="rows", idx=3)
    # Shave 2px corners on top/bottom button edges (y=290..411, x=377..616) to mimic Sony rounded outlines.
    for y in (290, 345, 356, 411):
        img[y, 377:379] = 0
        img[y, 615:617] = 0
    s = screen.read(Frame(path=Path("rounded.png"), t=0.0, image=img))
    assert s.kind == "form"
    assert s.focus == "rows"
    assert s.row == 3

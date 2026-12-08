# SPDX-License-Identifier: MIT
"""Synthetic-frame, safety, crawler, coverage, and checklist tests for screen reader gaps."""
from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import crawl, safety, screen  # noqa: E402
from camkit.coverage import gates  # noqa: E402
from camkit.frames import Frame  # noqa: E402
from proving import checklists  # noqa: E402

RULE = 108
EDGE = 96
FILL = (170, 51, 0)
BORDER = (221, 85, 0)
WHITE = 221
GREY_BOX = 185
BG_BODY = 210


def _strokes(a: np.ndarray, y0: int, y1: int, x0: int, x1: int, color=WHITE) -> None:
    for x in range(x0, x1, 10):
        a[y0:y1, x:x + 4] = color


def _draw_box_outline(a: np.ndarray, y0: int, y1: int, x0: int, x1: int, color=EDGE) -> None:
    a[y0:y0 + 2, x0:x1 + 1] = color
    a[y1 - 1:y1 + 1, x0:x1 + 1] = color
    a[y0:y1 + 1, x0:x0 + 2] = color
    a[y0:y1 + 1, x1 - 1:x1 + 1] = color


def _blit_template(a: np.ndarray, name: str, x0: int, y0: int) -> None:
    t = screen._template(name)
    h, w = t.shape[:2]
    rgb = np.repeat(t[..., None], 3, axis=2) if t.ndim == 2 else t[..., :3]
    a[y0:y0 + h, x0:x0 + w] = rgb.astype(np.uint8)


def draw_entry(*, focus: str = "input", button_idx: int = 0) -> np.ndarray:
    """Synthetic Set File Name entry form (input bar above right-side OK/Cancel buttons)."""
    a = np.zeros((480, 640, 3), np.uint8)
    _strokes(a, 14, 36, 20, 170)
    a[53, 5:635] = RULE
    a[426, 5:635] = RULE
    _strokes(a, 78, 98, 22, 340)
    if focus == "input":
        a[164:211, 12:628] = (50, 20, 5)
        a[211, 12:629] = BORDER
        _strokes(a, 176, 204, 24, 90)
    else:
        a[164, 12:629] = EDGE
        a[211, 12:629] = EDGE
        _strokes(a, 176, 204, 24, 90)
    bx0, bx1 = 391, 627
    for idx, (top, bot) in enumerate(((274, 329), (340, 395))):
        if focus == "button" and idx == button_idx:
            a[top:bot + 1, bx0:bx1 + 1] = BORDER
            a[top + 2:bot - 1, bx0 + 2:bx1 - 1] = FILL
        else:
            _draw_box_outline(a, top, bot, bx0, bx1)
        _strokes(a, top + 14, bot - 14, 470, 540)
    return a


def draw_info_panel(*, with_battery: bool = True, orange_accent: bool = True) -> np.ndarray:
    """Synthetic Smartphone Connection QR waiting panel (black top bar, bright body, MENU Back footer)."""
    a = np.zeros((480, 640, 3), np.uint8)
    _strokes(a, 14, 36, 20, 220)
    if with_battery:
        _blit_template(a, "battery", 556, 4)
    a[53, 5:635] = RULE
    a[60:412, 20:620] = BG_BODY
    # Dark QR modules inside the bright neutral panel
    for yy in range(110, 280, 24):
        for xx in range(90, 260, 24):
            a[yy:yy + 12, xx:xx + 12] = 20
    if orange_accent:
        a[210:222, 340:380] = BORDER
    _blit_template(a, "menu_back", 558, 437)
    return a


def draw_shooting() -> np.ndarray:
    """Synthetic shooting screen with battery icon and live scene."""
    a = np.full((480, 640, 3), 55, np.uint8)
    a[50:420, 80:560] = (90, 105, 85)
    _blit_template(a, "battery", 556, 4)
    _strokes(a, 442, 466, 80, 240)
    return a


def draw_sub_checklist(*, cursor_y: int = 46, with_radios: bool = True, radio_ticked: bool = True) -> np.ndarray:
    """Synthetic Auto FTP Target inline checkbox+radio screen (or Auto Recog. Target when with_radios=False)."""
    a = np.zeros((480, 640, 3), np.uint8)
    _strokes(a, 14, 34, 24, 180)
    row_top = cursor_y
    row_bot = cursor_y + 48
    if row_top == 46:
        a[row_top:row_bot + 1, 56:623] = FILL
    else:
        a[row_top:row_bot + 1, 82:623] = FILL
    # Two checkboxes at x=70..95, y=56..83 and y=202..230 (with neutral dark outline separating from orange cursor)
    for cy, ticked in ((56, True), (202, False)):
        a[cy - 2:cy + 30, 68:98] = 90
        a[cy:cy + 28, 70:96] = GREY_BOX
        if ticked:
            a[cy + 7:cy + 21, 77:89] = BORDER
        _strokes(a, cy + 4, cy + 24, 120, 240)
    if with_radios:
        # Indented radio circles at x=104..122
        for ry, sel in ((109, radio_ticked), (159, not radio_ticked), (256, True)):
            a[ry - 2:ry + 22, 102:125] = 90
            a[ry:ry + 20, 104:123] = GREY_BOX
            if sel:
                a[ry + 5:ry + 15, 109:118] = FILL
            _strokes(a, ry, ry + 18, 134, 220)
    return a


@pytest.mark.parametrize("focus", ["input", "button"])
def test_entry_screen_classified_safely_and_crawled_with_menu_alone(focus):
    a = draw_entry(focus=focus, button_idx=1)
    s = screen.read(Frame(path=Path("entry.png"), t=0.0, image=a))
    assert s.kind == "entry"
    assert s.focus == focus

    assert "entry" in safety.FIRST_OPEN_KINDS
    for attr in ("ENTER_KINDS", "SHOWN_KINDS", "LIST_KINDS", "OPTION_KINDS", "CONFIRM_KINDS",
                 "C4_SCREENS", "C4_HELP_SCREENS"):
        assert "entry" not in getattr(safety, attr), attr
    assert safety.c4_refused("entry")
    assert safety.enter_refused("entry", "Set File Name", "OK")
    assert safety.inside_menu_only(safety.LIFT_IDENTITY, "entry", "Set File Name")

    menu_img = np.zeros((480, 640, 3), np.uint8)
    s_menu = Frame(path=Path("menu.png"), t=0.0, image=menu_img)
    s_entry = Frame(path=Path("entry.png"), t=1.0, image=a)

    class EntryCam:
        def __init__(self):
            self.presses = 0
            self.keys = []
            self.frames = [s_menu, s_entry, s_menu]
            self.idx = 0

        def press(self, key, **_kw):
            assert key in ("right", "menu"), key
            self.presses += 1
            self.keys.append(key)
            self.idx = min(self.idx + 1, len(self.frames) - 1)

        def read(self):
            fr = self.frames[self.idx]
            if fr.path.name == "menu.png":
                return screen.Screen(kind="submenu", signature="sub0", row=0, focus="rows")
            return screen.read(fr)

    cam = EntryCam()
    row_res = crawl.visit_row(cam, cam.read(), {"page": "p1", "breadcrumb": "Shooting > File"}, 0,
                              {"label": "Set File Name"})
    assert row_res.kind == "entry"
    assert row_res.outcome == "entry screen (by hand, MENU alone)"
    assert cam.keys == ["right", "menu"]
    looks = gates.crawl_looks({"page": "p1", "label": row_res.label, "kind": row_res.kind,
                               "outcome": row_res.outcome}, ["Shooting", "File"], "Stills", "r", "ILCE-7M5_fw2.00")
    assert len(looks) == 1 and looks[0]["result"] == "looked"


def test_info_panel_not_misclassified_as_shooting_and_real_shooting_preserved():
    info_img = draw_info_panel(with_battery=True, orange_accent=True)
    f_info = screen.features(info_img)
    assert f_info["battery"] > 0.7 and f_info["info_panel"] is True
    s_info = screen.read(Frame(path=Path("info.png"), t=0.0, image=info_img))
    assert s_info.kind == "info"

    shoot_img = draw_shooting()
    f_shoot = screen.features(shoot_img)
    assert f_shoot["battery"] > 0.7 and f_shoot["info_panel"] is False
    assert screen.read(Frame(path=Path("shoot.png"), t=0.0, image=shoot_img)).kind == "shooting"

    assert "info" in safety.FIRST_OPEN_KINDS
    for attr in ("ENTER_KINDS", "SHOWN_KINDS", "LIST_KINDS", "OPTION_KINDS", "CONFIRM_KINDS",
                 "C4_SCREENS", "C4_HELP_SCREENS"):
        assert "info" not in getattr(safety, attr), attr
    assert safety.c4_refused("info")
    assert safety.enter_refused("info", "Awaiting cnct. frm Creators' App", "OK")
    assert safety.inside_menu_only(safety.LIFT_NETWORK, "info", "Smartphone Connection")

    looks = gates.crawl_looks({"page": "p1", "label": "Smartphone Connection", "kind": "info",
                               "outcome": "info screen (left unwalked, MENU alone)"},
                              ["Network", "Cnct./Remote Sht."], "Stills", "r", "ILCE-7M5_fw2.00")
    assert len(looks) == 1 and looks[0]["result"] == "looked"


def test_sub_checklist_reads_inline_checkboxes_and_radios_and_preserves_checkbox_submenu():
    cb_img = draw_sub_checklist(cursor_y=46, with_radios=True)
    s_cb = screen.read(Frame(path=Path("cb.png"), t=0.0, image=cb_img))
    assert s_cb.kind == "checklist"
    assert s_cb.focus == "rows"
    assert s_cb.row == 0
    assert s_cb.slots == ["ticked", "empty"]

    rad_on = draw_sub_checklist(cursor_y=95, with_radios=True, radio_ticked=True)
    rad_off = draw_sub_checklist(cursor_y=95, with_radios=True, radio_ticked=False)
    s_rad_on = screen.read(Frame(path=Path("rad_on.png"), t=0.0, image=rad_on))
    s_rad_off = screen.read(Frame(path=Path("rad_off.png"), t=0.0, image=rad_off))
    assert s_rad_on.kind == "checklist" and s_rad_on.row is None and s_rad_on.focus == "rows"
    assert not screen.same_state(s_rad_on, s_rad_off)

    # proving.checklists handles indented sub_checklist radios
    class RadCam:
        def __init__(self, frame, scr):
            self.frame = frame
            self._s = scr

        def read(self):
            return self._s

    assert checklists.on_radio(RadCam(Frame(path=Path("rad_on.png"), t=0.0, image=rad_on), s_rad_on)) is True
    assert checklists.radio_state(RadCam(Frame(path=Path("rad_on.png"), t=0.0, image=rad_on), s_rad_on)) is True
    assert checklists.radio_state(RadCam(Frame(path=Path("rad_off.png"), t=0.0, image=rad_off), s_rad_off)) is False

    # Checklist walk in crawl.py uses walk_cycle instead of drilling with Right and failing with "no response to Right"
    menu_scr = screen.Screen(kind="submenu", signature="sub0", row=0, focus="rows")
    frames = [menu_scr, s_cb, s_rad_on, s_cb, menu_scr]

    class CheckWalkCam:
        def __init__(self):
            self.presses = 0
            self.idx = 0

        def press(self, key, **_kw):
            self.presses += 1
            assert key in ("right", "down", "menu")
            self.idx = min(self.idx + 1, len(frames) - 1)

        def read(self):
            return frames[self.idx]

    wcam = CheckWalkCam()
    cres = crawl.visit_row(wcam, menu_scr, {"page": "p2", "breadcrumb": "Network > FTP Transfer"}, 0,
                           {"label": "Auto FTP Target"})
    assert cres.kind == "checklist" and cres.outcome == "walked" and len(cres.walk.options) == 2

    # Checkbox submenu without indented radios (e.g., Auto Recog. Target) stays "submenu"
    sub_img = draw_sub_checklist(cursor_y=46, with_radios=False)
    # Give sub_bar across x=56..622 at y=46..94 without indented radios -> submenu
    s_sub = screen.read(Frame(path=Path("sub_cb.png"), t=0.0, image=sub_img))
    assert s_sub.kind == "submenu"

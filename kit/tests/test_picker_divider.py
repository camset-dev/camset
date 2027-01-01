"""The function picker's panel beside a 2 px divider (RX1R III and ILCE-1 USB OSD: x 340-341 at 51, the panel from x 342)."""
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import screen  # noqa: E402


def picker(panel=34, divider=(340, 342)):
    g = np.full((480, 640), 17, dtype=np.uint8)
    g[:, 340:] = panel
    g[:, slice(*divider)] = 51
    return g, np.zeros(g.shape, dtype=bool)


def test_two_pixel_divider_is_left_out():
    assert screen._pick_panel(*picker())


def test_panel_with_the_divider_one_pixel_earlier_still_reads():
    assert screen._pick_panel(*picker(divider=(339, 341)))


def test_no_lighter_panel_is_no_picker():
    assert not screen._pick_panel(*picker(panel=17))

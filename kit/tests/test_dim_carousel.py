"""RX1R III OSD carousels with a faint divider, including grid previews."""
import sys
from pathlib import Path

import numpy as np
import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import screen  # noqa: E402


def carousel(divider=63):
    a = np.zeros((480, 640, 3), dtype=np.uint8)
    a[:426, 112] = divider
    a[125:139, 112] = 95  # grid preview crossing the divider
    a[426] = 100
    a[15:35, 130:245] = 215
    a[65:95, 130:190] = (245, 105, 0)
    a[194:226, 33:77] = (245, 105, 0)
    a[440:462, 390:505] = 210
    a[440:462, 565:620] = 210
    return a


@pytest.mark.parametrize("divider", [63, 119])          # Movie and S&Q; stills
def test_dim_carousel(divider):
    assert screen.classify(screen.features(carousel(divider))) == "dialog"


@pytest.mark.parametrize("divider", [40, 90])
def test_other_grey_line_is_no_carousel(divider):
    assert screen.classify(screen.features(carousel(divider))) != "dialog"


@pytest.mark.parametrize("divider", [63, 119])
@pytest.mark.parametrize("box", [
    np.s_[:425, 112], np.s_[426], np.s_[5:50, 120:], np.s_[55:114, 120:],
    np.s_[430:, 365:530], np.s_[430:, 555:630],
])
def test_incomplete_carousel(box, divider):
    a = carousel(divider)
    a[box] = 0
    assert screen.classify(screen.features(a)) != "dialog"


@pytest.mark.parametrize("divider", [63, 119])
def test_a_lit_box_makes_no_table_of_it(divider):
    a = carousel(divider)
    a[65:95, 130:305] = 0
    a[65:95:2, 130:305] = (245, 105, 0)
    a[349:405, 175:345] = (170, 48, 0)                      # White Balance's color temperature, lit
    a[365:388, 215:305] = 230
    for y in (153, 221):                                    # the two arrow boxes and the one that opens the grid
        a[y:y + 50, 560:623] = 215
        a[y + 2:y + 48, 562:621] = 0
    f = screen.features(a)
    assert f["dim_carousel"] and screen.classify(f) == "dialog"


def look_strip(a):
    """Creative Look's strip of parameters, as the carousel and the look's own panel both draw it."""
    a[[350, 351, 402, 403], 135:618] = 190
    a[350:404, 135:137] = a[350:404, 616:618] = 190
    return a


@pytest.mark.parametrize("divider", [63, 119])
def test_the_looks_strip_under_a_dim_carousel(divider):
    f = screen.features(look_strip(carousel(divider)))
    assert f["look_strip"] > 0.9 and f["dim_carousel"]
    assert screen.classify(f) == "dialog"


def test_the_looks_panel_has_no_divider():
    a = look_strip(carousel(0))
    a[125:139, 112] = 0
    f = screen.features(a)
    assert f["look_strip"] > 0.9 and not f["dim_carousel"]
    assert screen.classify(f) == "look"

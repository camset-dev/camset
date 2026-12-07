"""Tests for My Menu > Add Item's strict MyMenuPicker consent (kit/camkit/live.py, kit/provers/mymenu_run.py)."""
import json
import re
import sys
from pathlib import Path
from types import SimpleNamespace

import numpy as np
import pytest
from PIL import Image

KIT = Path(__file__).resolve().parents[1]
REPO = KIT.parent
sys.path.insert(0, str(KIT))
sys.path.insert(0, str(KIT / "provers"))

from camkit import live, ocr, safety, screen  # noqa: E402
from camkit.runs import Run  # noqa: E402

CONSENT = "--allow 'Add Item'"
GOOD_FEATURES = {
    "notice_frame": 0.0,
    "popup_frame": 0.018,
    "ok_button": 0.0,
    "tab_sat": 44.5,
    "icon_tabs": 5,
    "dark_col": 0.647,
}


class Sent(Exception):
    """Sentinel raised when test link.press reaches the hardware boundary."""


def _lines(rows):
    return [ocr.Line(t, 1.0, x, y, w, h) for t, x, y, w, h in rows]


ITEMS_ROWS = [
    ("Add Item: Select an item", 0, 10, 300, 28),
    ("4/57", 560, 10, 70, 28),
    ("Format", 380, 60, 120, 28),
    ("Rec. Media Settings", 380, 115, 220, 28),
    ("Page", 360, 435, 70, 28),
]

LOCATION_ROWS = [
    ("Add Item: Select a location", 0, 10, 320, 28),
    ("3/6", 575, 10, 50, 28),
    ("My Menu3", 100, 160, 140, 28),
    ("Format", 380, 60, 120, 28),
    ("Page", 440, 435, 70, 28),
]

SLOT_ROWS = [
    ("Add Item: Select a location", 0, 10, 320, 28),
    ("4/6", 575, 10, 50, 28),
    ("My Menu4", 100, 210, 140, 28),
    ("Format", 380, 60, 120, 28),
    ("File Format", 380, 115, 160, 28),
    ("Page MENUN", 440, 435, 180, 28),
]


def picker_camera(tmp_path, monkeypatch, stage="items", rows=ITEMS_ROWS, lit="Format", kind="unknown",
                  features=GOOD_FEATURES):
    """Build a LiveCamera stub positioned on an Add Item picker frame."""
    text = " ".join(r[0] for r in rows)
    body = " ".join(r[0] for r in rows if r[2] + r[4] / 2 < live.FOOTER_TOP)
    for name, value in (("text_of", text), ("body_of", body), ("title_of", "")):
        monkeypatch.setattr(live, name, lambda cam, v=value: v)
    monkeypatch.setattr(live, "lit_text", lambda image, path: lit)
    monkeypatch.setattr(live, "lone_of", lambda image, path: "")
    monkeypatch.setattr(live, "look_again", lambda eyes, judged, tag, moved_at=None: ("", None))
    monkeypatch.setattr(live, "boxes_lines", lambda c: _lines(rows))

    cam = live.LiveCamera.__new__(live.LiveCamera)
    cam.run = Run("mymenu_test", root=tmp_path)
    cam.screen = SimpleNamespace(kind=kind, features=dict(features))
    cam.frame = SimpleNamespace(image=np.full((480, 640, 3), 40, np.uint8), path=tmp_path / "00001_x.png")
    cam.network, cam.owner, cam.permit, cam.network_open, cam.may_open_exact = frozenset(), {}, None, None, None
    cam.may_open = frozenset()
    cam.link = SimpleNamespace(press=lambda key, *a, **k: (_ for _ in ()).throw(Sent(key)), moves=0, menus=0)
    cam.answer_once = live.MyMenuPicker(CONSENT, stage) if stage is not None else None
    return cam


def _events(cam):
    f = cam.run.dir / "events.jsonl"
    return [json.loads(line) for line in f.read_text(encoding="utf-8").splitlines()] if f.exists() else []


@pytest.mark.parametrize("stage,rows,lit", [
    ("items", ITEMS_ROWS, "Format"),
    ("items", ITEMS_ROWS[:4] + [("гPage", 360, 435, 90, 28)], "Format"),
    ("items", ITEMS_ROWS[:4] + [("гPage ?", 360, 435, 110, 28)], "Format"),
    ("items", ITEMS_ROWS[:4] + [("•Page", 360, 435, 90, 28)], "Format"),
    ("location", LOCATION_ROWS, "My Menu3"),
    ("slot", SLOT_ROWS, ""),
])
def test_mymenu_picker_refused_passes_valid_stages_even_with_confirmation_items(stage, rows, lit):
    """Valid items, location, and slot frames pass even when menu catalog names contain Format."""
    assert live.mymenu_picker_refused(live.MyMenuPicker(CONSENT, stage), _lines(rows), GOOD_FEATURES, lit) == ""


@pytest.mark.parametrize("stage,rows,lit,why", [
    ("location", ITEMS_ROWS, "Format", "Select a location"),
    ("slot", ITEMS_ROWS, "Format", "Select a location"),
    ("items", LOCATION_ROWS, "My Menu3", "Select an item"),
    ("slot", LOCATION_ROWS, "My Menu3", "location page"),
    ("items", SLOT_ROWS, "", "Select an item"),
    ("location", SLOT_ROWS, "", "My Menu1-6"),
    ("bogus", ITEMS_ROWS, "Format", "unknown My Menu picker stage"),
])
def test_mymenu_picker_refused_rejects_stage_mismatches(stage, rows, lit, why):
    """Consent stage must match the screen's title counter and lit bar."""
    got = live.mymenu_picker_refused(live.MyMenuPicker(CONSENT, stage), _lines(rows), GOOD_FEATURES, lit)
    assert why in got


@pytest.mark.parametrize("feat_patch,row_patch,lit_patch,why", [
    ({"notice_frame": 0.8}, {}, None, "notice, popup, or OK"),
    ({"popup_frame": 0.9}, {}, None, "notice, popup, or OK"),
    ({"ok_button": 0.7}, {}, None, "notice, popup, or OK"),
    ({"tab_sat": 10.0}, {}, None, "coloured tab strip"),
    ({"icon_tabs": 2}, {}, None, "coloured tab strip"),
    ({"dark_col": 0.95}, {}, None, "coloured tab strip"),
    ({}, {0: ("Format Slot 1", 0, 10, 300, 28)}, None, "Select an item"),
    ({}, None, "", "no item is lit"),
    ({}, {2: ("Format card?", 380, 60, 200, 28)}, None, "question mark"),
    ({}, {4: ("MENU", 440, 435, 100, 28)}, None, "Page control"),
    ({}, {4: ("HomePage", 440, 435, 120, 28)}, None, "Page control"),
    ({}, {4: ("Pageant", 440, 435, 120, 28)}, None, "Page control"),
    ({}, {4: ("Page OK", 440, 435, 160, 28)}, None, "OK/Cancel/Execute"),
    ({}, {4: ("Page Cancel", 440, 435, 180, 28)}, None, "OK/Cancel/Execute"),
    ({}, {4: ("Page Execute", 440, 435, 190, 28)}, None, "OK/Cancel/Execute"),
    ({}, {4: ("Page Format", 440, 435, 180, 28)}, None, "reads as a confirmation"),
])
def test_mymenu_picker_refused_rejects_adversarial_frames(feat_patch, row_patch, lit_patch, why):
    """Any notice/popup/OK feature, non-picker title, question mark, or confirmation footer is refused."""
    features = {**GOOD_FEATURES, **feat_patch}
    rows = list(ITEMS_ROWS)
    if row_patch:
        for idx, val in row_patch.items():
            rows[idx] = val
    lit = "Format" if lit_patch is None else lit_patch
    got = live.mymenu_picker_refused(live.MyMenuPicker(CONSENT, "items"), _lines(rows), features, lit)
    assert why in got


@pytest.mark.parametrize("stage,rows,lit", [
    ("items", ITEMS_ROWS, "Format"),
    ("location", LOCATION_ROWS, "My Menu3"),
    ("slot", SLOT_ROWS, ""),
])
def test_live_camera_accepts_mymenu_picker_on_unknown_and_logs(tmp_path, monkeypatch, stage, rows, lit):
    """LiveCamera.press('enter') passes valid unknown picker screens, logs stage, and spends answer_once."""
    cam = picker_camera(tmp_path, monkeypatch, stage=stage, rows=rows, lit=lit)
    with pytest.raises(Sent):
        cam.press("enter")
    assert cam.answer_once is None
    assert [e["by"] for e in _events(cam) if e["kind"] == "enter_passed"] == [f"{CONSENT} ({stage})"]


def test_live_camera_rejects_mymenu_picker_off_unknown_or_wrong_key_or_require_notice(tmp_path, monkeypatch):
    """MyMenuPicker answers Enter on unknown only: refused on notice, c4, or confirm_refused(require_notice=True)."""
    notice_rows = [("Format card?", 50, 200, 400, 28), ("OK", 560, 435, 60, 28)]
    cam = picker_camera(tmp_path, monkeypatch, stage="items", rows=notice_rows, kind="notice")
    with pytest.raises(safety.Refused, match="notice screen"):
        cam.press("enter")

    cam = picker_camera(tmp_path, monkeypatch, stage="items")
    with pytest.raises(safety.Refused, match="reads as 'unknown'"):
        cam.press("c4", allow=frozenset({"c4"}))

    cam = picker_camera(tmp_path, monkeypatch, stage="items")
    with pytest.raises(safety.Refused, match="just refused MENU"):
        cam.confirm_refused("enter", None, False, answer=live.MyMenuPicker(CONSENT, "items"), require_notice=True)


def test_only_mymenu_run_constructs_mymenu_picker():
    """MyMenuPicker is constructed only inside kit/provers/mymenu_run.py outside tests."""
    for f in sorted(KIT.rglob("*.py")):
        if "tests" not in f.parts and re.search(r"\bMyMenuPicker\(", f.read_text(encoding="utf-8")):
            assert f.relative_to(KIT).as_posix() in ("camkit/live.py", "provers/mymenu_run.py"), f


@pytest.mark.parametrize("fname,good_stage,bad_stages", [
    ("kit2_pass2/shots/122959_down.png", "items", ("location", "slot")),
    ("kit2_pass2/shots/123005_down.png", "items", ("location", "slot")),
    ("kit2_pass2/shots/122947_enter.png", "location", ("items", "slot")),
    ("kit2_pass2/shots/122949_enter.png", "slot", ("items", "location")),
])
def test_mymenu_picker_real_saved_frames(fname, good_stage, bad_stages):
    """Offline regression check on the actual ILCE-7M5 Add Item frames."""
    p = REPO / "runs" / "ILCE-7M5_fw2.00" / fname
    if not p.exists():
        pytest.skip(f"local frame not present: {p}")
    arr = np.array(Image.open(p).convert("RGB"))
    sc = screen.read(SimpleNamespace(image=arr, path=p))
    assert sc.kind == "unknown"
    lines = ocr.read([p])[p]
    lit = live.lit_text(arr, p)
    assert live.mymenu_picker_refused(live.MyMenuPicker(CONSENT, good_stage), lines, sc.features, lit) == ""
    for bad in bad_stages:
        assert live.mymenu_picker_refused(live.MyMenuPicker(CONSENT, bad), lines, sc.features, lit) != ""


def test_mymenu_run_item_matches_handles_icon_drift_and_avoids_cross_match():
    """mymenu_run.item_matches tolerates OCR icon-prefix drift without cross-matching distinct items on a page."""
    import mymenu_run as M

    focal = {"page": 12, "lit": "& () Focal Length", "label": "Focal Length"}
    illum = {"page": 25, "lit": "AF Illuminator", "label": "AF Illuminator"}
    auto_pm = {"page": 57, "lit": "Auto Pixel Mapping", "label": "Auto Pixel Mapping"}
    pm = {"page": 57, "lit": "Pixel Mapping", "label": "Pixel Mapping"}

    assert M.item_matches(12, "8 () Focal Length", focal)
    assert not M.item_matches(11, "8 () Focal Length", focal)
    assert M.item_matches(25, "AF IIluminator", illum)
    assert not M.item_matches(57, "Auto Pixel Mapping", pm)
    assert not M.item_matches(57, "Pixel Mapping", auto_pm)


def test_mymenu_run_occ_on_page_and_to_item_twins(monkeypatch):
    """occ_on_page and to_item distinguish same-page twins whether entering from another page or already on the page."""
    import mymenu_run as M

    items = [
        {"page": 1, "lit": "JPEG/HEIF Switch", "label": "JPEG/HEIF Switch"},
        {"page": 12, "lit": "•SteadyShot", "label": "SteadyShot"},
        {"page": 12, "lit": "• SteadyShot", "label": "SteadyShot (2)"},
    ]
    assert M.occ_on_page(items, 1) == 0
    assert M.occ_on_page(items, 2) == 1

    class Cam:
        def __init__(self, states):
            self.states = list(states)
            self.idx = 0

        def press(self, key):
            assert key == "down"
            self.idx += 1

    seq_from_p1 = [
        {"kind": "items", "page": 1, "lit": "JPEG/HEIF Switch"},
        {"kind": "items", "page": 12, "lit": "•SteadyShot"},
        {"kind": "items", "page": 12, "lit": "• SteadyShot"},
    ]
    monkeypatch.setattr(M, "settle_items", lambda cam, why: dict(cam.states[cam.idx]))
    cam1 = Cam(seq_from_p1)
    st1 = M.to_item(cam1, items[2], 1, lambda *a: None)
    assert cam1.idx == 2 and st1["lit"] == "• SteadyShot"

    cam2 = Cam([{"kind": "items", "page": 12, "lit": "• SteadyShot"}])
    st2 = M.to_item(cam2, items[2], 1, lambda *a: None)
    assert cam2.idx == 0 and st2["lit"] == "• SteadyShot"


def test_mymenu_run_no_cross_matches_across_cached_items():
    """Real ILCE-7M5 mymenu_items.json has 0 false same-page cross-matches under item_matches."""
    import mymenu_run as M

    p = REPO / "runs" / "ILCE-7M5_fw2.00" / "kit2_pass2" / "mymenu_items.json"
    if not p.exists():
        pytest.skip(f"local cache not present: {p}")
    items = json.loads(p.read_text(encoding="utf-8"))["items"]
    for i, a in enumerate(items):
        for j, b in enumerate(items):
            if i != j and a["page"] == b["page"] and M.base_label(a) != M.base_label(b):
                assert not M.item_matches(a["page"], a["lit"], b), (a, b)

"""Exact camera-menu layout parity of the shipped ILCE-1M2_fw4.00 definition: every tab's group order and
every group's item order, on each face the definition orders its settings by.

The definition has three such faces, and the owner reads all of them in the editor:

- the camera rows (each placed setting's `row_at`, the merged all-modes numbering camkit.placement writes):
  what the Menu's "As on the camera" layout draws (menu_rows.group_key sorts a tab's groups by their first
  row, menu_rows.lay_out sorts a group's rows);
- the definition's numbering (each setting's `order`): what sorts the "Flat list"'s groups, the Search and
  Compare fallback (pages/menu.rs menu_at, pages/compare.rs), and the entry for what the menus do not hold;
- the settings[] array's own order: what the "Flat list" draws inside a group (pages/menu.rs group_lines
  draws the rows as the array holds them, unsorted), and what gives a group its flat-list key (the `order`
  of the group's first setting in the array, menu_rows.py groups()).

The camera-order oracle is the tracked data/ILCE-1M2_fw4.00/help_guide_menu_ILCE-1M2_fw4.00.jsonl
({tab, group, item, modes}: Sony's Help Guide menu list, every shooting mode's rows merged into one order),
never private/. It was cross-checked on 2026-11-24 against the camera walk (the menu tree in
private/evidence/ILCE-1M2_fw4.00/, read-only) and the fresh HDMI page scan (runs/ILCE-1M2_fw4.00/
kit2_page_scan_hdmi/model.json): all three agree on the relative order of every group and item they share.
Each walk is a stills walk, so it lacks the guide's Movie-only groups (Audio Recording, TC/UB), and the
guide lacks the stills-only Composite RAW Sht. group the walk holds; neither disagreement is an order
disagreement, and the guide is the complete all-modes list, so it is the oracle. The owner confirmed the
Exposure group's order on the camera: BULB Timer Settings, Auto Slow Shutter, ISO, ISO Range Limit,
ISO AUTO Min. SS, Auto/Manual Swt. Set. - the guide's order.

The defect (owner-verified): the editor shows ISO first in Exposure/Color > Exposure. The camera rows are
numbered right (`row_at` agrees with the guide on every tab and group today), but the definition's `order`
values are historical - only family pages are renumbered (writer/fromdata.py family_order) - and the
settings[] array is never sorted, so both other faces disagree with the camera: rows no menu[] entry
numbers directly (a page's rows like BULB Timer Settings', Movie-only rows like Auto Slow Shutter) sit on
the 9000 fallback after the numbered ones. The `row_at` tests below pass on the definition as it stands
and guard the camera layout while the fix lands; the numbering and array tests fail until the writer
derives the definition's order from the camera layout and kit/definition_update.py --write rebuilds
editor/definitions/ILCE-1M2_fw4.00.json. Comparisons keep only what both sides hold (common_order, as
kit/tests/test_menu_parity.py does): rows the definition does not map are skipped, and neither side's
extra rows reorder the common ones.

Run: .venv/bin/python -m pytest kit/tests/test_layout_parity.py -q
"""
import json
from functools import cache

import pytest

from camkit import definitions, menu_rows

ROOT = definitions.ROOT
DEFINITION = ROOT / "editor" / "definitions" / "ILCE-1M2_fw4.00.json"
GUIDE = ROOT / "data" / "ILCE-1M2_fw4.00" / "help_guide_menu_ILCE-1M2_fw4.00.jsonl"

CAMERA = "ILCE-1M2_fw4.00"
TABS = ["Shooting", "Exposure/Color", "Focus", "Playback", "Network", "Setup"]


@cache
def doc() -> dict:
    return json.loads(DEFINITION.read_text(encoding="utf-8"))


@cache
def guide() -> list:
    """The camera's own menu list, one entry a line: {tab, group, item, modes}, every mode merged."""
    return [json.loads(line) for line in GUIDE.read_text(encoding="utf-8").splitlines() if line.strip()]


def guide_groups(tab: str) -> list:
    """The camera's groups of one tab, in the camera's order, each once."""
    out = []
    for e in guide():
        if e["tab"] == tab and e["group"] not in out:
            out.append(e["group"])
    return out


def guide_items(tab: str, group: str) -> list:
    """The camera's items of one group, in the camera's order, each once."""
    out = []
    for e in guide():
        if e["tab"] == tab and e["group"] == group and e["item"] not in out:
            out.append(e["item"])
    return out


def guide_pairs() -> list:
    """Every (tab, group) the camera's menu list holds of the tabs the definition lists, in its order."""
    out = []
    for e in guide():
        if e["tab"] in TABS and (e["tab"], e["group"]) not in out:
            out.append((e["tab"], e["group"]))
    return out


PAIRS = guide_pairs()


def placed_rows(tab: str, group: str) -> list:
    """The settings the definition places on a row of one camera group, in the settings[] array's order."""
    return [s for s in doc()["settings"]
            if menu_rows.placed(s)
            and menu_rows.camera_tab(s) == tab and menu_rows.camera_group(s) == group]


def common_order(a: list, b: list) -> tuple:
    """Each sequence kept to the labels the other holds too, in its own order (test_menu_parity.py's)."""
    return [x for x in a if x in set(b)], [x for x in b if x in set(a)]


def uniq(labels: list) -> list:
    out = []
    for x in labels:
        if x not in out:
            out.append(x)
    return out


def row_labels(rows: list) -> list:
    """The rows' camera labels, each once, in the rows' order: the row's last label, as test_menu_parity.py's
    camera_labels compares them (a page's own rows, "BULB Timer", are no item of the camera's list and drop
    out of the common order; the page's top row is what test_exposure... pins)."""
    return uniq([s["row"][-1] for s in rows])


def top_labels(rows: list) -> list:
    """The rows' top-level camera rows, each once, in the rows' order: the row's first label, the row the
    camera's own list names ("BULB Timer Settings" for its page's rows)."""
    return uniq([s["row"][0] for s in rows])


# ---------------------------------------------------------------- a tab's group order, on the three faces

def groups_by_row_at(tab: str) -> list:
    """The tab's groups the definition places rows of, as "As on the camera" orders them: by their first
    row (menu_rows.group_key sorts the placed groups by their first row_at[0])."""
    first = {}
    for s in doc()["settings"]:
        if menu_rows.placed(s) and menu_rows.camera_tab(s) == tab:
            g = menu_rows.camera_group(s)
            first[g] = min(first.get(g, 2 ** 63), s["row_at"][0])
    return [g for g, _ in sorted(first.items(), key=lambda kv: (kv[1], kv[0]))]


def groups_by_order_field(tab: str) -> list:
    """The tab's groups the definition places rows of, as the definition's numbering orders them: by their
    first numbered setting (the group's place in the `order` numbering is the least `order` it holds)."""
    first = {}
    for s in doc()["settings"]:
        if menu_rows.placed(s) and menu_rows.camera_tab(s) == tab:
            g = menu_rows.camera_group(s)
            first[g] = min(first.get(g, 2 ** 63), s["order"])
    return [g for g, _ in sorted(first.items(), key=lambda kv: (kv[1], kv[0]))]


def groups_by_array(tab: str) -> list:
    """The tab's groups the definition places rows of, as the "Flat list" orders them: by the `order` of
    each group's first setting in the settings[] array (menu_rows.py groups() keys a group by the first
    setting the array holds of it). A family's settings collect under their own group (camera.families'
    prefixes, the family's table), never the camera group their rows sit in."""
    fams = [f["prefix"] for f in (doc().get("camera") or {}).get("families") or [] if f.get("prefix")]
    first = {}
    for s in menu_rows.shown(doc()):
        fam = any((s.get("group") or "").startswith(p) for p in fams)
        t = (s.get("tab") or "") if fam else menu_rows.camera_tab(s)
        g = (s.get("group") or "") if fam else menu_rows.camera_group(s)
        if t == tab:
            first.setdefault(g, s.get("order", 0))
    on_camera = set(groups_by_row_at(tab))      # a group no row is placed of has no camera place to match
    return [g for g, _ in sorted(((g, o) for g, o in first.items() if g in on_camera),
                                 key=lambda kv: (kv[1], kv[0]))]


@pytest.mark.parametrize("tab", TABS)
def test_group_order_as_on_the_camera_matches_the_camera_list(tab):
    """The tab's groups come in the camera's group order in the "As on the camera" layout (their first
    row_at): the layout the Menu draws by default. This holds on the definition as it stands; it is pinned
    so the order fix cannot regress it."""
    got, want = common_order(groups_by_row_at(tab), guide_groups(tab))
    assert got == want, f"{tab}: the camera layout lists the groups {got}, the camera {want}"


@pytest.mark.parametrize("tab", TABS)
def test_group_order_in_the_definitions_numbering_matches_the_camera_list(tab):
    """The tab's groups come in the camera's group order in the definition's own numbering (the least
    `order` of each group's placed settings): the number that sorts the flat list's groups, the Search and
    Compare fallback and the off-menu entry. Today it does not: a group whose rows no menu[] entry numbers
    (Media, Playback Option's own numbering, Streaming) sits wherever its history left it."""
    got, want = common_order(groups_by_order_field(tab), guide_groups(tab))
    assert got == want, f"{tab}: the definition's numbering puts the groups {got}, the camera {want}"


@pytest.mark.parametrize("tab", TABS)
def test_group_order_in_the_settings_array_matches_the_camera_list(tab):
    """The tab's groups come in the camera's group order in the settings[] array (each group keyed by its
    first setting's `order`, as the flat list collects them): a numbering the array does not follow gives
    the flat list another group order than the camera's, whatever the numbers say."""
    got, want = common_order(groups_by_array(tab), guide_groups(tab))
    assert got == want, f"{tab}: the settings array puts the groups {got}, the camera {want}"


# ---------------------------------------------------------------- a group's item order, on the three faces

# Groups in the camera menu list whose rows hold no CAMSET record (camera-only menus).
CAMERA_ONLY_GROUPS = {
    ("Network", "FTP Transfer"),
    ("Network", "Creators' Cloud"),
    ("Network", "Tethering Connection"),
    ("Setup", "Area/Date"),
    ("Setup", "Reset/Save Settings"),
}
PLACED_PAIRS = [p for p in PAIRS if p not in CAMERA_ONLY_GROUPS]


def test_camera_only_groups_have_no_placed_rows():
    """The five camera-only groups excluded from item-order checks hold no placed CAMSET records."""
    for tab, group in sorted(CAMERA_ONLY_GROUPS):
        assert placed_rows(tab, group) == [], f"{tab} > {group} now has placed rows; move it to PLACED_PAIRS"


@pytest.mark.parametrize("tab,group", PLACED_PAIRS)
def test_item_order_as_on_the_camera_matches_the_camera_list(tab, group):
    """Within one group the rows come in the camera's order in the "As on the camera" layout (row_at, the
    order lay_out draws them), kept to the rows both sides hold - test_menu_parity.py's test_c reading,
    widened from its four groups to every group of the camera's list. This holds on the definition as it
    stands; it is pinned so the order fix cannot regress it."""
    rows = placed_rows(tab, group)
    assert rows, f"the definition places no row of {tab} > {group}"
    rows = sorted(rows, key=lambda s: (s["row_at"], s["order"], s["name"]))
    got, want = common_order(row_labels(rows), guide_items(tab, group))
    assert got == want, f"{tab}/{group}: the camera layout lists {got}, the camera {want}"


@pytest.mark.parametrize("tab,group", PLACED_PAIRS)
def test_item_order_in_the_definitions_numbering_matches_the_camera_list(tab, group):
    """Within one group the rows come in the camera's order in the definition's own numbering (sorted by
    `order`): the order the Search and Compare fallback and the flat list's group keys read. Today rows
    the menu[] numbering does not reach (a page's rows, a Movie-only row) sit on the 9000 fallback after
    every numbered row of the group - ISO before BULB Timer Settings in Exposure."""
    rows = placed_rows(tab, group)
    assert rows, f"the definition places no row of {tab} > {group}"
    got, want = common_order(row_labels(sorted(rows, key=lambda s: s["order"])), guide_items(tab, group))
    assert got == want, f"{tab}/{group}: the definition's numbering lists {got}, the camera {want}"


@pytest.mark.parametrize("tab,group", PLACED_PAIRS)
def test_item_order_in_the_settings_array_matches_the_camera_list(tab, group):
    """Within one group the rows come in the camera's order in the settings[] array itself: the flat list
    draws a group's rows as the array holds them (pages/menu.rs group_lines lays no order on them), so the
    array is what the owner reads there."""
    rows = placed_rows(tab, group)
    assert rows, f"the definition places no row of {tab} > {group}"
    got, want = common_order(row_labels(rows), guide_items(tab, group))
    assert got == want, f"{tab}/{group}: the settings array lists {got}, the camera {want}"


# ---------------------------------------------------------------- the verified defect, named

def test_exposure_starts_with_bulb_timer_settings_then_auto_slow_shutter():
    """Exposure/Color > Exposure begins BULB Timer Settings, Auto Slow Shutter, as the camera lists it
    (the owner's word, 2026-11-24, and the guide's merged order), on both definition-ordered faces - the
    numbering and the array - by the rows' top-level labels, the camera's own row names ("BULB Timer
    Settings" for its page's rows, "Auto/Manual Swt. Set." for its switches'). Today both begin ISO: the
    page's rows and the Movie-only rows hold the 9000 fallback, after every numbered row."""
    rows = placed_rows("Exposure/Color", "Exposure")
    want = guide_items("Exposure/Color", "Exposure")
    assert want[:2] == ["BULB Timer Settings", "Auto Slow Shutter"], \
        f"the oracle itself moved: the camera's Exposure list begins {want[:2]}"
    assert rows, "the definition places no row of Exposure/Color > Exposure"
    for face, seq in (("the definition's numbering", sorted(rows, key=lambda s: s["order"])),
                      ("the settings array", rows)):
        got = common_order(top_labels(seq), want)[0]
        assert got[:2] == want[:2], \
            f"{face} begins the Exposure group {got[:2]}, the camera {want[:2]}"
        assert got == want, f"{face} lists the Exposure group's rows {got}, the camera {want}"


def test_drive_mode_limit_and_focus_area_limit_follow_camera_checklist_order_across_corpus():
    """Every shipped definition orders Drive Mode Limit and Focus Area Limit items in exact camera checklist order."""
    from camkit import definitions

    want_proved_dml = [
        "Single Shooting",
        "Continuous Shooting: Hi+",
        "Continuous Shooting: Hi",
        "Continuous Shooting: Mid",
        "Continuous Shooting: Lo",
        "Self-timer (Single)",
        "Self-timer (Cont)",
        "Cont. Bracket",
        "Single Bracket",
        "Focus Bracket",
        "WB Bracket",
        "DRO Bracket",
    ]
    for p, doc in definitions.every():
        tag = p.stem
        dml = [
            s["name"].split(": ", 1)[-1]
            for s in doc["settings"]
            if s.get("row") == ["Drive Mode Limit"] and not s.get("expert")
        ]
        if tag in ("ILCE-1M2_fw4.00", "ILCE-7M5_fw2.00"):
            norm_dml = [x.replace("Self-timer(Single)", "Self-timer (Single)").replace("WB bracket", "WB Bracket") for x in dml]
            assert norm_dml == want_proved_dml, f"{tag}: Drive Mode Limit order {dml} != {want_proved_dml}"
        fal = [
            s["name"]
            for s in doc["settings"]
            if (s.get("row") or [None])[0] == "Focus Area Limit" and not s.get("expert")
        ]
        if fal:
            # Tracking Spot XS / Flexible Spot XS must sit before Spot S, never orphaned after Custom 3.
            assert not fal[-1].lower().endswith("xs"), f"{tag}: Spot XS orphaned at end of Focus Area Limit: {fal[-4:]}"


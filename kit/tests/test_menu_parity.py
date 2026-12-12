"""Menu parity of the shipped ILCE-1M2_fw4.00 definition against the camera's own menu list.

Acceptance tests for the menu-parity fixes: the definition's names (A), its under_option nesting (B),
its item and group order against the camera's Help Guide menu list (C), and the rows the camera tells
apart by an icon alone (D). The camera-order oracle is the tracked
data/ILCE-1M2_fw4.00/help_guide_menu_ILCE-1M2_fw4.00.jsonl ({tab, group, item, modes}, the camera's own
menu list), never private/; the icon words' oracle is the tracked ROW_ICONS of the camera's hand tables.
Every test here reads tracked files only and fails on the definition as it stands until the data fixes
land and kit/definition_update.py --write rebuilds editor/definitions/ILCE-1M2_fw4.00.json from them.

Run: .venv/bin/python -m pytest kit/tests/test_menu_parity.py -q
"""
import json
from functools import cache

import pytest

from camkit import definitions

ROOT = definitions.ROOT
DEFINITION = ROOT / "editor" / "definitions" / "ILCE-1M2_fw4.00.json"
GUIDE = ROOT / "data" / "ILCE-1M2_fw4.00" / "help_guide_menu_ILCE-1M2_fw4.00.jsonl"
HAND_TABLES = ROOT / "data" / "ILCE-1M2_fw4.00" / "hand_tables_ILCE-1M2_fw4.00.json"

CAMERA = "ILCE-1M2_fw4.00"


@cache
def settings() -> dict:
    """The definition's settings by key."""
    doc = json.loads(DEFINITION.read_text(encoding="utf-8"))
    return {s["key"]: s for s in doc["settings"]}


@cache
def guide() -> list:
    """The camera's own menu list, one entry a line: {tab, group, item, modes}."""
    return [json.loads(line) for line in GUIDE.read_text(encoding="utf-8").splitlines() if line.strip()]


@cache
def hand_tables() -> dict:
    return json.loads(HAND_TABLES.read_text(encoding="utf-8"))


def guide_items(tab: str, group: str) -> list:
    """The camera's items of one group, in the camera's order, each once."""
    out = []
    for e in guide():
        if e["tab"] == tab and e["group"] == group and e["item"] not in out:
            out.append(e["item"])
    return out


def camera_labels(tab: str, group: str) -> list:
    """The definition's rows of one camera group as the camera lists them: each placed setting's last
    row label, in row_at order (the order the editor's camera layout lays the group's rows out), each once."""
    rows = [s for s in settings().values()
            if s.get("row") and s.get("row_at")
            and (s.get("row_tab") or s["tab"]) == tab
            and (s.get("row_group") or s["group"]) == group]
    rows.sort(key=lambda s: (s["row_at"], s["order"], s["name"]))
    out = []
    for s in rows:
        if s["row"][-1] not in out:
            out.append(s["row"][-1])
    return out


def common_order(a: list, b: list) -> tuple:
    """Each sequence kept to the labels the other holds too, in its own order."""
    return [x for x in a if x in set(b)], [x for x in b if x in set(a)]


# A. names as the camera draws its rows


def test_a_audio_signal_shooting_is_named_as_the_camera_rows_it():
    """global:0x048d's camera row is "Audio Signal(Shooting)": the record carries that name, not the
    plural the rebuild holds today."""
    assert settings()["global:0x048d"]["name"] == "Audio Signal(Shooting)"


def test_a_sbj_recog_frm_disp_names_the_stills_copy():
    """The stills copy of the "Sbj Recog Frm Disp." row (global:0x117a) is named as the camera rows it;
    the Movie copy keeps its qualified name, so the two stay apart."""
    assert settings()["global:0x117a"]["name"] == "Sbj Recog Frm Disp."
    assert settings()["global:0x117c"]["name"] == "Sbj Recog Frm Disp. (Movie)"


def test_a_the_still_img_crt_row_is_named_as_the_camera_draws_it():
    """The row the camera draws with its S>S icon before "after still img crt" is named "S>S after still
    img crt": the Playback copy (global:0x1720, all modes) under the bare name, the Shooting copy
    (global:0x171e, Movie and S&Q) under a qualified one. The OCR misreadings "SoS after still img crt"
    and "S after still img crt" name nothing."""
    by_key = settings()
    assert by_key["global:0x1720"]["name"] == "S>S after still img crt"
    assert by_key["global:0x171e"]["name"].startswith("S>S after still img crt")
    held = {s["name"] for s in by_key.values()}
    assert "SoS after still img crt" not in held
    assert "S after still img crt" not in held


# B. the self-timer delays nest under their Self-timer Type option


def test_b_self_timer_delays_nest_under_the_self_timer_type_options():
    """0x13ef and 0x13f1 are the delay rows the camera shows for one Self-timer Type option each: they
    carry under_option naming that option as the owner row lists it, so the editor nests them under it
    (menu_rows' owner/sub_choices read under_option against the owner's value labels)."""
    by_key = settings()
    owner = by_key["global:0x02bd"]
    assert owner["row"] == ["Self-timer Type"] and owner.get("under_option") is None
    labels = [label for _, label in owner["values"]]
    for key, option in (("global:0x13ef", "Self-timer (Single)"), ("global:0x13f1", "Self-timer (Cont)")):
        s = by_key[key]
        assert option in labels, f"{option} is no option of Self-timer Type: {labels}"
        assert s["under_option"] == option, f"{key} does not nest under {option!r}"
        assert s["row"] == owner["row"] and s["row_at"] == owner["row_at"], f"{key} is not on the owner's row"


# C. item order as the camera lists it


@pytest.mark.parametrize("tab,group", [
    ("Focus", "Subject Recognition"),
    ("Network", "Cnct./Remote Sht."),
    ("Focus", "Focus Assistant"),
    ("Shooting", "Marker Display"),
])
def test_c_item_order_matches_the_camera(tab, group):
    """Within one group the definition's rows come in the camera's order (row_at, the order the editor's
    camera layout lays them out), kept to the rows both the definition and the camera's own menu list
    hold: rows the definition does not map (Face Memory) are ignored, neither side's extra rows reorder
    the common ones."""
    got, want = common_order(camera_labels(tab, group), guide_items(tab, group))
    assert got == want, f"{tab}/{group}: the definition lists {got}, the camera {want}"


def test_c_exposure_color_family_groups_sit_inside_the_color_tone_block():
    """The Picture Profile and Creative Look groups are pages of two Color/Tone rows, not groups of their
    own at the tab's base level: their settings' order keys sit inside the Color/Tone block, before the
    first row of the group the camera lists after it (Zebra Display), not on the 900 fallback that puts
    them after every camera group of the tab."""
    ec = [s for s in settings().values() if s["tab"] == "Exposure/Color"]
    first = lambda g: min(s["order"] for s in ec if s["group"] == g)          # noqa: E731
    family = [g for g in {s["group"] for s in ec}
              if g.startswith(("Picture Profile", "Creative Look"))]
    assert family, "no Picture Profile or Creative Look group in the definition"
    for g in sorted(family):
        at = min(s["order"] for s in ec if s["group"] == g)
        assert first("Color/Tone") <= at < first("Zebra Display"), \
            f"{g} sits at order {at}, outside the Color/Tone block " \
            f"({first('Color/Tone')}..{first('Zebra Display') - 1})"


# D. rows the camera tells apart by an icon alone


DUP_LABEL = "Custom Key/Dial Set."


def camera_place(s: dict) -> tuple:
    """Where the editor's camera layout shows a setting (menu_rows.camera_tab/camera_group)."""
    return (s.get("row_tab") or s["tab"], s.get("row_group") or s["group"])


def test_d_icon_told_custom_key_rows_both_stand_in_their_group():
    """The camera lists "Custom Key/Dial Set." twice in Setup's Operation Customize and twice in its Dial
    Customize (its own menu list): two rows it tells apart by an icon alone, so the definition places two
    rows in each of those camera groups - two row_at slots, each with its own icon words - and the
    editor's camera layout draws both ("Custom Key/Dial Set. (Still)" and "(Movie)"). Today each group
    holds one of its two rows: the other record family sits in another group, and the camera's second
    row is missing from the layout."""
    icons = hand_tables()["ROW_ICONS"]
    for guide_group in ("Operation Customize", "Dial Customize"):
        listed = [e for e in guide() if e["tab"] == "Setup" and e["group"] == guide_group and e["item"] == DUP_LABEL]
        assert len(listed) == 2, f"the camera lists {DUP_LABEL} twice in {guide_group}"
        rows = [s for s in settings().values()
                if s.get("row") == [DUP_LABEL] and camera_place(s) == ("Setup", guide_group)]
        words = {s["row_at"][0]: (s.get("row_icons") or [None])[0] for s in rows}
        assert len(rows) >= 2 and len(words) == 2, \
            f"Setup > {guide_group}: the definition places {len(words)} {DUP_LABEL} row(s), the camera two"
        assert all(words.values()), f"Setup > {guide_group}: a {DUP_LABEL} row has no icon words"
        assert len(set(words.values())) == 2, f"Setup > {guide_group}: the two {DUP_LABEL} rows share one word"
        if guide_group == "Operation Customize":
            # the words the tracked ROW_ICONS gives this pair, slot by slot
            first, second = sorted(words)
            assert icons[f"Setup > Operation Customize > {DUP_LABEL}"] == words[first]
            assert icons[f"Setup > Operation Customize > {DUP_LABEL}#1"] == words[second]

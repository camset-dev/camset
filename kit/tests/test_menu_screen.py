"""The Focus Area master-detail screen (decision 0028, rule 2): the two new optional definition fields --
"screen": true on a two-pane master record (its option_tree is the camera's left rail) and "pane": "<rail entry
label>" on each right-pane member, naming the rail entry whose pane shows it -- written by kit/definition_update.py
from the SCREEN_PANES hand table and the evidence paths' own grammar ("Focus Area / Spot"), taken by
schemas/definition.schema.json (and the table by schemas/hand-tables.schema.json), and laid out by
camkit.menu_rows as one split-view line (rail + pane members), with an own row that holds sub-rows
(AF Area Registration) folding under a caret. A definition without the fields lays out exactly as before.

Run: .venv/bin/python -m pytest kit/tests/test_menu_screen.py -q
Made-up cameras and settings; nothing talks to a camera and no owner value is held here (decision 0016): the
a1 II's evidence file was read for the shape of its paths alone, and every fixture below is made up.

Golden regeneration expectations (documented, never done from this file): the shipped definition gains
screen/pane only through kit/definition_update.py --write on the mapper's computer; once it has them, the editor's
golden menu file changes shape -- CAMSET_BLESS=1 cargo test the_default_menu_is_the_golden_one, in editor/ --
the Focus Area row becoming a ["screen", keys, depth] line, and kit/tests/test_menu_rows.py's
test_the_default_menu_is_the_editors must then agree with the regenerated file. Until that bless both goldens
stay green, because the shipped definition carries neither field.
"""
import copy
import json

import pytest

from camkit import definitions, menu_rows as mr
from writer import fromdata, hand_tables

import check_public


# ---------------------------------------------------------------- a made-up camera with a two-pane screen

def trow(label, *kids, options=(), state="", why=""):
    """A menu tree row (kit/tools/menu_tree.py's shape, as kit/tests/test_menus.py makes one)."""
    return {"label": label, "state": state, "why": why, "options": list(options), "children": list(kids)}


def page(n, group, *rows):
    return {"page": n, "group": group, "rows": list(rows)}


# The Focus tab: the Focus Area screen row (its rail read as its options: Wide, Zone, Spot), the AF Area
# Registration row (an own setting with the records it stores under it) and an ordinary option row (Metering
# Mode), whose " / " paths are sub-choices today and stay so: a two-pane screen is what the SCREEN_PANES hand
# table declares, never a guess from the option grammar or an option_tree's shape (Drive Mode has one too).
TREE = {"model": "TEST", "firmware": "1.00", "tabs": [{"tab": "Focus", "pages": [
    page("1/1", "Focus Area",
         trow("Focus Area", options=["Wide", "Zone", "Spot"]),
         trow("AF Area Registration"),
         trow("Metering Mode", options=["Multi", "Spot"]))]}], "modes": []}

CAMERA = {"memory_sets": {"modes": {"Stills": [1], "Movie": [2], "S&Q": [3], "Time-lapse": [4]}},
          "live_mode": {"key": "global:0x13bf", "modes": {"0": "Stills", "1": "Movie", "2": "S&Q", "3": "Time-lapse"}},
          "main_tiles": [{"name": "Stills", "tiles": []}, {"name": "Movie", "tiles": []}]}

# The screen master's values and its rail (option_tree): "Spot" is a rail entry with its own choices, never a
# value label, so a "Focus Area / Spot" path is no under_option (as on the a1 II: its Spot values are the sizes).
VALUES = [[0, "Wide"], [1, "Zone"], [2, "Spot: S"], [3, "Spot: M"]]
RAIL = [{"label": "Wide", "value": 0}, {"label": "Zone", "value": 1},
        {"label": "Spot", "options": [[2, "S"], [3, "M"]]}]


def setting(key, name, group, *menus, **more):
    s = {"key": key, "area": key.split(":")[0], "id": int(key[-4:], 16), "name": name, "tab": "Focus",
         "group": group, "order": 9000, "values": [], **more}
    if menus:
        s["proved"] = {"menu": list(menus)}
    return s


def doc(*settings):
    return {"model": "TEST", "tabs": ["Focus"], "layouts": [{"model": "TEST", "firmware": "1.00"}], "menu": [
        {"tab": "Focus", "group": "Focus Area", "label": lab, "order": i}
        for i, lab in enumerate(["Focus Area", "AF Area Registration", "Metering Mode"])],
        "settings": list(settings)}


# The screen's records, in the shape the a1 II's definition holds them (names and keys made up): the master
# record proved on the row itself and through its rail, the records the camera writes beside it, one proved
# through a rail entry ("Focus Area / Spot"), and one no path of it reaches the screen row (the Zone
# positions, proved by way of Camera Set. Memory: its row is given by hand, its pane by SCREEN_PANES).
SETTINGS = [
    setting("global:0x0050", "Focus Area", "Focus Area", "Focus Area", "Focus Area / Spot",
            values=VALUES, option_tree=RAIL),
    setting("global:0x0051", "Spot size memory (horizontal)", "Focus Area", "Focus Area / Spot"),
    setting("global:0x0052", "Focus Area remembered (horizontal)", "Focus Area", "Focus Area"),
    setting("global:0x0053", "Metering Mode", "Focus Area", "Metering Mode", values=[[0, "Multi"], [1, "Spot"]]),
    setting("global:0x0054", "Spot Metering Point", "Focus Area", "Metering Mode / Spot"),
    setting("set:0x0060", "Zone position memory (grid index)", "Focus Area"),
]

HAND_ZONE = {"set:0x0060": {"row": "Focus > Focus Area > Focus Area"}}


def _screen_camera(tmp_path, monkeypatch, panes=None, hand_places=None):
    """A made-up camera TEST_fw1.00 in the test's own data/: its Focus tab's tree on this computer, its
    SCREEN_PANES and HAND_PLACES tables as given; returns (definition_update, a fresh definition doc). The pattern
    of kit/tests/test_menus.py's _test_camera, with no MENUS table: the places alone are the point."""
    import definition_update as S
    key = "TEST_fw1.00"
    data = tmp_path / "data"
    (data / key).mkdir(parents=True)
    (data / key / f"camera_{key}.json").write_text(json.dumps({"model": "TEST", **CAMERA}), encoding="utf-8")
    tables = {"camera": key}
    if panes is not None:
        tables["SCREEN_PANES"] = panes
    if hand_places:
        tables["HAND_PLACES"] = hand_places
    (data / key / f"hand_tables_{key}.json").write_text(json.dumps(tables), encoding="utf-8")
    tree = tmp_path / "tree.json"
    tree.write_text(json.dumps(TREE), encoding="utf-8")
    monkeypatch.setattr(definitions, "DATA", data)
    monkeypatch.setattr(S.help_files, "OWN", data)
    monkeypatch.setattr(definitions, "menu_tree_file", lambda k: tree)
    monkeypatch.setattr(fromdata, "box_orders", lambda k: {})
    return S, doc(*copy.deepcopy(SETTINGS))


# ---------------------------------------------------------------- the writer (kit/definition_update.py)

def test_the_writer_puts_screen_on_the_master_and_pane_from_the_path_grammar(tmp_path, monkeypatch):
    """A two-pane screen is what its SCREEN_PANES hand table entry declares (the master record's key; its inner
    table empty here): the master takes "screen": true, and a member proved through a rail entry takes its
    "pane" from the evidence path's own grammar ("Focus Area / Spot" gives pane "Spot", the rail entry's
    label). Nothing is derived by heuristic: the ordinary option row (Metering Mode) keeps its under_option
    of today and takes neither field, a record proved on the screen row with no rail entry in its paths takes
    no pane, and one no path places takes none either."""
    S, d = _screen_camera(tmp_path, monkeypatch, panes={"global:0x0050": {}})
    whole = S.from_data(d)
    got = {s["key"]: s for s in whole["settings"]}
    assert got["global:0x0050"]["row"] == ["Focus Area"], "the fixture places the master on the screen's row"
    assert got["global:0x0050"]["screen"] is True
    assert got["global:0x0051"]["pane"] == "Spot", "from its proof path's rail entry"
    assert "pane" not in got["global:0x0050"] and "screen" not in got["global:0x0051"]
    assert "screen" not in got["global:0x0052"] and "pane" not in got["global:0x0052"], "proved on the row, no rail entry named"
    assert got["global:0x0053"]["row"] == ["Metering Mode"]
    assert "screen" not in got["global:0x0053"] and "pane" not in got["global:0x0053"], "no screen without the table"
    assert got["global:0x0054"]["under_option"] == "Spot" and "pane" not in got["global:0x0054"], "today's grammar stays"
    assert "pane" not in got["set:0x0060"] and "screen" not in got["set:0x0060"], "no path, no row, no pane"
    # both fields are public: the lean file the editor reads alone keeps them (decision 0016 splits evidence, not these)
    public = {s["key"]: s for s in definitions.split(whole)[0]["settings"]}
    assert public["global:0x0050"].get("screen") is True and public["global:0x0051"].get("pane") == "Spot"
    assert check_public.menu_problems(whole) == []


def test_the_hand_tables_section_places_a_member_proved_off_the_rail(tmp_path, monkeypatch):
    """A pane member whose proofs never went through the screen row (the Zone positions, proved by way of
    Camera Set. Memory): HAND_PLACES gives its row on the screen, as the shipped definition holds them, and
    the SCREEN_PANES entry for the record gives its rail entry. Refusals name the table in plain words: a pane
    label that is no rail entry of the master's option_tree, a master key the definition lacks, and a master
    with no option_tree (no rail for its panes to name)."""
    S, d = _screen_camera(tmp_path, monkeypatch, panes={"global:0x0050": {"set:0x0060": "Zone"}}, hand_places=HAND_ZONE)
    got = {s["key"]: s for s in S.from_data(d)["settings"]}
    assert got["set:0x0060"]["row"] == ["Focus Area"] and got["set:0x0060"]["pane"] == "Zone"
    assert got["global:0x0050"]["screen"] is True
    # a pane label no rail entry bears
    S, d = _screen_camera(tmp_path / "b", monkeypatch, panes={"global:0x0050": {"set:0x0060": "Nowhere"}}, hand_places=HAND_ZONE)
    with pytest.raises(hand_tables.Refused) as e:
        S.from_data(d)
    assert "SCREEN_PANES" in str(e.value.code) and "Nowhere" in str(e.value.code)
    # a master key the definition lacks
    S, d = _screen_camera(tmp_path / "c", monkeypatch, panes={"global:0x9999": {}}, hand_places=HAND_ZONE)
    with pytest.raises(hand_tables.Refused) as e:
        S.from_data(d)
    assert "SCREEN_PANES" in str(e.value.code) and "global:0x9999" in str(e.value.code)
    # a master with no option_tree: the rail its panes would name is not there
    S, d = _screen_camera(tmp_path / "d", monkeypatch, panes={"global:0x0050": {}}, hand_places=HAND_ZONE)
    {s["key"]: s for s in d["settings"]}["global:0x0050"].pop("option_tree")
    with pytest.raises(hand_tables.Refused) as e:
        S.from_data(d)
    assert "SCREEN_PANES" in str(e.value.code) and "global:0x0050" in str(e.value.code)


# ---------------------------------------------------------------- the published schemas

def test_the_definition_schema_takes_screen_and_pane():
    """schemas/definition.schema.json, $defs/setting: both fields optional (an old definition validates as it
    stands), screen a flag and pane a rail entry's label, each wrong type refused (the schema holds
    additionalProperties: false, so today it refuses the fields themselves)."""
    import jsonschema
    schema = json.loads((definitions.ROOT / "schemas" / "definition.schema.json").read_text(encoding="utf-8"))
    check = jsonschema.Draft202012Validator(schema["$defs"]["setting"])
    base = {"key": "global:0x0050", "area": "global", "id": 0x0050, "name": "Focus Area", "tab": "Focus",
            "group": "Focus Area", "order": 1, "values": VALUES, "in_sets": False, "scalar": True,
            "row": ["Focus Area"], "row_at": [14]}
    check.validate(base)                                   # without the fields: as before
    check.validate({**base, "screen": True})               # the two-pane master's flag
    check.validate({**base, "pane": "Spot"})               # a right-pane member's rail entry
    for bad in ({**base, "screen": "yes"}, {**base, "screen": None},
                {**base, "pane": 3}, {**base, "pane": True}, {**base, "pane": ""}):
        assert list(check.iter_errors(bad)), bad           # a wrong type is refused


def test_the_hand_tables_schema_takes_screen_panes():
    """schemas/hand-tables.schema.json: the SCREEN_PANES table, by the master record's key (a setting's key,
    as HAND_PLACES keys are), each entry the pane labels of the members proved off the rail, by their keys; an
    empty entry declares the screen with every pane from the path grammar. A master key that is no setting's
    key, an entry that is no table of members, and a pane that is no label are refused."""
    import jsonschema
    schema = json.loads((definitions.ROOT / "schemas" / "hand-tables.schema.json").read_text(encoding="utf-8"))
    check = jsonschema.Draft202012Validator(schema)
    check.validate({"camera": "TEST_fw1.00", "SCREEN_PANES": {"global:0x0050": {}}})
    check.validate({"camera": "TEST_fw1.00", "SCREEN_PANES": {"global:0x0050": {"set:0x0060": "Zone"}}})
    for bad in ({"camera": "TEST_fw1.00", "SCREEN_PANES": {"0x0050": {}}},                    # no setting's key
                {"camera": "TEST_fw1.00", "SCREEN_PANES": {"global:0x0050": "Zone"}},          # no member table
                {"camera": "TEST_fw1.00", "SCREEN_PANES": {"global:0x0050": {"set:0x0060": 3}}},   # no label
                {"camera": "TEST_fw1.00", "SCREEN_PANES": {"global:0x0050": {"set:0x0060": ""}}}):  # an empty label
        assert list(check.iter_errors(bad)), bad


# ---------------------------------------------------------------- the kit's layout twin (camkit.menu_rows)

def s(key, name, row, at, under=None, values=(), **more):
    """A setting as the twin's own tests make one (kit/tests/test_menu_rows.py's s())."""
    return {"key": key, "area": "global", "id": 1, "name": name, "tab": "Focus", "group": "Focus Area",
            "order": 46, "row": list(row), "row_at": list(at), "under_option": under, "in_sets": False,
            "values": [[i, lab] for i, lab in enumerate(values)], **more}


def split_rows(with_fields=True):
    """The Focus Area group as the a1 II's definition holds it (made up): the screen's master record (not its
    row's own setting: the row's records all bear other names, so today the row lays out as a heading with
    every record under it), a member per pane, a sibling no pane claims, the AF Area Registration own row with
    two of the records it stores, and a row alone."""
    master = s("fa", "Focus Area memory (horizontal)", ["Focus Area"], [14],
               values=["Wide", "Zone", "Spot: S", "Spot: M"], option_tree=RAIL,
               **({"screen": True} if with_fields else {}))
    zone = s("zp", "Zone position memory (grid index)", ["Focus Area"], [14],
             **({"pane": "Zone"} if with_fields else {}))
    spot = s("sp", "Spot size memory (horizontal)", ["Focus Area"], [14],
             **({"pane": "Spot"} if with_fields else {}))
    kept = s("rk", "Focus Area remembered (horizontal)", ["Focus Area"], [14])
    reg = s("ar", "AF Area Registration", ["AF Area Registration"], [18], values=["Set 1", "Set 2", "Set 3"])
    sub1 = s("r1", "Registered AF area: kind (horizontal)", ["AF Area Registration"], [18])
    sub2 = s("r2", "Registered AF area: area (horizontal)", ["AF Area Registration"], [18])
    other = s("tr", "Tracking", ["Tracking"], [20])
    return [[x] for x in (master, zone, spot, kept, reg, sub1, sub2, other)]


def test_a_screen_row_lays_out_as_a_split_view():
    """The screen's row is one ("screen", index, depth) line -- the master record's row, at the heading's
    place -- where today the row lays out as a heading with every record under it; the pane members are the
    rail's panes (screen_panes: one entry per rail entry of the master's option_tree, in the rail's order,
    each holding the indexes of the rows whose first setting's pane names it, empty panes included) and the
    siblings no pane claims are the "Also kept on this screen" section (also_kept, the master's own row left
    out: the screen line is that row). A pane label no rail entry bears is never lost: also_kept holds it.
    A master whose option_tree does not fit its values has no rail to draw: the row lays out as today."""
    r = split_rows()
    assert mr.lay_out(r) == [("screen", 0, 0), ("row", 4, 0), ("row", 5, 1), ("row", 6, 1), ("row", 7, 0)]
    assert mr.screen_panes(r[0][0], r) == [("Wide", []), ("Zone", [1]), ("Spot", [2])]
    assert mr.also_kept(r[0][0], r) == [3]
    stray = [list(x) for x in r]
    stray[3] = [{**r[3][0], "pane": "Nowhere"}]
    assert mr.screen_panes(stray[0][0], stray) == [("Wide", []), ("Zone", [1]), ("Spot", [2])]
    assert mr.also_kept(stray[0][0], stray) == [3], "a pane no rail entry bears stays in the also-kept section"
    no_tree = [list(x) for x in r]
    no_tree[0] = [{**r[0][0], "option_tree": []}]
    assert mr.lay_out(no_tree)[0] == ("heading", "Focus Area", 0, ["Focus Area"]), "no rail: today's layout"
    assert not any(x[0] == "screen" for x in mr.lay_out(no_tree))
    assert mr.screen_panes(no_tree[0][0], no_tree) == [] and mr.also_kept(no_tree[0][0], no_tree) == []
    # the flag is what makes the screen, never the tree's shape alone (Drive Mode has an option_tree too)
    no_flag = split_rows(with_fields=False)
    assert not any(x[0] == "screen" for x in mr.lay_out(no_flag))
    assert mr.screen_panes(no_flag[0][0], no_flag) == [] and mr.also_kept(no_flag[0][0], no_flag) == []


def test_an_own_row_with_sub_rows_folds():
    """AF Area Registration (an own row with the records it stores under it) folds: hidden() -- which folded
    Line::Heading alone before -- hides the deeper lines under an own ("row", ...) line whose fold id is
    folded, its id the row's own (fold_id of its labels and places), and own_row_fold_id says which lines a
    caret folds (None for a screen line, a sub-row, and an own row alone). In a mode's menu the id is led by
    the mode's name, as a heading's is, so it folds apart from the Stills row of the same labels."""
    r = split_rows()
    lines = mr.lay_out(r)
    caret = mr.fold_id(["AF Area Registration"], [18])
    assert caret == ["AF Area Registration@18"]
    assert mr.own_row_fold_id(lines, r, 1) == caret
    assert mr.own_row_fold_id(lines, r, 0) is None, "a screen line: its also-kept section is the viewer's own"
    assert mr.own_row_fold_id(lines, r, 2) is None, "a sub-row is not the own row"
    assert mr.own_row_fold_id(lines, r, 4) is None, "an own row alone has nothing to fold"
    assert mr.hidden(lines, r, lambda i: i == caret) == [False, False, True, True, False]
    assert mr.hidden(lines, r, lambda i: False) == [False] * 5
    # a heading still folds as before, and the caret leaves the screen line shown
    head = mr.fold_id(["Focus Area"], [14])
    plain_rows = split_rows(with_fields=False)
    plain = mr.lay_out(plain_rows)
    assert mr.hidden(plain, plain_rows, lambda i: i == head) == \
        [False, True, True, True, True, False, False, False, False]
    # in a mode's menu: the id led by the mode's name, folding apart from the Stills row of the same labels
    movie = [list(x) for x in r]
    for i in (4, 5, 6):
        movie[i] = [{**r[i][0], "row_mode": "Movie"}]
    mlines = mr.lay_out(movie)
    assert ("mode", "Movie") in mlines
    at = mlines.index(("row", 4, 0))
    movie_id = mr.own_row_fold_id(mlines, movie, at)
    assert movie_id == ["Movie", "AF Area Registration@18"] and movie_id != caret
    assert mr.hidden(mlines, movie, lambda i: i == movie_id) == [False, False, False, False, True, True]


def test_a_definition_without_the_fields_lays_out_as_before():
    """The golden guard: a definition without screen/pane (every old definition, and the shipped a1 II one
    until kit/definition_update.py --write writes them) lays out exactly as today -- the screen's row a heading
    with every record under it, the own row and its sub-rows as they were. This test passes on the code as it
    stands and must keep passing (the split-view helpers' own no-field cases are the test above's)."""
    r = split_rows(with_fields=False)
    assert mr.lay_out(r) == [("heading", "Focus Area", 0, ["Focus Area"]),
                             ("row", 0, 1), ("row", 1, 1), ("row", 2, 1), ("row", 3, 1),
                             ("row", 4, 0), ("row", 5, 1), ("row", 6, 1), ("row", 7, 0)]

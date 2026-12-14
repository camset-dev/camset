"""The camera's menu rows a settings file does not hold, in the kit's twin of the editor's layout (owner-approved
design 2026-11-24, "show every camera menu row, mark the non-file ones"; decision 0028's parity, decision 0016's
made-up fixtures).

The definition's top-level "menu" array (schemas/definition.schema.json: the camera's top rows, {tab, group, label,
order}, written by kit/writer/fromdata.py's menu_list) lists rows no setting claims - Voice Memo, Protect, Rating,
Delete, Crop, Format, Version, Display Serial Number, the network-identity rows: 63 of the a1 II's 262. The design:
in the camera layout, a menu row no setting of the group claims (no placed setting whose row[0] is its label) becomes
a no-record line - the twin's ("no_record", label, depth, at), the editor's Line::NoRecord (its own integration test,
editor/tests/no_record_rows.rs) - dimmed static text in the views, with a "Camera only" chip and a hover, no value,
no Compare arrows, no proof, nothing editable; the label is the camera's own (decision 0028), and `at` is the menu
row's `order`, which names the line uniquely. A preference ("Show rows the file does not hold", on by default)
toggles them: off, the group lays out exactly as before the design.

The seam pinned here is the twin's lay_out (kit/camkit/menu_rows.py): lay_out(rows, menu=(), show_no_record=True),
`menu` the definition's menu rows of this group (the caller filters by (tab, group), as the views assemble their
groups: kit/tools/proof_viewer.py's tree and the editor's Menu). The defaults keep every existing caller - the
golden comparison in kit/tests/test_menu_rows.py, the proof viewer - laying out exactly as before until it passes
menu rows; a definition without a "menu" array (every old one) has none to pass.

Run: CAMSET_OCR=rapidocr TERM=xterm-256color .venv/bin/python -m pytest kit/tests/test_no_record_rows.py -q
"""
from camkit import definitions, menu_rows as mr, paths


def s(key, name, row, at, under=None, values=(), **more):
    """A setting as the editor's tests make one (kit/tests/test_menu_rows.py, s())."""
    return {"key": key, "area": "global", "id": 1, "name": name, "tab": "Playback", "group": "Selection/Memo",
            "order": 46, "row": list(row), "row_at": list(at), "under_option": under, "in_sets": False,
            "values": [[i, lab] for i, lab in enumerate(values)], **more}


# a fixture definition in the shape of the a1 II's Playback tab (labels as the camera draws them, settings made up:
# no owner value reaches a tracked file, decision 0016): Selection/Memo, where the rows the file does not hold
# (Protect, Rating, Clip Flag) interleave the ones it does (Rating Set(Custom Key), Voice Memo, Voice Memo Play
# Vol.), and Edit, where "Rotate" is claimed by a setting under it (a heading, not a row of its own).
MENU = [
    {"tab": "Playback", "group": "Selection/Memo", "label": "Protect", "order": 151},
    {"tab": "Playback", "group": "Selection/Memo", "label": "Rating", "order": 152},
    {"tab": "Playback", "group": "Selection/Memo", "label": "Rating Set(Custom Key)", "order": 153},
    {"tab": "Playback", "group": "Selection/Memo", "label": "Clip Flag", "order": 154},
    {"tab": "Playback", "group": "Selection/Memo", "label": "Voice Memo", "order": 155},
    {"tab": "Playback", "group": "Selection/Memo", "label": "Voice Memo Play Vol.", "order": 156},
    {"tab": "Playback", "group": "Edit", "label": "Crop", "order": 162},
    {"tab": "Playback", "group": "Edit", "label": "Rotate", "order": 163},
    {"tab": "Playback", "group": "Edit", "label": "Copy", "order": 164},
]

FIXTURE = {
    "tabs": ["Playback"],
    "menu": MENU,
    "settings": [
        s("rs", "Rating Set(Custom Key)", ["Rating Set(Custom Key)"], [3]),
        s("vm", "Voice Memo", ["Voice Memo"], [5]),
        s("vp", "Voice Memo Play Vol.", ["Voice Memo Play Vol."], [6]),
        s("ml", "Memo Length", [], []),
        s("ra", "Rotate Angle", ["Rotate", "Angle"], [2, 0], group="Edit"),
    ],
}


def groups_of(doc):
    """The fixture's groups as the views assemble them (Menu.groups), by name."""
    menu = mr.Menu(doc)
    settings = [x for x in mr.shown(doc) if menu.entry_of(x) == "Playback"]
    return {name: rows for name, fam, rows in menu.groups("Playback", settings) if not fam}


def laid(doc, name, show=True):
    """The group's lines with its menu rows, as the proof viewer and the editor's Menu would pass them: the
    definition's "menu" filtered to the group's (tab, group)."""
    rows = groups_of(doc)[name]
    gm = [m for m in doc.get("menu") or [] if m["tab"] == "Playback" and m["group"] == name]
    return mr.lay_out(rows, menu=gm, show_no_record=show)


def no_record(lines):
    return [x for x in lines if x[0] == "no_record"]


def test_menu_rows_no_setting_claims_become_no_record_lines():
    """The group's menu rows no placed setting claims (none whose row[0] is the label) come as ("no_record", label,
    depth, at) lines, in the camera's order, interleaved with the rows the file holds, each with the camera's own
    label (decision 0028) and the menu row's `order` as its `at`."""
    assert laid(FIXTURE, "Selection/Memo") == [
        ("no_record", "Protect", 0, 151),
        ("no_record", "Rating", 0, 152),
        ("row", 0, 0),                                  # Rating Set(Custom Key): the file holds it
        ("no_record", "Clip Flag", 0, 154),
        ("row", 1, 0),                                  # Voice Memo
        ("row", 2, 0),                                  # Voice Memo Play Vol.
        ("more",), ("row", 3, 0),                       # what the definition places nowhere stays last
    ]


def test_a_menu_row_claimed_by_a_heading_is_no_no_record_line():
    """A menu row is claimed by any placed setting whose row[0] is its label - one under it too, where the row lays
    out as a heading with its settings below (Edit's "Rotate", claimed by "Rotate Angle" on ["Rotate", "Angle"]):
    no no-record line for it, and its heading and rows are unchanged."""
    assert laid(FIXTURE, "Edit") == [
        ("no_record", "Crop", 0, 162),
        ("heading", "Rotate", 0, ["Rotate"]), ("row", 0, 1),
        ("no_record", "Copy", 0, 164),
    ]


def test_the_rows_the_file_holds_are_unchanged():
    """The no-record lines are additions only: with them filtered out, the group's lines are exactly the ones
    lay_out gives without any menu rows - same rows, same depths, same order - and no claimed label ever appears
    on a no-record line."""
    lines = laid(FIXTURE, "Selection/Memo")
    assert [x for x in lines if x[0] != "no_record"] == mr.lay_out(groups_of(FIXTURE)["Selection/Memo"])
    claimed = {"Rating Set(Custom Key)", "Voice Memo", "Voice Memo Play Vol."}
    assert not {x[1] for x in no_record(lines)} & claimed


def test_the_no_record_line_is_a_kind_of_its_own():
    """The marker is a kind of its own - "no_record", not a heading, row, mode, screen or more - and the line holds
    no row index: there is no setting behind it, so no value, no Compare arrows and no proof can attach to it (the
    views draw it static and dimmed, with the "Camera only" chip)."""
    lines = laid(FIXTURE, "Selection/Memo")
    kinds = {x[0] for x in lines}
    assert "no_record" in kinds and not kinds & {"heading", "mode", "screen"}
    for x in no_record(lines):
        assert len(x) == 4 and isinstance(x[1], str) and isinstance(x[2], int) and isinstance(x[3], int)
    # the rows the file holds stay the lines' only indexes (the other views walk them by index)
    assert [x[1] for x in lines if x[0] == "row"] == [0, 1, 2, 3]


def test_the_preference_hides_the_no_record_lines():
    """"Show rows the file does not hold" off (show_no_record=False): the group lays out exactly as before the
    design - no no-record line, every other line as it was. An empty menu - a definition without the array -
    changes nothing either way the preference stands."""
    rows = groups_of(FIXTURE)["Selection/Memo"]
    gm = [m for m in MENU if m["group"] == "Selection/Memo"]
    assert mr.lay_out(rows, menu=gm, show_no_record=False) == mr.lay_out(rows)
    assert not no_record(mr.lay_out(rows, menu=gm, show_no_record=False))
    assert mr.lay_out(rows, menu=[]) == mr.lay_out(rows)
    assert mr.lay_out(rows, menu=[], show_no_record=False) == mr.lay_out(rows)
    doc = {"tabs": FIXTURE["tabs"], "settings": FIXTURE["settings"]}          # no "menu"
    assert not no_record(laid(doc, "Selection/Memo"))


def test_a_group_without_menu_rows_lays_out_as_before():
    """The golden guard on the twin's side, through today's one-argument call alone (it passes before the design
    lands and must keep passing after): no menu rows - the kwarg left out, as every caller today does (the proof
    viewer's `lay_out(rows)`, the golden comparison in kit/tests/test_menu_rows.py) - and lay_out is exactly what
    it was, so a definition without the "menu" array (every old one) renders as before and the shipped a1 II Menu
    golden needs no bless until the views pass menu rows."""
    rows = groups_of(FIXTURE)["Selection/Memo"]
    assert mr.lay_out(rows) == [("row", 0, 0), ("row", 1, 0), ("row", 2, 0), ("more",), ("row", 3, 0)]
    edit = groups_of(FIXTURE)["Edit"]
    assert mr.lay_out(edit) == [("heading", "Rotate", 0, ["Rotate"]), ("row", 0, 1)]


def test_the_a1s_definition_holds_rows_the_file_does_not():
    """Grounded on the shipped definition (editor/definitions/ILCE-1M2_fw4.00.json): its "menu" array holds rows no
    setting claims - in Playback alone, Protect, Rating, Clip Flag, Voice Memo, Delete, Crop, Rotate, Copy and
    others - and every group of the tab lays each unclaimed row out as exactly one no-record line, in the camera's
    order, and no claimed one. The oracle is the definition's own data (its menu rows and its settings' row[0] per
    camera tab and group), not the layout's internals."""
    doc = definitions.load_public(paths.A1II)
    groups = groups_of(doc)
    mrows = [m for m in doc["menu"] if m["tab"] == "Playback"]
    assert mrows, "the shipped definition lists the camera's Playback rows"
    total = 0
    for gname, rows in groups.items():
        gm = [m for m in mrows if m["group"] == gname]
        lines = mr.lay_out(rows, menu=gm)
        got = [x[1] for x in no_record(lines)]
        tops = {r[0]["row"][0] for r in rows if mr.placed(r[0])}
        claimed_paths = {tuple(r[0]["row"]) for r in rows if mr.placed(r[0])}
        unclaimed = [m for m in sorted(gm, key=lambda m: m["order"])
                     if (tuple(m["path"]) not in claimed_paths if "path" in m else m["label"] not in tops)]
        want = [m["label"] for m in unclaimed]
        assert got == want, f"Playback > {gname}: the no-record lines are not the unclaimed menu rows"
        assert [x[3] for x in no_record(lines)] == [m["order"] for m in unclaimed]
        total += len(got)
    assert total >= 1, "the shipped definition has menu rows no setting claims (the recon found 14 in Playback)"

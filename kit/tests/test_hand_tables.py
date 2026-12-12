"""A camera's hand tables as a data file (data/<model>_fw<fw>/hand_tables_<model>_fw<fw>.json, read by
kit/writer/hand_tables.py): each table in the shape the writer reads, the hand evidence put back into them, a camera
with no file given empty tables (the plain pass, as before), and a file that does not fit refused in plain words. Made-up
cameras and files where a test needs them; the a1 II's file as shipped."""
import json
import re
import subprocess
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import ROOT, datafiles, definitions, paths  # noqa: E402
from writer import hand_evidence, hand_tables  # noqa: E402
# imported before any test points the kit at a data folder of its own: it binds the a1 II's tables as it is imported
import definition_update  # noqa: E402,F401

A1 = paths.A1II
CAM = "ILCE-0X0_fw1.00"             # a made-up camera


def a_camera(monkeypatch, tmp_path, tables=None, camera=CAM) -> Path:
    """A data folder and an evidence folder of the test's own; the made-up camera's tables file when `tables` is given
    (its JSON text, or a dict written as JSON). Returns the file's path."""
    monkeypatch.setattr(definitions, "DATA", tmp_path / "data")
    monkeypatch.setattr(definitions, "EVIDENCE_DIR", tmp_path / "evidence")
    (tmp_path / "evidence").mkdir()
    p = datafiles.hand_tables_file(camera)
    if tables is not None:
        p.parent.mkdir(parents=True)
        p.write_text(tables if isinstance(tables, str) else json.dumps({"camera": camera, **tables}), encoding="utf-8")
    return p


def test_a_camera_with_no_hand_tables_file_has_every_table_empty(monkeypatch, tmp_path):
    """Another mapper's camera, with no hand tables file: every table the writer reads is there and empty, in its
    shape, and no evidence is put back; kit/definition_update.py gives it the plain pass, as before the tables were data
    (test_definitions.py: test_the_a1_pass_runs_for_the_a1_definition_only)."""
    a_camera(monkeypatch, tmp_path)
    got = hand_tables.load(CAM)
    assert got.HAND_EVIDENCE is None
    assert {n: getattr(got, n) for n in hand_tables.TABLES} == hand_tables.empty()
    assert set(vars(got)) == set(hand_tables.TABLES) | {"HAND_EVIDENCE"}
    assert (type(got.KEEP_LABELS), type(got.COPY_MODES_UNKNOWN), type(got.NOT_OFFERED), got.ORIENTED, got.ISO_TABLE) == \
        (set, frozenset, list, None, None)


def test_a_made_up_camera_runs_the_plain_pass_with_its_own_tables(monkeypatch, tmp_path):
    """A camera other than the a1 II takes the plain pass (definition_update dispatches to generic_main), and the plain
    pass reads that camera's own hand tables, never the a1 II's that definition_update binds for its own pass
    (kit/tests/test_plain_hand_tables.py has what each table does there)."""
    import definition_update as S
    from writer import generic
    a_camera(monkeypatch, tmp_path, {"KEEP_LABELS": ["global:0x0001"]})
    called = []
    monkeypatch.setattr(S, "generic_main", lambda target, run, write, force=False, accept_stale=False, accept_lost=None:
                        called.append(target.stem))
    monkeypatch.setattr(S, "RUN_ROOT", Path("/nowhere") / CAM)
    monkeypatch.setattr(sys, "argv", ["definition_update.py"])
    S.main()
    assert called == [CAM]
    got = []
    monkeypatch.setattr(generic, "plain", lambda target, run, write, force, accept_stale, tables, evidence, accept_lost=None:
                        got.append(tables))
    generic.generic_main(definitions.path(CAM), Path("/nowhere") / CAM / "kit2_pass2", False)
    (tables,) = got
    assert (sorted(tables.KEEP_LABELS), tables.NOT_OFFERED, tables.HAND_PROOFS) == (["global:0x0001"], [], {})


def test_the_a1_iis_tables_are_in_the_shapes_the_writer_reads():
    """The a1 II's file read without evidence: key lists are sets, rows tuple-keyed dicts in the file's order, a
    reason a (kind, day, why) tuple, a not-offered mark's table a tuple, the orientation pattern compiled, and every
    entry under its canonical table name."""
    T = hand_tables.load(A1, evidence=False)
    assert T.HAND_EVIDENCE is None
    assert isinstance(T.KEEP_LABELS, set) and isinstance(T.COPY_MODES_UNKNOWN, frozenset)
    assert list(T.CAROUSEL)[:3] == [("global:0x0350", 2), ("global:0x0e06", 2), ("global:0x0e68", 3)]
    assert T.VALUE_FIXES[("global:0x118b", 1)] == "Time-lapse" and T.FRAME_STEPS[("Large", "Custom 1")] == (56, 38)
    assert all(isinstance(v, tuple) and len(v) == 3 and v[1] is None for v in T.UNPROVED.values())
    assert T.NEW_LIKE["global:0x0b63"] == ("global:0x0b65", "ISO Range Limit (upper)")
    assert T.DEFERRED_WRITE_NOTES[0x16bd].startswith(" The second copy of this box") and isinstance(T.COPY_MODES, tuple)
    assert T.NOT_OFFERED[0]["table"] == ("Custom Key/Dial Set.", "Dial/Wheel")
    assert T.PICKER_LISTS["Fn Menu (Playback)"]["table"] == ("Fn Menu Settings (playback)", None)
    assert T.ORIENTED.search("Focus Area [Switch V/H AF Area = AF Point + AF Area, camera grip up]")[1] == "grip up"
    assert T.ORIENTED.search("Focus Area [Switch V/H AF Area = AF Point + AF Area, camera grip down, Vertical Display "
                             "Off]")[1] == "grip down"
    assert len(T.NEW_RECORDS) >= 28
    assert set(vars(T)) == set(hand_tables.TABLES) | {"HAND_EVIDENCE"}


def test_the_shipped_file_holds_no_key_and_no_row_twice():
    """JSON keeps the last of two equal keys without a word, so a table entry given twice would vanish: the shipped
    file holds every object's keys once, and every tuple-keyed table's rows once (the reader refuses either)."""
    for p in sorted((ROOT / "data").glob("*/hand_tables_*_fw*.json"), key=lambda p: p.as_posix()):
        twice = []

        def once(pairs, p=p, twice=twice):
            keys = [k for k, _ in pairs]
            twice.extend(k for k in set(keys) if keys.count(k) > 1)
            return dict(pairs)
        doc = json.loads(p.read_text(encoding="utf-8"), object_pairs_hook=once)
        assert twice == [], (p.name, twice)
        for name in ("CAROUSEL", "VALUE_FIXES", "EXTRA_VALUES", "FRAME_STEPS"):
            rows = [tuple(r[:2]) for r in doc.get(name) or []]
            assert len(rows) == len(set(rows)), (p.name, name)
        hand_tables.read(p, p.parent.name)              # and the reader takes it


def j(**tables) -> str:
    """A made-up camera's tables file holding `tables`, as JSON text."""
    return json.dumps({"camera": CAM, **tables})


ENTRY = {"like": "global:0x0003", "name": "A", "values": [], "note": ""}
NOT_OFFERED = {"key": "global:0x0001", "values": [1], "why": "Not on its list.", "menu": "Row"}
PICKER = {"keys": "^global:0x0001\\[", "walk": "^Fn / Upper / 1$", "table": ["Fn", None], "why": "Walked full circle."}
APART = {"setting": "global:0x0002", "apart": [1], "untick_sets": 0}
SPOT = {"places": [["set:0x0001", "set:0x0002"]], "limits": [{"areas": ["Spot: M"], "x": [80, 560], "y": [72, 408]}]}
BOXES = {"inside": {"x": [46, 594], "y": [42, 438]}, "sizes_tried": {"x": [402], "y": [182]},
         "boxes": [{"areas": ["Custom 1"], "size": ["set:0x0011", "set:0x0010"], "places": [["set:0x0003", "set:0x0004"]]}]}
# the same, their limits picked by a setting ("by"): each limit's values ("when"), each value's picture with the grid;
# how each shooting mode picks them (in_modes), on the entry and on a box for its places alone
MODES = [{"modes": ["Stills"]}, {"modes": ["Movie"], "as": 1}, {"modes": ["S&Q"], "as": 1, "inferred": True}]
BY_SPOT = {"places": SPOT["places"], "by": "global:0x0040", "in_modes": MODES, "limits": [
    {"areas": ["Spot: M"], "when": [0], "x": [80, 560], "y": [72, 408]}, {"areas": ["Spot: M"], "when": [1], "x": [80, 560], "y": [41, 439]}]}
BY_BOXES = {"by": "global:0x0040", "grid": {"x": 640, "y": 480}, "inside": {"x": [46.25, 593.75], "y": [41.875, 438.125]},
            "in_modes": MODES[:1],
            "pictures": [{"when": [0], "x": [1, 1], "y": [1, 1], "sizes_tried": {"x": [402], "y": [182]}},
                         {"when": [1], "x": [1, 1], "y": [27, 32]}],
            "boxes": [*BOXES["boxes"], {"areas": ["Custom 1"], "size": ["set:0x0013", "set:0x0012"],
                                        "places": [["set:0x0005", "set:0x0006"]], "in_modes": MODES}]}
DEEP = 100000                      # deeper than Python's parser follows


@pytest.mark.parametrize("text, words", [
    # a key or a row twice, another camera, an unknown table, not JSON
    ('{"camera": "ILCE-0X0_fw1.00", "SETTING_OVERRIDES": {"global:0x0001": {"name": "A"}, "global:0x0001": {"name": "B"}}}',
     "'global:0x0001' is there twice"),
    (j(CAROUSEL=[["global:0x0001", 1, "A"], ["global:0x0001", 1, "B"]]), "CAROUSEL holds ('global:0x0001', 1) twice"),
    (j(KEEP_LABELS=["global:0x0001", "global:0x0001"]), "KEEP_LABELS holds 'global:0x0001' twice"),
    ('{"camera": "ILCE-9X9_fw1.00"}', "its camera is 'ILCE-9X9_fw1.00'"),
    (j(NEW_TABLE={}), "the kit knows no table 'NEW_TABLE'"),
    ('{"camera": "ILCE-0X0_fw1.00", ', "cannot be read as JSON"),
    ('{"camera": "ILCE-0X0_fw1.00", "ZONE": [[NaN, "A"]]}', "cannot be read as JSON (NaN is no number JSON has)"),
    ('{"camera": "ILCE-0X0_fw1.00", "ZONE": [[-Infinity, "A"]]}', "-Infinity is no number JSON has"),
    ('{"camera": "ILCE-0X0_fw1.00", "ZONE": ' + "[" * DEEP + "]" * DEEP + "}", "nested deeper than the reader follows"),
    ('{"camera": "ILCE-0X0_fw1.00", "ZONE": ' + "[" * 50000 + "]" * 50000 + "}", "nested deeper than the reader follows"),
    ('{"camera": "ILCE-0X0_fw1.00", "ZONE": ' + "[" * (hand_tables.MAX_DEPTH + 1) + "]" * (hand_tables.MAX_DEPTH + 1) + "}",
     "nested deeper than the reader follows"),
    # a table of the wrong JSON type: refused, never iterated as another (a string as a list of its letters)
    (j(NEW_LIKE=[]), "NEW_LIKE is not in its shape: the table is an array, not an object"),
    (j(DEFERRED_WRITE_NOTES=["x"]), "DEFERRED_WRITE_NOTES is not in its shape: the table is an array, not an object"),
    (j(UNPROVED=[]), "UNPROVED is not in its shape: the table is an array, not an object"),
    (j(NOT_OFFERED={"global:0x0001": NOT_OFFERED}), "NOT_OFFERED is not in its shape: the table is an object, not an array"),
    (j(KEEP_LABELS="abc"), "KEEP_LABELS is not in its shape: the table is a string, not an array"),
    (j(COPY_MODES_UNKNOWN="abc"), "COPY_MODES_UNKNOWN is not in its shape: the table is a string, not an array"),
    (j(COPY_MODES="Stills"), "COPY_MODES is not in its shape: the table is a string, not an array"),
    (j(CAROUSEL={"global:0x0001": {"1": "A"}}), "CAROUSEL is not in its shape: the table is an object, not an array"),
    (j(FRAME_STEPS={"Standard": {}}), "FRAME_STEPS is not in its shape: the table is an object, not an array"),
    (j(ZONE={"0": "Centre"}), "ZONE is not in its shape: the table is an object, not an array"),
    (j(SETTING_OVERRIDES=[]), "SETTING_OVERRIDES is not in its shape: the table is an array, not an object"),
    (j(ISO_TABLE=["global:0x0334"]), "ISO_TABLE is not in its shape: the table is an array, not a string"),
    (j(MY_MENU_EMPTY="(empty)"), "MY_MENU_EMPTY is not in its shape: the table is a string, not an object"),
    # an entry or an item of the wrong type, or without a field the writer reads
    (j(NOT_OFFERED=["x"]), "NOT_OFFERED is not in its shape: mark 0 is a string, not an object"),
    (j(NOT_OFFERED=[{**NOT_OFFERED, "values": 1}]), "mark 0's 'values' is a whole number, not an array"),
    (j(NOT_OFFERED=[{k: v for k, v in NOT_OFFERED.items() if k != "why"}]), "mark 0 has no 'why'"),
    (j(NOT_OFFERED=[{**NOT_OFFERED, "table": "Dial/Wheel"}]), "mark 0's table is 'Dial/Wheel', not [table, page or null]"),
    (j(UNPROVED={"global:0x0001": "abc"}), "UNPROVED is not in its shape: 'global:0x0001' is 'abc', not [kind, null, why]"),
    (j(UNPROVED={"global:0x0001": ["state", None]}), "'global:0x0001' is ['state', None], not [kind, null, why]"),
    (j(UNPROVED={"global:0x0001": ["state", "2026-01-02", "Why."]}), "(the day is the hand evidence's)"),
    (j(KEEP_LABELS=[1]), "KEEP_LABELS is not in its shape: item 0 is a whole number, not a string"),
    (j(COPY_MODES=["Stills"]), "COPY_MODES is not in its shape: item 0 is a string, not an array"),
    (j(NEW_LIKE={"global:0x0001": ["global:0x0002", "A"]}), "'global:0x0001' is an array, not an object"),
    (j(NEW_LIKE={"global:0x0001": {"name": "A"}}), "NEW_LIKE is not in its shape: 'global:0x0001' has no 'like'"),
    (j(DEFERRED_WRITE_NOTES={"5821": "x"}), "DEFERRED_WRITE_NOTES is not in its shape: '5821' is not a record id"),
    (j(DEFERRED_WRITE_NOTES={"0x16bd": 1}), "DEFERRED_WRITE_NOTES is not in its shape: '0x16bd' is a whole number, not a string"),
    (j(CAROUSEL=[["global:0x0001", "1", "A"]]), "row 0 is ['global:0x0001', '1', 'A'], not [key, value, label]"),
    (j(CAROUSEL=["global:0x0001"]), "row 0 is 'global:0x0001', not [key, value, label]"),
    (j(VALUE_FIXES=[["global:0x0001", True, "A"]]), "VALUE_FIXES is not in its shape: row 0 is"),
    (j(FRAME_STEPS=[["Standard", "Spot M", 30]]), "FRAME_STEPS is not in its shape: row 0 is"),
    (j(HAND_PROOFS={"global:0x0001": "A note."}), "HAND_PROOFS is not in its shape: 'global:0x0001' is a string"),
    (j(HAND_PROOFS={"global:0x0001": {"values": []}}), "HAND_PROOFS is not in its shape: 'global:0x0001' has no 'note'"),
    (j(HAND_PROOFS={"global:0x0001": {"note": "N.", "values": [[0, "A", 1]]}}),
     "'global:0x0001''s 'values'[0] is [0, 'A', 1], not a [code, name] pair"),
    (j(NEW_RECORDS={"global:0x0001": {k: v for k, v in ENTRY.items() if k != "values"}}), "'global:0x0001' has no 'values'"),
    (j(NEW_RECORDS={"global:0x0001": {**ENTRY, "like": 3}}), "'global:0x0001''s 'like' is a whole number, not a string"),
    (j(CUSTOM_SHOOT_COPIES={"global:0x0001": {"live": "global:0x0002", "mirror": "40"}}), "'mirror' is a string, not a whole number or null"),
    (j(VIDEO_SYSTEM_VALUES={"global:0x0001": {"NTSC": []}}), "'global:0x0001' has no 'PAL'"),
    (j(ZONE=[[0, "Centre"], ["1", "Up"]]), "ZONE is not in its shape: the table[1] is ['1', 'Up'], not a [code, name] pair"),
    (j(COPIES={"global:0x0001": "global:0x0002"}), "COPIES is not in its shape: 'global:0x0001' is a string, not an array"),
    # a switch that keeps a family's copies apart: a list of {setting, apart[, untick_sets]}, each family once
    (j(KEEPS_APART=[APART]), "KEEPS_APART is not in its shape: the table is an array, not an object"),
    (j(KEEPS_APART={"global:0x0001": APART}), "KEEPS_APART is not in its shape: 'global:0x0001' is an object, not an array"),
    (j(KEEPS_APART={"global:0x0001": []}), "KEEPS_APART is not in its shape: 'global:0x0001' lists nothing it keeps apart"),
    (j(KEEPS_APART={"global:0x0001": [{"apart": [1]}]}), "KEEPS_APART is not in its shape: 'global:0x0001'[0] has no 'setting'"),
    (j(KEEPS_APART={"global:0x0001": [{**APART, "apart": 1}]}), "'global:0x0001'[0]'s 'apart' is a whole number, not an array"),
    (j(KEEPS_APART={"global:0x0001": [{**APART, "apart": []}]}), "'global:0x0001'[0]'s 'apart' names no value"),
    (j(KEEPS_APART={"global:0x0001": [{**APART, "apart": ["1"]}]}), "'global:0x0001'[0]'s 'apart'[0] is a string, not a whole number"),
    (j(KEEPS_APART={"global:0x0001": [{**APART, "untick_sets": True}]}), "'untick_sets' is true or false, not a whole number"),
    (j(KEEPS_APART={"global:0x0001": [APART, {**APART, "untick_sets": 2}]}), "KEEPS_APART holds 'global:0x0002' twice"),
    # how far a focus frame travels: measured area by area ({places, limits}) or boxes one rule bounds ({inside, boxes})
    (j(FRAME_TRAVEL=[SPOT]), "FRAME_TRAVEL is not in its shape: the table is an array, not an object"),
    (j(FRAME_TRAVEL={" ": SPOT}), "FRAME_TRAVEL is not in its shape: an entry has no name"),
    (j(FRAME_TRAVEL={"Spot": {"places": SPOT["places"]}}), "'Spot' is neither a frame measured area by area (places and limits)"),
    (j(FRAME_TRAVEL={"Spot": {**SPOT, "inside": BOXES["inside"]}}), "'Spot' is neither a frame measured area by area"),
    (j(FRAME_TRAVEL={"Spot": {**SPOT, "places": []}}), "'Spot''s places lists nothing"),
    (j(FRAME_TRAVEL={"Spot": {**SPOT, "places": [["set:0x0001"]]}}), "'Spot''s places[0] is ['set:0x0001'], not [X record, Y record]"),
    (j(FRAME_TRAVEL={"Spot": {**SPOT, "places": [["set:0x0001", "set:0x0001"]]}}), "'Spot''s places[0] names 'set:0x0001' twice"),
    (j(FRAME_TRAVEL={"Spot": {**SPOT, "limits": [{"areas": ["Spot: M"], "x": [80, 560]}]}}), "'Spot''s limits[0] has no 'y'"),
    (j(FRAME_TRAVEL={"Spot": {**SPOT, "limits": [{"areas": [], "x": [80, 560], "y": [72, 408]}]}}), "'Spot''s limits[0]'s areas lists nothing"),
    (j(FRAME_TRAVEL={"Spot": {**SPOT, "limits": [{"areas": [" "], "x": [80, 560], "y": [72, 408]}]}}), "'Spot''s limits[0]'s areas[0] is empty"),
    (j(FRAME_TRAVEL={"Spot": {**SPOT, "limits": [{"areas": ["Spot: M"], "x": [560, 80], "y": [72, 408]}]}}),
     "'Spot''s limits[0]'s x is [560, 80]: its highest is below its lowest"),
    (j(FRAME_TRAVEL={"Spot": {**SPOT, "limits": [{"areas": ["Spot: M"], "x": [80.5, 560], "y": [72, 408]}]}}),
     "'Spot''s limits[0]'s x is [80.5, 560], not [lowest, highest]"),
    (j(FRAME_TRAVEL={"Spot": {**SPOT, "limits": SPOT["limits"] * 2}}), "FRAME_TRAVEL holds 'Spot: M' twice"),
    (j(FRAME_TRAVEL={"Custom": {k: v for k, v in BOXES.items() if k != "boxes"}}), "'Custom' is neither a frame measured"),
    (j(FRAME_TRAVEL={"Custom": {**BOXES, "inside": {"x": [46, 594]}}}), "'Custom''s inside has no 'y'"),
    (j(FRAME_TRAVEL={"Custom": {**BOXES, "sizes_tried": {"x": [], "y": [182]}}}), "'Custom''s sizes_tried's x lists nothing"),
    (j(FRAME_TRAVEL={"Custom": {**BOXES, "sizes_tried": {"x": ["402"], "y": [182]}}}),
     "'Custom''s sizes_tried's x[0] is a string, not a whole number"),
    (j(FRAME_TRAVEL={"Custom": {**BOXES, "boxes": [{**BOXES["boxes"][0], "size": ["set:0x0011"]}]}}),
     "'Custom''s boxes[0]'s size is ['set:0x0011'], not [width record, height record]"),
    (j(FRAME_TRAVEL={"Custom": {**BOXES, "boxes": [{k: v for k, v in BOXES["boxes"][0].items() if k != "places"}]}}),
     "'Custom''s boxes[0] has no 'places'"),
    (j(FRAME_TRAVEL={"Spot": {**BY_SPOT, "by": 40}}), "'Spot''s by is a whole number, not a string"),
    (j(FRAME_TRAVEL={"Spot": {**BY_SPOT, "limits": [SPOT["limits"][0]]}}), "'Spot''s limits[0] has no 'when', and its entry has a 'by'"),
    (j(FRAME_TRAVEL={"Spot": {k: v for k, v in BY_SPOT.items() if k not in ("by", "in_modes")}}),
     "'Spot''s limits[0] has a 'when', and its entry has no 'by'"),
    (j(FRAME_TRAVEL={"Spot": {**BY_SPOT, "limits": [BY_SPOT["limits"][0], {**BY_SPOT["limits"][1], "when": [0]}]}}),
     "FRAME_TRAVEL holds ('Spot: M', 0) twice"),
    (j(FRAME_TRAVEL={"Spot": {**BY_SPOT, "limits": [{**BY_SPOT["limits"][0], "when": []}]}}), "'Spot''s limits[0]'s when lists nothing"),
    (j(FRAME_TRAVEL={"Custom": {k: v for k, v in BY_BOXES.items() if k != "grid"}}), "'Custom' has pictures without by and grid"),
    (j(FRAME_TRAVEL={"Custom": {k: v for k, v in BY_BOXES.items() if k != "pictures"}}), "'Custom' has by or grid without pictures"),
    (j(FRAME_TRAVEL={"Custom": {**BY_BOXES, "sizes_tried": {"x": [402], "y": [182]}}}), "'Custom' has sizes_tried beside pictures"),
    (j(FRAME_TRAVEL={"Custom": {**BY_BOXES, "inside": {"x": [46.25, 700], "y": [41.875, 438.125]}}}), "'Custom''s inside's x is not within its grid"),
    (j(FRAME_TRAVEL={"Custom": {**BY_BOXES, "pictures": [{"when": [0], "x": [1, 1], "y": [1, 1], "sizes_range": {"x": [548, 28], "y": [32, 396]}}]}}),
     "'Custom''s pictures[0]'s sizes_range's x is [548, 28]: its highest is below its lowest"),
    (j(FRAME_TRAVEL={"Custom": {**BY_BOXES, "pictures": [{**BY_BOXES["pictures"][0], "sizes_range": {"x": [28, 548], "y": [32, 396]}}]}}),
     "'Custom''s pictures[0] has sizes_tried beside sizes_range"),
    (j(FRAME_TRAVEL={"Custom": {**BY_BOXES, "pictures": [{"when": [0], "x": [3, 2], "y": [1, 1]}]}}),
     "'Custom''s pictures[0]'s x is [3, 2]: no part of the grid's span"),
    (j(FRAME_TRAVEL={"Custom": {**BY_BOXES, "pictures": [BY_BOXES["pictures"][0], {**BY_BOXES["pictures"][1], "when": [0]}]}}),
     "FRAME_TRAVEL holds 0 twice"),
    (j(FRAME_TRAVEL={"Spot": {**BY_SPOT, "in_modes": MODES[0]}}), "'Spot''s in_modes is an object, not an array"),
    (j(FRAME_TRAVEL={"Spot": {**BY_SPOT, "in_modes": [{"as": 1}]}}), "'Spot''s in_modes[0] has no 'modes'"),
    (j(FRAME_TRAVEL={"Spot": {**BY_SPOT, "in_modes": [{"modes": ["Movie"], "as": "1"}]}}), "'Spot''s in_modes[0]'s as is a string, not a whole number"),
    (j(FRAME_TRAVEL={"Spot": {**SPOT, "in_modes": [{"modes": ["Movie"], "as": 1}]}}), "'Spot''s in_modes[0] has an 'as', and its entry has no 'by'"),
    (j(FRAME_TRAVEL={"Spot": {**BY_SPOT, "in_modes": [{"modes": ["Movie"], "inferred": True}]}}),
     "'Spot''s in_modes[0]'s inferred is only ever true, beside an 'as'"),
    (j(FRAME_TRAVEL={"Spot": {**BY_SPOT, "in_modes": [{"modes": ["Movie"], "as": 1, "inferred": False}]}}),
     "'Spot''s in_modes[0]'s inferred is only ever true, beside an 'as'"),
    (j(FRAME_TRAVEL={"Spot": {**BY_SPOT, "in_modes": [{"modes": ["Movie"]}, {"modes": ["Movie"], "as": 1}]}}), "FRAME_TRAVEL holds 'Movie' twice"),
    (j(FRAME_TRAVEL={"Custom": {**BY_BOXES, "boxes": [{**BOXES["boxes"][0], "in_modes": [{"modes": []}]}]}}),
     "'Custom''s boxes[0]'s in_modes[0]'s modes lists nothing"),
    (j(LABEL_FIXES={"Slip": 1}), "LABEL_FIXES is not in its shape: 'Slip' is a whole number, not a string"),
    (j(MY_MENU_EMPTY={"label": "(empty)"}), "MY_MENU_EMPTY is not in its shape: it has no 'line'"),
    # the patterns the writer runs, each compiled (and each replacement tried) as the file is read
    (j(CONTEXT_WORDS={"Slot (": "x"}), "CONTEXT_WORDS is not in its shape: a pattern, 'Slot (', is no pattern Python reads"),
    (j(CONTEXT_WORDS={"Slot": "\\9"}), "the words for 'Slot', '\\\\9', are no replacement Python reads"),
    (j(CONTEXT_WORDS={"Slot": "\\g<x>"}), "the words for 'Slot', '\\\\g<x>', are no replacement Python reads"),
    (j(CONTEXT_WORDS={"Slot": 1}), "the words for 'Slot' is a whole number, not a string"),
    (j(NOT_OFFERED=[{**NOT_OFFERED, "walk": "^Row ["}]), "mark 0's walk, '^Row [', is no pattern Python reads"),
    # a picker's list walked whole: a name once, the fields the writer reads, its two patterns compiled
    ('{"camera": "ILCE-0X0_fw1.00", "PICKER_LISTS": {"Fn": ' + json.dumps(PICKER) + ', "Fn": ' + json.dumps(PICKER) + '}}',
     "'Fn' is there twice"),
    (j(PICKER_LISTS=[PICKER]), "PICKER_LISTS is not in its shape: the table is an array, not an object"),
    (j(PICKER_LISTS={"Fn": "x"}), "PICKER_LISTS is not in its shape: 'Fn' is a string, not an object"),
    (j(PICKER_LISTS={" ": PICKER}), "PICKER_LISTS is not in its shape: an entry has no name"),
    (j(PICKER_LISTS={"Fn": {k: v for k, v in PICKER.items() if k != "walk"}}), "PICKER_LISTS is not in its shape: 'Fn' has no 'walk'"),
    (j(PICKER_LISTS={"Fn": {**PICKER, "keys": "^global:0x0001["}}), "'Fn''s keys, '^global:0x0001[', is no pattern Python reads"),
    (j(PICKER_LISTS={"Fn": {**PICKER, "walk": "^Fn ("}}), "'Fn''s walk, '^Fn (', is no pattern Python reads"),
    (j(PICKER_LISTS={"Fn": {**PICKER, "table": ["Fn"]}}), "'Fn''s table is ['Fn'], not [screen, page or section or null]"),
    (j(PICKER_LISTS={"Fn": {**PICKER, "why": 1}}), "'Fn''s 'why' is a whole number, not a string"),
    (j(ORIENTED="camera (level"), "ORIENTED is not in its shape: the table, 'camera (level', is no pattern Python reads"),
    (j(ORIENTED="camera level"), "ORIENTED is not in its shape: 'camera level' has no group, and the writer reads its first"),
    # My Menu's empty line: {code} is the one field, put in as text
    (j(MY_MENU_EMPTY={"label": "(empty)", "line": "An empty place stores {x}."}), "holds a brace that is not {code}"),
    (j(MY_MENU_EMPTY={"label": "(empty)", "line": "Stores {code.__class__}."}), "holds a brace that is not {code}"),
    (j(MY_MENU_EMPTY={"label": "(empty)", "line": "Stores {code}}."}), "holds a brace that is not {code}"),
    (j(SETTING_OVERRIDES={"global:0x0001": {"name": "A", "grey_in": ["Movie"]}}),
     "holds grey rule 'grey_in', which belongs in GREY_RULES, not SETTING_OVERRIDES"),
    (j(NEW_RECORDS={"global:0x0001": {"$ref": "#/FILTER_FLAGS/global:0x0001"}}), "'global:0x0001' has no 'like'"),
])
def test_a_tables_file_that_does_not_fit_is_refused_in_plain_words(monkeypatch, tmp_path, text, words):
    """A key or a row twice, another camera's file, a table the kit does not know, a file that is not JSON (NaN and
    Infinity too) or nests past what the parser follows, a table or an entry of the wrong JSON type (never a string
    iterated as a list of its letters) or without a field the writer reads, a pattern or a replacement that does not
    compile, My Menu's empty line with a field other than {code}, or grey rules inside SETTING_OVERRIDES: refused as
    the file is read, before the writer trips on it, nothing read, the file and the table named and what was expected
    said; a SystemExit with no traceback, and a ValueError for a caller that reports and goes on."""
    p = a_camera(monkeypatch, tmp_path, text)
    with pytest.raises(hand_tables.Refused) as got:
        hand_tables.load(CAM)
    said = str(got.value)
    assert words in said and p.name in said and "mend the file by hand" in said, said
    assert issubclass(hand_tables.Refused, SystemExit) and issubclass(hand_tables.Refused, ValueError)


def test_a_frame_travel_table_reads_as_the_file_has_it_and_its_evidence_lands_on_its_own_entry(monkeypatch, tmp_path):
    """FRAME_TRAVEL, both shapes, read as the file has it; its hand evidence, by the entry's name, put back onto that
    entry ("evidence"), refused for a name the table lacks; the plain pass's check takes a part with "evidence" only and
    says the same of a name the table lacks. Made-up keys."""
    a_camera(monkeypatch, tmp_path, {"FRAME_TRAVEL": {"Spot": SPOT, "Custom": BOXES, "By spot": BY_SPOT, "By boxes": BY_BOXES}})
    assert hand_tables.load(CAM).FRAME_TRAVEL == {"Spot": SPOT, "Custom": BOXES, "By spot": BY_SPOT, "By boxes": BY_BOXES}
    doc = lambda part: {"hand_format": hand_evidence.FORMAT, "camera": CAM, "tables": {"FRAME_TRAVEL": part}}
    write = lambda part: hand_evidence.path(CAM).write_text(json.dumps(doc(part)), encoding="utf-8")
    write({"Custom": {"evidence": "runs kit2_x, 2026-01-02"}})
    got = hand_tables.load(CAM).FRAME_TRAVEL
    assert got == {"Spot": SPOT, "Custom": {**BOXES, "evidence": "runs kit2_x, 2026-01-02"}, "By spot": BY_SPOT, "By boxes": BY_BOXES}
    public = vars(hand_tables.load(CAM, evidence=False))
    assert hand_evidence.plain_problems(doc({"Spot": {"evidence": "x"}}), CAM, public) == []
    assert hand_evidence.plain_problems(doc({"Zone": {"evidence": "x"}}), CAM, public) == [
        "FRAME_TRAVEL 'Zone': the tables have no such entry"]
    assert hand_evidence.plain_problems(doc({"Spot": {"limits": []}}), CAM, public)      # a public field: the schema's no
    write({"Zone": {"evidence": "x"}})
    with pytest.raises(ValueError, match="no entry 'Zone'"):
        hand_tables.load(CAM)


def test_a_tables_file_saved_with_a_byte_order_mark_reads(monkeypatch, tmp_path):
    """A file a Windows editor saved with a byte order mark (Notepad's UTF-8) reads as one without."""
    a_camera(monkeypatch, tmp_path, "\ufeff" + j(KEEP_LABELS=["global:0x0001"], CONTEXT_WORDS={r"Slot (\d+)": r"slot \1"}))
    got = hand_tables.load(CAM)
    kept, words = got.KEEP_LABELS, got.CONTEXT_WORDS
    assert kept == {"global:0x0001"} and words == {r"Slot (\d+)": r"slot \1"}


def test_my_menus_empty_line_takes_the_code_as_text(monkeypatch):
    """definition_update puts the camera file's empty code into My Menu's empty line in place of {code}, as text: the
    line is data, so it is never formatted (a field there would run on the code), and the reader refuses any other
    brace in it."""
    import collections
    import definition_update as S
    monkeypatch.setattr(S, "MY_MENU_EMPTY", {"label": "(empty)", "line": "An empty place stores {code}."})
    slot = {"key": "global:0x0c8a[0]", "area": "global", "id": 3210, "index": 0, "name": "My Menu 1: 1",
            "values": [[2, "x"]], "note": ""}
    over, changed = collections.defaultdict(dict), []
    assert S.my_menu_empty({"camera": {"my_menu": {"empty": 2}}, "settings": [slot]}, [3210], over, changed) == 1
    assert slot["note"] == "An empty place stores 2." and slot["values"] == [[2, "(empty)"]]


def test_the_hand_evidence_is_put_back_into_the_tables_read_from_the_file(monkeypatch, tmp_path):
    """load() puts the camera's hand evidence back once the tables are in their shapes: a note's evidence after the
    note, a reason's day into its tuple, a not-offered mark's evidence by its key, a proof's fields into a HAND_PROOFS
    entry; load(evidence=False) leaves them out, and evidence for an entry the file lacks is refused."""
    entry = {"like": "global:0x0003", "name": "A box", "values": [[0, "Not ticked"], [1, "Ticked"]], "note": "A box."}
    a_camera(monkeypatch, tmp_path, {
        "NEW_RECORDS": {"global:0x0001": entry,
                        "global:0x0002": {"like": "global:0x0003", "name": "B", "values": [], "note": ""}},
        "HAND_PROOFS": {"global:0x0002": {"note": "What B holds."}},
        "UNPROVED": {"global:0x0004": ["state", None, "A working value."]},
        "NOT_OFFERED": [{"key": "global:0x0005", "values": [3], "walk": "^Row$", "why": "Not on the list.", "menu": "Row"}]})
    evidence = hand_evidence.path(CAM)
    evidence.write_text(json.dumps({"hand_format": hand_evidence.FORMAT, "camera": CAM, "tables": {
        "NEW_RECORDS": {"global:0x0001": {"note+": "(seen, 2026-01-02)"}},
        "HAND_PROOFS": {"global:0x0002": {"proved": [0], "run": "kit2_x", "date": "2026-01-02", "menu": "Row"}},
        "UNPROVED": {"global:0x0004": {"1": "2026-01-02"}},
        "NOT_OFFERED": {"0": {"$key": "global:0x0005", "evidence": "walked whole"}}}}), encoding="utf-8")
    got = hand_tables.load(CAM)
    assert evidence == got.HAND_EVIDENCE
    assert got.NEW_RECORDS["global:0x0001"]["note"] == "A box. (seen, 2026-01-02)"
    assert got.HAND_PROOFS["global:0x0002"] == {"note": "What B holds.", "proved": [0], "run": "kit2_x",
                                                "date": "2026-01-02", "menu": "Row"}
    assert got.UNPROVED["global:0x0004"] == ("state", "2026-01-02", "A working value.")
    assert got.NOT_OFFERED[0]["evidence"] == "walked whole"
    public = hand_tables.load(CAM, evidence=False)
    assert public.HAND_EVIDENCE is None and public.NEW_RECORDS["global:0x0001"]["note"] == "A box."
    assert hand_evidence.public_tables(CAM)["UNPROVED"] == {"global:0x0004": ("state", None, "A working value.")}
    hand_evidence.path(CAM).write_text(json.dumps({"hand_format": hand_evidence.FORMAT, "camera": CAM, "tables": {
        "HAND_PROOFS": {"global:0x0099": {"run": "kit2_x"}}}}), encoding="utf-8")
    with pytest.raises(ValueError, match="no entry 'global:0x0099'"):
        hand_tables.load(CAM)


def test_a_keeps_apart_entrys_evidence_lands_on_its_own_entry(monkeypatch, tmp_path):
    """A KEEPS_APART entry's hand evidence, by the switch's key and the entry's place, checked by "$setting" (its
    family): put back onto that entry ("evidence", "untick"), and refused where "$setting" names another family or the
    place holds no entry, so evidence that no longer fits never lands on another entry; the plain pass's check
    (plain_problems) says the same, and asks for "$setting". Made-up keys."""
    entries = [{"setting": "global:0x0010", "apart": [1], "untick_sets": 0}, {"setting": "global:0x0020", "apart": [1]}]
    a_camera(monkeypatch, tmp_path, {"COPIES": {"global:0x0010": ["global:0x0011", "global:0x0012"],
                                                "global:0x0020": ["global:0x0021", "global:0x0022"]},
                                     "KEEPS_APART": {"global:0x0001": entries}})
    write = lambda part: hand_evidence.path(CAM).write_text(json.dumps({"hand_format": hand_evidence.FORMAT, "camera": CAM,
                                                                        "tables": {"KEEPS_APART": {"global:0x0001": part}}}), encoding="utf-8")
    write({"1": {"$setting": "global:0x0020", "evidence": "runs kit2_x, 2026-01-02"}})
    got = hand_tables.load(CAM)
    assert got.KEEPS_APART["global:0x0001"] == [entries[0], {**entries[1], "evidence": "runs kit2_x, 2026-01-02"}]
    public = vars(hand_tables.load(CAM, evidence=False))
    doc = lambda part: {"hand_format": hand_evidence.FORMAT, "camera": CAM, "tables": {"KEEPS_APART": {"global:0x0001": part}}}
    assert hand_evidence.plain_problems(doc({"1": {"$setting": "global:0x0020", "untick": "x"}}), CAM, public) == []
    for part, words in (({"0": {"$setting": "global:0x0020", "evidence": "x"}}, "is of 'global:0x0020', the entry of 'global:0x0010'"),
                        ({"5": {"$setting": "global:0x0010", "evidence": "x"}}, "no entry 5")):
        write(part)
        with pytest.raises(ValueError, match=re.escape(words)):
            hand_tables.load(CAM)
    assert hand_evidence.plain_problems(doc({"0": {"evidence": "x"}}), CAM, public) == [
        "KEEPS_APART 'global:0x0001' [0]: no \"$setting\" naming the family of its entry"]
    assert hand_evidence.plain_problems(doc({"0": {"$setting": "global:0x0020"}}), CAM, public) == [
        "KEEPS_APART 'global:0x0001' [0]: its \"$setting\" is not the family of the entry at that place"]
    assert hand_evidence.plain_problems(doc({"7": {"$setting": "global:0x0020"}}), CAM, public) == [
        "KEEPS_APART 'global:0x0001' [7]: the tables have no entry there"]


def test_converting_hand_evidence_needs_the_cameras_tables_file(monkeypatch, tmp_path):
    """kit/writer/hand_evidence.py --convert reads the public tables from the camera's tables file; a camera without
    one has no hand evidence to convert, and says so."""
    a_camera(monkeypatch, tmp_path)
    with pytest.raises(SystemExit, match="has no hand tables"):
        hand_evidence.public_tables(CAM)


# the sentences the hand tables repeat in several notes, each group's notes saying them alike from the marker on
# (None: the whole note): one fact, so a change to one copy and not the others fails here
REPEATED = {
    "the level Zone places": (("set:0x019a", "set:0x0f0b", "set:0x0f0d", "set:0x0f2c", "set:0x0f2e", "set:0x0f30"), None),
    "the vertical Zone places": (("set:0x0f32", "set:0x0f34", "set:0x0f36", "set:0x0f38", "set:0x0f3a", "set:0x0f3c"), None),
    "the registered Zone places": (("set:0x0f3e", "set:0x0f40", "set:0x0f42"), None),
    "the spot's point": (("set:0x019c", "set:0x01be", "set:0x019e", "set:0x01c4"), None),
    "the vertical points": (("set:0x01c0", "set:0x01c6", "set:0x01c2", "set:0x01c8"),
                            " Written when a memory slot is registered: with the camera held that way"),
    "a point's frame positions": (("set:0x019c", "set:0x01c0", "set:0x01c6", "set:0x01c2", "set:0x01c8"),
                                  " With Switch V/H AF Area Off, Left and Up presses under Spot S"),
    "a Custom box's place": (tuple(f"set:0x{r:04x}" for r in [0x1327, 0x1329, *range(0x1333, 0x1356, 2),
                                                               *range(0x139f, 0x13aa, 2)]),
                             " Written when a memory slot is registered: moving the box"),
    "a Custom box's size": (tuple(f"set:0x{r:04x}" for r in [*range(0x14b4, 0x14bf, 2), *range(0x1488, 0x148f, 2), 0x14b0,
                                                              0x14b2, *range(0x14c0, 0x14cb, 2)]),
                            " Kept only in the memory sets"),
    "Preset Focus/Zoom": (("global:0x167c", "global:0x16a1", "global:0x1694", "global:0x1682", "global:0x1688",
                           "global:0x1732", "global:0x1437", "global:0x16f3", "global:0x168e", "global:0x172c",
                           "global:0x0b75"), "Preset Focus/Zoom's six slots"),
    "AF Area Registration": (tuple(f"global:{r}" for r in ("0x0e7a", "0x0e7c", "0x0e7e", "0x0f80", "0x0f82", "0x0f84",
                                                           "0x0e74", "0x0e76", "0x0e78", "0x0f8c", "0x0f8e", "0x0f90")),
                             None),
}


@pytest.mark.parametrize("group", REPEATED)
def test_a_sentence_the_tables_repeat_is_said_alike_in_every_note(group):
    """JSON has no fragments to share (the Python tables built these notes from one sentence each), so the file says
    each repeated sentence again in every note of its group: they stay word for word alike, the Zone places' values are
    ZONE, and each group's count is the camera's."""
    keys, marker = REPEATED[group]
    fp = hand_tables.load(A1, evidence=False).HAND_PROOFS
    tails = {fp[k]["note"][fp[k]["note"].index(marker):] if marker else fp[k]["note"] for k in keys}
    assert len(tails) == 1, (group, tails)
    if "Zone" in group:
        assert all(fp[k]["values"] == hand_tables.load(A1, evidence=False).ZONE for k in keys)
    assert len(keys) == {"a Custom box's place": 26, "a Custom box's size": 18, "Preset Focus/Zoom": 11,
                         "AF Area Registration": 12}.get(group, len(keys))


def test_brackets_inside_json_strings_do_not_count_toward_nesting_depth(monkeypatch, tmp_path):
    """Many '[' and ']' (and escaped quotes) inside a JSON string value never trip the container nesting guard."""
    value = "[" * 200 + ' \\" ' + "]" * 200
    a_camera(monkeypatch, tmp_path, {"LABEL_FIXES": {"A": value}})
    fixes = hand_tables.load(CAM).LABEL_FIXES
    assert fixes == {"A": value}


def test_no_tracked_file_names_the_tables_module_that_is_gone():
    """The ILCE-1M2's hand tables were a Python module in the kit until they became its data file: no tracked file
    names that module any more (this test builds the name)."""
    gone = "a1_" + "tables"
    files = subprocess.run(["git", "-C", str(ROOT), "ls-files", "-z"], capture_output=True, check=True).stdout
    here = Path(__file__).resolve().relative_to(ROOT.resolve()).as_posix()
    found = []
    for f in files.decode("utf-8").split("\0"):
        p = ROOT / f
        if not f or f == here or not p.is_file():
            continue
        try:
            if re.search(gone, p.read_text(encoding="utf-8")):
                found.append(f)
        except (UnicodeDecodeError, OSError):
            continue
    assert found == []


def test_my_menu_slot_names_and_menu_codes():
    """hand_facts.my_menu_slot_names and my_menu_codes rename Add Item slots and link unambiguous My Menu codes."""
    from writer import hand_facts

    doc = {
        "camera": {
            "my_menu": {"records": [0x0c87, 0x0c8e], "empty": 2},
            "text": {"my_menu_name": "My Menu", "mymenu_excluded_tab": "Playback"},
            "families": [{"prefix": "Picture Profile PP"}],
        },
        "settings": [
            {"key": "global:0x0c87[0]", "area": "global", "id": 0x0c87, "index": 0, "name": "Add Item",
             "tab": "My Menu Setting", "group": "My Menu Setting",
             "values": [[2, "(empty)"], [9, "SteadyShot"], [247, "ISO"], [296, "Screen Reader"], [300, "Pre-set"], [301, "Protect"]]},
            {"key": "global:0x0c8e[0]", "area": "global", "id": 0x0c8e, "index": 0, "name": "My Menu 2: item 1",
             "tab": "Setup", "group": "My Menu", "values": []},
            {"key": "global:0x02f5", "area": "global", "id": 0x02f5, "name": "SteadyShot (Movie)",
             "tab": "", "row_tab": "Shooting", "row": ["SteadyShot"], "count": 1},
            {"key": "global:0x0473", "area": "global", "id": 0x0473, "name": "Screen Reader",
             "tab": "Screen Reader", "row_tab": "Setup", "row": ["Screen Reader", "Screen Reader"], "count": 1},
            {"key": "global:0x0bfe[0]", "area": "global", "id": 0x0bfe, "index": 0, "name": "ISO",
             "tab": "Shooting", "row": ["Reg. Custom Shoot Set", "Recall Custom hold 1", "ISO"], "count": 1},
            {"key": "global:0x0500", "area": "global", "id": 0x0500, "name": "Protect",
             "tab": "", "row_tab": "Playback", "row": ["Protect"], "count": 1},
            {"key": "global:0x0501", "area": "global", "id": 0x0501, "name": "ISO",
             "tab": "Exposure/Color", "group": "Picture Profile PP1", "row": ["Picture Profile", "PP1", "ISO"], "count": 1},
            {"key": "global:0x0502", "area": "global", "id": 0x0502, "name": "SteadyShot",
             "tab": "Shooting", "expert": True, "count": 1},
            {"key": "global:0x0503", "area": "global", "id": 0x0503, "name": "Preset Kept",
             "tab": "Shooting", "count": 1, "menu_code": 999},
        ],
    }
    changed = []
    assert hand_facts.my_menu_slot_names(doc, [0x0c87, 0x0c8e], changed) == 1
    by_key = {s["key"]: s for s in doc["settings"]}
    assert (by_key["global:0x0c87[0]"]["name"], by_key["global:0x0c87[0]"]["tab"], by_key["global:0x0c87[0]"]["group"]) == (
        "My Menu 1: item 1", "Setup", "My Menu"
    )
    assert by_key["global:0x0c8e[0]"]["name"] == "My Menu 2: item 1"

    assert hand_facts.my_menu_codes(doc, [0x0c87, 0x0c8e]) == 2
    assert by_key["global:0x02f5"]["menu_code"] == 9
    assert by_key["global:0x0473"]["menu_code"] == 296
    assert "menu_code" not in by_key["global:0x0bfe[0]"]
    assert "menu_code" not in by_key["global:0x0500"]
    assert "menu_code" not in by_key["global:0x0501"]
    assert "menu_code" not in by_key["global:0x0502"]
    assert by_key["global:0x0503"]["menu_code"] == 999
    keys = list(by_key["global:0x02f5"].keys())
    assert keys.index("menu_code") == keys.index("count") + 1


@pytest.mark.parametrize("legacy_name, sample", [
    ("RECORD_FIXES", {"global:0x0001": {"name": "A"}}),
    ("FRAME_PROOFS", {"global:0x0001": {"note": "Hand proof."}}),
    ("FILTER_FLAGS", {"global:0x0001": ENTRY}),
    ("PP7_VALUES", [["global:0x0001", 9, "Extra"]]),
    ("EV_DOWN_FROM_20", ["global:0x0001"]),
    ("HOLD_TABLES", {"global:0x0001": {"live": "global:0x0002", "mirror": None}}),
    ("HOLD_BRACKET_COPIES", {"global:0x0001": "global:0x0002"}),
    ("LATE_COPY", {"0x0001": " Deferred note."}),
])
def test_removed_legacy_hand_table_names_are_refused(monkeypatch, tmp_path, legacy_name, sample):
    """Clean break: deprecated legacy hand_tables names are refused by the reader."""
    a_camera(monkeypatch, tmp_path, {legacy_name: sample})
    with pytest.raises(hand_tables.Refused, match=f"the kit knows no table '{legacy_name}'"):
        hand_tables.load(CAM, evidence=False)

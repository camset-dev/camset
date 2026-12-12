"""A schema label that is only one segment of the camera's slash compound is no containment agreement
(kit/proof_report.py's judge, proof_report.py:522-545): Release Lag/Start Disp. global:0x13bd value 2, proved
"Auto/Off" on the a1 II (kit2_pass2, credited in its report.json), was agreed with the schema's "Off" because the
judge's short-circuit (proof_report.py:531) asks contained() (proof_report.py:474-488), which reads "Off" as a whole
word inside "Auto/Off" (after the "/") — so judge returned ("agrees", []), the report carried no note, and the wrong
label stuck: a proved label reaches the definition only through the report's notes (kit/definition_update.py:1145 renames
from r["notes"], a "wording" note's camera words replacing the schema's at definition_update.py:1167-1194; with no note,
the agreed-value branch at definition_update.py:1197-1204 re-cements the schema's own label). The demotion is the one
abbreviates (proof_report.py:491) gives at proof_report.py:541-542 and judge_functions got on 2026-11-20 (cut_words):
the camera's words replace the schema's, a "wording" note — contained() preempts it. The denial is the slash compound
alone: contained's documented agreements (the colon compound "Cont. Shooting: Hi" for "Hi", "Spot: Standard" for
"Spot", "Custom 1" for "Custom", "5(Wide)" for "5") stay — measured on the real report, of 976 contained-only
agreements exactly 1 is a slash segment (this record; the a1 II's definition was fixed by hand, its VALUE_FIXES line
["global:0x13bd", 2, "Auto/Off"] masking the record itself, which is why the judge's rule still matters for the next
camera). Made-up vals and known dicts as test_core.py's judge tests pass them; no camera, no runs."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import proof_report as R  # noqa: E402


def test_a_schema_label_holding_one_segment_of_a_slash_compound_is_wording_not_agreement():
    """judge(vals={"Auto/Off": 2}, known={2: "Off"}): a "wording" note, so definition_update replaces the schema's "Off"
    with the camera's "Auto/Off" (n["camera"], definition_update.py:1167) — not the ("agrees", []) the contained
    short-circuit gives today. The note's four fields are what definition_update's loop reads (n["value"], n["camera"],
    n["schema"], n["kind"]); "wording" and not "conflict", for a conflict never reaches the definition as a name
    (definition_update.py:1161-1166 keeps the schema's and opens the gate's question)."""
    verdict, notes = R.judge({"Auto/Off": 2}, {2: "Off"})
    assert verdict == "wording"
    assert [(n["value"], n["camera"], n["schema"], n["kind"]) for n in notes] == [(2, "Auto/Off", "Off", "wording")]


def test_the_release_lag_record_as_it_was_proved_names_the_cameras_words():
    """The real record's shape (editor/definitions/ILCE-1M2_fw4.00.json's global:0x13bd, its values 0 and 1 named
    exactly, the schema's 2 "Off" against the camera's "Auto/Off"): only value 2 is noted, "wording", and its two
    exactly named siblings stay agreements — the denial of the segment's containment changes nothing else in the
    record, slash compounds though those labels are ("Fastest Release/On")."""
    vals = {"Fastest Release/On": 0, "Stable Release/On": 1, "Auto/Off": 2}
    known = {0: "Fastest Release/On", 1: "Stable Release/On", 2: "Off"}
    verdict, notes = R.judge(vals, known)
    assert verdict == "wording"
    assert [(n["value"], n["camera"], n["schema"], n["kind"]) for n in notes] == [(2, "Auto/Off", "Off", "wording")]


def test_containments_that_are_no_slash_segment_stay_agreements():
    """The fix denies the containment of a slash segment alone; every other contained agreement stands, each pinned
    here as ("agrees", []) — the colon compound of contained's own docstring ("Hi" under "Cont. Shooting: Hi", no
    other label of the record holding it as well), and the blast radius's named cases ("Spot: Standard", "Custom 1",
    "5(Wide)"), which are no slash compounds."""
    assert R.judge({"Cont. Shooting: Hi": 1}, {1: "Hi"}) == ("agrees", [])
    assert R.judge({"Spot: Standard": 3}, {3: "Spot"}) == ("agrees", [])
    assert R.judge({"Custom 1": 5}, {5: "Custom"}) == ("agrees", [])
    assert R.judge({"5(Wide)": 4}, {4: "5"}) == ("agrees", [])


def test_the_schema_naming_the_whole_slash_compound_still_agrees():
    """Where the schema holds the full compound the camera shows, same_label (proof_report.py:531's first arm) agrees
    with no note at all: the denial is of a segment's containment, never of the compound's own naming — this is the
    label the a1 II's definition holds since 2026-11-24, and it must judge as it stands."""
    assert R.judge({"Auto/Off": 2}, {2: "Auto/Off"}) == ("agrees", [])

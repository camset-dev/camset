"""kit/provers/greyrow_run.py: each --row gone to through the page scan and asked why it is grey (proving.greyrow), a
line a row in the run's folder, a row's one Right spent once per run folder, mode and context, the row and the context
compared as the kit resolves and folds them, a STOP's line written before the session's close, and another body refused
before anything is sent. The session and the camera's records are stood in for; tests/test_greyrow.py holds the
procedure's own."""
import contextlib
import io
import json
import sys
from pathlib import Path
from types import SimpleNamespace

import pytest

KIT = Path(__file__).resolve().parents[1]
for p in (KIT, KIT / "provers", KIT / "tests"):
    if str(p) not in sys.path:
        sys.path.insert(0, str(p))
import boxes_run  # noqa: E402,F401
import greyrow_run as G  # noqa: E402
import test_greyrow as T  # noqa: E402   (its made-up camera)
from camkit import first_open, paths  # noqa: E402
from camkit.link import StopRequested  # noqa: E402
from proving import greyrow  # noqa: E402

REAL_ONE_ROW = G.one_row
FS = ("labels", "framing stabilizer")
LUT = ("labels", "select lut")
# a page scan of one row, "Proxy Settings": "Px Proxy Settings" (its icon read as letters) is that row too (target_of)
CYCLE = [{"kind": "menu", "page": "k1", "row": 0}]
MODEL = {"k1": {"key": "k1", "breadcrumb": "Shooting > Proxy", "rows": [{"label": "Proxy Settings"}]}}


class Seen:
    """camkit.first_open.Seen's two questions: every row seen opened."""

    def seen(self, path) -> bool:
        return True

    def unseen(self, path) -> list:
        return []


def test_row_paths_and_spent_rows(tmp_path):
    assert G.row_paths(["Framing Stabilizer", " Auto Framing Settings >  Framing Tracking Speed ", " "]) == [
        ["Framing Stabilizer"], ["Auto Framing Settings", "Framing Tracking Speed"]]
    f = tmp_path / G.LINES
    f.write_text("\n".join(json.dumps(x) for x in (
        {"mode": "Movie", "context": "", "path": ["A"], "keys": [["labels", "a"], ["row", "k1", 0]], "spent": True},
        {"mode": "Movie", "context": "", "path": ["B"], "keys": [["labels", "b"]], "spent": False},
        {"mode": "Movie", "context": "Touch Off", "path": ["C"], "keys": [["labels", "c"]], "spent": True},
        {"mode": "Movie", "context": "Touch Off", "path": ["E"], "spent": True},      # no keys: its labels folded
        {"mode": "Movie", "context": "Touch Off", "path": ["F"], "kind": "look", "keys": [["labels", "f"]]},
        {"mode": "Stills", "context": "", "path": ["D"], "keys": [["labels", "d"]], "spent": True})) + "\n",
        encoding="utf-8")
    assert G.spent_rows(f, "Movie", "") == {("labels", "a"), ("row", "k1", 0)}
    assert G.spent_rows(f, "Movie", "touch  off") == {("labels", "c"), ("labels", "e")}, "the context folded"


def test_a_rows_keys_are_its_folded_labels_and_the_row_the_scan_leads_to():
    assert G.row_keys([], {}, ["Framing  Stabilizer"]) == (FS,)
    assert G.row_keys(CYCLE, MODEL, ["Px Proxy Settings"]) == (("labels", "px proxy settings"), ("row", "k1", 0))
    assert G.row_keys(CYCLE, MODEL, ["Proxy Settings", "Proxy  Format"]) == (
        ("labels", "proxy settings", "proxy format"), ("row", "k1", 0, "proxy format"))


def test_an_older_and_a_newer_name_of_one_row_are_one_row_for_the_runner(own_runs, tmp_path, monkeypatch):
    """With a ROW_NAMES entry in force, both row_keys of "Proxy Settings > Px Proxy Recording" are those of the camera's
    "Proxy Settings > Proxy Recording" (the path renamed whole before the scan row's key drops its top label), so the
    two named in one run are asked once."""
    from camkit import datafiles, definitions, row_names
    from conftest import TEST_CAMERA
    monkeypatch.setattr(definitions, "DATA", tmp_path / "data")
    p = datafiles.hand_tables_file(TEST_CAMERA)
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(json.dumps({"camera": TEST_CAMERA, "ROW_NAMES": {
        "Proxy Settings > Px Proxy Recording": "Proxy Settings > Proxy Recording"}}), encoding="utf-8")
    row_names.forget()
    try:
        older = G.row_keys(CYCLE, MODEL, ["Proxy Settings", "Px Proxy Recording"])
        assert older == G.row_keys(CYCLE, MODEL, ["Proxy Settings", "Proxy Recording"]) == (
            ("labels", "proxy settings", "proxy recording"), ("row", "k1", 0, "proxy recording"))
        lines, asked, closed = run_main(monkeypatch, ["Proxy Settings > Px Proxy Recording",
                                                      "Proxy Settings > Proxy Recording"], spend, scan=(CYCLE, MODEL))
        assert [k for k, _ in asked] == [older]
    finally:
        row_names.forget()


def test_a_table_added_between_two_runs_leaves_the_row_no_second_right(own_runs, tmp_path, monkeypatch):
    """Run 1, no table: the row's Right spent under its older name, the line's keys written so. Then the ROW_NAMES entry
    is added; run 2 in the same folder, mode and context asks by the camera's name, the records holding the row under
    it: "right already pressed", since every earlier line's path is keyed again under the table in force now."""
    from camkit import datafiles, definitions, row_names
    from conftest import TEST_CAMERA
    older, camera = ["Proxy Settings", "Px Proxy Recording"], ["Proxy Settings", "Proxy Recording"]
    monkeypatch.setattr(definitions, "DATA", tmp_path / "data")
    p = datafiles.hand_tables_file(TEST_CAMERA)
    p.parent.mkdir(parents=True, exist_ok=True)

    def table(**names):
        p.write_text(json.dumps({"camera": TEST_CAMERA, **names}), encoding="utf-8")
        row_names.forget()
    table()
    cam = T.GreyCam(label=older[-1])
    T.world(monkeypatch, cam)
    monkeypatch.setattr(G, "stored_reason", lambda cycle, model, path: None)
    monkeypatch.setattr(G, "reach", lambda c, cycle, model, path: setattr(c, "where", "row"))
    run_main(monkeypatch, [" > ".join(older)], None, real_one_row=True, cam=cam)
    assert cam.keys.count("right") == 1 and lines_written()[0]["keys"] == [["labels", "proxy settings",
                                                                             "px proxy recording"]]
    table(ROW_NAMES={" > ".join(older): " > ".join(camera)})
    try:
        cam.where, cam.keys, cam.label, cam.lit = "row", [], camera[-1], camera[-1]
        lines, asked, closed = run_main(monkeypatch, [" > ".join(camera)], None, real_one_row=True, cam=cam)
        assert "right" not in cam.keys and lines[-1]["outcome"] == greyrow.TRIED, (cam.keys, lines[-1])
    finally:
        row_names.forget()


# what the camera's notices named on 2026-11-20 (kit2_greyrow, the prover's first camera run), by the grey row: a copy
# kept here, names and labels only; each notice's words are its own with the blocker's value left out (decision 16)
NAMED = {"ISO AUTO Min. SS": "Shoot Mode", "Framing Stabilizer": "Touch Operation", "Focus Mode": "Focus Mode Dial",
         "Aspect Marker Level": "HDMI Info. Display", "Select LUT": "Log Shooting"}
NOTICE = "This operation or setting not available as follows {}"
# the footer a notice's text ends on when OCR reads its OK button along ("• OK", "•ОК" with Cyrillic letters, "0K")
FOOTER = r"[\s•·]+[OoО0][KkКк][\s•·]*$"


def a1ii_definition() -> dict:
    return json.loads((KIT.parent / "editor" / "definitions" / "ILCE-1M2_fw4.00.json").read_text(encoding="utf-8"))


def misnamed(text: str, labels, doc: dict) -> str:
    """Why the blocker the rule takes from a notice's words (camkit.coverage.blocker_of on `labels`) is not the whole of
    the blocker's name, "" when it is. Where it names a row, what follows that label in the notice must be nothing, or
    start with a value the definition `doc` gives a setting of that name or row, as a whole word (the footer's OK left
    out, and anything OCR read past the value): "Focus Mode" taken from "... as follows Focus Mode Dial Set with Dial"
    leaves "Dial Set with Dial", no value of Focus Mode; one leading token of a single character is left out too, once,
    where a value follows it (the value's icon, which OCR reads as a letter), and a longer one never. Where it names no
    row, no row label or setting name of the definition may start what follows "as follows": a label the rule's
    vocabulary lacks ("Shoot Mode", withheld as an Fn function too) would else go unnamed."""
    import re

    from camkit import coverage
    tail = re.sub(FOOTER, "", " ".join(str(text).split()).split("as follows", 1)[-1]).strip(" .:•")
    got = coverage.blocker_of(text, labels)
    if got and "row" in got:
        rest = coverage.plain(tail)[len(coverage.plain(got["row"])):].strip()
        values = {coverage.plain(str(v[1])) for s in doc["settings"] for v in s.get("values") or []
                  if coverage.plain(got["row"]) in (coverage.plain(s.get("name") or ""),
                                                   coverage.plain((s.get("row") or [""])[-1]))}
        if not coverage.plain(tail).startswith(coverage.plain(got["row"])):
            return f"{got['row']!r} is not what {tail!r} starts with"
        def starts(r: str) -> bool:
            return any(r == v or r.startswith(v + " ") for v in values if v)
        head, _, after = rest.partition(" ")
        whole = not rest or starts(rest) or (len(head) == 1 and bool(after) and starts(after))
        return "" if whole else f"{got['row']!r} leaves {rest!r}, no value of it"
    known = [x for x in coverage.known_labels(doc)
             if coverage.plain(tail) == coverage.plain(x) or coverage.plain(tail).startswith(coverage.plain(x) + " ")]
    return f"no row named, though {tail!r} starts with {max(known, key=len)!r}" if known else ""


def test_the_camera_runs_notices_name_their_blockers_by_the_labels_the_runner_hands_over(monkeypatch):
    """Every notice the camera gave the grey-row runs (kit2_greyrow/greyrows.jsonl, whatever rows it has grown), judged
    by the rule the runner's lines follow: coverage.blocker_of on runner.blocker_labels, the labels greyrow_run hands
    over (with no page model: the definition's vocabulary every run's holds), names the whole blocker (misnamed). The
    run folder is live: no row, count or line of it is expected here; the first run's own expectations are a copy kept
    in this file (the next test)."""
    import runner
    lines = paths.a1ii_root() / "kit2_greyrow" / "greyrows.jsonl"
    if not lines.exists():
        pytest.skip("the a1 II's kit2_greyrow lines are not here")
    doc = a1ii_definition()
    monkeypatch.setattr(runner, "definition", lambda: doc)
    labels = runner.blocker_labels({})
    notices = [((x.get("notice") or {}).get("text") or "", " > ".join(x.get("path") or []))
               for x in (json.loads(t) for t in lines.read_text(encoding="utf-8").splitlines() if t.strip())]
    named = [(text, row) for text, row in notices if "as follows" in text]
    if not named:
        pytest.skip("no notice in the a1 II's kit2_greyrow lines yet")
    wrong = [f"{row}: {why}" for text, row in named for why in [misnamed(text, labels, doc)] if why]
    assert not wrong, wrong


def test_the_first_runs_blockers_are_named_whole_by_the_runner_labels_and_were_not_by_a_screens_allow_list(monkeypatch):
    """The first camera run's lines (a copy, NAMED) said no blocker for ISO AUTO Min. SS and Framing Stabilizer and
    "Focus Mode" for the Focus Mode rows: runner.known_labels, a screen's allow-list, withholds a label that is also a
    value somewhere (Shoot Mode and Touch Operation are Fn functions too) and holds no table's item (Focus Mode Dial,
    under Mode Dial Control Set), so blocker_of found nothing or a shorter label. runner.blocker_labels, the ledger's
    own vocabulary beside the page model's, names each one whole; misnamed, the live test's judge, says what was
    wrong with each of the old namings. What the old list gives for Focus Mode Dial follows the definition it reads
    (the shorter label, or none once "Focus Mode" is some setting's value too), so the test holds on a definition
    before and after a data pass."""
    from camkit import coverage
    import runner
    doc = a1ii_definition()
    monkeypatch.setattr(runner, "definition", lambda: doc)
    labels, old = runner.blocker_labels({}), runner.known_labels({})
    for row, blocker in NAMED.items():
        assert coverage.blocker_of(NOTICE.format(blocker), labels) == {"row": blocker}, row
        assert misnamed(NOTICE.format(blocker), labels, doc) == "", row
    assert coverage.blocker_of(NOTICE.format("Shoot Mode"), old) is None, "the defect, as it stood"
    # the allow-list holds no table's item, so never Focus Mode Dial whole: the shorter "Focus Mode" where it keeps
    # that label, none where the definition makes "Focus Mode" a value too and the list withholds it (the definition
    # of data pass 10 does: a value name as the camera draws it); misnamed calls either wrong
    assert "Focus Mode Dial" not in old
    shorter = "Focus Mode" in old
    assert coverage.blocker_of(NOTICE.format("Focus Mode Dial"), old) == ({"row": "Focus Mode"} if shorter else None)
    assert misnamed(NOTICE.format("Shoot Mode"), old, doc).startswith("no row named, though")
    assert misnamed(NOTICE.format("Focus Mode Dial Set with Dial"), old, doc) == (
        "'Focus Mode' leaves 'dial set with dial', no value of it" if shorter else
        "no row named, though 'Focus Mode Dial Set with Dial' starts with 'Focus Mode Dial'")
    # a value the definition gives the blocker passes, a word that is none does not; the footer's OK is left out
    assert misnamed(NOTICE.format("Focus Mode Dial Set with Dial •ОК"), labels, doc) == ""
    assert misnamed(NOTICE.format("Log Shooting Off • 0K"), labels, doc) == ""
    assert misnamed(NOTICE.format("Log Shooting Off ~"), labels, doc) == "", "a stray mark after the value"
    assert misnamed(NOTICE.format("Log Shooting Sideways"), labels, doc) == "'Log Shooting' leaves 'sideways', no value of it"
    assert misnamed(NOTICE.format("Log Shooting Offset"), labels, doc).endswith("no value of it"), "a value only whole"


def test_one_letter_in_front_of_the_blockers_value_is_its_icon_and_no_more(monkeypatch):
    """The camera draws a value's icon in front of the value in a notice, and OCR may read it as one letter: misnamed
    leaves out one token of a single character where a value of the blocker follows it, never two characters, and never
    a letter before a word that is no value. The blocker and its value come from the definition at test time, looked up
    as misnamed looks them up, so no value is written here (decision 16)."""
    from camkit import coverage
    import runner
    doc = a1ii_definition()
    monkeypatch.setattr(runner, "definition", lambda: doc)
    labels = runner.blocker_labels({})
    blocker, value = next((b, str(v[1])) for b in NAMED.values() for s in doc["settings"] for v in s.get("values") or []
                          if str(v[1]).strip() and coverage.plain(b) in (coverage.plain(s.get("name") or ""),
                                                                         coverage.plain((s.get("row") or [""])[-1])))
    assert misnamed(NOTICE.format(f"{blocker} {value}"), labels, doc) == ""
    assert misnamed(NOTICE.format(f"{blocker} q {value} • OK"), labels, doc) == "", "one letter: the value's icon"
    assert misnamed(NOTICE.format(f"{blocker} qq {value}"), labels, doc).endswith("no value of it"), "two characters"
    assert misnamed(NOTICE.format(f"{blocker} q Sideways"), labels, doc).endswith("no value of it"), "no value after it"
    assert misnamed(NOTICE.format(f"{blocker} q"), labels, doc).endswith("no value of it"), "a letter and nothing"


def test_the_runner_hands_blocker_of_the_blocker_labels(monkeypatch):
    seen = []
    import runner
    monkeypatch.setattr(runner, "definition", lambda: {"settings": [{"name": "Focus Mode Dial", "row": ["Mode Dial"]}]})
    monkeypatch.setattr(runner, "known_labels", lambda model=None: {"Focus Mode"})
    assert runner.blocker_labels({}) == {"Focus Mode", "Focus Mode Dial", "Mode Dial"}
    monkeypatch.setattr(G, "blocker_labels", lambda model: seen.append(model) or {"Shoot Mode"})
    run_main(monkeypatch, ["Framing Stabilizer"], spend, labels_too=False)
    assert seen == [{}]


def test_a_row_the_kit_may_not_open_is_passed_over_before_anything_is_pressed(monkeypatch):
    monkeypatch.setattr(G, "stored_reason", lambda cycle, model, path: None)
    monkeypatch.setattr(G, "reach", lambda *a: pytest.fail("reached a row the kit may not open"))
    line = G.one_row(None, [], {}, ["Format"], Seen(), set(), (("labels", "format"),), set(), say=lambda m: None)
    assert (line["outcome"], line["right"]) == (greyrow.PASSED, False)


def test_a_row_the_scan_does_not_lead_to_is_not_reached_and_asked_nothing(monkeypatch):
    monkeypatch.setattr(G, "stored_reason", lambda cycle, model, path: None)

    def reach(*a):
        raise greyrow.Failed("Framing Stabilizer: the page scan does not lead to 'Framing Stabilizer' from here")
    monkeypatch.setattr(G, "reach", reach)
    monkeypatch.setattr(greyrow, "ask_why", lambda *a, **k: pytest.fail("asked a row not reached"))
    line = G.one_row(None, [], {}, ["Framing Stabilizer"], Seen(), set(), (FS,), set(), say=lambda m: None)
    assert (line["outcome"], line["right"]) == (G.NOT_REACHED, False)


def run_main(monkeypatch, rows, one_row, context="Touch Off", scan=([], {}), extra=(), real_one_row=False, cam="cam",
             labels_too=True):
    """greyrow_run.main with its session and the camera's records stood in for; returns (the lines written, the keys
    each row was asked with and the rows spent before it, what was closed). real_one_row: the runner's own one_row,
    whatever the test stood in for under it, `one_row` unused; cam: the session's camera; labels_too: the blocker's
    labels stood in for (none), else as the test left them."""
    asked, closed = [], []
    monkeypatch.setattr(G, "load_scan", lambda s: scan)
    if labels_too:
        monkeypatch.setattr(G, "blocker_labels", lambda model: set())
    monkeypatch.setattr(first_open, "seen_record", lambda camera=None: Seen())
    monkeypatch.setattr(G, "eyes_from_config", lambda run: SimpleNamespace(close=lambda: None))
    monkeypatch.setattr(G, "close_screen", lambda cam, link: closed.append("menu"))

    @contextlib.contextmanager
    def session(run, eyes, **kw):
        assert set(kw) == {"reach"}
        yield SimpleNamespace(cam=cam, link="link", start=Path("00001_before.DAT"))
    monkeypatch.setattr(G, "prover_session", session)

    def one(cam, cycle, model, path, seen, tried, keys, labels, say=None, **kw):
        asked.append((keys, set(tried)))
        return one_row(path, tried, keys)
    monkeypatch.setattr(G, "one_row", REAL_ONE_ROW if real_one_row else one)
    argv = ["greyrow_run.py", "--in", "Movie", "--context", context, "--run", "kit2_greyrow_test", *extra]
    for r in rows:
        argv += ["--row", r]
    monkeypatch.setattr(sys, "argv", argv)
    with contextlib.redirect_stdout(io.StringIO()):
        G.main()
    return lines_written(), asked, closed


def lines_written() -> list:
    f = paths.run_root() / "kit2_greyrow_test" / G.LINES
    return [json.loads(x) for x in f.read_text(encoding="utf-8").splitlines()] if f.exists() else []


def spend(path, tried, keys):
    tried.update(keys)
    return {"path": path, "right": True, "outcome": greyrow.NOTICE}


def test_the_runner_writes_a_line_a_row_and_spends_each_rows_right_once(monkeypatch):
    lines, asked, closed = run_main(monkeypatch, ["Framing Stabilizer", "Select LUT"], spend)
    assert [(x["path"], x["mode"], x["context"], x["start"], x["spent"], x["keys"]) for x in lines] == [
        (["Framing Stabilizer"], "Movie", "Touch Off", "00001_before.DAT", True, [list(FS)]),
        (["Select LUT"], "Movie", "Touch Off", "00001_before.DAT", True, [list(LUT)])]
    assert closed == ["menu", "menu"] and asked[0][1] == set()
    # the same run folder, mode and context again: both rows' Rights are spent, as the run's file says
    lines, asked, closed = run_main(monkeypatch, ["Framing Stabilizer"], spend)
    assert asked[0][1] == {FS, LUT}


def test_two_spellings_of_one_row_in_one_run_are_asked_once(monkeypatch):
    lines, asked, closed = run_main(monkeypatch, ["Framing Stabilizer", "framing stabilizer", "Framing  Stabilizer"],
                                    spend)
    assert [k for k, _ in asked] == [(FS,)] and len(lines) == 1 and closed == ["menu"]


def test_two_readings_the_scan_leads_to_one_row_are_asked_once(monkeypatch):
    """"Px Proxy Settings" folds to other labels than "Proxy Settings", but the page scan leads both to its one row."""
    lines, asked, closed = run_main(monkeypatch, ["Proxy Settings", "Px Proxy Settings"], spend, scan=(CYCLE, MODEL))
    assert [k for k, _ in asked] == [(("labels", "proxy settings"), ("row", "k1", 0))]


def test_a_rerun_spelling_the_row_or_wording_the_context_otherwise_gets_no_second_right(monkeypatch):
    run_main(monkeypatch, ["Proxy Settings"], spend, context="Touch Off", scan=(CYCLE, MODEL))
    lines, asked, closed = run_main(monkeypatch, ["Px Proxy Settings"], spend, context="touch  off", scan=(CYCLE, MODEL))
    assert ("row", "k1", 0) in asked[0][1], "spent under the row the scan leads to"
    lines, asked, closed = run_main(monkeypatch, ["Proxy Settings"], spend, context="Touch On", scan=(CYCLE, MODEL))
    assert asked[0][1] == set(), "another context is another state, which asks again"


def test_two_spellings_get_one_right_on_the_made_up_camera(monkeypatch):
    """The review's probe: the real one_row and ask_why on one made-up camera reached by every spelling."""
    cam = T.GreyCam()
    T.world(monkeypatch, cam)
    monkeypatch.setattr(G, "load_scan", lambda s: ([], {}))
    monkeypatch.setattr(G, "blocker_labels", lambda model: {"Touch Operation"})
    monkeypatch.setattr(first_open, "seen_record", lambda camera=None: first_open.Seen(opened={("framing stabilizer",)}))
    monkeypatch.setattr(G, "eyes_from_config", lambda run: SimpleNamespace(close=lambda: None))
    monkeypatch.setattr(G, "stored_reason", lambda cycle, model, path: None)
    monkeypatch.setattr(G, "reach", lambda c, cycle, model, path: setattr(c, "where", "row"))
    monkeypatch.setattr(G, "close_screen", lambda c, link: None)

    @contextlib.contextmanager
    def session(run, eyes, **kw):
        yield SimpleNamespace(cam=cam, link="link", start=Path("00001_before.DAT"))
    monkeypatch.setattr(G, "prover_session", session)
    monkeypatch.setattr(sys, "argv", ["greyrow_run.py", "--in", "Movie", "--run", "kit2_greyrow_probe",
                                      "--row", "Framing Stabilizer", "--row", "framing stabilizer",
                                      "--row", "Framing  Stabilizer"])
    with contextlib.redirect_stdout(io.StringIO()):
        G.main()
    assert cam.keys.count("right") == 1, cam.keys


def test_a_stop_in_a_row_writes_its_line_and_goes_up_to_the_session(monkeypatch):
    """The session's close and restore (runner.prover_session) take it from there: the row's line says its Right was
    spent, so no later run in that folder, mode and context gives it a second."""
    def one(path, tried, keys):
        tried.update(keys)
        raise StopRequested("STOP file")
    with pytest.raises(StopRequested):
        run_main(monkeypatch, ["Framing Stabilizer", "Select LUT"], one)
    assert [(x["path"], x["outcome"], x["right"], x["spent"]) for x in lines_written()] == [
        (["Framing Stabilizer"], G.STOPPED, None, True)]


def test_a_playback_view_stops_the_run_with_its_line_written(monkeypatch):
    """The review's probe: after a Right brought up the playback view, no next row (its MENU would go out in Playback,
    then Downs and Rights in that menu): the row's line is written and the run goes up to the session's close, which
    leaves the view."""
    asked = []

    def ask_why(cam, path, **kw):
        asked.append(path)
        kw["tried"].update(kw["keys"])
        raise greyrow.StopsRun("the Right brought up the camera's playback view (00009_right.png)",
                               {"path": path, "right": True, "outcome": greyrow.PLAYBACK})
    monkeypatch.setattr(greyrow, "ask_why", ask_why)
    monkeypatch.setattr(G, "stored_reason", lambda cycle, model, path: None)
    monkeypatch.setattr(G, "reach", lambda *a: None)
    with pytest.raises(greyrow.StopsRun):
        run_main(monkeypatch, ["A", "B"], lambda path, tried, keys: None, real_one_row=True)
    assert asked == [["A"]]
    assert [(x["path"], x["outcome"], x["right"], x["spent"]) for x in lines_written()] == [
        (["A"], greyrow.PLAYBACK, True, True)]


def test_a_look_run_presses_nothing_on_its_rows_and_spends_no_right(monkeypatch):
    """--look: each row reached as ever (reach and close_screen, stood in for here, are the only keys) and looked at:
    no Help, no Right, a line of a look's kind with no "spent", and the run's spent rows untouched, a spent row looked at
    again all the same."""
    cam = T.GreyCam()
    T.world(monkeypatch, cam)
    reached = []
    monkeypatch.setattr(G, "stored_reason", lambda cycle, model, path: None)
    def reach(c, cycle, model, path):
        reached.append(path)
        c.where, c.lit = "row", path[-1]
    monkeypatch.setattr(G, "reach", reach)
    monkeypatch.setattr(greyrow, "ask_why", lambda *a, **k: pytest.fail("a look asked why"))
    run_main(monkeypatch, ["Select LUT"], spend)                    # a row spent before, by an ordinary run
    lines, asked, closed = run_main(monkeypatch, ["Framing Stabilizer", "Select LUT"], None, extra=["--look"],
                                    real_one_row=True, cam=cam)
    looks = [x for x in lines if x.get("kind") == "look"]
    assert reached == [["Framing Stabilizer"], ["Select LUT"]] and cam.keys == []
    assert [(x["path"], x["outcome"], "spent" in x, "right" in x) for x in looks] == [
        (["Framing Stabilizer"], greyrow.DRAWN_GREY, False, False), (["Select LUT"], greyrow.DRAWN_GREY, False, False)]
    assert G.spent_rows(paths.run_root() / "kit2_greyrow_test" / G.LINES, "Movie", "Touch Off") == {LUT}


def test_another_body_stops_the_session_before_anything_is_sent(monkeypatch):
    import proving.nav
    monkeypatch.setattr(first_open, "other_body", lambda link, camera: "the camera connected is ILCE-7M5_fw1.00")
    monkeypatch.setattr(proving.nav, "to_shooting", lambda *a: pytest.fail("a key was sent"))
    with pytest.raises(SystemExit, match="nothing was sent"):
        G.this_body_first("ILCE-1M2_fw4.00")("link", "eyes", "the start download")
    went = []
    monkeypatch.setattr(first_open, "other_body", lambda link, camera: "")
    monkeypatch.setattr(proving.nav, "to_shooting", lambda link, eyes, why: went.append(why))
    G.this_body_first("ILCE-1M2_fw4.00")("link", "eyes", "the start download")
    assert went == ["the start download"]


def test_sweep_options_for_map_fallback_and_submenu_children(tmp_path, monkeypatch):
    run_root = tmp_path / "runs" / "NEW-CAM_fw1.00"
    (run_root / "kit2_pass1").mkdir(parents=True)
    (run_root / "kit2_pass1" / "map_all.json").write_text(
        json.dumps({
            "rows": [
                {"path": ["Drive Mode"], "kind": "dialog", "options": [
                    {"label": "Single Shooting"},
                    {"label": "Continuous Shooting: Hi+"},
                ]},
                {"path": ["Auto Framing Settings", "Auto Framing"], "kind": "list", "options": [
                    {"label": "On"},
                    {"label": "Off"},
                ]},
                {"path": ["Recognition Target", "Auto", "Human"], "kind": "list", "options": [{"label": "On"}]},
                {"path": ["Recognition Target", "Human", "Tracking Shift Range"], "kind": "list", "options": [{"label": "3"}]},
                {"path": ["Recognition Target", "Animal", "Tracking Shift Range"], "kind": "list", "options": [{"label": "3"}]},
            ]
        }),
        encoding="utf-8",
    )
    monkeypatch.setattr(
        G,
        "definition",
        lambda: {
            "settings": [
                {"key": "global:0x121e", "name": "Auto Framing", "row": ["Auto Framing Settings", "Auto Framing"], "values": [[0, "On"], [1, "Off"]]},
                {"key": "global:0x1c32", "name": "Auto Framing", "row": ["Auto Framing Settings", "Auto Framing"], "values": [[0, "Off"], [6, "On: Center"]]},
            ]
        },
    )
    assert G.sweep_options_for(["Drive Mode"], run_root=run_root) == ["Single Shooting", "Continuous Shooting: Hi+"]
    assert G.sweep_options_for(["Auto Framing Settings", "Auto Framing"], run_root=run_root) == ["On", "Off"]
    assert G.sweep_options_for(["Recognition Target"], run_root=run_root) == ["Auto", "Human", "Animal"]


def test_sweep_downloads_dat_handles_refused_option_and_drafts_valid_rules(tmp_path, monkeypatch, own_runs):
    import sys as _sys
    from camkit import camset, grey_obs, grey_rules
    from conftest import TEST_CAMERA

    sample = KIT.parent / "editor" / "definitions" / "ILCE-1M2_fw4.00.DAT"
    if not sample.exists():
        pytest.skip("sample DAT missing")
    base_cs = camset.read(sample)
    run_root = own_runs / TEST_CAMERA
    run_dir = run_root / "kit2_grey_sweep_test"
    dat_dir = run_dir / "dat"
    dat_dir.mkdir(parents=True)

    d_start = dat_dir / "00001_before.DAT"
    d_off = dat_dir / "sweep-00.DAT"
    d_on = dat_dir / "sweep-01.DAT"
    d_start.write_bytes(sample.read_bytes())
    d_off.write_bytes(camset.with_values(base_cs, {(0, 0x0498): b"\x00"}))
    d_on.write_bytes(camset.with_values(base_cs, {(0, 0x0498): b"\x01"}))

    doc = {
        "camera": {"live_mode": {"key": "global:0x13bf", "modes": {"0": "Stills", "1": "Movie"}}},
        "settings": [
            {"key": "global:0x0498", "id": 0x0498, "name": "HDMI Info. Display", "row": ["HDMI Info. Display"], "values": [[0, "Off"], [1, "On"]]},
            {"key": "global:0x1476", "id": 0x1476, "name": "Aspect Marker Level", "row": ["Aspect Marker Level"], "values": [[0, "Off"], [1, "On"]]},
        ],
    }

    import runner
    monkeypatch.setattr(G, "definition", lambda: doc)
    monkeypatch.setattr(runner, "definition", lambda: doc)
    monkeypatch.setattr(G, "load_scan", lambda s: ([], {}))
    monkeypatch.setattr(G, "blocker_labels", lambda model: {"HDMI Info. Display"})
    monkeypatch.setattr(first_open, "seen_record", lambda camera=None: Seen())
    monkeypatch.setattr(G, "eyes_from_config", lambda run: SimpleNamespace(close=lambda: None))
    monkeypatch.setattr(G, "close_screen", lambda cam, link: None)
    monkeypatch.setattr(G, "current_eyes", lambda: "hdmi")

    import afreg_run
    import mode_switch
    import prove_run
    import proving.base

    chosen_opts = []

    def fake_set(cam, cycle, model, bpath, opt, mode="Stills"):
        chosen_opts.append(opt)
        if opt == "RefusedOpt":
            raise prove_run.Failed("option currently greyed")

    monkeypatch.setattr(afreg_run, "set_setup_row", fake_set)
    monkeypatch.setattr(mode_switch, "open_menu", lambda cam: None)
    monkeypatch.setattr(prove_run, "to_shooting", lambda link, hdmi, why: None)
    monkeypatch.setattr(proving.base, "wait_lock", lambda *a, **k: None)

    class StubLink:
        def download(self, tag):
            return d_off if tag == "sweep-00" else d_on

    @contextlib.contextmanager
    def session(run, eyes, **kw):
        yield SimpleNamespace(cam="cam", link=StubLink(), start=d_start)

    monkeypatch.setattr(G, "prover_session", session)

    def fake_one(cam, cycle, model, path, seen, tried, keys, labels, say=None, look=False):
        if chosen_opts[-1] == "Off":
            return {"kind": greyrow.LOOK, "path": path, "outcome": greyrow.NOT_GREY, "grey": 240.0}
        return {"kind": greyrow.LOOK, "path": path, "outcome": greyrow.DRAWN_GREY, "grey": 120.0}

    monkeypatch.setattr(G, "one_row", fake_one)
    monkeypatch.setattr(
        _sys,
        "argv",
        [
            "greyrow_run.py",
            "--in",
            "Stills",
            "--sweep",
            "HDMI Info. Display",
            "--options",
            "Off,On,RefusedOpt",
            "--hdmi",
            "in",
            "--look",
            "--run",
            "kit2_grey_sweep_test",
            "--row",
            "Aspect Marker Level",
        ],
    )
    with contextlib.redirect_stdout(io.StringIO()):
        G.main()

    summary = json.loads((run_dir / "sweep_summary.json").read_text(encoding="utf-8"))
    res = summary["rows"]["Aspect Marker Level"]
    assert res["grey_options"] == ["On"]
    assert res["white_options"] == ["Off"]
    assert [x["outcome"] for x in res["looks"]] == [greyrow.NOT_GREY, greyrow.DRAWN_GREY, "blocker_option_refused"]
    assert res["looks"][0]["blocker_code"] == 0 and res["looks"][1]["blocker_code"] == 1

    obs_lines = [json.loads(t) for t in (run_dir / grey_obs.OBS_FILE).read_text(encoding="utf-8").splitlines() if t.strip()]
    assert [o["dat"] for o in obs_lines] == ["dat/sweep-00.DAT", "dat/sweep-01.DAT"]

    drafts = json.loads((run_dir / "draft_grey_rules.json").read_text(encoding="utf-8"))
    fix = drafts["GREY_RULES"]["global:0x1476"]
    assert fix["inactive_if"]["hdmi_device"] is True
    assert fix["inactive_if"]["values"] == [1]
    assert fix["inactive_if"]["unlock"] == 0
    looks_ev = drafts["evidence"]["GREY_RULES"]["global:0x1476"]["looks"]
    assert grey_rules.shape_problems(looks_ev, ["Stills", "Movie"]) == []
    assert len(drafts["problems"].get("global:0x1476") or []) == 1
    assert "HDMI cable out" in drafts["problems"]["global:0x1476"][0]
    hdmi_out_look = {
        "run": "kit2_hdmi_out",
        "line": 1,
        "mode": "Stills",
        "drawn": "white",
        "blocker": 1,
        "kit_set": ["mode", "blocker"],
        "hdmi": "out",
    }
    assert grey_rules.look_problems(fix, looks_ev + [hdmi_out_look], ["Stills", "Movie"]) == []


def test_option_looks_walks_sidelist_without_enter_and_groups_summary(tmp_path, monkeypatch, own_runs):
    import sys as _sys
    from conftest import TEST_CAMERA

    run_root = own_runs / TEST_CAMERA
    run_dir = run_root / "kit2_opt_looks_test"
    dat_dir = run_dir / "dat"
    dat_dir.mkdir(parents=True)
    d_start = dat_dir / "00001_before.DAT"
    d_start.write_bytes(b"\x00" * 16)

    doc = {
        "camera": {"live_mode": {"key": "global:0x13bf", "modes": {"0": "Stills"}}},
        "settings": [
            {"key": "global:0x0527[0]", "id": 0x0527, "name": "Gamma",
             "row": ["Picture Profile", "PP1", "Gamma"], "values": [[0, "Movie"], [11, "HLG"]]},
            {"key": "global:0x0737[0]", "id": 0x0737, "name": "Color Mode",
             "row": ["Picture Profile", "PP1", "Color Mode"],
             "values": [[0, "Movie"], [10, "BT.2020"]]},
        ],
    }

    import mode_switch
    import proving.base
    import prove_run
    from proving import greyed

    monkeypatch.setattr(G, "definition", lambda: doc)
    monkeypatch.setattr(G, "load_scan", lambda s: ([], {}))
    monkeypatch.setattr(G, "blocker_labels", lambda model: set())
    monkeypatch.setattr(first_open, "seen_record", lambda camera=None: Seen())
    monkeypatch.setattr(G, "eyes_from_config", lambda run: SimpleNamespace(close=lambda: None))
    monkeypatch.setattr(G, "close_screen", lambda cam, link: None)
    monkeypatch.setattr(G, "current_eyes", lambda: "osd")
    monkeypatch.setattr(prove_run, "to_shooting", lambda link, hdmi, why: None)
    monkeypatch.setattr(proving.base, "wait_lock", lambda *a, **k: None)

    gamma_now = ["Movie"]

    class OptCam:
        def __init__(self):
            self.kind = "submenu"
            self.opts = ["Movie", "BT.2020"]
            self.at = 0
            self.presses = []
            self.frame = SimpleNamespace(path=tmp_path / "f.png")

        def read(self):
            return SimpleNamespace(kind=self.kind)

        def press(self, key, **kw):
            self.presses.append(key)
            if self.kind == "submenu" and key == "right":
                self.kind = "sidelist"
                self.at = 0
            elif self.kind == "sidelist":
                if key == "down":
                    self.at = (self.at + 1) % len(self.opts)
                elif key == "menu":
                    self.kind = "submenu"

    cam = OptCam()
    monkeypatch.setattr(G, "reach", lambda c, cycle, model, path: None)
    monkeypatch.setattr(greyrow, "look", lambda c, path, seen, stored=None, say=None: {
        "kind": greyrow.LOOK, "path": list(path), "outcome": greyrow.NOT_GREY, "grey": 225.0, "row_frame": "r.png"
    })
    monkeypatch.setattr(greyrow, "lit_of", lambda c: "Color Mode")
    monkeypatch.setattr(greyrow, "open_refused", lambda *a, **k: "")
    monkeypatch.setattr(mode_switch, "_option_text", lambda c, opened: c.opts[c.at])
    monkeypatch.setattr(
        greyed,
        "drawing",
        lambda c, k=None, flags=None, **kw: SimpleNamespace(
            grey_by=lambda: ("pixels" if ((gamma_now[0] == "Movie" and c.opts[c.at] == "BT.2020") or (gamma_now[0] == "HLG" and c.opts[c.at] == "Movie")) else ""),
            pixels=((gamma_now[0] == "Movie" and c.opts[c.at] == "BT.2020") or (gamma_now[0] == "HLG" and c.opts[c.at] == "Movie")),
            reader=None,
            level=120.0,
        ),
    )

    class StubFlags:
        def __init__(self, labels):
            self.labels = list(labels)

        def close(self):
            pass

    monkeypatch.setattr(greyed, "Flags", StubFlags)
    monkeypatch.setattr(
        G.prereq,
        "apply_blocker_option",
        lambda cam_, link, hdmi, cycle, model, bp, opt, **kw: gamma_now.__setitem__(0, opt),
    )

    class StubLink:
        def download(self, tag):
            return d_start

    @contextlib.contextmanager
    def session(run, eyes, **kw):
        yield SimpleNamespace(cam=cam, link=StubLink(), start=d_start)

    monkeypatch.setattr(G, "prover_session", session)
    monkeypatch.setattr(
        _sys,
        "argv",
        [
            "greyrow_run.py",
            "--in",
            "Stills",
            "--option-looks",
            "--sweep",
            "Picture Profile > PP1 > Gamma",
            "--options",
            "Movie,HLG",
            "--run",
            "kit2_opt_looks_test",
            "--row",
            "Picture Profile > PP1 > Color Mode",
        ],
    )
    with contextlib.redirect_stdout(io.StringIO()):
        G.main()

    assert "enter" not in cam.presses
    summary = json.loads((run_dir / "sweep_summary.json").read_text(encoding="utf-8"))
    cm = summary["option_rows"]["Picture Profile > PP1 > Color Mode"]
    assert cm["Movie"]["status"] == "varies"
    assert cm["Movie"]["grey_options"] == ["HLG"]
    assert cm["Movie"]["white_options"] == ["Movie"]
    assert cm["BT.2020"]["status"] == "varies"
    assert cm["BT.2020"]["grey_options"] == ["Movie"]
    assert cm["BT.2020"]["white_options"] == ["HLG"]


def test_sweep_options_for_tables_and_slow_states_and_two_box(tmp_path, monkeypatch):
    from camkit import slow_states

    run_root = tmp_path / "runs" / "TEST_CAM"
    (run_root / "kit2_tables").mkdir(parents=True)
    (run_root / "kit2_tables" / "tables.json").write_text(
        json.dumps({
            "Image Quality Settings": {
                "path": ["Image Quality Settings"],
                "screen": "table",
                "commit": "ok",
                "cells": [
                    {
                        "pos": [464, 120],
                        "row_label": "o File Format",
                        "col_label": "SLOT 1",
                        "opens": "list",
                        "options": [{"label": "o JPEG"}, {"label": "RAW"}],
                    }
                ],
            }
        }),
        encoding="utf-8",
    )
    monkeypatch.setattr(G, "_active_definition_or_none", lambda: None)
    assert G.sweep_options_for(["Image Quality Settings", "File Format"], run_root=run_root) == ["JPEG", "RAW"]

    doc = {
        "camera": {"live_mode": {"key": "global:0x13bf", "modes": {"2": "S&Q"}}},
        "settings": [
            {"key": "global:0x0248", "name": "S&Q Frame Rate", "row": ["S&Q Settings", "Frame Rate Settings", "Frame Rate"],
             "values": [[0, "60fps"], [15, "1fps"]]},
        ],
    }
    assert slow_states.sets_state(doc, ["S&Q Settings", "Frame Rate Settings", "Frame Rate"], "1fps")

    import mode_switch
    import prove_run

    monkeypatch.setattr(mode_switch, "definition", lambda run: {})
    monkeypatch.setattr(mode_switch, "box_proofs", lambda run: set())
    monkeypatch.setattr(mode_switch, "box_proof_keys", lambda run: {})
    monkeypatch.setattr(
        mode_switch,
        "two_box",
        lambda path, mode, d, proved, shown, proof_keys=None: {
            "row": ["S&Q Settings", "Frame Rate Settings"],
            "box": "Frame Rate",
            "names": ["Frame Rate", "Rec Frame Rate"],
            "keys": ["global:0x0244"],
        },
    )
    monkeypatch.setattr(mode_switch, "hand_refused", lambda *a, **k: "")
    monkeypatch.setattr(mode_switch, "set_refused", lambda *a, **k: "")
    monkeypatch.setattr(prove_run, "to_shooting", lambda *a, **k: None)
    calls = []
    monkeypatch.setattr(
        boxes_run,
        "set_value",
        lambda cam, link, cycle, model, row, names, box, opt, allow_held=False: calls.append((row, box, opt, allow_held))
        or {"held": opt, "values": [opt], "already_held": True},
    )
    got = G.prereq.apply_blocker_option(
        SimpleNamespace(read=lambda: SimpleNamespace(kind="shooting"), run=None),
        None,
        None,
        [],
        {},
        ["S&Q Settings", "Frame Rate Settings", "Frame Rate"],
        "60fps",
        mode="S&Q",
        close_fn=lambda *a: None,
    )
    assert got["already_held"] is True
    assert calls == [(["S&Q Settings", "Frame Rate Settings"], "Frame Rate", "60fps", True)]


def test_draft_rules_from_sweep_excludes_subparams_copies_unverified_and_splits_diagnostics():
    doc = {
        "camera": {"live_mode": {"key": "global:0x13bf", "modes": {"0": "Stills"}}},
        "provenance": {"evidence_tier": "mixed"},
        "settings": [
            {"key": "global:0x0053", "id": 0x0053, "name": "Picture Profile", "row": ["Picture Profile"],
             "values": [[0, "Off"], [1, "PP1"]], "proved": {"values": [0, 1]}},
            {"key": "global:0x036a", "id": 0x036a, "name": "Creative Look", "row": ["Creative Look"],
             "values": [[0, "ST"]], "proved": {"values": [0]}},
            {"key": "global:0x0d20[0]", "id": 0x0d20, "index": 0, "name": "Contrast", "row": ["Creative Look"],
             "under_option": "ST(Standard)", "values": [], "proved": {"values": [], "evidence_tier": "unverified"}},
            {"key": "global:0x0e9c", "id": 0x0e9c, "name": "Creative Look (copy)", "row": ["Creative Look"],
             "copy_of": "global:0x036a", "values": [[0, "ST"]], "proved": {"values": [0]}},
            {"key": "global:0x034b", "id": 0x034b, "name": "Face Priority in Mul...", "row": ["Face Priority in Mul..."],
             "values": [[0, "Off"], [1, "On"]], "proved": {"values": [0, 1]}},
            {"key": "global:0x0490", "id": 0x0490, "name": "Output Resolution", "row": ["Output Resolution"],
             "values": [[0, "Auto"]], "proved": {"values": [0], "evidence_tier": "unverified"}},
        ],
    }
    looks = [
        {"option": "PP1", "blocker_code": 1, "drawn_grey": True, "line": 1},
        {"option": "Off", "blocker_code": 0, "drawn_grey": False, "line": 2},
    ]
    summary = {
        "blocker": ["Picture Profile"],
        "mode": "Stills",
        "rows": {
            "Creative Look": {"status": "varies", "looks": looks, "grey_options": ["PP1"], "white_options": ["Off"]},
            "Face Priority in Mul…": {"status": "varies", "looks": looks, "grey_options": ["PP1"], "white_options": ["Off"]},
            "Output Resolution": {"status": "varies", "looks": looks, "grey_options": ["PP1"], "white_options": ["Off"]},
            "No Decode": {
                "status": "varies",
                "looks": [{"option": "Mystery", "blocker_code": None, "drawn_grey": True, "line": 3}, looks[1]],
                "grey_options": ["Mystery"],
                "white_options": ["Off"],
            },
            "Unknown Row": {"status": "varies", "looks": looks, "grey_options": ["PP1"], "white_options": ["Off"]},
        },
    }
    drafts = G.draft_rules_from_sweep(summary, [], "kit2_grey_test", doc)
    assert set(drafts["GREY_RULES"]) == {"global:0x036a", "global:0x034b"}
    assert "global:0x0d20[0]" not in drafts["GREY_RULES"]
    assert "global:0x0e9c" not in drafts["GREY_RULES"]
    assert set(drafts["unverified_candidates"]) == {"global:0x0490"}
    assert drafts["unverified_candidates"]["global:0x0490"]["target_unverified"] is True
    assert set(drafts["undecoded_blockers"]) == {"No Decode"}
    assert drafts["undecoded_blockers"]["No Decode"]["missing_options"] == ["Mystery"]
    assert set(drafts["unmatched_targets"]) == {"Unknown Row"}


def test_look_options_recovers_from_dropped_first_down(monkeypatch, tmp_path):
    import mode_switch

    class FlakyOptCam:
        def __init__(self):
            self.kind = "submenu"
            self.opts = ["JPEG", "HEIF(4:2:0)", "HEIF(4:2:2)"]
            self.at = 0
            self.dropped_once = False
            self.presses = []
            self.frame = SimpleNamespace(path=tmp_path / "f.png")

        def read(self):
            return SimpleNamespace(kind=self.kind)

        def press(self, key, **kw):
            self.presses.append(key)
            if self.kind == "submenu" and key == "right":
                self.kind = "list"
                self.at = 0
            elif self.kind == "list":
                if key == "down":
                    if not self.dropped_once:
                        self.dropped_once = True
                        return
                    self.at = (self.at + 1) % len(self.opts)
                elif key == "menu":
                    self.kind = "submenu"

    cam = FlakyOptCam()
    monkeypatch.setattr(G, "reach", lambda *a: None)
    monkeypatch.setattr(greyrow, "closed", lambda *a: "")
    monkeypatch.setattr(greyrow, "open_refused", lambda *a, **k: "")
    monkeypatch.setattr(greyrow, "lit_of", lambda c: "File Format")
    monkeypatch.setattr(greyrow, "look", lambda *a, **k: {
        "kind": greyrow.LOOK, "path": ["File Format"], "outcome": greyrow.NOT_GREY, "row_frame": "r.png"
    })
    monkeypatch.setattr(mode_switch, "_option_text", lambda c, _o: c.opts[c.at])
    monkeypatch.setattr(mode_switch, "option_drawn", lambda c: (False, SimpleNamespace(level=240.0)))

    lines = G.look_options(cam, [], {}, ["File Format"], Seen())
    assert [ln["option_label"] for ln in lines] == ["JPEG", "HEIF(4:2:0)", "HEIF(4:2:2)"]
    assert cam.dropped_once is True and cam.presses.count("down") == 4


def test_sweep_classifies_nav_failure_distinct_from_camera_refusal(tmp_path, monkeypatch, own_runs):
    import sys as _sys
    import afreg_run
    import mode_switch
    import prove_run
    import proving.base
    from conftest import TEST_CAMERA

    run_root = own_runs / TEST_CAMERA
    run_dir = run_root / "kit2_nav_fail_sweep"
    (run_dir / "dat").mkdir(parents=True)
    d_start = run_dir / "dat" / "00001_before.DAT"
    d_start.write_bytes(b"\x00" * 16)
    doc = {
        "camera": {"live_mode": {"key": "global:0x13bf", "modes": {"0": "Stills"}}},
        "settings": [
            {"key": "global:0x01d1", "id": 0x01d1, "name": "File Format", "row": ["Image Quality Settings", "File Format"],
             "values": [[0, "JPEG"], [1, "HEIF(4:2:0)"]]},
            {"key": "global:0x0285", "id": 0x0285, "name": "Color Space", "row": ["Color Space"], "values": [[0, "sRGB"]]},
        ],
    }
    import runner
    monkeypatch.setattr(G, "definition", lambda: doc)
    monkeypatch.setattr(runner, "definition", lambda: doc)
    monkeypatch.setattr(G, "load_scan", lambda s: ([], {}))
    monkeypatch.setattr(G, "blocker_labels", lambda model: set())
    monkeypatch.setattr(first_open, "seen_record", lambda camera=None: Seen())
    monkeypatch.setattr(G, "eyes_from_config", lambda run: SimpleNamespace(close=lambda: None))
    monkeypatch.setattr(G, "close_screen", lambda cam, link: None)
    monkeypatch.setattr(G, "current_eyes", lambda: "hdmi")
    monkeypatch.setattr(mode_switch, "open_menu", lambda cam: None)
    monkeypatch.setattr(prove_run, "to_shooting", lambda link, hdmi, why: None)
    monkeypatch.setattr(proving.base, "wait_lock", lambda *a, **k: None)

    def fake_set(cam, cycle, model, bpath, opt, mode="Stills"):
        if opt == "HEIF(4:2:0)":
            raise G.NavFailed("Image Quality Settings > File Format: 'HEIF(4:2:0)' not in cell list")
        if opt == "GreyOpt":
            raise prove_run.Failed("option currently greyed")

    monkeypatch.setattr(afreg_run, "set_setup_row", fake_set)
    monkeypatch.setattr(G, "one_row", lambda *a, **k: {"kind": greyrow.LOOK, "path": ["Color Space"], "outcome": greyrow.NOT_GREY})

    @contextlib.contextmanager
    def session(run, eyes, **kw):
        yield SimpleNamespace(cam="cam", link=SimpleNamespace(download=lambda tag: d_start), start=d_start)

    monkeypatch.setattr(G, "prover_session", session)
    monkeypatch.setattr(
        _sys,
        "argv",
        [
            "greyrow_run.py", "--in", "Stills",
            "--sweep", "Image Quality Settings > File Format",
            "--options", "JPEG,HEIF(4:2:0),GreyOpt",
            "--look", "--run", "kit2_nav_fail_sweep", "--row", "Color Space",
        ],
    )
    with contextlib.redirect_stdout(io.StringIO()):
        G.main()
    summary = json.loads((run_dir / "sweep_summary.json").read_text(encoding="utf-8"))
    outcomes = {x["option"]: x["outcome"] for x in summary["rows"]["Color Space"]["looks"]}
    assert outcomes["HEIF(4:2:0)"] == "blocker_nav_failed"
    assert outcomes["GreyOpt"] == "blocker_option_refused"


def test_blocker_settings_in_doc_filters_children_copies_and_prefers_proved():
    doc = {
        "camera": {"live_mode": {"key": "global:0x13bf"}},
        "settings": [
            {"key": "global:0x13bf", "row": ["Shoot Mode"]},
            {"key": "global:0x0053", "row": ["Picture Profile"], "proved": {"values": [0, 1], "evidence_tier": "unverified"}},
            {"key": "global:0x0e14", "row": ["Picture Profile"], "copy_of": "global:0x0053", "proved": {"values": [0, 1]}},
            {"key": "global:0x05af", "row": ["Picture Profile"], "under_option": "PP1", "proved": {"values": [0, 1]}},
            {"key": "global:0x0053_proved", "row": ["Picture Profile"], "proved": {"values": [0, 1]}},
        ],
    }
    found = G._blocker_settings_in_doc(doc, ["Picture Profile"])
    assert [st["key"] for st in found] == ["global:0x0053_proved", "global:0x0053"]

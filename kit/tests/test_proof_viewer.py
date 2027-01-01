"""The proof viewer (kit/tools/proof_viewer.py), offline: --pack, the frames' copies beside the page; no page in a
clone with no runs; --open; the camera's own runs only (runs/<model>_fw<fw>/, camkit.paths); the help text with the
guide frames it was read from, My Menu and the Main page; a proof's pictures in reading order; the other shooting
modes' rows, from made-up runs, made-up menus and made-up text. And --public, the definition viewer: every definition
listed, each camera's data apart, nothing but public files in it, the same bytes without private/ and runs/, and a file
finding its definition as the editor picks it, from a second camera and files made up from the sample in tmp_path.

The last section is decision 28's (docs/decisions/0028): a made-up camera of three menus, whose page must be laid out
as camkit.menu_rows lays the editor's out, in each menu a person switches between, with the camera's own labels, and
where one click on a proved row opens on the one screen that confirms its value, its other pictures folded.

Run: .venv/bin/python -m pytest kit/tests/test_proof_viewer.py -q
A tmp_path runs/ILCE-1M2_fw4.00/ with two tiny PNGs stands in for the real runs, and a tmp clone holds only the
repository's a1 II definition and data/; nothing talks to a camera.
"""
import base64
import collections
import gzip
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import pytest
from PIL import Image

from camkit import camset, datafiles, definitions, menu_rows, paths, placement

import proof_viewer as pv
import viewer_public as vp

A1 = "ILCE-1M2_fw4.00"          # the definition's camera (editor/definitions/ILCE-1M2_fw4.00.json)
IN_CI = os.environ.get("CI") == "true"
needs_node = pytest.mark.skipif(not IN_CI and shutil.which("node") is None, reason="node is not installed")
MAPPER_EVIDENCE_DIR = definitions.EVIDENCE_DIR
# the placement rests on the proofs' rows (proved.menu), evidence in the mapper's private/evidence/ (camkit.definitions)
# and the menu tree they hang on, the mapper's own, private whole (camkit.datafiles)
needs_evidence = pytest.mark.skipif(not definitions.evidence_path(definitions.path(paths.A1II)).exists()
                                    or not datafiles.menu_tree_file(paths.A1II).exists(),
                                    reason="reads the proofs' rows and the menu tree, in private/evidence/ (not here)")


SAMPLE = definitions.path(A1).with_suffix(".DAT")          # its sample, beside it
A = "../kit2_a/shots/0001.png"
B = "../kit2_b/upright/0002.png"


@pytest.fixture
def runs(tmp_path):
    """A camera's run root: runs/ILCE-1M2_fw4.00/ with two runs' frames and its _viewer/."""
    runs = tmp_path / "runs" / A1
    for rel, color in (("kit2_a/shots/0001.png", (255, 0, 0)), ("kit2_b/upright/0002.png", (0, 0, 255))):
        p = runs / rel
        p.parent.mkdir(parents=True)
        Image.new("RGB", (8, 6), color).save(p)
    (runs / "_viewer").mkdir()
    return runs


def page_data():
    """Shaped like main()'s data: two records sharing one evidence list, a record with none, and a menu row whose
    child row has a pass 1 walk."""
    shared = [[A, "option lit"]]
    return {"records": {"global:0x0001": {"ev": [{"frames": shared}]},
                        "global:0x0002": {"ev": [{"frames": shared}, {"frames": [[B, "after OK"]]}]},
                        "global:0x0003": {"ev": []}},
            "menu": [{"tab": "Shooting", "others": [], "groups": [{"name": "G", "rows": [
                {"l": "Row", "walk": [], "kids": [{"l": "Sub", "walk": [[B, "On"]], "kids": []}]}]}]}]}


def links(data) -> list:
    return [shot[0] for shots in pv.frame_lists(data) for shot in shots]


PAGE = Path(pv.__file__).with_name("proof_viewer.html").read_text(encoding="utf-8")          # the template


def page_function(name: str) -> str:
    """A top-level function of the page's script, as the template holds it, for node to run on its own."""
    a = PAGE.index(f"function {name}(")
    return PAGE[a:PAGE.index("\n}\n", a) + 3]


def page_line(name: str) -> str:
    """A top-level `const NAME = ...` line of the page's script."""
    a = PAGE.index(f"const {name} = ")
    return PAGE[a:PAGE.index("\n", a) + 1]


# ---------------------------------------------------------------- the links

def test_linked_frames_reads_the_records_and_the_menu_walks():
    assert pv.linked_frames(page_data()) == {A, B}


def test_proof_viewer_guide_defaults_to_brief():
    assert 'data-hmode="brief" aria-selected="true"' in PAGE
    assert 'data-hmode="detailed" aria-selected="false"' in PAGE
    assert 'return (v === "detailed" || v === "off") ? v : "brief";' in PAGE
    assert '} catch { return "brief"; }' in PAGE
    assert 'class="pv-guide-fold"' in PAGE


def test_relink_mends_a_shared_list_once_and_keeps_the_captions():
    data = page_data()
    assert pv.relink(data, {A: "frames/kit2_a/shots/0001.jpg"}) == 1
    assert links(data) == ["frames/kit2_a/shots/0001.jpg"] * 2 + [B, B]
    assert data["records"]["global:0x0002"]["ev"][0]["frames"] == [["frames/kit2_a/shots/0001.jpg", "option lit"]]
    assert pv.relink(data, {}) == 0


def test_pack_plan_names_jpeg_copies_by_run_and_path(runs):
    viewer = runs / "_viewer"
    plan = pv.pack_plan({A, B}, viewer, runs)
    assert plan == {A: (runs / "kit2_a/shots/0001.png", "frames/kit2_a/shots/0001.jpg"),
                    B: (runs / "kit2_b/upright/0002.png", "frames/kit2_b/upright/0002.jpg")}
    assert pv.pack_plan({A}, viewer, runs, png=True)[A][1] == "frames/kit2_a/shots/0001.png"
    # a page elsewhere links by absolute path; the copy is named the same
    absolute = str(runs / "kit2_a/shots/0001.png")
    assert pv.pack_plan({absolute}, viewer, runs)[absolute][1] == "frames/kit2_a/shots/0001.jpg"
    # a frame already in JPEG keeps its name
    jpg = "../kit2_a/shots/0003.JPG"
    assert pv.pack_plan({jpg}, viewer, runs)[jpg][1] == "frames/kit2_a/shots/0003.JPG"


def test_frames_link_relative_to_the_page_through_a_linked_runs_folder(tmp_path, monkeypatch):
    """runs/ may be a link to another disk: the page's folder is resolved, the run root is not, and the two used to
    compare unequal, so every frame of the camera's own page was linked by absolute path. Links are written with
    forward slashes, as a page's are, on every OS."""
    real = tmp_path / "disk" / A1
    (real / "kit2_a" / "shots").mkdir(parents=True)
    Image.new("RGB", (8, 6)).save(real / "kit2_a" / "shots" / "0001.png")
    (real / "_viewer").mkdir()
    try:
        (tmp_path / "runs").symlink_to(tmp_path / "disk", target_is_directory=True)
    except OSError:
        pytest.skip("no symbolic links here")
    root = tmp_path / "runs" / A1
    monkeypatch.setattr(pv, "RUN_ROOT", root)
    assert pv.frame(root / "kit2_a", "0001.png", (root / "_viewer").resolve()) == A
    assert pv.frame(root / "kit2_a", "0001.png", tmp_path / "elsewhere") == (root / "kit2_a" / "shots" / "0001.png").as_posix()
    assert pv.frame(root / "kit2_a", "gone.png", root / "_viewer") is None


def test_a_torn_line_in_a_runs_log_leaves_the_rest_of_the_page(runs, monkeypatch, capsys):
    """A run stopped mid-write cuts a line of its log short, and a run resumed after it appends past it: the page reads
    every whole record around that line (it used to stop the whole build), and a damaged line before the end is
    counted and said (one left out without a word lowered the evidence unnoticed); a torn last line alone is the stop
    the log ends with, and says nothing."""
    monkeypatch.setattr(pv, "RUN_ROOT", runs)
    monkeypatch.setattr(pv, "DAMAGED", {})
    good = {"path": ["Row"], "label": "On", "row_frame": "0001.png", "changes": [{"key": "global:0x0001", "before": 0, "after": 1}]}
    log = runs / "kit2_a" / "proofs.jsonl"
    log.write_text(json.dumps(good) + "\n" + '{"path": ["Row"], "lab' + json.dumps(good) + "\n"
                   + json.dumps(dict(good, label="Off")) + "\n" + '{"path": ', encoding="utf-8")
    ev = pv.collect([{"key": "global:0x0001"}], runs / "_viewer")
    assert [(e["label"], e["frames"]) for e in ev["global:0x0001"]] == [("On", [[A, "after OK"]]), ("Off", [[A, "after OK"]])]
    err = capsys.readouterr().err
    assert "line 2 is not JSON" in err and "1 damaged line(s)" in err and "and its torn last line" in err
    assert list(pv.DAMAGED.values()) == [1]          # the middle one; the torn end is the stop, said apart
    pv.DAMAGED.clear()
    log.write_text(json.dumps(good) + "\n" + '{"path": ', encoding="utf-8")
    assert len(pv.collect([{"key": "global:0x0001"}], runs / "_viewer")["global:0x0001"]) == 1
    assert capsys.readouterr().err == "" and pv.DAMAGED == {}


def test_no_text_in_the_data_can_end_the_pages_script():
    """A note or a guide read off the screen with "<!--" and "<script" in it put the HTML parser in the script's
    double-escaped state, where the page's own </script> no longer ended the script; </ alone was escaped. Every <, >
    and & is written as a JSON escape, the same text to the script."""
    data = {"records": {"k": {"note": "<!--<script>x</script> & <b>", "n": "a > b"}}}
    text = pv.page_json(data)
    assert not set("<>&") & set(text)
    assert json.loads(text) == data


# ---------------------------------------------------------------- copy, convert, skip, remove

def test_pack_one_converts_then_skips_until_the_source_is_newer(runs, tmp_path):
    src, dst = runs / "kit2_a/shots/0001.png", tmp_path / "frames/kit2_a/shots/0001.jpg"
    assert pv.pack_one(src, dst) == "converted"
    with Image.open(dst) as im:
        assert im.format == "JPEG" and im.size == (8, 6) and im.mode == "RGB"
    assert not list(dst.parent.glob("*.part"))
    assert pv.pack_one(src, dst) == "skipped"
    later = dst.stat().st_mtime + 10
    os.utime(src, (later, later))
    assert pv.pack_one(src, dst) == "converted"


def test_pack_one_copies_a_png_as_it_is(runs, tmp_path):
    src, dst = runs / "kit2_b/upright/0002.png", tmp_path / "frames/kit2_b/upright/0002.png"
    assert pv.pack_one(src, dst) == "copied"
    assert dst.read_bytes() == src.read_bytes()
    assert pv.pack_one(src, dst) == "skipped"


def test_prune_removes_only_unlinked_files_under_frames(tmp_path):
    frames = tmp_path / "_viewer" / "frames"
    keep = frames / "kit2_a/shots/0001.jpg"
    stale = [frames / "kit2_a/shots/0002.jpg", frames / "kit2_gone/shots/0001.jpg", frames / "kit2_a/shots/0003.jpg.part"]
    beside = tmp_path / "_viewer" / "index.html"
    for p in [keep, beside] + stale:
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(b"x")
    assert pv.prune(frames, [keep]) == 3
    assert keep.exists() and beside.exists()
    assert not any(p.exists() for p in stale)
    assert not (frames / "kit2_gone").exists()          # the folder it left empty
    assert pv.prune(frames, [keep]) == 0
    assert pv.prune(tmp_path / "_viewer" / "nothing" / pv.FRAMES, []) == 0          # no frames/ yet
    with pytest.raises(ValueError):
        pv.prune(tmp_path / "_viewer", [])          # never a folder other than frames/


def test_pack_frames_counts_and_keeps_going_past_a_bad_frame(runs, tmp_path):
    bad = runs / "kit2_a/shots/bad.png"
    bad.write_bytes(b"not a picture")
    jobs = {runs / "kit2_a/shots/0001.png": tmp_path / "frames/a.jpg", runs / "kit2_b/upright/0002.png": tmp_path / "frames/b.png",
            bad: tmp_path / "frames/bad.jpg"}
    done, failed = pv.pack_frames(jobs, workers=2, say=lambda _: None)
    assert done == {"converted": 1, "copied": 1}
    assert list(failed) == [bad]
    assert not (tmp_path / "frames/bad.jpg").exists() and not (tmp_path / "frames/bad.jpg.part").exists()


# ---------------------------------------------------------------- the whole pack

def test_pack_links_the_copies_and_a_second_pack_skips_them(runs):
    viewer, said = runs / "_viewer", []
    data = page_data()
    line = pv.pack(data, viewer, runs, workers=2, say=said.append)
    assert "packed 2 frames: 2 converted to JPEG, 0 copied, 0 skipped" in line
    assert "0 removed" in line and line.endswith("is now self-contained: copy or zip the folder")
    assert links(data) == ["frames/kit2_a/shots/0001.jpg"] * 2 + ["frames/kit2_b/upright/0002.jpg"] * 2
    assert all((viewer / p).is_file() for p in links(data))
    assert (runs / "kit2_a/shots/0001.png").exists()          # the sources stay where they are

    again = page_data()
    assert "2 skipped (already there)" in pv.pack(again, viewer, runs, workers=2, say=said.append)
    assert links(again) == links(data)


def test_pack_png_replaces_the_jpegs_and_drops_what_is_no_longer_linked(runs):
    viewer = runs / "_viewer"
    pv.pack(page_data(), viewer, runs, workers=2, say=lambda _: None)
    data = page_data()
    line = pv.pack(data, viewer, runs, png=True, workers=2, say=lambda _: None)
    assert "0 converted to JPEG, 2 copied" in line and "2 removed (no longer linked)" in line
    assert sorted(p.relative_to(viewer).as_posix() for p in viewer.rglob("*.*")) == [
        "frames/kit2_a/shots/0001.png", "frames/kit2_b/upright/0002.png"]
    # a record gone from the page: its frame goes from frames/
    data = page_data()
    data["records"]["global:0x0002"]["ev"] = []
    data["records"]["global:0x0001"]["ev"] = []
    line = pv.pack(data, viewer, runs, png=True, workers=2, say=lambda _: None)
    assert "packed 1 frames" in line and "1 removed" in line
    assert not (viewer / "frames/kit2_a").exists()


def test_pack_leaves_a_frame_it_could_not_copy_linked_into_runs(runs):
    viewer = runs / "_viewer"
    (runs / "kit2_a/shots/0001.png").write_bytes(b"not a picture")
    data, said = page_data(), []
    line = pv.pack(data, viewer, runs, workers=2, say=said.append)
    assert "1 could not be packed" in line and "not self-contained" in line
    assert any("could not pack" in s for s in said)
    assert links(data) == [A, A, "frames/kit2_b/upright/0002.jpg", "frames/kit2_b/upright/0002.jpg"]


# ---------------------------------------------------------------- help text, My Menu and the Main page from the runs

def png(p: Path, color: tuple[int, int, int] = (90, 90, 90)):
    p.parent.mkdir(parents=True, exist_ok=True)
    Image.new("RGB", (8, 6), color).save(p)


def lines(p: Path, rows):
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text("".join(json.dumps(r) + "\n" for r in rows), encoding="utf-8")


def help_run(root: Path, logs: dict, reads=()):
    """A camera's kit2_help with made-up guides: {log name: [lines]}, every frame they name kept, and help_reads'
    verdicts."""
    run = root / pv.HELP_RUN
    for name, rows in logs.items():
        lines(run / name, rows)
        for r in rows:
            for f in r.get("frames") or []:
                png(run / "shots" / f)
    lines(run / "help_reads.jsonl", list(reads))
    return run


GUIDES = {
    "help.jsonl": [{"context": "Stills mode", "breadcrumb": "Tab > Group", "label": "Row One", "title": "Row One",
                    "text": "row one helpz", "frames": ["00001.png"]}],
    "option_help.jsonl": [{"context": "Movie mode", "path": ["Row One"], "index": 0, "label": "On", "title": "On",
                           "text": "Turns it on. This function is currently disabled.", "frames": ["00002.png"]},
                          {"context": "Stills mode", "path": ["Row Two"], "index": -1, "label": None, "title": "Row Two",
                           "text": "Shared words.", "frames": ["00004.png"]},
                          {"context": "Stills mode", "path": ["Row One"], "index": 1, "label": "Off", "title": "Off",
                           "text": "Shared words.", "frames": ["gone.png"]}],
    "field_help.jsonl": [{"context": "Stills mode", "path": ["Row One"], "field": 0, "label": "Minimum", "title": "Minimum",
                          "text": "The least one.", "frames": ["00003.png"]}],
}
READS = [{"frame": "00001.png", "frames": ["00001.png"], "ocr": "Row one helpz.", "vlm": "Row one helps.", "text": "Row one helps.",
          "how": "two vision readers"},
         {"frame": "00002.png", "frames": ["00002.png"], "ocr": "Turns it on.", "vlm": "Turns  it on", "text": "Turns it on.",
          "how": "agreed"}]


@pytest.fixture
def camera_root(tmp_path, monkeypatch):
    root = tmp_path / "runs" / A1
    (root / "_viewer").mkdir(parents=True)
    monkeypatch.setattr(pv, "RUN_ROOT", root)
    return root


def test_guide_reads_take_the_settled_words_and_keep_both_readings_where_they_differ(camera_root):
    """A guide's text is the one help_reads settled on (else the OCR's), a greyed row's closing line cut off, as
    attach_help takes it; both readings come along only where their words differ, and a frame not kept is left out."""
    help_run(camera_root, GUIDES, READS)
    (camera_root / pv.HELP_RUN / "shots" / "gone.png").unlink()
    gs = pv.guide_reads(camera_root / "_viewer")
    assert [g["text"] for g in gs] == ["Row one helps.", "Turns it on.", "Shared words.", "Shared words.", "The least one."]
    row, opt, two, off, field = gs
    assert (row["how"], row["ocr"], row["vlm"]) == ("two vision readers", "Row one helpz.", "Row one helps.")
    assert opt["how"] == "agreed" and "ocr" not in opt and "vlm" not in opt          # the same words, other spacing
    assert two["how"] == "" and "ocr" not in two                                      # no second reader saw it
    assert row["frames"] == [["../kit2_help/shots/00001.png", "the camera's guide · Stills mode · Tab > Group > Row One"]]
    assert opt["where"] == "Row One > On" and opt["ctx"] == "Movie mode" and field["where"] == "Row One > Minimum"
    assert off["frames"] == []
    # no runs, no guides
    pv.RUN_ROOT = None
    assert pv.guide_reads(camera_root / "_viewer") == []


def test_a_text_finds_its_guides_and_the_settings_own_row_first(camera_root):
    help_run(camera_root, GUIDES, READS)
    gs = pv.guide_reads(camera_root / "_viewer")
    assert pv.text_guides("Row one helps.", gs) == [0]
    # a row's guide with its number field's own after it, as attach_help joins them
    assert pv.text_guides("Row one helps. Minimum: The least one.", gs) == [0, 4]
    assert pv.text_guides("Row one helps. Maximum: Not read.", gs) == [] and pv.text_guides("", gs) == []
    # the same words on two rows: the setting's own row (its proof's menu path), the row's guide for its help and the
    # option's for an option's; on no row of its own, every guide with those words
    shared = pv.text_guides("Shared words.", gs)
    assert shared == [2, 3]
    assert pv.on_row(shared, {"proved": {"menu": ["Row Two"]}}, gs) == [2]
    assert pv.on_row(shared, {"proved": {"menu": ["Row One"]}}, gs, "Off") == [3]
    assert pv.on_row(shared, {"proved": {"menu": ["Row One"]}}, gs) == [3]          # no row guide there: the option's
    assert pv.on_row(shared, {"proved": {"menu": ["Elsewhere"]}}, gs) == [2]       # the row guide among all
    assert pv.on_row(shared, {}, gs, "Off") == [3]


def test_a_row_takes_its_own_guide_in_the_menus_mode_first(camera_root):
    logs = {"help.jsonl": [{"context": "Movie mode", "breadcrumb": "Tab > Group", "label": "Do It", "text": "Movie words.",
                            "frames": ["m.png"]},
                           {"context": "Stills mode", "breadcrumb": "Tab > Group", "label": "Do It", "text": "Stills words.",
                            "frames": ["s.png"]},
                           {"context": "Movie mode", "breadcrumb": "Tab > Group", "label": "Only Movie", "text": "Only.",
                            "frames": ["o.png"]}],
            "option_help.jsonl": [{"context": "Stills mode", "path": ["Do It"], "index": 0, "label": "Yes", "text": "An option.",
                                   "frames": ["y.png"]}]}
    help_run(camera_root, logs)
    gs = pv.guide_reads(camera_root / "_viewer")
    rows = pv.row_guides(gs)
    assert [gs[i]["text"] for i in pv.row_help(["Do It"], rows)] == ["Stills words."]
    assert [gs[i]["text"] for i in pv.row_help(["Only  Movie"], rows)] == ["Only."]          # keyed as attach_help keys rows
    assert pv.row_help(["Yes"], rows) == [] and pv.row_help(["Nowhere"], rows) == []         # an option's guide is not a row's


def scan_line(frame, kind, row, page=None):
    return {"frame": frame, "kind": kind, "row": row, "page": page or frame, "signature": "s" + frame}


def test_main_pages_take_page_one_of_each_modes_page_scan(camera_root):
    """Each mode's Main page: the tile frames that follow a menu page in the scan's lap (a second Main page follows
    the first), the mode by the run's name, a page scan naming none the first mode's, the plainest name first."""
    first = scan_line("01.png", "menu", 3, "A")
    stills = [first, scan_line("02.png", "tiles", 0), scan_line("03.png", "tiles", 1), scan_line("04.png", "tiles", 0),
              scan_line("05.png", "menu", 0, "B"), dict(first)]
    movie = [scan_line("11.png", "tiles", 0, "M2"), scan_line("12.png", "tiles", 1), scan_line("13.png", "menu", 2, "X"),
             scan_line("14.png", "tiles", 0), scan_line("15.png", "tiles", 1), scan_line("16.png", "tiles", 2),
             scan_line("11.png", "tiles", 0, "M2")]
    partial = [scan_line("21.png", "tiles", 0), scan_line("22.png", "tiles", 1)]          # no lap: what came before is unknown
    for run, recs in (("kit2_page_scan", stills), ("kit2_page_scan_movie", movie), ("kit2_page_scan_movie_osd", stills),
                      ("kit2_page_scan_sq", partial)):
        lines(camera_root / run / "scan.jsonl", recs)
        for r in recs:
            png(camera_root / run / "shots" / r["frame"])
    got = pv.main_pages(camera_root / "_viewer", ["Stills", "Movie", "S&Q"])
    assert sorted(got) == ["Movie", "Stills"]
    assert got["Stills"]["run"] == "kit2_page_scan"
    assert [f for f, _ in got["Stills"]["frames"]] == ["../kit2_page_scan/shots/02.png", "../kit2_page_scan/shots/03.png"]
    assert got["Movie"]["run"] == "kit2_page_scan_movie"          # before kit2_page_scan_movie_osd
    assert [Path(f).name for f, _ in got["Movie"]["frames"]] == ["14.png", "15.png", "16.png"]
    assert got["Movie"]["frames"][0][1] == "Movie: the camera's Main page (kit2_page_scan_movie), row 1 of tiles lit"
    pv.RUN_ROOT = None
    assert pv.main_pages(camera_root / "_viewer", ["Stills"]) == {}


def test_my_menu_names_codes_and_the_pages_read_back(camera_root):
    doc = {"camera": {"my_menu": {"records": [0x0c8a, 0x0c91], "empty": 2, "max_items": 4, "packed": True},
                      "text": {"my_menu_name": "Fav"}},
           "settings": [{"key": "global:0x0c8a[0]", "values": [[2, "(empty)"], [9, "Thing A"]], "proved": {"run": "kit2_mm"}},
                        {"key": "global:0x0c91[1]", "values": [[9, "Thing A"], [10, "Thing B"]]},
                        {"key": "global:0x0001", "area": "global", "order": 5, "menu_code": 9},
                        {"key": "set:0x0001", "area": "set", "order": 1, "menu_code": 9},
                        {"key": "global:0x0002", "menu_code": 10}]}
    lines(camera_root / "kit2_mm" / "scan.jsonl", [])
    (camera_root / "kit2_mm" / "mymenu_readback.json").write_text(json.dumps(
        {"2": {"frame": "p2.png", "in_order": True, "slots": [[10, "Thing B"]]},
         "1": {"frame": "p1.png", "in_order": True, "slots": [[9, "Thing A"]]}}), encoding="utf-8")
    png(camera_root / "kit2_mm" / "shots" / "p1.png")
    mm = pv.my_menu(doc, camera_root / "_viewer")
    assert mm["title"] == "Fav" and mm["records"] == [0x0c8a, 0x0c91] and mm["empty"] == 2
    assert mm["names"] == [[2, "(empty)"], [9, "Thing A"], [10, "Thing B"]]
    assert mm["opens"] == {"9": ["global:0x0001", "set:0x0001"], "10": ["global:0x0002"]}          # live settings first
    assert [(p["page"], p["frames"]) for p in mm["read"]] == [(1, [["../kit2_mm/shots/p1.png", "kit2_mm · page 1 read back on the camera"]]),
                                                             (2, [])]          # a frame not kept is left out
    pv.RUN_ROOT = None
    assert pv.my_menu(doc, camera_root / "_viewer")["read"] == []
    assert pv.my_menu({"camera": {}, "settings": []}, camera_root) is None


def test_linked_frames_read_the_guides_my_menu_and_the_main_page():
    data = page_data()
    data.update(guides=[{"frames": [["g.png", "guide"]]}], my_menu={"read": [{"frames": [["m.png", "page"]]}]},
                main={"modes": [{"frames": [["t.png", "tiles"]]}, {"frames": []}]})
    assert pv.linked_frames(data) == {A, B, "g.png", "m.png", "t.png"}
    assert pv.relink(data, {"g.png": "frames/g.jpg"}) == 1 and data["guides"][0]["frames"] == [["frames/g.jpg", "guide"]]


def test_my_menu_add_item_frames_fallback_and_packing(camera_root):
    doc = {"camera": {"my_menu": {"records": [0x0c87], "empty": 2, "max_items": 7, "packed": True}},
           "settings": [{"key": "global:0x0c87[0]", "values": [[2, "(empty)"], [9, "Thing A"], [10, "Thing B"]],
                         "proved": {"run": "kit2_mm"}}]}
    lines(camera_root / "kit2_mm" / "proofs.jsonl", [
        {"my_menu": {"page": 1, "slot": 0, "code": 9}, "label": "Thing A", "chosen_frame": "add_a.png", "applied": True},
        {"my_menu": {"page": 1, "slot": 1, "code": 10}, "label": "Thing B", "chosen_frame": "add_b.png", "applied": False},
    ])
    png(camera_root / "kit2_mm" / "shots" / "add_a.png")
    png(camera_root / "kit2_mm" / "shots" / "add_b.png")
    mm = pv.my_menu(doc, camera_root / "_viewer")
    assert mm["read"] == []
    assert list((mm.get("added") or {}).keys()) == ["9"]
    assert mm["added"]["9"]["frames"] == [["../kit2_mm/shots/add_a.png", "kit2_mm · Add Item: Thing A"]]
    data = {"my_menu": mm, "settings": [], "menu": [], "guides": [], "records": {}}
    assert ("1", "2", "My Menu item names with a picture") in pv.extras_rows(data)
    assert "../kit2_mm/shots/add_a.png" in pv.linked_frames(data)
    pv.RUN_ROOT = None
    assert "added" not in pv.my_menu(doc, camera_root / "_viewer")


# ------------------------------------------------- the other shooting modes: their own menus (decision 28, a switcher)
# Both cases below read the shared fixture of a camera of three menus (three_menus_doc, three_menu_page, per_menu,
# menu_sets_of, at the end of this file): decision 28 replaces the one merged list, whose other modes' rows came after
# the Stills rows each marked with its mode for an "In Movie mode" heading, with a row set per camera menu that the
# page switches between as the editor does. Neither asks the page for a mode mark on a row, so neither needs the old
# heading's code (modeWords, linesOf's splice) to be kept.

def test_the_other_modes_rows_are_their_own_menus_rows(three_menu_page):
    """A row two of the camera's menus share is once in each of them and in no third, a group only one menu has is in
    that menu's row set alone, and a row only one mode's menu has is in no other's: each menu's rows are its own, so
    nothing is left to be drawn inline under a heading naming another mode."""
    sets = per_menu(page_data_of(three_menu_page))
    assert sets is not None, "one row set per camera menu, not one merged set with the other modes' rows inline"
    listed = {n: [k for x, _ in pv.menu_nodes(tabs) for k in x.get("recs") or []] for n, tabs in sets.items()}
    assert listed["Movie"].count("global:0x0003") == listed["S&Q"].count("global:0x0003") == 1, \
        "a row two menus share is once in each"
    assert "global:0x0003" not in listed["Still"], "a row only Movie's and S&Q's menus have"
    assert "global:0x0004" not in listed["Still"] + listed["Movie"], "a row only S&Q's menu has"
    groups = {n: [g["name"] for t in tabs for g in t["groups"]] for n, tabs in sets.items()}
    assert "S&Q Set" in groups["S&Q"] and "S&Q Set" not in groups["Still"] + groups["Movie"], \
        "a group one menu has alone is in its row set alone"


@needs_evidence
def test_the_a1s_movie_rows_hold_what_its_definition_places_there(tmp_path, monkeypatch):
    """Every setting the a1 II's definition places on a Movie (or S&Q) row is in that menu's own row set of the page,
    and in no other's: each of the camera's menus holds the rows the definition places in it (menu_rows.menus_of, the
    editor's own rule), read per menu instead of from a mode marked on a row of one merged list."""
    monkeypatch.setattr(pv, "RUN_ROOT", None)          # the definition with the mapper's evidence, no runs' frames
    d = definitions.load(A1)
    menus = menu_rows.menu_list(d)
    assert menus, "the a1 II's definition lists the camera's menus"
    sets = menu_sets_of(pv.menu(d, pv.records(d, {}), tmp_path), menus)
    by = {s["key"]: s for s in d["settings"]}
    moded = {k: s["row_mode"] for k, s in by.items() if s.get("row_mode")}
    assert moded, "the definition places rows of its own modes"
    for m in menus:
        held = {k for x, _ in pv.menu_nodes(sets[m["name"]])
                for k in (x.get("recs") or []) + [k for s in x.get("subs") or [] for k in s.get("keys") or []]}
        assert {k: v for k, v in moded.items() if k in held} == \
            {k: v for k, v in moded.items() if m["name"] in menu_rows.menus_of(d, by[k])}, \
            f"{m['name']}: not the mode's own rows the definition places in that menu"


# ---------------------------------------------------------------- the command line

TOOL = Path(pv.__file__)


def run(*args):
    return subprocess.run([sys.executable, str(TOOL), *args], capture_output=True, text=True, timeout=60)


def test_help_names_pack():
    r = run("--help")
    assert r.returncode == 0 and "--pack" in r.stdout and "--png" in r.stdout


@pytest.mark.parametrize("args", [["--png"], ["--pack", "--out", "elsewhere/index.html"]])
def test_refused_before_anything_is_read(args, tmp_path):
    r = run(*[str(tmp_path / a) if a.endswith(".html") else a for a in args])
    assert r.returncode == 2
    assert not any(tmp_path.iterdir())


# ---------------------------------------------------------------- no page in a clone with no runs, and --open

def page_data_of(page: Path) -> dict:
    """The DATA a built page carries (what the build put in place of the template's /*DATA*/null)."""
    html = page.read_text(encoding="utf-8")
    at = html.index("const BUILT = ") + len("const BUILT = ")
    return json.JSONDecoder().raw_decode(html[at:])[0]


@pytest.fixture
def clone(tmp_path, monkeypatch):
    """A clone that has mapped nothing: the repository's a1 II definition and data/ copied, no runs/, nothing
    private, no camera named."""
    shutil.copy(definitions.path(A1), tmp_path / "schema.json")
    shutil.copytree(definitions.DATA, tmp_path / "data")
    monkeypatch.setattr(pv, "SCHEMA", tmp_path / "schema.json")
    monkeypatch.setattr(pv, "RUN_ROOT", None)
    monkeypatch.setenv("CAMSET_RUNS", str(tmp_path / "runs"))
    monkeypatch.setenv("CAMSET_EVIDENCE_DIR", str(tmp_path / "private" / "evidence"))
    monkeypatch.delenv("CAMSET_CAMERA", raising=False)
    monkeypatch.setattr(definitions, "EVIDENCE_DIR", tmp_path / "private" / "evidence")
    monkeypatch.setattr(sys.modules["camkit"], "CONFIG", tmp_path / "private" / "config.json")
    monkeypatch.setattr(pv.help_files, "OWN", tmp_path / "data")
    monkeypatch.setattr(pv.help_files, "PRIVATE", tmp_path / "private" / "help")
    monkeypatch.setattr(pv.webbrowser, "open", lambda url: pytest.fail("opened without --open"))
    return tmp_path


def build(monkeypatch, capsys, *args) -> list:
    monkeypatch.setattr(sys, "argv", ["proof_viewer.py", *args])
    pv.main()
    return capsys.readouterr().out.splitlines()


def refused(monkeypatch, capsys, *args) -> str:
    """What a refused build says (stderr), checked to be a refusal: exit status NO_RUNS, nothing on stdout."""
    monkeypatch.setattr(sys, "argv", ["proof_viewer.py", *args])
    with pytest.raises(SystemExit) as e:
        pv.main()
    out = capsys.readouterr()
    assert e.value.code == pv.NO_RUNS and out.out == ""
    return out.err.strip()


# the last words of every refused build: the page that needs no runs (kit/setup.py's line for a refused page says so)
PUBLIC_WORDS = ("The definition viewer needs no runs: it shows a settings file's values by name, in a browser; "
                "kit/tools/proof_viewer.py --public --out site/viewer builds it here, and "
                "https://camset-dev.github.io/camset/viewer/ has it online.")


def test_a_clone_with_no_runs_gets_no_page(clone, monkeypatch, capsys):
    """The owner's rule (2026-11-06): no proof viewer where the kit has never run on a camera. The build says why,
    what would make it available, and that the definition viewer needs no runs (how to build it, and where it is
    online, the docs site's viewer/), and writes nothing, --values, --pack and --open alike."""
    public = PUBLIC_WORDS
    site = next(ln.split(": ", 1)[1] for ln in (ROOT / "mkdocs.yml").read_text(encoding="utf-8").splitlines() if ln.startswith("site_url: "))
    assert f"{site.rstrip('/')}/viewer/" == pv.PUBLIC_URL, "the docs site's viewer"
    said = refused(monkeypatch, capsys)
    assert said == (f"No proof viewer for {A1}: no camera's runs are on this computer (no camera is named). The page "
                    "shows the camera's own screens from the kit's runs, so it is only for whoever ran the kit on their "
                    "camera; a submission carries the camera's definition, never its runs. To have it, map your camera "
                    "with the kit (docs/QUICKSTART.md), then run this again. A camera file's settings open in the editor "
                    f"without it. {public}")
    for args in (["--values", str(SAMPLE)], ["--pack"], ["--open"]):
        assert refused(monkeypatch, capsys, *args) == said
    assert not (clone / "runs").exists() and paths.mapped() == []
    # the camera named, its folder made, but the kit has not run on it: no page either
    monkeypatch.setenv("CAMSET_CAMERA", A1)
    (clone / "runs" / A1 / "_cache").mkdir(parents=True)
    said = refused(monkeypatch, capsys).replace((clone / "runs").as_posix(), "runs")
    assert said.startswith(f"No proof viewer for {A1}: runs/{A1}/ holds no runs of the kit yet. The page shows ")
    assert said.endswith(f"Run the kit on the camera (docs/QUICKSTART.md), then run this again. {public}")
    assert not (clone / "runs" / A1 / "_viewer").exists()


def test_a_camera_without_help_runs_gets_the_projects_own_help(clone, monkeypatch, capsys):
    """The camera's runs here but no help runs and no private help: the project's own help (its help file, else the
    definition's), said to be the project's, with no guide link and no readings mark; no row's own guide, no frame of
    My Menu or Main."""
    mapped_camera(clone / "runs" / A1, a_key(clone))
    monkeypatch.setenv("CAMSET_CAMERA", A1)
    out = build(monkeypatch, capsys)
    page = (clone / "runs" / A1 / "_viewer" / "index.html").resolve()      # the definition's camera's folder
    assert out[-1] == str(page) and f"<title>Proof Viewer: {A1}</title>" in page.read_text(encoding="utf-8")
    data = page_data_of(page)
    assert len(data["records"]) > 1000 and data["menu"] and data["damaged"] == 0          # no damaged log line
    assert "/*DATA*/" not in page.read_text(encoding="utf-8")
    doc = json.loads((clone / "schema.json").read_text(encoding="utf-8"))
    own = pv.help_files.read(pv.help_files.own_path(doc), doc)
    have = {s["key"] for s in doc["settings"] if (own.get(s["key"]) or {}).get("help") or s.get("help")}
    helps = [r for r in data["records"].values() if r["help"]]
    assert {r["k"] for r in helps} == have and all(r["hs"] == "own" and r["hg"] == [] for r in helps)
    assert data["help_source"] == ({"own": len(have)} if have else {})
    opts = [o for r in data["records"].values() for o in r.get("oh") or []]
    assert all(o[3] == "own" and o[2] == [] for o in opts)
    assert len(opts) == len({(s["key"], v) for s in doc["settings"] for v, t in
                             (own.get(s["key"]) or {}).get("option_help") or s.get("option_help") or [] if t})
    assert data["guides"] == []
    assert not any(x.get("help") for x, _ in pv.menu_nodes(data["menu"]))
    assert data["my_menu"]["read"] == [] and len(data["my_menu"]["names"]) > 100
    assert [m["name"] for m in data["main"]["modes"]] == ["Stills", "Movie", "S&Q", "Time-lapse"] and not any(m["frames"] for m in data["main"]["modes"])


def test_the_cameras_page_shows_a_given_file_and_opens(clone, monkeypatch, capsys):
    opened = []
    monkeypatch.setattr(pv.webbrowser, "open", lambda url: opened.append(url) or True)
    mapped_camera(clone / "runs" / A1, a_key(clone))
    monkeypatch.setenv("CAMSET_CAMERA", A1)
    out = build(monkeypatch, capsys, "--values", str(SAMPLE), "--open")
    page = (clone / "runs" / A1 / "_viewer" / "index.html").resolve()
    assert opened == [page.as_uri()] and out[-1] == str(page)
    table = "\n".join(out)
    assert f"Values: {paths.shown(SAMPLE)}" in table
    assert "Count" in table and "Total" in table and "Description" in table
    data = page_data_of(page)
    assert data["file"]["name"] == SAMPLE.name and data["values"].endswith(SAMPLE.name)
    assert data["format"] == definitions.load(A1)["camera"]["file"]          # the block the page reads it through
    assert any(r["cur"] is not None for r in data["records"].values())


# ---------------------------------------------------------------- one camera's runs: runs/<model>_fw<fw>/

def mapped_camera(root, key: str):
    """A camera's runs with one proof (a frame and the record it changed) and a session start file."""
    run = root / "kit2_pass2"
    (run / "shots").mkdir(parents=True)
    (run / "dat").mkdir()
    Image.new("RGB", (8, 6), (0, 255, 0)).save(run / "shots" / "00001_chosen.png")
    shutil.copy(SAMPLE, run / "dat" / "reference_session_start.DAT")
    (run / "proofs.jsonl").write_text(json.dumps({"path": ["Some Row"], "label": "On", "chosen_frame": "00001_chosen.png",
                                                  "changes": [{"key": key, "before": 0, "after": 1}]}) + "\n",
                                      encoding="utf-8")


def a_key(clone) -> str:
    doc = json.loads((clone / "schema.json").read_text(encoding="utf-8"))
    return next(s["key"] for s in doc["settings"] if s["key"].startswith("global:") and "@" not in s["key"]
                and "[" not in s["key"])


def test_the_page_shows_the_active_cameras_frames(clone, monkeypatch, capsys):
    key = a_key(clone)
    mapped_camera(clone / "runs" / A1, key)
    monkeypatch.setenv("CAMSET_CAMERA", A1)
    out = build(monkeypatch, capsys)
    page = (clone / "runs" / A1 / "_viewer" / "index.html").resolve()
    table = "\n".join(out)
    assert out[-1] == str(page) and "Records with pictures" in table and "Source:" in table and f"runs/{A1}/" in table
    data = page_data_of(page)
    assert data["camera"] == A1 and data["pictures"] >= 1
    assert data["values"] == "kit2_pass2/reference_session_start.DAT"
    assert ["../kit2_pass2/shots/00001_chosen.png", "option lit"] in data["records"][key]["ev"][0]["frames"]


def test_a_proofs_pictures_come_after_ok_first(runs):
    """The owner's case (2026-11-06: HEIF(4:2:0) chosen, a picture "with JPEG selected"): a proof's frames come in the
    order a person reads them, the screen after OK (the value set) first, then the option lit before OK, where the
    round dot still marks the value before."""
    run = runs / "kit2_a"
    Image.new("RGB", (8, 6), (0, 0, 0)).save(run / "shots" / "0002_menu.png")
    (run / "proofs.jsonl").write_text(json.dumps({"path": ["JPEG/HEIF Switch"], "label": "HEIF(4:2:0)", "chosen_frame": "0001.png",
                                                  "row_frame": "0002_menu.png", "changes": [{"key": "global:0x01d8", "before": 0, "after": 1}]}) + "\n",
                                      encoding="utf-8")
    ev = collections.defaultdict(list)
    old, pv.RUN_ROOT = pv.RUN_ROOT, runs
    try:
        pv.from_proofs(run, pv.Keys([{"key": "global:0x01d8"}]), runs / "_viewer", ev)
    finally:
        pv.RUN_ROOT = old
    assert ev["global:0x01d8"][0]["frames"] == [["../kit2_a/shots/0002_menu.png", "after OK"], ["../kit2_a/shots/0001.png", "option lit"]]


def test_a_table_proof_shows_the_options_its_list_showed(runs):
    """A table cell's proof keeps the options its list showed (options_seen), since the camera can offer options the
    walk never saw (RAW & JPEG with one slot, 2026-11-08): the evidence carries them as "seen", and the pictures keep
    their two steps' own captions, which the page reads word for word."""
    run = runs / "kit2_a"
    (run / "proofs.jsonl").write_text(json.dumps({"path": ["Image Quality Settings"], "kind": "table", "label": "RAW",
                                                  "chosen_frame": "0001.png", "options_seen": ["ORAW", "RAW & JPEG", "JPEG"],
                                                  "changes": [{"key": "global:0x01d8", "before": 3, "after": 0}]}) + "\n",
                                      encoding="utf-8")
    ev = collections.defaultdict(list)
    old, pv.RUN_ROOT = pv.RUN_ROOT, runs
    try:
        pv.from_proofs(run, pv.Keys([{"key": "global:0x01d8"}]), runs / "_viewer", ev)
    finally:
        pv.RUN_ROOT = old
    e = ev["global:0x01d8"][0]
    assert e["frames"] == [["../kit2_a/shots/0001.png", "option lit"]] and e["seen"] == ["ORAW", "RAW & JPEG", "JPEG"]


SEEN = """
const caps = proofShots([["a.png", "option lit"], ["b.png", "after OK"]], "RAW").map((x) => x[2]);
console.log(JSON.stringify({ caps, lost: proofLost([["b.png", "after OK"], ["a.png", "option lit"]]),
  lostOne: proofLost([["b.png", "after OK"]]), seen: listSeen({ seen: ["ORAW", "RAW & JPEG", "JPEG"] }), none: listSeen({}) }));
"""


@needs_node
def test_the_page_keeps_a_proofs_captions_and_writes_the_list_it_showed():
    """The page's own functions on a table proof with the list's options: both pictures keep their "1 of 2 · after OK"
    and "2 of 2 · before OK" captions, none is counted missing, and the options are a line of their own."""
    r = subprocess.run(["node", "-e", "".join(page_function(n) for n in ("proofShots", "proofLost", "listSeen")) + SEEN],
                       capture_output=True, text=True, timeout=60)
    assert r.returncode == 0, r.stderr
    got = json.loads(r.stdout)
    assert got["caps"][0].startswith("1 of 2 · after OK: RAW is set") and got["caps"][1].startswith("2 of 2 · before OK")
    assert got["lost"] == [] and got["lostOne"] == ["before OK"]
    assert got["seen"] == "The list showed: ORAW · RAW & JPEG · JPEG" and got["none"] == ""


@pytest.mark.skipif(not definitions.evidence_path(definitions.path(A1)).exists() or not datafiles.menu_tree_file(A1).exists(),
                    reason="My Menu's read-back is found by its proof's run and a row never opened in the menu tree, "
                           "both in private/evidence/ (not here)")
def test_the_page_carries_help_my_menu_and_main_with_their_frames(clone, monkeypatch, capsys):
    """With the camera's runs (and the definition whole, its evidence with it, as the viewer reads it on the mapper's
    computer): a setting's help (the private file's, made up here) links the guide it was read from,
    an option's too, a row no setting belongs to gets its own guide, My Menu's read-back and each mode's Main page
    their frames; --pack carries every one of them."""
    monkeypatch.setattr(definitions, "EVIDENCE_DIR", MAPPER_EVIDENCE_DIR)
    monkeypatch.setenv("CAMSET_EVIDENCE_DIR", str(MAPPER_EVIDENCE_DIR))
    (clone / "schema.json").write_text(json.dumps(definitions.load(A1)), encoding="utf-8")
    doc = json.loads((clone / "schema.json").read_text(encoding="utf-8"))
    for x in doc["settings"]:          # the definition's own words out: the made-up help files below are the only help
        x.pop("help", None), x.pop("option_help", None)
    (clone / "schema.json").write_text(json.dumps(doc), encoding="utf-8")
    key = a_key(clone)
    s = next(x for x in doc["settings"] if x["key"] == key)
    v = (s.get("values") or [[0, "Zero"]])[0][0]
    key2 = next(x["key"] for x in doc["settings"] if x["key"].startswith("global:") and x["key"] != key and "@" not in x["key"]
                and "[" not in x["key"] and x.get("values"))
    root = clone / "runs" / A1
    mapped_camera(root, key)
    tree = datafiles.load_menu_tree(A1)          # the mapper's own, private whole: a row the walk never opened
    held = {placement.norm(x) for x in (y for s in doc["settings"] for y in s.get("row") or [])}
    # ... and no setting is placed on (My Menu's Add Item holds the item places since the menus of 2026-11-20)
    bare = next(r["label"] for t in tree["tabs"] for p in t["pages"] for r in p["rows"]
                if r.get("state") == "never" and placement.norm(r["label"]) not in held)
    help_run(root, {"help.jsonl": [{"context": "Stills mode", "label": bare, "text": "A made-up action guide.", "frames": ["a.png"]}],
                    "option_help.jsonl": [{"context": "Stills mode", "path": ["Some Row"], "index": -1, "label": None,
                                           "text": "Made-up setting help.", "frames": ["r.png"]},
                                          {"context": "Stills mode", "path": ["Some Row"], "index": 0, "label": "x",
                                           "text": "Made-up option help.", "frames": ["o.png"]}]},
             [{"frame": "r.png", "ocr": "Made-up setting halp.", "vlm": "Made-up setting help.", "text": "Made-up setting help.",
               "how": "two vision readers"}])
    private = clone / "private" / "help"
    private.mkdir(parents=True)
    (private / f"help_{A1}.json").write_text(json.dumps(
        {"model": "ILCE-1M2", "firmware": "4.00", "source": "made up",
         "settings": {key: {"help": "Made-up setting help.", "option_help": [[v, "Made-up option help."]]},
                      key2: {"option_help": [[0, "A camera option no guide shows."]]}}}), encoding="utf-8")
    (clone / "data" / A1 / f"help_{A1}.json").write_text(json.dumps(
        {"model": "ILCE-1M2", "firmware": "4.00", "source": "made up",
         "settings": {key: {"help": "Own words one.", "option_help": [[v, "Own option one."], [v + 1, "Own option two."]]},
                      key2: {"help": "Own words two."}}}), encoding="utf-8")
    lines(root / "kit2_page_scan" / "scan.jsonl", [scan_line("m.png", "menu", 0, "A"), scan_line("t.png", "tiles", 0),
                                                    scan_line("m.png", "menu", 0, "A")])
    png(root / "kit2_page_scan" / "shots" / "t.png")
    first = doc["camera"]["my_menu"]["records"][0]
    code, name = next((c, n) for c, n in next(x for x in doc["settings"] if x["key"] == f"global:0x{first:04x}[0]")["values"] if c != 2)
    run = (root / "kit2_mymenu_scan")
    run.mkdir()
    (run / "mymenu_readback.json").write_text(json.dumps({"1": {"frame": "p.png", "in_order": True, "slots": [[code, name]]}}),
                                               encoding="utf-8")
    png(run / "shots" / "p.png")
    monkeypatch.setenv("CAMSET_CAMERA", A1)
    out = build(monkeypatch, capsys)
    # only the camera's texts are offered a guide, and only they count as linked or not
    table = "\n".join(out)
    assert re.search(r"\b2\s*\|\s*[\d,]+\s*\|\s*Settings with help \(1 camera guide, 1 project\)", table), table
    assert re.search(r"\b3\s*\|\s*-\s*\|\s*Option help texts \(2 camera guide, 1 project\)", table), table
    assert re.search(r"\b2\s*\|\s*3\s*\|\s*Camera guide texts linked to a guide frame", table), table
    assert re.search(r"\b1\s*\|\s*3\s*\|\s*Camera guide texts with differing OCR/VLM readings", table), table
    assert re.search(r"\b1\s*\|\s*[\d,]+\s*\|\s*Setting-less rows with guide", table), table
    assert "My Menu item names with a picture" in table and re.search(r"\b1\s*\|\s*4\s*\|\s*Main page modes with a frame", table), table
    data = page_data_of(Path(out[-1]))
    r, gs = data["records"][key], data["guides"]
    assert r["help"] == "Made-up setting help." and r["hs"] == "camera"
    assert [gs[i]["frames"][0][0] for i in r["hg"]] == ["../kit2_help/shots/r.png"]
    assert gs[r["hg"][0]]["ocr"] == "Made-up setting halp." and gs[r["hg"][0]]["vlm"] == "Made-up setting help."
    assert r["oh"] == [[v, "Made-up option help.", [r["oh"][0][2][0]], "camera"], [v + 1, "Own option two.", [], "own"]]
    assert gs[r["oh"][0][2][0]]["frames"][0][0].endswith("/o.png")
    r2 = data["records"][key2]          # the project's words for the setting, the camera's for an option: each says whose
    assert (r2["help"], r2["hs"], r2["hg"], r2["oh"]) == ("Own words two.", "own", [], [[0, "A camera option no guide shows.", [], "camera"]])
    rows = [x for x, _ in pv.menu_nodes(data["menu"]) if x.get("help")]
    assert [(x["l"], x["help"], x["hs"]) for x in rows] == [(bare, "A made-up action guide.", "camera")]
    assert data["help_source"] == {"camera": 2, "own": 1}          # the row's guide and key's help; key2's help
    assert data["my_menu"]["read"][0]["frames"] == [["../kit2_mymenu_scan/shots/p.png", "kit2_mymenu_scan · page 1 read back on the camera"]]
    assert [m["frames"] for m in data["main"]["modes"]][1:] == [[], [], []] and data["main"]["modes"][0]["run"] == "kit2_page_scan"
    # packed, every one of those frames is copied beside the page and linked there
    n = len(pv.linked_frames(data))
    out = build(monkeypatch, capsys, "--pack")
    data = page_data_of(Path(out[-1]))
    assert out[-2].startswith(f"packed {n} frames") and n == 6          # the proof's, three guides', My Menu's, Main's
    assert all(f.startswith("frames/") for f in pv.linked_frames(data))
    assert (root / "_viewer" / "frames" / "kit2_help" / "shots" / "a.jpg").is_file()


def test_another_cameras_page_gets_none_of_the_a1s_help(clone, monkeypatch, capsys):
    """The owner's rule ("a new user with a different camera shouldn't get the a1 II help"): the page of a made-up
    second camera's definition (the a1 II's settings under another model, their help taken out) shows none of the a1
    II's help: not the a1 II's files, which are not named for it, nor copies of them renamed for it, the camera's text
    and the project's own, refused for the model they carry inside and said so; nor a file of another firmware."""
    other = "ILCE-7M5_fw4.00"
    doc = json.loads((clone / "schema.json").read_text(encoding="utf-8"))
    doc["model"] = doc["layouts"][0]["model"] = "ILCE-7M5"
    doc["camera"].pop("model", None)
    for x in doc["settings"]:
        x.pop("help", None), x.pop("option_help", None)
    (clone / "schema.json").write_text(json.dumps(doc), encoding="utf-8")
    camera = {"model": "ILCE-1M2", "firmware": "4.00", "source": "made up",
              "settings": {s["key"]: {"help": "The a1 II's guide.", "option_help": [[0, "An a1 II option."]]} for s in doc["settings"]}}
    private = clone / "private" / "help"
    private.mkdir(parents=True)
    (private / f"help_{A1}.json").write_text(json.dumps(camera), encoding="utf-8")
    (private / f"help_{other}.json").write_text(json.dumps(camera), encoding="utf-8")          # renamed for the other
    (clone / "data" / other).mkdir()
    shutil.copy(clone / "data" / A1 / f"help_{A1}.json", clone / "data" / other / f"help_{other}.json")
    mapped_camera(clone / "runs" / other, a_key(clone))          # the page is the camera's whose runs are here
    monkeypatch.setenv("CAMSET_CAMERA", other)

    def no_help(out):
        data = page_data_of(Path(out[-1]))
        assert data["camera"] == other or Path(out[-1]).parent.parent.name == other
        assert not any(r["help"] or r.get("oh") for r in data["records"].values())
        assert data["help_source"] == {}
    out = build(monkeypatch, capsys)
    for p in (private / f"help_{other}.json", clone / "data" / other / f"help_{other}.json"):
        assert f"help: {p.as_posix()} is not used: it is for the ILCE-1M2 firmware 4.00, not the ILCE-7M5 firmware 4.00" in out
    no_help(out)
    # the camera's text for this model, but another firmware: refused too
    (private / f"help_{other}.json").write_text(json.dumps(dict(camera, model="ILCE-7M5", firmware="3.00")), encoding="utf-8")
    out = build(monkeypatch, capsys)
    assert (f"help: {(private / f'help_{other}.json').as_posix()} is not used: it is for the ILCE-7M5 firmware 3.00, "
            "not the ILCE-7M5 firmware 4.00") in out
    no_help(out)


def test_another_cameras_runs_are_never_read(clone, monkeypatch, capsys):
    """The kit works on a second camera: there is no page of the a1 II's definition (its runs are not that camera's),
    it says what would make one, and that the definition viewer needs no runs, as every refusal does (kit/setup.py's
    line for any refused page says so), and nothing is written into either camera's folder."""
    key = a_key(clone)
    mapped_camera(clone / "runs" / A1, key)
    mapped_camera(clone / "runs" / "ILCE-7M5_fw1.00", key)
    monkeypatch.setenv("CAMSET_CAMERA", "ILCE-7M5_fw1.00")
    assert refused(monkeypatch, capsys) == (
        f"No proof viewer for {A1}: the kit works on ILCE-7M5_fw1.00 (CAMSET_CAMERA), and another camera's runs are "
        "never shown on this definition (docs/decisions/0019). ILCE-7M5_fw1.00 has no definition yet: "
        f"kit/definition_update.py --write writes it from its runs, and its own page can then be built. {PUBLIC_WORDS}")
    assert not (clone / "runs" / "ILCE-7M5_fw1.00" / "_viewer").exists() and not (clone / "runs" / A1 / "_viewer").exists()
    # the camera the kit works on has a definition of its own: that page's command, and the definition viewer's words
    monkeypatch.setattr(definitions, "path", lambda key, real=definitions.path: real(A1) if key == "ILCE-7M5_fw1.00" else real(key))
    said = refused(monkeypatch, capsys)
    assert "For ILCE-7M5_fw1.00's own page: kit/tools/proof_viewer.py --definition ILCE-7M5_fw1.00." in said and said.endswith(PUBLIC_WORDS)
    # so kit/setup.py's line for a refused page (exit status 3) is true whichever refusal it was
    assert "the definition viewer needs no runs" in (ROOT / "kit" / "setup.py").read_text(encoding="utf-8").split("def step_viewer(")[1].split("\ndef ")[0]


def test_the_page_is_the_active_cameras_definition(clone, monkeypatch, capsys):
    """With no definition given, the page is the active camera's definition when it has one, else the reference
    (the a1 II's); --definition names one, and an unknown one stops with what is missing."""
    monkeypatch.setattr(pv, "SCHEMA", None)
    assert pv.pick_definition() == definitions.path(definitions.REFERENCE)       # no camera named
    monkeypatch.setenv("CAMSET_CAMERA", "ILCE-7M5_fw1.00")
    assert pv.pick_definition() == definitions.path(definitions.REFERENCE)       # a camera with none of its own
    monkeypatch.setenv("CAMSET_CAMERA", A1)
    assert pv.pick_definition() == definitions.path(A1)
    assert pv.pick_definition(A1) == definitions.path(A1)
    with pytest.raises(SystemExit, match="no definition of ILCE-7M5_fw1.00"):
        pv.pick_definition("ILCE-7M5_fw1.00")


def test_the_page_reads_the_file_through_the_block_it_carries():
    """The page carries no reader of its own: no Kaitai runtime, no offsets of the a1 II's; its file layout view reads
    the download through DATA.format, the definition's container block (docs/decisions/0020)."""
    assert "KaitaiStream" not in PAGE and "SonyCamset" not in PAGE and "/*KAITAI*/" not in PAGE
    script = PAGE[PAGE.index("// ---- the file layout view"):]
    code = "\n".join(ln for ln in script.splitlines() if not ln.strip().startswith("//"))
    for constant in ("0x3c", "0x39", "0x36", "0x02cf", "f.size - 4", "SONY1"):
        assert constant not in code, constant
    assert "const FMT = DATA.format" in PAGE


PAGE_PARTS = """
const R = { "k:a": { vals: [[1, "One"]] }, "k:b": { vals: [], rg: true, u: "mm" }, "k:c": { vals: [] }, "k:n": { vals: [] }, "k:d": { vals: [] },
  "set:0x0180@290": { vals: [], size: 2 }, "set:0x0180@292": { vals: [] } };
const file = { 0: { "k:a": 1, "k:b": 35, "k:c": 7 }, 1: { "k:a": 1, "k:n": 1, "k:d": 250 }, 2: { "k:n": 4, "k:d": 1 }, 3: { "k:n": 4, "k:d": 0 } };
const valueIn = (f, sec, k) => (R[k] && f[sec] ? f[sec][k] : undefined);
const frac = { kind: "fraction", numerator_key: "k:n", denominator_key: "k:d", live_text: "set on the camera" };
const lom = { kind: "live_or_memory", keys: ["k:a"], memory_keys: ["k:gone"] };
const DATA = { guides: [{ frames: [["a.png", "A"]], how: "agreed" }, { frames: [["b.png", "B"], ["c.png", "C"]], how: "two vision readers", ocr: "x", vlm: "y" }] };
const keysFor = () => ["set:0x0180@290"], elemKey = (r, i) => `element ${i}`, rec = { off: 100, end: 708, size: 300, count: 2, sec: 1, id: 0x180 };
const parts = (ids) => { const p = helpParts(ids); return [p.seq.map((s) => s.src), p.differ.length]; };
// a help block drawn as a plain tree: what it offers besides its text (a guide link, a readings fold) and its hover
const el = (tag, attrs = {}, ...kids) => ({ tag, attrs, kids: kids.flat().filter((k) => k !== null && k !== undefined && k !== false) });
const offers = (b) => [b.attrs.title, ...b.kids.filter((k) => typeof k === "object").map((k) => k.tag)];
const source = (s) => { DATA.help_source = s; return helpSource(); };
const READ_HOW = {};          // the readings' verdicts in words (not checked here)
console.log(JSON.stringify({
  keys: tileText({ kind: "keys", keys: ["k:a", "k:b", "k:c", "k:gone"] }, file, 0), none: tileText({ kind: "keys", keys: ["k:gone"] }, file, 0),
  missing: tileText({ kind: "keys", keys: ["k:a"] }, file, 2), frac_live: tileText(frac, file, 0), frac: tileText(frac, file, 1),
  whole: tileText(frac, file, 2), zero: tileText(frac, file, 3), lom_live: tileText(lom, file, 0), lom_mem: tileText(lom, file, 1),
  nofile: tileText(lom, null, 0), keys_for: [tileKeys(lom, 0), tileKeys(lom, 1), tileKeys(frac, 0), tileKeys(frac, 2)],
  help: [parts([0, 1]), parts([]), parts(undefined), parts([5])],
  at: [keyAt(rec, 108 + 291), keyAt(rec, 108 + 292), keyAt(rec, 108 + 5), keyAt(rec, 108 + 305), keyAt(rec, 102), keyAt(rec, 708)],
  camera: offers(helpBlock("Words.", [0, 1], "camera")), own: offers(helpBlock("Words.", [0, 1], "own")), blank: helpBlock("", [0], "camera"),
  tips: [helpTip("Words.", "own"), helpTip("Words.", "camera"), helpTip("Words.", undefined)],
  sources: [source({ camera: 3, own: 2 }), source({ own: 2 }), source({ camera: 1 }), source({})],
}));
"""


@needs_node
def test_the_main_tiles_the_help_frames_and_the_setting_at_the_cursor():
    """The page's own functions on made-up records: a Main tile's value as the editor's tile_text gives it (its
    settings' values joined, a number with its unit, a fraction n/d or n" from a memory set, the definition's words
    where the section holds none), the guide frames and differing readings of a help text (the camera's words only),
    whose words each text is, and the setting whose bytes hold the file layout's cursor (a 16-bit field's, else its
    element's, none in a record's header)."""
    code = ("".join(page_function(n) for n in ("own", "tileKeys", "describeV", "pvLabelFromPairs", "pvShortOrDescribe", "shootModeTileBadge", "memorySlotCode", "activeMainTileInfo", "tileText", "helpParts", "keyAt", "helpBlock", "helpSource"))
            + page_line("HELP_FROM") + page_line("helpTip") + PAGE_PARTS)
    r = subprocess.run(["node", "-e", code], capture_output=True, text=True, timeout=60)
    assert r.returncode == 0, r.stderr
    got = json.loads(r.stdout)
    assert got["keys"] == "One · 35 mm · 7 (no name yet)" and got["none"] == "on the camera" and got["missing"] == "—"
    assert (got["frac_live"], got["frac"], got["whole"], got["zero"]) == ("set on the camera", "1/250", '4"', "—")
    assert (got["lom_live"], got["lom_mem"], got["nofile"]) == ("One", "on the camera", "")
    assert got["keys_for"] == [["k:a"], ["k:gone"], [], ["k:n", "k:d"]]
    assert got["help"] == [[["a.png", "b.png", "c.png"], 1], [[], 0], [[], 0], [[], 0]]
    assert got["at"] == ["set:0x0180@290", "set:0x0180@292", "element 0", "element 1", None, None]
    # whose words a text is: the camera's link their guide screens and say when the readings differed; the project's own
    # never do, and each says whose it is on hover; the top bar says once where the help comes from
    assert got["camera"] == ["The camera's own In-Camera Guide, read off its screen", "button", "details"]
    assert got["own"] == ["Camset's own words, not the camera's guide"] and got["blank"] is None
    assert got["tips"] == ["Words.\n\n(Camset's own words, not the camera's guide)",
                           "Words.\n\n(The camera's own In-Camera Guide, read off its screen)", "Words."]
    assert got["sources"] == [" · help: the camera's own guide, read off its screen, and Camset's own words where it has none",
                              " · help: Camset's own words", " · help: the camera's own guide, read off its screen", ""]


PROOF_SETS = """
const r = { k: "k", run: "kit2_pass2", vals: [[0, "A"], [1, "B"]] };
const e = (v, run, n, tag) => ({ v, run, frames: Array.from({ length: n }, (_, i) => ["f" + i, i ? "option lit" : "after OK"]), label: tag });
const sets = proofSets(r, [e(1, "kit2_pass2", 2, "old"), e(0, "kit2_pass2", 2, "a-old"), e(1, "kit2_pass2", 2, "new"),
                           e(1, "kit2_pass2", 1, "newest-one-frame"), e(0, "kit2_other", 2, "other-run")]);
console.log(JSON.stringify(sets.map((s) => [s.v, s.lead.label, s.others.map((o) => o.label)])));
"""


@needs_node
def test_a_value_proved_again_shows_its_newest_proof():
    """proofSets: of a value's proofs, the lead is the one with both frames kept and from the definition's run, and among
    those the last in the data's order (the proofs file is in the order they were made): a value proved again after a
    prover fix shows the new proof, the old ones folded under it in their order. A one-frame newer proof does not
    displace a two-frame one, nor does another run's."""
    r = subprocess.run(["node", "-e", page_function("byValue") + page_function("proofSets") + PROOF_SETS], capture_output=True, text=True, timeout=60)
    assert r.returncode == 0, r.stderr
    assert json.loads(r.stdout) == [[0, "a-old", ["other-run"]], [1, "new", ["old", "newest-one-frame"]]]


SELECTIONS = """
const L = { f: { size: 0x2000, start: 0x3c, end: 0x1ffc, sections: [{ off: 0x3c, end: 0x1000 }, { off: 0x1000, end: 0x1ffc }] } };
const rec = { off: 0x1100, end: 0x1100 + 8 + 12 * 4, size: 12, count: 4, sec: 1 };
const block = { kind: "range", a: 0x1004, b: 0x1400, sec: 1, lab: "records 0x0100\\u20130x01ff" };
console.log(JSON.stringify({
  file: selRange({ kind: "file" }), section: selRange({ kind: "section", sec: 1 }), block: selRange(block),
  record: selRange({ kind: "rec", rec }), every_element: selRange({ kind: "rec", rec, part: [0, 48] }),
  elements: selRange({ kind: "range", a: rec.off + 8, b: rec.end, sec: 1, rec, lab: "elements" }),
  element: selRange({ kind: "rec", rec, part: [12, 24] }), field16: selRange({ kind: "rec", rec, part: [14, 16], key: "set:0x0100@14" }),
  same_block: sameSel(block, { ...block }), other_name: sameSel(block, { ...block, lab: "every record" }),
  other_end: sameSel(block, { ...block, b: 0x1300 }), not_a_record: sameSel(block, { kind: "rec", rec }),
}));
"""


@needs_node
def test_every_kind_of_selection_has_its_bytes():
    """Each row of the file layout view's structure chooses bytes, which the map outlines and the hex lights: the
    page's selRange gives every kind its range (the whole file and a section as well, a block of records, a record's
    elements, one element, a 16-bit field in one), and a block is the same choice only with the same bounds and name.
    node runs the page's own two functions on a made-up file."""
    r = subprocess.run(["node", "-e", page_function("selRange") + page_function("sameSel") + SELECTIONS], capture_output=True, text=True, timeout=60)
    assert r.returncode == 0, r.stderr
    got, rec = json.loads(r.stdout), 0x1100
    assert got["file"] == [0, 0x2000] and got["section"] == [0x1000, 0x1ffc] and got["block"] == [0x1004, 0x1400]
    assert got["record"] == got["every_element"] == [rec, rec + 8 + 48]
    assert got["elements"] == [rec + 8, rec + 56] and got["element"] == [rec + 20, rec + 32] and got["field16"] == [rec + 22, rec + 24]
    assert got["same_block"] and not got["other_name"] and not got["other_end"] and not got["not_a_record"]
    # the map takes every selection's bytes, the whole file's and a section's too
    assert "const range = selRange(L.sel)" in PAGE


SHOTS = """
const shots = proofShots([["a.png", "option lit"], ["b.png", "after OK"], ["c.png", "a step"]], "HEIF(4:2:0)");
console.log(JSON.stringify({ shots, none: proofShots([["a.png", "option lit"]], "") }));
"""


@needs_node
def test_the_page_reads_a_proof_after_ok_first():
    """The page's own proofShots: a proof's two pictures with the one after OK first, each caption saying in a plain
    sentence what the orange bar and the round dot show, and a step that is neither of the two keeping its own word.
    The captions and their order stay as they are under decision 28, which folds the second of the two behind the
    first; the group's lines, once headed "In Movie mode" over another mode's rows, are that decision's switcher now
    (see the cases at the end of this file), so nothing here asks the page for a mode heading."""
    code = page_function("proofShots") + SHOTS
    r = subprocess.run(["node", "-e", code], capture_output=True, text=True, timeout=60)
    assert r.returncode == 0, r.stderr
    got = json.loads(r.stdout)
    assert got["shots"] == [["b.png", "after OK", "1 of 2 · after OK: HEIF(4:2:0) is set, so the row shows it or the round dot is on it"],
                            ["a.png", "option lit", "2 of 2 · before OK: the orange bar is on HEIF(4:2:0), and the round dot still marks the value before"],
                            ["c.png", "a step", "a step"]]
    assert got["none"] == [["a.png", "option lit", "2 of 2 · before OK: the orange bar is on the option being chosen, and the round dot still marks the value before"]]
    assert "The orange bar is the cursor" in page_line("BAR_DOT") and "The round dot marks the value the camera holds" in page_line("BAR_DOT")


FIT = """
const out = [];
for (const [show, wth, set, n] of [[12, 3, 12, 4], [2, 3, 3, 4], [0, "base", 5, 13], [3, 0, 3, 13], [5, "none", 1, 1]]) {
  globalThis.CMP = { show, with: wth }; globalThis.L = { set };
  fitSections(n);
  out.push([CMP.show, CMP.with, L.set]);
}
console.log(JSON.stringify(out));
"""


@needs_node
def test_another_file_with_fewer_sections_keeps_the_page_within_them():
    """Opening a file with fewer sections than the one shown or compared with (another body's) left the map and the
    comparison reaching past its last section: fitSections brings them back within it, and the page's drag ends with
    one window listener per drag, not one more for every hex dump ever drawn."""
    code = page_function("fitSections") + FIT
    r = subprocess.run(["node", "-e", code], capture_output=True, text=True, timeout=60)
    assert r.returncode == 0, r.stderr
    assert json.loads(r.stdout) == [[0, 3, 3], [2, 3, 3], [0, "base", 5], [3, 0, 3], [0, "none", 0]]
    assert "fitSections(f.sections.length);" in PAGE
    script = PAGE[PAGE.index("function hexScroller("):]
    assert script.count('window.addEventListener("pointerup"') == 1 and "}, { once: true });" in script


@needs_node
def test_the_pages_script_parses(tmp_path):
    """node --check of the page's whole script, as the template holds it: a module (the definition viewer awaits a
    camera's data before the page is drawn)."""
    script = tmp_path / "page.mjs"
    start = PAGE.index('<script type="module">') + len('<script type="module">')
    script.write_text(PAGE[start:PAGE.rindex("</script>")], encoding="utf-8")
    r = subprocess.run(["node", "--check", str(script)], capture_output=True, text=True, timeout=60)
    assert r.returncode == 0, r.stderr


# ---------------------------------------------------------------- --public: the definition viewer, from public files only

OTHER = "ILCE-7M4_fw3.00"          # a second camera, made up in tmp_path from the a1 II's public definition
ROOT = Path(pv.__file__).resolve().parents[2]
BLOCK = camset.Block.parse(definitions.load_public(A1)["camera"]["file"])
# every key the definition viewer's data may hold, at every level (decision 16: anything else is not public until
# shown to be): an exact set where a key is always there, an allowed set and the ones always there where some may not be
TOP_KEYS = {"public", "model", "camera", "pictures", "file", "values", "colors", "format", "memory_names", "memory_modes",
            "records", "my_menu", "main", "guides", "help_source", "menu_name", "menu_names"}
# Plus optional per-camera fields: menus + menu_expert (when body defines camera.menus) or menu (otherwise),
# live_mode, val_pool (shared option lists), and draft (when unverified firmware extraction).
TOP_MAY = TOP_KEYS | {"menu", "menu_expert", "menus", "live_mode", "val_pool", "draft",
                      "ui", "text", "section_counts", "memory_short", "memory_dial"}
RECORD_KEYS = {"k"}
RECORD_MAY = RECORD_KEYS | {"n", "nf", "sl", "dl", "g", "vals", "pv", "sampled", "proved", "draft", "why", "us", "is", "note",
                            "help", "guide", "affects", "own_help", "hs", "hg", "oh", "rg", "u", "x", "txt", "sa", "vsv", "menu", "ev"}
# a node's icon is the words the camera tells a row from a row of its label beside it by (the definition's row_icons),
# which the page draws "label (words)"; its mode is kept as an allowed key, no test asking a page for one; its "screen"
# is the index the editor's own layout gave a two-pane screen's row (menu_rows.lay_out), which only a definition that
# places one has; "single" marks a row holding a single setting whose children sit beneath it
NODE_KEYS, NODE_MAY = {"id", "l"}, {"id", "l", "recs", "kids", "subs", "mode", "icon", "screen", "single"}
CAMERA_KEYS = {"key", "model", "firmware", "name", "file", "sample", "draft"}


def made_file(model: str | bytes = None, fw: tuple = None, d: bytes = None) -> bytes:
    """The tracked sample (or `d`) with its header's model or firmware changed and both checksums worked out again
    through the container block (camkit.camset): a test's file, never uploaded anywhere."""
    d = SAMPLE.read_bytes() if d is None else d
    if model is not None:
        d = BLOCK.with_text(d, "model", model)
    if fw:
        at = BLOCK.firmware[0].n
        d = d[:at] + bytes(fw) + d[at + len(fw):]
    return BLOCK.sealed(d)


def reframed(keep) -> bytes:
    """The sample framed again with only the records keep(section, records) gives each section, both checksums worked
    out again: a file laid out as no camera's is (a memory set shorter than its base, no section at all)."""
    d = SAMPLE.read_bytes()
    start, end = BLOCK.sections_start.n, BLOCK.trailer_site(len(d))
    out = bytearray(d[:start])
    for i, recs in enumerate(BLOCK.frame(d)):
        mine = keep(i, recs)
        if mine is None:
            continue
        out += len(mine).to_bytes(4, "little")
        for _, size, count, off in mine:
            out += d[off:off + 8 + size * count]
    return BLOCK.sealed(bytes(out + d[end:]))


def two_definitions(tmp_path) -> Path:
    """A definitions folder in tmp_path: the a1 II's public definition and its sample, and a second camera made up from
    them (another model and firmware, its own sample)."""
    defs = tmp_path / "definitions"
    defs.mkdir()
    shutil.copy(definitions.path(A1), defs / f"{A1}.json")
    shutil.copy(SAMPLE, defs / SAMPLE.name)
    other = json.loads(definitions.path(A1).read_text(encoding="utf-8"))
    other["model"] = other["layouts"][0]["model"] = "ILCE-7M4"
    other["layouts"][0]["firmware"] = "3.00"
    other["camera"].update(display_name="made up", sample=f"{OTHER}.DAT")
    (defs / f"{OTHER}.json").write_text(json.dumps(other, indent=1), encoding="utf-8")
    (defs / f"{OTHER}.DAT").write_bytes(made_file("ILCE-7M4", (3, 0)))
    return defs


def public_build(out: Path, single: bool = False) -> None:
    pv.public_main(str(out), single)


def build_two(tmp: Path) -> Path:
    """The definition viewer of two cameras, built into tmp: the folder (site/: the page and data/) and the single file
    (camset-viewer.html)."""
    with pytest.MonkeyPatch.context() as mp:
        mp.setattr(definitions, "DIR", two_definitions(tmp))
        mp.setattr(pv, "RUN_ROOT", None)
        public_build(tmp / "site")
        public_build(tmp / "camset-viewer.html", single=True)
    return tmp


@pytest.fixture(scope="module")
def viewer(tmp_path_factory):
    """build_two once for the tests that only read what it built (the page tests run in folders of their own in it)."""
    return build_two(tmp_path_factory.mktemp("viewer"))


@pytest.fixture
def own_viewer(tmp_path):
    """build_two for a test that changes what it built."""
    return build_two(tmp_path)


def raw_data_scripts(text: str) -> dict:
    """Raw `{camera: payload}` entries in a data script or single-file viewer before gunzipping."""
    out = {}
    for m in re.finditer(r'window\.CAMSET_VIEWER_DATA\[("[^"]+")\] = ', text):
        out[json.loads(m.group(1))] = json.JSONDecoder().raw_decode(text[m.end():])[0]
    return out


def _restore_tree_ids(tabs: list | None) -> None:
    if not tabs:
        return
    n = [0]

    def walk(ns):
        for x in ns or []:
            n[0] += 1
            if "id" not in x:
                x["id"] = f"p{n[0]}"
            if x.get("kids"):
                walk(x["kids"])

    for t in tabs:
        for g in t.get("groups") or []:
            walk(g.get("rows"))


def raw_shared_strings_gz(text: str) -> str | None:
    """Return base64 gzip string from `window.CAMSET_VIEWER_STRINGS = {"gz": ...}` when present."""
    m = re.search(r'window\.CAMSET_VIEWER_STRINGS = (?=\{)', text)
    if not m:
        return None
    obj = json.JSONDecoder().raw_decode(text[m.end():])[0]
    if isinstance(obj, dict) and set(obj) == {"gz"} and isinstance(obj.get("gz"), str):
        return obj["gz"]
    return None


def data_scripts(text: str) -> dict:
    """{camera: its data} of the data scripts in a text (a data/<camera>.js, or the single file's)."""
    sgz = raw_shared_strings_gz(text)
    strs = json.loads(gzip.decompress(base64.b64decode(sgz)).decode("utf-8")) if sgz else None
    out = {}
    for key, val in raw_data_scripts(text).items():
        if isinstance(val, dict) and set(val) == {"gz"} and isinstance(val.get("gz"), str):
            val = json.loads(gzip.decompress(base64.b64decode(val["gz"])).decode("utf-8"))
            if isinstance(val, dict):
                if strs:
                    def _restore_pairs(arr):
                        for p in arr or []:
                            if isinstance(p, list) and len(p) >= 2 and isinstance(p[1], int) and not isinstance(p[1], bool):
                                p[1] = strs[p[1]]
                    for entry in val.get("val_pool") or []:
                        if isinstance(entry, list):
                            _restore_pairs(entry)
                    if isinstance(val.get("records"), dict):
                        for r in val["records"].values():
                            if not isinstance(r, dict):
                                continue
                            for fld in vp._POOL_RECORD_FIELDS:
                                if isinstance(r.get(fld), int) and not isinstance(r.get(fld), bool):
                                    r[fld] = strs[r[fld]]
                            for fld in ("vals", "sl", "dl", "oh"):
                                if isinstance(r.get(fld), list):
                                    _restore_pairs(r[fld])
                for b in val.get("menus") or []:
                    _restore_tree_ids(b.get("tabs") if isinstance(b, dict) else None)
                _restore_tree_ids(val.get("menu_expert"))
                _restore_tree_ids(val.get("menu"))
        out[key] = val
    return out


def outputs(folder: Path) -> dict:
    return {p.relative_to(folder).as_posix(): p.read_bytes() for p in sorted(folder.rglob("*"), key=lambda p: p.as_posix()) if p.is_file()}


def test_the_viewer_lists_every_definition_each_with_its_own_data(viewer):
    """The owner's (2026-11-12): one page for every camera with a definition. The page lists each definition's camera
    with its container block (with which a file finds its definition); each camera's data is a script of its own beside
    the page, holding that camera's alone; the single file holds them all and the same list."""
    page = viewer / "site" / "index.html"
    html = page.read_text(encoding="utf-8")
    v = page_data_of(page)["viewer"]
    a1 = definitions.load_public(A1)
    assert set(v) == {"cameras", "docs", "global", "data"} and all(set(c) == CAMERA_KEYS for c in v["cameras"])
    assert [(c["key"], c["model"], c["firmware"], c["sample"], c["draft"]) for c in v["cameras"]] == [
        (A1, "ILCE-1M2", "4.00", True, False), (OTHER, "ILCE-7M4", "3.00", True, False)]
    assert all(c["file"] == a1["camera"]["file"] for c in v["cameras"]) and v["cameras"][1]["name"] == "ILCE-7M4 · made up"
    assert v["docs"] == pv.site_url() and v["docs"].startswith("https://") and (v["global"], v["data"]) == ("CAMSET_VIEWER_DATA", "data/")
    assert "<title>Definition viewer</title>" in html and "<h1>Definition viewer</h1>" in html and "Proof Viewer:" not in html
    assert data_scripts(html) == {}, "the folder's page loads each camera's data when it shows it"
    each = {}
    for key in (A1, OTHER):
        got = data_scripts((viewer / "site" / "data" / f"{key}.js").read_text(encoding="utf-8"))
        assert list(got) == [key] and got[key]["camera"] == key and got[key]["public"] is True
        each.update(got)
    single = (viewer / "camset-viewer.html").read_text(encoding="utf-8")
    assert data_scripts(single) == each and page_data_of(viewer / "camset-viewer.html") == page_data_of(page)
    assert single.index("CAMSET_VIEWER_DATA[") < single.index('<script type="module">'), "the data before the page's script"
    assert len(each[A1]["records"]) == len(a1["settings"]) and each[OTHER]["model"] == "ILCE-7M4"


def projection(s: dict, doc_unverified: bool = False) -> dict:
    """What the viewer's compact public record of a setting must be, from the public definition alone: its non-empty
    name, group, values, lean/honest proof (Draft settings with evidence_tier=='unverified' are never marked proved),
    why no proof reaches it (kind and words), its note, its own help words, its unit, its internal mark; nothing else."""
    p = s.get("proved") or {}
    tier = (p.get("evidence_tier") if isinstance(p, dict) else None) or ("unverified" if doc_unverified else None)
    unverified = bool(p) and tier == "unverified"
    is_proved = bool(p) and not unverified
    r = {"k": s["key"]}
    if name := s.get("name"):
        r["n"] = name
    if group := s.get("group"):
        r["g"] = group
    vals = s.get("values") or []
    if vals:
        r["vals"] = vals
    if is_proved:
        r["proved"] = True
        pv_vals = p.get("values")
        if pv_vals is not None:
            r["pv"] = True if vals and pv_vals == [v for v, _ in vals] else pv_vals
        if p.get("sampled"):
            r["sampled"] = True
    elif unverified and not doc_unverified:
        r["draft"] = True
    if s.get("unproved_reason"):
        r["why"] = {f: s["unproved_reason"][f] for f in ("kind", "why")}
    if s.get("unproved_sets"):
        r["us"] = {f: s["unproved_sets"][f] for f in ("kind", "why", "sets")}
    if s.get("in_sets"):
        r["is"] = True
    if note := s.get("note"):
        r["note"] = note
    if help_text := s.get("help"):
        r["help"] = help_text
        r["hs"] = "own"
    if s.get("guide"):
        r["guide"] = s["guide"]
    if s.get("affects"):
        r["affects"] = s["affects"]
    opts = {v: t for v, t in s.get("option_help") or [] if t}
    if opts:
        r["oh"] = [[v, opts[v], [], "own"] for v in sorted(opts)]
    if s.get("shown_as"):
        r["sa"] = s["shown_as"]
    if nf := s.get("number_format"):
        r["nf"] = nf
    if sl := s.get("short_labels"):
        r["sl"] = sl
    if dl := s.get("display_labels"):
        r["dl"] = dl
    if s.get("range"):
        r.update(rg=True, u=s.get("unit") or "")
    elif s.get("unit"):
        r["u"] = s["unit"]
    if s.get("video_system_values"):
        r["vsv"] = s["video_system_values"]
    if s.get("text"):
        r["txt"] = True
    if s.get("expert"):
        r["x"] = True
    return r


def check_nodes(rows, keys: set) -> None:
    for x in rows:
        assert NODE_KEYS <= set(x) <= NODE_MAY, set(x)
        assert set(x.get("recs", [])) <= keys and all(set(s) == {"name", "keys"} and set(s["keys"]) <= keys for s in x.get("subs", []))
        check_nodes(x.get("kids", []), keys)


def test_the_viewer_hangs_a_record_where_the_writer_places_it_on_made_up_data(tmp_path, monkeypatch):
    """One placement for the viewer and the writer (placement.placing_paths), seen with no runs: a record whose row is
    given by hand (HAND_PLACES) hangs on that row in the proof viewer, not on the row its proof path names; and a row the
    camera tells from a row of its label beside it by its icon alone keeps the camera's label and carries the icon's
    words beside it (ROW_ICONS), which the page draws "label (words)", as the definition's row_icons say."""
    key = "TEST_fw1.00"
    data = tmp_path / "data"
    (data / key).mkdir(parents=True)
    (data / key / f"hand_tables_{key}.json").write_text(json.dumps({
        "camera": key, "HAND_PLACES": {"global:0x0002": {"row": "Setup > Operation Customize > Custom Key/Dial Set.#1"}},
        "ROW_ICONS": {"Setup > Operation Customize > Custom Key/Dial Set.": "Still",
                      "Setup > Operation Customize > Custom Key/Dial Set.#1": "Movie"}}), encoding="utf-8")
    labels = ["Custom Key/Dial Set.", "Custom Key/Dial Set.", "Fn Menu Settings"]
    tree = tmp_path / "tree.json"
    tree.write_text(json.dumps({"model": "TEST", "firmware": "1.00", "tabs": [{"tab": "Setup", "pages": [
        {"page": "1/1", "group": "Operation Customize", "rows": [{"label": x, "state": "walked", "why": ""} for x in labels]}]}]}),
        encoding="utf-8")
    monkeypatch.setattr(definitions, "DATA", data)
    monkeypatch.setattr(datafiles, "menu_tree_file", lambda k: tree)
    monkeypatch.setattr(pv, "RUN_ROOT", None)

    def setting(k, name, path):
        return {"key": k, "area": "global", "id": int(k[-4:], 16), "name": name, "tab": "Setup", "group": "Operation Customize",
                "values": [], "proved": {"menu": [path]}}
    doc = {"model": "TEST", "tabs": ["Setup"], "layouts": [{"model": "TEST", "firmware": "1.00"}],
           "menu": [{"tab": "Setup", "group": "Operation Customize", "label": x, "order": i} for i, x in enumerate(labels)],
           "settings": [setting("global:0x0001", "Custom Key (Still)", "Custom Key/Dial Set."),
                        setting("global:0x0002", "Custom Key (Movie)", "Fn Menu Settings")]}          # its hand row wins
    tabs = pv.menu(doc, pv.records(doc, {}), tmp_path)
    where = {k: (x["l"], x.get("icon")) for x, _ in pv.menu_nodes(tabs) for k in x.get("recs") or []}
    assert where == {"global:0x0001": ("Custom Key/Dial Set.", "Still"), "global:0x0002": ("Custom Key/Dial Set.", "Movie")}


def test_every_cameras_data_holds_nothing_but_its_public_definition_and_sample(viewer):
    """Decision 16 for a page anyone can open: no network address, MAC, serial, e-mail or home folder (check_public's
    own patterns), no private/ path, no run's name or folder, no date in any camera's data, no settings file but the
    definitions' tracked samples; every object only the keys allowed for it, each from the lean definition (its proof
    as the definition says it, the project's own help words), no evidence, no camera's frames, My Menu read-backs or
    Main page scans, every record listed on a row of the menu."""
    import check_public
    samples = {base64.b64encode(f.read_bytes()).decode() for f in (viewer / "definitions").glob("*.DAT")}
    single_text = (viewer / "camset-viewer.html").read_text(encoding="utf-8")
    sgz = raw_shared_strings_gz(single_text)
    single_gz = {
        v["gz"] for v in raw_data_scripts(single_text).values()
        if isinstance(v, dict) and set(v) == {"gz"} and isinstance(v.get("gz"), str)
    }
    if sgz:
        single_gz.add(sgz)
        sgz_text = gzip.decompress(base64.b64decode(sgz)).decode("utf-8")
        assert check_public.leaks(sgz_text) == []
        assert check_public.private_path_problems("CAMSET_VIEWER_STRINGS", sgz_text) == []
        assert "kit2_" not in sgz_text and "runs/" not in sgz_text and not re.search(r"\b20\d\d-\d\d-\d\d\b", sgz_text)
    assert single_gz, "single-file camset-viewer.html wraps per-camera JSON in gzip envelopes"
    for f in [viewer / "site" / "index.html", viewer / "camset-viewer.html", *(viewer / "site" / "data").glob("*.js")]:
        text = f.read_text(encoding="utf-8")
        assert check_public.leaks(text) == [] and check_public.private_path_problems(f.name, text) == [], f.name
        allowed = samples | single_gz if f.name == "camset-viewer.html" else samples
        assert set(re.findall(r"[A-Za-z0-9+/]{400,}={0,2}", text)) <= allowed, f.name
    for key, data in data_scripts((viewer / "camset-viewer.html").read_text(encoding="utf-8")).items():
        said = json.dumps(data, ensure_ascii=False) + json.dumps(page_data_of(viewer / "camset-viewer.html"))
        assert "kit2_" not in said and "runs/" not in said and not re.search(r"\b20\d\d-\d\d-\d\d\b", said), key
        doc = definitions.load_public(viewer / "definitions" / f"{key}.json")
        by = {s["key"]: s for s in doc["settings"]}
        assert TOP_KEYS <= set(data) <= TOP_MAY and data["pictures"] == 0 and data["guides"] == []
        assert data["file"] == {"name": f"{key}.DAT", "b64": base64.b64encode((viewer / "definitions" / f"{key}.DAT").read_bytes()).decode()}
        assert set(data["colors"]) <= set(doc["tabs"]) and data["format"] == doc["camera"]["file"]
        assert data["memory_names"] == doc["camera"]["memory_sets"]["names"] and data["memory_modes"] == doc["camera"]["memory_sets"]["modes"]
        names = [m["name"] for m in menu_rows.menu_list(doc)]
        assert data["menu_names"] == names and data["menu_name"] == (names[0] if names else None)
        recs = data["records"]
        pool = data.get("val_pool") or []
        hydrated = {
            k: {
                **r,
                **{fld: pool[r[fld]] for fld in ("vals", "sl", "dl") if isinstance(r.get(fld), int)},
            }
            for k, r in recs.items()
        }
        doc_unverified = (doc.get("provenance") or {}).get("evidence_tier") == "unverified"
        assert set(recs) == set(by)
        assert data["colors"] == doc["camera"]["tab_colors"] and data["values"] == doc["camera"]["sample"]
        assert hydrated == {k: projection(s, doc_unverified) for k, s in by.items()}, "each record its setting's own words and values"
        for k, r in hydrated.items():
            assert RECORD_KEYS <= set(r) <= RECORD_MAY, (k, set(r))
            assert "ev" not in r and "menu" not in r and r.get("x", False) == bool(by[k].get("expert"))
            assert r.get("why") == ({f: by[k]["unproved_reason"][f] for f in ("kind", "why")} if by[k].get("unproved_reason") else None)
            assert r.get("us") == ({f: by[k]["unproved_sets"][f] for f in ("kind", "why", "sets")} if by[k].get("unproved_sets") else None)
            want_pv = (by[k].get("proved") or {}).get("values") if not doc_unverified else None
            got_pv = [v for v, _ in (r.get("vals") or [])] if r.get("pv") is True else r.get("pv")
            assert got_pv == want_pv and bool(r.get("proved")) == (bool(by[k].get("proved")) and not doc_unverified)
        assert {k: r.get("help", "") for k, r in recs.items() if r.get("help")} == {k: s["help"] for k, s in by.items() if s.get("help")}
        assert all(r["hs"] == "own" and "hg" not in r for r in recs.values() if r.get("help")) and data["help_source"] == {"own": sum(1 for s in by.values() if s.get("help"))}
        assert all(len(o) == 4 and o[3] == "own" and o[2] == [] for r in recs.values() for o in r.get("oh") or [])
        mm = data["my_menu"]
        assert set(mm) == {"title", "records", "empty", "max_items", "packed", "names", "opens", "read"} and mm["read"] == []
        assert all(len(x) == 2 for x in mm["names"]) and all(set(v) <= set(recs) for v in mm["opens"].values())
        assert set(data["main"]) == {"title", "modes"} and all(set(m) == {"name", "tiles", "frames"} and m["frames"] == [] for m in data["main"]["modes"])
        assert all(t in doc["camera"]["main_tiles"][i]["tiles"] for i, m in enumerate(data["main"]["modes"]) for t in m["tiles"])
        menus = menu_rows.menu_list(doc)
        assert ("menus" in data and "menu_expert" in data and "menu" not in data) if menus else (
            "menu" in data and "menus" not in data and "menu_expert" not in data)
        first = (menus or [None])[0]
        all_tabs = data["menu_expert"] if menus else data["menu"]
        for t in all_tabs:
            assert set(t) == {"tab", "groups", "others"} and t["others"] == []
            for g in t["groups"]:
                assert set(g) == {"name", "num", "rows", "extra"} and g["num"] == "" and set(g["extra"]) <= set(recs)
                check_nodes(g["rows"], set(recs))
        nodes = [x for x, _ in pv.menu_nodes(all_tabs)]
        held = {k for x in nodes for k in x.get("recs", []) + [k for s in x.get("subs", []) for k in s["keys"]]} | {k for t in all_tabs for g in t["groups"] for k in g["extra"]}
        assert held == set(recs), "every record the All menu lists on a row, and no other"
        # the per-menu row sets the switcher offers include hidden items in place for Show hidden (+N)
        for b in data.get("menus", []):
            assert set(b) == {"name", "title", "tabs"}
            listed_b = ({s["key"] for s in menu_rows.Menu(doc).listed(b["name"], first["modes"][0])}
                         if first else set(recs))
            for t in b["tabs"]:
                assert set(t) == {"tab", "groups", "others"} and t["others"] == []
                for g in t["groups"]:
                    assert set(g) == {"name", "num", "rows", "extra"} and g["num"] == "" and set(g["extra"]) <= listed_b
                    check_nodes(g["rows"], listed_b)
            bnodes = [x for x, _ in pv.menu_nodes(b["tabs"])]
            bheld = {k for x in bnodes for k in x.get("recs", []) + [k for s in x.get("subs", []) for k in s["keys"]]} | {k for t in b["tabs"] for g in t["groups"] for k in g["extra"]}
            assert bheld == listed_b


def private_canaries(tmp_path, monkeypatch, defs: Path) -> list:
    """Every private source the private page reads, made up in tmp_path and full of canaries, pointed at as the kit
    finds them: the mapper's evidence (whole proofs that would change the values a proof checked, a run, a day, a
    menu row) and the data files kept private beside it (the menu tree, the record shapes, the accepted rulings, a
    reset file); a camera's runs (page scans with frames, My Menu read-backs, proofs, help runs, its newest download
    with values the sample has not, its downloads manifest); the camera's own help text; a config naming the second
    camera, CAMSET_CAMERA naming it too, the evidence named by CAMSET_EVIDENCE_DIR. The canaries' words."""
    words = ["kit2_canaryrun", "Canaryland Row", "2031-02-03", "CANARY HELP WORDS", "canary_frame.png"]
    doc = definitions.load_public(defs / f"{A1}.json")
    whole = {}
    for s in doc["settings"]:
        vals = (s.get("proved") or {}).get("values") or []
        if len(vals) >= 2 and len(whole) < 40:          # a whole proof whose lean form is the public one: merge() takes it
            whole[s["key"]] = {"proved": {"values": vals[:1], "names": {str(v): "two readers" for v in vals[1:]}, "run": words[0],
                                          "date": words[2], "menu": [f"{words[1]} > {s['name']}"]}, "source": words[1]}
    evidence = tmp_path / "evidence"
    evidence.mkdir()
    for cam, model, fw in ((A1, "ILCE-1M2", "4.00"), (OTHER, "ILCE-7M4", "3.00")):
        (evidence / f"{cam}.json").write_text(json.dumps({"evidence_format": 1, "model": model, "firmware": fw, "layouts": {},
                                                         "settings": whole}), encoding="utf-8")
    monkeypatch.setattr(definitions, "SHIPPED", defs)
    monkeypatch.setattr(definitions, "EVIDENCE_DIR", evidence)
    monkeypatch.setenv("CAMSET_EVIDENCE_DIR", str(evidence))
    # each camera's runs and private data files alike: whichever camera the config names, the kit would find them
    for cam in (A1, OTHER):
        runs = tmp_path / "runs" / cam
        for run, rel, text in (("kit2_page_scan", "scan.jsonl", "".join(json.dumps(scan_line(words[4], k, r, p)) + "\n" for k, r, p in
                                                                       (("menu", 0, 1), ("tiles", 0, None), ("tiles", 1, None), ("menu", 0, 2)))),
                               ("kit2_pass2", "proofs.jsonl", json.dumps({"path": [words[1]], "label": "On", "chosen_frame": words[4],
                                                                          "changes": [{"key": a_key_of(doc), "before": 0, "after": 1}]}) + "\n"),
                               ("kit2_pass2", "mymenu_readback.json", json.dumps({"1": {"frame": words[4], "in_order": True, "slots": [[9, words[1]]]}})),
                               ("kit2_help", "help.jsonl", json.dumps({"path": [words[1]], "text": words[3], "frames": [words[4]]}) + "\n")):
            (runs / run / "shots").mkdir(parents=True, exist_ok=True)
            Image.new("RGB", (8, 6), (255, 0, 0)).save(runs / run / "shots" / words[4])
            (runs / run / rel).write_text(text, encoding="utf-8")
        # a camera's newest download, as the private page shows it, with values the sample has not, and its manifest
        (runs / "kit2_pass2" / "dat").mkdir(parents=True)
        d = bytearray(SAMPLE.read_bytes())
        for at in range(0x200, 0x2000, 0x40):
            d[at] ^= 0x01
        (runs / "kit2_pass2" / "dat" / "reference_session_start.DAT").write_bytes(BLOCK.sealed(bytes(d)))
        (runs / "downloads.jsonl").write_text(json.dumps({"path": "kit2_pass2/dat/reference_session_start.DAT", "sha256": "0" * 64,
                                                          "run": words[0]}) + "\n", encoding="utf-8")
        # the mapper's data files kept private whole beside the evidence
        for kind in ("menu_tree", "record_shapes", "accepted", "settings_reset"):
            place = evidence / cam / f"{kind}_{cam}.json"
            place.parent.mkdir(exist_ok=True)
            place.write_text(json.dumps({"camera": cam, "tabs": [{"tab": "Shooting", "pages": [{"group": words[1], "rows": [{"label": words[1]}]}]}],
                                         "types": {a_key_of(doc): words[1]}, "entries": [{"why": words[1]}], "run": words[0]}), encoding="utf-8")
    monkeypatch.setenv("CAMSET_RUNS", str(tmp_path / "runs"))
    monkeypatch.setenv("CAMSET_CAMERA", OTHER)          # the second camera named: the first stays first
    config = tmp_path / "private" / "config.json"
    config.parent.mkdir()
    config.write_text(json.dumps({"camera": OTHER}), encoding="utf-8")
    monkeypatch.setattr(sys.modules["camkit"], "CONFIG", config)
    helps = tmp_path / "private" / "help"
    helps.mkdir()
    for model, fw in (("ILCE-1M2", "4.00"), ("ILCE-7M4", "3.00")):
        (helps / f"help_{model}_fw{fw}.json").write_text(json.dumps({"model": model, "firmware": fw, "source": "canary",
                                                                     "settings": {s["key"]: {"help": words[3]} for s in doc["settings"]}}), encoding="utf-8")
    monkeypatch.setattr(pv.help_files, "PRIVATE", helps)
    return words


def a_key_of(doc) -> str:
    return next(s["key"] for s in doc["settings"] if s["key"].startswith("global:") and "@" not in s["key"] and "[" not in s["key"])


def test_the_viewer_reads_nothing_private_even_where_it_is_there(tmp_path, monkeypatch):
    """With every private source the kit knows of here and full of canaries (private_canaries: the evidence, the runs,
    the camera's help text, the config and the variables naming the camera), the definition viewer is byte for byte
    the one built without them, the folder and the single file, and holds none of their words. In CI, where private/
    and runs/ are not, this is what shows the public build never reads them."""
    defs = two_definitions(tmp_path)
    monkeypatch.setattr(definitions, "DIR", defs)
    monkeypatch.setattr(pv, "RUN_ROOT", None)
    monkeypatch.delenv("CAMSET_CAMERA", raising=False)
    public_build(tmp_path / "clean")
    public_build(tmp_path / "clean.html", single=True)
    words = private_canaries(tmp_path, monkeypatch, defs)
    for cam in (A1, OTHER):
        assert definitions.load(defs / f"{cam}.json") != definitions.load_public(defs / f"{cam}.json"), "the canaries are there to read"
    assert paths.run_root(required=False) == tmp_path / "runs" / OTHER and (paths.run_root(required=False) / "downloads.jsonl").exists()
    public_build(tmp_path / "canaries")
    public_build(tmp_path / "canaries.html", single=True)
    assert outputs(tmp_path / "canaries") == outputs(tmp_path / "clean")
    assert (tmp_path / "canaries.html").read_bytes() == (tmp_path / "clean.html").read_bytes()
    text = (tmp_path / "canaries.html").read_text(encoding="utf-8")
    assert not [w for w in words if w in text]


@pytest.fixture(scope="module")
def built_public_viewer(tmp_path_factory):
    """Build the full 16-camera public viewer (directory + --single) once per module."""
    base = tmp_path_factory.mktemp("built_public_viewer")
    out_dir = base / "public_viewer"
    out_single = base / "camset-viewer.html"
    with pytest.MonkeyPatch.context() as mp:
        mp.setattr(vp, "RUN_ROOT", None, raising=False)
        mp.setattr(pv, "RUN_ROOT", None)
        vp.public_main(str(out_dir), single=False)
        vp.public_main(str(out_single), single=True)
    return out_dir, out_single


@pytest.mark.skipif(not definitions.evidence_path(definitions.path(A1)).exists(), reason="reads the mapper's evidence and help, in private/ (not here)")
def test_the_viewer_carries_none_of_the_mappers_evidence_nor_the_cameras_guide(built_public_viewer):
    """Where the mapper's private files are here: no text of the evidence file, nor of the camera's In-Camera Guide read
    off it (private/help/), is in the viewer's data unless the public definition has it too."""
    out_dir, _ = built_public_viewer
    said = (out_dir / "data" / f"{A1}.js").read_text(encoding="utf-8")
    public = definitions.path(A1).read_text(encoding="utf-8")

    def values(x):
        if isinstance(x, str):
            yield x
        elif isinstance(x, dict):
            for v in x.values():
                yield from values(v)
        elif isinstance(x, list):
            for v in x:
                yield from values(v)
    private = [json.loads(definitions.evidence_path(definitions.path(A1)).read_text(encoding="utf-8"))]
    sony = pv.help_files.PRIVATE / pv.help_files.name(definitions.load_public(A1))
    if sony.exists():
        private.append(json.loads(sony.read_text(encoding="utf-8"))["settings"])
    found = {s for p in private for s in values(p) if len(s) >= 16 and json.dumps(s, ensure_ascii=False)[1:-1] in said
             and json.dumps(s)[1:-1] not in public and s not in public}
    assert found == set()


def test_the_viewer_is_the_same_built_from_the_public_files_alone(tmp_path, built_public_viewer):
    """CI's clone has no private/ and no runs/: the viewer built from a copy of the files a commit holds (no private/,
    no runs/) is byte for byte the one built here, the folder and the single file, and a second build changes nothing."""
    if shutil.which("git") is None:
        pytest.skip("git is not installed")
    here_dir, here_single = built_public_viewer
    listed = subprocess.run(["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", "kit/camkit",
                             "kit/tools/proof_viewer.py", "kit/tools/viewer_pack.py", "kit/tools/viewer_public.py",
                             "kit/tools/proof_viewer.html", "editor/definitions", "data", "mkdocs.yml"],
                            cwd=ROOT, capture_output=True, check=True, timeout=60).stdout.decode("utf-8").split("\0")
    clone = tmp_path / "clone"
    for rel in filter(None, listed):
        if (ROOT / rel).is_file():
            (clone / rel).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(ROOT / rel, clone / rel)
    assert not (clone / "private").exists() and not (clone / "runs").exists()
    env = {k: v for k, v in os.environ.items() if not k.startswith("CAMSET_")}

    def build(root: Path, *args) -> None:
        r = subprocess.run([sys.executable, str(root / "kit" / "tools" / "proof_viewer.py"), "--public", *args], cwd=root,
                           env=env, capture_output=True, text=True, timeout=180)
        assert r.returncode == 0, r.stderr
    build(clone, "--out", str(tmp_path / "there"))
    build(clone, "--single", "--out", str(tmp_path / "there.html"))
    assert outputs(here_dir) == outputs(tmp_path / "there")
    assert set(outputs(here_dir)) == {"index.html"} | {f"data/{p.stem}.js" for p in (clone / "editor" / "definitions").glob("*.json")}
    assert here_single.read_bytes() == (tmp_path / "there.html").read_bytes()


def test_a_definition_names_only_a_sample_beside_it_and_a_cameras_key(tmp_path, monkeypatch):
    """The page publishes the sample a definition names: one that reaches out of the definition's folder is refused,
    nothing written; so is a definition whose model and firmware make no camera's key (it names a data script, and the
    page's script holds it); a key is written into a script as page_json writes text, so no text ends the script."""
    defs = two_definitions(tmp_path)
    monkeypatch.setattr(definitions, "DIR", defs)
    (tmp_path / "outside").mkdir()
    (tmp_path / "outside" / "secret.bin").write_bytes(b"secret")
    other = json.loads((defs / f"{OTHER}.json").read_text(encoding="utf-8"))
    for name in ("../outside/secret.bin", str(tmp_path / "outside" / "secret.bin"), "sub/x.DAT"):
        (defs / f"{OTHER}.json").write_text(json.dumps({**other, "camera": {**other["camera"], "sample": name}}), encoding="utf-8")
        with pytest.raises(SystemExit) as e:
            public_build(tmp_path / "site")
        assert "is not a file beside it" in str(e.value) and not (tmp_path / "site").exists()
    bad = json.loads(json.dumps(other))
    bad["layouts"][0]["model"] = "X</script><script>alert(1)//"
    (defs / f"{OTHER}.json").write_text(json.dumps(bad), encoding="utf-8")
    with pytest.raises(SystemExit) as e:
        public_build(tmp_path / "site")
    assert "not a camera's key" in str(e.value) and not (tmp_path / "site").exists()
    assert "</script" not in pv.data_script("a</script>b", {"t": "</script>"})


def test_the_folders_old_data_goes_and_a_wrong_out_is_refused(own_viewer, monkeypatch):
    """A camera no longer among the definitions loses its data script on the next build (only files named as the build
    names them, never a folder so named); a link where a page or a data script goes is replaced, never followed to the
    file it points at; a data folder that is a link is refused; --out a file without --single, a folder with it, the
    repository or a place in it but under site/ are refused in plain words, nothing written."""
    viewer = own_viewer
    monkeypatch.setattr(definitions, "DIR", viewer / "definitions")
    data = viewer / "site" / "data"
    (data / "ILCE-9M3_fw1.00.js").write_text("old", encoding="utf-8")
    (data / "notes.js").write_text("someone's", encoding="utf-8")
    (data / "ILCE-9M2_fw2.00.js").mkdir()
    outside = viewer / "outside.txt"
    outside.write_text("not the viewer's", encoding="utf-8")
    try:
        (data / f"{A1}.js").unlink()
        os.symlink(outside, data / f"{A1}.js")
        (viewer / "site" / "index.html").unlink()
        os.symlink(outside, viewer / "site" / "index.html")
        linked = True
    except (OSError, NotImplementedError):          # Windows without the right to make links
        linked = False
    public_build(viewer / "site")
    assert sorted(p.name for p in data.iterdir()) == sorted([f"{A1}.js", f"{OTHER}.js", "notes.js", "ILCE-9M2_fw2.00.js"])
    assert outside.read_text(encoding="utf-8") == "not the viewer's"
    if linked:
        assert not (data / f"{A1}.js").is_symlink() and not (viewer / "site" / "index.html").is_symlink()
        assert data_scripts((data / f"{A1}.js").read_text(encoding="utf-8"))[A1]["camera"] == A1
        (viewer / "site2").mkdir()
        os.symlink(viewer / "elsewhere", viewer / "site2" / "data", target_is_directory=True)
        with pytest.raises(SystemExit) as e:
            public_build(viewer / "site2")
        assert "is a link" in str(e.value) and not (viewer / "site2" / "index.html").exists()
    for args in (["--public", "--out", str(viewer / "camset-viewer.html")], ["--public", "--single", "--out", str(viewer / "site")]):
        r = run(*args)
        assert r.returncode == 2 and "Traceback" not in r.stderr and ("is a file" in r.stderr or "is a folder" in r.stderr), r.stderr
    for out in (".", "data", "editor/definitions", "site", "kit/x.html"):
        r = subprocess.run([sys.executable, str(TOOL), "--public", "--out", out] + (["--single"] if out.endswith(".html") else []),
                           capture_output=True, text=True, timeout=60, cwd=ROOT)
        said = "give a folder inside site/, such as site/viewer" if out == "site" else "inside the repository"
        assert r.returncode == 2 and said in r.stderr and "Traceback" not in r.stderr, (out, r.stderr)
    assert pv.out_refused(str(ROOT / "site" / "viewer"), False) is None and pv.out_refused(str(ROOT / "site" / "camset-viewer.html"), True) is None
    assert pv.out_refused(str(viewer / "anywhere"), False) is None
    assert "give a folder inside site/, such as site/viewer" in pv.out_refused(str(ROOT / "site"), False)


def test_the_out_guard_knows_the_clone_however_a_path_spells_it(tmp_path):
    """The repository is told by what it is on disk, not how --out spells it: in another case where the disk ignores
    case, through a link to the clone, refused as the clone itself is; site/viewer there accepted, site/ itself not."""
    alt = ROOT.parent / ROOT.name.swapcase()
    spellings = [ROOT]
    if alt != ROOT and alt.exists() and os.path.samefile(alt, ROOT):          # a disk that ignores case (macOS, Windows)
        spellings.append(alt)
    try:
        os.symlink(ROOT, tmp_path / "clone", target_is_directory=True)
        spellings.append(tmp_path / "clone")
    except (OSError, NotImplementedError):          # Windows without the right to make links
        pass
    for root in spellings:
        for out in ("", "data", "editor/definitions", "kit/tools"):
            assert "inside the repository" in (pv.out_refused(str(root / out), False) or ""), (root, out)
        assert "give a folder inside site/" in pv.out_refused(str(root / "site"), False), root
        assert pv.out_refused(str(root / "site" / "viewer"), False) is None, root


def test_the_out_guard_takes_site_only_as_a_folder_of_its_own(tmp_path, monkeypatch):
    """site/ is the exception only where it is a folder of the clone's own, or a link out of the clone: a site/ that is
    a link into it (to data/, to the clone itself) is refused as the folder it points at; a site/ not made yet is taken
    only as "site", the name .gitignore covers. On a made-up clone, so the repository's own site/ is never touched."""
    clone = tmp_path / "clone"
    (clone / "data").mkdir(parents=True)
    (tmp_path / "away").mkdir()
    monkeypatch.setattr(pv, "ROOT", clone)
    assert pv.out_refused(str(clone / "site" / "viewer"), False) is None, "site/ not made yet"
    assert "spell it site/, in lower case" in pv.out_refused(str(clone / "SITE" / "viewer"), False)
    assert "give a folder inside site/" in pv.out_refused(str(clone / "site"), False)
    try:
        for target, ok in ((clone / "data", False), (clone, False), (tmp_path / "away", True)):
            if (clone / "site").is_symlink():
                (clone / "site").unlink()
            os.symlink(target, clone / "site", target_is_directory=True)
            said = pv.out_refused(str(clone / "site" / "viewer"), False)
            assert (said is None) if ok else "inside the repository" in said, (target, said)
    except (OSError, NotImplementedError):          # Windows without the right to make links
        pytest.skip("links cannot be made here")
    assert pv.out_refused(str(clone / "site"), False) is not None, "the linked site's own folder is no place for the page either"


@pytest.mark.parametrize("args", [["--single", "--out", "x.html"], ["--public"], ["--public", "--values", "x.DAT", "--out", "x"],
                                  ["--public", "--pack", "--out", "x"], ["--public", "--definition", A1, "--out", "x"]])
def test_the_public_viewer_refuses_what_does_not_go_with_it(args, tmp_path):
    r = subprocess.run([sys.executable, str(TOOL), *args], capture_output=True, text=True, timeout=60, cwd=tmp_path)
    assert r.returncode == 2 and not any(tmp_path.iterdir()), r.stderr


def golden_flat(rows, beside: dict, names: dict, in_menu, depth: int = 0, out=None, recurse: bool = True) -> list:
    """A group's nodes as the editor's golden file's lines: a row by its keys (in one of the camera's menus, with its
    title last where that menu titles it otherwise than its setting), a heading by its label, a two-pane screen's row by
    the index the editor's own layout gave it, and a camera menu row a settings file does not hold (a record-less node
    badged "Camera only") by its no_record line, its label and depth (no `at`: the golden holds no more, its counter
    living in the definition's menu array). Pass `recurse=False` for the group's resting top level (`page_lines`). The
    choices shown beside a row's options (its first kids, an option's heading each) are left out, as the golden file
    leaves them out; so are a screen's rail panes and also-kept records, which its one line stands for and the page
    draws from it (menu_rows.lay_out's ("screen", index, depth), its members no lines of their own); so is a mode line,
    which the golden file has none of, a menu's rows being that menu's alone (decision 28)."""
    out = [] if out is None else out
    for x in rows:
        if x.get("screen") is not None:
            out.append(["screen", x["screen"], depth])
            continue
        recs = x.get("recs") or []
        if not recs and x.get("icon") == menu_rows.CAMERA_ONLY:
            out.append(["no_record", x["l"], depth])
            continue
        titled = [x["l"]] if in_menu and recs and x["l"] != names[recs[0]] else []
        out.append(["row", recs, depth] + titled if recs else ["heading", x["l"], depth])
        if recurse:
            golden_flat((x.get("kids") or [])[beside.get(recs[0], 0) if recs else 0:], beside, names, in_menu, depth + 1, out, recurse=True)
    return out


def test_the_menus_are_the_editors_and_the_expert_one(viewer):
    """The viewer's menus are the editor's (camkit.menu_rows, the live settings without the Expert ones, the same
    entries, groups and lines the editor's test writes): where the definition lists the camera's menus, EVERY one of
    them, each as the editor lays it out for the live settings saved in the golden's mode and each its own row set the
    page switches between (decision 28), the one the page starts on named so on it (menu_name); its Expert menu every
    setting; a definition that places none has no entry for what the menus do not hold, as in the editor."""
    data = data_scripts((viewer / "camset-viewer.html").read_text(encoding="utf-8"))[A1]
    doc = definitions.load_public(A1)
    by = {s["key"]: s for s in doc["settings"]}
    is_hidden = lambda k: bool(by[k].get("expert") or by[k].get("area") != "global")
    golden = json.loads((ROOT / "editor" / "tests" / "data" / f"menu_{A1}.json").read_text(encoding="utf-8"))
    blocks = golden["menus"] if "menus" in golden else [{"menu": None, "mode": None, "entries": golden["entries"]}]
    assert data["menu_name"] == blocks[0]["menu"]
    assert data["menu_names"] == [b["menu"] for b in golden.get("menus") or []]
    menus = menu_rows.menu_list(doc)
    # Default expert=False public_menu matches golden verbatim; data["menus"] includes hidden records in place and
    # matches golden once hidden records (expert / set:) are stripped.
    def strip_hidden_tabs(tabs: list, screen_idx_map: dict | None = None) -> list:
        def strip_nodes(nodes: list, tab_name: str, group_name: str) -> list:
            out = []
            for x in nodes:
                recs = [k for k in x.get("recs", []) if not is_hidden(k)]
                subs = [{"name": s["name"], "keys": ks}
                        for s in x.get("subs", []) if (ks := [k for k in s["keys"] if not is_hidden(k)])]
                kids = strip_nodes(x.get("kids", []), tab_name, group_name)
                had_any = bool(x.get("recs") or x.get("subs") or x.get("kids"))
                if had_any and not (recs or subs or kids):
                    continue
                y = {k: v for k, v in x.items() if k != "id"}
                if y.get("l", "").startswith(menu_rows.ALSO_KEPT) and kids:
                    y["l"] = f"{menu_rows.ALSO_KEPT} ({len(kids)})"
                if recs:
                    y["recs"] = recs
                else:
                    y.pop("recs", None)
                if subs:
                    y["subs"] = subs
                else:
                    y.pop("subs", None)
                if kids:
                    y["kids"] = kids
                else:
                    y.pop("kids", None)
                    if y.get("screen") is None:
                        y.pop("single", None)
                if y.get("screen") is not None and recs and screen_idx_map is not None:
                    idx = screen_idx_map.get((tab_name, group_name, recs[0]))
                    if idx is not None:
                        y["screen"] = idx
                out.append(y)
            return out
        out = []
        for t in tabs:
            gs = []
            for g in t["groups"]:
                rows = strip_nodes(g["rows"], t["tab"], g["name"])
                extra = [k for k in g.get("extra", []) if not is_hidden(k)]
                if rows or extra:
                    gs.append({**g, "rows": rows, "extra": extra})
            if gs:
                out.append({**t, "groups": gs})
        return out

    names = {s["key"]: s["name"] for s in doc["settings"]}
    menu, expert_tabs = menu_rows.Menu(doc), {x["tab"] for x in data["menu_expert"]}
    raw_sets = {b["name"]: b["tabs"] for b in data["menus"]} if menus else {None: data["menu"]}
    raw_defaults = {m["name"]: pv.public_menu(doc, cam_menu=m) for m in menus} if menus else {None: pv.public_menu(doc)}
    for blk in blocks:
        entries, where = blk["entries"], blk["menu"] or "the one Menu"
        listed = ([s for s in menu.listed(blk["menu"], blk["mode"]) if s.get("area") == "global" and not s.get("expert")]
                  if blk["menu"] else menu_rows.shown(doc))
        beside = {s["key"]: len(dict.fromkeys(o for _, o in menu.beside(s, listed))) for s in listed}
        group_rows = {
            (entry, name): rows
            for entry, settings in menu.entries(listed, in_menu=bool(blk["menu"]))
            for name, fam, rows in menu.groups(entry, settings)
            if not fam
        }
        screen_idx_map = {
            (entry, g_name, s["key"]): idx
            for (entry, g_name), rows in group_rows.items()
            for idx, r in enumerate(rows)
            for s in r
        }
        tabs = strip_hidden_tabs(raw_sets[blk["menu"]], screen_idx_map)
        default_tabs = strip_hidden_tabs(raw_defaults[blk["menu"]], screen_idx_map)
        assert tabs == default_tabs, blk["menu"]
        assert [t["tab"] for t in tabs][:len(entries)] == [e["entry"] for e in entries], where
        assert expert_tabs >= {t["tab"] for t in tabs}, where
        for t, e in zip(tabs, entries, strict=False):
            assert [g["name"] for g in t["groups"]] == [g["group"] for g in e["groups"]], f"{where} > {t['tab']}"
            for g, want in zip(t["groups"], e["groups"], strict=True):
                if want["family"]:
                    assert {k for x in g["rows"] for sub in x["subs"] for k in sub["keys"]} == set(want["keys"]), g["name"]
                    continue
                top_lines = golden_flat(g["rows"], beside, names, blk["menu"], recurse=False)
                if g["extra"]:
                    top_lines.append(["more"])
                more = [k for ln in want["lines"][want["lines"].index(["more"]) + 1:] for k in ln[1]] if ["more"] in want["lines"] else []
                assert top_lines == [ln for ln in want["lines"] if not (ln[0] == "row" and ln[1] and ln[1][0] in more)], \
                    f"{where} > {t['tab']} > {g['name']}"
                rows = group_rows[(t["tab"], g["name"])]
                lead = next((r[0] for r in rows if menu_rows.placed(r[0])), None)
                gm = [m for m in doc.get("menu") or []
                      if m.get("tab") == (menu_rows.camera_tab(lead) if lead is not None else t["tab"])
                      and m.get("group") == (menu_rows.camera_group(lead) if lead is not None else g["name"])]
                full_want, extra_want, in_more = [], [], False
                for ln in menu_rows.lay_out(rows, menu=gm):
                    if ln[0] == "mode":
                        continue
                    if ln[0] == "more" or in_more:
                        in_more = True
                        if ln[0] == "row":
                            extra_want.extend(y["key"] for y in rows[ln[1]])
                        continue
                    if ln[0] in ("heading", "screen", "no_record"):
                        full_want.append([ln[0], ln[1], ln[2]])
                    elif ln[0] == "row":
                        row_keys = [y["key"] for y in rows[ln[1]]]
                        titled = [rows[ln[1]][0]["name"]] if blk["menu"] and rows[ln[1]][0]["name"] != names[row_keys[0]] else []
                        full_want.append(["row", row_keys, ln[2]] + titled)
                assert golden_flat(g["rows"], beside, names, blk["menu"], recurse=True) == full_want, f"{where} > {t['tab']} > {g['name']} (full)"
                assert g["extra"] == extra_want, f"{where} > {t['tab']} > {g['name']} (extra)"
                if more:
                    assert g["extra"] == more, f"{t['tab']} > {g['name']}"
    bare = json.loads(json.dumps(doc))
    for s in bare["settings"]:
        for f in ("row", "row_at", "under_option", "row_tab", "row_group", "row_mode"):
            s.pop(f, None)
    menu = pv.public_menu(bare)
    assert "Not in the menus" not in [t["tab"] for t in menu] and all(not g["rows"] or all("kids" not in x for x in g["rows"]) for t in menu for g in t["groups"])


TRIAL = """
const B = DEFS[0].file;
const bytes = (k) => { const s = Buffer.from(FILES[k], "base64"); return s.buffer.slice(s.byteOffset, s.byteOffset + s.length); };
const said = (k, cams) => { try { const g = readByTrial(bytes(k), cams); return [g.cam && g.cam.key, g.how, g.model, g.fw, g.via ? g.via.key : null, g.f.sections.length]; }
  catch (e) { return ["refused", !!e.matched, e.message, !!e.olderFormat]; } };
const VIEWER = { cameras: DEFS };
const el = (tag, attrs = {}, ...kids) => ({ tag, attrs, kids });
const olderUnreadable = (() => { try { readByTrial(bytes("older"), DEFS); return null; } catch (e) { return unreadable(e, "OLD.DAT").kids.join(""); } })();
const olderParse = (() => { try { parseCamset(bytes("older"), B); return null; } catch (e) { return [e.message, !!e.olderFormat]; } })();
const two = [...DEFS, { key: "ILCE-1M2_fw3.00", model: "ILCE-1M2", firmware: "3.00", file: B }];
console.log(JSON.stringify({ sample: said("sample", DEFS), near: said("near", DEFS), other: said("other", DEFS), foreign: said("foreign", DEFS),
  garbage: said("garbage", DEFS), older: said("older", DEFS), older_unreadable: olderUnreadable, older_parse: olderParse,
  damaged: said("damaged", DEFS), short: said("short", DEFS), none: said("none", DEFS),
  near_of_two: said("near", two), tie: said("tie", two), exact_of_two: said("old", two), utf8: said("utf8", DEFS), lossy: said("lossy", DEFS),
  bom: said("bom", DEFS) }));
"""


def sample_files(**more) -> dict:
    """The files the page's tests open: the sample, and files made from it."""
    good = SAMPLE.read_bytes()
    return {"sample": good, "near": made_file(fw=(3, 1)), "other": made_file("ILCE-7M4", (3, 0)), "foreign": made_file("ILCE-0X0"),
            "garbage": b"not a settings file " * 40, "older": b"SON?!" + b"\x00" * 9211,
            "damaged": good[:5000] + bytes([good[5000] ^ 0xFF]) + good[5001:],
            "short": good[:4000], "tie": made_file(fw=(3, 50)), "old": made_file(fw=(3, 0)), "none": reframed(lambda i, recs: None),
            "utf8": made_file("ILCE-Ä1".encode()), "lossy": made_file(b"ILCE-\xff\xfe"), "bom": made_file(b"\xef\xbb\xbfILCE-1M2"), **more}


@needs_node
def test_a_file_finds_its_definition_as_the_editor_picks_it(viewer):
    """The page's own trial reading (the editor's Definitions::open and pick, editor/src/schema.rs): a file of a
    definition's model and firmware takes it; another firmware of a model the nearest one (3.01: 3.00; 3.50, as near to
    both, the newer); a model no definition covers is read with the first block that frames it and named by nothing; a
    file no block's magic fits is no settings file, one that fits but does not frame is damaged, and so is one framed
    with no section; the header's text is UTF-8, a byte that is none the replacement character (from_utf8_lossy)."""
    cams = page_data_of(viewer / "site" / "index.html")["viewer"]["cameras"]
    code = (f"const DEFS = {json.dumps(cams)};\nconst FILES = {json.dumps({k: base64.b64encode(v).decode() for k, v in sample_files().items()})};\n"
            + page_line("sameBlock") + page_line("fwNumber")
            + "".join(page_function(n) for n in ("own", "peekRange", "peekText", "decodeFirmware", "peekFirmware", "magicMatches", "pickCamera", "readByTrial",
                                                 "placeOf", "checksumOf", "parseCamset", "unreadable")) + TRIAL)
    (viewer / "trial.js").write_text(code, encoding="utf-8")          # too long for a command line
    r = subprocess.run(["node", str(viewer / "trial.js")], capture_output=True, text=True, timeout=60)
    assert r.returncode == 0, r.stderr
    got = json.loads(r.stdout)
    assert got["sample"] == [A1, "exact", "ILCE-1M2", "4.00", None, 13]
    assert got["near"] == [A1, "near", "ILCE-1M2", "3.01", None, 13]
    assert got["other"] == [OTHER, "exact", "ILCE-7M4", "3.00", None, 13]
    assert got["foreign"] == [None, "none", "ILCE-0X0", "4.00", A1, 13], "read with the a1 II's block, nothing named"
    assert got["garbage"][:2] == ["refused", False] and got["damaged"][:2] == ["refused", True] and got["short"][:2] == ["refused", True]
    assert got["older"][:2] == ["refused", False] and got["older"][3] is True and "older unnumbered format (SON?!)" in got["older"][2]
    assert "OLD.DAT:" in got["older_unreadable"] and "older unnumbered format (SON?!)" in got["older_unreadable"]
    assert got["older_parse"][1] is True and "older unnumbered format (SON?!)" in got["older_parse"][0]
    assert got["none"][:3] == ["refused", True, "it holds no section of settings"]
    assert got["near_of_two"][:2] == ["ILCE-1M2_fw3.00", "near"] and got["tie"][:2] == [A1, "near"]
    assert got["exact_of_two"][:2] == ["ILCE-1M2_fw3.00", "exact"]
    assert got["utf8"][2] == "ILCE-Ä1" and got["lossy"][2] == "ILCE-\ufffd\ufffd"
    assert got["bom"][:3] == [None, "none", "\ufeffILCE-1M2"], "a byte-order mark kept, as the editor's from_utf8_lossy keeps it"


# what kit/tests/page_harness.js's made-up DOM lacks for the viewer: base64, session storage (STORAGE: kept, or off: every
# call throws), a canvas, the pixel ratio, a select's options, a location.assign that only notes where the page would go,
# and a document.head that loads a camera's data script from DATA_SCRIPTS (or fails it)
VIEWER_PREFIX = """
const B64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
window.atob = (s) => { let out = "", buf = 0, n = 0; for (const c of s.replace(/=+$/, "")) { buf = ((buf << 6) | B64.indexOf(c)) & 0xffffff; n += 6; if (n >= 8) { n -= 8; out += String.fromCharCode((buf >> n) & 255); } } return out; };
window.btoa = (s) => { let out = ""; for (let i = 0; i < s.length; i += 3) { const t = (s.charCodeAt(i) << 16) | ((s.charCodeAt(i + 1) || 0) << 8) | (s.charCodeAt(i + 2) || 0);
  out += B64[t >> 18 & 63] + B64[t >> 12 & 63] + (i + 1 < s.length ? B64[t >> 6 & 63] : "=") + (i + 2 < s.length ? B64[t & 63] : "="); } return out; };
const SS = new Map();
window.sessionStorage = STORAGE ? { getItem: (k) => (SS.has(k) ? SS.get(k) : null), setItem: (k, v) => SS.set(k, String(v)), removeItem: (k) => SS.delete(k) }
  : { getItem() { throw new Error("off"); }, setItem() { throw new Error("off"); }, removeItem() { throw new Error("off"); } };
window.devicePixelRatio = 1;
__Element.prototype.getContext = () => new Proxy({}, { get: (t, k) => (k in t ? t[k] : () => {}) });
Object.defineProperty(__Element.prototype, "options", { get() { return this.children; } });
window.__went = [];
location.assign = (u) => window.__went.push(u);
location.replace = () => {};
history.pushState = () => {};
window.__loaded = [];
document.head = { append(s) { setTimeout(() => { window.__loaded.push(s.src); if (DATA_SCRIPTS[s.src] === undefined) { s.onerror(); return; } eval(DATA_SCRIPTS[s.src]); s.onload(); }, 0); } };
"""

# what the page shows once drawn, and what it does with each file opened then
VIEWER_LOOK = """
const bytes = (k) => { const s = atob(FILES[k]); const u = new Uint8Array(s.length); for (let i = 0; i < s.length; i++) u[i] = s.charCodeAt(i); return u.buffer; };
const look = () => ({ camera: DATA.camera, foreign: !!DATA.foreign, draft: !!DATA.draft, file: $("file").textContent, title: $("file").title, notice: $("notice").textContent,
  intro: $("notice").classList.contains("intro"), msg: $("mainmsg").textContent, cams: $("camera").children.map((o) => o.textContent),
  tabs: $("tabs").children.map((li) => li.textContent), detail: $("dbody").textContent, records: Object.keys(R).length, open: $("openfile").textContent,
  privacy: $("privacy").textContent, ready: !$("mainfile").disabled, expert: $("expert").getAttribute("aria-pressed"), expert_text: $("expert").textContent,
  menu_btns: [...$("menus").querySelectorAll("button")].map((b) => b.textContent), menus_hidden: $("menus").hidden, loaded: [...window.__loaded],
  mtitle: $("mtitle").textContent, mnote: $("mnote").hidden ? "" : $("mnote").textContent });
const out = look();
out.hidden_on = (() => {
  $("expert").click();
  const res = {
    pressed: $("expert").getAttribute("aria-pressed"),
    tabs: $("tabs").children.map((li) => li.textContent),
    menu_btns: [...$("menus").querySelectorAll("button")].map((b) => b.textContent),
    menus_hidden: $("menus").hidden,
    mtitle: $("mtitle").textContent,
    mnote: $("mnote").hidden ? "" : $("mnote").textContent,
    badges: $("ilist").querySelectorAll(".rowbadge").map((b) => b.textContent),
  };
  const expKey = Object.keys(R).find((k) => R[k].x);
  if (expKey) {
    openInMenu(expKey);
    res.internal_badges = $("ilist").querySelectorAll(".rowbadge").map((b) => b.textContent);
    res.internal_detail = $("dbody").textContent;
  }
  const allTabBtn = $("tabs").querySelectorAll("button").find((b) => b.textContent.startsWith("All settings"));
  if (allTabBtn) {
    allTabBtn.click();
    const freshAll = $("tabs").querySelectorAll("button").find((b) => b.textContent.startsWith("All settings"));
    res.all_tab_active = freshAll ? freshAll.getAttribute("aria-current") : "missing";
  }
  $("expert").click();
  return res;
})();
setMode("layout");
out.layout = $("tree").textContent + $("cmp-show").textContent + $("cmp-with").textContent;
out.about = $("hbody").textContent;
setMode("menu");
out.tries = {};
for (const k of OPEN) {
  window.__went.length = 0;
  openInViewer(bytes(k), k + ".DAT");
  out.tries[k] = { msg: $("mainmsg").textContent, went: [...window.__went], kept: STORAGE && SS.has("camset-viewer-file"), after: look() };
  if (STORAGE) SS.clear();
  if (out.tries[k].after.foreign) { setMode("layout"); out.tries[k].layout = $("tree").textContent; setMode("menu"); }
}
console.log(JSON.stringify(out));
"""


def viewer_look(page: Path, files: dict, carried: str = None, open_: tuple = (), storage: bool = True, data: bool = True,
                look: str = None, camera: str | None = None, data_scripts: dict | None = None) -> dict:
    """A viewer's page run whole under node in the made-up DOM of kit/tests/page_harness.js: the folder's page (its
    cameras' data scripts loaded as the page asks for them, or failing when `data` is false) or the single file,
    started as after a file `carried` was opened before (in this tab's session storage), then each of `open_` opened:
    what VIEWER_LOOK (or `look`) finds, or {"failed", "body"} when the page stopped."""
    html = page.read_text(encoding="utf-8")
    start = html.index('<script type="module">') + len('<script type="module">')
    run = Path(tempfile.mkdtemp(prefix="node_", dir=page.parent))
    inline = "".join(m.group(1) for m in re.finditer(r"<script>\n(.*?)</script>", html, re.S))
    if data_scripts is not None:
        scripts = data_scripts
    elif data and (page.parent / "data").is_dir():
        scripts = {f"data/{p.name}": p.read_text(encoding="utf-8") for p in sorted((page.parent / "data").glob("*.js"), key=lambda p: p.name)}
    else:
        scripts = {}
    search_set = f"location.search = '?camera=' + encodeURIComponent({json.dumps(camera)});\n" if camera else ""
    keep = (f"sessionStorage.setItem('camset-viewer-file', JSON.stringify({{ name: '{carried}.DAT', b64: FILES['{carried}'] }}));\n" if carried else "")
    (run / "index.html").write_text(html, encoding="utf-8")          # the harness gives each element its tag from it
    (run / "app.js").write_text(f"const STORAGE = {json.dumps(storage)}, DATA_SCRIPTS = {json.dumps(scripts)}, OPEN = {json.dumps(list(open_))};\n"
                                + VIEWER_PREFIX + search_set + f"const FILES = {json.dumps({k: base64.b64encode(v).decode() for k, v in files.items()})};\n"
                                + keep + inline + "globalThis.__run = (async () => { try {\n" + html[start:html.rindex("</script>")] + "\n" + (look or VIEWER_LOOK)
                                + "\n} catch (e) { console.log(JSON.stringify({ failed: String(e && e.message), body: document.body.textContent })); } })();\n",
                                encoding="utf-8")
    (run / "test.js").write_text("__run", encoding="utf-8")
    r = subprocess.run(["node", str(ROOT / "kit" / "tests" / "page_harness.js"), str(run / "app.js"), str(run / "test.js")],
                       capture_output=True, text=True, timeout=120)
    assert r.returncode == 0, r.stderr
    return json.loads(r.stdout)


# node tests share module-level needs_node (fail rather than silently skip when CI=true)


@needs_node
def test_the_viewer_starts_on_the_first_camera_with_its_sample_and_the_editors_menu(viewer):
    """The page run whole (node, a made-up DOM): it loads the first camera's data script when it starts, shows its
    sample, said to be a sample and not the visitor's camera (the caveat on hover), a sentence for whoever arrives
    cold, its one action, and that a file never leaves the computer; its menu the editor's default one until Expert is
    on; a file no definition here describes is refused naming the cameras it knows, and one of the other camera starts
    the page again with that camera, the file kept in this tab."""
    first = viewer_look(viewer / "site" / "index.html", sample_files(), open_=("garbage", "damaged", "other"))
    assert first["loaded"] == [f"data/{A1}.js"] and first["camera"] == A1 and first["ready"] and first["records"] > 1000
    assert "showing a sample, not your camera" in first["file"] and "Initialize does not reset every record" in first["title"]
    assert first["intro"] and first["notice"].startswith("See what is in a Sony camera settings file (CAMSET*.DAT), every setting by name.")
    assert "ILCE-1M2 · α1 II sample is shown until you open your own file, which stays on your computer" in first["notice"]
    assert first["cams"] == ["ILCE-1M2 · α1 II, firmware 4.00", "ILCE-7M4 · made up, firmware 3.00"]
    assert first["open"] == "Open your settings file…" and first["privacy"] == "read in this browser, never sent anywhere"
    golden = json.loads((ROOT / "editor" / "tests" / "data" / f"menu_{A1}.json").read_text(encoding="utf-8"))
    entries = golden["menus"][0]["entries"] if "menus" in golden else golden["entries"]          # the first camera menu's
    assert first["tabs"][0].startswith("Main") and first["tabs"][1].startswith("My Menu")
    assert first["tabs"][-2].startswith("All settings") and first["tabs"][-1].startswith("Memories ")
    got_entries = [t.split("(")[0] for t in first["tabs"] if not t.startswith(("All settings(", "Main(", "My Menu(", "Memories "))]
    assert got_entries == [e["entry"] for e in entries]
    assert first["expert"] == "false" and first["expert_text"].startswith("Show hidden (+")
    assert first["menu_btns"] == ["Still", "Movie", "S&Q"] and not first["menus_hidden"]
    hon = first["hidden_on"]
    assert hon["pressed"] == "true" and hon["tabs"] != first["tabs"]
    assert hon["menu_btns"] == ["Still", "Movie", "S&Q"] and not hon["menus_hidden"]
    assert "Internal" in hon["internal_badges"] and "Internal record (hidden by default)" in hon["internal_detail"]
    assert hon["all_tab_active"] == "true" and hon["mnote"] == ""
    menus = [m["menu"] for m in golden.get("menus") or []]
    if menus:
        assert first["mtitle"] == f"{menus[0]} menu" and first["mnote"] == ""
    else:
        assert first["mtitle"] == "Menu" and first["mnote"] == ""
    assert "exist only for whoever mapped the camera with Camset's kit" in first["detail"]
    assert first["tries"]["garbage"]["msg"] == ("garbage.DAT: this is not a settings file this viewer can read: it reads files laid out like "
                                                "those of the cameras it knows (ILCE-1M2 · α1 II, firmware 4.00; ILCE-7M4 · made up, firmware 3.00).")
    assert first["tries"]["damaged"]["msg"].endswith("Copy it from the card again.") and "0x" not in first["tries"]["damaged"]["msg"]
    assert first["tries"]["other"]["went"] == [f"?camera={OTHER}"] and first["tries"]["other"]["kept"]


@needs_node
def test_draft_definition_viewer_shows_draft_status_and_never_claims_proved(tmp_path, monkeypatch):
    """Firmware-extracted unverified Draft definitions (provenance.evidence_tier == 'unverified') never claim
    'Proved on the camera' in the definition viewer, and show Draft badges and notices everywhere."""
    defs = tmp_path / "definitions"
    defs.mkdir()
    doc = definitions.load_public(A1)
    doc["provenance"] = {"evidence_tier": "unverified", "method": "firmware_extraction"}
    for s in doc["settings"]:
        if s.get("proved"):
            s["proved"] = {**s["proved"], "evidence_tier": "unverified"}
    (defs / f"{A1}.json").write_text(json.dumps(doc), encoding="utf-8")
    shutil.copy(SAMPLE, defs / SAMPLE.name)

    with pytest.MonkeyPatch.context() as mp:
        mp.setattr(definitions, "DIR", defs)
        mp.setattr(pv, "RUN_ROOT", None)
        data = pv.public_data(definitions.load_public(A1), defs / f"{A1}.json")
        cam = pv.viewer_camera(definitions.load_public(A1), data)
        assert data["draft"] is True and cam["draft"] is True
        assert sum(1 for r in data["records"].values() if r.get("proved")) == 0
        assert all("pv" not in r for r in data["records"].values())
        public_build(tmp_path / "site")

    got = viewer_look(tmp_path / "site" / "index.html", {"sample": SAMPLE.read_bytes()}, open_=("sample",))
    assert got["draft"] is True
    assert "Draft" in got["file"] and got["cams"] == ["ILCE-1M2 · α1 II, firmware 4.00 (Draft)"]
    assert not got["intro"] and got["notice"].startswith("Draft definition: extracted from camera firmware")
    assert "Draft (extracted from firmware, not proved on a camera)" in got["detail"]
    assert "Proved on the camera" not in got["detail"]
    assert "✓ proved" not in got["detail"]
    assert "exist only for whoever mapped the camera" not in got["detail"]
    after_open = got["tries"]["sample"]["after"]
    assert "Draft definition: extracted from firmware" in after_open["notice"]
    assert "Proved on the camera" not in after_open["detail"]


@needs_node
def test_the_viewer_shows_a_file_of_another_firmware_and_one_no_definition_describes(viewer):
    """A file of another firmware is read with the nearest definition under a standing notice naming both; one of the
    other camera starts with that camera; a file of a model no definition covers shows its structure, read with the
    a1 II's file layout which fits it (as the notice and the layout's About say), its sections as sections, no name of
    any definition's and no fact of the a1 II's block (its video system), the Menu a panel listing the cameras the
    viewer knows; a model text that is a JavaScript word or empty, and a memory set shorter than its base, are shown
    the same, not a crash."""
    files = sample_files(proto=made_file("__proto__"), ctor=made_file("constructor"), blank=made_file(""),
                       shorter=BLOCK.with_text(reframed(lambda i, recs: recs[:-3] if i == 2 else recs), "model", "ILCE-0X0"))
    files["shorter"] = BLOCK.sealed(files["shorter"])
    near = viewer_look(viewer / "site" / "index.html", files, "near")
    assert near["camera"] == A1 and not near["intro"] and near["notice"] == (
        "near.DAT is read with the ILCE-1M2 firmware 4.00 definition, the nearest this viewer has: the file says firmware 3.01, so some settings may be named wrongly or be missing.")
    assert near["msg"] == "Showing near.DAT: ILCE-1M2, firmware 3.01, saved 20260101_000000"
    other = viewer_look(viewer / "site" / "index.html", files, "other")
    assert other["camera"] == OTHER and other["notice"] == "" and "values from other.DAT" in other["file"] and other["loaded"] == [f"data/{OTHER}.js"]
    names = {s["name"] for s in definitions.load_public(A1)["settings"] if len(s["name"]) > 6}
    for k, model in (("foreign", "ILCE-0X0"), ("proto", "__proto__"), ("ctor", "constructor"), ("blank", ""), ("shorter", "ILCE-0X0")):
        got = viewer_look(viewer / "site" / "index.html", files, k)
        assert got["foreign"] and got["camera"] == "" and got["records"] == 0 and got["tabs"] == ["This file(1)"] and got["loaded"] == [], k
        assert ("read with the ILCE-1M2 firmware 4.00 file layout, which fits this file") in got["notice"] and "How a camera gets mapped" in got["notice"]
        assert got["notice"].startswith(f"This camera ({model}, firmware 4.00)" if model else "This camera (a model its file does not name, firmware 4.00)")
        assert "No definition for this camera yet" in got["detail"] and "ILCE-7M4 · made up, firmware 3.00" in got["detail"] and "NTSC" not in got["detail"]
        assert "sections[12]" in got["layout"] and "Section 1" in got["layout"] and not [n for n in names if n in got["layout"]]
        assert "Memory 1" not in got["layout"] and "Live settings" not in got["layout"] and "its mode's first memory" not in got["layout"] and "NTSC" not in got["layout"]
        assert "file layout places them, which fits this file" in got["about"]


@needs_node
def test_the_viewer_without_session_storage_shows_an_unmapped_file_in_place(viewer):
    """With the browser keeping no file between starts: a file of another camera says to choose that camera and open
    it again; one no definition describes is shown in place, every name, record and menu of the camera shown before
    let go."""
    files = sample_files()
    got = viewer_look(viewer / "site" / "index.html", files, storage=False, open_=("other", "foreign"))
    assert got["camera"] == A1 and got["tries"]["other"]["went"] == [] and "choose that camera at the top and Show" in got["tries"]["other"]["msg"]
    after = got["tries"]["foreign"]["after"]
    assert got["tries"]["foreign"]["went"] == [] and after["foreign"] and after["records"] == 0 and after["tabs"] == ["This file(1)"]
    assert after["cams"][-1] == "ILCE-0X0, firmware 4.00 (no definition)" and "not supported yet" in after["notice"]
    names = {s["name"] for s in definitions.load_public(A1)["settings"] if len(s["name"]) > 6}
    assert not [n for n in names if n in got["tries"]["foreign"]["layout"]] and "Section 1" in got["tries"]["foreign"]["layout"]


WAY_BACK = """
const bytes = (k) => { const s = atob(FILES[k]); const u = new Uint8Array(s.length); for (let i = 0; i < s.length; i++) u[i] = s.charCodeAt(i); return u.buffer; };
const shown = () => [$("camlabel").hidden, $("camshow").hidden, $("camshow").disabled];
const out = { start: shown() };
openInViewer(bytes("foreign"), "foreign.DAT");
out.foreign = !!DATA.foreign; out.after = shown(); out.cams = $("camera").children.map((o) => o.textContent);
$("camera").value = CAMERA; $("camera").dispatchEvent({ type: "change" });
out.chosen = shown();
$("camshow").click();
out.went = [...window.__went];
console.log(JSON.stringify(out));
"""


@needs_node
def test_with_one_camera_an_unmapped_file_shown_in_place_keeps_the_way_back(tmp_path, monkeypatch):
    """A viewer that knows one camera hides its camera list (nothing to choose); with the browser keeping no file, a
    file no definition describes is shown in place, and then the list and its Show come back, Show off until the
    camera is chosen, and on to that camera's page."""
    defs = tmp_path / "definitions"
    defs.mkdir()
    shutil.copy(definitions.path(A1), defs / f"{A1}.json")
    shutil.copy(SAMPLE, defs / SAMPLE.name)
    monkeypatch.setattr(definitions, "DIR", defs)
    monkeypatch.setattr(pv, "RUN_ROOT", None)
    public_build(tmp_path / "site")
    got = viewer_look(tmp_path / "site" / "index.html", {"foreign": made_file("ILCE-0X0")}, storage=False,
                      look=f"const CAMERA = {json.dumps(A1)};\n" + WAY_BACK)
    assert got["start"][:2] == [True, True], "one camera: no list to choose from"
    assert got["foreign"] and got["after"] == [False, False, True] and got["cams"][-1] == "ILCE-0X0, firmware 4.00 (no definition)"
    assert got["chosen"] == [False, False, False] and got["went"] == [f"?camera={A1}"]


@needs_node
def test_the_viewer_says_plainly_when_its_data_does_not_load_and_the_single_file_works_whole(viewer):
    """A camera's data script that does not load leaves a page saying so in plain words, not a dead button; the single
    file, all its cameras' data in it, starts and reads a file of each camera without loading anything."""
    failed = viewer_look(viewer / "site" / "index.html", sample_files(), data=False)
    assert failed["failed"] and "could not load ILCE-1M2 · α1 II's definition" in failed["body"] and "keep its data folder beside it" in failed["body"]
    single = viewer_look(viewer / "camset-viewer.html", sample_files(), "other", open_=("sample", "near"))
    assert single["camera"] == OTHER and single["loaded"] == [] and single["records"] > 1000
    assert single["tries"]["sample"]["went"] == [f"?camera={A1}"] and single["tries"]["near"]["went"] == [f"?camera={A1}"]


def hexdump_cv(data: bytes) -> list:
    """`hexdump -Cv`'s lines for `data` (every line, none folded into a "*" as plain -C folds repeated ones), without
    the last line it adds (the size): the offset, sixteen bytes in hex in two groups of eight, the same bytes as text
    between bars, a dot for each that is not printable ASCII."""
    out = []
    for p in range(0, len(data), 16):
        row = data[p:p + 16]
        cells = [f"{b:02x}" if i < len(row) else "  " for i, b in enumerate(row.ljust(16, b"\0"))]
        out.append(f"{p:08x}  {' '.join(cells[:8])}  {' '.join(cells[8:])}  |{''.join(chr(b) if 32 <= b < 127 else '.' for b in row)}|")
    return out


DUMP = """
const files = JSON.parse(FILES);
console.log(JSON.stringify(Object.fromEntries(Object.entries(files).map(([k, v]) => [k, hexDump(Uint8Array.from(v), 256)]))));
"""


@needs_node
def test_a_refused_files_start_is_a_classic_hex_dump():
    """What a refused file starts with is shown as the classic hex dump a person can paste into a report of the
    problem: the lines `hexdump -Cv` prints for its first 256 bytes, every byte value among them, repeated lines each
    shown (none folded into a "*"), a short last line padded so its text lines up, a file shorter than that whole. node
    runs the page's own function."""
    files = {"long": bytes(range(256)) + b"tail bytes", "short": b"not a settings file " * 2, "row": bytes(range(16)), "row_and_one": bytes(range(17)), "empty": b"",
             "zeros": bytes(64)}
    code = page_line("hexOff") + page_function("hexDump") + f"const FILES = {json.dumps(json.dumps({k: list(v) for k, v in files.items()}))};\n" + DUMP
    r = subprocess.run(["node", "-e", code], capture_output=True, text=True, timeout=60)
    assert r.returncode == 0, r.stderr
    got = json.loads(r.stdout)
    assert got == {k: hexdump_cv(v[:256]) for k, v in files.items()}
    assert len(got["long"]) == 16 and got["long"][2] == '00000020  20 21 22 23 24 25 26 27  28 29 2a 2b 2c 2d 2e 2f  | !"#$%&\'()*+,-./|'
    assert got["short"][-1] == "00000020  67 73 20 66 69 6c 65 20                           |gs file |"
    assert got["empty"] == [] and len(got["row_and_one"]) == 2
    assert got["zeros"] == [f"{p:08x}  " + "00 " * 8 + " " + "00 " * 8 + " |" + "." * 16 + "|" for p in (0, 16, 32, 48)], "no line folded"


START = """
const bytes = (k) => { const s = atob(FILES[k]); const u = new Uint8Array(s.length); for (let i = 0; i < s.length; i++) u[i] = s.charCodeAt(i); return u.buffer; };
const out = { loaded: [...window.__loaded] };
for (const k of OPEN) {
  window.__went.length = 0;
  // the file field's own way in, as a person opens a file: its change, and the file read after it
  $("mainfile").dispatchEvent({ type: "change", target: { files: [{ name: k + ".DAT", arrayBuffer: async () => bytes(k) }], value: "x" } });
  await new Promise((done) => setTimeout(done, 0));
  const pre = $("dump").querySelector("pre");
  out[k] = { msg: $("mainmsg").textContent, shown: !$("dump").hidden, words: $("dump").children.filter((c) => c.tagName === "P").map((c) => c.textContent),
    title: $("dump").querySelector("#dumptitle")?.textContent ?? null, dump: pre ? pre.textContent : "", pre_attrs: pre ? [...pre.attributes.keys()] : [], went: [...window.__went] };
}
Object.assign(out, { fetched: window.__fetches.map((f) => f[0]), loaded_after: [...window.__loaded] });
console.log(JSON.stringify(out));
"""


@needs_node
def test_a_refused_file_shows_what_it_starts_with_and_a_read_one_does_not(viewer):
    """A file the viewer refuses, as no settings file of a layout it knows or as damaged, has under the message that
    refuses it its size and its first 256 bytes as a hex dump, saying the file never left the browser and, as a report
    is usually public, to check first that it holds nothing of the person's (what it can hold); the box is a group
    named by its visible title. A file that is read, an empty one (nothing to show) and one that starts the page again
    with its camera hide it again, and the page asks for nothing to show it (no request: the bytes are the file's,
    read here)."""
    files = sample_files(empty=b"", tiny=b"CAMSET\x00\x01\xff!")
    got = viewer_look(viewer / "site" / "index.html", files, open_=("garbage", "sample", "damaged", "empty", "tiny", "near", "other"), look=START)
    garbage = got["garbage"]
    assert garbage["shown"] and garbage["msg"].startswith("garbage.DAT: this is not a settings file this viewer can read")
    assert garbage["words"] == ["What garbage.DAT starts with, to paste into a report of the problem. The file was read in this browser and "
                                "never left it: nothing was sent anywhere.",
                                "Before you paste it anywhere public, check that it holds nothing of yours: a document or photo chosen by mistake "
                                "shows its own first bytes, and a settings file's can show the camera's model, when the file was saved and some of "
                                "your settings."]
    assert garbage["title"] == "What garbage.DAT starts with" and garbage["pre_attrs"] == ["class"], "named by its title, not an aria-label on the <pre>"
    head = PAGE[PAGE.index('<header class="top"'):PAGE.index("</header>")]
    assert '<div class="dump" id="dump" role="group" aria-labelledby="dumptitle" hidden></div>' in head, "hidden until a file is refused"
    lines = garbage["dump"].split("\n")
    assert lines[0] == "garbage.DAT: 800 bytes, the first 256 of them:" and lines[1:] == hexdump_cv(files["garbage"][:256])
    assert lines[1] == "00000000  6e 6f 74 20 61 20 73 65  74 74 69 6e 67 73 20 66  |not a settings f|"
    assert not got["sample"]["shown"] and got["sample"]["dump"] == "" and got["sample"]["msg"].startswith("Showing sample.DAT: ILCE-1M2")
    damaged = got["damaged"]
    assert damaged["shown"] and damaged["msg"].endswith("Copy it from the card again.")
    assert damaged["dump"].split("\n")[1:] == hexdump_cv(files["damaged"][:256])
    assert not got["empty"]["shown"] and "is empty (0 bytes)" in got["empty"]["msg"]
    assert got["tiny"]["shown"] and got["tiny"]["dump"].split("\n") == ["tiny.DAT: 10 bytes:", *hexdump_cv(files["tiny"])]
    assert got["tiny"]["dump"].endswith("  ff 21" + " " * 20 + "|CAMSET...!|"), "a short line padded, its text in line with a whole one's"
    assert not got["near"]["shown"] and got["near"]["msg"].startswith("Showing near.DAT")
    assert not got["other"]["shown"] and got["other"]["went"] == [f"?camera={OTHER}"]
    assert got["fetched"] == [] and got["loaded_after"] == got["loaded"], "no request and no script loaded to show it"


def test_the_pages_html_says_what_it_needs_before_its_script_runs():
    """Before the script is ready (it loads a camera's data first), and where it never runs (JavaScript off, a browser
    without modules or top-level await), the page says what it needs, and its file field takes no file."""
    head = PAGE[PAGE.index('<header class="top"'):PAGE.index("</header>")]
    assert 'id="loading"' in head and "Chrome, Edge, Firefox or Safari (15 or newer)" in head and "<noscript>" in head
    assert 'id="mainfile" accept=".dat,.DAT" hidden disabled' in head
    assert '$("loading").remove();\n$("mainfile").disabled = false;' in PAGE


# ---------------------------------------------------------------- decision 28: one menu layout, one confirmation screen
# The four cases below are decision 28's (docs/decisions/0028): the viewer lays a definition out as the editor does,
# in every one of the camera's menus a person switches between (1), with the camera's own labels (2); and one click on
# a proved row opens on the single screen that confirms the value, the rest of its pictures folded (3). The layout the
# viewer draws is camkit.menu_rows' for the same definition, the editor being the reference (4). They read a made-up
# camera of three menus, built in tmp: no camera, no runs/ of the owner's and no private/evidence/ is touched.

THREE_CAM = "TEST_fw1.00"          # the fixture camera: a definition made up here, never a camera's own
# the a1 II's three menus as its definition lists them (camera.menus): the editor shows one of them at a time
# (App::set_menu, its web page's menuSelector) and so must the viewer
CAMERA_MENUS = [{"name": "Still", "modes": ["Stills"], "hover": "The menu the camera shows with its switch on Still."},
                {"name": "Movie", "modes": ["Movie"], "hover": "The menu the camera shows with its switch on Movie."},
                {"name": "S&Q", "modes": ["S&Q", "Time-lapse"], "hover": "The menu the camera shows with its switch on S&Q."}]
MENU_NAMES = [m["name"] for m in CAMERA_MENUS]


def fsetting(key, name, row, at, under=None, values=(), **more):
    """A setting of the fixture definition, shaped as test_menu_rows.py's own s() makes one (the editor's tests')."""
    return {"key": key, "area": "global", "id": int(key.split(":")[1], 16), "name": name, "tab": "Shooting",
            "group": "Drive Mode", "order": 46, "row": list(row), "row_at": list(at), "under_option": under,
            "in_sets": False, "values": [[i, lab] for i, lab in enumerate(values)], **more}


def three_menus_doc() -> dict:
    """A made-up camera of three menus, holding what decision 28 asks the viewer to lay out as the editor does: a row
    all three menus list whose setting is named otherwise than the camera draws it ("Drive Mode (internal)"), a row
    told from a row of its label beside it by its icon's words (row_icons: "Recording Media (Still)") under a label the
    camera draws without the "#1" that tells two rows apart for the definition, two settings on one row (Drive Mode
    Limit's), a row only Movie's and S&Q's menus have (row_mode: Log Shooting), one only S&Q's has (Frame Rate), and a
    row another menu places and labels otherwise (row_places: Var. Shutter, "Shutter Speed Range" in Movie and S&Q).
    Drive Mode's setting is proved, and the runs below hold its value."""
    return {"model": "TEST", "firmware": "1.00", "tabs": ["Shooting"], "layouts": [{"model": "TEST", "firmware": "1.00"}],
            "camera": {"menus": CAMERA_MENUS, "tab_colors": {"Shooting": "#f80"}, "text": {}},
            "settings": [
                fsetting("global:0x0001", "Drive Mode (internal)", ["Drive Mode"], [26], None,
                         ["Single Shooting", "Continuous Shooting"], row_menus=["Still", "Movie", "S&Q"],
                         proved={"run": "kit2_pass2", "values": [1], "menu": ["Drive Mode"]}),
                fsetting("global:0x0002", "Rec Media", ["Rec. Media Settings#1", "Recording Media"], [16, 0],
                         row_menus=["Still", "Movie"], row_icons=[None, "Still"], group="Media"),
                fsetting("global:0x0003", "Log Shooting", ["Log Shooting Setting", "Log Shooting"], [7, 0],
                         row_mode="Movie", row_menus=["Movie", "S&Q"], group="Movie/Irrec"),
                fsetting("global:0x0004", "Frame Rate", ["S&Q Settings", "Frame Rate"], [5, 0],
                         row_mode="S&Q", row_menus=["S&Q"], group="S&Q Set"),
                fsetting("global:0x0005", "Var. Shutter", ["Anti-flicker Set.", "Var. Shutter"], [48, 1],
                         row_menus=["Still", "Movie", "S&Q"], group="Shutter/Silent",
                         row_places={"Movie": {"row": ["Anti-flicker Set.", "Shutter Speed Range"], "row_at": [48, 0]},
                                     "S&Q": {"row": ["Anti-flicker Set.", "Shutter Speed Range"], "row_at": [48, 0]}}),
                fsetting("global:0x0006", "Limit: Lo", ["Drive Mode Limit"], [27]),
                fsetting("global:0x0007", "Limit: Hi", ["Drive Mode Limit"], [27], order=47)]}


@pytest.fixture
def three_menu_page(tmp_path, monkeypatch, capsys):
    """The page of that camera, built in tmp from the fixture definition and runs of its own: one proof with both its
    frames, the same value proved again in a second run, a drive's screens on the way and a screen the owner took by
    hand. Its evidence folder, its data/ and its runs are pointed away from the clone's, so the page is the fixture's
    alone and is the same on every computer (no private/evidence/, no runs/ of the owner's is read)."""
    doc = three_menus_doc()
    defs = tmp_path / "definitions"
    defs.mkdir()
    (defs / f"{THREE_CAM}.json").write_text(json.dumps(doc), encoding="utf-8")
    monkeypatch.setattr(pv, "SCHEMA", defs / f"{THREE_CAM}.json")
    monkeypatch.setattr(pv, "RUN_ROOT", None)
    monkeypatch.setattr(definitions, "EVIDENCE_DIR", tmp_path / "evidence")
    monkeypatch.setattr(definitions, "DATA", tmp_path / "data")
    monkeypatch.setattr(pv.help_files, "OWN", tmp_path / "data")
    monkeypatch.setattr(pv.help_files, "PRIVATE", tmp_path / "private" / "help")
    monkeypatch.setenv("CAMSET_RUNS", str(tmp_path / "runs"))
    monkeypatch.setenv("CAMSET_CAMERA", THREE_CAM)
    root = tmp_path / "runs" / THREE_CAM
    (root / "_viewer").mkdir(parents=True)
    for idx, (run, n) in enumerate((("kit2_pass2", "0001"), ("kit2_pass2b", "0011"))):  # one value proved twice, in two runs
        png(root / run / "shots" / f"{n}_chosen.png", (40 + idx * 40, 80, 120))
        png(root / run / "shots" / f"{n}_menu.png", (60 + idx * 40, 120, 160))
        lines(root / run / "proofs.jsonl", [{"path": ["Drive Mode"], "label": "Continuous Shooting",
                                             "chosen_frame": f"{n}_chosen.png", "row_frame": f"{n}_menu.png",
                                             "changes": [{"key": "global:0x0001", "before": 0, "after": 1}]}])
    for idx, f in enumerate(("d1.png", "d2.png")):
        png(root / "kit2_drive" / "shots" / f, (180 + idx * 20, 100, 60))
    lines(root / "kit2_drive" / "drive.jsonl", [{"path": ["Shooting", "Drive Mode"], "screens": [
        {"frame": "d1.png", "after": "menu"}, {"frame": "d2.png", "after": "enter:continuous"}],
        "changes": [{"key": "global:0x0001", "before": 0, "after": 1}]}])
    png(root / "kit2_hand" / "shots" / "h1.png", (100, 180, 100))
    lines(root / "kit2_hand" / "hand.jsonl", [{"note": "the owner's screen", "frames": [{"frame": "h1.png", "kind": "menu"}],
                                               "changes": [{"key": "global:0x0001", "before": 0, "after": 1}]}])
    monkeypatch.setattr(sys, "argv", ["proof_viewer.py"])
    pv.main()
    capsys.readouterr()
    return root / "_viewer" / "index.html"


def tabs_of(x):
    """`x` when it is a row set of the page's shape (a list of tabs, each with its groups), else None."""
    return x if isinstance(x, list) and x and all(isinstance(t, dict) and "tab" in t and "groups" in t for t in x) else None


def per_menu(data):
    """{camera menu name: the tabs the page draws for it} in the built data, whatever the build calls its row sets or
    keys them by (a menu's name, "Still", or a mode it serves, "Stills"): a dict of them, or a list of blocks each
    naming its menu and holding its tabs. None where the data holds one row set for every menu, as today's page does,
    the other modes' rows drawn inline under an "In Movie mode" heading instead of a person switching (decision 28)."""
    def name_of(word):
        return next((m["name"] for m in CAMERA_MENUS if word in [m["name"], *m["modes"]]), None) if isinstance(word, str) else None

    def held(x):
        return tabs_of(x) or (tabs_of(next((x[k] for k in ("tabs", "groups", "menu") if k in x), None)) if isinstance(x, dict) else None)

    def kept(got):
        return {k: x for k, x in got.items() if x} if set(MENU_NAMES) <= {k for k, x in got.items() if x} else None
    for v in data.values():
        if isinstance(v, dict):
            got = kept({n: held(x) for n, x in ((name_of(k), x) for k, x in v.items()) if n})
            if got:
                return got
        if isinstance(v, list) and all(isinstance(x, dict) for x in v):
            got = kept({n: held(x) for n, x in ((name_of(next((x[k] for k in ("menu", "name", "mode")
                                                              if isinstance(x.get(k), str)), None)), x) for x in v) if n})
            if got:
                return got
    return None


def menu_sets_of(got, menus):
    """One build's answer for the camera's menus as {menu name: its tabs}, `menus` being camkit.menu_rows.menu_list's:
    a dict of row sets keyed by a menu's name or a mode it serves, or a list of blocks each naming its menu and
    holding its tabs. Where the build gives one tabs list for every menu, as today's page does with the other modes'
    rows inline under a heading, that one list stands for each of them, so a test of one menu's rows reads the same
    whichever way the build answers. (per_menu above asks the same of a whole built data; this asks it of one value,
    and says so by giving every menu the merged list rather than nothing.)"""
    names = [m["name"] for m in menus]
    words = {w: m["name"] for m in menus for w in [m["name"], *(m.get("modes") or [])]}
    one = tabs_of(got)
    if one is not None:
        return {n: one for n in names}
    found = {}
    for k, v in (got.items() if isinstance(got, dict) else []):
        if words.get(k) and tabs_of(v):
            found[words[k]] = tabs_of(v)
    for x in got if isinstance(got, list) else []:
        if not isinstance(x, dict):
            continue
        w = next((x[f] for f in ("menu", "name", "mode") if isinstance(x.get(f), str)), None)
        t = tabs_of(next((x[f] for f in ("tabs", "groups", "menu") if f in x), None))
        if words.get(w) and t:
            found[words[w]] = t
    return {n: found.get(n, []) for n in names}


def menu_sets(data) -> dict:
    """A row set per camera menu: the build's own where it has one per menu, else the one row set it has for all of
    them (so a test of one menu's rows reads the same whichever it is)."""
    return per_menu(data) or {n: first_tabs(data) for n in MENU_NAMES}


def first_tabs(data):
    """The tabs the page starts on: the first camera menu's row set where the data has one per menu, else the one row
    set it has (DATA.menu)."""
    got = per_menu(data)
    return got[MENU_NAMES[0]] if got else data["menu"]


def drawn(x) -> str:
    """A node's label as a person reads it on the page: the camera's, without the "#n" that tells two rows of one label
    apart for the definition, and with the words of the icon that tells it from a row of its label beside it. The
    editor's own rule for both (menu_rows.with_words, which the page's drawnLabel draws)."""
    return menu_rows.with_words(x["l"], x.get("icon"))


def viewer_lines(rows, depth: int, lines: list) -> None:
    """A row set's nodes as lines, deepest last: a node with records a row of them, one without a heading, each at its
    depth, and a two-pane screen's row the one line the editor's own layout gives it, by the index that layout carries
    on the row (menu_rows.lay_out's ("screen", index, depth)), its rail's panes and also-kept records that line's and
    no lines of their own. A family's subsections and the choices the editor shows beside a row's options
    (menu_rows.Menu.beside) are
    left out, as test_the_menus_are_the_editors_and_the_expert_one leaves them out; the fixture has neither."""
    for x in rows:
        if x.get("screen") is not None:
            lines.append(["screen", x["screen"], depth])
            continue
        lines.append(["row", x["recs"], depth] if x.get("recs") else ["heading", drawn(x), depth])
        viewer_lines(x.get("kids") or [], depth + 1, lines)


def viewer_layout(tabs) -> list:
    """The viewer's tabs as the editor's layout reads them: [(tab, group, its lines)]."""
    out = []
    for t in tabs:
        for g in t["groups"]:
            lines = []
            viewer_lines(g["rows"], 0, lines)
            out.append((t["tab"], g["name"], lines))
    return out


def editor_layout(doc, name: str) -> list:
    """The editor's own layout of one of the camera's menus, as camkit.menu_rows gives it (the twin of
    editor/src/menu_rows.rs, which test_menu_rows.py holds to the editor's golden file): [(entry, group, its lines)], a
    line ["heading", the camera's label, depth], ["row", its records' keys, depth] or ["screen", a two-pane screen
    row's index, depth] (menu_rows.lay_out's own three). The fixture keeps no copy of a
    setting per mode, so the mode the live settings were saved in cannot change what a menu lists
    (menu_rows.Menu.row_record)."""
    menu = menu_rows.Menu(doc)
    mode = next((m["modes"][0] for m in CAMERA_MENUS if m["name"] == name), None)
    listed = [s for s in menu.listed(name, mode) if s.get("area") == "global" and not s.get("expert")]
    out = []
    for entry, settings in menu.entries(listed, in_menu=True):
        for group, _, rows in menu.groups(entry, settings):
            out.append((entry, group, [["heading", x[1], x[2]] if x[0] == "heading"
                                       else ["screen", x[1], x[2]] if x[0] == "screen"
                                       else ["row", [s["key"] for s in rows[x[1]]], x[2]]
                                       for x in menu_rows.lay_out(rows) if x[0] in ("heading", "row", "screen")]))
    return out


def page_run(page: Path, look: str) -> dict:
    """A page of the camera's own runs run whole under node in the made-up DOM of kit/tests/page_harness.js, as
    viewer_look runs the definition viewer's: its data is in it (BUILT), so no data script is loaded and no file is
    opened. What `look` finds, or {"failed", "body"} when the page stopped."""
    html = page.read_text(encoding="utf-8")
    start = html.index('<script type="module">') + len('<script type="module">')
    run = Path(tempfile.mkdtemp(prefix="node_", dir=page.parent))
    inline = "".join(m.group(1) for m in re.finditer(r"<script>\n(.*?)</script>", html, re.S))
    (run / "index.html").write_text(html, encoding="utf-8")          # the harness gives each element its tag from it
    (run / "app.js").write_text("const STORAGE = true, DATA_SCRIPTS = {}, OPEN = [];\n" + VIEWER_PREFIX + inline
                                + "globalThis.__run = (async () => { try {\n" + html[start:html.rindex("</script>")]
                                + "\n" + look + "\n} catch (e) { console.log(JSON.stringify({ failed: String(e && e.message),"
                                  " body: document.body.textContent })); } })();\n", encoding="utf-8")
    (run / "test.js").write_text("__run", encoding="utf-8")
    r = subprocess.run(["node", str(ROOT / "kit" / "tests" / "page_harness.js"), str(run / "app.js"), str(run / "test.js")],
                       capture_output=True, text=True, timeout=120)
    assert r.returncode == 0, r.stderr
    return json.loads(r.stdout)


def test_the_page_carries_a_row_set_per_camera_menu(three_menu_page):
    """Decision 28: the viewer switches between the camera's menus as the editor does, instead of listing the other
    shooting modes' rows inline under an "In Movie mode" heading. So the built page carries one row set per camera menu
    the definition lists, and each menu's rows are its own: what only Movie's or S&Q's menu has is in no other's, and
    what all three list is in all three."""
    sets = per_menu(page_data_of(three_menu_page))
    assert sets is not None, "the page carries one row set per camera menu, so a person can switch between them"
    assert set(sets) == set(MENU_NAMES)
    assert {name: {k for x, _ in pv.menu_nodes(tabs) for k in x.get("recs") or []} for name, tabs in sets.items()} == {
        "Still": {"global:0x0001", "global:0x0002", "global:0x0005", "global:0x0006", "global:0x0007"},
        "Movie": {"global:0x0001", "global:0x0002", "global:0x0003", "global:0x0005"},
        "S&Q": {"global:0x0001", "global:0x0003", "global:0x0004", "global:0x0005"}}


MENU_SWITCH = """
const WANT = %s;
const cols = () => {
  const folded = [], rows = [];
  for (const b of $("glist").querySelectorAll("button")) {
    b.click();
    folded.push($("ilist").textContent);
    const exp = $("expand-all");
    if (exp && !exp.hidden && exp.textContent === "Expand all") exp.click();
    rows.push($("ilist").textContent);
  }
  return { title: $("mtitle").textContent, tabs: $("tabs").textContent, groups: $("glist").textContent,
    folded: folded.join(" | "), rows: rows.join(" | ") };
};
// the switcher's own controls, wherever the page draws them: the editor's menuSelector names each button with the
// menu (data-menu) and marks the one shown pressed; the tab, group and row columns' buttons are none of it
const pickers = () => [...document.body.querySelectorAll("button,option")]
  .filter((e) => !e.closest("#glist") && !e.closest("#tabs") && !e.closest("#ilist") && !e.closest("#tabstrip"))
  .map((e) => ({ e, name: e.getAttribute("data-menu") || e.textContent.trim() })).filter((x) => WANT.includes(x.name));
const pick = (name) => { const x = pickers().find((y) => y.name === name); if (!x) return null;
  if (x.e.tagName === "OPTION") { const sel = x.e.parentElement; sel.value = x.e.getAttribute("value") || name; sel.dispatchEvent({ type: "change" }); }
  else x.e.click();
  return cols(); };
const out = { offered: pickers().map((x) => x.name), on: pickers().filter((x) => x.e.getAttribute("aria-pressed") === "true").map((x) => x.name),
  still: cols() };
out.movie = pick("Movie"); out.sq = pick("S&Q"); out.back = pick("Still");
console.log(JSON.stringify(out));
"""


@needs_node
def test_the_page_switches_menus_as_the_editor_does(three_menu_page):
    """The page whole (node): its Menu column offers each of the camera's menus, in the definition's order, the one
    shown marked as the editor's menuSelector marks it, and picking one draws that menu's rows: Movie's and S&Q's own
    rows come and go with it, submenus start folded and expand via #expand-all, and no row is drawn under an "In Movie mode"
    (or "In S&Q mode") heading, nor a group under one mode's name baked into the page's words ("Not in the Stills menu")."""
    got = page_run(three_menu_page, MENU_SWITCH % json.dumps(MENU_NAMES))
    assert not got.get("failed"), got.get("failed")
    assert got["offered"] == MENU_NAMES, "the camera's menus to pick one of, in the definition's order"
    assert got["on"] == ["Still"], "the one shown is marked, as the editor marks it (aria-pressed)"
    for name, seen in (("Still", got["still"]), ("Movie", got["movie"]), ("S&Q", got["sq"])):
        assert seen, f"no way to pick the {name} menu"
        words = seen["title"] + seen["tabs"] + seen["groups"] + seen["rows"]
        assert "In Movie mode" not in words and "In S&Q mode" not in words, f"{name}: a mode's rows inline, not a menu"
        assert "Not in the Stills menu" not in words, f"{name}: one mode's name baked into the page's words"
    assert "Log Shooting" not in got["still"]["rows"] and "Frame Rate" not in got["still"]["rows"]
    assert "Log Shooting Setting" in got["movie"]["groups"] + got["movie"]["rows"]
    assert "▸ S&Q Settings" in got["sq"]["folded"] and "Frame Rate" not in got["sq"]["folded"]
    assert "Frame Rate" not in got["movie"]["rows"] and "Frame Rate" in got["sq"]["rows"]
    assert got["back"]["rows"] == got["still"]["rows"], "and back to the menu it started on"


def test_menu_rows_are_the_cameras_labels_not_the_settings_names(three_menu_page):
    """Decision 28: user-visible menu navigation follows the camera's menu labels, a setting's own row and the place
    another of its menus gives it (row, row_places, row_icons), the internal Setting.name staying an identifier. So a
    row the camera draws otherwise than its setting is named is drawn as the camera draws it, its icon's words with it
    where the camera tells two rows of one label apart by an icon alone, the "#1" that tells two rows apart for the
    definition left out of what a person reads, and a row another menu places otherwise carries that menu's label."""
    data = page_data_of(three_menu_page)
    sets = menu_sets(data)
    labels = {n: {k: drawn(x) for x, _ in pv.menu_nodes(tabs) for k in x.get("recs") or []} for n, tabs in sets.items()}
    heads = {n: {drawn(x) for x, _ in pv.menu_nodes(tabs) if not x.get("recs")} for n, tabs in sets.items()}
    still = labels["Still"]
    assert still, "the Still menu's rows are there, labelled"
    assert still.get("global:0x0001") == "Drive Mode", "the camera's row label, not the name the definition gives it"
    assert still.get("global:0x0002") == "Recording Media (Still)", "its icon's words, as the editor draws them"
    assert "Rec. Media Settings" in heads["Still"], "the heading as the camera draws it"
    assert not [h for h in heads["Still"] if "#1" in h], "the '#1' that tells two rows apart for the definition"
    assert still.get("global:0x0005") == "Var. Shutter"
    assert labels["Movie"].get("global:0x0005") == labels["S&Q"].get("global:0x0005") == "Shutter Speed Range", \
        "the label another of the camera's menus gives that row (row_places)"
    assert not [x["l"] for tabs in sets.values() for x, _ in pv.menu_nodes(tabs) if x["l"] == "Drive Mode (internal)"]


def test_the_viewers_menu_is_the_editors_for_every_camera_menu(three_menu_page):
    """Decision 28, the editor being the reference: for one definition the viewer's tabs, groups, rows, their nesting,
    their order and the records on each are what camkit.menu_rows lays out for the same definition, in every one of the
    camera's menus, and every record the definition places is on a row of its own, none left in a group of records no
    row names. test_menu_rows.py holds menu_rows to the editor's own golden file."""
    doc = three_menus_doc()
    sets = menu_sets(page_data_of(three_menu_page))
    for name in MENU_NAMES:
        assert viewer_layout(sets[name]) == editor_layout(doc, name), f"the {name} menu is not the editor's layout"
        assert not [o["name"] for t in sets[name] for o in t.get("others") or []], f"{name}: a record off its own row"


GALLERY = """
const r = { k: "global:0x01d8", n: "JPEG/HEIF Switch", run: "kit2_pass2", pics: 9, vals: [[0, "JPEG"], [1, "HEIF(4:2:0)"]], pv: [1],
  ev: [{ v: 1, how: "proof", run: "kit2_pass2", label: "HEIF(4:2:0)", row: "JPEG/HEIF Switch",
         frames: [["lead_menu.png", "after OK"], ["lead_chosen.png", "option lit"]] },
       { v: 1, how: "proof", run: "kit2_earlier", label: "HEIF(4:2:0)", row: "JPEG/HEIF Switch",
         frames: [["old_menu.png", "after OK"], ["old_chosen.png", "option lit"]] },
       { v: 1, how: "drive", run: "kit2_drive", label: "", row: "Shooting > JPEG/HEIF Switch",
         frames: [["w1.png", "menu"], ["w2.png", "enter:heif"]] },
       { v: 1, how: "hand", run: "kit2_hand", label: "the owner's screen", row: "by hand", frames: [["h1.png", "menu"]] },
       { v: null, how: "changed", run: "kit2_x", label: "", row: "JPEG/HEIF Switch", frames: [["c1.png", ""]] }] };
const text = (x) => (x !== null && typeof x === "object" ? (x.kids || []).map(text).join("") : String(x));
const summary = (x) => { const s = (x.kids || []).find((k) => k !== null && typeof k === "object" && k.tag === "summary");
  return s ? text(s) : ""; };
const walk = (x, folded, out) => {
  if (x === null || typeof x !== "object") return out;
  const here = folded || (x.tag === "details" && !x.attrs.open);
  if (x.tag === "img") out.shots.push({ src: x.attrs.src, alt: x.attrs.alt, folded: here });
  if (x.tag === "details") out.folds.push({ open: !!x.attrs.open, sum: summary(x).slice(0, 90) });
  for (const k of x.kids || []) walk(k, here, out);
  return out;
};
const out = { shots: [], folds: [] };
for (const x of gallery(r, 1)) walk(x, false, out);
console.log(JSON.stringify(out));
"""


@needs_node
def test_a_value_opens_on_its_one_confirmation_screen():
    """Decision 28's third rule, on the page's own gallery() (node): a value's lead proof opens as a side-by-side
    Action -> Result storyboard (1. Selected in menu before OK -> 2. Confirmed on camera after OK), while every
    other frame (other runs, On the way, By hand, Changed) stays collapsed inside a single Audit trail disclosure."""
    code = ('const el = (tag, attrs = {}, ...kids) => ({ tag, attrs: attrs || {}, kids: kids.flat()'
            ".filter((k) => k !== null && k !== undefined && k !== false) });\n"
            + 'const label = (r, v) => { if (v === null || v === undefined) return ""; const x = r.vals.find((p) => p[0] === v); return x ? x[1] : String(v); };\n'
            + "".join(page_line(n) for n in ("known", "BAR_DOT", "PICS", "HOW"))
            + "".join(page_function(n) for n in ("pvThumbImg", "proofShots", "proofLost", "listSeen", "galleryParts", "byValue",
                                                 "proofSets", "stepWords", "gallery")) + GALLERY)
    r = subprocess.run(["node", "-e", code], capture_output=True, text=True, timeout=60)
    assert r.returncode == 0, r.stderr
    got = json.loads(r.stdout)
    shown = [s for s in got["shots"] if not s["folded"]]
    assert [s["src"] for s in shown] == ["lead_chosen.png", "lead_menu.png"], \
        f"storyboard must show before-OK -> after-OK pair, not {[s['src'] for s in shown]}"
    assert "before OK" in shown[0]["alt"] and "after OK" in shown[1]["alt"]
    assert {s["src"] for s in got["shots"] if s["folded"]} == {"old_menu.png", "old_chosen.png",
                                                               "w1.png", "w2.png", "h1.png", "c1.png"}
    assert len(got["folds"]) == 1 and not got["folds"][0]["open"], "single closed Audit trail drawer"
    sums = [f["sum"] for f in got["folds"]]
    for words in ("other", "On the way", "By hand", "Changed"):
        assert any(words in s for s in sums), f"Audit trail summary missing {words}: {sums}"


ONE_SHOT = """
const folded = (e) => { for (let p = e.parentElement; p; p = p.parentElement) if (p.matches("details") && !p.hasAttribute("open")) return true; return false; };
const shots = () => [...$("dbody").querySelectorAll("img")].map((e) => ({ src: (e.getAttribute("src") || "").split("/").pop(),
  alt: e.getAttribute("alt") || "", folded: folded(e) }));
const sums = () => [...$("dbody").querySelectorAll("details")].map((e) => { const s = e.querySelector("summary");
  return { open: e.hasAttribute("open"), sum: s ? s.textContent.slice(0, 90) : "" }; });
const group = [...$("glist").querySelectorAll("button")].find((b) => b.textContent.includes("Drive Mode"));
if (group) group.click();
const row = [...$("ilist").querySelectorAll(".item")].find((e) => e.textContent.includes("Drive Mode") && !e.textContent.includes("Limit"));
const out = { row: row ? row.textContent : null };
if (row) row.click();
out.opened = $("dbody").textContent.slice(0, 120);
out.shots = shots(); out.folds = sums();
console.log(JSON.stringify(out));
"""


@needs_node
def test_one_click_on_a_proved_row_opens_its_confirmation_screen(three_menu_page):
    """The same rule on the page whole (node, the made-up DOM): one click on a proved row opens on the 2-step
    Action -> Result storyboard (1. Selected in menu -> 2. Confirmed after OK), and all extra runs / transit / by-hand
    frames stay inside one closed Audit trail disclosure."""
    got = page_run(three_menu_page, ONE_SHOT)
    assert not got.get("failed"), got.get("failed")
    assert got["row"] and "Drive Mode" in got["row"], "the proved row is there to click"
    assert "Proved on the camera" in got["opened"], f"the click opened the row: {got['opened']}"
    shown = [s for s in got["shots"] if not s["folded"]]
    assert [s["src"] for s in shown] == ["0001_chosen.png", "0001_menu.png"], \
        f"one click opens before-OK -> after-OK storyboard, not {[s['src'] for s in shown]}"
    assert "before OK" in shown[0]["alt"] and "after OK" in shown[1]["alt"]
    assert {s["src"] for s in got["shots"] if s["folded"]} >= {"0011_menu.png", "0011_chosen.png",
                                                               "d1.png", "d2.png", "h1.png"}
    assert len(got["folds"]) == 1 and not got["folds"][0]["open"], "single closed Audit trail drawer"
    assert "other" in got["folds"][0]["sum"] and "On the way" in got["folds"][0]["sum"] and "By hand" in got["folds"][0]["sum"]


@needs_node
def test_menu_picker_sits_over_the_menu_items(three_menu_page):
    """The Still/Movie/S&Q menu switcher sits in the top header above #cols (and mirrored inside #tabstrip
    for narrow viewports) so left-rail icons never shift vertically."""
    html_text = three_menu_page.read_text(encoding="utf-8")
    top_sec = html_text[html_text.index('<header class="top" id="top">'):html_text.index("</header>", html_text.index('<header class="top" id="top">'))]
    assert 'id="menus"' in top_sec
    assert html_text.index('id="menus"') < html_text.index('<div class="cols" id="cols"')
    nav_sec = html_text[html_text.index('<nav class="tabstrip" id="tabstrip"'):html_text.index("</nav>", html_text.index('<nav class="tabstrip" id="tabstrip"'))]
    assert 'class="modes strip-menus"' in nav_sec
    got = page_run(three_menu_page, """
const menus = [...$("menus").querySelectorAll("button")].map((b) => b.textContent.trim());
const strip = [...$("tabstrip").querySelectorAll(".strip-menus button")].map((b) => b.textContent.trim());
console.log(JSON.stringify({ menus, strip }));
""")
    assert not got.get("failed"), got.get("failed")
    assert got["menus"] == MENU_NAMES and got["strip"] == MENU_NAMES


@needs_node
def test_text_shows_ascii(clone, monkeypatch, capsys):
    """Text settings like File Name (prefix) decode as ASCII in Menu, Detail and File Layout."""
    monkeypatch.setattr(pv, "SCHEMA", None)
    key = "global:0x0b5b"
    mapped_camera(clone / "runs" / A1, key)
    monkeypatch.setenv("CAMSET_CAMERA", A1)
    dat = clone / "TAL.DAT"
    raw = bytearray(SAMPLE.read_bytes())
    rec = next(r for r in BLOCK.frame(bytes(raw))[0] if r[0] == 0x0b5b)
    raw[rec[3] + 8:rec[3] + 12] = b"TAL\x00"
    dat.write_bytes(BLOCK.sealed(bytes(raw)))
    out = build(monkeypatch, capsys, "--values", str(dat))
    assert Path(out[-1]).parts[-2:] == ("_viewer", "index.html")
    data = page_data_of(Path(out[-1]))
    assert data["records"][key]["cur"] == "TAL" and data["records"][key].get("txt") is True
    view = page_run(Path(out[-1]), """
const f = L.f, rec = byId(f, 0).get(0x0b5b);
setMode("layout"); reveal(rec, null); drawLayout(false);
const treeText = $("tree").textContent;
console.log(JSON.stringify({ val: valueIn(f, 0, "global:0x0b5b"), recVal: recValue(f, rec), hasDec: treeText.includes("4997460"), hasTal: treeText.includes('"TAL"') }));
""")
    assert not view.get("failed"), view.get("failed")
    assert view["val"] == "TAL" and view["recVal"] == '"TAL"' and view["hasTal"] and not view["hasDec"]


def test_keys_at_offset_split_menus_kids_pack_plan_symlink_and_public_menu_features(tmp_path):
    """Items 17/18/20: Keys handles 2-byte @offset fields, split_menus recursively filters kids preserving leaf
    identity across menus, pack_plan resolves symlinked runs/, and public_menu/public_data export single & default live_mode."""
    ks = pv.Keys([{"key": "global:0x0010@2"}])
    assert ks.of("global:0x0010", [0, 0, 1, 0, 7], [0, 0, 2, 0, 7]) == [("global:0x0010@2", None)]
    assert ks.of("global:0x0010", [0, 0, 1, 0, 7], [0, 0, 1, 5, 7]) == [("global:0x0010@2", None)]
    assert ks.of("global:0x0010", [0, 0, 1, 0, 7], [0, 0, 1, 0, 9]) == []

    shared_leaf = {"id": "leaf_shared", "l": "Shared", "recs": ["global:0x0001"], "kids": [], "subs": []}
    still_leaf = {"id": "leaf_still", "l": "StillOnly", "recs": ["global:0x0002"], "kids": [], "subs": []}
    movie_leaf = {"id": "leaf_movie", "l": "MovieOnly", "mode": "Movie", "recs": ["global:0x0003"], "kids": [], "subs": []}
    parent = {"id": "parent", "l": "Submenu", "recs": [], "subs": [], "kids": [shared_leaf, still_leaf, movie_leaf]}
    tabs = [{"tab": "Shooting", "groups": [{"name": "G1", "rows": [parent], "extra": []}]}]
    doc = {
        "camera_model": "TEST-CAM", "firmware": "9.99",
        "settings": [
            {"key": "global:0x0001", "name": "Shared", "area": "global", "id": 1, "tab": "Shooting",
             "group": "G1", "order": 1, "row": ["Submenu", "Shared"], "row_at": [1, 0],
             "row_menus": ["Still", "Movie"], "in_sets": False, "modes": ""},
            {"key": "global:0x0002", "name": "StillOnly", "area": "global", "id": 2, "tab": "Shooting",
             "group": "G1", "order": 2, "row": ["Submenu", "StillOnly"], "row_at": [1, 1],
             "row_menus": ["Still"], "in_sets": False, "modes": ""},
            {"key": "global:0x0003", "name": "MovieOnly", "area": "global", "id": 3, "tab": "Shooting",
             "group": "G1", "order": 3, "row": ["Submenu", "MovieOnly"], "row_at": [1, 2],
             "row_mode": "Movie", "row_menus": ["Movie"], "in_sets": False, "modes": ""},
        ],
        "camera": {
            "model": "TEST-CAM", "section_counts": [1, 1], "tab_colors": {},
            "live_mode": {"key": "global:0x0001[0]", "modes": {"0": "Still", "1": "Movie"}},
            "menus": [
                {"name": "Still", "modes": ["Still"], "tabs": [{"tab": "Shooting", "groups": ["G1"]}]},
                {"name": "Movie", "modes": ["Movie"], "tabs": [{"tab": "Shooting", "groups": ["G1"]}]},
            ],
        },
        "menu": [{"tab": "Shooting", "group": "G1", "label": "Submenu", "order": 0}],
        "layouts": [{"signature": "0" * 16, "model": "TEST-CAM", "firmware": "9.99"}],
        "formats": [{"size": 16, "sections": [1, 1]}],
    }
    sets = pv.split_menus(doc, tabs, doc["camera"]["menus"])
    still_kids = sets[0]["tabs"][0]["groups"][0]["rows"][0]["kids"]
    movie_kids = sets[1]["tabs"][0]["groups"][0]["rows"][0]["kids"]
    assert [k["id"] for k in still_kids] == ["leaf_shared", "leaf_still"]
    assert [k["id"] for k in movie_kids] == ["leaf_shared", "leaf_movie"]
    assert still_kids[0] is shared_leaf and movie_kids[0] is shared_leaf

    shared_tree_doc = {
        "tabs": [{"tab": "Setup", "pages": [{"page": "1/1", "group": "Reset/Save Settings", "rows": [
            {"label": "Format", "state": "never", "why": "test", "options": [], "children": []},
            {"label": "FTP Transfer Func.", "state": "submenu", "why": "", "options": [], "children": [
                {"label": "FTP Transfer", "state": "never", "why": "test", "options": [], "children": []},
            ]},
        ]}]}],
        "modes": [{"mode": "Movie", "tabs": [{"tab": "Setup", "pages": [{"page": "1/1", "group": "Reset/Save Settings", "rows": [
            {"label": "Format", "state": "never", "why": "test", "options": [], "children": []},
            {"label": "FTP Transfer Func.", "state": "submenu", "why": "", "options": [], "children": [
                {"label": "FTP Transfer", "state": "never", "why": "test", "options": [], "children": []},
            ]},
            {"label": "Time Code Preset", "state": "never", "why": "test", "options": [], "children": []},
        ]}]}]}],
    }
    shared_doc = {
        **doc,
        "tabs": ["Setup"],
        "settings": [],
        "menu": [{"tab": "Setup", "group": "Reset/Save Settings", "label": "Format", "order": 0}],
        "camera": {
            **doc["camera"],
            "menus": [
                {"name": "Still", "modes": ["Stills"]},
                {"name": "Movie", "modes": ["Movie"]},
            ],
        },
    }
    cam_t = placement.Tree(shared_doc, shared_tree_doc)
    m_trees = placement.mode_trees(shared_doc, shared_tree_doc)
    shared_modes = collections.defaultdict(set)
    pv.mode_rows(cam_t, m_trees, cam_t.tabs, shared_modes=shared_modes)
    shared_sets = pv.split_menus(shared_doc, cam_t.tabs, shared_doc["camera"]["menus"], shared_modes=shared_modes)
    still_rows = shared_sets[0]["tabs"][0]["groups"][0]["rows"]
    movie_rows = shared_sets[1]["tabs"][0]["groups"][0]["rows"]
    assert [r["l"] for r in still_rows] == ["Format", "FTP Transfer Func."]
    assert [r["l"] for r in movie_rows] == ["Format", "FTP Transfer Func.", "Time Code Preset"]
    assert still_rows[0] is movie_rows[0]
    assert still_rows[1] is movie_rows[1]
    assert still_rows[1]["kids"][0] is movie_rows[1]["kids"][0]
    raw_tree_keys = {"kind", "opts", "st", "walk", "why"}
    for tabs_set in (shared_sets[0]["tabs"], shared_sets[1]["tabs"]):
        for node, _ in pv.menu_nodes(tabs_set):
            assert set(node) - raw_tree_keys <= NODE_MAY, node

    real_runs = tmp_path / "real_runs"
    frame = real_runs / "kit2_a" / "shots" / "0001.png"
    frame.parent.mkdir(parents=True)
    Image.new("RGB", (4, 4), (1, 2, 3)).save(frame)
    sym_runs = tmp_path / "sym_runs"
    sym_runs.symlink_to(real_runs, target_is_directory=True)
    viewer_dir = sym_runs / "_viewer"
    viewer_dir.mkdir()
    plan = pv.pack_plan({"../kit2_a/shots/0001.png"}, viewer_dir, sym_runs)
    assert plan == {"../kit2_a/shots/0001.png": (frame.resolve(), "frames/kit2_a/shots/0001.jpg")}

    pm_doc = {
        **doc,
        "menu": [{"tab": "Shooting", "group": "G1", "label": "Focus Area", "order": 0}],
        "settings": [
            {"key": "global:0x0001", "name": "Focus Area", "area": "global", "id": 1, "tab": "Shooting",
             "group": "G1", "order": 1, "row": ["Focus Area"], "row_at": [1], "in_sets": False, "modes": "",
             "values": [[0, "Wide"]]},
            {"key": "global:0x0002", "name": "Area Limit", "area": "global", "id": 2, "tab": "Shooting",
             "group": "G1", "order": 2, "row": ["Focus Area"], "row_at": [1], "under_option": "Wide",
             "in_sets": False, "modes": "", "values": [[0, "Off"]]},
        ],
    }
    pm = pv.public_menu(pm_doc, cam_menu=doc["camera"]["menus"][0])
    assert pm[0]["groups"][0]["rows"][0].get("single") is True

    pub_a1 = pv.public_data(definitions.load_public(paths.A1II), definitions.path(paths.A1II))
    assert pub_a1["live_mode"]["default"] == "Stills"


@needs_node
def test_js_viewer_helpers_rail_bounds_checksum_errors_and_notices(viewer):
    """M2-M8, L1-L2, and 2-byte @offset bounds checks in proof_viewer.html."""
    c0 = PAGE.index("const color = ")
    color_js = PAGE[c0:PAGE.index("\n};\n", c0) + 4]
    script = (
        page_function("isSingleNode")
        + color_js
        + page_function("coverage")
        + page_function("classes")
        + page_function("keyAt")
        + page_function("locateIn")
        + page_function("fileNotice")
        + page_function("menuTitle")
        + page_function("showInLayout")
        + page_function("screenEl")
        + """
const own = (o, k) => (o && Object.prototype.hasOwnProperty.call(o, k) ? o[k] : undefined);
const R = {
  "global:0x0001": { k: "global:0x0001", n: "Focus Area", vals: [[0, "Wide"]] },
  "global:0x0002": { k: "global:0x0002", n: "Rail Pane Setting", vals: [[0, "On"]] },
  "global:0x0003": { k: "global:0x0003", n: "Also Kept Setting", vals: [[0, "Off"]] },
  "global:0x0010@2": { k: "global:0x0010@2", n: "Packed", vals: [[0, "A"]] },
};
const rowsOf = (rs) => rs.map((r) => [r]);
const recsOf = (n) => (n.recs || []).map((k) => R[k]).filter(Boolean);
const keepNode = () => true;
const keepRec = () => true;
const railOf = (n) => ({
  panes: [{ opt: 0, label: "Wide", node: { kids: n.kids }, rs: [{ k: "global:0x0002" }] }],
  also: { id: "scr:also", kids: [{ id: "achild", l: "Also", recs: ["global:0x0003"], subs: [], kids: [] }] },
});
const DATA = { colors: { Good: [10, 20, 30], BadLen: [10, 20], BadRange: [0, 256, 0], __proto__: [1, 2, 3] },
               foreign: null, menu_names: ["Still", "Movie"], menu_name: "Still",
               live_mode: { key: "global:0x0001", default: "Still", modes: { "0": "Stills", "1": "Movie" } } };
const VIEWER = { docs: "https://example.test/" };
const DEF_FW = "";
const ALL_MENU = "All";
const MENU_SETS = [{ name: "Still" }, { name: "Movie" }];
const SETS = { Still: [], Movie: [], All: [] };
let MENU_NAMES = ["Still", "Movie", "All"], MENU_NOW = "Still";
const firmware = () => "4.00";
const cameraWords = (m, f) => `${m} ${f}`;
let modeCode = 1;
const valueIn = () => modeCode;
const fit = () => {};
const els = new Map();
const $ = (id) => {
  if (!els.has(id)) els.set(id, { textContent: "", title: "", hidden: false, classList: { remove() {} },
                                   children: [], replaceChildren(...a) { this.children = a; }, querySelector() { return null; } });
  return els.get(id);
};
const el = (tag, props = {}, ...children) => ({ tag, props, children, addEventListener() {} });
const CLS = ["structure", "proved", "inferred", "other", "unmapped", "partly"];
const CLS_COLOR = ["#888", "#0a0", "#08a", "#a80", "#444", "#aa0"];
const DIFF = "#e83ad8";
const cmpLegend = () => "differs";
const keysFor = (sec, id) => (id === 0x10 ? ["global:0x0010@2"] : []);
const statusOfKeys = () => 1;
const elemKey = (r, i) => `elem:${i}`;
let L = { f: { size: 8, sections: [{ index: 0, recs: [] }] }, open: new Set() };
coverage();
const covText = JSON.stringify($("cov").children);

// Bounds guard in classes/keyAt for short @offset record (bytes 0..2 inside, byte 3 past r.end)
const shortRec = { off: 0, end: 8 + 3, id: 0x10, sec: 0, size: 1 };
const clsArr = classes({ size: 20, sections: [{ index: 0, recs: [shortRec] }] });
const kAt = [keyAt(shortRec, 8), keyAt(shortRec, 10), keyAt(shortRec, 11)];

// Two-pane locateIn + isSingleNode + screenEl rail button never calls show("detail")
const screenNode = {
  id: "scr", l: "Focus Area", single: true, screen: 0, recs: ["global:0x0001"], subs: [],
  kids: [{ id: "pchild", l: "Rail", recs: ["global:0x0002"], subs: [], kids: [] }],
};
const tabs = [{ tab: "Focus", groups: [{ name: "G0", rows: [screenNode], extra: [] }], others: [] }];
const hitPane = locateIn(tabs, "global:0x0002");
const hitAlso = locateIn(tabs, "global:0x0003");
const singleCheck = [isSingleNode(screenNode), isSingleNode({ ...screenNode, subs: [{ name: "S", keys: ["global:0x0002"] }] })];

const state = { pane: {}, item: null };
let showedDetail = false;
const show = (what) => { if (what === "detail") showedDetail = true; };
const draw = () => {};
const refocusRail = () => {};
const drawnLabel = (n) => n.l;
const RAIL_TIP = "";
const colGrip = () => el("span");
const itemEl = (x) => el("li", {}, x.id);
const scrWrap = screenEl({ split: { node: screenNode, panes: railOf(screenNode).panes, sel: railOf(screenNode).panes[0], sid: "s" } }, [], false);
const railUl = scrWrap.children.find((c) => c.tag === "ul");
railUl.children[0].children[0].props.onclick();

// fileNotice mode mismatch warning vs Stills/Still equivalence + menuTitle
fileNotice({ model: "ILCE-1M2", firmware: "4.00" }, "clip.DAT");
const msgMovie = JSON.stringify($("notice").children);
const noticeShownMovie = !$("notice").hidden;
modeCode = 0;
fileNotice({ model: "ILCE-1M2", firmware: "4.00" }, "stills.DAT");
const noticeHiddenStills = $("notice").hidden;

menuTitle();
const mtitleStill = $("mtitle").textContent, mnoteStill = $("mnote").textContent;
MENU_NOW = "All";
menuTitle();
const mtitleAll = $("mtitle").textContent;
MENU_NOW = "Still";

// showInLayout tolerating SecurityError from history.replaceState/pushState
const history = {
  replaceState() { throw new Error("SecurityError"); },
  pushState() { throw new Error("SecurityError"); },
};
let modeSet = null;
const spotOf = () => ({ kind: "rec", rec: { off: 16, end: 24, sec: 0 }, part: [0, 2] });
const reveal = () => {};
const setMode = (m) => { modeSet = m; };
const intoView = () => {};
const C = { cursor: 0, mark: null };
showInLayout("global:0x0010@2", false);

console.log(JSON.stringify({
  colors: [color("Good"), color("BadLen"), color("BadRange"), color("__proto__")],
  covNaN: covText.includes("NaN"),
  clsShortInBounds: clsArr[10] === 1 && clsArr[11] === 0,
  kAt,
  hitPane, hitAlso, singleCheck,
  railPaneState: [state.pane.scr, state.item, showedDetail],
  movieWarn: msgMovie.includes("Movie") && noticeShownMovie,
  noticeHiddenStills,
  mnoteStill, mtitleStill, mtitleAll,
  modeSetAfterSecErr: modeSet,
}));
"""
    )
    r = subprocess.run(["node", "-e", script], capture_output=True, text=True, timeout=60)
    assert r.returncode == 0, r.stderr
    got = json.loads(r.stdout)
    assert got["colors"] == ["rgb(10,20,30)", "var(--muted)", "var(--muted)", "var(--muted)"]
    assert not got["covNaN"]
    assert got["clsShortInBounds"] is True and got["kAt"] == ["elem:0", "global:0x0010@2", None]
    assert got["hitPane"] == {"state": {"tab": "Focus", "group": "g:G0", "item": "pchild"}, "pane": ["scr", "Wide"]}
    assert got["hitAlso"] == {"state": {"tab": "Focus", "group": "g:G0", "item": "achild"}, "open": "scr:also"}
    assert got["singleCheck"] == [True, False]
    assert got["railPaneState"] == ["Wide", "scr", False]
    assert got["movieWarn"] is True and got["noticeHiddenStills"] is True
    assert got["mnoteStill"] == "" and got["mtitleStill"] == "Still menu" and got["mtitleAll"] == "All menus"
    assert got["modeSetAfterSecErr"] == "layout"

    # Full-page node check via viewer_look: screen rail click stays in menu mode, #other without L.f errors cleanly, #other bad checksum resets input
    good = SAMPLE.read_bytes()
    bad = good[:-1] + bytes([good[-1] ^ 0xFF])
    look_js = """
const toBuf = (k) => Uint8Array.from(atob(FILES[k]), (c) => c.charCodeAt(0)).buffer;
L.f = null;
const fakeOther = { files: [{ name: "bad.DAT", arrayBuffer: async () => new Uint8Array([1, 2, 3]).buffer }], value: "x" };
await $("other").listeners.change[0]({ target: fakeOther });
const noLfMsg = $("othermsg").textContent;
openInViewer(toBuf("sample"), "sample.DAT");
const badTarget = { files: [{ name: "bad.DAT", arrayBuffer: async () => toBuf("bad") }], value: "bad.DAT" };
await $("other").listeners.change[0]({ target: badTarget });
const badSumMsg = $("othermsg").textContent;
const resetAfterErr = badTarget.value;
const screenElCheck = typeof screenEl === "function";
console.log(JSON.stringify({ noLfMsg, badSumMsg, resetAfterErr, screenElCheck }));
"""
    res = viewer_look(viewer / "site" / "index.html", {"sample": good, "bad": bad}, look=look_js)
    assert "noLfMsg" in res, res
    assert "Open a settings file first" in res["noLfMsg"]
    assert "checksum mismatch" in res["badSumMsg"] and res["resetAfterErr"] == ""
    assert res["screenElCheck"] is True


def test_upright_frame_preferred_and_edges_events_respect_held(runs, monkeypatch):
    """frame() prefers upright/ over shots/, and from_edges / from_events collect edge & event frames while
    leaving out any run marked held (NO_READER_MARKER)."""
    from camkit.vlm import NO_READER_MARKER
    run = runs / "kit2_a"
    (run / "upright").mkdir(parents=True, exist_ok=True)
    Image.new("RGB", (6, 8), (0, 255, 0)).save(run / "upright" / "0001.png")
    (run / "edges.jsonl").write_text(json.dumps({
        "area": "Spot: M",
        "frames": {"low": ["0001.png"]},
        "values": {"low": {"set1:0x0003": 80}},
    }) + "\n", encoding="utf-8")
    (run / "events.jsonl").write_text(json.dumps({
        "kind": "note_check",
        "frame": "0001.png",
        "changes": [{"key": "global:0x0001", "before": 0, "after": 1}],
    }) + "\n", encoding="utf-8")
    monkeypatch.setattr(pv, "RUN_ROOT", runs)
    assert pv.frame(run, "0001.png", runs / "_viewer") == "../kit2_a/upright/0001.png"

    keys = pv.Keys([{"key": "global:0x0001"}, {"key": "set:0x0003"}])
    ev = collections.defaultdict(list)
    pv.from_edges(run, keys, runs / "_viewer", ev)
    pv.from_events(run, keys, runs / "_viewer", ev)
    assert ev["set:0x0003"][0]["how"] == "edge" and ev["set:0x0003"][0]["v"] == 80
    assert ev["set:0x0003"][0]["frames"] == [["../kit2_a/upright/0001.png", "low"]]
    assert ev["global:0x0001"][0]["how"] == "event" and ev["global:0x0001"][0]["v"] == 1

    (run / NO_READER_MARKER).write_text("held\n", encoding="utf-8")
    ev_held = collections.defaultdict(list)
    pv.from_edges(run, keys, runs / "_viewer", ev_held)
    pv.from_events(run, keys, runs / "_viewer", ev_held)
    assert ev_held == {}


def test_records_and_public_records_export_shown_as_unit_and_vsv():
    """Both local records() and public_records() carry sa (shown_as), u (unit), and vsv (video_system_values)
    when present on the setting."""
    doc = {
        "camera": {"file": {"magic": {"at": "0x00", "bytes": "S"}}},
        "settings": [{
            "key": "global:0x0001",
            "name": "Percent Value",
            "group": "Exposure",
            "values": [],
            "range": [0, 10000],
            "unit": "%",
            "shown_as": {"divide": 100, "decimals": 0},
            "video_system_values": {"NTSC": [0], "PAL": [1]},
        }],
    }
    loc = pv.records(doc, {})[0]
    pub = vp.public_records(doc)[0]
    for rec in (loc, pub):
        assert rec["sa"] == {"divide": 100, "decimals": 0}
        assert rec["u"] == "%"
        assert rec["vsv"] == {"NTSC": [0], "PAL": [1]}


@needs_node
def test_proof_viewer_helpers_and_ui_elements(viewer):
    """Proof Viewer JS helpers format shown_as + raw codes together (fmtWithRaw), flag other-system values
    via vsv, route edge evidence cleanly, and the page carries #lay-detail, .cell-pop, and .main-tiles."""
    code = (
        "".join(page_function(n) for n in ("own", "shownNumber", "label", "otherSystemOf", "fmtWithRaw", "tileKeys", "describeV", "tileText", "galleryParts"))
        + page_line("HOW")
        + "\nconst known = (v) => v !== null && v !== undefined;\n"
        + """
const rPct = { k: "k1", vals: [], rg: true, sa: { divide: 100, decimals: 0 }, u: "%" };
const rList = { k: "k2", vals: [[0, "AWB"], [1, "Daylight"]] };
const rVsv = { k: "k3", vals: [[1, "24p"], [2, "25p"]], vsv: { NTSC: [1], PAL: [2] } };
const rWb = { k: "k4", n: "White Balance Adjustment A-B Auto", vals: [], rg: true, nf: { kind: "directional", negative: "B", positive: "A", zero: "0", divide: 1000, decimals: 1 } };
const rIv = { k: "k5", n: "Shooting Start Time", rp: ["Interval Shoot Func.", "Shooting Start Time"], u: "sec", vals: [[5, "5"], [65, "65"]], rg: true, nf: { kind: "mm_ss" } };
const parts = galleryParts({ k: "k1", ev: [{ v: 80, how: "edge", frames: [] }, { v: 1, how: "proof", frames: [] }] }, undefined);
console.log(JSON.stringify({
  shown: shownNumber(rPct, 9250),
  fmtPct: fmtWithRaw(rPct, 9250),
  fmtList: fmtWithRaw(rList, 0),
  fmtWb: fmtWithRaw(rWb, -3500),
  fmtWbZero: fmtWithRaw(rWb, 0),
  shownIvLong: shownNumber(rIv, 90),
  shownIvShort: shownNumber(rIv, 5),
  lblIvSampleShort: label(rIv, 5),
  fmtIvSampleLong: fmtWithRaw(rIv, 65),
  otherPal: otherSystemOf(rVsv, 2, "NTSC"),
  sameNtsc: otherSystemOf(rVsv, 1, "NTSC"),
  edgeHow: HOW.edge,
  edgeCount: parts.edge.length,
  proofCount: parts.proofs.length,
}));
"""
    )
    r = subprocess.run(["node", "-e", code], capture_output=True, text=True, timeout=60)
    assert r.returncode == 0, r.stderr
    got = json.loads(r.stdout)
    assert got == {
        "shown": "92.5 %",
        "fmtPct": "92.5 % [9250]",
        "fmtList": "AWB [0]",
        "fmtWb": "B3.5 [-3500]",
        "fmtWbZero": "0",
        "shownIvLong": "01:30 (90 sec)",
        "shownIvShort": "5 sec",
        "lblIvSampleShort": "5 sec",
        "fmtIvSampleLong": "01:05 (65 sec) [65]",
        "otherPal": "PAL",
        "sameNtsc": None,
        "edgeHow": "edge check",
        "edgeCount": 1,
        "proofCount": 1,
    }
    html = (pv.ROOT / "kit" / "tools" / "proof_viewer.html").read_text(encoding="utf-8")
    assert 'id="lay-detail"' in html and ".cell-pop" in html and ".main-tiles" in html
    assert "r.help ||" in html and "r.note ||" in html and "aspect-ratio: 4 / 3" not in html
    # Full-page node check via viewer_look verifies video system badge on #file and help/note search in r.text
    res = viewer_look(viewer / "site" / "index.html", sample_files(), look="""
openInViewer(Uint8Array.from(atob(FILES.sample), (c) => c.charCodeAt(0)).buffer, "sample.DAT");
setCompare(0, 1);
draw();
const cmpHtml = $("ilist").children.length;
const fileTxt = $("file").textContent;
const anyWithHelp = Object.values(R).find((x) => x.help);
const helpInText = !anyWithHelp || anyWithHelp.text.includes(anyWithHelp.help.toLowerCase().slice(0, 12));
console.log(JSON.stringify({ fileTxt, helpInText, hasLayDetail: !!$("lay-detail"), cmpOk: cmpHtml > 0 }));
""")
    assert ("NTSC" in res["fileTxt"] or "PAL" in res["fileTxt"]), res
    assert res["helpInText"] is True and res["hasLayDetail"] is True and res["cmpOk"] is True


@needs_node
def test_single_file_viewer_gzip_roundtrip_determinism_and_compact_size(viewer, built_public_viewer, tmp_path):
    """Single-file camset-viewer.html compresses payloads with deterministic gzip, unpacks via DecompressionStream in
    Node/browser, and shrinks all 16 shipped definitions cleanly below 4 MB."""
    _, out_single = built_public_viewer
    single_two = viewer / "camset-viewer.html"
    single_res = viewer_look(single_two, sample_files())
    assert single_res["camera"] == A1 and single_res["records"] > 1000 and single_res["loaded"] == []

    # Determinism check on a 2-camera subset (fast) + full 16-camera size check on the module fixture.
    defs_two = two_definitions(tmp_path)
    out_a = tmp_path / "a.html"
    out_b = tmp_path / "b.html"
    with pytest.MonkeyPatch.context() as mp:
        mp.setattr(definitions, "DIR", defs_two)
        mp.setattr(vp, "RUN_ROOT", None, raising=False)
        mp.setattr(pv, "RUN_ROOT", None)
        vp.public_main(str(out_a), single=True)
        vp.public_main(str(out_b), single=True)
    assert out_a.read_bytes() == out_b.read_bytes(), "mtime=0 makes single-file viewer builds deterministic"
    bytes_full = out_single.read_bytes()
    assert len(bytes_full) < 4_000_000, f"expected compact gzipped viewer < 4 MB, got {len(bytes_full):,} bytes"


def test_viewer_public_standalone_import_populates_titles():
    """Importing viewer_public directly in a fresh interpreter lazily loads proof_viewer for main and my_menu titles."""
    kit_dir = str(Path(vp.__file__).resolve().parents[1])
    tools_dir = str(Path(vp.__file__).resolve().parent)
    script = (
        f"import sys; sys.path[:0] = [{kit_dir!r}, {tools_dir!r}]; "
        "import viewer_public as vp; "
        "from camkit import definitions; "
        "assert 'proof_viewer' not in sys.modules; "
        "p = definitions.DIR / 'ILCE-1M2_fw4.00.json'; "
        "doc = definitions.load_public(p); "
        "d = vp.public_data(doc, p); "
        "assert 'proof_viewer' in sys.modules; "
        "assert d['main'] is not None and d['my_menu'] is not None; "
        "print('OK')"
    )
    res = subprocess.run([sys.executable, "-c", script], capture_output=True, text=True, check=False)
    assert res.returncode == 0, res.stderr
    assert res.stdout.strip() == "OK"


@needs_node
def test_public_viewer_renders_all_16_cameras_and_single_decompression(built_public_viewer, tmp_path):
    """All 16 shipped definitions build and render in Node VM, --single unpacks gzip via DecompressionStream,
    and corrupted compressed payloads fail cleanly without hanging."""
    out_dir, out_single = built_public_viewer

    cameras = sorted(p.stem for p in (ROOT / "editor" / "definitions").glob("*.json"))
    assert len(cameras) >= 16
    for key in cameras:
        assert (out_dir / "data" / f"{key}.js").is_file()

    # 1. Verify --single gzip decompression path via DecompressionStream in Node VM.
    single_res = viewer_look(
        out_single,
        {},
        data=False,
        look="console.log(JSON.stringify({ camera: DATA.camera, recs: Object.keys(R).length, tabs: $('tabs').children.length }));",
    )
    assert "failed" not in single_res, single_res
    assert single_res["camera"] == cameras[0]
    assert single_res["recs"] > 100 and single_res["tabs"] >= 3

    # 2. Verify corrupted gzip payload renders an explicit error banner without crashing.
    bad_html = out_single.read_text(encoding="utf-8")
    m = re.search(r'(\{"gz":")([A-Za-z0-9+/=]+)("\})', bad_html)
    assert m, "expected inline gzip payload in --single html"
    corrupt_html = bad_html[:m.start()] + '{"gz":"bm90LWd6aXA="}' + bad_html[m.end():]
    corrupt_path = tmp_path / "corrupt-viewer.html"
    corrupt_path.write_text(corrupt_html, encoding="utf-8")
    corrupt_res = viewer_look(corrupt_path, {}, data=False)
    assert "failed" in corrupt_res and "could not load" in corrupt_res["body"], corrupt_res

    # 3. Boot and draw every one of the 16 shipped cameras in one Node worker process, and verify Focus Area / single parity.
    cam_scripts_all: dict[str, str] = {}
    for key in cameras:
        cam_js = (out_dir / "data" / f"{key}.js").read_text(encoding="utf-8")
        cam_scripts_all[key] = cam_js
        cam_data = data_scripts(cam_js)[key]
        assert len(cam_data.get("menus") or []) >= 2, f"{key}: expected >= 2 camera menus"
        has_draft_recs = any(r.get("draft") for r in (cam_data.get("records") or {}).values())
        for b in cam_data["menus"]:
            screens = [x for x, _ in pv.menu_nodes(b["tabs"]) if x.get("screen") is not None]
            has_fa_node = any(x["l"] == "Focus Area" for x, _ in pv.menu_nodes(b["tabs"]))
            if has_draft_recs or b["name"] == "Still" or has_fa_node:
                assert any(
                    x["l"] == "Focus Area" and x.get("single") is True and x.get("kids")
                    for x in screens
                ), (key, b["name"], screens)
            assert "Focus Area memory (horizontal)" not in {x["l"] for x in screens}, (key, b["name"])
            for x, _ in pv.menu_nodes(b["tabs"]):
                if x.get("recs") and x.get("kids"):
                    assert x.get("single") is True, (key, b["name"], x["l"])
                if not x.get("recs"):
                    assert "single" not in x, (key, b["name"], x["l"])
    html_src = (out_dir / "index.html").read_text(encoding="utf-8")
    mod_start = html_src.index('<script type="module">') + len('<script type="module">')
    inline_js = "".join(m.group(1) for m in re.finditer(r"<script>\n(.*?)</script>", html_src, re.S))
    mod_js = html_src[mod_start:html_src.rindex("</script>")]
    batch_dir = tmp_path / "batch_16"
    batch_dir.mkdir(exist_ok=True)
    (batch_dir / "index.html").write_text(html_src, encoding="utf-8")
    (batch_dir / "stub.js").write_text("", encoding="utf-8")
    look_tail = (
        "setMode('layout'); setMode('menu'); "
        "console.log(JSON.stringify({ camera: DATA.camera, recs: Object.keys(R).length, "
        "tabs: $('tabs').children.length, rows: $('ilist').children.length }));"
    )
    proc = subprocess.Popen(
        ["node", str(ROOT / "kit" / "tests" / "page_harness.js"), "--worker", str(batch_dir / "stub.js")],
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, encoding="utf-8", bufsize=1,
    )
    try:
        for idx, key in enumerate(cameras):
            cam_script = {f"data/{key}.js": cam_scripts_all[key]}
            code = (
                f"const STORAGE = true, DATA_SCRIPTS = {json.dumps(cam_script)}, OPEN = [];\n"
                + VIEWER_PREFIX
                + f"location.search = '?camera=' + encodeURIComponent({json.dumps(key)});\n"
                + "const FILES = {};\n"
                + inline_js
                + "globalThis.__run = (async () => { try {\n"
                + mod_js + "\n" + look_tail
                + "\n} catch (e) { console.log(JSON.stringify({ failed: String(e && e.message), body: document.body.textContent })); } })();\n"
                + "__run"
            )
            proc.stdin.write(json.dumps({"id": idx, "filename": f"{key}.js", "code": code}) + "\n")
            proc.stdin.flush()
            resp_line = proc.stdout.readline()
            assert resp_line, f"{key}: worker exited: {proc.stderr.read()}"
            resp = json.loads(resp_line)
            assert resp["ok"], f"{key}: {resp['stderr']}"
            res = json.loads(resp["stdout"])
            assert "failed" not in res, f"{key}: {res}"
            assert res["camera"] == key
            assert res["recs"] > 100 and res["tabs"] >= 3 and res["rows"] >= 1, (key, res)
    finally:
        if proc.stdin:
            proc.stdin.close()
        proc.wait(timeout=10)

    # 4. Verify screen row labeling and Memories tab across representative variants (main_tiles, no main_tiles, modes: {}).
    pub_a1 = data_scripts((out_dir / "data" / f"{A1}.js").read_text(encoding="utf-8"))[A1]
    a1_screens = [x["l"] for x, _ in pv.menu_nodes(pub_a1["menus"][0]["tabs"]) if x.get("screen") is not None]
    assert "Focus Area" in a1_screens and "Focus Area memory (horizontal)" not in a1_screens, a1_screens

    mem_look = """
    const memChildKey = (() => {
      const seek = (nodes, underMem) => {
        for (const n of nodes) {
          const hitMem = underMem || n.l === 'Camera Set. Memory' || n.l === 'Recall Camera Setting';
          if (hitMem && n.recs && n.recs.length) return n.recs[0];
          const k = seek(n.kids || [], hitMem);
          if (k) return k;
        }
        return null;
      };
      for (const t of DATA.menu) for (const g of t.groups || []) {
        const k = seek(g.rows || [], false);
        if (k) return k;
      }
      return null;
    })();
    if (memChildKey) openInMenu(memChildKey);
    const shortcutTools = [...$('dbody').querySelectorAll('.tools button')].map((b) => b.textContent);
    const tabTexts = $('tabs').children.map((li) => li.textContent);
    const memBtn = [...$('tabs').querySelectorAll('button')].find((b) => b.textContent.startsWith('Memories'));
    if (memBtn) memBtn.click();
    const groups = [...$('glist').querySelectorAll('button')].map((b) => b.textContent);
    const rows = [...$('ilist').querySelectorAll('.item')].map((x) => ({ nm: x.querySelector('.nm')?.textContent, vl: x.querySelector('.vl')?.textContent }));
    const firstRow = $('ilist').querySelector('.item');
    if (firstRow) firstRow.click();
    console.log(JSON.stringify({ memChildKey, shortcutTools, tabTexts, memTitle: memBtn ? memBtn.textContent : '', groups, rows, detail: $('dbody').textContent }));
    """
    for cam_key, want_first_group in (
        (A1, "Stills"),                  # multi-mode + main_tiles HUD
        ("ILCE-7M5_fw2.00", "Stills"),   # multi-mode without main_tiles -> representative HUD fallback
        ("ILME-FX3_fw7.02", "Memories"), # dial-less, modes: {} -> 3 banks fallback
        ("ZV-E1_fw2.02", "Stills"),      # dial-less with 4 shooting mode memory banks
        ("ZV-E10M2_fw1.02", "Stills"),   # dial-less with 4 shooting mode memory banks
        ("ILME-FX30_fw6.01", "Memories"),
        ("ILCE-1_fw4.00", "Memories"),
        ("ILCE-7SM3_fw5.01", "Memories"),
    ):
        cam_script = {f"data/{cam_key}.js": (out_dir / "data" / f"{cam_key}.js").read_text(encoding="utf-8")}
        mres = viewer_look(out_dir / "index.html", {}, camera=cam_key, data_scripts=cam_script, look=mem_look)
        assert "failed" not in mres, (cam_key, mres)
        assert mres["memChildKey"], cam_key
        assert any(t.startswith("Open Memories 1, 2, 3") for t in mres["shortcutTools"]), (cam_key, mres)
        assert mres["memTitle"].startswith("Memories 1, 2, 3"), (cam_key, mres)
        mm_idx = next((i for i, t in enumerate(mres["tabTexts"]) if t.startswith("My Menu")), None)
        shoot_idx = next((i for i, t in enumerate(mres["tabTexts"]) if t.startswith("Shooting")), None)
        mem_idx = next((i for i, t in enumerate(mres["tabTexts"]) if t.startswith("Memories 1, 2, 3")), None)
        if mm_idx is not None and shoot_idx is not None:
            assert mm_idx < shoot_idx, (cam_key, mres["tabTexts"])
        if mem_idx is not None:
            setup_idx = next((i for i, t in enumerate(mres["tabTexts"]) if t.startswith("Setup")), None)
            if setup_idx is not None:
                assert setup_idx < mem_idx, (cam_key, mres["tabTexts"])
        assert want_first_group in mres["groups"][0], (cam_key, mres["groups"])
        assert len(mres["rows"]) >= 3 and "differ from Live settings:" in mres["detail"], (cam_key, mres)


LOCAL_PARITY_SCRIPT = """
const tabs0 = $("tabs").children.map((li) => li.textContent);
const expertBtn0 = { hidden: $("expert").hidden, pressed: $("expert").getAttribute("aria-pressed"), text: $("expert").textContent };
const hiddenInInit = [...$("ilist").querySelectorAll(".rowbadge")].map((b) => b.textContent);

// 1. Local Show hidden (+N) toggle & Unmapped records visibility + badges.
$("expert").click();
const tabsOn = $("tabs").children.map((li) => li.textContent);
const expertPressedOn = $("expert").getAttribute("aria-pressed");
const expKey = Object.keys(R).find((k) => R[k].x && (locate(k) || MENU_NAMES.some((m) => locateIn(SETS[m], k)))) || Object.keys(R).find((k) => R[k].x);
openInMenu(expKey);
const expBadges = [...$("ilist").querySelectorAll('.item[aria-current="true"] .rowbadge')].map((b) => b.textContent);
const expDetail = $("dbody").textContent;
const rawKey = Object.keys(R).find((k) => R[k].raw !== undefined);
openInMenu(rawKey);
const rawBadges = [...$("ilist").querySelectorAll('.item[aria-current="true"] .rowbadge')].map((b) => b.textContent);
const rawDetail = $("dbody").textContent;
$("expert").click();

// 2. Folded rows by default + ArrowDown/Up without toggling + ArrowRight/Left expand/enter/back/collapse + #expand-all.
const focusTab = [...$("tabs").querySelectorAll("button")].find((b) => b.textContent.startsWith("Focus"));
focusTab.click();
const afGrp = [...$("glist").querySelectorAll("button")].find((b) => /Focus Area/.test(b.textContent));
if (afGrp) afGrp.click();
const faCollapsed = [...$("ilist").querySelectorAll(".item")].find((e) => ["▸ Focus Area", "▾ Focus Area", "Focus Area"].includes(e.querySelector(".nm")?.textContent.trim()));
if (faCollapsed) { state.item = faCollapsed.getAttribute("data-id"); draw(); }
const faBefore = faCollapsed ? {
  nm: faCollapsed.querySelector(".nm").textContent,
  vl: faCollapsed.querySelector(".vl").textContent,
  expHidden: $("expand-all").hidden,
  expText: $("expand-all").textContent,
} : null;

const fireKey = (key) => {
  for (const f of document.listeners.keydown || []) f({ key, target: document.body, preventDefault() {}, stopPropagation() {} });
};
fireKey("ArrowDown");
const faAfterDown = [...$("ilist").querySelectorAll(".item")].find((e) => e.getAttribute("data-id") === faCollapsed.getAttribute("data-id"))?.querySelector(".nm")?.textContent;
state.item = faCollapsed.getAttribute("data-id"); draw();
fireKey("ArrowRight");
const faExpandedEl = [...$("ilist").querySelectorAll(".item")].find((e) => e.getAttribute("data-id") === faCollapsed.getAttribute("data-id"));
const faExpandedNm = faExpandedEl ? faExpandedEl.querySelector(".nm").textContent : "";
fireKey("ArrowRight");
const enteredChildId = state.item;
fireKey("ArrowLeft");
const backToParentId = state.item;
// Default fold_arrow_mode ("camera") leaves parent open on ArrowLeft and moves out to Groups/Menu.
fireKey("ArrowLeft");
const faCameraModeStayedOpen = !!([...$("ilist").querySelectorAll(".item")].find((e) => e.getAttribute("data-id") === faCollapsed.getAttribute("data-id"))?.querySelector(".nm")?.textContent || "").startsWith("▾");
state.item = faCollapsed.getAttribute("data-id"); draw();
// Opt-in "tree" mode collapses open parent on first ArrowLeft.
pvSetFoldArrows("tree");
fireKey("ArrowLeft");
const faCollapsedAgain = [...$("ilist").querySelectorAll(".item")].find((e) => e.getAttribute("data-id") === faCollapsed.getAttribute("data-id"))?.querySelector(".nm")?.textContent;
pvSetFoldArrows("camera");

// #expand-all -> Expand all -> Collapse all
$("expand-all").click();
const expAfterClick = { text: $("expand-all").textContent, hasScreen: !!$("ilist").querySelector(".screenview") };
$("expand-all").click();
const expAfterSecondClick = { text: $("expand-all").textContent, hasScreen: !!$("ilist").querySelector(".screenview") };

// 3. Nested search auto-expand + fromHash auto-expand.
const wbTab = [...$("tabs").querySelectorAll("button")].find((b) => b.textContent.startsWith("Exposure/Color"));
wbTab.click();
const wbGrp = [...$("glist").querySelectorAll("button")].find((b) => b.textContent.includes("White Balance"));
if (wbGrp) wbGrp.click();
const nestedOpt = (() => {
  for (const t of DATA.menu) for (const g of t.groups) for (const r of g.rows) {
    const subGrp = r.l === "White Balance" && (r.kids || []).find((k) => k.kids && k.kids.length);
    if (subGrp) return { tab: t.tab, group: "g:" + g.name, child: subGrp.kids[0], parent: r };
  }
  return null;
})();
state.q = nestedOpt ? nestedOpt.child.l : "";
draw();
const searchTexts = $("ilist").textContent;
state.q = "";
draw();
const collapsedAfterClear = $("ilist").textContent;
location.hash = "#" + encodeURIComponent([nestedOpt.tab, nestedOpt.group, nestedOpt.child.id].join("|"));
fromHash();
draw();
const hashCurId = state.item;
const hashHasChild = !![...$("ilist").querySelectorAll(".item")].find((e) => e.getAttribute("data-id") === nestedOpt.child.id);
// Collapse everything back cleanly.
while (state.open.size) { state.open.clear(); }

// 4. Memories 1, 2, 3 sidebar + section switch/compare + shortcut from Camera Set. Memory / Recall Camera Setting.
const recallKey = "global:0x0b8d";
openInMenu(recallKey);
const recallTools = [...$("dbody").querySelectorAll(".tools button")].map((b) => b.textContent);
const openMemBtn = [...$("dbody").querySelectorAll(".tools button")].find((b) => b.textContent.startsWith("Open Memories"));
openMemBtn.click();
const activeAfterShortcut = state.tab;
const cmpBtn = [...$("dbody").querySelectorAll(".tools button")].find((b) => b.textContent === "Compare with Live settings");
if (cmpBtn) cmpBtn.click();
const cmpState = { show: CMP.show, with: CMP.with };

console.log(JSON.stringify({
  tabs0, expertBtn0, hiddenInInit, tabsOn, expertPressedOn,
  expBadges, expDetail, rawBadges, rawDetail,
  faBefore, faAfterDown, faExpandedNm, enteredChildId, backToParentId,
  faCameraModeStayedOpen, faCollapsedAgain, expAfterClick, expAfterSecondClick,
  searchHasChild: nestedOpt && searchTexts.includes(nestedOpt.child.l),
  parentStartsFoldedAfterClear: nestedOpt && collapsedAfterClear.includes("▸ " + nestedOpt.parent.l),
  hashMatchedChild: hashCurId === nestedOpt.child.id && hashHasChild,
  recallTools, activeAfterShortcut, cmpState,
}));
"""


@needs_node
def test_local_viewer_hidden_toggle_folding_keyboard_hash_and_memories(clone, monkeypatch, capsys):
    """End-to-end check on the rebuilt local Proof Viewer (`clone` + sample `.DAT`):
    - `records` exports `x` for expert records and local UI hides `x`/`set:`/`Unmapped records` behind `Show hidden (+N)`
    - `tree_menu` keeps `'Focus Area'` labeled `'Focus Area'` and primary rows `single: True` with folded `kids`
    - ArrowUp/Down move selection without toggling, ArrowRight/Left expand/step/collapse, #expand-all works
    - `#q` search, `#hash` restore (`fromHash`), and `openInMenu` auto-expand ancestors
    - `My Menu` sits before `Shooting` (after `Main` when present); `Memories 1, 2, 3` sits after `Setup`, shows HUD summary + Live diffs, and links from `Recall Camera Setting`."""
    mapped_camera(clone / "runs" / A1, a_key(clone))
    monkeypatch.setenv("CAMSET_CAMERA", A1)
    out = build(monkeypatch, capsys, "--values", str(SAMPLE))
    page = Path(out[-1])
    data = page_data_of(page)

    assert any(r.get("x") for r in data["records"].values()), "local records() must export x for expert records"
    stills_tabs = data["menus"][0]["tabs"]
    by_label = {x["l"]: x for x, p in pv.menu_nodes(stills_tabs) if len(p) == 1}
    assert "Focus Area" in by_label and by_label["Focus Area"].get("screen") is not None
    assert "Focus Area memory (horizontal)" not in {x["l"] for x, _ in pv.menu_nodes(stills_tabs) if x.get("screen") is not None}
    for name in ("White Balance", "Drive Mode", "ISO", "Focus Area"):
        assert by_label[name].get("single") is True and by_label[name].get("kids"), name

    got = viewer_look(page, {}, look=LOCAL_PARITY_SCRIPT)
    assert "failed" not in got, got.get("failed")
    assert got["expertBtn0"]["hidden"] is False and got["expertBtn0"]["pressed"] == "false"
    assert got["expertBtn0"]["text"].startswith("Show hidden (+")
    assert "Unmapped records" not in " ".join(got["tabs0"]) and not got["hiddenInInit"]
    assert got["expertPressedOn"] == "true" and "Unmapped records" in " ".join(got["tabsOn"])
    assert "Internal" in got["expBadges"] and "Internal record (hidden by default)" in got["expDetail"]
    assert "Unmapped" in got["rawBadges"] and "Unmapped record (hidden by default)" in got["rawDetail"]

    assert got["faBefore"]["nm"].startswith("▸ Focus Area") and got["faBefore"]["vl"]
    assert got["faAfterDown"].startswith("▸ Focus Area"), "ArrowDown must not expand folded row"
    assert got["faExpandedNm"].startswith("▾ Focus Area")
    assert got["enteredChildId"] != "" and got["enteredChildId"] != "Focus Area"
    assert got["backToParentId"] and got["faCameraModeStayedOpen"] is True and got["faCollapsedAgain"].startswith("▸ Focus Area")
    assert got["expAfterClick"]["text"] == "Collapse all" and got["expAfterClick"]["hasScreen"]
    assert got["expAfterSecondClick"]["text"] == "Expand all" and not got["expAfterSecondClick"]["hasScreen"]

    assert got["searchHasChild"] and got["parentStartsFoldedAfterClear"]
    assert got["hashMatchedChild"]
    mm_idx = next(i for i, t in enumerate(got["tabs0"]) if t.startswith("My Menu"))
    shoot_idx = next(i for i, t in enumerate(got["tabs0"]) if t.startswith("Shooting"))
    setup_idx = next(i for i, t in enumerate(got["tabs0"]) if t.startswith("Setup"))
    mem_idx = next(i for i, t in enumerate(got["tabs0"]) if t.startswith("Memories 1, 2, 3"))
    assert mm_idx < shoot_idx < setup_idx < mem_idx
    assert any(t.startswith("Open Memories 1, 2, 3") for t in got["recallTools"])
    assert got["activeAfterShortcut"].startswith("Memories 1, 2, 3")
    assert got["cmpState"]["with"] == 0 and got["cmpState"]["show"] >= 1


def test_proof_viewer_unverified_records_marked_unproved(monkeypatch):
    """Local proof_viewer.records() respects evidence_tier=='unverified' on mixed and draft definitions."""
    r5 = json.loads((ROOT / "editor" / "definitions" / "ILCE-7RM5_fw4.00.json").read_text(encoding="utf-8"))
    fx3 = json.loads((ROOT / "editor" / "definitions" / "ILME-FX3_fw7.02.json").read_text(encoding="utf-8"))
    monkeypatch.setenv("CAMSET_CAMERA", "ILCE-7RM5_fw4.00")
    r5_recs = pv.records(r5, {})
    assert any(r["proved"] and not r.get("draft") for r in r5_recs)
    assert any((not r["proved"]) and r.get("draft") is True for r in r5_recs)
    assert pv._is_unverified(r5) is False

    monkeypatch.setenv("CAMSET_CAMERA", "ILME-FX3_fw7.02")
    fx3_recs = pv.records(fx3, {})
    assert pv._is_unverified(fx3) is True
    assert all(not r["proved"] for r in fx3_recs)


def test_dedup_evidence_collapses_same_run_duplicates_and_blind_outer_rows(tmp_path, monkeypatch):
    """dedup_evidence collapses same-run duplicates, value-blind outer 'after OK' frames, and redundant transit frames."""
    runs = tmp_path / "runs"
    cam_dir = runs / THREE_CAM
    viewer = cam_dir / "_viewer"
    viewer.mkdir(parents=True)

    run_a = cam_dir / "kit2_a" / "shots"
    run_b = cam_dir / "kit2_b" / "shots"
    run_a.mkdir(parents=True)
    run_b.mkdir(parents=True)

    def img(p: Path, color: tuple[int, int, int]) -> Path:
        p.parent.mkdir(parents=True, exist_ok=True)
        Image.new("RGB", (8, 6), color).save(p)
        return p

    blind_ok = img(run_a / "blind_ok.png", (10, 20, 30))
    img(run_a / "opt1.png", (100, 20, 30))
    img(run_a / "opt2.png", (120, 20, 30))
    img(run_a / "opt3.png", (140, 20, 30))
    img(run_a / "step1.png", (40, 50, 60))
    img(run_a / "step2.png", (40, 50, 60))   # identical bytes to step1
    img(run_a / "step3.png", (70, 80, 90))
    dup_opt1 = img(run_b / "dup_opt1.png", (100, 20, 30))  # identical bytes to opt1

    monkeypatch.setattr(pv, "RUN_ROOT", cam_dir)
    doc = {"settings": [{"key": "global:0x0010", "row": ["Custom Key/Dial Set.", "AEL Button"]}]}
    ev = {
        "global:0x0010": [
            # Duplicate proofs for v=1 in the same run + value-blind outer 'after OK' across v=1,2,3.
            {"v": 1, "how": "proof", "run": "kit2_a", "row": "AEL Button", "label": "AF On",
             "frames": [["../kit2_a/shots/blind_ok.png", "after OK"], ["../kit2_a/shots/opt1.png", "option lit"]]},
            {"v": 1, "how": "proof", "run": "kit2_a", "row": "AEL Button", "label": "AF On",
             "frames": [["../kit2_a/shots/blind_ok.png", "after OK"], ["../kit2_a/shots/opt1.png", "option lit"]]},
            {"v": 2, "how": "proof", "run": "kit2_a", "row": "AEL Button", "label": "Focus Hold",
             "frames": [["../kit2_a/shots/blind_ok.png", "after OK"], ["../kit2_a/shots/opt2.png", "option lit"]]},
            {"v": 3, "how": "proof", "run": "kit2_a", "row": "AEL Button", "label": "ISO",
             "frames": [["../kit2_a/shots/blind_ok.png", "after OK"], ["../kit2_a/shots/opt3.png", "option lit"]]},
            # Multi-frame drive entry with consecutive identical bytes + duplicate single-frame subset.
            {"v": 1, "how": "drive", "run": "kit2_a", "row": "AEL Button", "label": "",
             "frames": [["../kit2_a/shots/step1.png", "menu"], ["../kit2_a/shots/step2.png", "set"],
                        ["../kit2_a/shots/step3.png", "ok"]]},
            {"v": 1, "how": "drive", "run": "kit2_a", "row": "AEL Button", "label": "",
             "frames": [["../kit2_a/shots/step2.png", "set"]]},
        ]
    }
    deduped = pv.dedup_evidence(ev, viewer, doc)
    proofs = [e for e in deduped["global:0x0010"] if e["how"] == "proof"]
    drives = [e for e in deduped["global:0x0010"] if e["how"] == "drive"]
    assert len(proofs) == 3, "same-run duplicate proof for v=1 collapsed"
    assert all(p.get("blind_row") is True for p in proofs)
    assert all(p["frames"] == [[lk, "option lit"]] for p in proofs for lk, _ in [p["frames"][0]])
    assert len(drives) == 1 and len(drives[0]["frames"]) == 2
    assert drives[0]["frames"] == [["../kit2_a/shots/step1.png", "menu"], ["../kit2_a/shots/step3.png", "ok"]]

    # Byte-identical files alias in viewer_pack.pack_plan while distinct files stay separate.
    plan = pv.pack_plan({"../kit2_a/shots/opt1.png", "../kit2_b/shots/dup_opt1.png", "../kit2_a/shots/opt2.png"}, viewer, cam_dir)
    assert plan["../kit2_a/shots/opt1.png"][1] == plan["../kit2_b/shots/dup_opt1.png"][1]
    assert plan["../kit2_a/shots/opt2.png"][1] != plan["../kit2_a/shots/opt1.png"][1]
    assert Path(blind_ok).is_file() and Path(dup_opt1).is_file()


@needs_node
def test_proof_lost_ignores_after_ok_when_blind_row():
    """proofLost treats blind outer-row proofs cleanly without claiming 'after OK' is missing."""
    code = page_function("proofLost") + """
console.log(JSON.stringify({
  normal_missing: proofLost([["a.png", "option lit"]], false),
  blind_ok: proofLost([["a.png", "option lit"]], true),
  blind_none: proofLost([], true),
}));
"""
    r = subprocess.run(["node", "-e", code], capture_output=True, text=True, timeout=60)
    assert r.returncode == 0, r.stderr
    got = json.loads(r.stdout)
    assert got == {"normal_missing": ["after OK"], "blind_ok": [], "blind_none": ["before OK"]}


@needs_node
def test_live_mode_swaps_and_single_tree_id_roundtrip(built_public_viewer, tmp_path):
    """Single-file unpacking restores pre-order node IDs identically to data/<cam>.js, and applyLiveModeSwaps swaps
    per-mode recs/subs/extra keys cleanly without showing the fallback warning."""
    out_dir, out_single = built_public_viewer
    cam_data = data_scripts((out_dir / "data" / f"{A1}.js").read_text(encoding="utf-8"))[A1]
    lm = cam_data["live_mode"]
    swaps_movie = lm["swaps"]["Movie"]
    swap_from, swap_to = next(
        (fk, tk) for menu_map in swaps_movie.values() for fk, tk in menu_map.items()
    )
    movie_val = next(int(k) for k, v in lm["modes"].items() if v == "Movie")
    still_val = next(int(k) for k, v in lm["modes"].items() if v == lm["default"])
    lm_key = lm["key"]
    look = f"""
const flatIds = (tabs) => {{
  const out = [];
  const walk = (ns) => {{ for (const x of ns || []) {{ out.push(x.id); if (x.kids) walk(x.kids); }} }};
  for (const t of tabs || []) for (const g of t.groups || []) walk(g.rows);
  return out;
}};
const hasKey = (sets, key) => {{
  for (const b of sets || []) for (const t of b.tabs || []) for (const g of t.groups || []) {{
    if ((g.extra || []).includes(key)) return true;
    const walk = (ns) => {{
      for (const n of ns || []) {{
        if ((n.recs || []).includes(key)) return true;
        for (const s of n.subs || []) if ((s.keys || []).includes(key)) return true;
        if (n.kids && walk(n.kids)) return true;
      }}
      return false;
    }};
    if (walk(g.rows || [])) return true;
  }}
  return false;
}};
const idsBefore = flatIds(MENU_SETS[0].tabs);
const fakeFile = (val) => {{
  const buf = new ArrayBuffer(12);
  const u8 = new Uint8Array(buf);
  u8[8] = val;
  const dv = new DataView(buf);
  const rid = parseInt({json.dumps(lm_key.split(":")[1])}, 16);
  const rec = {{ id: rid, size: 1, count: 1, off: 0, end: 9 }};
  return {{
    model: DATA.model,
    fw: DEF_FW,
    u8,
    dv,
    sections: [{{ recs: [rec] }}],
    byId: [new Map([[rid, rec]])],
  }};
}};
fileNotice(fakeFile({movie_val}), "movie.DAT");
const movieNotice = $("notice").textContent || "";
const movieHasTo = hasKey(MENU_SETS, {json.dumps(swap_to)});
fileNotice(fakeFile({still_val}), "still.DAT");
const stillHasFrom = hasKey(MENU_SETS, {json.dumps(swap_from)});
console.log(JSON.stringify({{
  idsCount: idsBefore.length,
  firstId: idsBefore[0],
  lastId: idsBefore[idsBefore.length - 1],
  movieNotice,
  movieHasTo,
  stillHasFrom,
}}));
"""
    res = viewer_look(out_single, {}, data=False, look=look, camera=A1)
    assert "failed" not in res, res
    want_ids = []
    def collect(tabs):
        for t in tabs or []:
            for g in t.get("groups") or []:
                def walk(ns):
                    for x in ns:
                        want_ids.append(x["id"])
                        if x.get("kids"):
                            walk(x["kids"])
                walk(g.get("rows") or [])
    raw_tabs = list(cam_data["menus"][0]["tabs"])
    mm_title = (cam_data.get("my_menu") or {}).get("title")
    if mm_title:
        mm_i = next((i for i, t in enumerate(raw_tabs) if t["tab"] == mm_title), None)
        if mm_i is not None:
            raw_tabs.insert(0, raw_tabs.pop(mm_i))
    collect(raw_tabs)
    assert res["idsCount"] == len(want_ids)
    assert res["firstId"] == want_ids[0] and res["lastId"] == want_ids[-1]
    assert "binds per-mode copies as in" not in res["movieNotice"], res["movieNotice"]
    assert res["movieHasTo"] is True
    assert res["stillHasFrom"] is True


@needs_node
def test_column_and_pane_resizing_contracts(built_public_viewer):
    """Proof Viewer keeps Structure header grips unclipped, scopes #lay stacking to <=859px, renders #ihead outside
    #ilist, updates --ic1/--mw* cleanly without changing #ilist children, and omits null from #file header."""
    html = (ROOT / "kit" / "tools" / "proof_viewer.html").read_text(encoding="utf-8")
    assert html.index(".tt .row.head > span { position: relative; overflow: visible; }") > html.index(".tt .row > span { overflow: hidden;")
    assert ".lay .split, .arrange { display: none; }" in html
    assert '@media (max-width: 859px) { .lay { display: block;' in html
    assert 'id="ihead"' in html and html.index('id="ihead"') < html.index('id="ilist"')
    for mcol in ("1", "2", "3"):
        assert f'data-mcol="{mcol}"' in html
    _, out_single = built_public_viewer
    look = """
$("items").append($("ihead"), $("ilist"));
draw();
const ilistBefore = $("ilist").children.length;
const iheadInsideIlist = $("ilist").contains($("ihead"));
const g1 = $("ihead").querySelector('.colgrip[data-col="1"]');
const ic1Init = $("items").style.getPropertyValue("--ic1");
g1.dispatchEvent({ type: "keydown", key: "ArrowRight", bubbles: true, preventDefault() {}, stopPropagation() {} });
const ic1After = $("items").style.getPropertyValue("--ic1");
g1.dispatchEvent({ type: "dblclick", bubbles: true, shiftKey: true });
const ic1Reset = $("items").style.getPropertyValue("--ic1");
setMenuSize(1, 240);
setMenuSize(2, 310);
setMenuSize(3, 420);
const mw = [
  $("cols").style.getPropertyValue("--mw1"),
  $("cols").style.getPropertyValue("--mw2"),
  $("cols").style.getPropertyValue("--mw3"),
];
fileLabel("sample.DAT");
console.log(JSON.stringify({
  ilistBefore,
  ilistAfter: $("ilist").children.length,
  iheadInsideIlist,
  hasGrip: !!g1,
  ic1Init,
  ic1After,
  ic1Reset,
  mw,
  fileText: $("file").textContent,
}));
"""
    res = viewer_look(out_single, {}, data=False, look=look, camera=A1)
    assert "failed" not in res, res
    assert res["iheadInsideIlist"] is False
    assert res["ilistBefore"] == res["ilistAfter"] and res["ilistBefore"] > 0
    assert res["hasGrip"] is True
    assert res["ic1After"].endswith("px") and res["ic1After"] != res["ic1Init"]
    assert res["ic1Reset"] == ""
    assert res["mw"] == ["240px", "310px", "420px"]
    assert "null" not in res["fileText"]


def test_proof_viewer_html_avoids_missing_mobile_font_glyphs():
    """Standalone proof_viewer.html ships without /font-icons.ttf, so it must not use glyphs missing from standard fonts."""
    from pathlib import Path

    html = (Path(__file__).resolve().parents[1] / "tools" / "proof_viewer.html").read_text(encoding="utf-8")
    forbidden = {
        "\u23f4": "U+23F4",
        "\u23f5": "U+23F5",
        "\u23f6": "U+23F6",
        "\u23f7": "U+23F7",
        "\u24d8": "U+24D8",
    }
    found = [f"{ch} ({name})" for ch, name in forbidden.items() if ch in html]
    assert not found, f"proof_viewer.html contains glyphs missing from standard fonts: {found}"


@needs_node
def test_proof_viewer_real_chromium_layout_and_column_resize(built_public_viewer):
    """Run real headless Chromium checks (overflow, .notdef glyphs, drag resizing, tablet/mobile) on the public viewer."""
    _, out_single = built_public_viewer
    res = subprocess.run(
        ["node", str(ROOT / "kit" / "tests" / "proof_viewer_browser.mjs"), str(out_single)],
        capture_output=True,
        text=True,
        check=False,
    )
    if res.returncode == 77:
        pytest.skip(res.stdout.strip() or "Chromium/Chrome/Edge not found")
    assert res.returncode == 0, f"stdout:\n{res.stdout}\nstderr:\n{res.stderr}"


def test_dedup_evidence_collapses_cross_run_visual_dups_tags_vg_and_caps_edges(tmp_path, monkeypatch):
    """Cross-run proofs with identical cropped menu body collapse to 1, tiny body edits never false-merge, notice dialogs deprioritize, and huge edge sweeps cap to 12."""
    runs = tmp_path / "runs"
    cam_dir = runs / THREE_CAM
    viewer = cam_dir / "_viewer"
    viewer.mkdir(parents=True)
    run_a = cam_dir / "kit2_pass2" / "shots"
    run_b = cam_dir / "kit2_pass3" / "shots"
    run_a.mkdir(parents=True)
    run_b.mkdir(parents=True)

    def shot(p: Path, body_rgb: tuple[int, int, int], bar_rgb: tuple[int, int, int], stripe_x: int = 10, badge_rgb: tuple[int, int, int] | None = None) -> Path:
        im = Image.new("RGB", (80, 80), body_rgb)
        for y in range(16, 72):
            for x in range(stripe_x, min(80, stripe_x + 18)):
                im.putpixel((x, y), (240, 220, 180))
        if badge_rgb is not None:
            # Tiny 4x4 badge change in the menu body (simulating RAW M vs RAW S or a radio dot).
            for y in range(30, 34):
                for x in range(66, 70):
                    im.putpixel((x, y), badge_rgb)
        for y in range(8):  # top 10% status bar (<12% crop)
            for x in range(80):
                im.putpixel((x, y), bar_rgb)
        im.save(p)
        return p

    def notice_shot(p: Path) -> Path:
        """Synthetic Sony OK-only popup notice dialog (dark top bar, dark left rail, centered orange OK button)."""
        im = Image.new("RGB", (80, 80), (0, 0, 0))
        for y in range(52, 68):
            for x in range(25, 55):
                im.putpixel((x, y), (200, 60, 10))
        im.save(p)
        return p

    # Visually identical menu body across two runs with different top-bar battery color -> collapses to 1 proof.
    shot(run_a / "ok1.png", (40, 80, 120), (255, 0, 0), stripe_x=10)
    shot(run_a / "lit1.png", (180, 100, 40), (255, 0, 0), stripe_x=45)
    shot(run_b / "ok1_b.png", (40, 80, 120), (0, 255, 0), stripe_x=10)
    shot(run_b / "lit1_b.png", (180, 100, 40), (0, 255, 0), stripe_x=45)
    # Different value with only a tiny 4x4 badge change in the menu body -> MUST NOT merge with ok1!
    shot(run_a / "ok2_badge.png", (40, 80, 120), (255, 0, 0), stripe_x=10, badge_rgb=(255, 255, 0))
    shot(run_a / "lit2.png", (100, 140, 60), (255, 0, 0), stripe_x=45)
    # Popup notice dialog for v=1 captured later in the same run -> flagged notice=True and sorted after clean ok1.
    notice_shot(run_a / "notice1.png")
    # Drive frame with identical menu body to ok1 -> tagged with shared vg across entries.
    shot(run_a / "drv_dup.png", (40, 80, 120), (0, 0, 255), stripe_x=10)
    # Distinct checkerboard pattern for drv_uniq so it never collides with ok1/lit1 or edge frames.
    uniq_im = Image.new("RGB", (80, 80), (20, 20, 20))
    for y in range(16, 76):
        for x in range(80):
            if ((x // 8) + (y // 8)) % 2 == 0:
                uniq_im.putpixel((x, y), (235, 235, 235))
    uniq_im.save(run_a / "drv_uniq.png")

    edge_entries = []
    for k in range(20):
        # Distinct 2D block positions across the frame so visual dedup keeps them distinct and exercises the cap.
        im = Image.new("RGB", (80, 80), (10, 10, 10))
        bx = (k % 5) * 14 + 4
        by = 16 + (k // 5) * 14
        for y in range(by, min(78, by + 12)):
            for x in range(bx, min(78, bx + 12)):
                im.putpixel((x, y), (240, 240, 240))
        fp = run_a / f"edge_{k:02d}.png"
        im.save(fp)
        edge_entries.append({"v": 80, "how": "edge", "run": "kit2_pass2", "row": "Focus Area", "label": "",
                             "frames": [[f"../kit2_pass2/shots/edge_{k:02d}.png", "edge"]]})

    monkeypatch.setattr(pv, "RUN_ROOT", cam_dir)
    doc = {"settings": [{"key": "global:0x0020", "row": ["Quality"]}]}
    ev = {
        "global:0x0020": [
            {"v": 1, "how": "proof", "run": "kit2_pass2", "row": "Quality", "label": "RAW",
             "frames": [["../kit2_pass2/shots/ok1.png", "after OK"], ["../kit2_pass2/shots/lit1.png", "option lit"]]},
            {"v": 1, "how": "proof", "run": "kit2_pass3", "row": "Quality", "label": "RAW",
             "frames": [["../kit2_pass3/shots/ok1_b.png", "after OK"], ["../kit2_pass3/shots/lit1_b.png", "option lit"]]},
            {"v": 1, "how": "proof", "run": "kit2_pass2", "row": "Quality", "label": "RAW",
             "frames": [["../kit2_pass2/shots/notice1.png", "after OK"], ["../kit2_pass2/shots/lit1.png", "option lit"]]},
            {"v": 2, "how": "proof", "run": "kit2_pass2", "row": "Quality", "label": "RAW S",
             "frames": [["../kit2_pass2/shots/ok2_badge.png", "after OK"], ["../kit2_pass2/shots/lit2.png", "option lit"]]},
            {"v": 1, "how": "drive", "run": "kit2_pass2", "row": "Quality", "label": "",
             "frames": [["../kit2_pass2/shots/drv_dup.png", "menu"], ["../kit2_pass2/shots/drv_uniq.png", "right"]]},
            *edge_entries,
        ]
    }
    deduped = pv.dedup_evidence(ev, viewer, doc)["global:0x0020"]
    proofs_v1 = [e for e in deduped if e["how"] == "proof" and e["v"] == 1]
    proofs_v2 = [e for e in deduped if e["how"] == "proof" and e["v"] == 2]
    drives = [e for e in deduped if e["how"] == "drive"]
    edges = [e for e in deduped if e["how"] == "edge"]
    assert len(proofs_v1) == 2, f"expected clean ok1 + distinct notice1, got {len(proofs_v1)}"
    assert not proofs_v1[0].get("notice") and proofs_v1[1].get("notice") is True, "clean menu proof must rank ahead of popup notice dialog"
    assert len(proofs_v2) == 1
    v1_vg = proofs_v1[0].get("vg") and proofs_v1[0]["vg"][0]
    v2_vg = proofs_v2[0].get("vg") and proofs_v2[0]["vg"][0]
    assert v1_vg is not None and v1_vg != v2_vg, "tiny 4x4 badge change in menu body must never merge across options"
    assert len(drives) == 1
    assert v1_vg == drives[0]["vg"][0] and drives[0]["vg"][1] is None
    assert len(edges) == 12, f"edge sweeps should cap at 12 representative entries, got {len(edges)}"

    # viewer_pack visual_aliases maps drv_dup onto canonical ok1 so --pack writes one JPEG on disk.
    from viewer_pack import visual_aliases
    data_mock = {"records": {"global:0x0020": {"ev": deduped}}}
    aliases = visual_aliases(data_mock)
    assert aliases.get("../kit2_pass2/shots/drv_dup.png") == "../kit2_pass2/shots/ok1.png"
    assert "../kit2_pass2/shots/ok2_badge.png" not in aliases
    links = {"../kit2_pass2/shots/ok1.png", "../kit2_pass2/shots/ok2_badge.png", "../kit2_pass2/shots/drv_dup.png", "../kit2_pass2/shots/drv_uniq.png"}
    plan = pv.pack_plan(links, viewer, cam_dir, aliases=aliases)
    assert plan["../kit2_pass2/shots/drv_dup.png"][1] == plan["../kit2_pass2/shots/ok1.png"][1]
    assert plan["../kit2_pass2/shots/ok2_badge.png"][1] != plan["../kit2_pass2/shots/ok1.png"][1]
    assert plan["../kit2_pass2/shots/drv_uniq.png"][1] != plan["../kit2_pass2/shots/ok1.png"][1]


def test_structure_image_quality_node_groups_by_slot_in_camera_order():
    """Dual-slot Image Quality Settings nodes structure into Standard / Slot 1 / Slot 2 subsections in camera order."""
    doc = definitions.load_public(A1)
    by_key = {s["key"]: s for s in doc["settings"]}
    iq_keys = [s["key"] for s in doc["settings"] if s.get("row") == ["Image Quality Settings"]]
    assert len(iq_keys) == 18
    node = pv._make_tree_node("n_iq", "Image Quality Settings", iq_keys)
    assert pv._structure_image_quality_node(node, by_key, iq_spec=doc["camera"]["ui"]["image_quality"]) is True
    assert node["recs"] == []
    assert [k["l"] for k in node["kids"]] == [
        "Single / Simult. Recording",
        "Slot 1 (Sort Recording)",
        "Slot 2 (Sort Recording)",
    ]
    for slot_kid in node["kids"]:
        non_copy = [k["l"] for k in slot_kid["kids"] if not k["l"].endswith("(copy)")]
        assert non_copy == ["File Format", "RAW File Type", "JPEG/HEIF Quality", "JPEG/HEIF Image Size"]
        copies = [k["l"] for k in slot_kid["kids"] if k["l"].endswith("(copy)")]
        assert copies == ["JPEG/HEIF Quality (copy)", "JPEG/HEIF Image Size (copy)"]


@needs_node
def test_gallery_reference_chips_and_option_strip():
    """Duplicate frames (by src or vg) render as clickable .refchip links, and optionStrip renders 1 shot per option."""
    code = (
        'const el = (tag, attrs = {}, ...kids) => ({ tag, attrs: attrs || {}, kids: kids.flat()'
        '.filter((k) => k !== null && k !== undefined && k !== false) });\n'
        'const label = (r, v) => { if (v === null || v === undefined) return ""; const x = r.vals.find((p) => p[0] === v); return x ? x[1] : String(v); };\n'
        'const shownVal = () => 1;\n'
        'const opened = []; const big = (seq, i) => opened.push({ len: seq.length, i, src: seq[i].src });\n'
        + "".join(page_line(n) for n in ("known", "BAR_DOT", "PICS", "HOW"))
        + "".join(page_function(n) for n in ("pvThumbImg", "proofShots", "proofLost", "listSeen", "galleryParts", "byValue",
                                             "proofSets", "stepWords", "gallery", "optionStrip"))
        + """
const r = {
  k: "global:0x0020", vals: [[1, "RAW"], [2, "JPEG"]], pv: [1, 2], run: "kit2_pass2",
  ev: [
    { v: 1, how: "proof", run: "kit2_pass2", label: "RAW",
      frames: [["../a/ok1.png", "after OK"], ["../a/lit1.png", "option lit"]], vg: ["v1", null] },
    { v: 1, how: "drive", run: "kit2_pass2", label: "",
      frames: [["../a/drv_same.png", "menu"], ["../a/drv_new.png", "right"]], vg: ["v1", null] },
    { v: 2, how: "proof", run: "kit2_pass2", label: "JPEG",
      frames: [["../a/ok2.png", "after OK"], ["../a/lit2.png", "option lit"]] },
  ],
};
const walk = (n, out = []) => {
  if (!n || typeof n !== "object") return out;
  out.push(n);
  for (const k of n.kids || []) walk(k, out);
  return out;
};
const gNodes = gallery(r, 1).flatMap((n) => walk(n));
const gImgs = gNodes.filter((n) => n.tag === "img").map((n) => n.attrs.src);
const gChips = gNodes.filter((n) => n.tag === "button" && n.attrs.class === "refchip");
gChips[0].attrs.onclick();
const sNodes = optionStrip(r, null, "after OK").flatMap((n) => walk(n));
const sCards = sNodes.filter((n) => n.tag === "div" && String(n.attrs.class || "").includes("optcard"));
const sImgs = sNodes.filter((n) => n.tag === "img").map((n) => n.attrs.src);
const sLitImgs = optionStrip(r, null, "option lit").flatMap((n) => walk(n)).filter((n) => n.tag === "img").map((n) => n.attrs.src);
console.log(JSON.stringify({ gImgs, chipCount: gChips.length, chipText: gChips[0].kids.join(""), opened, cardCount: sCards.length, sImgs, sLitImgs }));
"""
    )
    r = subprocess.run(["node", "-e", code], capture_output=True, text=True, timeout=60)
    assert r.returncode == 0, r.stderr
    got = json.loads(r.stdout)
    assert "../a/drv_same.png" not in got["gImgs"], "visually duplicate frame should not render a duplicate <img>"
    assert got["chipCount"] == 1 and "Same screen as" in got["chipText"] and "ok1.png" in got["chipText"]
    assert got["opened"] == [{"len": 3, "i": 1, "src": "../a/ok1.png"}]
    assert got["cardCount"] == 2 and got["sImgs"] == ["../a/ok1.png", "../a/ok2.png"]
    assert got["sLitImgs"] == ["../a/lit1.png", "../a/lit2.png"]


@needs_node
def test_right_panel_three_tabs_and_split_proof_layout(three_menu_page):
    """Selecting a proved setting renders compact 3-tab inspector (Proof/Guide/Technical), side-by-side .proof-split, and re-clicking selected option never blanks the proof."""
    script = """
const recDm = DATA.records["global:0x0001"];
if (recDm && Array.isArray(recDm.ev)) {
  recDm.ev.push({
    v: 0, how: "proof", run: "kit2_pass2", label: "Single Shooting",
    frames: [["../kit2_pass2/shots/0001_chosen.png", "after OK"], ["../kit2_pass2/shots/0001_menu.png", "option lit"]],
  });
}
const group = [...$("glist").querySelectorAll("button")].find((b) => b.textContent.includes("Drive Mode"));
if (group) group.click();
const row = [...$("ilist").querySelectorAll(".item")].find((e) => e.textContent.includes("Drive Mode") && !e.textContent.includes("Limit"));
if (row) row.click();
const tabs = [...$("dbody").querySelectorAll(".rtabs button[role='tab']")];
const initSel = tabs.map((b) => b.getAttribute("aria-selected"));
const panes = [...$("dbody").querySelectorAll(".rtab-pane")];
const split = $("dbody").querySelector(".proof-split");
const optOn = $("dbody").querySelector(".opts li.on");
// Clicking the already-selected option keeps the hero proof image visible (never blanks out).
if (optOn) optOn.click();
const imgsAfterReclick = $("dbody").querySelectorAll(".proof-stage img").length;
// Switching to Guide and Technical toggles pane hidden flags cleanly.
tabs[1].click();
const guideHidden = panes.map((p) => !!p.hidden);
tabs[2].click();
const techHidden = panes.map((p) => !!p.hidden);
tabs[0].click();
// Storyboard shows 2 steps (Selected in menu -> Confirmed on camera), Menu path bar, and single Audit trail fold.
const sbSteps = $("dbody").querySelectorAll(".storyboard .sb-step").length;
const pathBtns = [...$("dbody").querySelectorAll(".path-bar button.pb-shot")];
const auditFolds = $("dbody").querySelectorAll(".proof-stage details").length;
// Clicking a Menu path button opens the lightbox on that parent menu shot, and Escape closes it.
let pathOpenedBox = false;
if (pathBtns.length) {
  pathBtns[0].click();
  pathOpenedBox = $("box").classList.contains("open");
  if (typeof hide === "function") hide();
}
// Compare options toggle switches cards cleanly between "In menu" (option lit) and "After OK" (after OK).
const cmpBtn = [...$("dbody").querySelectorAll("button")].find((b) => (b.textContent || "").includes("Compare options"));
let cmpInMenu = [], cmpAfterOk = [];
if (cmpBtn) {
  cmpBtn.click();
  const inMenuBtn = [...$("dbody").querySelectorAll(".step-seg button")].find((b) => (b.textContent || "").includes("In menu"));
  const afterOkBtn = [...$("dbody").querySelectorAll(".step-seg button")].find((b) => (b.textContent || "").includes("After OK"));
  if (inMenuBtn) {
    inMenuBtn.click();
    cmpInMenu = [...$("dbody").querySelectorAll(".optcard img")].map((i) => i.getAttribute("src") || i.src || "");
  }
  if (afterOkBtn) {
    afterOkBtn.click();
    cmpAfterOk = [...$("dbody").querySelectorAll(".optcard img")].map((i) => i.getAttribute("src") || i.src || "");
  }
}
console.log(JSON.stringify({
  tabLabels: tabs.map((b) => b.textContent),
  initSel,
  hasSplit: !!split,
  hasOptOn: !!optOn,
  imgsAfterReclick,
  guideHidden,
  techHidden,
  sbSteps,
  pathBtnCount: pathBtns.length,
  pathOpenedBox,
  auditFolds,
  cmpInMenu,
  cmpAfterOk,
}));
"""
    got = page_run(three_menu_page, script)
    assert not got.get("failed"), got.get("failed")
    assert len(got["tabLabels"]) == 3
    assert got["tabLabels"][0].startswith("Proof") and got["tabLabels"][1] == "Guide" and got["tabLabels"][2] == "Technical"
    assert got["initSel"] == ["true", "false", "false"]
    assert got["hasSplit"] is True and got["hasOptOn"] is True
    assert got["imgsAfterReclick"] >= 2, "re-clicking selected option keeps the 2-step storyboard visible"
    assert got["guideHidden"] == [True, False, True]
    assert got["techHidden"] == [True, True, False]
    assert got["sbSteps"] == 2 and got["pathBtnCount"] >= 1 and got["pathOpenedBox"] is True
    assert got["auditFolds"] == 1, "all extra captures collapse into one single Audit trail drawer"
    assert len(got["cmpInMenu"]) >= 2 and len(got["cmpAfterOk"]) >= 2
    assert got["cmpInMenu"] != got["cmpAfterOk"], "Compare options In menu vs After OK must switch displayed frames"


def test_proof_viewer_buttons_have_tactile_active_press_css():
    html = (Path(__file__).resolve().parents[1] / "tools" / "proof_viewer.html").read_text(encoding="utf-8")
    assert "button:active:not(:disabled)" in html
    assert "transform: translateY(1px)" in html
    assert ".rtabs button:active, .pv-help-tabs button:active { transform: none; }" in html
    assert "prefers-reduced-motion: reduce" in html


@needs_node
def test_proof_viewer_compact_main_tile_badges():
    """Proof viewer resolves Shoot Mode, Drive Mode (including companion Cont. Shooting speed), Focus Area,
    RAW File Type, and White Balance badges declaratively from short_labels/display_labels and ui.drive_mode."""
    code = (
        "".join(page_function(n) for n in ("tileKeys", "describeV", "pvLabelFromPairs", "pvShortOrDescribe", "shootModeTileBadge", "memorySlotCode", "activeMainTileInfo", "tileText"))
        + """
const DATA = {
  ui: { drive_mode: { key: "global:0x02ae", cont_speed_key: "global:0x04b7" } },
  memory_short: { "1": "Still 1", "2": "Still 2", "3": "Still 3", "4": "Movie 1" },
};
const R = {
  "global:0x02ae": { k: "global:0x02ae", n: "Drive Mode", g: "Drive Mode", is: true, vals: [[0, "Single Shooting"], [1, "Cont. Shooting"]], sl: [[0, "Single"], [1, "Cont."]] },
  "global:0x04b7": { k: "global:0x04b7", n: "Drive Mode Cont. Shooting", g: "Drive Mode", is: true, vals: [[0, "Continuous Shooting: Hi+"], [2, "Continuous Shooting: Mid"]], sl: [[0, "Cont. Hi+"], [2, "Cont. Mid"]] },
  "global:0x0b8d": { k: "global:0x0b8d", n: "Exposure Mode", is: true, vals: [[4, "Manual Exposure"]], dl: [[4, "M"]] },
};
const vals = { "global:0x02ae": 1, "global:0x04b7": 2, "global:0x0b8d": 4 };
const valueIn = (_f, _sec, k) => vals[k];
console.log(JSON.stringify({
  fx3Mid: tileText({ caption: "Drive Mode", role: "drive_mode", kind: "keys", keys: ["global:0x02ae"] }, {}, 0),
  liveMode: tileText({ caption: "Shoot Mode", role: "shoot_mode", kind: "keys", keys: ["global:0x0b8d"] }, {}, 0),
  mem4Mode: tileText({ caption: "Shoot Mode", role: "shoot_mode", kind: "keys", keys: ["global:0x0b8d"] }, {}, 4),
}));
"""
    )
    r = subprocess.run(["node", "-e", code], capture_output=True, text=True, timeout=60)
    assert r.returncode == 0, r.stderr
    got = json.loads(r.stdout)
    assert got["fx3Mid"] == "Cont. Mid"
    assert got["liveMode"] == "M"
    assert got["mem4Mode"] == "Movie 1 M"


@needs_node
def test_proof_viewer_rail_vector_icons_and_tab_colors():
    """Proof viewer compact rail maps all camera tabs to clean-room SVG vector icons (swapping Still vs Movie camera icon)
    and computes per-tab color-tile palettes with contrast-safe active fills."""
    code = (
        "".join(page_function(n) for n in ("own", "el", "pvRailIconKind", "pvRailTileColors", "pvRailIconNode"))
        + """
const document = {
  createElement(tag) { return { tag, attrs: {}, kids: [], set className(v) { this.attrs.class = v; }, setAttribute(k, v) { this.attrs[k] = v; }, addEventListener() {}, append(...ks) { this.kids.push(...ks); } }; },
  createElementNS(_ns, tag) { return this.createElement(tag); },
};
const DATA = {
  colors: {
    "Shooting": [202, 12, 53],
    "Focus": [160, 28, 239],
    "Setup": [186, 150, 8],
  },
  ui: {
    tab_icons: {
      "Shooting": "camera",
      "Exposure/Color": "exposure",
      "Focus": "focus",
      "Playback": "playback",
      "Network": "network",
      "Setup": "setup",
      "My Menu": "star",
    },
    movie_menus: ["Movie", "S&Q"],
  },
};
const focusNode = pvRailIconNode(pvRailIconKind("Focus", "Still"));
console.log(JSON.stringify({
  stillShoot: pvRailIconKind("Shooting", "Still"),
  movieShoot: pvRailIconKind("Shooting", "Movie"),
  sqShoot: pvRailIconKind("Shooting", "S&Q"),
  allKinds: ["My Menu", "Main", "Exposure/Color", "Focus", "Playback", "Network", "Setup", "Memories 1, 2, 3"].map((t) => pvRailIconKind(t, "Still")),
  focusColors: pvRailTileColors("Focus"),
  setupColors: pvRailTileColors("Setup"),
  focusSvgKids: focusNode.kids[0].kids.length,
}));
"""
    )
    r = subprocess.run(["node", "-e", code], capture_output=True, text=True, timeout=60)
    assert r.returncode == 0, r.stderr
    got = json.loads(r.stdout)
    assert got["stillShoot"] == "camera-still"
    assert got["movieShoot"] == "camera-movie" and got["sqShoot"] == "camera-movie"
    assert got["allKinds"] == ["star", "home", "exposure", "focus", "playback", "network", "setup", "memories"]
    assert got["focusColors"] == ["#a01cef", "#a01cef"]
    assert got["setupColors"][0] == "#ba9608" and got["setupColors"][1] != "#ba9608"
    assert got["focusSvgKids"] == 2


@needs_node
def test_proof_viewer_main_tiles_follow_recording_media_and_active_codec():
    """Proof Viewer's Main tileText dynamically resolves dual-slot Image Quality Settings (single-slot vs Sort
    Recording) and active-codec Movie Rec Frame Rate / Record Setting (including '—' for fixed-bitrate All-Intra)."""
    code = (
        "".join(
            page_function(n)
            for n in (
                "tileKeys",
                "describeV",
                "pvLabelFromPairs",
                "pvShortOrDescribe",
                "shootModeTileBadge",
                "memorySlotCode",
                "activeMainTileInfo",
                "tileText",
            )
        )
        + """
const showHidden = false;
const DATA = {
  ui: {
    image_quality: {
      rec_media_still_key: "g:rm",
      sort_value: 3,
      rows: [
        { label: "File Format", standard_key: "g:ff_std", slot1_key: "g:ff_s1", slot2_key: "g:ff_s2", gate: "always", raw_values: [0, 1], jh_values: [1, 3], slot_raw_values: [0], slot_jh_values: [3] },
        { label: "RAW File Type", standard_key: "g:raw_std", slot1_key: "g:raw_s1", gate: "raw" },
        { label: "JPEG/HEIF Quality", standard_key: "g:q_std", slot2_key: "g:q_s2", gate: "jh" },
      ],
    },
    codec_groups: [
      {
        kind: "movie",
        file_format_key: "g:mff",
        formats: [
          { label: "XAVC S 4K", match_values: [0], fps_key: "g:rfr_s4", record_setting_key: "g:rs_s4_60", record_setting_by_rate: [{ fps_values: [0], key: "g:rs_s4_60" }] },
          { label: "XAVC S HD", match_values: [1], fps_key: "g:rfr_hd", record_setting_key: "g:rs_hd_30", record_setting_by_rate: [{ fps_values: [0], key: "g:rs_hd_30" }] },
          { label: "XAVC S-I 4K", match_values: [2], fps_key: "g:rfr_si" },
        ],
      },
    ],
  },
};
const R = {
  "g:rm": { k: "g:rm", n: "Recording Media", t: "Shooting", rp: ["Rec. Media Settings", "Recording Media"], is: true, vals: [[0, "Slot 1"], [1, "Slot 2"], [2, "Simult. Recording"], [3, "Sort Recording"]] },
  "g:ff_std": { k: "g:ff_std", n: "File Format (one slot)", t: "Shooting", rp: ["Image Quality Settings"], is: true, vals: [[0, "RAW"], [1, "RAW & JPEG"], [3, "JPEG"]] },
  "g:raw_std": { k: "g:raw_std", n: "RAW File Type (one slot)", t: "Shooting", rp: ["Image Quality Settings"], is: true, vals: [[0, "Uncompressed"], [2, "Lossless Comp (L)"]], sl: [[2, "Lossless L"]] },
  "g:q_std": { k: "g:q_std", n: "JPEG/HEIF Quality (one slot)", t: "Shooting", rp: ["Image Quality Settings"], is: true, vals: [[0, "Extra fine"], [1, "Fine"]] },
  "g:ff_s1": { k: "g:ff_s1", n: "File Format (Slot 1)", t: "Shooting", rp: ["Image Quality Settings"], is: true, vals: [[0, "RAW"], [3, "JPEG"]] },
  "g:raw_s1": { k: "g:raw_s1", n: "RAW File Type (Slot 1)", t: "Shooting", rp: ["Image Quality Settings"], is: true, vals: [[2, "Lossless Comp (L)"]], sl: [[2, "Lossless L"]] },
  "g:ff_s2": { k: "g:ff_s2", n: "File Format (Slot 2)", t: "Shooting", rp: ["Image Quality Settings"], is: true, vals: [[3, "JPEG"]] },
  "g:q_s2": { k: "g:q_s2", n: "JPEG/HEIF Quality (Slot 2)", t: "Shooting", rp: ["Image Quality Settings"], is: true, vals: [[1, "Fine"]] },
  "g:mff": { k: "g:mff", n: "Movie File Format", t: "Shooting", rp: ["File Format"], is: true, vals: [[0, "XAVC S 4K"], [1, "XAVC S HD"], [2, "XAVC S-I 4K"]] },
  "g:rfr_s4": { k: "g:rfr_s4", n: "Rec Frame Rate (XAVC S 4K)", t: "Shooting", rp: ["Movie Settings", "Rec Frame Rate"], is: true, vals: [[0, "60p"], [1, "24p"]] },
  "g:rfr_hd": { k: "g:rfr_hd", n: "Rec Frame Rate (XAVC S HD)", t: "Shooting", rp: ["Movie Settings", "Rec Frame Rate"], is: true, vals: [[0, "30p"], [1, "24p"]] },
  "g:rfr_si": { k: "g:rfr_si", n: "Rec Frame Rate (XAVC S-I 4K)", t: "Shooting", rp: ["Movie Settings", "Rec Frame Rate"], is: true, vals: [[0, "24p"]] },
  "g:rs_s4_60": { k: "g:rs_s4_60", n: "Record Setting (XAVC S 4K, 60p)", t: "Shooting", rp: ["Movie Settings", "Record Setting"], is: true, vals: [[0, "200M 4:2:2 10bit"]] },
  "g:rs_hd_30": { k: "g:rs_hd_30", n: "Record Setting (XAVC S HD, 30p)", t: "Shooting", rp: ["Movie Settings", "Record Setting"], is: true, vals: [[0, "50M 4:2:2 10bit"]] },
};
const state = { "g:rm": 0, "g:ff_std": 0, "g:raw_std": 2, "g:q_std": 0, "g:ff_s1": 0, "g:raw_s1": 2, "g:ff_s2": 3, "g:q_s2": 1, "g:mff": 0, "g:rfr_s4": 0, "g:rfr_hd": 0, "g:rfr_si": 0, "g:rs_s4_60": 0, "g:rs_hd_30": 0 };
const valueIn = (_f, _sec, k) => state[k];
const iqTile = { caption: "Image Quality Settings", role: "image_quality", kind: "keys", keys: ["g:ff_s1", "g:raw_s1"] };
const rfrTile = { caption: "Rec Frame Rate", role: "codec_frame_rate", kind: "keys", keys: ["g:rfr_s4"] };
const rsTile = { caption: "Record Setting", role: "codec_record_setting", kind: "keys", keys: ["g:rs_s4_60"] };

const iqSlot1 = tileText(iqTile, {}, 0, "Stills");
state["g:rm"] = 3;
const iqSort = tileText(iqTile, {}, 0, "Stills");
const movieS4 = [tileText(rfrTile, {}, 0, "Movie"), tileText(rsTile, {}, 0, "Movie")];
state["g:mff"] = 1;
const movieHd = [tileText(rfrTile, {}, 0, "Movie"), tileText(rsTile, {}, 0, "Movie")];
state["g:mff"] = 2;
const movieSi = [tileText(rfrTile, {}, 0, "Movie"), tileText(rsTile, {}, 0, "Movie"), activeMainTileInfo(rsTile, "Movie", {}, 0).hoverNote];
console.log(JSON.stringify({ iqSlot1, iqSort, movieS4, movieHd, movieSi }));
"""
    )
    r = subprocess.run(["node", "-e", code], capture_output=True, text=True, timeout=60)
    assert r.returncode == 0, r.stderr
    got = json.loads(r.stdout)
    assert got["iqSlot1"] == "RAW · Lossless L"
    assert got["iqSort"] == "1: RAW · Lossless L  ·  2: JPEG · Fine"
    assert got["movieS4"] == ["60p", "200M 4:2:2 10bit"]
    assert got["movieHd"] == ["30p", "50M 4:2:2 10bit"]
    assert got["movieSi"][:2] == ["24p", "—"]
    assert "XAVC S-I 4K" in got["movieSi"][2]


def test_sony_orange_selection_and_enter_key_in_proof_viewer():
    html = (ROOT / "kit" / "tools" / "proof_viewer.html").read_text(encoding="utf-8")
    assert "--sel: #aa3c14; --sel-ink: #ffffff; --sel-muted: #323438; --sel-muted-ink: #ffffff; --focus: #f2762e;" in html
    assert "--sel: #ffceb0; --sel-ink: #7a2408; --sel-muted: #e0e3e8; --sel-muted-ink: #000000; --focus: #b03812;" in html
    assert ".cols .col.pane-focused { border-top-color: var(--focus); }" in html
    assert "background: var(--sel-muted); color: var(--sel-muted-ink);" in html
    assert ".pv-scope button[aria-pressed=\"true\"] { background: var(--sel-muted); color: var(--strong); border-color: var(--rule); box-shadow: inset 0 -2px 0 var(--focus); }" in html
    assert ".chips button[aria-pressed=\"true\"] { background: var(--sel-muted); color: var(--strong); border-color: var(--rule); box-shadow: inset 0 -2px 0 var(--focus); }" in html
    assert ".modes button[aria-pressed=\"true\"] { background: var(--sel-muted); color: var(--strong); border-color: var(--rule); box-shadow: inset 0 -2px 0 var(--focus); }" in html
    assert ".button[aria-pressed=\"true\"] { background: var(--sel-muted); color: var(--strong); border-color: var(--rule); box-shadow: inset 0 -2px 0 var(--focus); }" in html
    assert ".tools button.on { background: var(--sel-muted); color: var(--strong); border-color: var(--rule); box-shadow: inset 0 -2px 0 var(--focus); }" in html
    assert ".step-seg button.on { background: var(--sel-muted); color: var(--strong); font-weight: 600; box-shadow: inset 0 -2px 0 var(--focus); }" in html
    for sel in (
        '.modes button[aria-pressed="true"]',
        '.button[aria-pressed="true"]',
        ".tools button.on",
        ".step-seg button.on",
        '.pv-scope button[aria-pressed="true"]',
        '.chips button[aria-pressed="true"]',
    ):
        assert f"{sel} {{ background: var(--sel);" not in html
    assert '["ArrowDown", "ArrowUp", "ArrowRight", "ArrowLeft", "Enter", " "]' in html
    assert 'if (e.key === "Enter" || e.key === " ")' in html


def test_proof_viewer_parity_css_rules():
    html = (ROOT / "kit" / "tools" / "proof_viewer.html").read_text(encoding="utf-8")
    assert ".item.off[aria-current=\"true\"] .nm, .item.off[aria-current=\"true\"] .vl { color: var(--sel-ink); }" in html
    assert "#pv-rail-ctx button:focus, #pv-rail-ctx button:focus-visible { background: var(--sel); color: var(--sel-ink); outline: none; }" in html
    assert "header.top button[aria-pressed=\"true\"]:focus-visible, header.top .button[aria-pressed=\"true\"]:focus-visible { background: var(--sel); color: var(--sel-ink);" in html
    assert "@media (min-width: 1100px)" in html
    assert "body.tabs-compact.tabs-flyout-open:not(.groups-compact) .cols" in html
    assert "body.groups-compact.groups-flyout-open:not(.tabs-compact) .cols" in html
    assert "body.tabs-compact.tabs-flyout-open.groups-compact.groups-flyout-open .cols" in html
    push_block = html[html.index("@media (min-width: 1100px)"):html.index("/* compact and medium (under 760)")]
    assert "position: relative;" in push_block
    assert "transform: none;" in push_block
    assert "box-shadow: none;" in push_block


@needs_node
def test_proof_viewer_keyboard_parity_hidden_tab_fold_menus_ctx(three_menu_page):
    """Keyboard parity: hidden Proof options ignored on Guide/Tech tabs, foldable Enter toggles once, #menus arrows
    switch menus without scrolling #ilist, #pv-rail-ctx supports ArrowDown/Tab/Escape focus restore, .rtabs and
    #pv-guide-tabs switch with ArrowLeft/ArrowRight, and proof thumbnails are keyboard-focusable."""
    script = """
const recDm = DATA.records["global:0x0001"];
if (recDm && Array.isArray(recDm.ev)) {
  recDm.ev.push({
    v: 0, how: "proof", run: "kit2_pass2", label: "Single Shooting",
    frames: [["../kit2_pass2/shots/0001_chosen.png", "after OK"], ["../kit2_pass2/shots/0001_menu.png", "option lit"]],
  });
}
const group = [...$("glist").querySelectorAll("button")].find((b) => b.textContent.includes("Drive Mode"));
if (group) group.click();
const row = [...$("ilist").querySelectorAll(".item")].find((e) => e.textContent.includes("Drive Mode") && !e.textContent.includes("Limit"));
if (row) row.click();

// Thumbnail keyboard attrs
const thumbs = [...$("dbody").querySelectorAll(".proof-stage img")];
const thumbAttrsOk = thumbs.length > 0 && thumbs.every((im) => im.getAttribute("tabindex") === "0" && im.getAttribute("role") === "button");

// .rtabs ArrowRight switches Proof -> Guide -> Technical -> Proof
const rtabs = [...$("dbody").querySelectorAll(".rtabs button[role='tab']")];
const panes = [...$("dbody").querySelectorAll(".rtab-pane")];
rtabs[0].focus();
rtabs[0].dispatchEvent({ type: "keydown", key: "ArrowRight", bubbles: true, cancelable: true });
const afterRtabRight = {
  guideSelected: rtabs[1].getAttribute("aria-selected"),
  proofHidden: panes[0].hidden,
  guideHidden: panes[1].hidden,
};

// Hidden Proof .opts li.has must NOT be walked or clicked when Guide tab is active
const optItems = [...panes[0].querySelectorAll(".opts li.has")];
let hiddenOptClicks = 0;
for (const li of optItems) li.addEventListener("click", () => { hiddenOptClicks++; });
$("detail").dispatchEvent({ type: "keydown", key: "ArrowDown", bubbles: true, cancelable: true });
if (optItems[0]) optItems[0].dispatchEvent({ type: "keydown", key: "Enter", bubbles: true, cancelable: true });
// Switch to Technical and repeat
rtabs[1].dispatchEvent({ type: "keydown", key: "ArrowRight", bubbles: true, cancelable: true });
const techSelected = rtabs[2].getAttribute("aria-selected");
$("detail").dispatchEvent({ type: "keydown", key: "ArrowDown", bubbles: true, cancelable: true });
$("detail").dispatchEvent({ type: "keydown", key: "ArrowUp", bubbles: true, cancelable: true });
if (optItems[0]) optItems[0].dispatchEvent({ type: "keydown", key: "Enter", bubbles: true, cancelable: true });

// Foldable .item Enter toggles once (unfolds, does not double-toggle shut) and refocuses item
let foldResult = null;
for (const gb of [...$("glist").querySelectorAll("button")]) {
  gb.click();
  const foldEl = [...$("ilist").querySelectorAll(".item.foldable")][0];
  if (foldEl) {
    const fid = foldEl.getAttribute("data-id");
    const lineObj = currentLines.find((x) => x.id === fid);
    const wasOpen = !!(lineObj && lineObj.open);
    foldEl.focus();
    foldEl.dispatchEvent({ type: "keydown", key: "Enter", bubbles: true, cancelable: true });
    const afterLine = currentLines.find((x) => x.id === fid);
    const isOpen = !!(afterLine && afterLine.open);
    const activeId = document.activeElement && document.activeElement.getAttribute("data-id");
    foldResult = { fid, wasOpen, isOpen, activeId };
    break;
  }
}

// #menus ArrowRight switches menu without moving #ilist selection
const itemBeforeMenuArrow = state.item;
const menuBtns = [...$("menus").querySelectorAll("button")];
const menuBefore = menuBtns.find((b) => b.getAttribute("aria-pressed") === "true")?.textContent;
if (menuBtns[0]) {
  menuBtns[0].focus();
  menuBtns[0].dispatchEvent({ type: "keydown", key: "ArrowRight", bubbles: true, cancelable: true });
}
const menuAfter = [...$("menus").querySelectorAll("button")].find((b) => b.getAttribute("aria-pressed") === "true")?.textContent;
const itemAfterMenuArrow = state.item;
const sameMenuSwitched = menuBefore !== menuAfter;

// #pv-guide-tabs ArrowRight / ArrowLeft switching (page_harness does not populate static HTML children)
const gHost = $("pv-guide-tabs");
if (!gHost.querySelectorAll("button[data-hmode]").length) {
  for (const mode of ["brief", "detailed", "off"]) {
    gHost.append(el("button", { type: "button", role: "tab", "data-hmode": mode, "aria-selected": String(mode === "brief") }, mode));
  }
  syncPvGuideTabs();
}
const gTabs = [...gHost.querySelectorAll("button[data-hmode]")];
const gBefore = gTabs.findIndex((b) => b.getAttribute("aria-selected") === "true");
if (gTabs[gBefore]) {
  gTabs[gBefore].focus();
  gTabs[gBefore].dispatchEvent({ type: "keydown", key: "ArrowRight", bubbles: true, cancelable: true });
}
const gAfterRight = gTabs.findIndex((b) => b.getAttribute("aria-selected") === "true");
if (gTabs[gAfterRight]) {
  gTabs[gAfterRight].focus();
  gTabs[gAfterRight].dispatchEvent({ type: "keydown", key: "ArrowLeft", bubbles: true, cancelable: true });
}
const gAfterLeft = gTabs.findIndex((b) => b.getAttribute("aria-selected") === "true");

// #pv-rail-ctx ArrowDown, Tab trap, and Escape focus restore
const colBtn = $("rail-collapse");
colBtn.focus();
colBtn.dispatchEvent({ type: "contextmenu", bubbles: true, cancelable: true });
const ctx = document.querySelector("#pv-rail-ctx");
const ctxBtns = ctx ? [...ctx.querySelectorAll("button")] : [];
const ctxInitIdx = ctxBtns.indexOf(document.activeElement);
if (ctxBtns[ctxInitIdx]) {
  ctxBtns[ctxInitIdx].dispatchEvent({ type: "keydown", key: "ArrowDown", bubbles: true, cancelable: true });
}
const ctxAfterDownIdx = ctxBtns.indexOf(document.activeElement);
if (ctxBtns[ctxAfterDownIdx]) {
  ctxBtns[ctxAfterDownIdx].dispatchEvent({ type: "keydown", key: "Tab", bubbles: true, cancelable: true });
}
const ctxAfterTabIdx = ctxBtns.indexOf(document.activeElement);
const tabStayedInCtx = !!(ctx && ctx.contains(document.activeElement));
if (ctxBtns[ctxAfterTabIdx]) {
  ctxBtns[ctxAfterTabIdx].dispatchEvent({ type: "keydown", key: "Escape", bubbles: true, cancelable: true });
}
const ctxClosedOnEsc = !document.querySelector("#pv-rail-ctx");
const ctxRestoredFocus = document.activeElement === colBtn;

// Regression: .cell-pop dismisses on contextmenu and never swallows Escape while #pv-rail-ctx is open
const clippedNm = el("span", { class: "nm", "data-full": "Full long name" }, "Short");
const clippedItem = el("div", { class: "item" }, clippedNm);
Object.defineProperty(clippedNm, "scrollWidth", { value: 240, configurable: true });
Object.defineProperty(clippedNm, "clientWidth", { value: 80, configurable: true });
$("ilist").append(clippedItem);
const fireCapture = (type, ev) => {
  let stopped = false;
  const e = { target: ev.target || colBtn, defaultPrevented: false, preventDefault() { this.defaultPrevented = true; }, stopPropagation() { stopped = true; }, ...ev };
  for (const f of document.listeners[type] || []) {
    f(e);
    if (stopped) break;
  }
  return stopped;
};
fireCapture("pointerover", { target: clippedNm });
const popOpenedBeforeCtx = !!document.querySelector(".cell-pop");
fireCapture("contextmenu", { target: colBtn, bubbles: true, cancelable: true });
const popClosedByCtxMenu = !document.querySelector(".cell-pop");
colBtn.focus();
colBtn.dispatchEvent({ type: "contextmenu", bubbles: true, cancelable: true });
const ctx2 = document.querySelector("#pv-rail-ctx");
const ctx2Btn = ctx2 ? ctx2.querySelector("button") : null;
// Even if .cell-pop opens while #pv-rail-ctx is already visible, Escape must close both and restore focus
fireCapture("pointerover", { target: clippedNm });
const popOpenedWithCtx = !!document.querySelector(".cell-pop");
const escStoppedByPop = fireCapture("keydown", { key: "Escape", target: ctx2Btn || colBtn, bubbles: true, cancelable: true });
if (!escStoppedByPop && ctx2Btn) {
  ctx2Btn.dispatchEvent({ type: "keydown", key: "Escape", bubbles: true, cancelable: true });
}
const popClosedOnEscWithCtx = !document.querySelector(".cell-pop");
const ctx2ClosedOnEsc = !document.querySelector("#pv-rail-ctx");
const ctx2RestoredFocus = document.activeElement === colBtn;

console.log(JSON.stringify({
  thumbAttrsOk,
  afterRtabRight,
  techSelected,
  hiddenOptClicks,
  foldResult,
  menuBefore,
  menuAfter,
  sameMenuSwitched,
  itemBeforeMenuArrow,
  itemAfterMenuArrow,
  gBefore,
  gAfterRight,
  gAfterLeft,
  ctxOpen: !!ctx,
  ctxInitIdx,
  ctxAfterDownIdx,
  ctxAfterTabIdx,
  tabStayedInCtx,
  ctxClosedOnEsc,
  ctxRestoredFocus,
  popOpenedBeforeCtx,
  popClosedByCtxMenu,
  popOpenedWithCtx,
  escStoppedByPop,
  popClosedOnEscWithCtx,
  ctx2ClosedOnEsc,
  ctx2RestoredFocus,
}));
"""
    got = page_run(three_menu_page, script)
    assert not got.get("failed"), got.get("failed")
    assert got["thumbAttrsOk"] is True
    assert got["afterRtabRight"] == {"guideSelected": "true", "proofHidden": True, "guideHidden": False}
    assert got["techSelected"] == "true"
    assert got["hiddenOptClicks"] == 0
    assert got["foldResult"] is not None, "expected at least one foldable .item in three_menu_page"
    assert got["foldResult"]["isOpen"] != got["foldResult"]["wasOpen"], f"foldable item double-toggled: {got['foldResult']}"
    assert got["foldResult"]["activeId"] == got["foldResult"]["fid"]
    assert got["sameMenuSwitched"] is True, f"menu did not switch on ArrowRight: {got['menuBefore']} -> {got['menuAfter']}"
    assert got["gBefore"] == 0 and got["gAfterRight"] == 1 and got["gAfterLeft"] == 0
    assert got["ctxOpen"] is True and got["ctxInitIdx"] >= 0
    assert got["ctxAfterDownIdx"] == (got["ctxInitIdx"] + 1) % 3
    assert got["ctxAfterTabIdx"] == (got["ctxAfterDownIdx"] + 1) % 3
    assert got["tabStayedInCtx"] is True
    assert got["ctxClosedOnEsc"] is True and got["ctxRestoredFocus"] is True
    assert got["popOpenedBeforeCtx"] is True and got["popClosedByCtxMenu"] is True
    assert got["popOpenedWithCtx"] is True and got["escStoppedByPop"] is False
    assert got["popClosedOnEscWithCtx"] is True and got["ctx2ClosedOnEsc"] is True and got["ctx2RestoredFocus"] is True


def test_highlight_modes_cross_tab_group_wrap_and_2px_corners(three_menu_page):
    """Proof viewer supports Orange / Theme / Custom highlight modes, cross-tab 1..N group wraparound,
    and crisp 2px Sony-camera corners."""
    html = (ROOT / "kit" / "tools" / "proof_viewer.html").read_text(encoding="utf-8")
    assert 'id="pv-highlight"' in html
    assert 'id="pv-hi-color"' in html
    assert "function pvApplyHighlight()" in html
    assert "border-radius: 2px" in html or "border-radius:2px" in html
    assert "pvGrpWheelAccum" in html and "pvStepGroups" in html

    script = """
const sel = $("pv-highlight");
const clr = $("pv-hi-color");
const rootStyle = document.documentElement.style;
pvSetTheme("dark");
sel.value = "orange"; sel.dispatchEvent({ type: "change" });
const orangeRemoved = !rootStyle.getPropertyValue("--sel");
const orangePickerHidden = clr.hidden;
sel.value = "theme"; sel.dispatchEvent({ type: "change" });
const themeSel = rootStyle.getPropertyValue("--sel");
const themeFocus = rootStyle.getPropertyValue("--focus");
clr.value = "#2ea043"; clr.dispatchEvent({ type: "input" });
const customSel = rootStyle.getPropertyValue("--sel");
const customPickerVisible = !clr.hidden;
sel.value = "orange"; sel.dispatchEvent({ type: "change" });

// Cross-tab 1..N wraparound: ensure at least 2 numbered camera tabs exist (three_menu_page ships only Shooting).
let camTabs = DATA.menu.filter((t) => tabVisible(t) && !t.kind && !t.special && groupsOf(t).some((g) => g.num !== null));
if (camTabs.length < 2 && camTabs.length === 1) {
  const clone = JSON.parse(JSON.stringify(camTabs[0]));
  clone.tab = "Exposure/Color";
  clone.groups = [clone.groups[0]];
  DATA.menu.push(clone);
  camTabs = DATA.menu.filter((t) => tabVisible(t) && !t.kind && !t.special && groupsOf(t).some((g) => g.num !== null));
}
const t0 = camTabs[0], t1 = camTabs[1];
const g0 = groupsOf(t0).filter((g) => g.n > 0);
const g1 = groupsOf(t1).filter((g) => g.n > 0);
state.tab = t0.tab;
state.group = g0[g0.length - 1].id;
state.q = "";
draw();
$("groups").dispatchEvent({ type: "keydown", key: "ArrowDown", bubbles: true, cancelable: true });
const wrappedForward = { tab: state.tab, group: state.group, wantTab: t1.tab, wantGroup: g1[0].id };
$("groups").dispatchEvent({ type: "keydown", key: "ArrowUp", bubbles: true, cancelable: true });
const wrappedBack = { tab: state.tab, group: state.group, wantTab: t0.tab, wantGroup: g0[g0.length - 1].id };
// Middle-pane (#items) cross-group and cross-tab wraparound.
state.tab = t0.tab;
state.group = g0[0].id;
state.item = null;
state.q = "";
draw();
const firstItems0 = [...$("ilist").querySelectorAll(".item")];
const fireItemKey = (key) => {
  for (const f of document.listeners.keydown || []) f({ key, target: $("ilist"), bubbles: true, cancelable: true, preventDefault() {}, stopPropagation() {} });
};
fireItemKey("ArrowUp");
const itemsWrapBack = {
  tab: state.tab,
  group: state.group,
  item: state.item,
  wantTab: t1.tab,
  wantGroup: g1[g1.length - 1].id,
  focused: $("items").classList.contains("pane-focused"),
};
const t1LastItems = [...$("ilist").querySelectorAll(".item")];
itemsWrapBack.isLastItem = t1LastItems.length > 0 && state.item === t1LastItems[t1LastItems.length - 1].getAttribute("data-id");
fireItemKey("ArrowDown");
const itemsWrapFwd = {
  tab: state.tab,
  group: state.group,
  item: state.item,
  wantTab: t0.tab,
  wantGroup: g0[0].id,
  focused: $("items").classList.contains("pane-focused"),
  isFirstItem: firstItems0.length > 0 && state.item === firstItems0[0].getAttribute("data-id"),
};
let midGroupCheck = null;
if (g0.length >= 2) {
  const g0Items = [...$("ilist").querySelectorAll(".item")];
  for (let s = 0; s < g0Items.length; s++) fireItemKey("ArrowDown");
  const g1Items = [...$("ilist").querySelectorAll(".item")];
  const afterDown = {
    group: state.group,
    wantGroup: g0[1].id,
    isFirst: g1Items.length > 0 && state.item === g1Items[0].getAttribute("data-id"),
    focused: $("items").classList.contains("pane-focused"),
  };
  fireItemKey("ArrowUp");
  const afterUp = {
    group: state.group,
    wantGroup: g0[0].id,
    isLast: g0Items.length > 0 && state.item === g0Items[g0Items.length - 1].getAttribute("data-id"),
    focused: $("items").classList.contains("pane-focused"),
  };
  midGroupCheck = { afterDown, afterUp };
}
// All settings 3-pane continuous outline (hides #groups), expanded by default, wraparound, and distinct sliders/ftp SVGs.
const allTabEntry = $("tabs").querySelectorAll("button").find((b) => b.textContent.startsWith("All settings"));
let allSettingsCheck = null;
if (allTabEntry) {
  allTabEntry.click();
  const noGroups = document.body.classList.contains("no-groups") && $("groups").hidden;
  const allRows = [...$("ilist").querySelectorAll(".item")];
  const hasTabHead = allRows.some((r) => r.classList.contains("all-tab-head"));
  const hasGrpHead = allRows.some((r) => r.classList.contains("all-grp-head"));
  const firstId = allRows[0] && allRows[0].getAttribute("data-id");
  const lastId = allRows[allRows.length - 1] && allRows[allRows.length - 1].getAttribute("data-id");
  state.item = firstId;
  draw();
  fireItemKey("ArrowUp");
  const wrappedToLast = state.item === lastId;
  fireItemKey("ArrowDown");
  const wrappedToFirst = state.item === firstId;
  allSettingsCheck = { noGroups, hasTabHead, hasGrpHead, wrappedToLast, wrappedToFirst, count: allRows.length };
}
const svgTags = (kind) => {
  const svg = pvRailIconNode(kind).querySelector("svg");
  return svg ? [...(svg.children || [])].map((c) => String(c.tagName || c.tag || "").toLowerCase()) : [];
};
const slidersTags = svgTags("sliders");
const ftpTags = svgTags("ftp");
const editsTags = svgTags("edits");
const recordsTags = svgTags("records");
const iconDistinct = {
  slidersNotRecords: slidersTags.join(",") !== recordsTags.join(",") && slidersTags.includes("circle"),
  ftpFolderUp: ftpTags.includes("polygon") && ftpTags.includes("rect") && ftpTags.includes("path"),
  editsNotRecords: editsTags.join(",") !== recordsTags.join(",") && editsTags.includes("polygon"),
};
console.log(JSON.stringify({ orangeRemoved, orangePickerHidden, themeSel, themeFocus, customSel, customPickerVisible, wrappedForward, wrappedBack, itemsWrapBack, itemsWrapFwd, midGroupCheck, allSettingsCheck, iconDistinct }));
"""
    got = page_run(three_menu_page, script)
    assert not got.get("failed"), got.get("failed")
    assert got["orangeRemoved"] is True and got["orangePickerHidden"] is True
    assert got["themeSel"] == "#005c80" and got["themeFocus"] == "#5aaaff"
    assert got["customSel"].startswith("#") and got["customSel"] != got["themeSel"]
    assert got["customPickerVisible"] is True
    assert got["wrappedForward"]["tab"] == got["wrappedForward"]["wantTab"]
    assert got["wrappedForward"]["group"] == got["wrappedForward"]["wantGroup"]
    assert got["wrappedBack"]["tab"] == got["wrappedBack"]["wantTab"]
    assert got["wrappedBack"]["group"] == got["wrappedBack"]["wantGroup"]
    assert got["itemsWrapBack"]["tab"] == got["itemsWrapBack"]["wantTab"]
    assert got["itemsWrapBack"]["group"] == got["itemsWrapBack"]["wantGroup"]
    assert got["itemsWrapBack"]["isLastItem"] is True and got["itemsWrapBack"]["focused"] is True
    assert got["itemsWrapFwd"]["tab"] == got["itemsWrapFwd"]["wantTab"]
    assert got["itemsWrapFwd"]["group"] == got["itemsWrapFwd"]["wantGroup"]
    assert got["itemsWrapFwd"]["isFirstItem"] is True and got["itemsWrapFwd"]["focused"] is True
    if got["midGroupCheck"] is not None:
        assert got["midGroupCheck"]["afterDown"]["group"] == got["midGroupCheck"]["afterDown"]["wantGroup"]
        assert got["midGroupCheck"]["afterDown"]["isFirst"] is True and got["midGroupCheck"]["afterDown"]["focused"] is True
        assert got["midGroupCheck"]["afterUp"]["group"] == got["midGroupCheck"]["afterUp"]["wantGroup"]
        assert got["midGroupCheck"]["afterUp"]["isLast"] is True and got["midGroupCheck"]["afterUp"]["focused"] is True
    if got["allSettingsCheck"] is not None:
        ac = got["allSettingsCheck"]
        assert ac["noGroups"] is True and ac["hasTabHead"] is True and ac["hasGrpHead"] is True
        assert ac["wrappedToLast"] is True and ac["wrappedToFirst"] is True
    assert got["iconDistinct"] == {"slidersNotRecords": True, "ftpFolderUp": True, "editsNotRecords": True}


@needs_node
def test_rec_media_and_image_quality_links_across_all_16_definitions(clone, monkeypatch, capsys):
    """Every shipped dual-slot camera has both Rec. Media Settings and Image Quality Settings (11 dual, 5 single),
    and clicking `.pv-cross-link` jumps bidirectionally in Still, Movie (switching menu to Still), and All settings."""
    defs_dir = ROOT / "editor" / "definitions"
    def_paths = sorted(defs_dir.glob("*.json"))
    dual_count = 0
    single_count = 0
    for path in def_paths:
        doc = json.loads(path.read_text(encoding="utf-8"))
        got = pv.menu(doc, pv.records(doc, {}), Path("/tmp"))
        sets = pv.menu_blocks(got) or [{"name": "", "tabs": got}]
        labels = {x.get("l") for b in sets for x, _ in pv.menu_nodes(b["tabs"])}
        has_iq = "Image Quality Settings" in labels
        has_rm = "Rec. Media Settings" in labels
        assert has_iq == has_rm, f"{path.name}: has_iq={has_iq} != has_rm={has_rm}"
        if has_iq:
            dual_count += 1
        else:
            single_count += 1
    assert dual_count >= 11 and single_count >= 5 and dual_count + single_count == len(def_paths)

    mapped_camera(clone / "runs" / A1, a_key(clone))
    monkeypatch.setenv("CAMSET_CAMERA", A1)
    build(monkeypatch, capsys, "--values", str(SAMPLE))
    page = (clone / "runs" / A1 / "_viewer" / "index.html").resolve()
    script = """
// 1. Still: Shooting > Media > Rec. Media Settings -> Image Quality Settings -> Rec. Media Settings
const rmT = pvFindMenuNodeTarget("Rec. Media Settings");
const iqT = pvFindMenuNodeTarget("Image Quality Settings");
state.tab = rmT.tabName;
state.group = rmT.groupId;
state.item = rmT.nodeId;
draw();
const rmMidCount = $("ilist").querySelectorAll(".pv-cross-link").length;
const rmDetBtn = [...$("dbody").querySelectorAll("ul.reclist .pv-cross-link")].find((b) => b.textContent.includes("Image Quality Settings"));
if (rmDetBtn) rmDetBtn.click();
const afterJumpIq = { menu: MENU_NOW, tab: state.tab, group: state.group, item: state.item };
const iqMidCount = $("ilist").querySelectorAll(".pv-cross-link").length;
const iqDetBtn = [...$("dbody").querySelectorAll("ul.reclist .pv-cross-link")].find((b) => b.textContent.includes("Rec. Media Settings"));
if (iqDetBtn) iqDetBtn.click();
const afterJumpRm = { menu: MENU_NOW, tab: state.tab, group: state.group, item: state.item };

// 2. Movie: jumping from Rec. Media Settings switches MENU_NOW to Still
setMenu("Movie");
const rmMovieT = pvFindMenuNodeTarget("Rec. Media Settings");
state.tab = rmMovieT.tabName;
state.group = rmMovieT.groupId;
state.item = rmMovieT.nodeId;
draw();
const rmMovieBtn = [...$("dbody").querySelectorAll("ul.reclist .pv-cross-link")].find((b) => b.textContent.includes("Image Quality Settings"));
if (rmMovieBtn) rmMovieBtn.click();
const afterMovieJump = { menu: MENU_NOW, tab: state.tab, group: state.group, item: state.item };

// 3. All settings: jumping stays in All settings
const allTab = (DATA.menu || []).find((t) => t.kind === "all_settings");
let allCheck = null;
if (allTab) {
  state.tab = allTab.tab;
  state.group = null;
  const rmAll = pvFindMenuNodeTarget("Rec. Media Settings");
  state.item = rmAll.nodeId;
  draw();
  const btn = [...$("dbody").querySelectorAll("ul.reclist .pv-cross-link")].find((b) => b.textContent.includes("Image Quality Settings"));
  if (btn) btn.click();
  const curTab = (DATA.menu || []).find((t) => t.tab === state.tab);
  allCheck = { stayInAll: Boolean(curTab && curTab.kind === "all_settings"), onIq: state.item === pvFindMenuNodeTarget("Image Quality Settings").nodeId };
}

console.log(JSON.stringify({
  rmMidCount,
  iqMidCount,
  hasRmDetBtn: Boolean(rmDetBtn),
  hasIqDetBtn: Boolean(iqDetBtn),
  afterJumpIq,
  afterJumpRm,
  afterMovieJump,
  allCheck,
  wantIqId: iqT.nodeId,
  wantRmId: rmT.nodeId,
  wantIqGrp: iqT.groupId,
  wantRmGrp: rmT.groupId,
}));
"""
    got = page_run(page, script)
    assert not got.get("failed"), got.get("failed")
    assert got["rmMidCount"] == 0 and got["iqMidCount"] == 0
    assert got["hasRmDetBtn"] is True and got["hasIqDetBtn"] is True
    assert got["afterJumpIq"]["menu"] == "Still" and got["afterJumpIq"]["group"] == got["wantIqGrp"] and got["afterJumpIq"]["item"] == got["wantIqId"]
    assert got["afterJumpRm"]["menu"] == "Still" and got["afterJumpRm"]["group"] == got["wantRmGrp"] and got["afterJumpRm"]["item"] == got["wantRmId"]
    assert got["afterMovieJump"]["menu"] == "Still" and got["afterMovieJump"]["group"] == got["wantIqGrp"]
    if got["allCheck"] is not None:
        assert got["allCheck"]["stayInAll"] is True and got["allCheck"]["onIq"] is True


@needs_node
def test_proof_viewer_divider_double_click_autofits_items_width(three_menu_page):
    """Double-clicking `.csplit[data-mcol="3"]` fits `--mw3` to the widest items row instead of clearing it."""
    html = three_menu_page.read_text(encoding="utf-8")
    start = html.index('<script type="module">') + len('<script type="module">')
    run = Path(tempfile.mkdtemp(prefix="node_", dir=three_menu_page.parent))
    inline = "".join(m.group(1) for m in re.finditer(r"<script>\n(.*?)</script>", html, re.S))
    (run / "index.html").write_text(html, encoding="utf-8")
    setup = (
        'const _sp3 = document.createElement("div"); '
        '_sp3.className = "split csplit"; _sp3.dataset.mcol = "3"; '
        'document.getElementById("cols").append(_sp3);\n'
    )
    look = """
const sp = document.querySelector('#cols .csplit[data-mcol="3"]');
const autoFitW = pvAutoFitItemsWidthPx();
sp.dispatchEvent({ type: "dblclick" });
const mw3 = $("cols").style.getPropertyValue("--mw3");
console.log(JSON.stringify({ fit: autoFitW, mw3, hasSplit: Boolean(sp) }));
"""
    (run / "app.js").write_text(
        "const STORAGE = true, DATA_SCRIPTS = {}, OPEN = [];\n" + VIEWER_PREFIX + inline
        + "globalThis.__run = (async () => { try {\n" + setup + html[start:html.rindex("</script>")]
        + "\n" + look + "\n} catch (e) { console.log(JSON.stringify({ failed: String(e && e.message) })); } })();\n",
        encoding="utf-8",
    )
    (run / "test.js").write_text("__run", encoding="utf-8")
    r = subprocess.run(["node", str(ROOT / "kit" / "tests" / "page_harness.js"), str(run / "app.js"), str(run / "test.js")],
                       capture_output=True, text=True, timeout=120)
    assert r.returncode == 0, r.stderr
    got = json.loads(r.stdout)
    assert not got.get("failed"), got.get("failed")
    assert got["hasSplit"] is True
    assert 280 <= got["fit"] <= 560, got
    assert got["mw3"].endswith("px") and int(got["mw3"][:-2]) >= 220, got


@needs_node
def test_first_sorted_partial_camera_with_multi_record_first_row_keeps_viewer_and_docs_green(tmp_path, monkeypatch):
    """A partial camera-only definition sorting before ILCE-1M2 (e.g. DSC-RX1RM3_fw1.00) with no Draft rows,
    no main_tiles, and a 3-record first row keeps --single swaps, real Chromium checks, build_docs, and identify green."""
    import copy
    import build_docs
    import identify
    from writer import fromdata

    defs_dir = tmp_path / "definitions"
    defs_dir.mkdir()
    a1_json = ROOT / "editor" / "definitions" / f"{A1}.json"
    a1_dat = ROOT / "editor" / "definitions" / f"{A1}.DAT"
    (defs_dir / a1_json.name).write_bytes(a1_json.read_bytes())
    (defs_dir / a1_dat.name).write_bytes(a1_dat.read_bytes())

    base = json.loads(a1_json.read_text(encoding="utf-8"))
    partial = copy.deepcopy(base)
    partial["model"] = "DSC-RX1RM3"
    partial["layouts"] = [{
        "signature": "1" * 16,
        "model": "DSC-RX1RM3",
        "firmware": "1.00",
        "note": "DSC-RX1RM3 firmware 1.00",
        "doc": "docs/models/DSC-RX1RM3_fw1.00.md",
    }]
    partial["camera"]["model"] = "DSC-RX1RM3"
    partial["camera"]["display_name"] = "RX1R III"
    partial["camera"]["sample"] = "DSC-RX1RM3_fw1.00.DAT"
    partial["camera"].pop("main_tiles", None)
    # Build a small partial camera-only definition whose very first menu row ("JPEG/HEIF Switch") holds 3 records,
    # followed by a normal single-record row ("File Format").
    partial["menu"] = [
        {"tab": "Shooting", "group": "Image Quality/Rec", "label": "JPEG/HEIF Switch", "order": 1},
        {"tab": "Shooting", "group": "Image Quality/Rec", "label": "File Format", "order": 2},
    ]
    partial["settings"] = [
        {
            "key": "global:0x01cf", "area": "global", "id": 0x01CF, "size": 1, "scalar": True, "in_sets": True,
            "order": 1, "tab": "Shooting", "group": "Image Quality/Rec", "row": ["JPEG/HEIF Switch"], "row_at": [1],
            "name": "JPEG/HEIF Switch", "values": [[0, "JPEG"], [1, "HEIF(4:2:0)"], [2, "HEIF(4:2:2)"]],
            "proved": {"values": [0, 1, 2]}, "help": "Switches between JPEG and HEIF.",
        },
        {
            "key": "global:0x01dd", "area": "global", "id": 0x01DD, "size": 1, "scalar": True, "in_sets": True,
            "order": 2, "tab": "Shooting", "group": "Image Quality/Rec", "row": ["JPEG/HEIF Switch"], "row_at": [1],
            "name": "JPEG/HEIF Switch", "values": [[1, "JPEG"], [2, "HEIF"]],
            "proved": {"values": [1, 2]}, "help": "Companion format code A.",
        },
        {
            "key": "global:0x01e9", "area": "global", "id": 0x01E9, "size": 1, "scalar": True, "in_sets": True,
            "order": 3, "tab": "Shooting", "group": "Image Quality/Rec", "row": ["JPEG/HEIF Switch"], "row_at": [1],
            "name": "JPEG/HEIF Switch", "values": [[1, "JPEG"], [2, "HEIF"]],
            "proved": {"values": [1, 2]}, "help": "Companion format code B.",
        },
        {
            "key": "global:0x01f7", "area": "global", "id": 0x01F7, "size": 1, "scalar": True, "in_sets": True,
            "order": 4, "tab": "Shooting", "group": "Image Quality/Rec", "row": ["File Format"], "row_at": [2],
            "name": "File Format", "values": [[6, "XAVC HS 4K"], [7, "XAVC S 4K"], [8, "XAVC S HD"]],
            "proved": {"values": [6, 7, 8]}, "help": "Selects movie file format.",
        },
    ]

    # Verify camera_<model>_fw<fw>.json `"partial": true` stamps provenance.evidence_tier = "mixed" and strips `partial`.
    data_dir = tmp_path / "data" / "DSC-RX1RM3_fw1.00"
    data_dir.mkdir(parents=True)
    cam_file = data_dir / "camera_DSC-RX1RM3_fw1.00.json"
    cam_payload = dict(partial["camera"], partial=True)
    cam_file.write_text(json.dumps(cam_payload), encoding="utf-8")
    monkeypatch.setattr(definitions, "camera_file", lambda key: cam_file if key == "DSC-RX1RM3_fw1.00" else ROOT / "data" / key / f"camera_{key}.json")
    partial = fromdata.with_camera(partial)
    assert partial.get("provenance") == {"evidence_tier": "mixed"}
    assert "partial" not in partial["camera"]

    rx_dat = BLOCK.sealed(BLOCK.with_text(a1_dat.read_bytes(), "model", "DSC-RX1RM3"))
    (defs_dir / "DSC-RX1RM3_fw1.00.DAT").write_bytes(rx_dat)
    (defs_dir / "DSC-RX1RM3_fw1.00.json").write_text(json.dumps(partial), encoding="utf-8")

    monkeypatch.setattr(definitions, "DIR", defs_dir)
    monkeypatch.setattr(vp, "RUN_ROOT", None, raising=False)
    monkeypatch.setattr(pv, "RUN_ROOT", None)

    # 1. Status markdown & identify report Partly verified without claiming unverified firmware Draft entries.
    s_md = build_docs.status_md(partial, sample=defs_dir / "DSC-RX1RM3_fw1.00.DAT")
    assert "**Partly verified definition:** covers the camera menus mapped and proved on hardware so far" in s_md
    assert "unverified Draft entries" not in s_md
    id_lines = identify.known("1" * 16, "DSC-RX1RM3")
    assert any("Partly verified (partial camera-proved mapping" in ln for ln in id_lines), id_lines

    # 2. Single-file public viewer boots DSC-RX1RM3 first, switches cleanly to A1 via camera=A1, and passes real Chromium audit.
    out_single = tmp_path / "single.html"
    public_build(out_single, single=True)
    boot_first = viewer_look(out_single, {}, data=False, look="console.log(JSON.stringify({ cam: DATA.camera }));")
    assert boot_first["cam"] == "DSC-RX1RM3_fw1.00"
    boot_a1 = viewer_look(out_single, {}, data=False, camera=A1, look="console.log(JSON.stringify({ cam: DATA.camera }));")
    assert boot_a1["cam"] == A1

    res = subprocess.run(
        ["node", str(ROOT / "kit" / "tests" / "proof_viewer_browser.mjs"), str(out_single)],
        capture_output=True, text=True, check=False,
    )
    if res.returncode != 77:
        assert res.returncode == 0, f"stdout:\n{res.stdout}\nstderr:\n{res.stderr}"





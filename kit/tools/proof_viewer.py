"""A local page from a definition to the camera's own screens, laid out like the editor: the menu's tabs | the
tab's groups | every row of the group with its value | the chosen row, with the frames that proved each value
hidden until asked for.

    .venv/bin/python kit/tools/proof_viewer.py [--out PAGE.html] [--values FILE.DAT] [--definition KEY] [--open]
    .venv/bin/python kit/tools/proof_viewer.py --pack [--png] [--open]     # the page and its frames in its _viewer/

--open opens the page in the default browser; the last line printed is always the page's path.

    .venv/bin/python kit/tools/proof_viewer.py --public --out site/viewer                    # the definition viewer
    .venv/bin/python kit/tools/proof_viewer.py --public --single --out site/camset-viewer.html    # the same, one file

--public (the owner: "will a user be able to just open the html and then select the dat file?", and "we
want the viewer to open more than a1 ii"): the definition viewer, the same page for anyone, from public files only:
every definition in editor/definitions/ read alone (definitions.load_public, never its evidence) and the sample each
names beside it (a file the camera wrote after Initialize, personal text removed: make_sample.py), and nothing else:
no camera named, no runs/, nothing in private/ (the camera's help text, the menu tree, the record shapes, the
config), so a clone with neither builds the same bytes, and no date. The page (out/index.html) knows each camera's
model, firmware, name and container block; each camera's data is a script beside it (out/data/<model>_fw<fw>.js),
loaded with a <script> tag when the camera is shown, so the folder works from a site and from disk alike; --single
puts every camera's data in the one page. A file opened in it finds its definition as the editor's does (by trial
with each container block: that model's at that firmware, else the nearest firmware of that model, said so; a model
no definition covers shows its structure only, named by nothing); the page says it is read in the browser and never
sent anywhere. The menu is the editor's default one (the live settings without the Expert ones), laid out from each
setting's place in the definition as the editor lays it out (camkit.menu_rows: the same entries, groups and rows,
which kit/tests/test_menu_rows.py checks against the editor's own; a setting's choices for an option, which the editor
shows beside the option, under its row), and with the page's Expert switch every setting; where the definition lists
the camera's menus (camera.menus), one row set per menu and a switcher over them, one menu at a time as the editor
shows them, the one shown by default the first (docs/decisions/0028); the values are the sample's
until a file is opened (a sample, not the visitor's camera), each value says whether a proof checked it as the lean
definition says, and there are no pictures: they exist only for whoever mapped the camera. The docs site's build
writes it into site/viewer/ (.github/workflows/docs.yml). A definition need not be a tracked file: a mapper's own,
not yet sent, is shown where the mapper builds the page; CI builds from the tracked ones.

The page is one definition's (editor/definitions/<model>_fw<fw>.json, docs/decisions/0019): --definition names it,
else it is the definition of the camera the kit works on (camkit.paths: --camera, CAMSET_CAMERA or
private/config.json), else, with no camera named or none of its own yet, the ILCE-1M2 firmware 4.00's (the
reference). It is built in that camera's folder, runs/<model>_fw<fw>/_viewer/index.html, and its title names the
camera. It reads only the runs of the camera the kit works on, and only when that camera is the definition's: another
camera's frames never hang on this definition's records.

No page without the camera's own runs (the owner: "Proof view shouldn't be available if the kit has never
been run on a camera. The kit runs will be owned by the end users and they'll only submit the schema"): with no camera
named, another one, or no kit2_* run in the camera's folder, nothing is written and it says why and what would make
the page available, on stderr, with exit status 3 (NO_RUNS; kit/setup.py and build_docs.py report it as not built),
and, every time, that the definition viewer needs no runs (--public builds it; PUBLIC_URL has it).
The page is for whoever ran the kit on their camera, never part of a submission. The kit's runs from before
per-camera folders (runs/kit2_*, runs/_viewer at the top of runs/) stop it with the command that moves them. The file layout view reads a download through the definition's container block
(its camera section's "file"; docs/decisions/0020), which the page carries.

Rows are the camera's own (the menu tree, the mapper's own in private/evidence/<model>_fw<firmware>/, kept private
whole, camkit.datafiles: every row pass 1 walked, greyed and action rows too, Playback's from the page scan; with no
tree on this computer, the definition's own places lay the rows out as the editor lays them out, camkit.menu_rows),
each record hung on the row its proof went through (camkit.placement,
which kit/definition_update.py places a definition's settings with, so the editor's rows hang where the page's do). Where
the definition lists the camera's menus (camera.menus), the page carries one row set per menu and switches between
them as the editor does, instead of drawing another shooting mode's rows inline under an "In Movie mode" heading
(docs/decisions/0028): a row is in the menus its own tree is (the tree's "modes": Movie, S&Q, the main tree being the
Stills Menu Map) and in every menu that lists a record hung on it (menu_rows.menus_of, the editor's own rule), and the
rows themselves are shared between the menus that list them, never copied, so the help text and the frames the page
ties to a row are tied to it once. Values are a camera download's (by default the newest session start file in the
camera's runs), as the editor shows a file's.

Evidence comes from three logs (the owner: "visual verification from the schema to actual
pictures used"):
  <run>/proofs.jsonl   prove_run: the screen after OK, then the option lit before OK (the order a person reads
                       them: before OK the round dot still marks the value before); values from the
                       run's report.json (by row and label), else from the change itself
  <run>/drive.jsonl    drive.py: every screen on the way, for each record the drive changed
  <run>/hand.jsonl     hdmi_watch.py --each: the screens the owner went through by hand
(each <run> a kit2_* folder in runs/<model>_fw<fw>/). The page names frames by path relative to itself, so it stays
in the camera's folder beside them; nothing is copied, and a missing frame is left out; its _viewer/ is made as
needed. One click on a proved row or value opens on the single screen that confirms it, the one after OK: every other
picture of that value (the option lit before OK, the other runs' proofs, the screens on the way, the owner's, and the
changes whose value no screen was read from) stays behind a disclosure that says what it holds and is closed
(docs/decisions/0028). The two captions stay the steps' own words ("1 of 2 · after OK", "2 of 2 · before OK").

Help text (the owner: "when an item is selected or hovered, can we get the help text"): each setting's
and each option's, on hover and in the chosen row (an option's under it once chosen), and in the file layout's
inspector for the setting chosen or at the cursor. Text by text (a setting's help, each option's), it is the camera's
In-Camera Guide text where the private help file has it (private/help/), else the project's own words
(data/<model>_fw<fw>/help_*.json, merged into the definition), and its hover says whose. A row no setting belongs to
(an action, a submenu), or whose settings have none of the camera's help, shows its own guide, from the help runs'
logs, matched by its path and the mode as kit/definition_update.py's attach_help matches a setting's row. Where the
camera's runs are here, each text of the camera's links the guide frames it was read from (kit2_help/:
kit/help_run.py, prove_run --help-text, kit/tools/help_extras.py), the setting's own row's first, and a text whose two
readings differed (kit/help_reads.py) carries both and which was kept; the project's own words never get either. The
top bar says once where the help text comes from.

My Menu and Main, from the definition's camera section: the My Menu tab (camera.my_menu) shows the file's pages,
each item by the camera's name for its code and linked to the setting that carries the code (menu_code), and every
item name by code, with the frame of the camera's page that read it back where the slot settings' proof run holds
one (<run>/mymenu_readback.json), and how many names have one. A Main entry at the top of the tabs
(camera.main_tiles) shows each mode's tiles, the value each shows for the file as the editor works it out, the
records it reads (links to their rows), and a frame of the camera's own Main page from the page scans
(kit2_page_scan*/scan.jsonl, the mode by the run's name). A definition without either part shows no such entry.

--pack copies every frame the page links into its _viewer/frames/<run>/<its path in the run> and links the
copies instead, never a frame of a --network or --owner run (marked LOCAL_ONLY or NO_READER: camkit.vlm), which stays
on this computer; the page shows no frame and no step at all of a run that opened a row an owner decision names
(NO_READER: decision 9). The copies are JPEG at quality 85, about a third of the PNG's size (--png copies the files
as they are). The folder then holds the page and all its pictures: zip it or copy it to another computer, where it opens in a
browser with no kit installed. A second pack redoes only the frames whose source is newer than the copy, and
removes the copies no page link names any more (under its _viewer/frames/ only). A build without --pack
(build_docs.py's too) links the frames in the runs again and leaves the copies be: pack again before copying the
folder. Packed or not, the folder shows the owner's own screens, so like the rest of runs/ it stays out of
every repository.
"""
import argparse
import base64
import collections
import datetime
import functools
import hashlib
import html
import json
import re
import sys
import webbrowser
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
if str(Path(__file__).resolve().parent) not in sys.path:
    sys.path.insert(0, str(Path(__file__).resolve().parent))
from camkit import ROOT, camset, datafiles, definitions, help_files, jsonl, menu_rows, paths, placement  # noqa: E402
from camkit import row_names  # noqa: E402
from camkit.placement import norm  # noqa: E402
from camkit.runs import POLL_LEFT  # noqa: E402
from camkit.vlm import LOCAL_MARKER, NO_READER_MARKER  # noqa: E402

RUN_ROOT = None          # the camera's runs the page reads (runs/<model>_fw<fw>/), or None: set by main(), place()
SCHEMA = None            # the definition the page is built from, when given (the tests); else pick_definition()
FRAMES = "frames"          # --pack: the frames' copies, in this folder beside the page
NO_RUNS = 3              # the exit status of a page refused for want of the camera's runs (kit/setup.py, build_docs.py)
PUBLIC_URL = "https://camset-dev.github.io/camset/viewer/"     # the definition viewer online (mkdocs.yml's site_url)


class Keys:
    """Schema keys, to turn a change's key (and an array index or byte offset) into the schema's own."""

    def __init__(self, settings):
        self.all = {s["key"] for s in settings}
        self.at = collections.defaultdict(list)          # base key -> [(offset, size, key)] for "@" keys
        for s in settings:
            if "@" in s["key"]:
                base, off = s["key"].split("@")
                self.at[base].append((int(off), 2, s["key"]))

    def of(self, key: str, before, after) -> list:
        """[(schema key, value)] a change touched: whole records, array elements ("[i]") or blobs' fields."""
        key = re.sub(r"^set\d+:", "set:", key)
        if not isinstance(after, list):
            return [(key, after)] if key in self.all else []
        before = before if isinstance(before, list) and len(before) == len(after) else [None] * len(after)
        out = []
        for i, (b, a) in enumerate(zip(before, after, strict=True)):          # before is after's length (above)
            if b == a:
                continue
            if f"{key}[{i}]" in self.all:
                out.append((f"{key}[{i}]", a))
            for off, size, k in self.at.get(key, ()):
                if off <= i < off + size and (k, None) not in out:
                    out.append((k, None))                 # a blob's field: its value is its bytes together
        if not out and key in self.all:
            out.append((key, None))
        return list(dict.fromkeys(out))


@functools.cache
def in_viewer(here: Path, root: Path) -> bool:
    """Whether the page goes in the camera's own _viewer/, compared as the folders are on disk (runs/ may be a link to
    another disk, and the page's folder is resolved)."""
    return Path(here).resolve() == (root / "_viewer").resolve()


def frame(run: Path, name, here: Path):
    """A frame's link: relative to the page in the camera's _viewer/, else its absolute path; with forward slashes on
    every OS, as a page's links are. None when the file is not there, and for every frame of a run that opened a row an
    owner decision names (its folder marked NO_READER_MARKER: credentials, the serial number or values the owner chose
    to log may be on them, a review): the page never links one; nor the eyes' polling target, _live.png at
    the top of a run's folder (camkit.runs.POLL_LEFT), a frame of whatever was polled last, never evidence."""
    if not name or held(run) or Path(str(name)).name in POLL_LEFT:
        return None
    for sub in ("upright", "shots", "."):
        p = run / sub / name
        if p.exists():
            return (Path("..") / p.relative_to(RUN_ROOT)).as_posix() if in_viewer(here, RUN_ROOT) else p.as_posix()
    return None


def held(run: Path) -> bool:
    """Whether the run folder `run` is one whose frames the page never shows (camkit.vlm.NO_READER_MARKER)."""
    return (Path(run) / NO_READER_MARKER).exists()


def local_only(run: Path) -> bool:
    """Whether the run folder `run` is a --network or --owner run's (camkit.vlm.LOCAL_MARKER, or NO_READER_MARKER): its
    frames are never copied for another computer by --pack."""
    return held(run) or (Path(run) / LOCAL_MARKER).exists()


def row_name(r) -> str:
    """A proof line's row as the report names it, its path as the camera draws it (camkit.row_names)."""
    name = " > ".join(row_names.renamed(r["path"]))
    if r.get("kind") == "fields" and isinstance(r.get("index"), list):
        name += f" [field {r['index'][0]}]"
    if r.get("context"):
        name += f" [{r['context']}]"
    return name


DAMAGED = {}          # a run log read with damaged lines left out -> how many (read_log; main() reports them)


def read_log(path: Path) -> list:
    """A run's log (camkit.jsonl). A line cut short at its end, a run stopped mid-write, is left out as camkit.jsonl
    leaves it. A damaged line elsewhere (a run resumed after a stop appends past a torn line; disk damage) is left out
    too, so one such line is one proof's frames missing rather than the whole page refused; but it is counted and said
    on stderr, with the first one's line, and the page's top bar says how many, so a damaged log is noticed."""
    try:
        return jsonl.read(path)
    except ValueError as e:
        whole = jsonl.read(path, bad="skip")
        with open(path, encoding="utf-8", errors="replace") as f:          # lines as camkit.jsonl splits them
            lines = [line for line in f if line.strip()]
        torn = not _parses(lines[-1])          # the stop the log ends with, left out in any case
        DAMAGED[paths.shown(path)] = len(lines) - len(whole) - torn
        print(f"{e}: {len(lines) - len(whole) - torn} damaged line(s) of it left out of the page"
              + (", and its torn last line" if torn else ""), file=sys.stderr)
        return whole


def _parses(line: str) -> bool:
    try:
        return isinstance(json.loads(line), dict)
    except ValueError:
        return False


def from_proofs(run: Path, keys: Keys, here: Path, ev):
    report = {}
    if (run / "report.json").exists():
        report = {r["row"]: r["records"] for r in json.loads((run / "report.json").read_text(encoding="utf-8"))}
    for r in read_log(run / "proofs.jsonl"):
        # a line the camera did not apply (refused, or an option drawn grey never tried) is no value's evidence: an
        # older refused line's diff is another option's, and its frames show the option refused, never written
        if not r.get("path") or r.get("applied") is False:
            continue
        row = row_name(r)
        # in the order a person reads them (the owner: a picture "with JPEG selected"): after OK first,
        # the value set, then the option lit before OK, where the round dot still marks the value before
        shots = [[p, cap] for p, cap in ((frame(run, r.get("row_frame"), here), "after OK"),
                                         (frame(run, r.get("chosen_frame"), here), "option lit")) if p]
        # a table cell's list as it showed (options_seen: it can hold options the walk never saw), which
        # the page writes under the proof's pictures ("seen"); the captions stay the two steps' own words
        seen = [str(o) for o in r.get("options_seen") or []] if isinstance(r.get("options_seen"), list) else []
        hits = {}
        for k, rec in (report.get(row) or {}).items():
            v = (rec.get("proved") or {}).get(r.get("label"))
            if isinstance(v, int):
                for sk, _ in keys.of(k, None, v):
                    hits[sk] = v
        for c in r.get("changes") or []:
            for sk, v in keys.of(c["key"], c.get("before"), c.get("after")):
                hits.setdefault(sk, v)
        for sk, v in hits.items():
            ev[sk].append({"v": v, "how": "proof", "run": run.name, "row": row, "label": r.get("label"),
                           "frames": shots, **({"seen": seen} if seen else {})})


def from_steps(run: Path, log: str, keys: Keys, here: Path, ev):
    for r in read_log(run / log):
        if not r.get("changes"):
            continue
        steps = r.get("screens") if log == "drive.jsonl" else r.get("frames")
        if not isinstance(steps, list):
            continue
        shots = [[p, s.get("after") or s.get("kind") or ""] for s in steps
                 for p in [frame(run, s.get("frame"), here)] if p]
        row = " > ".join(r.get("path") or []) if log == "drive.jsonl" else "by hand"
        for c in r["changes"]:
            for sk, v in keys.of(c["key"], c.get("before"), c.get("after")):
                ev[sk].append({"v": v, "how": "drive" if log == "drive.jsonl" else "hand", "run": run.name,
                               "row": row, "label": r.get("note") or "", "frames": shots,
                               "before": c.get("before") if not isinstance(c.get("before"), list) else None})


def the_runs() -> list:
    """The kit's runs of the camera the page reads (runs/<model>_fw<fw>/kit2_*): none in a clone that has not mapped
    it, or when the page reads no camera's runs."""
    if RUN_ROOT is None or not RUN_ROOT.is_dir():
        return []
    return sorted((p for p in RUN_ROOT.iterdir() if p.is_dir() and p.name.startswith("kit2_")), key=lambda p: p.name)


def definition_key(doc) -> str:
    """The camera the definition is (its first layout's model and firmware): <model>_fw<fw>, which also names its
    data/ folder."""
    return definitions.key(doc)


def pick_definition(given: str = None) -> Path:
    """The definition the page is built from: the one named, else the active camera's when it has one, else the
    reference (the ILCE-1M2 firmware 4.00's)."""
    if given:
        p = definitions.path(given)
        if not p.exists():
            raise SystemExit(f"no definition of {given} ({p.relative_to(ROOT).as_posix()})")
        return p
    got = paths.camera()
    if got and definitions.path(got[0]).exists():
        return definitions.path(got[0])
    return definitions.path(definitions.REFERENCE)


def place(doc) -> tuple:
    """(the folder the page goes in, the camera's runs it reads or None, why there is no page when it reads none):
    the definition's camera folder, runs/<model>_fw<fw>/; its runs only when the kit works on that camera
    (camkit.paths) and has run on it here (the_runs()), else the page is refused (main())."""
    mine = definition_key(doc)
    folder = paths.runs_top() / mine
    got = paths.camera()
    how = ("The page shows the camera's own screens from the kit's runs, so it is only for whoever ran the kit on "
           "their camera; a submission carries the camera's definition, never its runs.")
    # every refusal ends with the page that needs no runs, the definition viewer (kit/setup.py's line says so)
    public = ("The definition viewer needs no runs: it shows a settings file's values by name, in a browser; "
              f"kit/tools/proof_viewer.py --public --out site/viewer builds it here, and {PUBLIC_URL} has it online.")
    if got is None:
        return folder, None, (f"No proof viewer for {mine}: no camera's runs are on this computer (no camera is "
                              f"named). {how} To have it, map your camera with the kit (docs/QUICKSTART.md), then "
                              f"run this again. A camera file's settings open in the editor without it. {public}")
    if got[0] != mine:
        nxt = (f"For {got[0]}'s own page: kit/tools/proof_viewer.py --definition {got[0]}."
               if definitions.path(got[0]).exists() else
               f"{got[0]} has no definition yet: kit/definition_update.py --write writes it from its runs, and its own "
               "page can then be built.")
        return folder, None, (f"No proof viewer for {mine}: the kit works on {got[0]} ({got[1]}), and another "
                              f"camera's runs are never shown on this definition (docs/decisions/0019). {nxt} {public}")
    return folder, folder, (f"No proof viewer for {mine}: {paths.shown(folder)}/ holds no runs of the kit yet. {how} "
                            f"Run the kit on the camera (docs/QUICKSTART.md), then run this again. {public}")


def from_edges(run: Path, keys: Keys, here: Path, ev, row_title: str | None = None):
    """Edge-check frames and values from an --edges run (edges.jsonl), left out when held(run)."""
    ep = run / "edges.jsonl"
    if held(run) or not ep.exists():
        return
    base_title = row_title or "Reg. Custom Shoot Set"
    for r in read_log(ep):
        area = r.get("area") or ""
        row = f"{base_title} ({area})" if area else base_title
        frames = r.get("frames") if isinstance(r.get("frames"), dict) else {}
        values = r.get("values") if isinstance(r.get("values"), dict) else {}
        for tag, vals in values.items():
            if not isinstance(vals, dict):
                continue
            raw_frames = frames.get(tag)
            names = raw_frames if isinstance(raw_frames, list) else ([raw_frames] if isinstance(raw_frames, str) else [])
            if not names and tag == "base":
                names = [n for n in (frames.get("after_ok"), frames.get("chosen")) if isinstance(n, str)]
            shots = [[p, str(tag)] for fn in names for p in [frame(run, fn, here)] if p]
            if not shots:
                continue
            for k_raw, v in vals.items():
                for sk, sv in keys.of(k_raw, None, v):
                    ev[sk].append({"v": sv, "how": "edge", "run": run.name, "row": row, "label": str(tag), "frames": shots})


def from_events(run: Path, keys: Keys, here: Path, ev):
    """Changes paired with frames in events.jsonl, left out when held(run)."""
    ep = run / "events.jsonl"
    if held(run) or not ep.exists():
        return
    try:
        if '"changes"' not in ep.read_text(encoding="utf-8", errors="replace"):
            return
    except OSError:
        return
    for r in read_log(ep):
        if not r.get("changes"):
            continue
        raw = []
        if isinstance(r.get("frame"), str):
            raw.append((r["frame"], r.get("kind") or "event"))
        if isinstance(r.get("frames"), list):
            for s in r["frames"]:
                fn = s.get("frame") if isinstance(s, dict) else (s if isinstance(s, str) else None)
                cap = (s.get("kind") or s.get("after") or r.get("kind") or "event") if isinstance(s, dict) else (r.get("kind") or "event")
                if fn:
                    raw.append((fn, cap))
        shots = [[p, cap] for fn, cap in raw for p in [frame(run, fn, here)] if p]
        if not shots:
            continue
        row = " > ".join(r["path"]) if isinstance(r.get("path"), list) else (r.get("row") or r.get("kind") or "event")
        for c in r["changes"]:
            for sk, v in keys.of(c["key"], c.get("before"), c.get("after")):
                ev[sk].append({"v": v, "how": "event", "run": run.name, "row": row, "label": r.get("note") or r.get("kind") or "", "frames": shots})


def collect(settings, here: Path, row_title: str | None = None) -> dict:
    """The evidence of every setting, from the kit's runs; a run that opened a row an owner decision names (held) is
    left out whole: neither its frames nor its steps reach the page."""
    keys, ev = Keys(settings), collections.defaultdict(list)
    for run in the_runs():
        if held(run):
            continue
        if (run / "proofs.jsonl").exists():
            from_proofs(run, keys, here, ev)
        for log in ("drive.jsonl", "hand.jsonl"):
            if (run / log).exists():
                from_steps(run, log, keys, here, ev)
        from_edges(run, keys, here, ev, row_title=row_title)
        from_events(run, keys, here, ev)
    return ev


class Place(placement.Place):
    """Where a record sits in the camera's own menu (camkit.placement, which kit/definition_update.py places each
    setting of a definition with), and the families' place, which only the page draws."""

    def families(self, out: list, families: list):
        """Picture Profiles and Creative Looks sit in the camera group most of their records' proofs went through
        (Color/Tone), each profile or look a subsection of the family there."""
        last = None
        for f in families:
            mine = [r for r in out if r["g"].startswith(f["prefix"])]
            placed = collections.Counter((r["t"], r["cg"], r["cgi"]) for r in mine if r["cgi"] is not None)
            if placed:
                last = placed.most_common(1)[0][0]
            if not mine or not last:          # the factory defaults have no proofs: beside the family before them
                continue
            tab, cg, cgi = last
            rank = carousel_order(f["prefix"], f)
            for r in mine:
                sub = r["g"][f["prefix"].rfind(" ") + 1:] or r["g"]
                r.update({"t": tab, "cg": cg, "cgi": cgi, "fam": f["title"], "sub": sub, "so": rank.get(sub, 999)})


def map_rows(f: Path) -> list | None:
    """The rows of a pass 1 map (kit2_pass1/map_all.json, a crawl's map.json); None when it is not there or not one."""
    try:
        return json.loads(Path(f).read_text(encoding="utf-8"))["rows"]
    except (OSError, ValueError, KeyError, TypeError):
        return None


def carousel_order(prefix: str, family: dict | None = None) -> dict:
    """A family's subsections in the order the camera's carousel shows them, read in pass 1 (for families whose
    carousel matches their menu row and is not marked copy_reset)."""
    if RUN_ROOT is None:
        return {}
    if family is not None:
        if family.get("copy_reset"):
            return {}
        owner_row = family.get("owner_row")
        if not owner_row and prefix.endswith(" "):
            owner_row = [prefix.strip()]
    else:
        owner_row = [prefix.strip()] if prefix.startswith("Creative Look") else None
    if not owner_row:
        return {}
    rows = map_rows(RUN_ROOT / "kit2_pass1" / "map_all.json") or []
    rank = {}
    for row in rows:
        if row.get("path") == owner_row:
            for o in row.get("options") or []:
                rank.setdefault(o["label"].split("(")[0].strip(), len(rank))
    return rank


def as_its_camera(fn):
    """fn(doc, ...) with the definition's own camera placed (camkit.placement.placing): its ROW_NAMES rename the
    records' older row names as the writer's from_data does, whatever camera the kit works on, so the viewer places by
    the same paths as the writer."""
    @functools.wraps(fn)
    def run(doc, *a, **k):
        with placement.placing(definition_key(doc)):
            return fn(doc, *a, **k)
    return run


def _is_unverified(doc: dict, s: dict | None = None) -> bool:
    doc_tier = (doc.get("provenance") or {}).get("evidence_tier")
    if s is None:
        return doc_tier == "unverified"
    p = s.get("proved")
    tier = (p.get("evidence_tier") if isinstance(p, dict) else None) or doc_tier
    return bool(p) and tier == "unverified"


@as_its_camera
def records(doc, ev) -> list:
    out, place = [], Place(doc)
    doc_unverified = _is_unverified(doc)
    for s in doc["settings"]:
        p = s.get("proved") or {}
        unverified = _is_unverified(doc, s)
        is_proved = bool(p) and not unverified
        out.append({"k": s["key"], "n": s.get("name") or "", "t": s.get("tab") or "Other", "g": s.get("group") or "",
                    "o": s.get("order") if isinstance(s.get("order"), (int, float)) else 9999,
                    "vals": s.get("values") or [], "pv": p.get("values") if is_proved else None, "menu": p.get("menu") or [],
                    "run": p.get("run") if is_proved else None, "date": p.get("date") if is_proved else None,
                    "sampled": bool(p.get("sampled")) if is_proved else False,
                    "proved": is_proved, "why": s.get("unproved_reason"), "us": s.get("unproved_sets"), "is": bool(s.get("in_sets")),
                    "note": s.get("note") or "", "rp": s.get("row") or [], "uo": s.get("under_option"),
                    **({"draft": True} if unverified and not doc_unverified else {}),
                    **({"x": True} if s.get("expert") else {}),
                    **({"txt": True} if s.get("text") else {}),
                    **({"sa": s["shown_as"]} if s.get("shown_as") else {}),
                    **({"nf": s["number_format"]} if s.get("number_format") else {}),
                    **({"sl": s["short_labels"]} if s.get("short_labels") else {}),
                    **({"dl": s["display_labels"]} if s.get("display_labels") else {}),
                    **({"u": s["unit"]} if s.get("unit") else {}),
                    **({"vsv": s["video_system_values"]} if s.get("video_system_values") else {}),
                    "ev": ev.get(s["key"], []), **place.of(s)})
    place.families(out, [f for f in (doc.get("camera") or {}).get("families", []) if f.get("prefix")])
    for r in out:
        r["cgn"] = place.display.get(r["cg"], r["cg"])
    return out


def mode_word(mode) -> str:
    """A mode's name as the kit's run names carry it ("S&Q" in kit2_page_scan_sq, "Movie" in kit2_crawl_movie)."""
    return re.sub(r"[^a-z0-9]+", "", (mode or "").lower())


def walk_frames(here: Path, mode: str = None) -> dict:
    """Pass 1's frame of each option with the cursor on it, by row path: [[frame, label]] in the list's order. The
    Stills menu's from kit2_pass1/map_all.json; another shooting mode's (`mode`) from the maps of that mode's crawls
    (kit/crawl_map.py's <crawl>/map.json in the kit2_crawl* runs whose name names the mode, as kit/tools/menu_tree.py
    --mode reads them: kit2_crawl_movie), the plainest name first."""
    if RUN_ROOT is None:
        return {}
    rows = []
    if mode is None:
        rows = map_rows(RUN_ROOT / "kit2_pass1" / "map_all.json")
        if rows is None:
            return {}
    else:
        crawls = [p.parent for p in RUN_ROOT.glob("kit2_crawl*/map.json")
                  if mode_word(mode) in [w for w in p.parent.name[len("kit2_crawl"):].split("_") if w]]
        for crawl in sorted(crawls, key=lambda c: (len(c.name), c.name)):
            rows += [dict(r, run=r.get("run") or crawl.name) for r in map_rows(crawl / "map.json") or []]
    out = {}
    for row in rows:
        if mode is not None and tuple(norm(x) for x in row.get("path") or []) in out:          # a later crawl's row: the first's
            continue
        seen, shots = set(), []
        for o in row.get("options") or []:
            at = json.dumps(o.get("index"))          # a list's index, or [field, value] for number fields
            if at in seen:
                continue
            seen.add(at)
            f = frame(RUN_ROOT / (row.get("run") or "kit2_pass1"), o.get("frame"), here)   # the row's crawl (crawl_map)
            if f:
                shots.append([f, o.get("label") or ""])
        out[tuple(norm(x) for x in row["path"])] = shots
    return out


def decode_ascii(raw: bytes) -> str:
    """Printable ASCII bytes up to the first NUL byte."""
    end = raw.find(0)
    chunk = raw if end < 0 else raw[:end]
    return "".join(chr(b) for b in chunk if 32 <= b < 127)


def current_values(path, text_keys=()) -> dict:
    """Each global record's value in a camera download: {key: int|str} (array elements by "[i]")."""
    cs = camset.read(path)
    text_keys = set(text_keys)
    out = {}
    for rid, rec in cs.sections[0].items():
        key = f"global:0x{rid:04x}"
        if key in text_keys:
            out[key] = decode_ascii(rec.raw)
            continue
        v = rec.value()
        if isinstance(v, int):
            out[key] = v
        elif isinstance(v, list) and rec.size in (1, 2, 4, 8):
            for i, x in enumerate(v):
                out[f"{key}[{i}]"] = x
    return out


def newest_start() -> Path | None:
    """The newest session start file in the camera's runs the page reads; None without them."""
    if RUN_ROOT is None or not RUN_ROOT.is_dir():
        return None
    files = sorted(RUN_ROOT.glob("kit2_*/dat/reference_session_start.DAT"), key=lambda p: p.stat().st_mtime)
    return files[-1] if files else None


def _record_shared_mode(existing: dict, other: dict, mode: str, shared_modes: dict) -> None:
    """Record `mode` on `existing` and its matching child rows when another mode's tree holds the same row."""
    shared_modes.setdefault(id(existing), set()).add(mode)
    by_label = collections.defaultdict(list)
    for ek in existing.get("kids") or []:
        by_label[norm(ek["l"])].append(ek)
    for ok in other.get("kids") or []:
        cand = by_label.get(norm(ok["l"]))
        if cand:
            _record_shared_mode(cand.pop(0), ok, mode, shared_modes)


def mode_rows(stills, modes, tabs: list, shared_modes: dict | None = None, guide: list | None = None) -> None:
    """Each other shooting mode's rows (`modes`: [(name, placement.Tree)], the menu tree's "modes"), in place: a
    group's rows only that mode's menu has merged into the group's camera order (`placement.merge_tops` with `guide`),
    each top row marked with its mode ("mode": the tree the row is of, which says the camera menus the row is in,
    split_menus, and the mode a row's own guide was read in, attach_row_help) and per-mode top position (`_mode_pos`),
    and a group only a mode has where that mode's menu has it, its rows marked the same (the group too). A row both
    menus have is the Stills one, and a row S&Q shares with Movie is Movie's, unless records hang on it (placement.reach
    found it only there). A tab the Stills menu does not have (Movie's My Menu, which the page draws from the
    definition) is left out."""
    number = placement.merge_tops(stills, modes, guide)

    def held(x) -> bool:
        return bool(x["recs"] or x["subs"]) or any(held(k) for k in x["kids"])

    def mark(x, mode):
        x["mode"] = mode
        for k in x["kids"]:
            mark(k, mode)
    for t in tabs:
        tab = t["tab"]
        shown = {number.get((None, tab, i)) for i in range(len(stills.tops.get(tab, [])))}
        by_num = collections.defaultdict(list)
        first = {}          # id(group) -> the number of its first row
        for g in t["groups"]:
            first[id(g)] = min((number.get((None, tab, stills.where[x["id"]][2][0]), 0) for x in g["rows"]), default=None)
            for sx in g["rows"]:
                pos = stills.where.get(sx["id"])
                if pos:
                    n0 = number.get((None, tab, pos[2][0]))
                    if n0 is not None:
                        sx["_merged_n"] = n0
                        sx.setdefault("_mode_pos", {})["Stills"] = pos[2][0]
                        by_num[n0].append(sx)
        for mode, m in modes:
            for mg in (m.by_tab.get(tab) or {}).get("groups") or []:
                keep = []
                for x in mg["rows"]:
                    pos_m = m.where[x["id"]][2][0]
                    n = number.get((mode, tab, pos_m))
                    if n not in shown or held(x):
                        x["_merged_n"] = n if n is not None else 10**6
                        x.setdefault("_mode_pos", {})[mode] = pos_m
                        keep.append((n, x))
                        shown.add(n)
                    elif shared_modes is not None and by_num.get(n):
                        sx = next((cand for cand in by_num[n] if norm(cand["l"]) == norm(x["l"])), by_num[n][0])
                        sx.setdefault("_mode_pos", {})[mode] = pos_m
                        _record_shared_mode(sx, x, mode, shared_modes)
                if not keep:
                    continue
                g = next((g for g in t["groups"] if g["name"] == mg["name"]), None) or \
                    next((g for g in t["groups"] if norm(g["name"]) == norm(mg["name"])), None)
                if g is None:          # a group only a mode's menu has
                    g = {"name": mg["name"], "num": "", "rows": [], "extra": [], "mode": mode}
                    t["groups"].append(g)
                    first[id(g)] = min(n for n, _ in keep)
                else:
                    min_k = min(n for n, _ in keep)
                    first[id(g)] = min_k if first[id(g)] is None else min(first[id(g)], min_k)
                for n, x in keep:
                    mark(x, mode)
                    g["rows"].append(x)
                    if n is not None:
                        by_num[n].append(x)
        for g in t["groups"]:
            g["rows"].sort(key=lambda x: x.get("_merged_n", 10**6))
        at = 0
        for g in t["groups"]:          # a group with no row keeps its place after the one before it
            at = first[id(g)] if first[id(g)] is not None else at
            first[id(g)] = at
        t["groups"].sort(key=lambda g: first[id(g)])
        for gi, g in enumerate(t["groups"], 1):
            g["num"] = gi


def option_page(r: dict, row: dict) -> bool:
    """A record (records()) the definition places on the page an option of `row` opens: its row ("rp") steps from that
    row through the option ("uo", its under_option) to the page's rows (["Zebra Level", "Custom 1", "Type"])."""
    path, opt = r.get("rp") or [], r.get("uo")
    return bool(opt) and opt in path[1:] and norm(path[path.index(opt, 1) - 1]) == norm(row["l"])


def under_row_option(r: dict, row: dict) -> bool:
    """Whether record `r` sits under an option of `row`, either on an option's sub-page or beside the row's options."""
    return option_page(r, row) or (
        bool(r.get("uo")) and bool(r.get("rp")) and norm(r["rp"][-1]) == norm(row["l"])
    )


def page_place(r: dict, pages: dict) -> int:
    """Where a record on the page an option opens (option_page) stands among the page's rows, in the order the
    definition places them (`pages`: placement.page_orders, its row_at, which the camera's drawn order set where a probe
    read it: Zebra Level > Custom 1's Type first); after them all where the page does not list its row."""
    path, opt = r["rp"], r["uo"]
    i = path.index(opt, 1)
    rows = [norm(x) for x in pages.get((norm(str(path[i - 1]).translate(placement.LOOKALIKES)),
                                        norm(opt.translate(placement.LOOKALIKES))), [])]
    mine = norm(str(path[i + 1])) if i + 1 < len(path) else None
    return rows.index(mine) if mine in rows else len(rows)


FIRST_TREE_MODE = "Stills"          # the mode the menu tree's own tabs were walked in (pass 1's Stills Menu Map)


@as_its_camera
def menu(doc, recs, here: Path):
    """The page's row sets: one per camera menu where the definition lists them (camera.menus, as a list of
    {"name", "title" (the hover the definition gives it), "tabs"} in the definition's order, decision 28), else the one
    row set of tabs it always was. With the camera's menu tree on this computer each row set is that tree's rows split
    per menu (split_menus); without one, and where the definition places its settings, the definition's own places lay
    the rows out as the editor does (definition_menus)."""
    cam = definition_key(doc)
    menus = menu_rows.menu_list(doc)
    try:
        tree = datafiles.load_menu_tree(cam)          # the mapper's own, private whole (private/evidence/)
    except datafiles.NoMenuTree:
        datafiles.say_no_menu_tree(datafiles.menu_tree_file(cam),
                                   "the viewer lays the rows out as the definition places them, not as the camera's "
                                   "own menu tree walks them" if menus else
                                   "the viewer lists every record under its tab and group, not on the camera's own "
                                   "menu rows")
        tree = {"tabs": []}
    if menus and not tree.get("tabs"):
        return definition_menus(doc, recs, menus)
    shared_modes = collections.defaultdict(set)
    tabs = tree_menu(doc, recs, here, tree, shared_modes=shared_modes)
    return split_menus(doc, tabs, menus, shared_modes=shared_modes) if menus else tabs


def _follow_placed_row(m, hit, row: list):
    """Walk `hit` down existing or grown sub-rows named by `row` when writer normalization nested a placed row
    deeper than its proof paths."""
    if not hit or hit["id"] not in m.where:
        return hit
    _, hit_path, _ = m.where[hit["id"]]
    if len(row) <= len(hit_path) or [norm(x) for x in row[:len(hit_path)]] != [norm(x) for x in hit_path]:
        return hit
    tail = list(row[len(hit_path):])
    cur = hit
    while tail:
        label = tail[0]
        kid = next((k for k in cur["kids"] if k["l"] == label), None)
        if kid is None:
            kid = next((k for k in cur["kids"] if norm(k["l"]) == norm(label)), None)
        if kid is None:
            break
        cur = kid
        tail.pop(0)
    return m.grow(cur, tail) if tail else cur


def _group_linked_keys(keys: list[str], by_key: dict) -> list[list[str]]:
    """Group record keys by `menu_rows.links_with` while preserving definition order."""
    groups: list[list[str]] = []
    for k in keys:
        s = by_key.get(k)
        if s is not None:
            for grp in groups:
                s0 = by_key.get(grp[0])
                if s0 is not None and menu_rows.links_with(s0, s):
                    grp.append(k)
                    break
            else:
                groups.append([k])
        else:
            groups.append([k])
    return groups


def _make_tree_node(nid: str, label: str, recs: list[str], mode=None, kids: list | None = None) -> dict:
    x = {"id": nid, "l": label, "recs": recs, "kids": kids or [], "subs": [], "st": "", "why": "", "opts": [], "walk": []}
    if mode is not None:
        x["mode"] = mode
    return x


def _structure_screen_node(x: dict, by_key: dict, also_kept: str | None = None) -> bool:
    """Structure a two-pane screen row (e.g. Focus Area) into its master record plus rail panes and Also Kept children."""
    recs = x.get("recs") or []
    if x.get("kids") or x.get("subs") or len(recs) <= 1:
        return False
    master = next((by_key[k] for k in recs if k in by_key and by_key[k].get("screen") and menu_rows.option_tree(by_key[k])), None)
    if master is None:
        return False
    tree_opts = menu_rows.option_tree(master) or []
    groups = _group_linked_keys(recs, by_key)
    master_grp = next((g for g in groups if master["key"] in g), None)
    if master_grp is None:
        return False
    other_grps = [g for g in groups if g is not master_grp]
    mode = x.get("mode")
    kids = []
    rail_labels = {entry["label"] for entry in tree_opts}
    for pi, entry in enumerate(tree_opts):
        label = entry["label"]
        pane_grps = [g for g in other_grps if (by_key.get(g[0]) or {}).get("pane") == label]
        if not pane_grps:
            continue
        pane_kids = [_make_tree_node(f"{x['id']}:p{pi}k{ki}", (by_key.get(g[0]) or {}).get("name") or g[0], g, mode)
                     for ki, g in enumerate(pane_grps)]
        kids.append(_make_tree_node(f"{x['id']}:p{pi}", label, [], mode, pane_kids))
    kept_grps = [g for g in other_grps if (by_key.get(g[0]) or {}).get("pane") not in rail_labels]
    if kept_grps:
        kept_kids = [_make_tree_node(f"{x['id']}:ak{ki}", (by_key.get(g[0]) or {}).get("name") or g[0], g, mode)
                     for ki, g in enumerate(kept_grps)]
        kids.append(_make_tree_node(f"{x['id']}:also", f"{also_kept or menu_rows.ALSO_KEPT} ({len(kept_grps)})", [], mode, kept_kids))
    x["recs"] = master_grp
    x["kids"] = kids
    x["screen"] = 0
    x["single"] = True
    return True


def _iq_slot_and_label(name: str) -> tuple[str | None, str, bool]:
    """Parse an Image Quality Settings record name into `(slot_key, clean_label, is_copy)`."""
    trimmed = (name or "").strip()
    if not trimmed.endswith(")"):
        return None, trimmed, False
    open_i = trimmed.rfind("(")
    if open_i <= 0:
        return None, trimmed, False
    prefix = trimmed[:open_i].strip()
    tag = trimmed[open_i + 1:-1].strip().lower()
    is_copy = False
    if tag.endswith(", copy"):
        is_copy = True
        tag = tag[:-6].strip()
    elif tag.endswith(" copy"):
        is_copy = True
        tag = tag[:-5].strip()
    if tag in ("one slot", "stills"):
        slot = "one"
    elif tag in ("slot 1", "slot 1 stills"):
        slot = "slot1"
    elif tag in ("slot 2", "slot 2 stills"):
        slot = "slot2"
    else:
        return None, trimmed, False
    label = f"{prefix} (copy)" if is_copy else prefix
    return slot, label, is_copy


def _iq_param_rank(prefix: str) -> int:
    low = prefix.lower()
    if low.startswith("file format"):
        return 0
    if low.startswith("raw file type"):
        return 1
    if "quality" in low:
        return 2
    if "image size" in low:
        return 3
    return 4


def _structure_image_quality_node(x: dict, by_key: dict, iq_spec: dict | None = None) -> bool:
    """Group dual-slot Image Quality Settings records into Standard / Slot 1 / Slot 2 subsections matching the editor."""
    recs = x.get("recs") or []
    want_heading = (iq_spec or {}).get("heading") or "Image Quality Settings"
    if x.get("l") != want_heading or x.get("kids") or x.get("subs") or len(recs) < 4:
        return False
    buckets: dict[str, list[tuple[int, int, int, str, list[str]]]] = {"one": [], "slot1": [], "slot2": []}
    other: list[tuple[str, list[str]]] = []
    key_meta: dict[str, tuple[str, int, str]] = {}
    dn_meta: dict[str, tuple[str, int, str]] = {}
    spec_rows = (iq_spec or {}).get("rows") or []
    for ri, row in enumerate(spec_rows):
        rlbl = row.get("label") or ""
        for field, slot in (("standard_key", "one"), ("slot1_key", "slot1"), ("slot2_key", "slot2")):
            rk = row.get(field)
            if rk:
                key_meta[rk] = (slot, ri, rlbl)
                rec = by_key.get(rk) or {}
                dn = rec.get("display_name") or rec.get("name")
                if dn:
                    dn_meta[dn] = (slot, ri, rlbl)
    for gi, grp in enumerate(_group_linked_keys(recs, by_key)):
        rec0 = by_key.get(grp[0]) or {}
        name = rec0.get("name") or grp[0]
        hit = key_meta.get(grp[0])
        is_copy = False
        if hit is None and rec0.get("expert") and rec0.get("display_name") in dn_meta:
            hit = dn_meta[rec0["display_name"]]
            is_copy = True
        if hit is not None:
            slot, rank, rlbl = hit
            label = f"{rlbl} (copy)" if is_copy else rlbl
            buckets[slot].append((rank, 1 if is_copy else 0, gi, label, grp))
        elif not spec_rows:
            slot, label, is_copy = _iq_slot_and_label(name)
            if slot is not None:
                base = label[:-7].strip() if is_copy and label.endswith(" (copy)") else label
                buckets[slot].append((_iq_param_rank(base), 1 if is_copy else 0, gi, label, grp))
            else:
                other.append((name, grp))
        else:
            other.append((name, grp))
    if not (buckets["one"] and (buckets["slot1"] or buckets["slot2"])):
        return False
    mode = x.get("mode")
    slot_titles = (
        ("one", "Single / Simult. Recording"),
        ("slot1", "Slot 1 (Sort Recording)"),
        ("slot2", "Slot 2 (Sort Recording)"),
    )
    kids = []
    for si, (skey, title) in enumerate(slot_titles):
        items = sorted(buckets[skey], key=lambda t: (t[0], t[1], t[2]))
        if not items:
            continue
        skids = [_make_tree_node(f"{x['id']}:iq{si}_{ki}", lbl, grp, mode) for ki, (_, _, _, lbl, grp) in enumerate(items)]
        slot_node = _make_tree_node(f"{x['id']}:iq{si}", title, [], mode, skids)
        slot_node["flat"] = True
        kids.append(slot_node)
    for oi, (name, grp) in enumerate(other):
        kids.append(_make_tree_node(f"{x['id']}:iqx{oi}", name, grp, mode))
    x["recs"] = []
    x["kids"] = kids
    return True


def _split_companion_recs(x: dict, by_key: dict) -> None:
    """Keep primary row setting(s) matching the node label on `x['recs']` and move companion rows into `x['kids']`."""
    recs = x.get("recs") or []
    if x.get("fam") or x.get("subs") or len(recs) <= 1:
        return
    groups = _group_linked_keys(recs, by_key)
    if len(groups) <= 1:
        return
    stars = x["l"].count("★")
    target = norm(x["l"])
    own, rest = [], []
    for g in groups:
        name = (by_key.get(g[0]) or {}).get("name") or ""
        if norm(name) == target and name.count("★") == stars:
            own.extend(g)
        else:
            rest.append((name or g[0], g))
    if not own or not rest:
        return
    mode = x.get("mode")
    extra_kids = [_make_tree_node(f"{x['id']}:c{i}", name, g, mode) for i, (name, g) in enumerate(rest)]
    x["recs"] = own
    x["kids"] = extra_kids + list(x.get("kids") or [])
    x["single"] = True


def _attach_option_subs(x: dict, subs_map: dict, by_key: dict) -> None:
    """Attach family/option subsections to node `x`, converting under-option sub-choices on primary rows to `kids`."""
    ordered = sorted(
        subs_map.items(),
        key=lambda kv: (kv[1][0], [int(c) if c.isdigit() else c for c in re.split(r"(\d+)", kv[0])]),
    )
    if not x.get("fam") and x.get("recs"):
        mode = x.get("mode")
        kids = list(x.get("kids") or [])
        for oi, (opt_name, (_, keys)) in enumerate(ordered):
            opt_kids = [
                _make_tree_node(f"{x['id']}:uk{oi}_{ki}", (by_key.get(g[0]) or {}).get("name") or g[0], g, mode)
                for ki, g in enumerate(_group_linked_keys(keys, by_key))
            ]
            kids.append(_make_tree_node(f"{x['id']}:u{oi}", opt_name, [], mode, opt_kids))
        x["kids"] = kids
        x["single"] = True
        return
    if x.get("fam"):
        x["kids"] = []          # the profiles and looks come from their records
    x["subs"] = [{"name": s, "keys": keys} for s, (_, keys) in ordered]


def tree_menu(doc, recs, here: Path, tree: dict, shared_modes: dict | None = None) -> list:
    """The camera's tabs, groups and rows (the menu tree), every record hung on the row its proof went through
    (placement.grown, as the definition places it: a row in another tab where its own tab has none, the sub-rows its
    paths name under a row the tree knows none under; else by its name, else at the end of its group), Picture
    Profiles and Creative Looks as subsections of their rows, and so the page an option of a row opens (option_page);
    the other shooting modes' rows after a group's Stills
    rows (mode_rows), and the records placement hangs there with them; records no menu lists in groups of their own
    after the camera's."""
    cam = definition_key(doc)
    # each record hangs by the paths the writer places it by (placement.placing_paths): its row given by hand
    # (HAND_PLACES) in place of its proof paths, a silent proof's path in the mode the camera's own files give it
    from writer import hand_tables          # here: the definition viewer (--public) runs from kit/camkit alone
    tables = hand_tables.load(cam, evidence=False)          # the public tables: HAND_PLACES, MENUS
    paths_of = placement.placing_paths(doc, tree, {k: [e["row"]] for k, e in tables.HAND_PLACES.items()}, tables.MENUS)
    by_key = {s["key"]: s for s in doc["settings"]}
    cam_tree = placement.Tree(doc, tree, walk_frames(here))          # the rows, and where a record hangs on them
    modes = placement.mode_trees(doc, tree, {m.get("mode"): walk_frames(here, m["mode"]) for m in tree.get("modes") or [] if m.get("mode")})
    tabs, by_tab, nodes, find = cam_tree.tabs, cam_tree.by_tab, cam_tree.nodes, cam_tree.find
    leaves = placement.leaf_rows([cam_tree] + [m for _, m in modes])          # before any row is grown from the paths

    other = collections.defaultdict(list)          # tab -> {group name: [keys]} the menu does not list
    fams = collections.defaultdict(dict)           # family row id -> {sub: [keys]}
    pages, placed = placement.page_orders(doc), {}  # each option page's rows as the definition places them; by key
    for r in recs:
        t = by_tab.get(r["t"])
        if r.get("fam"):
            row = find(r["t"], [norm(" ".join(r["g"].split()[:2]))], r["cg"]) if t else None
            if row:
                fams[row["id"]].setdefault(r["sub"], (r.get("so", 999), []))[1].append(r["k"])
                row["fam"] = r["fam"]
                continue
        s = by_key.get(r["k"])
        menus = paths_of(s) if s is not None else [r["menu"]] if isinstance(r["menu"], str) else r["menu"]
        if not menus and s is not None and s.get("row"):
            rm = s.get("row_mode")
            row_str = " > ".join(s["row"])
            menus = [f"{row_str} [{rm} mode]" if rm else row_str]
        # as the definition places it: in another tab where its own has no row, on the sub-rows its paths name where
        # the tree knows none (headings with no walk frames of their own)
        m, hit = placement.grown(cam_tree, modes, leaves, menus, r["t"], r["cg"], r["n"])
        if hit and s is not None and "row" in s and not s.get("under_option") and not option_page(r, hit):
            srow = s["row"]
            if hit["id"] in m.where and [norm(x) for x in m.where[hit["id"]][1]] != [norm(x) for x in srow]:
                g_node = m.where[hit["id"]][0][1]
                top_node = next((k for k in (g_node.get("rows") if isinstance(g_node, dict) else ()) if norm(k["l"]) == norm(srow[0])), None)
                hit = _follow_placed_row(m, top_node or hit, srow)
            else:
                hit = _follow_placed_row(m, hit, srow)
        g = None if hit else cam_tree.hang(r["t"], menus, r["cg"], r["n"])[1]
        if hit and under_row_option(r, hit):
            # on the page an option of the row opens (Zebra Level's Custom 1 boxes) or beside the row's options
            # (White Balance fine-tune, Drive Mode speeds/brackets): group under its under_option label
            fams[hit["id"]].setdefault(r["uo"], (999, []))[1].append(r["k"])
            if option_page(r, hit):
                placed[r["k"]] = page_place(r, pages)
        elif hit:
            hit["recs"].append(r["k"])
            if s is not None and hit["id"] in m.where:
                g_node = m.where[hit["id"]][0][1]
                for extra in s.get("also_rows") or ():
                    erow = extra.get("row") or ()
                    if not erow or not isinstance(g_node, dict):
                        continue
                    top_node = next((k for k in g_node.get("rows") or () if norm(k["l"]) == norm(erow[0])), None)
                    if top_node is None:
                        continue
                    ehit = _follow_placed_row(m, top_node, erow)
                    if ehit and ehit is not hit and r["k"] not in ehit["recs"]:
                        ehit["recs"].append(r["k"])
        elif g:
            g["extra"].append(r["k"])
        else:
            other[r["t"]].append(r)
    placement.order_grown_children(cam_tree, modes)
    for subs in fams.values():
        for _, keys in subs.values():
            keys.sort(key=lambda k: placed.get(k, -1))          # an option page's rows in their places; a family's as read
    guide_path = definitions.data_dir(cam) / f"help_guide_menu_{cam}.jsonl"
    guide = jsonl.read(guide_path, bad="skip") if guide_path.exists() else []
    mode_rows(cam_tree, modes, tabs, shared_modes=shared_modes, guide=guide)
    # a row the camera tells from a row of its label beside it by its icon alone: the icon's words beside its label, as
    # the definition keeps them (ROW_ICONS, placement.icon_words; the definition's row_icons), its label the camera's
    words = {i: w for m in [cam_tree] + [m for _, m in modes] for i, (_, w) in placement.icon_words(m, tables.ROW_ICONS).items()}
    also_kept = menu_rows.also_kept_label(doc)
    iq_spec = ((doc.get("camera") or {}).get("ui") or {}).get("image_quality")
    for t in tabs:
        for g in t["groups"]:
            for x, _ in nodes(g["rows"]):
                if x["id"] in words:
                    x["icon"] = words[x["id"]]          # the page draws "label (words)"
                if not _structure_screen_node(x, by_key, also_kept=also_kept) and not _structure_image_quality_node(x, by_key, iq_spec=iq_spec):
                    _split_companion_recs(x, by_key)
                if x["id"] in fams:
                    _attach_option_subs(x, fams[x["id"]], by_key)
                if (
                    not x.get("fam")
                    and not x.get("subs")
                    and x.get("kids")
                    and x.get("recs")
                    and len(_group_linked_keys(x["recs"], by_key)) == 1
                ):
                    x["single"] = True
        groups = collections.OrderedDict()
        for r in sorted(other.pop(t["tab"], []), key=lambda r: (r["g"], r["o"])):
            groups.setdefault(r["g"] or "(no group)", []).append(r["k"])
        t["others"] = [{"name": k, "keys": v} for k, v in groups.items()]
    for tab, rs in other.items():          # tabs the camera's tree does not have (My Menu)
        groups = collections.OrderedDict()
        for r in rs:
            groups.setdefault(r["g"] or "(no group)", []).append(r["k"])
        tabs.append({"tab": tab, "groups": [], "others": [{"name": k, "keys": v} for k, v in groups.items()]})
    cam_sec = doc.get("camera") or {}
    my_tab = (cam_sec.get("my_menu") or {}).get("tab") or (cam_sec.get("text") or {}).get("my_menu_name") or "My Menu"
    doc_order = {name: i for i, name in enumerate(doc.get("tabs") or ()) if name != my_tab}
    tabs.sort(key=lambda t: (
        2 if t["tab"] == my_tab else (0 if t["tab"] in doc_order else 1),
        doc_order.get(t["tab"], 0),
    ))
    return tabs


def menu_block(cam_menu: dict, tabs: list) -> dict:
    """One of the camera's menus as the page takes it: its name, the hover the definition gives it (camera.menus[].hover,
    which says the switch's position it is) and its rows."""
    return {"name": cam_menu["name"], "title": cam_menu.get("hover") or "", "tabs": tabs}


def menu_blocks(got):
    """The per-menu row sets of a menu() answer, None where the answer is the one row set of tabs it always was."""
    return got if isinstance(got, list) and got and all(isinstance(b, dict) and "tabs" in b for b in got) else None


def node_keys(tabs: list) -> set:
    """Every record key a row set holds: on a row, in a row's subsections, or in a group's extra (no row names it)."""
    return ({k for x, _ in menu_nodes(tabs)
             for k in (x.get("recs") or []) + [k for s in x.get("subs") or [] for k in s.get("keys") or []]}
            | {k for t in tabs for g in t.get("groups") or [] for k in g.get("extra") or []})


def split_menus(doc, tabs: list, menus: list, shared_modes: dict | None = None) -> list:
    """One row set per camera menu, from the one row set the camera's menu tree gave (decision 28): a row is in the
    menus its own tree is (its mode, the main tree being the Stills Menu Map) and in every menu that lists a record
    hung on it (menu_rows.menus_of, the editor's own rule), so a row two of the camera's menus share is in each of them
    and in no third, and a row of the camera's no setting is placed on stays in its own menu's set alone. The rows are
    shared between the sets, never copied: a row two menus list is the same object in both, so the help text and the
    frames the page ties to a row are tied to it once."""
    by_key = {s["key"]: s for s in doc["settings"]}
    names = [m["name"] for m in menus]

    def tree_menus(mode):
        """The menus a tree's rows are the rows of: the ones whose modes (camera.menus[].modes) the tree's mode is, else
        the one whose name it is, else the first, so no row of the camera's is left out of every menu."""
        word = mode or FIRST_TREE_MODE
        got = [m["name"] for m in menus if word in (m.get("modes") or [])]
        return set(got or [m["name"] for m in menus if norm(m["name"]) == norm(word)] or names[:1])

    def listed_menus(key):
        """The menus the definition lists a record in, by the record's own place; none where no setting of the
        definition is that record (a record of the file the definition has no setting for)."""
        s = by_key.get(key)
        return set(menu_rows.menus_of(doc, s)) if s is not None else set()

    def own_tree_menus(x):
        got = tree_menus(x.get("mode"))
        if shared_modes:
            for em in shared_modes.get(id(x), ()):
                got |= tree_menus(em)
        return got

    def node_menus(x):
        """The menus a row is in: its own tree's, and every menu that lists a record hung on it or on a row under it
        (a submenu's rows come with their row, so a menu that lists one of them lists the row that holds it)."""
        got = own_tree_menus(x)
        for k in (x.get("recs") or []) + [k for s in x.get("subs") or [] for k in s.get("keys") or []]:
            got |= listed_menus(k)
        for kid in x.get("kids") or []:
            got |= node_menus(kid)
        return got

    def keeps(key, name):
        """A record no row of the camera's menu holds (a group's extra, a group of records the menus list nowhere):
        the menus the definition lists it in, else every menu, as menu_rows.Menu.menus_listing gives an unplaced one."""
        return name in (listed_menus(key) or set(names))

    def keeps_on_node(key, name, x):
        return name in (listed_menus(key) or own_tree_menus(x))

    def filter_node(x, name):
        """Copy only what differs when stripping another menu's children/settings from `x`, keeping shared nodes identical."""
        if name not in node_menus(x):
            return None
        orig_kids = x.get("kids") or []
        orig_recs = x.get("recs") or []
        orig_subs = x.get("subs") or []
        kids = [c for kid in orig_kids if (c := filter_node(kid, name)) is not None]
        recs = [k for k in orig_recs if keeps_on_node(k, name, x)]
        subs = []
        for s in orig_subs:
            orig_ks = s.get("keys") or []
            ks = [k for k in orig_ks if keeps_on_node(k, name, x)]
            if ks:
                subs.append(s if len(ks) == len(orig_ks) else {**s, "keys": ks})
        if (orig_kids or orig_recs or orig_subs) and not (kids or recs or subs):
            return None
        same_kids = len(kids) == len(orig_kids) and all(a is b for a, b in zip(kids, orig_kids, strict=True))
        same_subs = len(subs) == len(orig_subs) and all(a is b for a, b in zip(subs, orig_subs, strict=True))
        if same_kids and len(recs) == len(orig_recs) and same_subs:
            return x
        out = {**x}
        if "kids" in x or kids:
            out["kids"] = kids
        if "recs" in x or recs:
            out["recs"] = recs
        if "subs" in x or subs:
            out["subs"] = subs
        return out

    def without(g, keys):
        """A group's or a tab's own fields but `keys`, which the row set gets of its own (the group's mode mark goes:
        the row set is one menu's, so no row of it is another mode's)."""
        return {k: v for k, v in g.items() if k not in keys}

    out = []
    for m in menus:
        name, mine = m["name"], []
        primary_mode = next((md for md in (m.get("modes") or []) if md), None)
        for t in tabs:
            groups = []
            for g in t["groups"]:
                pairs = []
                for idx, x in enumerate(g["rows"]):
                    c = filter_node(x, name)
                    if c is not None:
                        mpos = (x.get("_mode_pos") or {}).get(primary_mode) if primary_mode else None
                        sort_k = (0, mpos, idx) if mpos is not None else (1, x.get("_merged_n", idx), idx)
                        pairs.append((sort_k, c))
                pairs.sort(key=lambda pair: pair[0])
                rows = [c for _, c in pairs]
                extra = [k for k in g.get("extra") or [] if keeps(k, name)]
                if rows or extra:
                    groups.append({**without(g, ("rows", "extra", "mode")), "num": len(groups) + 1, "rows": rows, "extra": extra})
            others = [{**o, "keys": [k for k in o["keys"] if keeps(k, name)]} for o in t.get("others") or []]
            others = [o for o in others if o["keys"]]
            if groups or others:
                mine.append({**without(t, ("groups", "others")), "groups": groups, "others": others})
        out.append(menu_block(m, mine))
    # Remove temporary sort metadata in place once so shared node objects keep identical Python identity (`is`).
    stripped: set[int] = set()

    def _drop_sort_keys(node: dict) -> None:
        if id(node) in stripped:
            return
        stripped.add(id(node))
        node.pop("_merged_n", None)
        node.pop("_mode_pos", None)
        for kid in node.get("kids") or ():
            _drop_sort_keys(kid)

    for block in out:
        for t in block["tabs"]:
            for g in t["groups"]:
                for x in g["rows"]:
                    _drop_sort_keys(x)
    return out


def definition_menus(doc, recs, menus: list) -> list:
    """One row set per camera menu from the definition's own places alone, laid out as the definition viewer lays them
    out (public_menu, camkit.menu_rows: the editor's entries, groups and rows), with every record no menu of the camera
    lists (an Expert one, a memory set's, a record of the file the definition has no setting for) in groups of its own
    after the camera's, in every menu: the private page has no Expert switch to list them under."""
    blocks = [menu_block(m, public_menu(doc, cam_menu=m)) for m in menus]
    anywhere = {k for b in blocks for k in node_keys(b["tabs"])}
    rest = [r for r in recs if r["k"] not in anywhere]
    if rest:
        for b in blocks:
            tabs, have = b["tabs"], {t["tab"]: t for t in b["tabs"]}
            groups = collections.defaultdict(list)
            for r in sorted(rest, key=lambda r: (r["t"], r["g"], r["o"])):
                groups[(r["t"], r["g"] or "(no group)")].append(r["k"])
            for (tab, group), keys in groups.items():
                t = have.get(tab)
                if t is None:
                    have[tab] = t = {"tab": tab, "groups": [], "others": []}
                    tabs.append(t)
                t["others"].append({"name": group, "keys": keys})
    return blocks


def unmapped(doc, path) -> list:
    """The download's records no schema setting covers, as the editor's Unmapped view lists them: live ones and
    the memory sets' (set 1's values; every set holds the same records), in 256-id blocks, each with its
    shape, its value and what the mapper's record shapes found (constant, boolean, ...: read off the body's downloads,
    kept private whole beside the definition's evidence, camkit.datafiles.record_shapes_file)."""
    if not path:
        return []
    cs = camset.read(path)
    have = {"global": set(), "set": set()}
    for s in doc["settings"]:
        m = re.match(r"(global|set\d*):0x([0-9a-f]+)", s["key"])
        if m:
            have["global" if m.group(1) == "global" else "set"].add(int(m.group(2), 16))
    cam = definition_key(doc)          # found by the layout's model and firmware, as the menu tree is
    try:
        types = json.loads(datafiles.record_shapes_file(cam).read_text(encoding="utf-8")).get("types") or {}
    except (OSError, ValueError, AttributeError):
        types = {}
    out = []
    for sec, area, label in ((0, "global", "Live"), (1, "set", "Memory sets")):
        if sec >= len(cs.sections):
            continue
        for rid, rec in sorted(cs.sections[sec].items()):
            if rid in have[area] or (area == "set" and rid in have["global"]):
                continue
            v = rec.value()
            raw = str(v) if not isinstance(v, list) else " ".join(str(x) for x in v[:16]) + (" …" if len(v) > 16 else "")
            key = f"{area}:0x{rid:04x}"
            kind = types.get(key) or types.get(f"global:0x{rid:04x}") or ""
            block = rid & ~0xFF
            out.append({"key": key, "name": f"0x{rid:04x}", "tab": "Unmapped records", "order": rid,
                        "group": f"{label} 0x{block:04x}–0x{block + 0xFF:04x}", "values": [],
                        "note": f"Not in the schema. Shape {rec.size}×{rec.count}" + (f"; across the downloads: {kind}" if kind else "")
                                + (" (set 1's value; every memory set holds this record)" if area == "set" else "") + ".",
                        "raw": raw})
    return out


# ---------------------------------------------------------------- help text, and the camera's guides it was read from

HELP_RUN = "kit2_help"          # the help runs' logs and the guide frames they kept (kit/help_run.py, kit/help_reads.py)
HELP_LOGS = ("help.jsonl", "option_help.jsonl", "drive_help.jsonl", "field_help.jsonl", "carousel_help.jsonl")
ROW_LOGS = ("help.jsonl", "option_help.jsonl", "drive_help.jsonl")          # the ones that hold rows' own guides
FIRST_CONTEXT = "Stills mode"          # the menu tree's mode (pass 1's Stills Menu Map), looked in first


def guide_reads(here: Path) -> list:
    """Every In-Camera Guide the camera's help runs read (runs/<model>_fw<fw>/kit2_help/*.jsonl), with its text as
    kit/definition_update.py's attach_help takes it into the help file: the words kit/help_reads.py's readers settled on
    (by the guide's first frame), else the OCR's, a greyed row's closing line cut off. Each: {"log", "ctx", "path",
    "index", "label", "text", "how" (help_reads' verdict, "" when no second reader saw it), "ocr" and "vlm" (both
    readings, only where their words differ), "where", "frames": [[link, caption]]}. None without the camera's runs."""
    help_dir = RUN_ROOT / HELP_RUN if RUN_ROOT is not None else None
    if help_dir is None or not help_dir.is_dir():
        return []
    from definition_update import DISABLED_RE          # the help file's own cut (kit/definition_update.py)
    words = lambda t: re.sub(r"[^a-z0-9]", "", (t or "").lower())          # noqa: E731  as help_reads compares them
    reads = {x["frame"]: x for x in read_log(help_dir / "help_reads.jsonl")}
    out = []
    for log in HELP_LOGS:
        for r in read_log(help_dir / log):
            if not r.get("text") or not r.get("frames"):
                continue
            rd = reads.get(r["frames"][0]) or {}
            index = r["index"] if isinstance(r.get("index"), int) else -1
            ctx = r.get("context") or (f"{r['family']} mode" if r.get("family") else FIRST_CONTEXT)
            path = r.get("path") or (["Shoot Mode"] if r.get("family") else [r["label"]])
            tail = [r["label"]] if r.get("label") and (index >= 0 or log in ("field_help.jsonl", "carousel_help.jsonl")) else []
            where = " > ".join(([r["breadcrumb"]] if r.get("breadcrumb") else []) + list(path) + tail)
            g = {"log": log, "ctx": ctx, "path": path, "index": index, "label": r.get("label"),
                 "text": DISABLED_RE.sub("", rd.get("text") or r["text"]), "how": rd.get("how") or "", "where": where,
                 "frames": [[p, f"the camera's guide · {ctx} · {where}"] for p in
                            (frame(help_dir, name, here) for name in r["frames"]) if p]}
            if rd and words(rd.get("ocr")) != words(rd.get("vlm")):
                g.update(ocr=rd.get("ocr") or "", vlm=rd.get("vlm") or "")
            out.append(g)
    return out


def text_guides(text: str, guides: list, by_text: dict = None) -> list:
    """The guides a help text was read from, by index: those whose words are the text; else, for a row's guide with
    its number fields' own after it ("Minimum: …", as attach_help joins them), the row's and each field's. by_text:
    {text: [index]}, made here when not given."""
    if by_text is None:
        by_text = collections.defaultdict(list)
        for i, g in enumerate(guides):
            by_text[g["text"]].append(i)
    if not text:
        return []
    if text in by_text:
        return list(by_text[text])
    fields = [(j, f"{g['label']}: {g['text']}") for j, g in enumerate(guides) if g["log"] == "field_help.jsonl"]
    for row in sorted({g["text"] for g in guides if g["log"] != "field_help.jsonl" and text.startswith(g["text"] + " ")},
                      key=len, reverse=True):
        rest, got = text[len(row):].strip(), []
        while rest:
            hit = next((t for _, t in fields if rest.startswith(t)), None)
            if not hit:
                break
            got += [j for j, t in fields if t == hit]
            rest = rest[len(hit):].strip()
        if not rest:
            return list(by_text[row]) + got
    return []


def on_row(ids: list, s: dict, guides: list, label: str = None, went: dict = None) -> list:
    """Of the guides a setting's text was read from, those on the setting's own menu rows (kit/definition_update.py's
    help_rows, by which attach_help found or kept the text: the rows of its "proved" menu, then those its counted
    proofs went through, went: definition_update.proved_rows), in their mode first, else in another, else all of them (the
    same words on other rows' guides, which their captions name); of those, the row's own guide for the setting's help,
    the option's (label: the value's name) for an option's help, when there is one (a row whose every option shows
    the row's guide has many)."""
    from page_model import key_text
    from definition_update import LOOKALIKES, help_rows
    places = help_rows(s, went or {})
    key = lambda i: tuple(key_text(x).lower() for x in guides[i]["path"])          # noqa: E731
    name = lambda t: key_text((t or "").translate(LOOKALIKES)).lower()          # noqa: E731
    pick = ([i for i in ids if (guides[i]["ctx"], key(i)) in places]
            or [i for i in ids if key(i) in {p[1] for p in places}] or ids)
    own = ([i for i in pick if guides[i]["index"] < 0] if label is None
           else [i for i in pick if guides[i]["label"] and name(guides[i]["label"]) == name(label)])
    return own or pick


def used_guides(data, guides: list) -> list:
    """The guides the page links (a setting's, an option's or a row's help), renumbered in place, each with only what
    the page shows of it: its frames, where and in which mode, and both readings where they differed."""
    lists = ([r["hg"] for r in data["records"].values() if r.get("hg")]
             + [o[2] for r in data["records"].values() for o in r.get("oh") or []]
             + [x["hg"] for x, _ in every_node(data) if x.get("hg")])
    lists = list({id(ids): ids for ids in lists}.values())          # a list two texts share is renumbered once
    used = sorted({i for ids in lists for i in ids})
    new = {old: n for n, old in enumerate(used)}
    for ids in lists:
        ids[:] = [new[i] for i in ids]
    return [{k: guides[i][k] for k in ("frames", "where", "ctx", "how", "ocr", "vlm") if k in guides[i]} for i in used]


def row_guides(guides: list) -> dict:
    """(context, the row's path as attach_help keys it) -> [guide index] for each row's own guide (not an option's,
    a field's or a mode's): the keys kit/definition_update.py's attach_help matches a setting's menu row by."""
    from page_model import key_text
    out = collections.defaultdict(list)
    for i, g in enumerate(guides):
        if g["log"] in ROW_LOGS and (g["index"] if isinstance(g["index"], int) else -1) < 0:
            out[(g["ctx"], tuple(key_text(x).lower() for x in g["path"]))].append(i)
    return out


def row_help(path: list, rows: dict, mode: str = None) -> list:
    """A menu row's own guides: in its menu's mode first (the Stills menu's, else `mode`'s for another mode's row:
    "Movie mode"), else in any mode the help runs read it in (as attach_help's find takes a row read in another
    mode)."""
    from page_model import key_text
    key = tuple(key_text(x).lower() for x in path)
    return rows.get((f"{mode} mode" if mode else FIRST_CONTEXT, key)) or next((v for k, v in rows.items() if k[1] == key), [])


def attach_help(recs: list, doc: dict, guides: list) -> collections.Counter:
    """Each record's help text and each option's, in place: "help" and "hs" (whose words: "camera" or "own"), "hg" (the
    guides the camera's words were read from), "oh" ([value, text, its guides, whose] per option). Text by text, the
    camera's own where the private help file has it (private/help/: the page stays local), else the project's own
    (data/<model>_fw<firmware>/help_*.json, else the definition's, merged in by definition_update, the same words); only
    the camera's words were read off a guide, so only they get its frames (the owner: "when an item is
    selected or hovered, can we get the help text"). How many texts are whose."""
    from definition_update import counted_proofs, proved_rows
    sony = help_files.read(help_files.PRIVATE / help_files.name(doc), doc)          # each only if it is this camera's
    own = help_files.read(help_files.own_path(doc), doc)
    # the rows each record's counted proofs went through, as definition_update's attach_help keeps a help by them
    went = proved_rows(counted_proofs(RUN_ROOT / "kit2_pass2")) if RUN_ROOT is not None and sony else {}
    by_text = collections.defaultdict(list)
    for i, g in enumerate(guides):
        by_text[g["text"]].append(i)

    def help_of(s):
        for src, who in ((sony, "camera"), (own, "own"), ({s["key"]: s}, "own")):
            if (src.get(s["key"]) or {}).get("help"):
                return src[s["key"]]["help"], who
        return None, None

    def options_of(s):
        """[(value, text, whose)] in the values' order: the camera's text for a value where the private file has one,
        else the project's own."""
        got = {}
        for src, who in (({s["key"]: s}, "own"), (own, "own"), (sony, "camera")):          # the last one found wins
            for v, t in (src.get(s["key"]) or {}).get("option_help") or []:
                if t:
                    got[v] = (t, who)
        return [(v, *got[v]) for v in sorted(got)]
    by_key = {s["key"]: s for s in doc["settings"]}
    told = collections.Counter()
    for r in recs:
        s = by_key.get(r["k"]) or {}
        text, who = help_of(s) if s else (None, None)
        r["help"] = text or ""
        if text:
            r["hs"], told[who] = who, told[who] + 1
            r["hg"] = on_row(text_guides(text, guides, by_text), s, guides, went=went) if who == "camera" else []
        if who == "camera" and s:
            own_h = (own.get(s["key"]) or {}).get("help") or s.get("help") or ""
            if own_h:
                r["own_help"] = own_h
        if s:
            g_txt = (own.get(s["key"]) or {}).get("guide") or s.get("guide") or ""
            a_txt = (own.get(s["key"]) or {}).get("affects") or s.get("affects") or ""
            if g_txt:
                r["guide"] = g_txt
            if a_txt:
                r["affects"] = a_txt
        opts = options_of(s) if s else []
        if opts:
            names = dict((v, lab) for v, lab in s.get("values") or [])
            r["oh"] = [[v, t, on_row(text_guides(t, guides, by_text), s, guides, names.get(v, str(v)), went)
                        if who == "camera" else [], who]
                       for v, t, who in opts]
    return told


def attach_row_help(data, guides: list, told: collections.Counter) -> None:
    """A row no setting of the file belongs to (an action, a submenu), or whose settings have none of the camera's
    help, gets its own guide, in place, matched by its path in the menu and the mode as kit/definition_update.py's
    attach_help matches a setting's row: the last reading, as attach_help keeps it; counted in told as the camera's.
    Every menu's row set is walked, each row once (every_node): a row two of the camera's menus share is one row."""
    rows, by_rec = row_guides(guides), data["records"]
    counted = set()
    for node, path in every_node(data):
        if any(by_rec.get(k, {}).get("hs") == "camera" for k in node.get("recs") or []):
            continue
        hit = row_help(path, rows, node.get("mode"))
        if hit:
            last = guides[hit[-1]]["text"]
            node.update(help=last, hg=[i for i in hit if guides[i]["text"] == last], hs="camera")
            key = (node.get("id"), tuple(path))
            if key not in counted:
                counted.add(key)
                told["camera"] += 1


def menu_nodes(tabs: list):
    """Every row of the menu view, with its path from the top row (the tab and group left out, as the help runs key
    rows)."""
    def walk(rows, path):
        for x in rows:
            yield x, path + [x["l"]]
            yield from walk(x.get("kids") or [], path + [x["l"]])
    for t in tabs:
        for g in t.get("groups") or []:
            yield from walk(g.get("rows") or [], [])


def data_menus(data) -> list:
    """Every row set the page holds: one per camera menu where the build has them (decision 28), else the one it has."""
    blocks = menu_blocks(data.get("menus"))
    return [b["tabs"] for b in blocks] if blocks else [data.get("menu") or []]


def every_node(data):
    """Each row of each of the page's row sets, once: a row two of the camera's menus list is the same object in both,
    so what the page ties to a row (its help text, its walk's frames) is tied to it once, not once per menu."""
    seen = set()
    for tabs in data_menus(data):
        for x, path in menu_nodes(tabs):
            if id(x) in seen:
                continue
            seen.add(id(x))
            yield x, path


# ---------------------------------------------------------------- My Menu and the Main page

def my_menu(doc, here: Path):
    """The definition's My Menu (camera.my_menu: one array record per page, each element a menu-item code) as the page
    shows it: every item's name by code (the slot settings' values), the settings each code opens (their menu_code),
    and the pages the slot settings' proof read back on the camera (<run>/mymenu_readback.json in the run their proof
    names: a file with known codes loaded, each page then read on the camera's screen), each with its frame. None when
    the definition has no My Menu."""
    cam = doc.get("camera") or {}
    mm = cam.get("my_menu") or {}
    if not mm.get("records"):
        return None
    ids = {f"global:0x{r:04x}" for r in mm["records"]}
    slots = [s for s in doc["settings"] if s["key"].split("[")[0] in ids]
    names = {}
    for s in slots:
        for v, lab in s.get("values") or []:
            names.setdefault(v, lab)
    opens = collections.defaultdict(list)
    for s in sorted(doc["settings"], key=lambda s: (s.get("area") != "global", s.get("order") if isinstance(s.get("order"), (int, float)) else 9999)):
        if isinstance(s.get("menu_code"), int) and s["key"].split("[")[0] not in ids:
            opens[str(s["menu_code"])].append(s["key"])
    read = []
    added = {}
    slot_runs = sorted({(s.get("proved") or {}).get("run") for s in slots} - {None}) if RUN_ROOT is not None else ()
    for run in slot_runs:
        src = RUN_ROOT / run / "mymenu_readback.json"
        if src.exists():
            for page, info in sorted(json.loads(src.read_text(encoding="utf-8")).items(), key=lambda kv: int(kv[0])):
                link = frame(RUN_ROOT / run, info.get("frame"), here)
                read.append({"run": run, "page": int(page), "in_order": bool(info.get("in_order")),
                             "slots": info.get("slots") or [],
                             "frames": [[link, f"{run} · page {page} read back on the camera"]] if link else []})
        pfile = RUN_ROOT / run / "proofs.jsonl"
        if pfile.exists():
            for line in pfile.read_text(encoding="utf-8", errors="ignore").splitlines():
                if not line.strip() or '"my_menu"' not in line:
                    continue
                try:
                    r = json.loads(line)
                except json.JSONDecodeError:
                    continue
                mm_ev = r.get("my_menu")
                if not isinstance(mm_ev, dict) or mm_ev.get("code") is None or r.get("applied") is False or not r.get("chosen_frame"):
                    continue
                code_key = str(mm_ev["code"])
                if code_key in added:
                    continue
                link = frame(RUN_ROOT / run, r.get("chosen_frame"), here)
                if link:
                    lab = str(r.get("label") or r.get("shown") or code_key)
                    added[code_key] = {
                        "run": run,
                        "page": int(mm_ev.get("page") or 1),
                        "slot": int(mm_ev.get("slot") or 0),
                        "read": lab,
                        "frames": [[link, f"{run} · Add Item: {lab}"]],
                    }
    out = {"title": (cam.get("text") or {}).get("my_menu_name") or "My Menu", "records": mm["records"],
           "empty": mm.get("empty"), "max_items": mm.get("max_items") or 0, "packed": mm.get("packed", True),
           "names": sorted([v, lab] for v, lab in names.items()), "opens": dict(opens), "read": read}
    if added:
        out["added"] = added
    return out


def main_pages(here: Path, modes: list, title: str = "Main") -> dict:
    """{mode: {"run", "frames"}}: a frame of the camera's own Main page in each mode, from the page scans of the camera's
    runs (kit/page_scan.py: every menu page with Down, the Main tile grid too; <run>/scan.jsonl): the Main page that
    follows the menu page before it in the lap (page 1; a second Main page follows the first), one frame per row of
    tiles, the first row lit first. A scan runs in one mode and its log does not say which: its run's name does, as
    the kit names them (kit2_page_scan_movie, kit2_page_scan_sq: a word of the name that is a mode's name), and a page
    scan whose name names none is the first mode's (kit2_page_scan, the Stills menu's). The plainest name first."""
    if RUN_ROOT is None or not RUN_ROOT.is_dir():
        return {}
    runs = []
    for run in RUN_ROOT.glob("kit2_page_scan*/scan.jsonl"):
        extra = [w for w in run.parent.name[len("kit2_page_scan"):].split("_") if w]
        named = [m for m in modes if mode_word(m) in extra]
        if len(named) <= 1 and modes:
            runs.append((len(extra), run.parent.name, named[0] if named else modes[0], run))
    out = {}
    for _, name, mode, scan in sorted(runs):
        if mode in out:
            continue
        recs = read_log(scan)
        lap = len(recs) > 2 and (recs[-1].get("page"), recs[-1].get("signature")) == (recs[0].get("page"), recs[0].get("signature"))
        recs = recs[:-1] if lap else recs
        for i, r in enumerate(recs):
            before = recs[i - 1] if i or lap else None
            if r.get("kind") != "tiles" or before is None or before.get("kind") == "tiles":
                continue
            page, row = [], -1
            for x in recs[i:] + (recs[:i] if lap else []):
                if x.get("kind") != "tiles" or (x.get("row") or 0) <= row:
                    break
                row = x.get("row") or 0
                link = frame(scan.parent, x.get("frame"), here)
                if link:
                    page.append([link, f"{mode}: the camera's {title} page ({name}), row {row + 1} of tiles lit"])
            if page:
                out[mode] = {"run": name, "frames": page}
                break
    return out


def main_page(doc, here: Path):
    """The camera's Main page per mode (camera.main_tiles: each tile's caption and the records it reads) with a frame
    of each mode's Main page where the runs hold one (main_pages); None when the definition has none."""
    cam = doc.get("camera") or {}
    sets = [s for s in cam.get("main_tiles") or [] if s.get("tiles")]
    if not sets:
        return None
    title = (cam.get("text") or {}).get("main_title") or "Main"
    shots = main_pages(here, [s.get("name") or "" for s in sets], title)
    return {"title": title,
            "modes": [{"name": s.get("name") or "", "tiles": s["tiles"], **shots.get(s.get("name") or "", {"run": None, "frames": []})}
                      for s in sets]}


def format_table(headers: tuple, rows: list[tuple]) -> str:
    """Format rows as aligned fixed-width columns (last column left-aligned, earlier columns right-aligned)."""
    if not headers:
        return ""
    n = len(headers)
    widths = [len(str(h)) for h in headers]
    text_rows = [tuple(str(c) for c in row) for row in rows]
    for row in text_rows:
        for i in range(n - 1):
            widths[i] = max(widths[i], len(row[i]))

    def fmt_row(row):
        cells = [row[i].rjust(widths[i]) for i in range(n - 1)] + [row[-1]]
        return " | ".join(cells)

    sep = "-+-".join("-" * w for w in widths)
    return "\n".join([fmt_row(tuple(str(h) for h in headers)), sep, *(fmt_row(r) for r in text_rows)])


def extras_rows(data) -> list[tuple[str, str, str]]:
    """Structured (count, total, description) rows for help texts, My Menu and the Main page."""
    gs, recs = data.get("guides") or [], list((data.get("records") or {}).values())
    shown = lambda ids: any(gs[i]["frames"] for i in ids or [])          # noqa: E731
    helps = [r for r in recs if r.get("help")]
    opts = [o for r in recs for o in r.get("oh") or []]
    # only the camera's words can be tied to a guide frame: the project's own are counted apart, never as unlinked
    texts = [r.get("hg") for r in helps if r.get("hs") == "camera"] + [o[2] for o in opts if o[3] == "camera"]
    nodes = [x for x, _ in every_node(data)]
    bare = [x for x in nodes if not x.get("recs") and not x.get("subs")]   # no setting of the file belongs to the row
    leaves = [x for x in bare if not x.get("kids")]
    src, osrc = collections.Counter(r.get("hs") for r in helps), collections.Counter(o[3] for o in opts)
    num = lambda n: f"{n:,}"          # noqa: E731
    rows = [
        (num(len(helps)), num(len(recs)),
         f"Settings with help ({src.get('camera', 0):,} camera guide, {src.get('own', 0):,} project)"),
        (num(len(opts)), "-",
         f"Option help texts ({osrc.get('camera', 0):,} camera guide, {osrc.get('own', 0):,} project)"),
        (num(sum(1 for g in texts if shown(g))), num(len(texts)), "Camera guide texts linked to a guide frame"),
        (num(sum(1 for g in texts if any("ocr" in gs[i] for i in g or []))), num(len(texts)),
         "Camera guide texts with differing OCR/VLM readings"),
        (num(sum(1 for x in bare if x.get("help"))), num(len(bare)),
         f"Setting-less rows with guide ({sum(1 for x in leaves if x.get('help')):,}/{len(leaves):,} leaf rows)"),
        (num(sum(1 for x in nodes if x.get("help") and x.get("recs"))), "-",
         "Rows using row guide where settings lack camera help"),
    ]
    mm = data.get("my_menu")
    if mm:
        seen = {c for p in mm["read"] if p["in_order"] and p["frames"] for c, _ in p["slots"]}
        seen |= {int(c) for c, a in (mm.get("added") or {}).items() if a.get("frames")}
        names = [c for c, _ in mm["names"] if c != mm["empty"]]
        rows.append((num(sum(c in seen for c in names)), num(len(names)), "My Menu item names with a picture"))
    main = data.get("main")
    if main:
        rows.append((num(sum(1 for m in main["modes"] if m["frames"])), num(len(main["modes"])),
                     "Main page modes with a frame"))
    return rows


def extras_line(data) -> str:
    """Aligned tabular summary on the help text, My Menu and the Main page."""
    return format_table(("Count", "Total", "Description"), extras_rows(data))



from viewer_pack import (  # noqa: E402, F401
    frame_lists,
    linked_frames,
    pack,
    pack_frames,
    pack_one,
    pack_plan,
    page_json,
    prune,
    relink,
    size_text,
)
from viewer_public import (  # noqa: E402, F401
    SINGLE_NAME,
    VIEWER_DATA,
    VIEWER_GLOBAL,
    data_script,
    first_menu,
    live_mode,
    only,
    out_refused,
    public_data,
    public_key,
    public_main,
    public_menu,
    public_records,
    public_sample,
    site_url,
    viewer_camera,
    viewer_page,
    viewer_text,
    viewer_ui,
    write_new,
)


def _parse_args() -> tuple:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--out", default=None, help="the page (default: runs/<model>_fw<fw>/_viewer/index.html, the "
                                                "definition's camera's folder)")
    ap.add_argument("--values", default=None, help="a camera download whose values the rows show (default: the "
                                                   "newest kit2_*/dat/reference_session_start.DAT in the camera's runs)")
    ap.add_argument("--pack", action="store_true", help="also copy every frame the page links into its "
                    "_viewer/frames/ (JPEG, quality 85) and link the copies: the folder then opens on any computer")
    ap.add_argument("--png", action="store_true", help="with --pack: copy the frames as they are, not as JPEG")
    ap.add_argument("--open", action="store_true", help="open the page in the default browser once it is built")
    ap.add_argument("--definition", default=None, help="the definition's camera, <model>_fw<fw> (default: the camera "
                                                        "the kit works on, else ILCE-1M2_fw4.00)")
    ap.add_argument("--public", action="store_true", help="the definition viewer instead, for anyone: every definition "
                    "in editor/definitions/ with its sample, from public files only (no runs, nothing in private/); "
                    "--out names its folder (the page, index.html, and each camera's data in data/)")
    ap.add_argument("--single", action="store_true", help=f"with --public: one page with every camera's data in it, "
                    f"which opens from disk with nothing beside it; --out names the file (site/{SINGLE_NAME})")
    return ap, ap.parse_args()


def dedup_evidence(ev: dict, here: Path, doc: dict) -> dict:
    """Deduplicate identical, cropped menu-body identical, and value-blind proof frames/entries."""
    try:
        from PIL import Image  # optional; falls back to exact byte hash if unavailable
    except Exception:
        Image = None

    sha_cache: dict[str, str | None] = {}
    img_info_by_sha: dict[str, tuple[str | None, bool]] = {}
    local_cache: dict[str, bool] = {}

    def _path_of(link: str) -> Path:
        return Path(link) if Path(link).is_absolute() else (here / link)

    def sha_of(link: str) -> str | None:
        if link not in sha_cache:
            p = _path_of(link)
            try:
                sha_cache[link] = hashlib.sha256(p.read_bytes()).hexdigest() if p.is_file() else None
            except OSError:
                sha_cache[link] = None
        return sha_cache[link]

    def _analyze_image(link: str) -> tuple[str | None, bool]:
        """Return `(cropped_body_sha, is_notice_dialog)` for `link` (>=64px screenshots); `(None, False)` otherwise."""
        sh = sha_of(link)
        if sh is None:
            return None, False
        if sh in img_info_by_sha:
            return img_info_by_sha[sh]
        body_hash: str | None = None
        notice = False
        if Image is not None:
            p = _path_of(link)
            try:
                with Image.open(p) as im:
                    w, h = im.size
                    if w >= 64 and h >= 64:
                        rgb = im.convert("RGB")
                        body = rgb.crop((0, int(h * 0.12), w, h))
                        body_hash = f"b:{w}x{h}:{hashlib.sha256(body.tobytes()).hexdigest()}"
                        # Detect Sony OK-only popup notice dialogs (dark header + dark left rail + centered orange OK).
                        small = rgb.resize((80, 60), Image.Resampling.NEAREST)
                        spx = small.tobytes()
                        top_b = sum(
                            1 for y in range(7) for x in range(80)
                            if max(spx[(y * 80 + x) * 3:(y * 80 + x) * 3 + 3]) > 80
                        ) / (7 * 80)
                        if top_b < 0.005:
                            left_b = sum(
                                1 for y in range(9, 51) for x in range(10)
                                if max(spx[(y * 80 + x) * 3:(y * 80 + x) * 3 + 3]) > 80
                            ) / (42 * 10)
                            if left_b < 0.005:
                                ok_o = sum(
                                    1 for y in range(39, 52) for x in range(24, 56)
                                    if spx[(y * 80 + x) * 3] > 140
                                    and spx[(y * 80 + x) * 3 + 1] < 90
                                    and spx[(y * 80 + x) * 3 + 2] < 35
                                ) / (13 * 32)
                                notice = ok_o > 0.20
            except Exception:
                body_hash = None
                notice = False
        img_info_by_sha[sh] = (body_hash, notice)
        return body_hash, notice

    def visual_sig(link: str) -> str | None:
        bh, _ = _analyze_image(link)
        return bh if bh is not None else sha_of(link)

    def is_notice_frame(link: str) -> bool:
        _, notice = _analyze_image(link)
        return notice

    def is_local_run(run_name: str | None) -> bool:
        if not run_name:
            return False
        if run_name not in local_cache:
            local_cache[run_name] = bool(
                RUN_ROOT is not None and (RUN_ROOT / run_name).exists() and local_only(RUN_ROOT / run_name)
            )
        return local_cache[run_name]

    non_local_by_sha: dict[str, str] = {}
    for entries in ev.values():
        if not isinstance(entries, list):
            continue
        for e in entries:
            if not isinstance(e, dict) or is_local_run(e.get("run")):
                continue
            for lk, _ in e.get("frames") or ():
                sh = sha_of(lk)
                if sh is not None and sh not in non_local_by_sha:
                    non_local_by_sha[sh] = lk

    doc_row_of = {
        s["key"]: list(s.get("row") or [])
        for s in (doc.get("settings") or [])
        if isinstance(s, dict) and s.get("key")
    }

    def is_proof_complete(e: dict) -> bool:
        steps = {st for _, st in (e.get("frames") or ())}
        return ("after OK" in steps and "option lit" in steps) or (bool(e.get("blind_row")) and "option lit" in steps)

    def proof_sort_key(idx_entry: tuple[int, dict]) -> tuple:
        idx, e = idx_entry
        return (
            1 if e.get("notice") else 0,
            0 if is_proof_complete(e) else 1,
            -len(e.get("frames") or ()),
            0 if e.get("seen") else 1,
            1 if is_local_run(e.get("run")) else 0,
            idx,
        )

    def nonproof_pick_key(idx_entry: tuple[int, dict]) -> tuple:
        idx, e = idx_entry
        return (
            0 if is_local_run(e.get("run")) else 1,
            len(e.get("frames") or ()),
            1 if (e.get("label") or e.get("before") is not None) else 0,
            -idx,
        )

    out = collections.defaultdict(list) if isinstance(ev, collections.defaultdict) else {}
    for sk, entries in ev.items():
        if not isinstance(entries, list):
            out[sk] = entries
            continue

        def frame_sig(frames) -> tuple[str, ...]:
            return tuple(visual_sig(lk) or sha_of(lk) or lk for lk, _ in frames)

        norm_entries: list[dict] = []
        for e in entries:
            if not isinstance(e, dict):
                continue
            ne = dict(e)
            is_loc = is_local_run(ne.get("run"))
            frames = [
                [non_local_by_sha.get(sha_of(lk), lk) if (is_loc and sha_of(lk) in non_local_by_sha) else lk, st]
                for lk, st in (ne.get("frames") or ())
            ]
            how = ne.get("how")
            if how == "proof" and any(st == "after OK" and is_notice_frame(lk) for lk, st in frames):
                ne["notice"] = True
            if how == "edge":
                seen_sigs = set()
                collapsed = []
                for lk, st in frames:
                    sig = visual_sig(lk)
                    if sig is not None:
                        if sig in seen_sigs:
                            continue
                        seen_sigs.add(sig)
                    collapsed.append([lk, st])
                frames = collapsed
            elif how in ("drive", "event", "hand"):
                orig_len = len(frames)
                collapsed = []
                prev_sig = None
                prev_st = None
                for lk, st in frames:
                    sig = visual_sig(lk)
                    if collapsed and sig is not None and sig == prev_sig and (st == prev_st or orig_len > 2):
                        continue
                    collapsed.append([lk, st])
                    prev_sig = sig
                    prev_st = st
                frames = collapsed
            ne["frames"] = frames
            norm_entries.append(ne)

        if len(doc_row_of.get(sk, ())) >= 2:
            after_vals: dict[str, set] = collections.defaultdict(set)
            for ne in norm_entries:
                if ne.get("how") != "proof":
                    continue
                for lk, st in ne["frames"]:
                    if st == "after OK":
                        sig = visual_sig(lk)
                        if sig is not None:
                            after_vals[sig].add(ne.get("v"))
            blind_sigs = {sig for sig, vals in after_vals.items() if len(vals) >= 3}
            if blind_sigs:
                for ne in norm_entries:
                    if ne.get("how") != "proof":
                        continue
                    if any(st == "option lit" for _, st in ne["frames"]) and any(
                        st == "after OK" and visual_sig(lk) in blind_sigs for lk, st in ne["frames"]
                    ):
                        ne["frames"] = [
                            [lk, st]
                            for lk, st in ne["frames"]
                            if not (st == "after OK" and visual_sig(lk) in blind_sigs)
                        ]
                        ne["blind_row"] = True

        by_v: dict = collections.defaultdict(list)
        v_order: list = []
        for idx, ne in enumerate(norm_entries):
            v = ne.get("v")
            vk = v if isinstance(v, (type(None), int, str, bool)) else json.dumps(v, sort_keys=True)
            if vk not in by_v:
                v_order.append(vk)
            by_v[vk].append((idx, ne))

        kept_all: list[tuple[int, dict]] = []
        for vk in v_order:
            group = by_v[vk]
            proofs = [(i, ne) for i, ne in group if ne.get("how") == "proof"]
            others = [(i, ne) for i, ne in group if ne.get("how") != "proof"]

            # 1. Proofs: dedup per (run, blind_row, visual frames), then across runs by visual signature,
            # keeping at most 2 genuinely distinct visual proofs per (sk, v).
            by_run_sig: dict[tuple, list[tuple[int, dict]]] = collections.defaultdict(list)
            for i, ne in proofs:
                sig = (
                    str(ne.get("run") or ""),
                    bool(ne.get("blind_row")),
                    tuple((st, visual_sig(lk) or sha_of(lk) or lk) for lk, st in ne["frames"]),
                )
                by_run_sig[sig].append((i, ne))
            per_run = [min(items, key=proof_sort_key) for items in by_run_sig.values()]
            by_visual: dict[tuple, list[tuple[int, dict]]] = collections.defaultdict(list)
            for item in per_run:
                _, ne = item
                vsig = (
                    bool(ne.get("blind_row")),
                    tuple((st, visual_sig(lk) or sha_of(lk) or lk) for lk, st in ne["frames"]),
                )
                by_visual[vsig].append(item)
            surv_proofs = [min(items, key=proof_sort_key) for items in by_visual.values()]
            surv_proofs.sort(key=proof_sort_key)
            kept_all.extend(surv_proofs[:2])

            # 2. Non-proofs: dedup visual frame-signature per how, drop 1-frame subsets of multi-frame entries,
            # and sample massive edge sweeps down to representative boundary frames.
            by_how: dict[str, list[tuple[int, dict]]] = collections.defaultdict(list)
            for i, ne in others:
                by_how[str(ne.get("how") or "")].append((i, ne))
            for how, items in by_how.items():
                if how in ("edge", "drive", "event", "hand"):
                    by_sig: dict[tuple[str, ...], list[tuple[int, dict]]] = collections.defaultdict(list)
                    for i, ne in items:
                        by_sig[frame_sig(ne["frames"])].append((i, ne))
                    deduped = [(sig, max(cands, key=nonproof_pick_key)) for sig, cands in by_sig.items()]
                    multi_hashes = {sh for sig, _ in deduped if len(sig) >= 2 for sh in sig}
                    surv = [item for sig, item in deduped if not (len(sig) == 1 and sig[0] in multi_hashes)]
                    if how == "edge" and len(surv) > 12:
                        surv.sort(key=lambda item: item[0])
                        picks = sorted({0, 1, 2, len(surv) - 3, len(surv) - 2, len(surv) - 1}
                                       | {int(round(k * (len(surv) - 1) / 11)) for k in range(12)})
                        surv = [surv[p] for p in picks[:12]]
                    kept_all.extend(surv)
                else:
                    kept_all.extend(items)

        kept_all.sort(key=lambda item: item[0])
        # Cap massive per-record edge-sweep sequences (e.g. hundreds of AF point coordinates) to 16 boundary samples.
        edge_pos = [pos for pos, (_, ne) in enumerate(kept_all) if ne.get("how") == "edge"]
        if len(edge_pos) > 16:
            keep_edges = {edge_pos[int(round(k * (len(edge_pos) - 1) / 15))] for k in range(16)}
            drop_edges = set(edge_pos) - keep_edges
            kept_all = [item for pos, item in enumerate(kept_all) if pos not in drop_edges]
        final_entries = [ne for _, ne in kept_all]

        # Tag frames that share a visual signature with another frame in this record so the UI renders
        # a compact clickable reference chip instead of repeating the same screenshot.
        sig_counts: collections.Counter[str] = collections.Counter()
        for ne in final_entries:
            for lk, _ in ne.get("frames") or ():
                sig = visual_sig(lk)
                if sig is not None:
                    sig_counts[sig] += 1
        shared_ids: dict[str, str] = {}
        for ne in final_entries:
            vgs: list[str | None] = []
            any_shared = False
            for lk, _ in ne.get("frames") or ():
                sig = visual_sig(lk)
                if sig is not None and sig_counts[sig] >= 2:
                    if sig not in shared_ids:
                        shared_ids[sig] = f"v{len(shared_ids) + 1}"
                    vgs.append(shared_ids[sig])
                    any_shared = True
                else:
                    vgs.append(None)
            if any_shared:
                ne["vg"] = vgs
            else:
                ne.pop("vg", None)

        out[sk] = final_entries
    return out


def _build_local_data(doc: dict, values: Path | None, out: Path) -> tuple[dict, list, int]:
    raw = unmapped(doc, values)
    full = dict(doc, settings=doc["settings"] + raw)       # the unmapped records get their frames too
    cam_sec = doc.get("camera") or {}
    ch_heading = ((cam_sec.get("ui") or {}).get("custom_holds") or {}).get("heading") or []
    ev = collect(full["settings"], out.parent, row_title=" > ".join(ch_heading) if ch_heading else None)
    ev = dedup_evidence(ev, out.parent, full)
    recs = records(full, ev)
    cur = current_values(values, {s["key"] for s in doc["settings"] if s.get("text")}) if values else {}
    guides = guide_reads(out.parent)
    told = attach_help(recs, doc, guides)
    raw_of, by_key = {s["key"]: s["raw"] for s in raw}, {s["key"]: s for s in doc["settings"]}
    for r in recs:
        r["cur"] = cur.get(r["k"])
        if r["k"] in raw_of:
            r["raw"] = raw_of[r["k"]]
        if (by_key.get(r["k"]) or {}).get("range"):
            r["rg"], r["u"] = True, by_key[r["k"]].get("unit") or ""          # a number's unit, as the editor writes one (the Main tiles)
    links = sum(len(e["frames"]) for r in recs for e in r["ev"])
    sets = menu(full, recs, out.parent)          # one row set per camera menu where the definition lists them, else one
    blocks = menu_blocks(sets)
    cam_sec = doc.get("camera") or {}
    mem_sets = cam_sec.get("memory_sets") or {}
    data = {"model": doc.get("model"), "camera": definition_key(doc), "made": datetime.date.today().isoformat(),
            "pictures": links,              # 0: the title line says there are none on this computer
            # the download itself, for the file layout view (the page reads it through the block, as camkit/camset.py does)
            "file": {"name": values.name, "b64": base64.b64encode(values.read_bytes()).decode()} if values else None,
            "values": f"{values.parent.parent.name}/{values.name}" if values else "",
            "colors": cam_sec.get("tab_colors") or {},
            # the container block the layout view reads the file through and names its parts by (decision 20)
            "format": cam_sec.get("file"),
            "memory_names": mem_sets.get("names") or {},
            "memory_modes": mem_sets.get("modes") or {},
            "menu": blocks[0]["tabs"] if blocks else sets, "records": {r["k"]: r for r in recs}}
    if ui := viewer_ui(cam_sec):
        data["ui"] = ui
    if text := viewer_text(cam_sec):
        data["text"] = text
    if section_counts := cam_sec.get("section_counts"):
        data["section_counts"] = section_counts
    if short_names := mem_sets.get("short_names"):
        data["memory_short"] = short_names
    if "dial" in mem_sets:
        data["memory_dial"] = mem_sets["dial"]
    if _is_unverified(doc):
        data["draft"] = True
    if blocks:
        data["menus"] = blocks          # the page's switcher over the camera's menus (decision 28)
    # My Menu and the Main page from the definition's camera section, with the frames of the camera's own screens
    data.update(my_menu=my_menu(doc, out.parent), main=main_page(doc, out.parent))
    attach_row_help(data, guides, told)
    data["guides"], data["help_source"] = used_guides(data, guides), dict(told)          # the top bar says where help comes from
    data["damaged"] = sum(DAMAGED.values())          # the top bar says how many damaged log lines were left out
    return data, recs, links


def _write_local_page(a, out: Path, values: Path | None, data: dict, recs: list, links: int) -> None:
    packed = pack(data, out.parent, RUN_ROOT, a.png) if a.pack else None
    page = (Path(__file__).with_name("proof_viewer.html").read_text(encoding="utf-8")
            .replace("<title>Proof Viewer</title>", f"<title>Proof Viewer: {html.escape(data['camera'])}</title>", 1)
            .replace("/*DATA*/null", page_json(data), 1))
    out.write_text(page, encoding="utf-8", newline="\n")
    shown = sum(1 for r in recs if any(e["frames"] for e in r["ev"]))
    rows = [
        (f"{sum(r['proved'] for r in recs):,}", f"{len(recs):,}", "Records proved on the camera"),
        (f"{shown:,}", f"{len(recs):,}", "Records with pictures"),
        (f"{links:,}", "-", "Frame links"),
        *extras_rows(data),
    ]
    print(f"Proof viewer: {data['camera']}")
    print(f"  Source: {paths.shown(RUN_ROOT)}/")
    print("  Values: " + (paths.shown(values) if values else "none (--values FILE.DAT shows a file's values)"))
    print(format_table(("Count", "Total", "Description"), rows))
    if DAMAGED:
        print(f"left out {sum(DAMAGED.values())} damaged log line(s): "
              + ", ".join(f"{n} in {f}" for f, n in sorted(DAMAGED.items())))
    if packed:
        print(packed)
    if a.open and not webbrowser.open(out.as_uri()):
        print("no browser could be opened: open the page below by hand")
    print(out)          # always the last line: kit/setup.py reports it


def main():
    global RUN_ROOT
    ap, a = _parse_args()
    if a.single and not a.public:
        ap.error("--single goes with --public")
    if a.public:
        mixed = [f"--{n}" for n in ("values", "pack", "png", "open", "definition") if getattr(a, n)]
        if mixed:
            ap.error(f"--public reads public files only and shows every definition: {', '.join(mixed)} not with it")
        if not a.out:
            ap.error(f"--public needs --out: a folder (site/viewer), or with --single a file (site/{SINGLE_NAME})")
        why = out_refused(a.out, a.single)
        if why:
            ap.error(why)
        public_main(a.out, a.single)
        return
    if a.png and not a.pack:
        ap.error("--png goes with --pack")
    if a.pack and a.out:
        ap.error("--pack packs the page's own _viewer/ only (it removes old copies under its frames/): leave --out "
                 "at its default")
    doc = definitions.load(Path(SCHEMA or pick_definition(a.definition)))      # whole: the evidence put back
    DAMAGED.clear()
    folder, RUN_ROOT, why = place(doc)
    if not the_runs():          # no page without the camera's own runs (the owner): nothing is written
        print(why, file=sys.stderr)
        sys.exit(NO_RUNS)
    out = Path(a.out).resolve() if a.out else (folder / "_viewer" / "index.html").resolve()
    out.parent.mkdir(parents=True, exist_ok=True)
    values = Path(a.values) if a.values else newest_start()
    data, recs, links = _build_local_data(doc, values, out)
    _write_local_page(a, out, values, data, recs, links)


if __name__ == "__main__":
    main()

"""Spot-check that registering a memory slot copies each live record into the set record of the same id.

    .venv/bin/python kit/tools/set_twins.py --evidenced RUN|''       the groups and the rows to change (no camera)
    .venv/bin/python -u kit/provers/memreg_run.py --list             the plan (no camera)
    .venv/bin/python -u kit/provers/memreg_run.py --allow "Camera Set. Memory" [--limit N] [--rows "Aspect Ratio" ...]

The hypothesis: a memory set record with the same id as a live record is that setting's copy; registering the slot
copies live to set, recalling it copies set to live. Today's two registrations of slot 1 (runs/<model>_fw<fw>/
kit2_small_1109, drive.jsonl) showed 43 set records take the live values (set1:0x0290 and 0x0292 after Shading Comp.
and Chromatic Aberration Comp. were set Off), and every set 1 twin equal to its live record after each. This run
changes a few dozen more live settings, each through its own menu row, and registers the slot again.

The rows are the ones kit/tools/set_twins.py picked (runs/<camera>/kit2_memtwins/set_twins.json: plain list rows, one
setting each, spread over the tabs, nothing that makes sound, light or motion, changes the mode, touches the cards or
what the screen shows), or those --rows names among its candidates. Each row's option is chosen again from this run's
start file: the first of the row's options, in the menu's order, that the live record does not hold. The console and
the run folder (spotcheck.json, proofs.jsonl) name the option each row chose, which on a row of few options can tell
what its record held; both are local (runs/ is never versioned), and no other value a record held is printed
(docs/decisions/0016).

One session, bracketed as every run is (decision 15; runner.prover_session):
  a. Baseline registration: MENU, the MR Camera Set. Memory row by the page scan (--scan), its lit text read, Enter.
     The row is never-open (an action): a camera run opens it only when given --allow "Camera Set. Memory", the owner's
     word (they allowed it remotely: drive.py --allow, kit2_small_1109), and each proof line says so
     ("allowance", runner.allowed_or_exit). The slot screen ("MR Memory", tabs 1 2 3 M1 M2 M3 M4, the lit tab
     a small orange square: kit2_small_1109 00013, 00021, 00154 and 00282_enter.png) must read Memory, and for a Stills
     slot no Movie, S&Q or Time-lapse (a Movie or S&Q screen draws its family as an icon alone: the run's start file
     says the family, family_refused, before any press); it opens on tab 1, and the slot's tab is reached by Right,
     the lit tab measured after each (lit_tab: where the orange square sits in the tab row; tab 1 at x 224-273, each
     next 60 px on; step_to_tab, never Right from 3), so Enter never falls on M1-M4, which register to the card; a lit
     tab that cannot be measured, after one fresh look, or a Right that lit no next tab, fails the registration before
     Enter (never assumed). Only a slot whose tab has been seen lit on its family's screen registers (SEEN_LIT: all
     twelve); --look-tabs records a new body's (Right twice and MENU, no Enter). Then Enter as drive.py's
     vouched "enter!:Memory" sends
     it (press_decision: the kit's reader cannot size the square, so the lit text is unread; the screen's whole text
     must name nothing never-open but the row allowed). The slot screen reads as no known kind, on which no Enter goes
     by its shape (safety.enter_refused): the run's --allow is the consent to answer it (press_decision's
     consent, the camera's answer_once), the confirmation words still judged. The camera says "Registered." (00155_enter.png, no
     confirmation, a filled slot overwritten at once) and goes back to the menu by itself (00156). MENU out,
     download A: the slot now holds the live values.
  b. Each row set through the menu (kit/provers/mode_switch.py set_row: the row by the scan, Right, Down to the
     option, OK), MENU out between rows. A row the camera refuses ("not available as follows" after OK) has its
     notice left with MENU, and with its OK where the camera refuses MENU and OK is its only button
     (camkit.live.leave_notice), and is kept as refused, its notice's text in spotcheck.json only; a row that fails
     (not reached, its option not found) is skipped; three in a row end the changes. Download B.
  c. Register the slot again (as a.), download C.
  d. Judge, per row: the live record changed from A to B (else "the setting did not take"), and the slot's copy in C
     holds the live record's bytes of B (else "no mirror"); notes when the baseline left the copy unlike the live
     record, when the copy moved before the second registration, or when the live record moved during it. Also every
     other record of the slot that changed from A to C (the chosen changes' side effects, each with its group from
     set_twins and whether it now equals its live twin) and every other live record that changed from A to B (with
     whether its copy took it), and the live records the registration itself changed (B to C). Written to the run's
     spotcheck.json, and one proof line per row whose setting took into its proofs.jsonl: {"path": ["Camera Set.
     Memory", <setting>], "kind": "registration mirror", "record": "set:<id>", "live": "global:<id>", "index": <the
     option's code>, "label": <the option>, "base": A, "changed": B, "dat"/"after": C, "changes": the copy's change
     from A to C, "applied": mirrored, ...}. The run folder is marked as one of the camera's proof runs
     (camkit.runs.PROOF_RUN): kit/proof_report.py keeps the lines out of its rows and its registration_mirrors hands
     each mirrored live record to kit/definition_update.py, which marks that setting's memory copy proved
     ("in_sets_proved": the run, the day, the slot) and adds the line's allowance to its note's evidence.
  e. The start file goes back on and the restore is checked (exit EXIT_UNRESTORED when it did not take). Three records
     of the slot no settings file sets (NOT_BY_FILE): the slot's filled mark, its registration family and the exposure
     mode it was registered in (set1:0x023c, 0x11ab, 0x11ad on the a1 II: kit2_small_1109 00159_restored.DAT and
     00289_restored.DAT, the only records left differing after an upload). The restore check says them by key and
     leaves them out (runner.prover_session's expected). The start file must already have the slot filled (the run
     checks it before any press; today's start has it): registering an empty slot would fill it for good, so this run
     never does.

Options: --allow (the owner's word for Camera Set. Memory; a camera run refuses to start without it), --rows
(repeatable, a candidate's path with " > "; default: set_twins' picks), --limit, --list (no camera),
--scan (the page scan of the menu the camera shows; default: the camera's latest Stills page scan, runner.latest_scan),
--slot (SLOTS' names; the rows' spot check registers a Stills slot, --aperture any SEEN_LIT slot), --in (the mode the
camera is in, runner.add_in_argument: a Movie slot's run --in Movie, an S&Q or Time-lapse slot's --in S&Q, a look the
family it looks in), --look-tabs, --survey (the
set_twins.json to read), --run (default kit2_memtwins, beside the survey).
"""
import argparse
import json
import math
import re
import struct
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.path.insert(1, str(Path(__file__).resolve().parent))
sys.path.insert(2, str(Path(__file__).resolve().parents[1] / "tools"))
from camkit import camset, definitions, match, paths, safety  # noqa: E402
from camkit.memory_profile import (SlotScreen, build_not_by_file_draft, build_screen_draft, load_profile,  # noqa: E402
                                   load_seen_lit, save_seen_lit)
from camkit.not_by_file import FILLED_MARK, NOT_BY_FILE, is_filled, slot_records  # noqa: E402
from runner import (EXIT_UNRESTORED, LATEST_SCAN, add_allow_argument, add_in_argument, add_scan_argument,  # noqa: E402
                    allowed_or_exit, in_mode, read_json, scan_dir, write_json)
import set_twins  # noqa: E402

MEMORY_ROW = "Camera Set. Memory"
KIND = "registration mirror"
RUN = set_twins.RUN
# The body's twelve memory slots by the name --slot takes: (the shooting family whose memory screen shows the slot, its
# tab, its file section: the camera file's memory_sets, Stills 1-3, Movie 4-6, S&Q 7-9, Time-lapse 10-12)
SLOTS = {"1": ("Stills", "1", 1), "2": ("Stills", "2", 2), "3": ("Stills", "3", 3),
         "Movie 1": ("Movie", "1", 4), "Movie 2": ("Movie", "2", 5), "Movie 3": ("Movie", "3", 6),
         "S&Q 1": ("S&Q", "1", 7), "S&Q 2": ("S&Q", "2", 8), "S&Q 3": ("S&Q", "3", 9),
         "Time-lapse 1": ("Time-lapse", "1", 10), "Time-lapse 2": ("Time-lapse", "2", 11),
         "Time-lapse 3": ("Time-lapse", "3", 12)}
# The slots whose tab the kit has seen lit on their family's memory screen, lit_tab measuring it on the frames named
# (kit/tests/test_memreg.py reads them): only these are registered; any other waits for --look-tabs to record its tab
# lit on its own screen, never a tab assumed. kit2_frame_reg (Stills) went Right, Right, Right from the row
# twelve times: the screen opened on tab 1, each Right lit the next tab. memreg_tab_looks opened the
# Stills, Movie and S&Q screens on tab 1 lit; drive.py's Right check (nothing lit to read on that screen) kept it there
SEEN_LIT = {
    "1": "kit2_small_1109 00013, 00021, 00154, 00282_enter.png; kit2_frame_reg 00079 to 00264_right.png; "
         "kit2_memreg_tabs_stills 00014_enter.png",
    "2": "kit2_frame_reg 00080 to 00265_right.png (twelve laps)",
    "3": "kit2_frame_reg 00081 to 00266_right.png (twelve laps)",
    "Movie 1": "kit2_memreg_tabs_movie 00005_enter.png; kit2_memreg_tabs3_mv_look 00005_enter.png",
    "S&Q 1": "kit2_memreg_tabs_sq_look 00005_enter.png; kit2_memreg_tabs3_sq_look 00005_enter.png",
    # memreg_tab_looks3 (memreg_run --look-tabs): each family's screen opened on tab 1, Right lit 2, then 3
    "Movie 2": "kit2_memreg_tabs3_mv_look 00006_right.png",
    "Movie 3": "kit2_memreg_tabs3_mv_look 00007_right.png",
    "S&Q 2": "kit2_memreg_tabs3_sq_look 00006_right.png",
    "S&Q 3": "kit2_memreg_tabs3_sq_look 00007_right.png",
    "Time-lapse 1": "kit2_memreg_tabs3_tl_look 00005_enter.png (OSD eyes)",
    "Time-lapse 2": "kit2_memreg_tabs3_tl_look 00006_right.png (OSD eyes)",
    "Time-lapse 3": "kit2_memreg_tabs3_tl_look 00007_right.png (OSD eyes)",
}
def _parse_live_mode(live_mode: dict | None) -> tuple[int, dict[int, str]] | None:
    """Parse `camera_*.json`'s `"live_mode"` block into `(rid, {code: family_name})`."""
    if not isinstance(live_mode, dict):
        return None
    m = re.fullmatch(r"global:0x([0-9a-f]+)", str(live_mode.get("key") or "").strip(), re.I)
    modes = live_mode.get("modes")
    if not m or not isinstance(modes, dict) or not modes:
        return None
    parsed: dict[int, str] = {}
    for k, v in modes.items():
        try:
            parsed[int(k)] = str(v)
        except (TypeError, ValueError):
            continue
    return (int(m.group(1), 16), parsed) if parsed else None


def _parse_families(camera_files=None) -> dict[str, tuple[int, dict[int, str]]]:
    """Load per-model shooting-family record maps from `data/*/camera_*_fw*.json` (`"live_mode"`)."""
    out: dict[str, tuple[int, dict[int, str]]] = {}
    files = camset.CAMERA_FILES if camera_files is None else [Path(p) for p in camera_files]
    for path in files:
        p = Path(path)
        if not p.is_file():
            continue
        cam_doc = json.loads(p.read_text(encoding="utf-8"))
        model = cam_doc.get("model")
        if not model:
            name = p.stem
            if name.startswith("camera_") and "_fw" in name:
                model = name[len("camera_"):name.index("_fw")]
        if not model:
            continue
        parsed = _parse_live_mode(cam_doc.get("live_mode"))
        if parsed is not None:
            out[model] = parsed
    return out


# the record of a settings file that says which shooting family the camera is in, by model, and its codes (the
# definition's "Shooting family (stills / movie / S&Q / time-lapse)", proved): a slot's family is checked by the run's
# start file, since a Movie or S&Q memory screen names its family by an icon alone (loaded from data/*/camera_*_fw*.json)
FAMILY = _parse_families()
# the slot screen's tab row: the orange square of the lit tab (kit2_small_1109 00013, 00021, 00154, 00282_enter.png:
# x 224-273, y within the top 56 rows), the labels 60 px apart (1 2 3 M1 M2 M3 M4); 1 to 3 the body's, M1-M4 the card's
TABS = ("1", "2", "3", "M1", "M2", "M3", "M4")
BODY_TABS = TABS[:3]
TAB_X, TAB_STEP, TAB_STRIP, TAB_WIDTH, TAB_HEIGHT, TAB_SLACK = 248, 60, 80, (40, 60), (28, 60), 15
SLOT_SCREEN = re.compile(r"(?:\bmr\s*|\b)memory\b", re.I)
NOT_STILLS = re.compile(r"movie|s\s*&\s*q|time-?\s?lapse", re.I)
# The records of a slot no settings file sets are camkit.not_by_file's NOT_BY_FILE, by model; the first, its filled
# mark, and the mark's code, are its FILLED_MARK (imported above)


# ---------------------------------------------------------------- the plan (no camera)

def survey_rows(survey: dict, asked=None) -> list:
    """The candidates to change: set_twins' picks, in its order, or the ones `asked` names (paths with " > ") among
    the candidates it found eligible; exits naming a row it does not know or left out."""
    cands = {" > ".join(c["path"]): c for c in survey.get("candidates") or []}
    if not asked:
        return [cands[" > ".join(p)] for p in survey.get("picked") or []]
    out = []
    for name in asked:
        c = cands.get(name)
        if c is None:
            sys.exit(f"memreg_run: --rows {name!r} is not among set_twins' candidates (a twin's plain list row)")
        if c.get("excluded"):
            sys.exit(f"memreg_run: --rows {name!r} was left out by set_twins: {c['excluded']}")
        out.append(c)
    return out


def section_of(slot: str, slots: dict | None = None) -> int:
    """The file section of a slot (SLOTS: the camera file's memory_sets, section 1 Memory 1, 4 Movie Memory 1 ...)."""
    return (slots or SLOTS)[slot][2]


def menu_of(family: str) -> str:
    """The shooting mode whose menu a family's memory screen is on, as --in names it (runner.SCAN_MODES): Time-lapse
    is on the S&Q menu."""
    return "S&Q" if family == "Time-lapse" else family


def run_scan(a):
    """--scan with the mode the run works in (--in, runner.in_mode): the page scan taken by default is that mode's, a
    named one must be of it, and a kept switch to that mode does not refuse the run (runner.refuse_switched:
    memreg_tab_looks2's three looks were refused, memreg_run working in Stills mode alone)."""
    return in_mode(a.scan, a.in_mode)


def slot_unseen(slot: str, *, camera: str | None = None, slots: dict | None = None, seen: dict | None = None) -> str:
    """Why the slot is not registered, its tab never seen lit on its family's memory screen (SEEN_LIT / private evidence), or ""."""
    slot_map = slots or SLOTS
    seen_map = seen if seen is not None else (
        load_seen_lit(camera, fallback_a1ii=SEEN_LIT) if camera is not None else SEEN_LIT
    )
    if slot in seen_map:
        return ""
    family, tab, _ = slot_map[slot]
    return (f"slot {slot!r}'s tab ({tab}) has not been seen lit on the {family} memory screen (SEEN_LIT names the frames "
            f"of each slot that has): memreg_run.py --look-tabs, run in {family}, records it; no Enter goes on a tab the "
            "kit has not measured")


def family_of(cs, model: str, camera_files=None, doc: dict | None = None) -> str | None:
    """The shooting family the settings file `cs` holds the camera in (`live_mode` record), or None where it cannot be
    read."""
    parsed = None
    if isinstance(doc, dict):
        cam_block = doc.get("camera") if isinstance(doc.get("camera"), dict) else doc
        parsed = _parse_live_mode(cam_block.get("live_mode"))
    if parsed is None:
        families = _parse_families(camera_files) if camera_files is not None else FAMILY
        parsed = families.get(model)
    if parsed is None:
        return None
    rid, names = parsed
    rec = cs.get(0, rid)
    return names.get(rec.value()) if rec is not None else None


def family_refused(cs, model: str, slot: str, camera_files=None, doc: dict | None = None,
                   slots: dict | None = None) -> str:
    """Why the slot may not be registered with the camera as the start file `cs` has it, or "": the camera must be in
    the slot's family (a Movie slot on the Movie memory screen), as the file says, before any press."""
    want, got = (slots or SLOTS)[slot][0], family_of(cs, model, camera_files=camera_files, doc=doc)
    if got is None:
        return (f"which shooting family the camera is in cannot be read from the start file ({model}: live_mode names no "
                f"record for it in camera_*.json, or the file lacks it), so slot {slot!r} ({want}) is not registered")
    if got != want:
        return (f"the camera is in {got} (the start file), and slot {slot!r} is on the {want} memory screen: switch to "
                f"{want} first (kit/provers/mode_switch.py --to ... --keep); nothing was pressed")
    return ""


def expected_keys(model: str, section: int) -> frozenset:
    """The keys of the slot's records no settings file sets, which a registration writes: NOT_BY_FILE's three, and in
    an S&Q or Time-lapse section 0x0170 too (camkit.not_by_file.memory_left's SET_EXTRA). memreg_run's own restore
    leaves these out and counts every other record. sq1b, the first S&Q registration since the owner's
    reset, showed set7:0x0170 by key, left by the upload (0 -> 1), as the strict check of then meant it to; kit2_memmirror
    00427-00436 wrote set10:0x0170 at a Time-lapse registration."""
    from camkit.not_by_file import memory_left
    return memory_left(model, (section,))


def expected_keys_for_slots(model: str, sections) -> frozenset:
    """Union of `expected_keys` across all target memory `sections`."""
    from camkit.not_by_file import memory_left
    secs = tuple(sorted({int(s) for s in sections}))
    return memory_left(model, secs) if secs else frozenset()


def resolve_target_slots(slots_arg: str | None, slot_arg: str, in_mode_name: str,
                         start_cs=None, model_name: str | None = None,
                         doc: dict | None = None, *, camera: str | None = None,
                         slots: dict | None = None) -> list[str]:
    """Resolve target slot names for `--slots` (comma-separated or `all`/`filled`) or single `--slot`."""
    slot_map = slots or SLOTS
    if not slots_arg:
        return [slot_arg]
    raw = slots_arg.strip()
    if raw.lower() in ("all", "filled"):
        cam_family = family_of(start_cs, model_name, doc=doc) if (start_cs is not None and model_name) else None
        out: list[str] = []
        for name, (family, _tab, sec) in slot_map.items():
            if menu_of(family) != in_mode_name or slot_unseen(name, camera=camera, slots=slot_map):
                continue
            if cam_family is not None and family != cam_family:
                continue
            if start_cs is not None and model_name and not slot_filled(start_cs, model_name, sec):
                continue
            out.append(name)
        return out
    seen_names: list[str] = []
    for part in raw.split(","):
        s = part.strip()
        if not s:
            continue
        if s not in slot_map:
            raise ValueError(f"unknown slot {s!r} (expected one of {', '.join(slot_map)})")
        if menu_of(slot_map[s][0]) != in_mode_name:
            raise ValueError(f"slot {s!r} is on the {menu_of(slot_map[s][0])} menu, not --in {in_mode_name}")
        why_unseen = slot_unseen(s, camera=camera, slots=slot_map)
        if why_unseen:
            raise ValueError(why_unseen)
        if s not in seen_names:
            seen_names.append(s)
    if not seen_names:
        raise ValueError(f"--slots {slots_arg!r} named no slots")
    return seen_names


def slot_filled(cs, model: str, section: int) -> bool:
    if model not in FILLED_MARK:
        raise KeyError(model)
    return is_filled(cs, section, model=model)


def tab_rect(image, screen_cfg: SlotScreen | None = None) -> tuple[int, int, int, int] | None:
    """(x0, y0, x1, y1) of the slot screen's lit tab square in the top tab strip, or None when there is none."""
    import cv2
    import numpy as np

    from camkit import screen
    from camkit.live import CLOSE
    strip = screen_cfg.tab_strip if screen_cfg is not None else TAB_STRIP
    w_range = screen_cfg.tab_width if screen_cfg is not None else TAB_WIDTH
    h_range = screen_cfg.tab_height if screen_cfg is not None else TAB_HEIGHT
    lit = (screen._orange(image) > 0.5)[:strip, :]
    closed = cv2.morphologyEx(lit.astype(np.uint8), cv2.MORPH_CLOSE, cv2.getStructuringElement(cv2.MORPH_RECT, CLOSE))
    n, _, stats, _ = cv2.connectedComponentsWithStats(closed, connectivity=8)
    best = None
    for i in range(1, n):
        x, y, w, h, area = (int(v) for v in stats[i, :5])
        if w_range[0] <= w <= w_range[1] and h_range[0] <= h <= h_range[1] and (best is None or area > best[0]):
            best = (area, x, y, x + w - 1, y + h - 1)
    return None if best is None else (best[1], best[2], best[3], best[4])


def tab_box(image, screen_cfg: SlotScreen | None = None) -> tuple | None:
    """(x0, x1) of the slot screen's lit tab square (tab_rect), or None when there is none."""
    rect = tab_rect(image, screen_cfg)
    return None if rect is None else (rect[0], rect[2])


def lit_tab(image, screen_cfg: SlotScreen | None = None) -> str | None:
    """The slot screen's lit tab, by where its orange square sits in the tab strip (tab_box): its middle within
    TAB_SLACK of a tab's place; None when there is none, or it is not one tab's."""
    box = tab_box(image, screen_cfg)
    if box is None:
        return None
    tab_x = screen_cfg.tab_x if screen_cfg is not None else TAB_X
    tab_step = screen_cfg.tab_step if screen_cfg is not None else TAB_STEP
    tab_slack = screen_cfg.tab_slack if screen_cfg is not None else TAB_SLACK
    tabs = screen_cfg.tabs if screen_cfg is not None else TABS
    mid = (box[0] + box[1]) / 2
    i = round((mid - tab_x) / tab_step)
    if not 0 <= i < len(tabs) or abs(mid - (tab_x + i * tab_step)) > tab_slack:
        return None
    return tabs[i]


# ---------------------------------------------------------------- the judgement (no camera)

def judge(rows: list, a, b, c, section: int, group_of: dict) -> dict:
    """The verdict from the three downloads (Camsets): A after the baseline registration, B after the rows were set, C
    after the second registration. rows: the step-b results ({"record", "key", "setting", "path", "option", "code",
    "status"}). group_of: {record id: "flagged" | "unflagged" | "set_defined" | "set_only"}. Keys and true/false only:
    no value is kept here (the downloads hold them)."""
    out, chosen = [], set()
    for r in rows:
        rid = int(r["record"], 16)
        chosen.add(rid)
        la, lb, lc = (x.get(0, rid) for x in (a, b, c))
        sa, sb, sc = (x.get(section, rid) for x in (a, b, c))
        live_changed = la.raw != lb.raw
        mirrored = live_changed and sc.raw == lb.raw
        notes = []
        if sa.raw != la.raw:
            notes.append("after the baseline registration the copy is unlike the live record")
        if sb.raw != sa.raw:
            notes.append("the copy moved before the second registration")
        if lc.raw != lb.raw:
            notes.append("the live record moved during the second registration")
        if live_changed and r.get("status") != "set":
            notes.append(f"the live record moved although the row was {r.get('status')}")
        verdict = "mirrored" if mirrored else ("no mirror" if live_changed else "the setting did not take")
        out.append({"record": f"set:{set_twins.hexid(rid)}", "live": r["key"], "setting": r["setting"],
                    "path": r["path"], "option": r.get("option"), "code": r.get("code"), "status": r.get("status"),
                    "live_changed": live_changed, "mirrored": mirrored, "verdict": verdict, "notes": notes,
                    **{k: r[k] for k in ("why", "notices") if r.get(k)}})

    def twin_equal(cs, rid):
        live, copy = cs.get(0, rid), cs.get(section, rid)
        return None if live is None or copy is None else live.raw == copy.raw
    others = [{"key": ch.key, "group": group_of.get(ch.id, "?"), "equals_live_after": twin_equal(c, ch.id)}
              for ch in camset.diff(a, c, sections={section}) if ch.id not in chosen]
    live_side = []
    for ch in camset.diff(a, b, sections={0}):
        if ch.id in chosen:
            continue
        copy = c.get(section, ch.id)
        live_side.append({"key": ch.key, "twin": copy is not None,
                          "mirrored": None if copy is None else copy.raw == b.get(0, ch.id).raw})
    by_registration = [ch.key for ch in camset.diff(b, c, sections={0})]
    elsewhere = [ch.key for ch in camset.diff(a, c) if ch.section not in (0, section)]
    took = [x for x in out if x["live_changed"]]
    counts = {"rows": len(out), "set": sum(x["status"] == "set" for x in out), "took": len(took),
              "mirrored": sum(x["mirrored"] for x in out), "no_mirror": sum(not x["mirrored"] for x in took),
              "did_not_take": len(out) - len(took), "other_slot_records": len(others),
              "other_slot_unflagged": sum(o["group"] == "unflagged" for o in others),
              "live_side_effects": len(live_side), "other_sets_changed": len(elsewhere)}
    return {"rows": out, "other_slot_records": others, "live_side_effects": live_side,
            "live_changed_by_registration": by_registration, "other_sets_changed": elsewhere, "counts": counts}


def proof_lines(verdict: dict, section: int, slot: str, downloads: dict, frames: dict, a, c) -> list:
    """One proof line per row whose setting took (the kit's proof shape; kind "registration mirror"): the copy's change
    from A to C, applied when it mirrored the live record."""
    lines = []
    for x in verdict["rows"]:
        if not x["live_changed"]:
            continue
        rid = int(x["record"].split("0x")[1], 16)
        key = f"set{section}:{set_twins.hexid(rid)}"
        ch = [{"key": key, "before": a.get(section, rid).value(), "after": c.get(section, rid).value()}] \
            if a.get(section, rid).raw != c.get(section, rid).raw else []
        why = None if x["mirrored"] else "the copy does not hold the live record's new bytes after the registration"
        lines.append({"path": [MEMORY_ROW, x["setting"]], "menu": MEMORY_ROW, "kind": KIND, "record": x["record"],
                      "live": x["live"], "key": key, "row": x["path"], "index": x.get("code"), "label": x["option"],
                      "via": f"{' > '.join(x['path'])} = {x['option']} chosen in the menu, then slot {slot} registered "
                             f"({MEMORY_ROW}, Enter on the slot)",
                      "slot": slot, "base": downloads["A"], "changed": downloads["B"], "dat": downloads["C"],
                      "after": downloads["C"], "changes": ch, "applied": x["mirrored"],
                      **({"not_applied": why} if why else {}), "notes": x["notes"] + [n for f in frames.values() for n in f.get("notes", [])],
                      "frames": frames})
    return lines


# ---------------------------------------------------------------- --aperture: each F-number registered into the slot

APERTURE_SET = 0x0180               # a memory set's exposure record: the F-number (F x 100) at byte APERTURE_AT
APERTURE_COPIES = 0x018c            # the live record that keeps every set's exposure too, a set's block SET_BLOCK long
APERTURE_AT, SET_BLOCK = 288, 320


def detect_aperture_offset(camera_or_doc: dict | None) -> int:
    """Resolve byte offset of Aperture (F-number) inside the exposure mirror block, defaulting to 288."""
    if isinstance(camera_or_doc, dict):
        cam_block = camera_or_doc.get("camera") if isinstance(camera_or_doc.get("camera"), dict) else camera_or_doc
        exp = cam_block.get("exposure") if isinstance(cam_block, dict) else None
        if isinstance(exp, dict) and isinstance(exp.get("aperture_offset"), int):
            return int(exp["aperture_offset"])
        for s in camera_or_doc.get("settings") or ():
            key = str(s.get("key") or "")
            name = str(s.get("name") or "").lower()
            if key.startswith("set:") and "@" in key and ("aperture" in name or "f-number" in name) and "raw" not in name:
                try:
                    return int(key.rsplit("@", 1)[1])
                except ValueError:
                    pass
    return APERTURE_AT


EXPOSURE_OFFSETS = (260, 262, 272, 274, 288, 290, 292)
SHUTTER_OFFSETS = (262, 274, 290, 292)
APERTURE_RAW_OFFSETS = (260, 272)
EXPOSURE_FIELDS = {
    260: ("Aperture, raw stop value", "aperture"),
    262: ("Shutter, raw stop value", "shutter"),
    272: ("Aperture, raw stop value (copy)", "aperture"),
    274: ("Shutter, raw stop value (copy)", "shutter"),
    288: ("Aperture (F-number)", "aperture"),
    290: ("Shutter speed: numerator", "shutter"),
    292: ("Shutter speed: denominator (1/x)", "shutter"),
}
SECONDARY_SLOT_TARGETS = 2


def detect_exposure_mirror(camera_or_doc: dict | None) -> tuple[int, int, int]:
    """Return `(live_record, set_record, element_bytes)` from camera/definition `mirrors`, else default `(0x018c, 0x0180, 320)`."""
    if isinstance(camera_or_doc, dict):
        cam_block = camera_or_doc.get("camera") if isinstance(camera_or_doc.get("camera"), dict) else camera_or_doc
        for entry in cam_block.get("mirrors") or ():
            if isinstance(entry, dict) and {"live_record", "set_record", "element_bytes"} <= entry.keys():
                return int(entry["live_record"]), int(entry["set_record"]), int(entry["element_bytes"])
    return APERTURE_COPIES, APERTURE_SET, SET_BLOCK


def read_u16_fields(raw: bytes, offsets=EXPOSURE_OFFSETS) -> dict[int, int]:
    """Read little-endian u16 exposure block fields at `offsets`."""
    return {o: struct.unpack_from("<H", raw, o)[0] for o in offsets if o + 2 <= len(raw)}


def exposure_field_keys(section: int, offset: int, camera_or_doc: dict | None = None) -> tuple[str, str, str]:
    """Return `(set_def_key, set_file_key, live_key)` for `offset` in memory exposure block of `section`."""
    live_rec, set_rec, block_bytes = detect_exposure_mirror(camera_or_doc)
    set_hex = set_twins.hexid(set_rec)
    live_hex = set_twins.hexid(live_rec)
    return (
        f"set:{set_hex}@{offset}",
        f"set{section}:{set_hex}@{offset}",
        f"global:{live_hex}@{offset + block_bytes * (section - 1)}",
    )


def aperture_keys(section: int, camera_or_doc: dict | None = None) -> tuple:
    """The definition's keys of the F-number a registration of `section` writes (resolved via mirrors when provided)."""
    ap_at = detect_aperture_offset(camera_or_doc)
    set_def_key, _, live_key = exposure_field_keys(section, ap_at, camera_or_doc)
    return (set_def_key, live_key)


def slot_apertures(cs, section: int, camera_or_doc: dict | None = None) -> dict:
    """{key: the F-number (F x 100) it holds, or None where it cannot be read} for aperture_keys(section) in `cs`."""
    live_rec, set_rec, _block_bytes = detect_exposure_mirror(camera_or_doc)
    out = {}
    for key, (sec, rid) in zip(aperture_keys(section, camera_or_doc), ((section, set_rec), (0, live_rec)), strict=True):
        at = int(key.rsplit("@", 1)[1])
        rec = cs.get(sec, rid)
        raw = rec.raw[at:at + 2] if rec is not None else b""
        out[key] = int.from_bytes(raw, "little") if len(raw) == 2 else None
    return out


FILL_EMPTY_WORD = ("the owner's word of 2026-11-20 for the aperture run: \"go ahead with the run, obviously the lens "
                   "could limit the aperture\", told that a registration fills an empty slot for good")
# What the start file's upload does not put back in a slot the run filled (NOT_BY_FILE's three records), in words.
NOT_PUT_BACK = ("the start file's upload puts its values back, but not its filled mark (it stays registered), its "
                "registration family, nor its exposure mode, which will read M, the mode the run registers in")


def slot_refused(cs, model: str, section: int, slot: str, fill_empty: bool) -> str:
    """Why the slot of `section` may not be registered from the start file `cs`, or "": an empty slot is refused (a
    registration fills it for good: the filled mark is one of the records no settings file sets), unless `fill_empty`
    (--fill-empty-slot, FILL_EMPTY_WORD): the slot then stays registered after the run (NOT_PUT_BACK)."""
    if fill_empty:
        return ""
    if model not in FILLED_MARK:
        return (f"which record marks slot {slot} filled is not known for {model} (not_by_file.filled_mark): "
                "run --discover-not-by-file or add it to camera_*.json first")
    if slot_filled(cs, model, section):
        return ""
    return (f"slot {slot} is empty in the start file: registering it would fill it for good (no settings file empties "
            "it); this run registers a filled slot only, unless --fill-empty-slot gives the owner's word")


def not_offered(lens: list, asked) -> list:
    """The F-numbers --values names that the lens does not offer (the camera's list): said, never set."""
    return sorted(v for v in (asked or ()) if v not in set(lens))


def aperture_order(values: list, held, only=None) -> list:
    """The F-numbers to register, each once: the lens's list as the camera gives it (`values`, F x 100), or those of
    `only` among it, the one the camera holds (`held`) last, so the live aperture ends where it began."""
    vals = [v for v in dict.fromkeys(values) if only is None or v in only]
    return [v for v in vals if v != held] + ([held] if held in vals else [])


def f_label(v: int) -> str:
    return f"F{v / 100:g}"


BEYOND_WORD = ("the owner's word of 2026-11-20: \"if you can get the camera to do f-numbers out the range go for it, you "
               "may need to infer as I may not have lens that cover the whole range\"")


def beyond_lens(table: list, lens: list) -> list:
    """The definition table's F-numbers (F x 100) the lens does not offer, its "—" (0) aside: --beyond-lens tries each
    once (BEYOND_WORD)."""
    return sorted(v for v in dict.fromkeys(table) if v and v not in set(lens))


# camlink's answer to a set while the camera does not take FNumber (for about 2 to 4 s after every settings
# download FNumber reads display only with none listed): waited out and tried again, never a refusal of the value
NOT_WRITABLE = re.compile(r"not writable", re.I)
SET_TRIES = 3


def set_fnumber(link, v: int, ready=None, tries: int = SET_TRIES):
    """FNumber set to `v` through the SDK and read back, the read-back returned: before each try the run's way back to
    the shooting screen (`ready()`, MENU out the kit's usual way, the screen read) and fnumber_settable (read until the
    camera takes FNumber, else its Failed with what the camera reported). A "not writable now" is waited out and tried
    again, up to `tries` times; any other refusal (the camera kept another value) is raised as the camera's."""
    for n in range(max(1, tries)):
        if ready is not None:
            ready()
        fnumber_settable(link)
        try:
            link.set("FNumber", v)
            return (link.get("FNumber") or {}).get("current")
        except Exception as e:
            if not NOT_WRITABLE.search(str(e)) or n + 1 >= tries:
                raise


def _raw_apex_aperture_lines(cs, v: int, slot: str, section: int, frames: dict,
                             before: str | None, dat: str, doc: dict | None) -> list[dict]:
    """Emit canonical `registration mirror` lines for raw APEX aperture offsets (260, 272) when populated."""
    live_rec, set_rec, block_bytes = detect_exposure_mirror(doc)
    rec_set = cs.get(section, set_rec)
    rec_live = cs.get(0, live_rec)
    start_off = (section - 1) * block_bytes
    if rec_set is None or rec_live is None or len(rec_live.raw) < start_off + block_bytes:
        return []
    mirror_ok = rec_live.raw[start_off:start_off + block_bytes] == rec_set.raw[:block_bytes]
    set_fields = read_u16_fields(rec_set.raw, APERTURE_RAW_OFFSETS)
    live_fields = read_u16_fields(rec_live.raw[start_off:start_off + block_bytes], APERTURE_RAW_OFFSETS)
    out: list[dict] = []
    for off in APERTURE_RAW_OFFSETS:
        sval, lval = set_fields.get(off), live_fields.get(off)
        if not sval or not lval:
            continue
        set_def_key, set_file_key, live_key = exposure_field_keys(section, off, doc)
        ok = bool(mirror_ok and sval == lval)
        via = f"FNumber {v} set through the SDK and read back, then slot {slot} registered ({MEMORY_ROW}, Enter on the slot)"
        for rec_def, rec_file, held_val in ((set_def_key, set_file_key, sval), (live_key, live_key, lval)):
            out.append({
                "path": [MEMORY_ROW, EXPOSURE_FIELDS[off][0]],
                "menu": MEMORY_ROW,
                "kind": KIND,
                "record": rec_def,
                "key": rec_file,
                "index": held_val,
                "label": f_label(v),
                "slot": slot,
                "sdk_value": v,
                "mirror_ok": mirror_ok,
                "via": via,
                "base": before,
                "dat": dat,
                "after": dat,
                "applied": ok,
                **({} if ok else {"not_applied": f"mirror_ok={mirror_ok}, field @{off}={held_val}"}),
                "frames": frames,
            })
    return out


def register_apertures(link, values: list, slot: str, section: int, register, download, stopped, say,
                       word: str = "not offered", ready=None, doc: dict | None = None,
                       include_raw_apex: bool = False, initial_base: str | None = None) -> tuple:
    """Each F-number of `values` set through the SDK (set_fnumber: on the shooting screen, once the camera takes
    FNumber; link.set("FNumber"), an exposure property camkit.safety.SET_PROPERTIES allows), read back, then the slot
    registered (`register()`) and a download made (`download(tag)`): the slot's two records (aperture_keys) must hold
    it. Between registrations only, `stopped()` (the run's STOP file) ends the loop: no registration is ever left
    half-way by it. A set the camera refuses (it kept another value), or reads back otherwise, registers nothing and is
    said; FNumber that the camera never takes again (fnumber_settable's Failed, or "not writable now" through every try)
    stops the registrations, never a value counted refused for it. Returns (the proof lines, one per record a
    registration wrote, applied where the record holds the value; the values not set; whether a stop ended it)."""
    from prove_run import Failed
    lines, not_set, before = [], [], initial_base
    ap_at = detect_aperture_offset(doc)
    set_def_key, set_file_key, live_key = exposure_field_keys(section, ap_at, doc)
    for v in values:
        if stopped():
            say(f"stopped before F-number {f_label(v)}: the registrations so far are kept, the restore puts the slot back")
            return lines, not_set, True
        try:
            back = set_fnumber(link, v, ready)
        except Failed:
            raise
        except Exception as e:              # the camera refused the set: never forced by another route
            if NOT_WRITABLE.search(str(e)):
                raise Failed(f"F-number {f_label(v)}: the camera kept FNumber not writable through {SET_TRIES} waits "
                             f"({e}); the registrations so far are kept, the restore puts the slot back") from None
            not_set.append({"value": v, "why": f"{word}: {type(e).__name__}: {e}"})
            say(f"   {f_label(v)}: {word} (the camera refused it: {e}); nothing registered, nothing forced")
            continue
        if back != v:                       # a clamp, or another value kept: what it answered is kept
            not_set.append({"value": v, "why": f"{word}: read back {back}"})
            say(f"   {f_label(v)}: {word} (the camera reads back {back}); nothing registered, nothing forced")
            continue
        frames = register()
        dat, cs = download(f"aperture-s{section}-{v}")
        got = slot_apertures(cs, section, doc)
        for key, held in got.items():
            ok = held == v
            file_key = live_key if key == live_key else set_file_key
            lines.append({"path": [MEMORY_ROW, "Aperture"], "menu": MEMORY_ROW, "kind": KIND, "record": key,
                          "key": file_key, "index": v, "label": f_label(v), "slot": slot,
                          "via": f"FNumber {v} set through the SDK and read back, then slot {slot} registered "
                                 f"({MEMORY_ROW}, Enter on the slot)",
                          "base": before, "dat": dat, "after": dat, "applied": ok,
                          **({} if ok else {"not_applied": f"the record holds {held}, not {v}"}), "frames": frames})
        if include_raw_apex:
            lines.extend(_raw_apex_aperture_lines(cs, v, slot, section, frames, before, dat, doc))
        say(f"   {f_label(v)}: registered; " + ", ".join(f"{k} {'holds it' if got[k] == v else f'holds {got[k]}'}"
                                                         for k in got))
        before = dat
    return lines, not_set, False


def put_back_aperture(link, held, say, ready=None) -> bool:
    """The live aperture the run began with set back and read back (live state no settings file holds: decision 15), as
    each set goes (set_fnumber: on the shooting screen, once the camera takes FNumber, a "not writable now" waited out).
    False where it still is not back: prove_apertures then ends with EXIT_UNRESTORED (status_of), so the chain and the
    queue stop there, the one command that puts it back said."""
    how = (f"the queue stops here (exit {EXIT_UNRESTORED}): put it back with kit/tools/sdk_set.py FNumber={held} "
           "before anything else runs")
    try:
        back = set_fnumber(link, held, ready)
    except Exception as e:
        say(f"the live aperture was not put back to {f_label(held)} ({e}): {how}")
        return False
    if back != held:
        say(f"the live aperture reads {back} after it was put back to {held}: {how}")
        return False
    say(f"the live aperture is back on {f_label(held)} (read back)")
    return True


def status_of(back: bool, applied: int, lines: int, stopped: bool, beyond: bool, not_set: int) -> int:
    """The aperture run's exit status: EXIT_UNRESTORED where the live aperture is not back (put_back_aperture), which
    stops a chain and the queue; else 0 where every registration applied and no STOP ended it (and, in the lens's range,
    every F-number was registered: beyond the lens a refusal is a result), 1 otherwise."""
    if not back:
        return EXIT_UNRESTORED
    return 0 if applied == lines and not stopped and (beyond or (lines and not not_set)) else 1


# the SDK's property enable flag in words (CrPropertyEnableFlag); FNUMBER_TRIES reads FNUMBER_PAUSE s apart before a run
# gives up on FNumber (a camera still settling after a restart)
ENABLE_WORDS = {-1: "not supported", 0: "disabled", 1: "settable", 2: "display only", 3: "set only"}
FNUMBER_TRIES, FNUMBER_PAUSE = 10, 2.0


def fnumber_settable(link, tries: int = FNUMBER_TRIES, pause: float = FNUMBER_PAUSE) -> dict:
    """The SDK's FNumber once the camera takes it (writable, its F-numbers listed), read up to `tries` times `pause` s
    apart; else Failed, saying what the camera reported: the flag in words, how many F-numbers it listed, and the SDK's
    ExposureProgramMode (1 is Stills M, where every read of the kit's took FNumber), never the F-number
    it held. in Stills M by the start file and the HDMI frame, both slot-1 chains read it display only with
    none listed; a lens whose aperture ring is off A, or no lens the camera can set, reads so, which only the owner can
    tell."""
    from prove_run import Failed
    got = {}
    for n in range(max(1, tries)):
        got = link.get("FNumber") or {}
        if got.get("writable") and got.get("values"):
            return got
        if n + 1 < tries:
            time.sleep(pause)
    mode = (link.get("ExposureProgramMode") or {}).get("current")
    flag = got.get("enable")
    raise Failed(f"the camera does not take FNumber now: read {max(1, tries)} times, it reports it "
                 f"{ENABLE_WORDS.get(flag, f'with enable flag {flag}')} with {len(got.get('values') or [])} F-numbers "
                 f"listed, and ExposureProgramMode reads {mode} (Stills M reads 1, where the camera took FNumber on "
                 "every earlier read). In A or M, a lens whose aperture ring is off A, or no lens the camera can set, "
                 "reads so: ask the owner to look at the lens; in P, S or Auto the camera sets FNumber itself")


def _secondary_targets(todo: list, held=None) -> list:
    """Pick up to `SECONDARY_SLOT_TARGETS` diverse values for secondary slots, keeping `held` last if present."""
    if len(todo) <= SECONDARY_SLOT_TARGETS:
        return list(todo)
    last = held if (held is not None and held in todo and held != todo[0]) else todo[-1]
    return [todo[0], last]


def _validate_target_slots(start_cs, model_name: str, in_mode_name: str, target_slots: list[str],
                           fill_empty: bool, doc: dict | None, *, slots: dict | None = None) -> None:
    """Refuse empty/mismatched slots before any registration press."""
    from prove_run import Failed
    slot_map = slots or SLOTS
    if not target_slots:
        raise Failed(f"no filled {in_mode_name} memory slots in the start file (never fills empty slots)")
    for sl in target_slots:
        sec = section_of(sl, slot_map)
        why = (
            family_refused(start_cs, model_name, sl, doc=doc, slots=slot_map)
            or slot_refused(start_cs, model_name, sec, sl, fill_empty)
        )
        if why:
            raise Failed(why)


def _write_exposure_mirror_summary(run_dir: Path, kind: str, lines: list[dict], stopped: bool) -> None:
    """Persist compact per-slot mirror parity summary (never storing raw owner baseline values)."""
    by_slot: dict[str, dict] = {}
    for ln in lines:
        sl = str(ln.get("slot") or "")
        entry = by_slot.setdefault(sl, {"records": set(), "lines": 0, "applied": 0, "mirror_ok": True})
        if ln.get("record"):
            entry["records"].add(ln["record"])
        entry["lines"] += 1
        entry["applied"] += int(bool(ln.get("applied")))
        if "mirror_ok" in ln:
            entry["mirror_ok"] = bool(entry["mirror_ok"] and ln["mirror_ok"])
    payload = {
        "t": time.strftime("%Y-%m-%d %H:%M:%S"),
        "mode": kind,
        "stopped": stopped,
        "slots": {
            sl: {
                "records": sorted(data["records"]),
                "lines": data["lines"],
                "applied": data["applied"],
                "mirror_ok": data["mirror_ok"] and data["applied"] == data["lines"],
            }
            for sl, data in by_slot.items()
        },
    }
    write_json(run_dir / "exposure_mirror.json", payload, indent=1)


def _sweep_aperture_slots(a, doc: dict, cam, link, hdmi, cycle, model, start_cs, start_dat_name: str,
                          target_slots: list[str], say, run_dir: Path, *,
                          profile=None, touched_slots: list[str] | None = None,
                          latest_cs_by_slot: dict[str, object] | None = None) -> tuple[bool, list[dict], list[dict], bool]:
    """Run FNumber sweep across `target_slots`, putting live FNumber back before returning."""
    slot_map = profile.slots if profile is not None else SLOTS
    got = fnumber_settable(link)
    held, lens = got.get("current"), list(got.get("values") or [])
    only = {int(x) for x in a.values.split(",")} if getattr(a, "values", None) else None
    beyond = bool(getattr(a, "beyond_lens", False))
    if beyond:
        sec0 = section_of(target_slots[0], slot_map)
        table = [v for v, _ in next((s.get("values") or [] for s in doc.get("settings") or []
                                     if s.get("key") == aperture_keys(sec0, doc)[0]), [])]
        todo = beyond_lens(table, lens)
        say(f"--beyond-lens ({BEYOND_WORD}): {len(todo)} F-numbers of the table the lens does not offer, each tried "
            "once through the same SDK set; one refused or read back otherwise is recorded, never forced")
    else:
        todo = aperture_order(lens, held, only)
        missing = not_offered(lens, only)
        if missing:
            say(f"not offered by the attached lens, never set: {', '.join(f_label(v) for v in missing)}")
    if getattr(a, "limit", 0):
        todo = todo[:a.limit] + ([held] if held in todo[a.limit:] else [])
    say(f"the lens offers {len(lens)} F-numbers ({f_label(min(lens)) if lens else '-'} to "
        f"{f_label(max(lens)) if lens else '-'}); {len(todo)} to register over slot(s) {target_slots}"
        + ("" if beyond else f", {f_label(held)} (held) last"))

    def dl(tag):
        p = download(cam, link, hdmi, tag)
        return p.name, camset.read(p)

    def ready():
        from prove_run import to_shooting
        from runner import close_screen
        close_screen(cam, link)
        to_shooting(link, hdmi, "the SDK's FNumber set")

    all_lines: list[dict] = []
    all_not_set: list[dict] = []
    stopped = False
    word = "refused" if beyond else "not offered"
    try:
        prev_base = start_dat_name
        for idx, slot_name in enumerate(target_slots):
            section = section_of(slot_name, slot_map)
            slot_todo = todo if idx == 0 else _secondary_targets(todo, held=held)
            if idx > 0:
                say(f"verifying aperture mirror on secondary filled slot {slot_name} (set{section}): "
                    f"{[f_label(v) for v in slot_todo]}")

            def register(sl=slot_name):
                if touched_slots is not None and sl not in touched_slots:
                    touched_slots.append(sl)
                return _call_register(cam, cycle, model, sl, say, a.allow, profile=profile)

            def slot_dl(tag, sl=slot_name):
                name, cs = dl(tag)
                if latest_cs_by_slot is not None:
                    latest_cs_by_slot[sl] = cs
                return name, cs

            sl_lines, sl_not_set, sl_stopped = register_apertures(
                link, slot_todo, slot_name, section, register, slot_dl,
                lambda: (run_dir / "STOP").exists(), say,
                word=word, doc=doc, ready=ready, include_raw_apex=True, initial_base=prev_base,
            )
            all_lines.extend(sl_lines)
            all_not_set.extend(sl_not_set)
            if sl_lines:
                prev_base = sl_lines[-1]["dat"]
            if sl_stopped:
                stopped = True
                break
        if beyond and all_not_set:
            write_json(run_dir / "beyond_lens.json", {"t": time.strftime("%Y-%m-%d %H:%M:%S"), "slots": target_slots,
                                                      "lens": lens, "refused": all_not_set}, indent=1)
    finally:
        back = put_back_aperture(link, held, say, ready)
    return back, all_lines, all_not_set, stopped


def prove_apertures(a, doc: dict, allowance: str, profile=None) -> int:
    """--aperture: one session (decision 15). Registers filled slots (or an empty slot with --fill-empty-slot)
    for every F-number the lens offers, recording @288 and raw APEX @260/@272 registration mirror lines."""
    from camkit.frames import eyes_from_config
    from camkit.runs import Run, mark_proof_run
    from runner import load_scan, proofs_file, prover_session
    profile = profile or load_profile(doc)
    model_name = profile.model or doc.get("model") or definitions.key(doc).split("_fw")[0]
    slots_arg = getattr(a, "slots", None)
    dynamic_all = bool(slots_arg and slots_arg.strip().lower() in ("all", "filled"))
    expected_sections: set[int] = set()
    if not dynamic_all:
        pre_slots = resolve_target_slots(slots_arg, a.slot, a.in_mode, camera=profile.camera, slots=profile.slots)
        expected_sections.update(section_of(sl, profile.slots) for sl in pre_slots)
    expected_arg = (
        (lambda _after: expected_keys_for_slots(model_name, expected_sections))
        if dynamic_all else expected_keys_for_slots(model_name, expected_sections)
    )
    cycle, model = load_scan(run_scan(a))
    run = Run(a.run)
    hdmi = eyes_from_config(run)
    say = lambda m: print(m, flush=True)     # noqa: E731
    status, put_back, mode_back = 1, {"back": True}, {"back": True}
    target_slots: list[str] = []
    start_cs = None
    with proofs_file(run, None, {"allowance": allowance} if allowance else None) as out, \
            prover_session(run, hdmi, may_open=set(a.allow), show=0, expected=expected_arg,
                           end_why="the settings download after the registrations") as s:
        cam, link = s.cam, s.link
        start_cs = camset.read(s.start)
        target_slots = resolve_target_slots(slots_arg, a.slot, a.in_mode, start_cs=start_cs,
                                            model_name=model_name, doc=doc, camera=profile.camera, slots=profile.slots)
        _validate_target_slots(start_cs, model_name, a.in_mode, target_slots, a.fill_empty_slot, doc,
                               slots=profile.slots)
        expected_sections.update(section_of(sl, profile.slots) for sl in target_slots)
        for sl in target_slots:
            sec = section_of(sl, profile.slots)
            if not slot_filled(start_cs, model_name, sec):
                say(f"slot {sl} is empty in the start file and is filled by this run for good ({FILL_EMPTY_WORD}): "
                    f"{NOT_PUT_BACK}")
        touched: list[str] = []
        latest_cs: dict[str, object] = {}
        try:
            back, lines, not_set, stopped = _sweep_aperture_slots(
                a, doc, cam, link, hdmi, cycle, model, start_cs, s.start.name, target_slots, say, run.dir,
                profile=profile, touched_slots=touched, latest_cs_by_slot=latest_cs,
            )
            put_back["back"] = back
            for line in lines:
                out.write(json.dumps(line) + "\n")
            out.flush()
            if lines:
                _write_exposure_mirror_summary(run.dir, "aperture", lines, stopped)
                mark_proof_run(run.dir, "kit/provers/memreg_run.py")
            applied = sum(1 for x in lines if x["applied"])
            say(f"{len(lines)} proof lines, {applied} applied; {len(not_set)} F-numbers not set"
                + ("; stopped by the STOP file between registrations" if stopped else ""))
            status = status_of(back, applied, len(lines), stopped, a.beyond_lens, len(not_set))
        finally:
            if touched:
                mode_back["back"] = restore_slot_modes(
                    cam, link, cycle, model, start_cs, doc, touched, a.allow, say,
                    profile=profile, latest_cs_by_slot=latest_cs, in_mode_name=a.in_mode or "Stills",
                )
    if start_cs is not None and not _verify_restored_slot_modes(
        getattr(s, "ending", None), start_cs, model_name, target_slots, profile.slots, say,
    ):
        mode_back["back"] = False
    return status if (put_back["back"] and mode_back["back"]) else EXIT_UNRESTORED


# ---------------------------------------------------------------- --shutter: electronic ShutterSpeed into filled slot


def decode_shutter(v: int) -> str:
    """Decode an SDK ShutterSpeed word `(num << 16) | den` to human text."""
    num, den = int(v) >> 16, int(v) & 0xFFFF
    if den == 1:
        return f'{num}"'
    if den == 10 and num >= 10:
        return f'{num / 10:.1f}"'
    if num == 1:
        return f"1/{den}"
    return f"{num}/{den}"


def pick_shutter_targets(values: list[int], orig: int) -> list[int]:
    """Pick up to 4 diverse ShutterSpeed values (including >1s if offered, plus fast fractions), excluding `orig`."""
    by_pair = {(int(v) >> 16, int(v) & 0xFFFF): int(v) for v in values}
    chosen: list[int] = []
    long_cands = [int(v) for v in values if (int(v) >> 16) > 1 and (int(v) & 0xFFFF) in (1, 10) and int(v) != orig]
    if long_cands:
        pref = next((by_pair[p] for p in ((2, 1), (20, 10), (4, 1), (13, 10)) if p in by_pair),
                    long_cands[len(long_cands) // 2])
        chosen.append(pref)
    for pair in ((1, 125), (1, 500), (1, 2000), (1, 250), (1, 1000)):
        v = by_pair.get(pair)
        if v is not None and v not in chosen and v != orig:
            chosen.append(v)
        if len(chosen) >= 4:
            break
    if len(chosen) < 3:
        for raw_v in values:
            v = int(raw_v)
            if v not in chosen and v != orig and (v & 0xFFFF) > 0:
                chosen.append(v)
            if len(chosen) >= 3:
                break
    return chosen


def shutter_settable(link, tries: int = FNUMBER_TRIES, pause: float = FNUMBER_PAUSE) -> dict:
    """Wait until SDK `ShutterSpeed` is writable and lists offered speeds (never touches `FNumber`)."""
    from prove_run import Failed
    got = {}
    for n in range(max(1, tries)):
        got = link.get("ShutterSpeed") or {}
        if got.get("writable") and got.get("values"):
            return got
        if n + 1 < tries:
            time.sleep(pause)
    mode = (link.get("ExposureProgramMode") or {}).get("current")
    flag = got.get("enable")
    raise Failed(f"the camera does not take ShutterSpeed now: read {max(1, tries)} times, it reports it "
                 f"{ENABLE_WORDS.get(flag, f'with enable flag {flag}')} with {len(got.get('values') or [])} speeds "
                 f"listed, and ExposureProgramMode reads {mode} (Stills M/S takes ShutterSpeed)")


def set_shutter(link, v: int, ready=None, tries: int = SET_TRIES):
    """Set `ShutterSpeed` electronically via SDK and verify read-back (retries transient not-writable)."""
    for n in range(max(1, tries)):
        if ready is not None:
            ready()
        shutter_settable(link)
        try:
            link.set("ShutterSpeed", v)
            return (link.get("ShutterSpeed") or {}).get("current")
        except Exception as e:
            if not NOT_WRITABLE.search(str(e)) or n + 1 >= tries:
                raise


def put_back_shutter(link, held: int, say, ready=None) -> bool:
    """Restore live `ShutterSpeed` to `held` and confirm read-back (returns False on mismatch -> EXIT_UNRESTORED)."""
    how = (f"the queue stops here (exit {EXIT_UNRESTORED}): put it back with kit/tools/sdk_set.py ShutterSpeed={held} "
           "before anything else runs")
    try:
        back = set_shutter(link, held, ready)
    except Exception as e:
        say(f"the live shutter speed was not put back to {decode_shutter(held)} ({e}): {how}")
        return False
    if back != held:
        say(f"the live shutter speed reads {back} after it was put back to {held}: {how}")
        return False
    say(f"the live shutter speed is back on {decode_shutter(held)} (read back)")
    return True


def shutter_mirror_lines(cs, slot: str, section: int, ss_val: int, base_dat: str | None, dat_name: str,
                         frames: dict, doc: dict | None = None) -> tuple[bool, dict[int, int], dict[int, int], list[dict]]:
    """Build canonical `registration mirror` proof lines for shutter exposure block offsets (262, 274, 290, 292)."""
    live_rec, set_rec, block_bytes = detect_exposure_mirror(doc)
    rec_set = cs.get(section, set_rec)
    rec_live = cs.get(0, live_rec)
    start_off = (section - 1) * block_bytes
    mirror_ok = (
        rec_set is not None and rec_live is not None and
        len(rec_live.raw) >= start_off + block_bytes and
        rec_live.raw[start_off:start_off + block_bytes] == rec_set.raw[:block_bytes]
    )
    set_fields = read_u16_fields(rec_set.raw) if rec_set is not None else {}
    live_fields = (
        read_u16_fields(rec_live.raw[start_off:start_off + block_bytes])
        if rec_live is not None and len(rec_live.raw) >= start_off + block_bytes else {}
    )
    raw_num, raw_den = int(ss_val) >> 16, int(ss_val) & 0xFFFF
    g = math.gcd(raw_num, raw_den) if raw_num > 0 and raw_den > 0 else 1
    red_num, red_den = raw_num // g, raw_den // g
    lbl = decode_shutter(ss_val)
    pair_ok = (set_fields.get(290), set_fields.get(292)) in {(raw_num, raw_den), (red_num, red_den)}
    num, den = (set_fields.get(290), set_fields.get(292)) if pair_ok else (red_num, red_den)
    via = f"ShutterSpeed {lbl} ({ss_val}) set through the SDK and read back, then slot {slot} registered ({MEMORY_ROW}, Enter on the slot)"
    lines: list[dict] = []
    for off in SHUTTER_OFFSETS:
        sval, lval = set_fields.get(off), live_fields.get(off)
        set_def_key, set_file_key, live_key = exposure_field_keys(section, off, doc)
        field_name = EXPOSURE_FIELDS[off][0]
        if off == 290:
            expected_val, field_lbl = num, str(num)
        elif off == 292:
            expected_val, field_lbl = den, str(den)
        else:
            expected_val, field_lbl = sval, lbl
        for rec_def, rec_file, got_val in ((set_def_key, set_file_key, sval), (live_key, live_key, lval)):
            ok = (
                bool(mirror_ok and pair_ok and got_val == expected_val)
                if off in (290, 292)
                else bool(mirror_ok and sval is not None and lval is not None and sval > 0 and sval == lval)
            )
            idx_val = got_val if got_val is not None else (expected_val if expected_val is not None else 0)
            lines.append({
                "path": [MEMORY_ROW, field_name],
                "menu": MEMORY_ROW,
                "kind": KIND,
                "record": rec_def,
                "key": rec_file,
                "index": idx_val,
                "label": field_lbl,
                "slot": slot,
                "sdk_value": ss_val,
                "numerator": num,
                "denominator": den,
                "mirror_ok": mirror_ok,
                "via": via,
                "base": base_dat,
                "dat": dat_name,
                "after": dat_name,
                "applied": ok,
                **({} if ok else {"not_applied": f"mirror_ok={mirror_ok}, field @{off}={got_val}, expected={expected_val}"}),
                "frames": frames,
            })
    return mirror_ok, set_fields, live_fields, lines


def _sweep_shutter_slots(a, doc: dict, cam, link, hdmi, cycle, model, start_dat_name: str,
                         target_slots: list[str], say, out, run_dir: Path, *,
                         profile=None, touched_slots: list[str] | None = None,
                         latest_cs_by_slot: dict[str, object] | None = None) -> tuple[bool, list[dict], bool]:
    """Run electronic ShutterSpeed sweep across `target_slots`, putting live ShutterSpeed back before returning."""
    from prove_run import Failed, to_shooting
    from runner import close_screen
    slot_map = profile.slots if profile is not None else SLOTS

    def ready():
        close_screen(cam, link)
        to_shooting(link, hdmi, "shooting screen before ShutterSpeed set")

    ready()
    info = shutter_settable(link)
    orig_ss = int(info.get("current"))
    offered = [int(v) for v in (info.get("values") or [])]
    only = {int(x) for x in a.values.split(",")} if getattr(a, "values", None) else None
    todo = [v for v in offered if only is None or v in only] if only is not None else pick_shutter_targets(offered, orig_ss)
    if getattr(a, "limit", 0):
        todo = todo[:a.limit]
    say(f"ShutterSpeed writable ({len(offered)} offered); orig={decode_shutter(orig_ss)}; "
        f"targets={[decode_shutter(v) for v in todo]} over slot(s) {target_slots}")
    prev_dat = start_dat_name
    lines: list[dict] = []
    stopped = False
    try:
        for s_idx, slot_name in enumerate(target_slots):
            section = section_of(slot_name, slot_map)
            slot_todo = todo if s_idx == 0 else _secondary_targets(todo)
            if s_idx > 0:
                say(f"verifying shutter mirror on secondary filled slot {slot_name} (set{section}): "
                    f"{[decode_shutter(v) for v in slot_todo]}")
            for idx, ss_val in enumerate(slot_todo):
                if (run_dir / "STOP").exists():
                    say("stopped before ShutterSpeed target: restoring start file")
                    stopped = True
                    break
                lbl = decode_shutter(ss_val)
                got_back = set_shutter(link, ss_val, ready)
                if got_back != ss_val:
                    raise Failed(f"ShutterSpeed {lbl} ({ss_val}) read back {got_back}")
                if touched_slots is not None and slot_name not in touched_slots:
                    touched_slots.append(slot_name)
                frames = _call_register(cam, cycle, model, slot_name, say, a.allow, profile=profile)
                p = download(cam, link, hdmi, f"ss-s{section}-{idx}-{ss_val}")
                cs = camset.read(p)
                if latest_cs_by_slot is not None:
                    latest_cs_by_slot[slot_name] = cs
                mirror_ok, _sf, _lf, slot_lines = shutter_mirror_lines(
                    cs, slot_name, section, ss_val, prev_dat, p.name, frames, doc=doc,
                )
                for line in slot_lines:
                    lines.append(line)
                    out.write(json.dumps(line) + "\n")
                out.flush()
                prev_dat = p.name
                say(f"   slot {slot_name} {lbl:8s}: mirror_ok={mirror_ok} ({len(slot_lines)} lines)")
            if stopped:
                break
    finally:
        back_ok = put_back_shutter(link, orig_ss, say, ready)
    return back_ok, lines, stopped


def prove_shutter(a, doc: dict, allowance: str, profile=None) -> int:
    """--shutter: prove electronic `ShutterSpeed` exposure-block fields into already-filled memory slot(s).

    Electronic-only: never modifies `FNumber`, mechanical lens aperture, or empty slots.
    """
    from camkit.frames import eyes_from_config
    from camkit.runs import Run, mark_proof_run
    from runner import load_scan, proofs_file, prover_session
    profile = profile or load_profile(doc)
    model_name = profile.model or doc.get("model") or definitions.key(doc).split("_fw")[0]
    slots_arg = getattr(a, "slots", None)
    dynamic_all = bool(slots_arg and slots_arg.strip().lower() in ("all", "filled"))
    expected_sections: set[int] = set()
    if not dynamic_all:
        pre_slots = resolve_target_slots(slots_arg, a.slot, a.in_mode, camera=profile.camera, slots=profile.slots)
        expected_sections.update(section_of(sl, profile.slots) for sl in pre_slots)
    expected_arg = (
        (lambda _after: expected_keys_for_slots(model_name, expected_sections))
        if dynamic_all else expected_keys_for_slots(model_name, expected_sections)
    )
    cycle, model = load_scan(run_scan(a))
    run = Run(a.run)
    hdmi = eyes_from_config(run)
    say = lambda m: print(m, flush=True)     # noqa: E731
    back_ok = True
    mode_back = True
    lines: list[dict] = []
    stopped = False
    target_slots: list[str] = []
    start_cs = None
    with proofs_file(run, None, {"allowance": allowance} if allowance else None) as out, \
            prover_session(run, hdmi, may_open=set(a.allow), show=0, expected=expected_arg,
                           end_why="the settings download after the shutter speed registrations") as s:
        cam, link = s.cam, s.link
        start_cs = camset.read(s.start)
        target_slots = resolve_target_slots(slots_arg, a.slot, a.in_mode, start_cs=start_cs,
                                            model_name=model_name, doc=doc, camera=profile.camera, slots=profile.slots)
        _validate_target_slots(start_cs, model_name, a.in_mode, target_slots, False, doc, slots=profile.slots)
        expected_sections.update(section_of(sl, profile.slots) for sl in target_slots)
        touched: list[str] = []
        latest_cs: dict[str, object] = {}
        try:
            back_ok, lines, stopped = _sweep_shutter_slots(
                a, doc, cam, link, hdmi, cycle, model, s.start.name, target_slots, say, out, run.dir,
                profile=profile, touched_slots=touched, latest_cs_by_slot=latest_cs,
            )
            if lines:
                _write_exposure_mirror_summary(run.dir, "shutter", lines, stopped)
                mark_proof_run(run.dir, "kit/provers/memreg_run.py")
        finally:
            if touched:
                mode_back = restore_slot_modes(
                    cam, link, cycle, model, start_cs, doc, touched, a.allow, say,
                    profile=profile, latest_cs_by_slot=latest_cs, in_mode_name=a.in_mode or "Stills",
                )
    if start_cs is not None and not _verify_restored_slot_modes(
        getattr(s, "ending", None), start_cs, model_name, target_slots, profile.slots, say,
    ):
        mode_back = False
    if not back_ok or not mode_back:
        return EXIT_UNRESTORED
    return 0 if lines and not stopped and all(x["applied"] for x in lines) else 1


def prove_exposure(a, doc: dict, allowance: str, profile=None) -> int:
    """--exposure: single-session exposure mirror prover across filled slots (ShutterSpeed, plus FNumber if --include-aperture)."""
    from camkit.frames import eyes_from_config
    from camkit.runs import Run, mark_proof_run
    from runner import load_scan, proofs_file, prover_session
    profile = profile or load_profile(doc)
    model_name = profile.model or doc.get("model") or definitions.key(doc).split("_fw")[0]
    slots_arg = getattr(a, "slots", None)
    dynamic_all = bool(slots_arg and slots_arg.strip().lower() in ("all", "filled"))
    expected_sections: set[int] = set()
    if not dynamic_all:
        pre_slots = resolve_target_slots(slots_arg, a.slot, a.in_mode, camera=profile.camera, slots=profile.slots)
        expected_sections.update(section_of(sl, profile.slots) for sl in pre_slots)
    expected_arg = (
        (lambda _after: expected_keys_for_slots(model_name, expected_sections))
        if dynamic_all else expected_keys_for_slots(model_name, expected_sections)
    )
    cycle, model = load_scan(run_scan(a))
    run = Run(a.run)
    hdmi = eyes_from_config(run)
    say = lambda m: print(m, flush=True)     # noqa: E731
    shutter_back, aperture_back, mode_back = True, True, True
    all_lines: list[dict] = []
    stopped = False
    target_slots: list[str] = []
    start_cs = None
    with proofs_file(run, None, {"allowance": allowance} if allowance else None) as out, \
            prover_session(run, hdmi, may_open=set(a.allow), show=0, expected=expected_arg,
                           end_why="the settings download after the exposure registrations") as s:
        cam, link = s.cam, s.link
        start_cs = camset.read(s.start)
        target_slots = resolve_target_slots(slots_arg, a.slot, a.in_mode, start_cs=start_cs,
                                            model_name=model_name, doc=doc, camera=profile.camera, slots=profile.slots)
        _validate_target_slots(start_cs, model_name, a.in_mode, target_slots, False, doc, slots=profile.slots)
        expected_sections.update(section_of(sl, profile.slots) for sl in target_slots)
        touched: list[str] = []
        latest_cs: dict[str, object] = {}
        try:
            shutter_back, ss_lines, stopped = _sweep_shutter_slots(
                a, doc, cam, link, hdmi, cycle, model, s.start.name, target_slots, say, out, run.dir,
                profile=profile, touched_slots=touched, latest_cs_by_slot=latest_cs,
            )
            all_lines.extend(ss_lines)
            if getattr(a, "include_aperture", False) and not stopped:
                base_after_ss = ss_lines[-1]["dat"] if ss_lines else s.start.name
                aperture_back, ap_lines, _ap_not_set, ap_stopped = _sweep_aperture_slots(
                    a, doc, cam, link, hdmi, cycle, model, start_cs, base_after_ss, target_slots, say, run.dir,
                    profile=profile, touched_slots=touched, latest_cs_by_slot=latest_cs,
                )
                for line in ap_lines:
                    out.write(json.dumps(line) + "\n")
                out.flush()
                all_lines.extend(ap_lines)
                stopped = stopped or ap_stopped
            if all_lines:
                _write_exposure_mirror_summary(
                    run.dir,
                    "exposure+aperture" if getattr(a, "include_aperture", False) else "exposure",
                    all_lines,
                    stopped,
                )
                mark_proof_run(run.dir, "kit/provers/memreg_run.py")
        finally:
            if touched:
                mode_back = restore_slot_modes(
                    cam, link, cycle, model, start_cs, doc, touched, a.allow, say,
                    profile=profile, latest_cs_by_slot=latest_cs, in_mode_name=a.in_mode or "Stills",
                )
    if start_cs is not None and not _verify_restored_slot_modes(
        getattr(s, "ending", None), start_cs, model_name, target_slots, profile.slots, say,
    ):
        mode_back = False
    if not shutter_back or not aperture_back or not mode_back:
        return EXIT_UNRESTORED
    return 0 if all_lines and not stopped and all(x["applied"] for x in all_lines) else 1


EXPOSURE_MODE_ORDER = ("P", "A", "S", "M")
EXPOSURE_MODE_LABELS = {
    "P": "Program Auto",
    "A": "Aperture Priority",
    "S": "Shutter Priority",
    "M": "Manual Exposure",
}
EXPOSURE_MODE_CODES = {idx: code for idx, code in enumerate(EXPOSURE_MODE_ORDER, 1)}


def _slot_mode_record(model_name: str, firmware: str | None = None) -> int | None:
    """Record ID of a Stills slot's NVRAM exposure mode (slot_records[2], e.g. 0x11ad / 0x125d), or None."""
    recs = NOT_BY_FILE.get(model_name) or slot_records(model_name, firmware=firmware)
    if recs and len(recs) >= 3:
        return int(recs[2])
    return None


def _model_has_dial_row(model, dial_row: str) -> bool:
    """Whether `model` is empty (cannot check) or includes `dial_row` (Mode Dial Control Set)."""
    return (not model) or any(
        match.key(str(r.get("label") or "")) == match.key(dial_row)
        for pg in (model.values() if isinstance(model, dict) else model)
        if isinstance(pg, dict)
        for r in (pg.get("rows") or ())
        if isinstance(r, dict)
    )


def restore_slot_modes(
    cam,
    link,
    cycle,
    model,
    start_cs,
    doc: dict,
    touched_slots: list[str],
    allow,
    say,
    *,
    profile=None,
    latest_cs_by_slot: dict[str, object] | None = None,
    registered_code_by_slot: dict[str, str] | None = None,
    in_mode_name: str = "Stills",
    dial_set: bool = False,
) -> bool:
    """Restore each registered Stills slot's NVRAM exposure mode (`slot_records[2]`) back to `start_cs`."""
    import mode_switch
    import runner
    import shootmode_run

    slot_map = profile.slots if profile is not None else SLOTS
    model_name = (profile.model if profile is not None else None) or doc.get("model") or definitions.key(doc).split("_fw")[0]
    mode_rid = _slot_mode_record(model_name, getattr(start_cs, "firmware", None))
    if mode_rid is None:
        return True

    by_code: dict[str, list[str]] = {}
    for slot_name in dict.fromkeys(touched_slots):
        if slot_name not in slot_map:
            continue
        family, _, section = slot_map[slot_name]
        if family != "Stills":
            continue
        orig_mode = _scalar_int(start_cs, section, mode_rid)
        if orig_mode not in EXPOSURE_MODE_CODES:
            continue
        orig_code = EXPOSURE_MODE_CODES[orig_mode]
        reg_code = (registered_code_by_slot or {}).get(slot_name)
        last_cs = (latest_cs_by_slot or {}).get(slot_name)
        got_mode = _scalar_int(last_cs, section, mode_rid) if last_cs is not None else None
        if reg_code is not None:
            needs = (reg_code != orig_code) or (got_mode is not None and got_mode != orig_mode)
        elif last_cs is not None:
            needs = got_mode is not None and got_mode != orig_mode
        else:
            needs = True
        if needs:
            by_code.setdefault(orig_code, []).append(slot_name)

    if not by_code:
        return True
    if callable(getattr(link, "gone", None)) and link.gone():
        say("WARNING: camera link disconnected before NVRAM slot exposure mode(s) could be restored")
        return False
    if not _model_has_dial_row(model, mode_switch.DIAL_ROW):
        say(f"WARNING: cannot restore slot exposure mode(s) automatically (no {mode_switch.DIAL_ROW!r} in scan): "
            "restore the Shooting Mode Dial and re-register")
        return False

    families = shootmode_run.families_for(doc)
    family_idx = families.index("Stills") if "Stills" in families else 0
    opened_idx = next(
        (i for i, f in enumerate(families) if mode_switch.scan_mode(f) == mode_switch.scan_mode(in_mode_name)),
        0,
    )
    fam_kw = {"families": families} if len(families) != len(shootmode_run.FAMILIES) else {}

    try:
        if not dial_set:
            mode_switch.open_menu(cam)
            mode_switch.dial_by_menu(cam, cycle, model, say)
            runner.close_screen(cam, link)
        for code, slots_for_code in by_code.items():
            mode_label = EXPOSURE_MODE_LABELS[code]
            say(f"restoring NVRAM exposure mode {mode_label} ({code}) for slot(s) {slots_for_code}")
            mode_switch.open_menu(cam)
            mode_switch.shoot_mode(cam, cycle, model, family_idx, mode_label, say, opened=opened_idx, **fam_kw)
            runner.close_screen(cam, link)
            for slot_name in slots_for_code:
                _call_register(cam, cycle, model, slot_name, say, allow, profile=profile)
        runner.close_screen(cam, link)
    except Exception as exc:
        say(f"WARNING: failed to restore NVRAM slot exposure mode(s): {exc}")
        return False
    return True


def _verify_restored_slot_modes(
    ending,
    start_cs,
    model_name: str,
    target_slots: list[str],
    slot_map: dict,
    say,
) -> bool:
    """Confirm post-upload download holds the start file's NVRAM exposure mode for every Stills slot."""
    after = getattr(ending, "after", None)
    if after is None:
        return True
    mode_rid = _slot_mode_record(model_name, getattr(start_cs, "firmware", None))
    if mode_rid is None:
        return True
    after_cs = camset.read(after)
    ok = True
    for slot_name in target_slots:
        if slot_name not in slot_map:
            continue
        family, _, sec = slot_map[slot_name]
        if family != "Stills":
            continue
        orig = _scalar_int(start_cs, sec, mode_rid)
        got = _scalar_int(after_cs, sec, mode_rid)
        if orig in EXPOSURE_MODE_CODES and got is not None and got != orig:
            say(
                f"WARNING: post-restore NVRAM slot {slot_name} (set{sec}:0x{mode_rid:04x}) is "
                f"{EXPOSURE_MODE_CODES.get(got, got)}, expected {EXPOSURE_MODE_CODES[orig]}"
            )
            ok = False
    return ok


def parse_exposure_modes(raw: str | None) -> list[str]:
    """Parse `--modes` (`P,A,S,M` or full exposure-mode labels), preserving deduplicated order."""
    if raw is None or not str(raw).strip():
        return list(EXPOSURE_MODE_ORDER)
    by_label = {safety.fold(v).strip().casefold(): k for k, v in EXPOSURE_MODE_LABELS.items()}
    out: list[str] = []
    for part in str(raw).split(","):
        tok = part.strip()
        if not tok:
            continue
        up = tok.upper()
        code = up if up in EXPOSURE_MODE_LABELS else by_label.get(safety.fold(tok).strip().casefold())
        if not code:
            raise ValueError(f"unknown exposure mode {tok!r} (expected {', '.join(EXPOSURE_MODE_ORDER)})")
        if code not in out:
            out.append(code)
    if not out:
        raise ValueError(f"--modes {raw!r} named no exposure modes")
    return out


def _scalar_int(cs, section: int, rid: int) -> int | None:
    rec = cs.get(section, rid)
    if rec is None:
        return None
    val = rec.value()
    return val if isinstance(val, int) and not isinstance(val, bool) else None


def exposure_mode_lines(
    slot: str,
    section: int,
    start_dat_name: str,
    start_cs,
    captures: list[dict],
    *,
    memory_row: str = MEMORY_ROW,
    model_name: str | None = None,
) -> tuple[list[dict], list[dict]]:
    """Build `(summary_candidates, proof_lines)` from registered P/A/S/M slot downloads."""
    if not captures:
        return [], []
    model = model_name or getattr(start_cs, "model", None) or ""
    filled_rid = FILLED_MARK[model][0] if model in FILLED_MARK else None
    vol = camset.volatile(model, getattr(start_cs, "firmware", None)) if model else set()

    common_keys: set[tuple[int, int]] | None = None
    for cap in captures:
        cs = cap["cs"]
        here = {
            (sec, rid)
            for sec in (0, section)
            if sec < len(cs.sections)
            for rid in cs.sections[sec]
            if _scalar_int(cs, sec, rid) is not None
            and not (sec == section and filled_rid is not None and rid == filled_rid)
            and not (sec == 0 and (0, rid) in vol)
        }
        common_keys = here if common_keys is None else (common_keys & here)

    summary_candidates: list[dict] = []
    lines: list[dict] = []
    for sec, rid in sorted(common_keys or ()):
        vals = [_scalar_int(cap["cs"], sec, rid) for cap in captures]
        if any(v is None for v in vals):
            continue
        start_val = _scalar_int(start_cs, sec, rid)
        distinct = len(set(vals))
        if len(captures) >= 2:
            if distinct < 2:
                continue
            proved_bijective = distinct == len(captures)
        else:
            if start_val is None or vals[0] == start_val:
                continue
            proved_bijective = True

        rec_def = f"global:0x{rid:04x}" if sec == 0 else f"set:0x{rid:04x}"
        rec_file = f"global:0x{rid:04x}" if sec == 0 else f"set{section}:0x{rid:04x}"
        summary_candidates.append({
            "record": rec_def,
            "key": rec_file,
            "proved_bijective": proved_bijective,
            "modes": {
                cap["code"]: {"index": val, "label": cap["label"], "dat": cap["dat"]}
                for cap, val in zip(captures, vals, strict=True)
            },
        })
        if not proved_bijective:
            continue

        all_sources = [(cap["dat"], val) for cap, val in zip(captures, vals, strict=True)]
        if start_val is not None:
            all_sources.append((start_dat_name, start_val))

        for i, (cap, val) in enumerate(zip(captures, vals, strict=True)):
            prev_dat = start_dat_name if i == 0 else captures[i - 1]["dat"]
            prev_val = start_val if i == 0 else vals[i - 1]
            base_dat = prev_dat if prev_val is not None and prev_val != val else next(
                (d for d, v in all_sources if v != val), None,
            )
            if base_dat is None:
                continue
            lines.append({
                "path": [memory_row, "Exposure mode"],
                "menu": memory_row,
                "kind": KIND,
                "record": rec_def,
                "key": rec_file,
                "index": val,
                "label": cap["label"],
                "slot": slot,
                "mode": cap["code"],
                "via": f"Shoot Mode {cap['label']} ({cap['code']}), then slot {slot} registered ({memory_row}, Enter on the slot)",
                "base": base_dat,
                "dat": cap["dat"],
                "after": cap["dat"],
                "applied": True,
                "frames": cap.get("frames") or {},
            })
    return summary_candidates, lines


def _write_exposure_mode_summary(
    run_dir: Path,
    slots: list[str],
    modes: list[str],
    by_slot: dict[str, list[dict]],
    lines: list[dict],
    stopped: bool,
) -> None:
    write_json(
        run_dir / "exposure_mode_summary.json",
        {
            "t": time.strftime("%Y-%m-%d %H:%M:%S"),
            "slots": list(slots),
            "modes": list(modes),
            "stopped": stopped,
            "counts": {"lines": len(lines), "applied": sum(1 for x in lines if x.get("applied"))},
            "slots_candidates": by_slot,
        },
        indent=1,
    )


def prove_exposure_modes(a, doc: dict, allowance: str, profile=None) -> int:
    """--exposure-modes: switch P/A/S/M via Shoot Mode (Dial Control = Set with Menu), register slot(s), and record proof lines."""
    from camkit.frames import eyes_from_config
    from camkit.runs import Run, mark_proof_run
    import mode_switch
    import runner
    import shootmode_run

    profile = profile or load_profile(doc)
    model_name = profile.model or doc.get("model") or definitions.key(doc).split("_fw")[0]
    modes = parse_exposure_modes(getattr(a, "modes", None))
    slots_arg = getattr(a, "slots", None)
    dynamic_all = bool(slots_arg and slots_arg.strip().lower() in ("all", "filled"))
    expected_sections: set[int] = set()
    if not dynamic_all:
        pre_slots = resolve_target_slots(slots_arg, a.slot, a.in_mode, camera=profile.camera, slots=profile.slots)
        expected_sections.update(section_of(sl, profile.slots) for sl in pre_slots)
    expected_arg = (
        (lambda _after: expected_keys_for_slots(model_name, expected_sections))
        if dynamic_all else expected_keys_for_slots(model_name, expected_sections)
    )
    cycle, model = runner.load_scan(run_scan(a))
    run = Run(a.run)
    hdmi = eyes_from_config(run)
    say = lambda m: print(m, flush=True)     # noqa: E731
    all_lines: list[dict] = []
    summary_by_slot: dict[str, list[dict]] = {}
    per_slot: dict[str, list[dict]] = {}
    stopped = False
    mode_back = True
    dial_set = False
    target_slots: list[str] = []
    start_cs = None
    with runner.proofs_file(run, None, {"allowance": allowance} if allowance else None) as out, \
            runner.prover_session(run, hdmi, may_open=set(a.allow), show=0, expected=expected_arg,
                                  end_why="the settings download after the exposure-mode registrations") as s:
        cam, link = s.cam, s.link
        start_cs = camset.read(s.start)
        target_slots = resolve_target_slots(slots_arg, a.slot, a.in_mode, start_cs=start_cs,
                                            model_name=model_name, doc=doc, camera=profile.camera, slots=profile.slots)
        _validate_target_slots(start_cs, model_name, a.in_mode, target_slots, False, doc, slots=profile.slots)
        expected_sections.update(section_of(sl, profile.slots) for sl in target_slots)

        families = shootmode_run.families_for(doc)
        slot_family = profile.slots[target_slots[0]][0]
        shoot_fam = shootmode_run._CANON_MODES.get(slot_family, slot_family)
        family_idx = families.index(shoot_fam) if shoot_fam in families else 0
        opened_idx = next(
            (i for i, f in enumerate(families)
             if mode_switch.scan_mode(f) == mode_switch.scan_mode(a.in_mode or "Stills")),
            0,
        )
        fam_kw = {"families": families} if len(families) != len(shootmode_run.FAMILIES) else {}

        touched: list[str] = []
        reg_code: dict[str, str] = {}
        latest_cs: dict[str, object] = {}
        try:
            mode_switch.open_menu(cam)
            dial_in_model = _model_has_dial_row(model, mode_switch.DIAL_ROW)
            if dial_in_model:
                mode_switch.dial_by_menu(cam, cycle, model, say)
                dial_set = True
                runner.close_screen(cam, link)
                mode_switch.open_menu(cam)

            for code in modes:
                if (run.dir / "STOP").exists():
                    say(f"stopped before exposure mode {code}: restoring start file")
                    stopped = True
                    break
                mode_label = EXPOSURE_MODE_LABELS[code]
                mode_switch.open_menu(cam)
                mode_switch.shoot_mode(cam, cycle, model, family_idx, mode_label, say, opened=opened_idx, **fam_kw)
                runner.close_screen(cam, link)
                for slot_name in target_slots:
                    if (run.dir / "STOP").exists():
                        say(f"stopped before slot {slot_name} ({code}): restoring start file")
                        stopped = True
                        break
                    if slot_name not in touched:
                        touched.append(slot_name)
                    reg_code[slot_name] = code
                    frames = _call_register(cam, cycle, model, slot_name, say, a.allow, profile=profile)
                    slug = re.sub(r"[^a-z0-9]+", "_", slot_name.lower()).strip("_") or "slot"
                    dl_path = download(cam, link, hdmi, f"mode-{code.lower()}-slot-{slug}")
                    dl_cs = camset.read(dl_path)
                    latest_cs[slot_name] = dl_cs
                    per_slot.setdefault(slot_name, []).append({
                        "code": code,
                        "label": mode_label,
                        "dat": dl_path.name,
                        "cs": dl_cs,
                        "frames": frames,
                    })
                if stopped:
                    break

            for slot_name in target_slots:
                captures = per_slot.get(slot_name) or []
                if not captures:
                    continue
                cand_rows, slot_lines = exposure_mode_lines(
                    slot_name,
                    section_of(slot_name, profile.slots),
                    s.start.name,
                    start_cs,
                    captures,
                    memory_row=profile.memory_row,
                    model_name=model_name,
                )
                summary_by_slot[slot_name] = cand_rows
                for line in slot_lines:
                    out.write(json.dumps(line) + "\n")
                out.flush()
                all_lines.extend(slot_lines)
            if per_slot:
                _write_exposure_mode_summary(run.dir, target_slots, modes, summary_by_slot, all_lines, stopped)
            if all_lines:
                mark_proof_run(run.dir, "kit/provers/memreg_run.py")
        finally:
            if touched:
                mode_back = restore_slot_modes(
                    cam, link, cycle, model, start_cs, doc, touched, a.allow, say,
                    profile=profile, latest_cs_by_slot=latest_cs, registered_code_by_slot=reg_code,
                    in_mode_name=a.in_mode or "Stills", dial_set=dial_set,
                )
    if start_cs is not None and not _verify_restored_slot_modes(
        getattr(s, "ending", None), start_cs, model_name, target_slots, profile.slots, say,
    ):
        mode_back = False
    if not mode_back:
        return EXIT_UNRESTORED
    return 0 if all_lines and not stopped and all(x["applied"] for x in all_lines) else 1


def look_tabs(a, doc: dict) -> int:
    """--look-tabs: one session (decision 15), nothing registered: the start download says the family the camera is
    in (family_of); the slot screen opened, body tabs lit in turn by Right and measured (look_slot_tabs), MENU out;
    tab_looks.json in the run folder names each frame, box, and synthesized `screen_draft`; private `seen_lit` evidence
    is saved when all body tabs were measured; the start file put back and checked."""
    from camkit.frames import eyes_from_config
    from camkit.runs import Run
    from prove_run import Failed
    from runner import load_scan, prover_session
    profile = load_profile(doc)
    model_name = profile.model or doc.get("model") or definitions.key(doc).split("_fw")[0]
    cycle, model = load_scan(run_scan(a))
    run = Run(a.run)
    hdmi = eyes_from_config(run)
    say = lambda m: print(m, flush=True)     # noqa: E731
    looked, family = [], None
    with prover_session(run, hdmi, may_open=set(a.allow), show=0,
                        end_why="the settings download after the look") as s:
        family = family_of(camset.read(s.start), model_name, doc=doc)
        if family is None:
            raise Failed(f"which shooting family the camera is in cannot be read from the start file ({model_name}): no "
                         "look is made")
        looked = look_slot_tabs(s.cam, cycle, model, family, a.allow, profile=profile)
        draft = build_screen_draft(looked, existing=profile.screen)
        write_json(
            run.dir / "tab_looks.json",
            {
                "t": time.strftime("%Y-%m-%d %H:%M:%S"),
                "camera": profile.camera or model_name,
                "family": family,
                "start": s.start.name,
                "looks": looked,
                "screen_draft": draft,
            },
            indent=1,
        )
        say(f"{family} memory screen: " + ", ".join(f"{x['frame']} tab {x['tab'] or '(none placed)'}" for x in looked)
            + "; MENU, nothing registered")
    body_tabs = list(profile.screen.body_tabs)
    placed_ok = [x["tab"] for x in looked] == body_tabs
    unplaced_ok = (
        len(looked) == len(body_tabs)
        and all(x.get("box") is not None for x in looked)
        and all(looked[i]["box"][0] > looked[i - 1]["box"][0] for i in range(1, len(looked)))
    )
    if (placed_ok or unplaced_ok) and profile.camera:
        seen_entries = {}
        for idx, item in enumerate(looked):
            tab = body_tabs[idx]
            slot_name = tab if family == "Stills" else f"{family} {tab}"
            seen_entries[slot_name] = f"{run.dir.name} {item['frame']}"
        ev_path = save_seen_lit(profile.camera, seen_entries)
        say(f"saved private seen_lit evidence for {len(seen_entries)} {family} slots in {ev_path}")
    return 0 if (placed_ok or unplaced_ok) else 1


def scrub(msg: str) -> str:
    """A failure as printed: without the list's lit option (set_row's "(on '...')"), which can be the held one."""
    return re.sub(r"\s*\(on '.*?'\)", "", msg)


# ---------------------------------------------------------------- the camera

class RefusedRow(Exception):
    """The camera refused the option ("not available as follows ..." after OK): the notice's text."""


def watcher(cam, notes: list, say):
    """set_row's `say`: its choice said as it is; a notice after OK kept in `notes`, not printed (it can name another
    setting's value), and when it reads "not available", left as a notice the kit does not answer is left (MENU, and its
    OK where the camera refuses MENU, as it does on these, and OK is its only button: camkit.live.leave_notice) and the
    row refused; an information screen after the choice kept too."""
    from camkit.live import leave_notice
    from mode_switch import text

    def watch(msg: str):
        if "notice after OK" in msg:
            t = " ".join(text(cam).split())
            notes.append(t)
            if re.search(r"not\s+available", t, re.I) and not safety.confirmation(t):
                leave_notice(cam)
                raise RefusedRow(t)
            say("   a notice after OK, closed with MENU (its text is in spotcheck.json)")
            return
        if "information after the choice" in msg:
            # set_row says the frame only; the screen's words are in events.jsonl (set_row_information)
            m = re.search(r"\(([^;()]+);", msg)
            how = "closed with MENU" if "closed with MENU" in msg else "taken with its OK"
            notes.append(f"an information screen after the choice ({m.group(1) if m else 'frame not said'}), {how}: "
                         "its words are in events.jsonl under set_row_information")
            say(f"   an information screen after the choice, {how}")
            return
        say(msg)
    return watch


def memory_allowed(allow, memory_row: str = MEMORY_ROW) -> bool:
    """--allow names the Camera Set. Memory row (compared as the guards fold labels)."""
    want = safety.clean_label(safety.fold(memory_row))
    return any(safety.clean_label(safety.fold(x)) == want for x in allow or ())


_REAL_LIT_TAB = lit_tab
_REAL_TAB_BOX = tab_box


def _measure_box_and_rect(image, screen_cfg: SlotScreen | None = None) -> tuple[list | None, list | None]:
    if tab_box is not _REAL_TAB_BOX:
        b = tab_box(image)
        return (list(b) if b else None), None
    r = tab_rect(image, screen_cfg) if screen_cfg is not None else tab_rect(image)
    if r is None:
        return None, None
    return [r[0], r[2]], list(r)


def measured_tab(cam, tag: str = "slot-tab", screen_cfg: SlotScreen | None = None) -> tuple:
    """(the slot screen's lit tab, or None; the frames it was measured on): lit_tab on the frame on show, and where it
    places none, once more on a fresh frame."""
    call_lit = (lambda img: lit_tab(img, screen_cfg)) if (screen_cfg is not None and lit_tab is _REAL_LIT_TAB) else lit_tab
    tab, frames = call_lit(cam.frame.image), [cam.frame.path.name]
    if tab is None:
        cam.refresh(tag)
        tab = call_lit(cam.frame.image)
        frames.append(cam.frame.path.name)
    return tab, frames


def open_slot_screen(cam, cycle, model, family: str, *, profile=None, allow_unplaced: bool = False) -> tuple:
    """MENU, Camera Set. Memory by the scan, its lit text read, Enter (LiveCamera's row check: never-open, and the
    run's may_open names it): (the row's frame, the slot screen's lit tab, the frames it was measured on). Fails
    before any press on the slot screen when it does not read Memory, when a Stills slot's screen names another family
    (a Movie or S&Q screen draws its family as an icon alone, which the start file's family_refused stands in for), or
    when its lit tab cannot be measured (never assumed: Enter on M1-M4 registers to the card, which no file puts
    back), unless `allow_unplaced=True` (--look-tabs measuring an uncalibrated body with a detected orange tab box)."""
    from camkit.live import lit_text, text_of
    from mode_switch import find, open_menu
    from prove_run import Failed
    memory_row = profile.memory_row if profile is not None else MEMORY_ROW
    screen_cfg = profile.screen if profile is not None else None
    slot_re = screen_cfg.title_re() if screen_cfg is not None else SLOT_SCREEN
    not_stills_re = screen_cfg.not_stills_re() if screen_cfg is not None else NOT_STILLS
    open_menu(cam)
    find(cam, cycle, model, memory_row)
    lit = lit_text(cam.frame.image, cam.frame.path)
    if match.key(memory_row) not in match.key(lit):
        raise Failed(f"the lit row reads {lit!r}, not {memory_row} ({cam.frame.path.name})")
    row_frame = cam.frame.path.name
    cam.press("enter")
    t, kind = text_of(cam), cam.read().kind
    if not slot_re.search(t) or (family == "Stills" and not_stills_re.search(t)):
        raise Failed(f"Enter on {memory_row} opened {kind}, not the {family} memory slots ({cam.frame.path.name})")
    tab, frames = measured_tab(cam, screen_cfg=screen_cfg)
    if tab is None:
        box, _rect = _measure_box_and_rect(cam.frame.image, screen_cfg)
        if allow_unplaced and box is not None:
            return row_frame, None, frames
        raise Failed(f"the slot screen's lit tab could not be measured ({', then '.join(frames)}): no Enter on a tab "
                     "the kit cannot place")
    return row_frame, tab, frames


_REAL_OPEN_SLOT_SCREEN = open_slot_screen


def step_to_tab(cam, tab: str, want: str, *, screen_cfg: SlotScreen | None = None) -> str:
    """From the lit tab `tab` to the body tab `want` by Right, the lit tab measured after each Right (measured_tab):
    Right only from a body tab before `want`, so never from the last body tab, whose next is M1, the card's; no Left
    (the screen has opened on tab 1 on every frame the kit has). Fails, with no further press, when the screen opened
    past `want` or on no body tab, or a Right did not light exactly the next tab. Returns `want`."""
    from prove_run import Failed
    body_tabs = screen_cfg.body_tabs if screen_cfg is not None else BODY_TABS
    if tab not in body_tabs or body_tabs.index(tab) > body_tabs.index(want):
        raise Failed(f"the slot screen opened on tab {tab}, past tab {want} or on none of the body's "
                     f"({body_tabs[0]} to {body_tabs[-1]}): no Left is pressed, and no Enter ({cam.frame.path.name})")
    while tab != want:
        nxt = body_tabs[body_tabs.index(tab) + 1]
        cam.press("right")
        got, frames = measured_tab(cam, screen_cfg=screen_cfg)
        if got != nxt:
            raise Failed(f"Right from tab {tab} lit {f'tab {got}' if got else 'no tab the kit can place'}, not {nxt} "
                         f"({', then '.join(frames)}): no Enter")
        tab = got
    return tab


def look_slot_tabs(cam, cycle, model, family: str, allow=(MEMORY_ROW,), *, profile=None) -> list:
    """--look-tabs: the slot screen opened (open_slot_screen), its lit tab measured, then Right while the lit tab is a
    body tab before the last body tab (or measuring unplaced advancing orange boxes on an uncalibrated body), the lit
    tab measured after each; then MENU out. No Enter on the slot screen: nothing is registered.
    [{"frame", "tab", "box", ...}] per look; MENU still the last press."""
    screen_cfg = profile.screen if profile is not None else None
    body_tabs = screen_cfg.body_tabs if screen_cfg is not None else BODY_TABS
    if open_slot_screen is _REAL_OPEN_SLOT_SCREEN:
        _row, tab, frames = open_slot_screen(cam, cycle, model, family, profile=profile, allow_unplaced=True)
    else:
        _row, tab, frames = open_slot_screen(cam, cycle, model, family)
    box, rect = _measure_box_and_rect(cam.frame.image, screen_cfg)
    first = {"frame": frames[-1], "tab": tab, "box": box}
    if rect is not None:
        first["rect"] = rect
    looked = [first]
    if tab is not None:
        while tab in body_tabs[:-1]:
            cam.press("right")
            got, frames = measured_tab(cam, screen_cfg=screen_cfg)
            box, rect = _measure_box_and_rect(cam.frame.image, screen_cfg)
            entry = {"frame": frames[-1], "tab": got, "box": box}
            if rect is not None:
                entry["rect"] = rect
            looked.append(entry)
            if got != body_tabs[body_tabs.index(tab) + 1]:
                break
            tab = got
    else:
        prev_box = box
        for _ in range(max(0, len(body_tabs) - 1)):
            if prev_box is None:
                break
            cam.press("right")
            got, frames = measured_tab(cam, screen_cfg=screen_cfg)
            box, rect = _measure_box_and_rect(cam.frame.image, screen_cfg)
            entry = {"frame": frames[-1], "tab": got, "box": box}
            if rect is not None:
                entry["rect"] = rect
            looked.append(entry)
            if box is None or box[0] <= prev_box[0]:
                break
            prev_box = box
    cam.press("menu")
    return looked


def register_slot(cam, cycle, model, slot: str, say, allow=(MEMORY_ROW,), *, profile=None) -> dict:
    """Step a. (and c.): the slot registered, back on the menu. Fails before Enter when the row, the screen or the lit
    tab is not the one expected: the slot screen opened (open_slot_screen), the slot's tab reached by Right with each
    tab measured (step_to_tab), and Enter only on the slot's own tab measured lit."""
    from camkit.live import text_of
    from drive import highlighted, press_decision
    from prove_run import Failed
    slot_map = profile.slots if profile is not None else SLOTS
    memory_row = profile.memory_row if profile is not None else MEMORY_ROW
    screen_cfg = profile.screen if profile is not None else None
    family, want, _ = slot_map[slot]
    row_frame, tab, _frames = open_slot_screen(cam, cycle, model, family, profile=profile)
    tab = step_to_tab(cam, tab, want, screen_cfg=screen_cfg)
    t, kind = text_of(cam), cam.read().kind
    if tab != want:
        raise Failed(f"the slot screen lights {f'tab {tab}' if tab else 'no tab the kit can place'}, not {want} "
                     f"({cam.frame.path.name})")
    # the slot screen reads as no known kind: its Enter goes by the run's --allow, consent to answer the row's own
    # screen (the shape check lifted, never the confirmation words), as the camera judges it too (answer_once)
    consent = f"--allow {memory_row!r}"
    why, vouched = press_decision("enter!:Memory", "enter", highlighted(cam.frame.image, cam.frame.path), t, kind,
                                  False, tuple(allow), consent=consent)
    if why:
        raise Failed(f"Enter on slot {slot} refused: {why} ({cam.frame.path.name})")
    slot_frame = cam.frame.path.name
    cam.answer_once = consent
    cam.press("enter")
    said = ""
    for _ in range(3):                  # the notice shows about a second (00155), then the menu is back (00156)
        said = text_of(cam)
        if re.search(r"\bregistered\b", said, re.I) or cam.read().kind in ("menu", "submenu"):
            break
        time.sleep(0.3)
        cam.refresh("registered")
    ok = bool(re.search(r"\bregistered\b", said, re.I))
    say(f"slot {slot}: {'Registered.' if ok else 'no Registered. read (the downloads will tell)'} "
        f"({'vouched ' if vouched else ''}Enter on {slot_frame}, then {cam.frame.path.name})")
    return {"row_frame": row_frame, "slot_frame": slot_frame, "said_frame": cam.frame.path.name, "said": ok,
            "vouched": vouched}


_REAL_REGISTER_SLOT = register_slot


def _call_register(cam, cycle, model, slot: str, say, allow, profile=None) -> dict:
    if profile is None or register_slot is not _REAL_REGISTER_SLOT:
        return register_slot(cam, cycle, model, slot, say, allow)
    return register_slot(cam, cycle, model, slot, say, allow, profile=profile)


def download(cam, link, hdmi, tag: str):
    """Back to the shooting screen, a download (camlink waits up to 5 s for the camera to allow it), and the menu's lock
    after it (camkit.session.wait_lock)."""
    from prove_run import to_shooting
    from proving.base import wait_lock
    from runner import close_screen
    close_screen(cam, link)
    to_shooting(link, hdmi, f"the download {tag}")
    got = link.download(tag)
    wait_lock(time.monotonic(), hdmi, clock=time)
    return got


def set_rows(cam, link, cycle, model, todo: list, start_cs, say, partial=None) -> list:
    """Step b.: each row on its option (chosen from the start file), MENU out after each. Three failures in a row end
    the changes. Returns the rows' results."""
    from mode_switch import open_menu, set_row
    from prove_run import Failed
    from runner import close_screen
    out, in_a_row = [], 0
    if partial is not None:
        partial["rows"] = out            # the caller keeps the list as it grows
    for c in todo:
        label, code = set_twins.option_for(c, start_cs)
        r = {"record": c["record"], "key": c["key"], "setting": c["setting"], "path": c["path"], "option": label,
             "code": code}
        notes = []
        if label is None:
            r.update(status="skipped", why="no option the live record does not hold")
            out.append(r)
            continue
        try:
            open_menu(cam)
            set_row(cam, cycle, model, c["path"], label, watcher(cam, notes, say))
            r["status"] = "set"
            in_a_row = 0
        except RefusedRow:
            r["status"] = "refused"
            say("   refused by the camera (the notice's text is in spotcheck.json)")
        except Failed as e:
            r.update(status="skipped", why=scrub(str(e)))
            say(f"   skipped: {r['why']}")
            in_a_row += 1
        if notes:
            r["notices"] = notes
        close_screen(cam, link)
        time.sleep(1.0)
        out.append(r)
        if in_a_row == 3:
            say("three rows in a row failed: no more rows")
            break
    return out


def discover_not_by_file(before_cs, after_reg_cs, after_restore_cs, section: int, *,
                         doc: dict | None = None) -> dict:
    """Identify records written by registering a slot that restoring the start file does not clear."""
    prefix = f"set{section}:"
    changed = [c.key for c in camset.diff(before_cs, after_reg_cs)]
    left = [c.key for c in camset.diff(before_cs, after_restore_cs)]
    slot_recs = [f"0x{k.split(':0x', 1)[1]}" for k in left if k.startswith(prefix)]
    other_recs = [k for k in left if not k.startswith(prefix)]
    slot_diffs = [
        {"key": c.key, "before": c.before, "after": c.after}
        for c in camset.diff(before_cs, after_restore_cs, sections={section})
    ]
    return {
        "section": section,
        "changed_by_registration": changed,
        "left_after_restore": left,
        "slot_records": slot_recs,
        "other_records": other_recs,
        "not_by_file_draft": build_not_by_file_draft(section, slot_recs, slot_diffs, doc=doc),
    }


def infra_diff(cs_a, cs_b, section: int, record: int | None = None) -> dict:
    """Offline diff of a single section (and optional record id) between two Camsets."""
    ch = camset.diff(cs_a, cs_b, sections=[section])
    if record is not None:
        ch = [c for c in ch if c.id == record]
    return {
        "section": section,
        "record": f"0x{record:04x}" if record is not None else None,
        "changes": [
            {"key": c.key, "id": f"0x{c.id:04x}", "before": c.before, "after": c.after}
            for c in ch
        ],
    }


def run_discover_not_by_file(a, doc: dict | None = None) -> int:
    from camkit.frames import eyes_from_config
    from camkit.runs import Run
    from runner import load_scan, prover_session
    profile = load_profile(doc) if doc is not None else None
    section = section_of(a.slot, profile.slots if profile is not None else None)
    cycle, model = load_scan(run_scan(a))
    run = Run(a.run)
    hdmi = eyes_from_config(run)
    say = lambda m: print(m, flush=True)  # noqa: E731
    dl_reg = None
    with prover_session(run, hdmi, may_open=set(a.allow), show=0, exit_unrestored=False,
                        expected=frozenset(), end_why="the settings download after restore") as s:
        _call_register(s.cam, cycle, model, a.slot, say, a.allow, profile=profile)
        dl_reg = download(s.cam, s.link, hdmi, "after-reg")
    if dl_reg is None:
        return 1
    reg_mtime = dl_reg.stat().st_mtime
    restored = sorted((p for p in run.dat.glob("*_restored.DAT") if p.stat().st_mtime >= reg_mtime),
                      key=lambda p: p.stat().st_mtime)
    if not restored:
        print(f"error: no post-restore *_restored.DAT found in {run.dat} after {dl_reg.name}", flush=True)
        return 1
    after_restore = restored[-1]
    start_cs, reg_cs, restore_cs = camset.read(s.start), camset.read(dl_reg), camset.read(after_restore)
    got = discover_not_by_file(start_cs, reg_cs, restore_cs, section, doc=doc)
    got.update({
        "start": s.start.name,
        "after_reg": dl_reg.name,
        "after_restore": after_restore.name,
        "slot_diffs": [
            {"key": c.key, "before": c.before, "after": c.after}
            for c in camset.diff(start_cs, restore_cs, sections={section})
        ],
    })
    write_json(run.dir / "not_by_file_discovered.json", got, indent=1)
    print(f"discovered set{section} not_by_file: {got['slot_records']} (other: {got['other_records']})", flush=True)
    return 0


_REAL_RUN_DISCOVER_NOT_BY_FILE = run_discover_not_by_file


def prove(a, doc: dict, todo: list, survey: dict, allowance: str, profile=None) -> int:
    from camkit.frames import eyes_from_config
    from camkit.runs import Run
    from prove_run import Failed
    from runner import load_scan, proofs_file, prover_session
    profile = profile or load_profile(doc)
    model_name = profile.model or doc.get("model") or definitions.key(doc).split("_fw")[0]
    section = section_of(a.slot, profile.slots)
    expected = expected_keys(model_name, section)
    cycle, model = load_scan(run_scan(a))
    scan_name = scan_dir(a.scan).name           # the folder load_scan read, for the proof lines
    run = Run(a.run)
    hdmi = eyes_from_config(run)
    say = lambda m: print(m, flush=True)     # noqa: E731
    group_of = {int(x["record"], 16): g for g in ("flagged", "unflagged", "set_defined", "set_only")
                for x in survey.get(g) or []}
    result = {}
    partial = {"rows": []}
    mode_back = True
    start_cs = None
    with proofs_file(run, None, {"allowance": allowance} if allowance else None) as out, \
            prover_session(run, hdmi, may_open=set(a.allow), show=0, expected=expected,
                           end_why="the settings download after the registrations") as s:
        cam, link = s.cam, s.link
        start_cs = camset.read(s.start)
        why = family_refused(start_cs, model_name, a.slot, doc=doc, slots=profile.slots)
        if why:
            raise Failed(why)
        if not slot_filled(start_cs, model_name, section):
            raise Failed(f"slot {a.slot} is empty in the start file: registering it would fill it for good (no settings "
                         "file empties it); this run registers a filled slot only")
        say(f"slot {a.slot} is filled in the start file; {len(todo)} rows to change")
        frames, dl, rows = {}, {}, []
        touched: list[str] = []
        latest_cs: dict[str, object] = {}
        try:
            try:
                touched.append(a.slot)
                frames["a"] = _call_register(cam, cycle, model, a.slot, say, a.allow, profile=profile)
                dl["A"] = download(cam, link, hdmi, "registered-a")
                latest_cs[a.slot] = camset.read(dl["A"])
                rows = set_rows(cam, link, cycle, model, todo, start_cs, say, partial=partial)
                dl["B"] = download(cam, link, hdmi, "changed-b")
                frames["c"] = _call_register(cam, cycle, model, a.slot, say, a.allow, profile=profile)
                dl["C"] = download(cam, link, hdmi, "registered-c")
                cs = {k: camset.read(p) for k, p in dl.items()}
                latest_cs[a.slot] = cs["C"]
            except BaseException as e:           # a stopped run keeps what it has (the rows set, the skips, the failure)
                write_json(run.dir / "spotcheck.json",
                           {"t": time.strftime("%Y-%m-%d %H:%M:%S"), "slot": a.slot, "section": section,
                            "scan": scan_name, "start": s.start.name, "stopped": scrub(f"{type(e).__name__}: {e}"),
                            "downloads": {k: p.name for k, p in dl.items()}, "registrations": frames,
                            "rows": partial["rows"] or rows}, indent=1)
                say(f"the run stopped before its judgement: spotcheck.json holds the {len(partial['rows'] or rows)} rows "
                    "so far")
                raise
            verdict = judge(rows, cs["A"], cs["B"], cs["C"], section, group_of)
            names = {k: p.name for k, p in dl.items()}
            lines = proof_lines(verdict, section, a.slot, names, frames, cs["A"], cs["C"])
            for line in lines:
                out.write(json.dumps(line) + "\n")
            out.flush()
            if lines:
                from camkit.runs import mark_proof_run
                mark_proof_run(run.dir, "kit/provers/memreg_run.py")     # the report and the writer read its mirrors
            result = {"t": time.strftime("%Y-%m-%d %H:%M:%S"), "slot": a.slot, "section": section, "scan": scan_name,
                      "start": s.start.name, "downloads": names, "registrations": frames,
                      "restore_leaves_out": sorted(expected), **verdict}
            write_json(run.dir / "spotcheck.json", result, indent=1)
            say_verdict(verdict, section, say)
        finally:
            if touched:
                mode_back = restore_slot_modes(
                    cam, link, cycle, model, start_cs, doc, touched, a.allow, say,
                    profile=profile, latest_cs_by_slot=latest_cs, in_mode_name=a.in_mode or "Stills",
                )
    if start_cs is not None and not _verify_restored_slot_modes(
        getattr(s, "ending", None), start_cs, model_name, [a.slot], profile.slots, say,
    ):
        mode_back = False
    if not mode_back:
        return EXIT_UNRESTORED
    if not result:
        print("the run stopped before its judgement: nothing judged", flush=True)
        return 1
    n = result["counts"]
    return 0 if n["took"] and n["no_mirror"] == 0 else 1


def say_verdict(v: dict, section: int, say):
    """Counts and names: each row's option chosen and its verdict, never a value."""
    for x in v["rows"]:
        extra = f"; {'; '.join(x['notes'])}" if x["notes"] else ""
        say(f"  {' > '.join(x['path'])} = {x['option']!r}: {x['verdict']} ({x['status']}){extra}")
    n = v["counts"]
    say(f"rows: {n['rows']}, set {n['set']}, took {n['took']}, mirrored {n['mirrored']}, no mirror {n['no_mirror']}, "
        f"did not take {n['did_not_take']}")
    if v["other_slot_records"]:
        say(f"other set{section} records changed from A to C: {n['other_slot_records']} "
            f"({n['other_slot_unflagged']} unflagged twins): "
            + ", ".join(f"{o['key']} [{o['group']}{', = live' if o['equals_live_after'] else ''}]"
                        for o in v["other_slot_records"]))
    if v["live_side_effects"]:
        say(f"other live records changed from A to B: {n['live_side_effects']}: "
            + ", ".join(f"{o['key']}{' (copy took it)' if o['mirrored'] else ''}" for o in v["live_side_effects"]))
    if v["live_changed_by_registration"]:
        say(f"live records the registration changed: {', '.join(v['live_changed_by_registration'])}")
    if v["other_sets_changed"]:
        say(f"WARNING: records of other memory sets changed: {', '.join(v['other_sets_changed'])}")


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    add_allow_argument(ap)
    ap.add_argument("--rows", action="append", default=None,
                    help="a row to change, its path with ' > ' (default: kit/tools/set_twins.py's picks)")
    ap.add_argument("--limit", type=int, default=0, help="the first N rows only")
    ap.add_argument("--list", action="store_true", help="print the plan only; no camera")
    add_scan_argument(ap, default=LATEST_SCAN, mode="Stills")
    add_in_argument(ap)
    ap.add_argument("--slot", default=None,
                    help="the memory slot to register: 1, 2 or 3 (Stills), 'Movie 1', 'S&Q 1' ...; only one whose tab "
                         "has been seen lit on its family's memory screen (SEEN_LIT), with the camera in its family")
    ap.add_argument("--slots", default=None,
                    help="with --shutter, --aperture, --exposure, or --exposure-modes: comma-separated slot names "
                         "(e.g. '1,2,3') or 'all'/'filled' for every filled slot in --in mode")
    ap.add_argument("--look-tabs", action="store_true",
                    help="look only: open the memory screen of the family the camera is in, light body tabs by Right "
                         "and measure each, MENU out; nothing registered (tab_looks.json)")
    ap.add_argument("--survey", default=None, help="set_twins.json (default: runs/<camera>/kit2_memtwins/)")
    ap.add_argument("--run", default=RUN)
    ap.add_argument("--aperture", action="store_true",
                    help="register every F-number the lens offers into the slot, each set through the SDK first "
                         "(prove_apertures), instead of the rows")
    ap.add_argument("--shutter", action="store_true",
                    help="electronic-only ShutterSpeed SDK sets registered into an already-filled slot "
                         "(prove_shutter; never touches FNumber or empty slots)")
    ap.add_argument("--exposure", action="store_true",
                    help="combined single-session exposure mirror prover across filled slots (ShutterSpeed, plus "
                         "FNumber when --include-aperture is also passed)")
    ap.add_argument("--exposure-modes", action="store_true",
                    help="switch P/A/S/M exposure modes via Shoot Mode (Set with Menu) and register filled slots "
                         "(prove_exposure_modes)")
    ap.add_argument("--modes", default=None,
                    help="with --exposure-modes: comma-separated modes from P,A,S,M (default: P,A,S,M)")
    ap.add_argument("--include-aperture", action="store_true",
                    help="with --exposure: also sweep FNumber (moves lens aperture blades, ADR 0002)")
    ap.add_argument("--values", default=None, help="with --aperture/--shutter: these values only (comma-separated); "
                                                   "one not offered is said, never set")
    ap.add_argument("--fill-empty-slot", action="store_true",
                    help="with --aperture: register the slot even where it is empty in the start file, which fills it "
                         f"for good: {NOT_PUT_BACK} ({FILL_EMPTY_WORD})")
    ap.add_argument("--beyond-lens", action="store_true",
                    help="with --aperture: instead of the lens's F-numbers, try each F-number of the definition's table "
                         "the lens does not offer once through the same SDK set; one refused or read back otherwise is "
                         f"recorded in beyond_lens.json, never forced, nothing registered on it ({BEYOND_WORD})")
    ap.add_argument("--discover-not-by-file", action="store_true",
                    help="register a slot, restore the start file, and report records left changed in the slot")
    ap.add_argument("--infra-diff", nargs=2, default=None, metavar=("FILE_A", "FILE_B"),
                    help="offline: diff one section (and optional record) between two downloaded settings files")
    ap.add_argument("--infra-section", type=int, default=1, help="section number for --infra-diff (default 1)")
    ap.add_argument("--infra-record", default=None, help="optional hex record id for --infra-diff (e.g. 0x023c)")
    a = ap.parse_args(argv)
    explicit_slot = a.slot
    a.slot = a.slot or "1"
    if a.infra_diff is not None:
        rec_id = int(a.infra_record, 16) if a.infra_record else None
        got = infra_diff(camset.read(Path(a.infra_diff[0])), camset.read(Path(a.infra_diff[1])),
                         a.infra_section, rec_id)
        for ch in got["changes"]:
            print(f"  {ch['key']}: {ch['before']!r} -> {ch['after']!r}", flush=True)
        print(f"infra diff section {got['section']}: {len(got['changes'])} changes", flush=True)
        return 0
    if a.shutter and (a.aperture or a.beyond_lens or a.fill_empty_slot or a.include_aperture or a.exposure or a.exposure_modes):
        sys.exit("memreg_run: --shutter is an electronic-only ShutterSpeed run (never combined with --aperture, "
                 "--exposure, --exposure-modes, --include-aperture, --beyond-lens, or --fill-empty-slot)")
    if a.exposure and (a.aperture or a.beyond_lens or a.fill_empty_slot or a.exposure_modes):
        sys.exit("memreg_run: --exposure cannot be combined with --aperture, --exposure-modes, --beyond-lens, or --fill-empty-slot")
    if a.exposure_modes and (a.aperture or a.look_tabs or a.discover_not_by_file or a.beyond_lens or a.fill_empty_slot or a.include_aperture):
        sys.exit("memreg_run: --exposure-modes cannot be combined with --aperture, --look-tabs, "
                 "--discover-not-by-file, --beyond-lens, --fill-empty-slot, or --include-aperture")
    if a.modes and not a.exposure_modes:
        sys.exit("memreg_run: --modes is used with --exposure-modes")
    if a.include_aperture and not a.exposure:
        sys.exit("memreg_run: --include-aperture is used with --exposure (moves lens aperture blades, ADR 0002)")
    if a.fill_empty_slot and not a.aperture:
        sys.exit("memreg_run: --fill-empty-slot is the aperture run's (the owner's word for it): give it with --aperture")
    if a.beyond_lens and not a.aperture:
        sys.exit("memreg_run: --beyond-lens is the aperture run's: give it with --aperture")
    if (a.exposure or a.exposure_modes) and a.slots is None and explicit_slot is None:
        a.slots = "all"
    root = paths.run_root()
    doc = definitions.with_evidence(read_json(definitions.active()), definitions.active())
    profile = load_profile(doc)
    if explicit_slot is not None and explicit_slot not in profile.slots:
        sys.exit(f"memreg_run: unknown slot {explicit_slot!r} (expected one of {', '.join(profile.slots)})")
    a.slot = explicit_slot or ("1" if "1" in profile.slots else next(iter(profile.slots), "1"))
    memory_row = profile.memory_row
    if a.discover_not_by_file:
        section = section_of(a.slot, profile.slots)
        print(f"--discover-not-by-file: register slot {a.slot} (set{section}), restore start, diff before/reg/restore",
              flush=True)
        if a.list:
            return 0
        if not memory_allowed(a.allow, memory_row) or [x for x in a.allow if not memory_allowed([x], memory_row)]:
            sys.exit(f"memreg_run: {memory_row} is never-open (an action); --discover-not-by-file opens it only with "
                     f"the owner's word, --allow {memory_row!r}, and no other")
        allowed_or_exit(a.allow)
        if run_discover_not_by_file is _REAL_RUN_DISCOVER_NOT_BY_FILE:
            return run_discover_not_by_file(a, doc=doc)
        return run_discover_not_by_file(a)
    if a.look_tabs:
        print("--look-tabs: the memory screen of the family the camera is in (its start file says which), opened from "
              f"{memory_row}; body tabs lit by Right, each measured; MENU out, no Enter on it, nothing registered; the "
              "start file put back and checked")
        if a.list:
            return 0
        if not memory_allowed(a.allow, memory_row) or [x for x in a.allow if not memory_allowed([x], memory_row)]:
            sys.exit(f"memreg_run: {memory_row} is never-open (an action); --look-tabs opens it only with the owner's "
                     f"word, --allow {memory_row!r}, and no other")
        allowed_or_exit(a.allow)
        return look_tabs(a, doc)
    if a.exposure_modes:
        try:
            plan_modes = parse_exposure_modes(a.modes)
            if not a.slots:
                why_unseen = slot_unseen(a.slot, camera=profile.camera, slots=profile.slots)
                if why_unseen:
                    raise ValueError(why_unseen)
                menu = menu_of(profile.slots[a.slot][0])
                if a.in_mode != menu:
                    raise ValueError(f"slot {a.slot!r} is on the {menu} menu: give --in {menu}, not --in {a.in_mode}")
                plan_slots = [a.slot]
            else:
                plan_slots = resolve_target_slots(
                    a.slots, a.slot, a.in_mode, camera=profile.camera, slots=profile.slots,
                )
        except ValueError as e:
            sys.exit(f"memreg_run: {e}")
        print(f"--exposure-modes: modes {plan_modes}, slots {plan_slots} (--in {a.in_mode}); filled slots only",
              flush=True)
        if a.list:
            return 0
        if not memory_allowed(a.allow, memory_row) or [x for x in a.allow if not memory_allowed([x], memory_row)]:
            sys.exit(f"memreg_run: {memory_row} is never-open (an action); --exposure-modes opens it only with "
                     f"the owner's word, --allow {memory_row!r}, and no other")
        return prove_exposure_modes(a, doc, allowed_or_exit(a.allow))
    if a.exposure:
        try:
            plan_slots = resolve_target_slots(
                a.slots, a.slot, a.in_mode, camera=profile.camera, slots=profile.slots,
            )
        except ValueError as e:
            sys.exit(f"memreg_run: {e}")
        live_rec, set_rec, block_bytes = detect_exposure_mirror(doc)
        mode_desc = "ShutterSpeed + FNumber" if a.include_aperture else "ShutterSpeed (electronic-only)"
        print(f"--exposure: {mode_desc}, slots {plan_slots} (mirrors: live 0x{live_rec:04x} <-> set 0x{set_rec:04x}, "
              f"block {block_bytes}B); filled slots only", flush=True)
        if a.list:
            return 0
        if not memory_allowed(a.allow, memory_row) or [x for x in a.allow if not memory_allowed([x], memory_row)]:
            sys.exit(f"memreg_run: {memory_row} is never-open (an action); --exposure opens it only with "
                     f"the owner's word, --allow {memory_row!r}, and no other")
        return prove_exposure(a, doc, allowed_or_exit(a.allow))
    if a.shutter:
        live_rec, set_rec, block_bytes = detect_exposure_mirror(doc)
        if not a.slots:
            section = section_of(a.slot, profile.slots)
            print(f"--shutter: slot {a.slot} (set{section}), electronic-only ShutterSpeed SDK set -> register -> verify "
                  f"mirror (live 0x{live_rec:04x} <-> set{section}:0x{set_rec:04x}, block {block_bytes}B); filled slot only",
                  flush=True)
            if slot_unseen(a.slot, camera=profile.camera, slots=profile.slots):
                sys.exit(f"memreg_run: {slot_unseen(a.slot, camera=profile.camera, slots=profile.slots)}")
            menu = menu_of(profile.slots[a.slot][0])
            if a.in_mode != menu:
                sys.exit(f"memreg_run: slot {a.slot!r} is on the {menu} menu: give --in {menu}, not --in {a.in_mode}")
        else:
            try:
                plan_slots = resolve_target_slots(
                    a.slots, a.slot, a.in_mode, camera=profile.camera, slots=profile.slots,
                )
            except ValueError as e:
                sys.exit(f"memreg_run: {e}")
            print(f"--shutter: slots {plan_slots}, electronic-only ShutterSpeed SDK set -> register -> verify "
                  f"mirror (live 0x{live_rec:04x} <-> set 0x{set_rec:04x}, block {block_bytes}B); filled slots only",
                  flush=True)
        if a.list:
            return 0
        if not memory_allowed(a.allow, memory_row) or [x for x in a.allow if not memory_allowed([x], memory_row)]:
            sys.exit(f"memreg_run: {memory_row} is never-open (an action); --shutter opens it only with "
                     f"the owner's word, --allow {memory_row!r}, and no other")
        return prove_shutter(a, doc, allowed_or_exit(a.allow))
    if a.aperture:
        if not a.slots:
            section = section_of(a.slot, profile.slots)
            print(f"--aperture: slot {a.slot} (set{section}, the {profile.slots[a.slot][0]} memory screen's tab "
                  f"{profile.slots[a.slot][1]}): "
                  "every F-number the attached lens offers (the SDK's list, read "
                  f"at the run's start){f', among {a.values}' if a.values else ''}, each set through the SDK and read "
                  f"back, then the slot registered and a download: {' and '.join(aperture_keys(section, doc))} must hold it; "
                  "the held one last; the live aperture put back and read back; the start file uploaded and checked")
            if slot_unseen(a.slot, camera=profile.camera, slots=profile.slots):
                sys.exit(f"memreg_run: {slot_unseen(a.slot, camera=profile.camera, slots=profile.slots)}")
            menu = menu_of(profile.slots[a.slot][0])
            if a.in_mode != menu:
                sys.exit(f"memreg_run: slot {a.slot!r} is on the {menu} menu: give --in {menu} (the camera switched there, "
                         f"kit/provers/mode_switch.py --keep), not --in {a.in_mode}. Nothing was sent to the camera")
        else:
            try:
                plan_slots = resolve_target_slots(
                    a.slots, a.slot, a.in_mode, camera=profile.camera, slots=profile.slots,
                )
            except ValueError as e:
                sys.exit(f"memreg_run: {e}")
            print(f"--aperture: slots {plan_slots} (--in {a.in_mode}), FNumber SDK set -> register -> verify "
                  "mirror; filled slots only unless --fill-empty-slot")
        if a.fill_empty_slot:
            print(f"--fill-empty-slot: an empty slot is registered for good: {NOT_PUT_BACK} ({FILL_EMPTY_WORD})")
        if a.list:
            return 0
        if not memory_allowed(a.allow, memory_row) or [x for x in a.allow if not memory_allowed([x], memory_row)]:
            sys.exit(f"memreg_run: {memory_row} is never-open (an action); --aperture opens it only with the owner's "
                     f"word, --allow {memory_row!r}, and no other")
        return prove_apertures(a, doc, allowed_or_exit(a.allow))
    unseen_why = slot_unseen(a.slot, camera=profile.camera, slots=profile.slots)
    if profile.slots[a.slot][0] != "Stills" or unseen_why:
        sys.exit(f"memreg_run: the rows' spot check registers Stills slots only (set_twins' rows are the Stills menu's), "
                 f"each seen lit: {unseen_why or f'slot {a.slot!r} is a {profile.slots[a.slot][0]} slot'}")
    camera = definitions.key(doc)
    model_name = profile.model or doc.get("model") or camera.split("_fw")[0]
    if model_name not in NOT_BY_FILE:
        sys.exit(f"memreg_run: which of a {model_name} slot's records no settings file sets is not known (NOT_BY_FILE): "
                 "find them first (register by hand with drive.py, restore, and compare)")
    survey_file = Path(a.survey) if a.survey else set_twins.out_path(root)
    if not survey_file.exists():
        sys.exit(f"memreg_run: no {survey_file}: run kit/tools/set_twins.py --evidenced <run> first "
                 "(the run that registered the slot already, or --evidenced '' for none)")
    survey = read_json(survey_file)
    if survey.get("camera") != camera:
        sys.exit(f"memreg_run: {survey_file} is {survey.get('camera')}'s, not {camera}'s")
    todo = survey_rows(survey, a.rows)
    if a.limit:
        todo = todo[:a.limit]
    section = section_of(a.slot, profile.slots)
    n = survey["counts"]
    print(f"{camera}: {n['twins']} twins: {n['flagged']} flagged in_sets, {n['unflagged']} unflagged (no live setting "
          f"names them: {n['candidates_unflagged']} plain list rows among them), {n['set_only']} set records with no "
          f"live record, {n['set_defined']} set: settings (set_twins, {survey.get('file')})")
    print(f"{len(todo)} rows to change, then slot {a.slot} registered (set{section}); the option of each is chosen again "
          f"from the run's start file (shown: from the survey's file):")
    for i, c in enumerate(todo, 1):
        print(f"  {i:2d}. {' > '.join(c['path'])} [{c['tab']} / {c['group']}, {c['twin']} twin of "
              f"set{section}:{c['record']}]: set {c.get('option')!r}")
    expected = expected_keys(model_name, section)
    print(f"steps: a. register slot {a.slot} ({memory_row}, Enter on the slot, operator-vouched), download A; "
          f"b. set the rows (mode_switch.set_row), download B; c. register slot {a.slot}, download C; d. judge; "
          f"e. restore the start file")
    print(f"the restore check leaves out {', '.join(sorted(expected))}: a registration writes them and no settings file "
          f"sets them; the start file must have slot {a.slot} filled already")
    print(f"results: {paths.shown(root / a.run / 'spotcheck.json')} and {paths.shown(root / a.run / 'proofs.jsonl')}")
    if a.list or not todo:
        return 0
    if not memory_allowed(a.allow, memory_row):
        sys.exit(f"memreg_run: {memory_row} is never-open (an action); a run opens it only with the owner's word, "
                 f"--allow {memory_row!r}")
    others = [x for x in a.allow if not memory_allowed([x], memory_row)]
    if others:
        sys.exit(f"memreg_run: --allow names {others}: this run opens no never-open row but {memory_row}")
    return prove(a, doc, todo, survey, allowed_or_exit(a.allow))


if __name__ == "__main__":
    sys.exit(main())

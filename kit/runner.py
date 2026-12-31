"""What the kit's runners share beyond camkit: the page scan loaded, a JSON file written whole, a proof's changes as the
proofs file holds them, and a session with the camera that always ends restoring its start file (docs/decisions/0015).

    add_scan_argument(ap)                         --scan as every runner takes it (LATEST_SCAN with mode=: the camera's
                                                  latest whole page scan made in that shooting mode, latest_scan)
    cycle, model = load_scan(a.scan)              the page scan's Down cycle, each position's screen read by today's
                                                  reader, and its page model, for camkit.crawl and crawl_run.go_to
    menu_from_shooting(cam); scan_position(...)   MENU (again if it went unanswered), and where the menu opened
    read_json(path); write_json(path, obj)        a JSON file read and closed; replaced whole (a crash leaves the old)
    lines, unread = read_frames(frames)           OCR of a batch that names each frame it could not read, never stops
    changes_of(camset.diff(a, b))                 [{"key", "before", "after"}] for a proof line
    end_session(link, eyes, start, why)           the shooting screen, then camkit.session.finish; when the shooting
                                                  screen does not come, the restore is still tried
    with prover_session(run, eyes) as s: ...      a runner's whole session: the start download, a LiveCamera (s.cam),
                                                  the body, and the end above, the restore checked (s.restored); its
                                                  hooks for a walker's or a tool's own way (reach, readers, camera...)
    start = session_start(link, eyes)             its start alone, for a runner that writes the rest of its session
                                                  around it (drive, crawl_run, prove_run): the shooting screen, the
                                                  start download, the menu's lock waited out; restart_watched(ending,
                                                  eyes), the eyes its restore check then watches the restart with
    sys.exit(EXIT_UNRESTORED)                     a runner's exit when the camera is not known to be as its start file
    with restoring(): ...                         a restore that raises is said and exits EXIT_UNRESTORED
    add_network_argument(ap)                      --network: the Wi-Fi and Bluetooth rows a dated owner decision names
    rows, options, words = network_decided_or_exit(run)   those rows ({row: date}) and the options they let the kit
                                                  choose, from the reviewed scope, or a stop before anything connects;
                                                  the words for a proof's allowance (camkit.vlm.LOCAL_ONLY set)
    network_values(rows, model)                   the values the page model and the definition know for those rows
    network_readings(rows, model)                 every reading the page model keeps of each such row, and its page's group
                                                  (an icon of the page glued on); label_readings(model), every label and
                                                  reading of a row the kit knows (safety.other_label)
    known_labels(model); known_values(model)      the menu's row labels, never an option or a value, and the values, for
                                                  what a --network run keeps of a screen it withholds; row_values(model),
                                                  the values by row label (every reading of it); defined_values(), the
                                                  definition's alone, for a withheld list's option names
    known_groups(model)                           the menu's group names, for safety.group_refused
    add_owner_argument(ap)                        --owner, drive.py's alone: a row a dated owner decision names
    rows = owner_decided_or_exit(model)           those rows ({entry: info}: camkit.safety.owner_decided), or a stop
                                                  before anything connects (camkit.vlm.LOCAL_ONLY set)
    sys.exit(EXIT_RESTORE_BY_HAND)                a run's exit when its last press, an owner decision's "link_loss",
                                                  may have dropped the link, or its restore did not check out after
                                                  it, or the owner cleared a screen no restore may go over
                                                  (hold_for_owner): the start file goes back by hand (camkit.runs)
    sys.exit(EXIT_NOT_CONFIRMED)                  a run's exit when that press brought up the row's own question,
                                                  cancelled with MENU and restored: nothing confirmed
    sys.exit(EXIT_REFUSED)                        a run's exit when a refusal stopped its work part way, its start
                                                  file restored and checked (kit/crawl_run.py); EXIT_INCOMPLETE, when
                                                  anything else did

Only camkit is imported at the top: crawl_run imports this, and prove_run's parts import crawl_run, so the prover's
own pieces (to_shooting) are imported where they are used.
"""
import contextlib
import contextvars
import functools
import json
import os
import re
import stat
import sys
import tempfile
import time
from dataclasses import dataclass
from pathlib import Path

from camkit import KIT
from camkit import link as camlink
from camkit import atomic, budget, live, safety, screen, session
from camkit.start import kit_command, quoted
from camkit.frames import eyes_default, load
from camkit.link import Disconnected, Link, StopRequested
from camkit.live import LiveCamera, body_of, close, lit_text, lone_of, text_of, withheld_on
from camkit.runs import RESTORE_BY_HAND, clear_restore_by_hand, mark_restore_by_hand
from camkit.vlm import check_readers
from camkit.screen import same_position
# A runner's exit status when the camera is not known to be as its start file at the end: the restore did not check
# out, the last download was refused so nothing was restored, or the restore itself failed (restoring). kit/tools/
# chain.py stops the chain after a step that exits with it, as after a failed upload; both take it from
# kit/exit_status.py, which imports nothing
from exit_status import (EXIT_INCOMPLETE, EXIT_NOT_CONFIRMED, EXIT_REFUSED, EXIT_RESTORE_BY_HAND,  # noqa: F401
                         EXIT_UNRESTORED)    # the runners import them here

SETTLE_S = 5.0          # the longest wait after the start download (all of it where the lock's end cannot be watched)


def _read_umask() -> int:
    """The process's umask, read once when this module is imported, before any runner starts a thread (the link's
    reader, a reader pool): the standard library reads it only by setting it, which for that instant would loosen the
    mode of a file another thread creates."""
    mask = os.umask(0o077)
    os.umask(mask)
    return mask


_UMASK = _read_umask()


LATEST_SCAN = "latest"          # --scan's default where a runner names no scan of its own: latest_scan()
# The menus differ per shooting mode (Movie and S&Q have menus of their own, and the pages differ), so a page scan
# records the mode it was made in, in SCAN_MODE_FILE beside its model.json: {"mode": one of SCAN_MODES}, written by
# kit/page_scan.py --mode, or for a scan made by kit/page_model.py --mode (record_mode). A runner
# takes by default only the latest scan of the mode it works in (latest_scan), and a scan that records no mode never
# (no mode is guessed from a folder's name): driving a camera by another mode's menu map presses keys on rows that
# are not where the map says. SCAN_MODES are the Still/Movie/S&Q switch's positions, as the proofs' contexts and kit/
# tools/menu_tree.py --mode name them; Shoot Mode's families (kit/provers/shootmode_run.py's FAMILIES) S&Q Motion and
# Time-lapse are both the switch's S&Q, one menu (S&Q Shoot Mode chooses between them inside it)
SCAN_MODES = ("Stills", "Movie", "S&Q")
SCAN_MODE_FILE = "scan_mode.json"
SWITCH_KEPT = "mode_switch.json"   # in a run folder: kit/provers/mode_switch.py --keep's switch, waiting for --restore
# A scan is taken by default only once it is whole (scan_unready): kit/page_scan.py records its mode with "lap":
# LAP_SCANNING before its first press and LAP_WHOLE once it has written a full lap (mark_lap_whole), and its page model
# (model.json, kit/page_model.py) must be newer than that lap. A record without "lap" was written by kit/page_model.py
# --mode for a scan made, which it takes only for a folder holding a whole lap.
LAP_SCANNING, LAP_WHOLE = "scanning", "whole"
# Intelligent Auto's menu is not known to be P/A/S/M's: no scan of it has been made on any body yet, Flash Mode
# offers options there no other mode offers, and a page whose row count differs is a page no other scan knows (the
# page counter is part of every page's key). So a scan made while the kit's own record says the camera was left in
# Intelligent Auto (a kept kit/provers/mode_switch.py switch, copied into the scan's record as "switch") is that
# menu's scan: taken by default only while such a switch waits, and never for a camera in P, A, S or M (is_auto).
AUTO = "Intelligent Auto"


def scan_mode(word) -> str:
    """A shooting mode as SCAN_MODES spells it, from any case or Shoot Mode's own family name ("stills", "movie",
    "S&Q Motion", "Time-lapse": S&Q); ValueError for any other word (argparse says it for a type=)."""
    w = " ".join(str(word or "").split()).lower()
    w = {"still": "stills", "s&q motion": "s&q", "time-lapse": "s&q", "timelapse": "s&q"}.get(w, w)
    for m in SCAN_MODES:
        if m.lower() == w:
            return m
    raise ValueError(f"{word!r} is no shooting mode a page scan is made in: one of {', '.join(SCAN_MODES)}")


scan_mode.__name__ = "shooting mode"          # argparse's word for a refused value: "invalid shooting mode value"


# A page scan matches only frames from the eyes it was made with (page keys and signatures differ between the capture
# dongle's picture and the camera's own), so a scan records its eyes too (kit/page_scan.py: "eyes" in SCAN_MODE_FILE),
# a runner takes by default only the latest scan of the eyes it sees with (latest_scan), and a named scan of other eyes
# stops before the link opens (scan_dir). A scan made records none: taken as before, said once
EYES = ("hdmi", "osd")
EYES_SAID = {"hdmi": "HDMI eyes (the capture dongle)", "osd": "OSD eyes (the camera's own picture through the link)"}


def current_eyes() -> str:
    """The eyes this run sees the camera with, by camkit.frames.eyes_from_config's own rule (CAMSET_EYES, else
    private/config.json's "eyes", eyes_default): "osd" or "hdmi"."""
    return "osd" if str(os.environ.get("CAMSET_EYES") or eyes_default()).strip().lower() in ("osd", "osd-all") else "hdmi"


def recorded_eyes(scan) -> str | None:
    """The eyes a page scan was made with, as it recorded them (SCAN_MODE_FILE's "eyes"); None for a scan that records
    none (every scan made) or names no eyes of EYES."""
    eyes = scan_record(scan).get("eyes")
    return eyes if eyes in EYES else None


def recorded_mode(scan) -> str | None:
    """The shooting mode a page scan was made in, as it recorded it (SCAN_MODE_FILE); None when it records none (every
    scan made) or its file names no mode of SCAN_MODES."""
    try:
        return scan_mode(read_json(Path(scan) / SCAN_MODE_FILE).get("mode"))
    except (OSError, ValueError, AttributeError):
        return None


def scan_record(scan) -> dict:
    """A page scan's SCAN_MODE_FILE as it is ({} when it has none or it cannot be read)."""
    try:
        got = read_json(Path(scan) / SCAN_MODE_FILE)
    except (OSError, ValueError):
        return {}
    return got if isinstance(got, dict) else {}


def record_mode(scan, mode, scanning: bool = False, switch: dict | None = None, eyes: str | None = None) -> str:
    """The shooting mode a page scan was made in written into its SCAN_MODE_FILE. scanning (kit/page_scan.py --mode,
    before its first press): {"mode", "lap": LAP_SCANNING, "started"}, the eyes it scans with ("eyes", EYES) and the
    waiting switch the scan was made under ("switch", switch_for_scan), so the scan is no default until its lap is
    whole (mark_lap_whole, scan_unready); a scan again into the same folder starts the record afresh. Else
    (kit/page_model.py --mode, for a scan made before scans recorded it) {"mode"} alone, with "eyes" where given, and a
    scan that records that mode already keeps its record as it is. A scan that records another mode keeps it:
    ValueError (a scan is made in one mode)."""
    eyes = {"eyes": eyes} if eyes in EYES else {}
    mode, f = scan_mode(mode), Path(scan) / SCAN_MODE_FILE
    if f.exists() and recorded_mode(scan) != mode:
        from camkit import paths
        had = recorded_mode(scan)
        raise ValueError(f"the page scan {Path(scan).name} records {f'{had} mode' if had else 'a mode no kit reads'} "
                         f"already ({paths.shown(f)}), not {mode}: a scan is made in one mode. If that file is wrong, "
                         "delete it by hand and record the mode again.")
    if scanning:
        write_json(f, {"mode": mode, "lap": LAP_SCANNING, "started": time.strftime("%Y-%m-%d %H:%M:%S"),
                       SCAN_ID: new_scan_id(), **eyes, **({"switch": switch} if switch else {})}, indent=1)
    elif not f.exists():
        write_json(f, {"mode": mode, **eyes}, indent=1)
    return mode


# a scan's own id (kit/page_scan.py): written into its record (SCAN_MODE_FILE) before its first press and into each of
# its records in scan.jsonl, so a scan made again in the same folder writes its lap from its own records only
# (page_scan.write_cycle); the record keeps which scan the lap is ("lap_of", mark_lap_whole) and which lap the page
# model was built from ("model_of", kit/page_model.py: record_model), which scan_unready compares instead of file times
SCAN_ID = "scan_id"


def new_scan_id() -> str:
    """A new scan's id: its start time and a random part, unique for every scan of a folder."""
    import secrets
    return f"{time.strftime('%Y%m%d-%H%M%S')}-{secrets.token_hex(3)}"


def mark_lap_whole(scan, scan_id: str | None = None) -> None:
    """The scan's record marked LAP_WHOLE once kit/page_scan.py has written its full lap (scan_rekeyed.json), with the
    id of the scan the lap is ("lap_of"): from then on it is taken by default as soon as its page model is built from
    that lap (scan_unready)."""
    got = scan_record(scan)
    if got.get("lap") == LAP_SCANNING:
        write_json(Path(scan) / SCAN_MODE_FILE, {**got, "lap": LAP_WHOLE,
                                                 "lap_written": time.strftime("%Y-%m-%d %H:%M:%S"),
                                                 **({"lap_of": scan_id} if scan_id else {})}, indent=1)


def record_model(scan, lap: list) -> None:
    """Which lap the page model kit/page_model.py just built is of ("model_of": the scan id its records carry), in the
    scan's record, when the scan has a record and the lap carries an id (a scan made); else nothing."""
    got = scan_record(scan)
    lap_id = next((r.get("scan") for r in lap if isinstance(r, dict) and r.get("scan")), None)
    if got and lap_id:
        write_json(Path(scan) / SCAN_MODE_FILE, {**got, "model_of": lap_id}, indent=1)


def is_auto(switch) -> bool:
    """A kept mode_switch record (or the copy a scan keeps of one) that left the camera in Intelligent Auto: --to Auto,
    a family with --mode Auto, or the title Shoot Mode named when the switch chose (a family's remembered mode)."""
    if not isinstance(switch, dict):
        return False
    return switch.get("to") == "Auto" or switch.get("mode") == "Auto" or \
        " ".join(str(switch.get("title") or "").split()).lower() == AUTO.lower()


def scan_auto(scan) -> bool:
    """The page scan was made while the kit's record said the camera was left in Intelligent Auto (AUTO)."""
    return is_auto(scan_record(scan).get("switch"))


def scan_unready(scan) -> str | None:
    """Why a page scan that records its mode is not taken by default, in words, or None when it is whole: a scan that
    began and has not written its full lap since (LAP_SCANNING: stopped early, or scanning now), or a page model not
    built from its lap (a lap written again, and kit/page_model.py not run since). A record that says which scan the lap
    is ("lap_of") is judged by which lap the model was built from ("model_of", record_model), whatever the file times
    (runs/ copied without them); an older record by the files' times, the model newer than the lap."""
    got = scan_record(scan)
    if got.get("lap") == LAP_SCANNING:
        return "its scan has not finished a lap"
    d = Path(scan)
    if got.get("lap_of"):
        if not ((d / "model.json").is_file() and (d / "scan_rekeyed.json").is_file()):
            return "it has no lap or no page model"
        if got.get("model_of") != got["lap_of"]:
            return "its page model is older than its lap"
        return None
    try:
        if (d / "model.json").stat().st_mtime < (d / "scan_rekeyed.json").stat().st_mtime:
            return "its page model is older than its lap"
    except OSError:
        return "it has no lap or no page model"
    return None


def lap_time(scan) -> float:
    """When a page scan's lap was written: its record's "lap_written" (mark_lap_whole, local time), which a copy or a
    restore of the folder keeps; else, for a scan that records none, its lap file's time (scan_rekeyed.json)."""
    written = scan_record(scan).get("lap_written")
    if isinstance(written, str):
        try:
            return time.mktime(time.strptime(written, "%Y-%m-%d %H:%M:%S"))
        except (ValueError, OverflowError):
            pass
    return (Path(scan) / "scan_rekeyed.json").stat().st_mtime


def page_scans(root: Path | None = None) -> list[Path]:
    """The camera's page scans, the oldest lap first (lap_time: the record's "lap_written", else the lap file's time):
    of the folders in its runs (runs/<model>_fw<fw>/, or root), those that hold a whole lap (scan_rekeyed.json,
    kit/page_scan.py) and its page model (model.json, kit/page_model.py), which load_scan both reads. No folder name is
    assumed: each camera's scans are named as its mapper ran them."""
    from camkit import paths
    root = Path(root) if root is not None else paths.run_root(required=False)
    if root is None or not root.is_dir():
        return []
    got = [d for d in root.iterdir() if (d / "scan_rekeyed.json").is_file() and (d / "model.json").is_file()]
    return sorted(got, key=lambda d: (lap_time(d), d.name))


def latest_scan(mode, root: Path | None = None, auto: bool = False, eyes: str | None = None) -> Path | None:
    """The camera's latest page scan made in shooting mode `mode` (scan_mode) with this run's eyes (`eyes`, else
    current_eyes): of its page scans that record that mode (recorded_mode), record those eyes or none (recorded_eyes: a
    scan made before scans recorded them) and are whole (scan_unready), the one whose lap was written last; None when
    there is none. A scan that records no mode or other eyes, one whose scan did not finish its lap and one whose page
    model is older than its lap are never taken. auto: the scans made in Intelligent Auto (scan_auto) instead of the
    others (AUTO)."""
    mode, eyes = scan_mode(mode), eyes or current_eyes()
    return next((d for d in reversed(page_scans(root))
                 if recorded_mode(d) == mode and recorded_eyes(d) in (None, eyes) and scan_auto(d) == auto
                 and scan_unready(d) is None), None)


def _switches(root: Path | None = None) -> list:
    """[(the record's file, the record as read ({} unread), the shooting mode it left the camera in or None)] for each
    kept switch of the camera's runs (switch_waiting)."""
    from camkit import paths
    root = Path(root) if root is not None else paths.run_root(required=False)
    if root is None or not root.is_dir():
        return []
    out = []
    for f in sorted(root.glob(f"*/{SWITCH_KEPT}")):
        try:
            kept = read_json(f)
        except (OSError, ValueError):
            kept = {}
        kept = kept if isinstance(kept, dict) else {}
        out.append((f, kept, switch_left(kept)))
    return out


def switch_left(kept: dict) -> str | None:
    """The shooting mode a kept switch record left the camera in: its "scan_mode" (a record made),
    else its "to" (a family's name, or P/A/S/M/Auto: Stills); None for a record that names no mode."""
    to = kept.get("scan_mode") or kept.get("to") if isinstance(kept, dict) else None
    try:
        return scan_mode(to)
    except ValueError:
        return "Stills" if to else None


def switch_waiting(root: Path | None = None) -> list:
    """[(run folder, the shooting mode the camera was left in)] for each switch kit/provers/mode_switch.py --keep made
    and --restore has not undone (SWITCH_KEPT in a run folder of the camera's runs): the kit's own record of a camera
    left in another mode, read from the files, never from the camera. The record's "scan_mode" says it; an older
    record's "to" is a family (Movie, S&Q Motion, ...) or a stills exposure mode (P, A, S, M, Auto: Stills), as
    mode_switch takes --to."""
    return [(f.parent, left) for f, _, left in _switches(root)]


def waiting_auto(mode: str, root: Path | None = None) -> bool:
    """A kept switch left the camera in `mode` and in Intelligent Auto (is_auto), by the kit's own record."""
    return any(left == mode and is_auto(kept) for _, kept, left in _switches(root))


def switch_for_scan(mode: str, root: Path | None = None) -> dict | None:
    """What a page scan made now keeps of the switch the camera was left by in `mode` (its run, --to, --mode, the
    title chosen, its time), for scan_auto; None when no switch waits in that mode. The start file's path is not
    copied."""
    for f, kept, left in _switches(root):
        if left == mode:
            return {"run": f.parent.name, **{k: kept[k] for k in ("to", "mode", "title", "t") if kept.get(k)}}
    return None


# the stills exposure modes kit/provers/mode_switch.py --to (and a family's --mode) takes, as its MODES spells them;
# Intelligent Auto ("Auto") is the last of SHOWN_EXPOSURES
EXPOSURE_MODES = ("P", "A", "S", "M")
# what kit/provers/mode_switch.py --forget --shows takes: the shooting mode the camera's screen shows now, its family
# first (SHOWN_MODES: a Still/Movie/S&Q position, SCAN_MODES; Shoot Mode's family names, S&Q Motion and Time-lapse, are
# S&Q), then, as a second word when the screen shows one, the exposure mode (SHOWN_EXPOSURES: the screen's letter, or
# Intelligent Auto, which a switch can leave the camera in within Stills or Movie, is_auto): "Movie", "Stills M",
# "Movie Auto". A letter alone is refused: Movie's and S&Q's screens show an exposure letter too, so "M" or "S" does
# not say which family the camera is in
SHOWN_MODES = SCAN_MODES
SHOWN_EXPOSURES = (*EXPOSURE_MODES, "Auto")
EXPOSURE_NAMES = {"program auto": "P", "aperture priority": "A", "shutter priority": "S", "manual exposure": "M",
                  "auto": "Auto", "intelligent auto": "Auto"}


def exposure_mode(word) -> str | None:
    """An exposure mode as SHOWN_EXPOSURES spells it, from its letter or its name in any case; None for any other
    word."""
    w = " ".join(str(word or "").split()).lower()
    return next((m for m in EXPOSURE_MODES if w == m.lower()), None) or EXPOSURE_NAMES.get(w)


def shown_mode(word) -> str:
    """--shows: what the camera's screen shows, the family first (scan_mode's words) and the exposure mode as a second
    word when it is said ("Stills", "Stills M", "Movie Auto", "S&Q Motion S"), as "<family>" or "<family> <exposure>";
    ValueError in plain words for an exposure mode alone (its family first) or a word it does not know."""
    w = " ".join(str(word or "").split()).lower()
    alone = exposure_mode(w)
    if alone:
        raise ValueError(f"{word!r} is an exposure mode alone, and Movie's and S&Q's screens show an exposure letter "
                         f"too: say the family first, as the camera's screen shows it, then the exposure mode, as in "
                         f"\"Stills {alone}\" or \"Movie {alone}\" ({', '.join(SHOWN_MODES)}; then "
                         f"{', '.join(SHOWN_EXPOSURES)})")
    try:
        return scan_mode(w)
    except ValueError:
        pass
    for spelling in sorted([*(m.lower() for m in EXPOSURE_MODES), *EXPOSURE_NAMES], key=len, reverse=True):
        if w.endswith(" " + spelling):
            try:
                return f"{scan_mode(w[:-len(spelling) - 1])} {exposure_mode(spelling)}"
            except ValueError:
                continue
    raise ValueError(f"{word!r}: say what the camera's screen shows, the shooting mode ({', '.join(SHOWN_MODES)}) and, "
                     f"when the screen shows one, the exposure mode after it ({', '.join(SHOWN_EXPOSURES)}), as in "
                     "Movie, \"Stills M\" or \"Movie Auto\"")


def shown_parts(shows: str) -> tuple:
    """(family, exposure mode or None) of what --shows said (shown_mode)."""
    family, _, exposure = shown_mode(shows).partition(" ")
    return family, exposure or None


def switch_from(kept: dict) -> str:
    """The shooting mode a kept switch started from: its record's "from", else Stills, the mode an
    older switch navigated by default (mode_switch.py --in)."""
    try:
        return scan_mode(kept.get("from") or "Stills")
    except ValueError:
        return "Stills"


def switch_target(kept: dict) -> tuple:
    """(family, exposure mode) a kept switch went to, as shown_parts spells them, each None when its record does not
    say it or says it in words the kit does not know: its --to a family (with --mode its exposure mode) or a stills
    exposure mode (Stills), Intelligent Auto when the switch chose it (is_auto)."""
    to, mode = kept.get("to"), kept.get("mode")
    try:
        family = scan_mode(to) if to else None
    except ValueError:
        family = None
    exposure = exposure_mode(mode) if mode else None
    if family is None and exposure_mode(to):
        family, exposure = "Stills", exposure_mode(to)
    if exposure is None and is_auto(kept):
        exposure = "Auto"
    return family, exposure


def forget_refused(kept: dict, shows: str, left: str | None) -> str | None:
    """Why --forget --shows `shows` must not forget the kept switch `kept` (which left the camera in `left`), in words,
    or None. `shows` is the family the screen shows, maybe with its exposure mode (shown_mode; an exposure mode alone is
    refused there): a family is compared always, an exposure mode only when both the record and the claim name one.
    Refused: an empty or unreadable record (it says nothing to check the screen against); the screen shows only Stills
    for a switch to a stills exposure mode (the letter tells); the screen shows where the switch went, its family and
    (when both say one) its exposure mode, Intelligent Auto when the switch chose it (is_auto); the screen shows the
    family the switch went to, and that is not the family it started from, whatever its exposure mode; or, for a
    record that does not say where it started (no "from", older records), the screen shows the very family it went to
    and no other exposure mode than the record's. In each the switch may still be in effect, and --restore is what puts
    the camera back."""
    if not kept:
        return ("the record is empty or cannot be read, so nothing says which mode the switch left the camera in")
    start = switch_from(kept)
    family, exposure = shown_parts(shows)
    shows = shown_mode(shows)
    to_family, to_exposure = switch_target(kept)
    differs = exposure is not None and to_exposure is not None and exposure != to_exposure
    within = exposure_mode(kept.get("to"))
    if family == "Stills" and exposure is None and within and not kept.get("mode"):
        return (f"the screen shows Stills, and this switch went to {within} within Stills: say the exposure mode the "
                "screen shows too (\"Stills P\", \"Stills A\", \"Stills S\", \"Stills M\" or \"Stills Auto\")")
    if to_family is not None and family == to_family and not differs:
        return f"the screen shows {shows}, where this switch left the camera"
    if left and family == left and left != start:
        return f"the screen shows {shows}, the mode this switch went to from {start}"
    if left and family == left and not kept.get("from") and not differs:
        return (f"the screen shows {shows}, the mode this switch went to, and its record (made before records said "
                "where a switch started) does not say it started there")
    return None


def switch_advice(record: Path, kept: dict | None = None, left: str | None = None) -> str:
    """What to do about a kept switch the kit stops on, in this order: first look at the camera's screen (or ask its
    owner) which mode it shows; when the camera has been put back since by another way, the record is stale, and
    kit/provers/mode_switch.py --forget --shows <that mode> only renames it (refused while the screen shows the mode
    the switch went to, forget_refused); only when the camera is still where the switch left it, --restore, with what
    that uploads (the run's start file: every setting goes back to what it was before the switch, and whatever was
    changed on the camera since is undone)."""
    if kept is None:
        try:
            kept = read_json(record)
        except (OSError, ValueError):
            kept = {}
    kept = kept if isinstance(kept, dict) else {}
    run = record.parent.name
    when = kept.get("t") or time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(record.stat().st_mtime))
    start = Path(str(kept.get("start") or "")).name or "its start file"
    where = f"{left} mode" if left else "the mode it names"
    return (f"The record was made {when}, by a switch to {kept.get('to') or 'a mode it does not name'}"
            f"{' (' + kept['title'] + ')' if kept.get('title') else ''} from {switch_from(kept)} mode.\n"
            "First look at the camera's screen (or ask its owner) which mode it shows now: "
            f"{', '.join(SHOWN_MODES[:-1])} or {SHOWN_MODES[-1]}, and the exposure mode when it shows one "
            f"({', '.join(SHOWN_EXPOSURES[:-1])} or {SHOWN_EXPOSURES[-1]}, Intelligent Auto).\n"
            "If the camera has been put back since (by hand, or by a later session's restore), this record is stale: "
            "remove it, saying what the screen shows, with\n"
            f"  {kit_command('kit/provers/mode_switch.py', '--forget', '--shows')} <the mode it shows> "
            f"--run {quoted(run)}\n"
            "the family first and the exposure mode after it when you say one (--shows Movie, --shows \"Stills M\"); "
            "it only renames the record and sends nothing to the camera (it refuses while the screen shows the "
            "mode the switch went to).\n"
            f"Only if the camera is still in {where}, put it back with\n"
            f"  {kit_command('kit/provers/mode_switch.py', '--restore', '--run', run)}\n"
            f"Mind what that does: it uploads {start}, the settings file downloaded just before the switch, so every "
            "setting goes back to what it was then, and whatever was changed on the camera since is undone.")


# The screens the stale-switch probe (try_clear_stale_switches) takes its one download on, by the kind the screen
# reads as (Link.read_screen, camkit.session's vocabulary): the shooting screen and a menu, where a settings download
# is safe (the download closes a menu itself, camkit.session; the camera refuses it in Playback, and over a dialog or
# a question it can answer it, hold_for_owner). Any other screen, or one that cannot be read, asks no download at
# all: the record stays and the refusal stands. No key is pressed to get a better screen, not even MENU.
PROBE_DOWNLOAD_ON = ("shooting", "menu")

# What the probe (try_clear_stale_switches) tells the refusal's words (refuse_switched) of its contact with the
# camera, by how far it got: "" (its link never opened: nothing reached the camera), "opened" (the link opened and
# the screen was read, and that screen asked no download), "asked" (one download was asked for and failed),
# "downloaded" (one read-only download came back). After contact the refusal never claims nothing was sent: what a
# run did with the camera is said, as decision 15's culture has it.
PROBE_SAID = {
    "": "Nothing was sent to the camera.",
    "opened": ("The kit opened the camera's link to check this record and read its screen first: a settings "
               "download goes only on the shooting screen or a menu, and this screen was neither (or could not be "
               "read), so none was asked for. Nothing was changed on the camera."),
    "asked": ("The kit opened the camera's link to check this record and asked for one read-only settings download; "
              "the download failed, so nothing was checked. Nothing was changed on the camera."),
    "downloaded": ("The kit opened the camera's link to check this record and took one read-only settings download; "
                   "it did not prove the record stale. Nothing was changed on the camera."),
}


def try_clear_stale_switches(mode: str, root: Path | None = None) -> tuple:
    """Before refusing a run for a kept switch, try to prove each waiting record stale with a fresh read-only
    download, as kit/tools/chain.py's clear_stale_switches proves them with its end file. Opens the link only where
    a record waits, reads the screen first (Link.read_screen) and downloads one settings file only on a screen that
    allows it (PROBE_DOWNLOAD_ON); the mode the download shows is read with camkit.live_modes' Reader on the camera
    file's live_mode, exactly as chain.py reads it, so a file that does not check out gives no mode and every record
    stays (fail closed). forget_refused then judges each waiting record whose left != mode: one it returns None for
    (provably stale) is renamed with a forgotten block (the same shape chain.py writes); any failure (link open,
    screen, download, camera data missing, live_mode absent, record unreadable/empty, inference empty,
    forget_refused refusal or exception) leaves that record in place. No key is pressed, not even MENU, and nothing
    but the one download is asked: no upload, no property set, no release, no LUT.
    The probe is a run of its own (a "probe_stale_switch-" folder under the camera's runs) and its evidence is kept
    as every run's (decision 15): its events.jsonl says what it asked and saw, and the download stays in its dat/
    folder. Returns (cleared, saw): cleared is True only when no waiting record remains; saw says how far the probe
    got with the camera ("", "opened", "asked" or "downloaded": PROBE_SAID), for refuse_switched's honest words.
    The owner's STOP is honoured at two checks and never swallowed: before the link opens, and again the moment
    the download is back — a stop asked while the link is open (its file, or a signal the link caught) raises
    StopRequested before anything is inferred, renamed or returned, since the probe sends reads alone, which
    link._guard's STOP check does not refuse, and its run leaves _RUNS with the link's close."""
    from camkit import paths
    root = Path(root) if root is not None else paths.run_root(required=False)
    waiting = [(f, kept, left) for f, kept, left in _switches(root) if left != mode]
    if not waiting:
        return False, ""
    import shutil
    from camkit import camset, definitions, live_modes
    from camkit.runs import Run
    saw = ""
    try:
        run = Run(f"probe_stale_switch-{time.strftime('%Y%m%d-%H%M%S')}", root=root)
        run.log("stale_probe", mode=mode, waiting=[f.parent.name for f, _, _ in waiting])
        if run.stop_requested():
            raise StopRequested(run.stop_reason())
        with Link(run) as link:
            saw = "opened"
            kind = None
            read = getattr(link, "read_screen", None)
            if callable(read):
                with contextlib.suppress(Exception):
                    kind = read()
            run.log("stale_probe_screen", screen=kind)
            if kind in PROBE_DOWNLOAD_ON:
                saw = "asked"
                downloaded = Path(link.download("probe"))
                saw = "downloaded"
                if run.stop_requested():
                    # a stop asked while the link is open (one Ctrl-C, decision 15, or a STOP file written
                    # mid-probe): every command the probe sends is a read, which link._guard's STOP check does
                    # not refuse, so the probe honours the stop itself, here, the moment its download is back:
                    # nothing is inferred, renamed or judged after it, and the StopRequested reaches the outer
                    # run, whose own stop path cancels and restores (the probe's run leaves _RUNS with the
                    # link's close, and the request would be lost with it)
                    run.log("stale_probe_stopped", why=run.stop_reason())
                    raise StopRequested(run.stop_reason())
                if downloaded.parent != run.dat:
                    # a link that saved the download elsewhere (a test's stand-in): the run keeps a copy of its own,
                    # so its evidence is whole whatever link answered it
                    kept_as = run.dat / f"{run.dat_name('probe')}.DAT"
                    shutil.copy2(downloaded, kept_as)
                    run.log("stale_probe_download_kept", file=kept_as.name)
                inferred = None
                try:
                    cs = camset.read(downloaded)
                    cam_file = definitions.camera_file(paths.key(cs.model, cs.firmware))
                    if cam_file.is_file():
                        cam_data = json.loads(cam_file.read_text(encoding="utf-8"))
                        live_mode = cam_data.get("live_mode") if isinstance(cam_data, dict) else None
                        inferred = live_modes.Reader(live_mode, None).mode(downloaded)
                except (OSError, ValueError):
                    inferred = None               # a file that does not check out, or no camera data: no mode
                run.log("stale_probe_mode", shows=inferred, file=downloaded.name)
                if inferred:
                    said = f"a read-only probe download showed the camera in {inferred} mode"
                    for f, kept, left in waiting:
                        if not kept:
                            run.log("stale_probe_record", record=f.parent.name,
                                    kept="the record is empty or cannot be read")
                            continue
                        try:
                            why = forget_refused(kept, inferred, left)
                        except ValueError as e:   # a mode shown in words the kit does not know (chain.py's idiom)
                            why = str(e)
                        if why is not None:
                            run.log("stale_probe_record", record=f.parent.name, kept=why)
                            continue
                        target = f.with_name(f"{f.stem}.forgotten-{time.strftime('%Y%m%d-%H%M%S')}{f.suffix}")
                        write_json(target, {**kept, "forgotten": {
                            "shows": inferred, "t": time.strftime("%Y-%m-%d %H:%M:%S"), "said": said}}, indent=1)
                        f.unlink()
                        run.log("stale_probe_cleared", record=f.parent.name, forgotten=target.name)
            if run.stop_requested():
                # a stop asked during the local work above (no camera command follows to notice it): honour it
                # before the verdict, so the outer run never proceeds on a stop the probe's run would take with it
                run.log("stale_probe_stopped", why=run.stop_reason())
                raise StopRequested(run.stop_reason())
        return not any(left != mode for _, _, left in _switches(root)), saw
    except (StopRequested, KeyboardInterrupt):
        raise                                   # the owner's STOP and Ctrl-C are the owner's: never swallowed here
    except BaseException:
        return False, saw                       # fail closed: any other failure (no config, which is a SystemExit,
                                                # no link, no screen, no read, no parse) keeps every record and
                                                # refuses as before


def refuse_switched(mode: str, root: Path | None = None) -> None:
    """Stops, in plain words and before anything is sent, a run that works in `mode` while the kit's own record says
    the camera was left in another (switch_waiting), saying what to do (switch_advice). Before refusing, a read-only
    probe (try_clear_stale_switches) may clear records a fresh download proves stale; when every waiting record is
    cleared, the run proceeds. What the probe did with the camera is said honestly (PROBE_SAID): "nothing was sent"
    only where its link never opened. The camera's own Still/Movie/S&Q switch, turned by hand, is not seen here: the
    session reads no mode from the camera at its start."""
    cleared, saw = try_clear_stale_switches(mode, root)
    if cleared:
        return
    from camkit import paths
    for f, kept, left in _switches(root):
        if left != mode:
            where = f"{left} mode" if left else "a mode its record does not name"
            sys.exit(f"A mode switch is waiting in {paths.shown(f)}: kit/provers/mode_switch.py left the camera in "
                     f"{where}, and this run works in {mode} mode. {PROBE_SAID[saw]}\n"
                     f"{switch_advice(f, kept, left)}\n"
                     f"Or run this in {left or 'that'} mode with that mode's page scan.")


class ScanArg(str):
    """--scan's value: a page scan's folder, or LATEST_SCAN, with the shooting mode the runner works in (mode; None
    for a runner that names none), which scan_dir takes the scan by and checks a named scan against."""
    mode = None


def scan_arg(given, mode=None) -> str:
    """--scan's type=: LATEST_SCAN stays as it is, for scan_dir to find when the scan is read (a runner's own refusals
    come first, and a run that reads no scan needs none); any other name is a run in the camera's runs, or a path
    (camkit.paths.run_arg). With `mode`, the shooting mode the runner works in goes with it (ScanArg)."""
    from camkit import paths
    return in_mode(given if given == LATEST_SCAN else paths.run_arg(given), mode)


def in_mode(scan, mode) -> ScanArg:
    """--scan's value with the shooting mode the runner works in (scan_mode; None: none), for a runner that knows its
    mode only once its arguments are read (kit/provers/mode_switch.py, --in)."""
    got = ScanArg(str(scan))
    got.mode = scan_mode(mode) if mode else None
    return got


def no_mode_latest() -> str:
    """What a runner that names no shooting mode says to --scan latest (LATEST_SCAN): no traceback."""
    return (f"--scan {LATEST_SCAN} takes the latest page scan of the shooting mode a command works in, and this one "
            "works in none of its own: name the page scan with --scan <run> (its folder in the camera's runs). Nothing "
            "was sent to the camera.")


def scan_type(mode):
    """--scan's type= for a runner that works in shooting mode `mode`: argparse turns the default through it too. For a
    runner that names no mode (prove_run, crawl_run, drive.py), LATEST_SCAN is refused there in plain words."""
    import argparse

    def scan(given):
        if given == LATEST_SCAN and not mode:
            raise argparse.ArgumentTypeError(no_mode_latest())
        return scan_arg(given, mode)
    return scan


def add_in_argument(ap, default: str | None = "Stills", said: str | None = None) -> None:
    """--in (a.in_mode), the shooting mode the camera is in for a runner that works in any (My Menu, the Playback
    filter): the page scan it takes by default is that mode's latest (latest_scan), and a named one must be of that
    mode (in_mode). said: the default in words, where it is not a mode."""
    ap.add_argument("--in", dest="in_mode", default=default, type=scan_mode, metavar="MODE",
                    help=f"the shooting mode the camera is in now ({', '.join(SCAN_MODES)}; default: "
                         f"{said or default}): --scan's default is that mode's latest page scan")


def scan_state(d: Path) -> str:
    """A page scan's state in a few words, for no_scan_message: the mode it records, made in Intelligent Auto, and
    why it is not whole (scan_unready)."""
    m = recorded_mode(d)
    if not m:
        return "mode not recorded"
    why = scan_unready(d)
    eyes = recorded_eyes(d)
    return (f"{m} mode{f', {AUTO}' if scan_auto(d) else ''}{f', {eyes.upper()} eyes' if eyes else ''}"
            f"{f': {why}' if why else ''}")


def no_scan_message(mode: str, root: Path | None = None, auto: bool = False, eyes: str | None = None) -> str:
    """What a runner says when the camera has no whole page scan that records shooting mode `mode` and was made with
    this run's eyes (`eyes`, else current_eyes; or records none) (auto: made in Intelligent Auto, while a kept switch
    left the camera there): its page scans, newest first, each with its lap's time and its state (scan_state), and the
    ways on."""
    from camkit import paths
    root = Path(root) if root is not None else paths.run_root(required=False)
    where = f"{paths.shown(root)}/" if root is not None else "the camera's runs"
    scans = list(reversed(page_scans(root)))
    eyes = eyes or current_eyes()
    what = f"the {mode} mode menu{f' in {AUTO}' if auto else ''}"
    head = (f"There is no whole page scan of {what} in {where} that records its mode and was made with this run's "
            f"{EYES_SAID[eyes]}, so no scan is taken by default: the menus differ per shooting mode, and a run driven "
            "by another mode's menu map would press keys on rows that are not where the map says; a scan matches only "
            "frames from the eyes it was made with. Nothing was sent to the camera.")
    if auto:
        head += (f" The kit's record says a switch left the camera in {AUTO} (kit/provers/mode_switch.py --keep), "
                 f"whose menu is not known to be P/A/S/M's: scan it while the switch waits (kit/page_scan.py --mode "
                 f"{mode} --run <a new run>, then kit/page_model.py --vlm <that run>).")
    if not scans:
        return (f"{head} The camera has no page scan yet (a run folder with scan_rekeyed.json and model.json): scan "
                f"{what} first (kit/page_scan.py --mode {mode}, then kit/page_model.py), or name the scan to use with "
                "--scan <run>.")
    width = max(len(d.name) for d in scans)
    lines = [f"  {d.name:<{width}}  lap written "
             f"{time.strftime('%Y-%m-%d %H:%M', time.localtime((d / 'scan_rekeyed.json').stat().st_mtime))}  "
             f"{scan_state(d)}" for d in scans]
    return "\n".join([head, "The camera's page scans, newest first:", *lines,
                      "Name the scan to use with --scan <run>; build a page model older than its lap again with "
                      "kit/page_model.py <run>; finish a scan that has not finished its lap with kit/page_scan.py; or "
                      "record the mode a scan was made in, once, with",
                      f"  {kit_command('kit/page_model.py', '--mode', mode)} <run>",
                      f"only for a scan you know was made in {mode} mode (its own run log or frames say it)."])


def scan_dir(scan, mode: str | None = None, eyes: str | None = None) -> Path:
    """The page scan's folder: --scan's as given, or for LATEST_SCAN the camera's latest whole page scan of the
    runner's shooting mode and eyes (latest_scan; Intelligent Auto's while a kept switch left the camera there,
    waiting_auto), stopping in plain words when it has none (no_scan_message). mode: the runner's, else the one --scan
    carries (ScanArg). With a mode, a named scan that records another stops, and so does any scan while the kit's record
    says the camera was left in another mode (refuse_switched). A named scan made with other eyes than this run's
    (`eyes`, else current_eyes) stops; one that records no eyes (made before scans recorded them) is taken as before
    (load_scan says so, once). LATEST_SCAN with no mode stops in plain words."""
    from camkit import paths
    mode = scan_mode(mode) if mode else getattr(scan, "mode", None)
    eyes = eyes or current_eyes()
    if mode:
        refuse_switched(mode)
    if scan != LATEST_SCAN:
        got = Path(scan)
        had = recorded_mode(got) if mode else None
        if had and had != mode:
            sys.exit(f"The page scan {paths.shown(got)} was made in {had} mode, and this run works in {mode} mode: its "
                     f"menu pages are not this mode's. Nothing was sent to the camera. Name a {mode} mode page scan "
                     "with --scan <run>.")
        made = recorded_eyes(got)
        if made and made != eyes:
            sys.exit(f"The page scan {paths.shown(got)} was made with {made.upper()} eyes, and this run sees the camera "
                     f"with {EYES_SAID[eyes]}: a scan matches only frames from the eyes it was made with, so no menu "
                     f"page would be found by it after the start download. Nothing was sent to the camera. Name a scan "
                     f"made with {eyes.upper()} eyes with --scan <run>, or run this with the scan's eyes "
                     f"(CAMSET_EYES={made}).")
    else:
        if mode is None:
            sys.exit(no_mode_latest())
        auto = waiting_auto(mode)
        got = latest_scan(mode, auto=auto, eyes=eyes)
        if got is None:
            sys.exit(no_scan_message(mode, auto=auto, eyes=eyes))
    return got


def add_scan_argument(ap, default: str = "kit2_page_scan", mode: str | None = None) -> None:
    """--scan, the page scan a runner navigates by, as every runner takes it; default LATEST_SCAN takes the camera's
    latest page scan made in shooting mode `mode`, the mode the runner works in, which a runner with that default
    names (scan_type)."""
    if default == LATEST_SCAN and not mode:
        raise ValueError("--scan's default LATEST_SCAN needs the shooting mode the runner works in")
    said = f"the camera's latest page scan made in {mode} mode" if default == LATEST_SCAN else default
    ap.add_argument("--scan", default=default, type=scan_type(mode),
                    help=f"the page scan (a run in the camera's runs/<model>_fw<fw>/, or a path; default: {said})")


def load_scan(scan, mode: str | None = None, eyes: str | None = None) -> tuple[list, dict]:
    """The page scan's Down cycle (scan_rekeyed.json without its last record, which is the start again) with each
    position's screen read by the current reader rather than the one at scan time, and the page model by key. scan:
    a folder, or LATEST_SCAN (scan_dir: the latest of the runner's mode, `mode` or the one --scan carries, and of the
    run's eyes, `eyes` or current_eyes), which is said; a scan that records no eyes is said once, here (scan_dir alone,
    which other code asks too, says nothing of it)."""
    latest, scan = scan == LATEST_SCAN, scan_dir(scan, mode, eyes)
    session.MODE = recorded_mode(scan)      # the mode the menu's lock after a download goes by (session.wait_lock)
    if latest:
        print(f"page scan: {scan.name} (the camera's latest {recorded_mode(scan)} mode scan"
              f"{f' made in {AUTO}' if scan_auto(scan) else ''}; --scan names another)", flush=True)
    if recorded_eyes(scan) is None:
        print(f"page scan {scan.name}: it records no eyes (made before scans recorded them), so it is taken as before; "
              f"it works only if it was made with this run's {EYES_SAID[eyes or current_eyes()]}", flush=True)
    from camkit import paths
    root = paths.run_root(required=False)
    named = scan.name if root is not None and scan.resolve().parent == root.resolve() else paths.shown(scan)
    if not (scan / "scan_rekeyed.json").is_file():
        sys.exit(f"The page scan {paths.shown(scan)} holds no whole lap (scan_rekeyed.json), so no menu page can be "
                 "found by it. Nothing was sent to the camera. Let kit/page_scan.py finish its lap, then build its page "
                 f"model (kit/page_model.py --vlm {named}), or name another scan with --scan <run>.")
    if not (scan / "model.json").is_file():
        sys.exit(f"The page scan {paths.shown(scan)} has no page model yet (model.json), so its menu pages cannot be "
                 "told apart. Nothing was sent to the camera. Build it with\n"
                 f"  {kit_command('kit/page_model.py', '--vlm', named)}, then run this again.")
    with budget.phase("page scan"):
        with open(scan / "scan_rekeyed.json", encoding="utf-8") as f:
            cycle = json.load(f)[:-1]
        with open(scan / "model.json", encoding="utf-8") as f:
            model = {p["key"]: p for p in json.load(f)}
        for pos, sc in zip(cycle, scan_screens(scan, cycle), strict=True):
            pos.update(signature=sc.signature, kind=sc.kind, row=sc.row, screen=sc)
    return cycle, model


SCAN_READS = "scan_reads"       # runs/<model>_fw<fw>/_cache/scan_reads/: each page scan's screens as the kit reads them
SCAN_READS_FORMAT = b"scan_reads 2"     # 2: the kept bytes signed (signed)
CACHE_KEY_FILE = "cache_key"    # in camkit.paths.owner_dir(): the random key this user's caches are signed with
CACHE_KEY_BYTES = 32


def kit_digest() -> str:
    """A hash of every file of kit/camkit (its code, its glyphs, its formats), with what else reads a frame: the Python,
    numpy, OpenCV (camkit.screen.read) and Pillow (camkit.frames.load, the glyph templates) that run it and the machine
    (one runs folder is read from a Mac, a Linux PC and a Windows PC). A cache kept under it is of this kit alone."""
    import hashlib
    import platform

    import cv2
    import numpy
    import PIL
    h = hashlib.sha256("\0".join((sys.version, numpy.__version__, cv2.__version__, PIL.__version__, platform.system(),
                                  platform.machine())).encode())
    top = KIT / "camkit"
    for p in sorted(top.rglob("*")):
        if p.is_file() and "__pycache__" not in p.parts:
            h.update(p.relative_to(top).as_posix().encode() + b"\0" + p.read_bytes() + b"\0")
    return h.hexdigest()


def cache_secret() -> tuple:
    """(the random key this user's caches are signed with, "") or (None, why there is none): camkit.paths.owner_dir()'s
    CACHE_KEY_FILE, outside runs/ and the repository, made on first use (CACHE_KEY_BYTES random bytes, the folder 700 and
    the file 600 where the system has modes). A key that cannot be read or made is none: no cache, never an error."""
    from camkit import paths
    d = paths.owner_dir()
    if d is None:
        return None, "no home folder for the cache's key"
    p = d / CACHE_KEY_FILE
    try:
        if not p.exists():
            d.mkdir(mode=0o700, parents=True, exist_ok=True)
            try:
                fd = os.open(p, os.O_WRONLY | os.O_CREAT | os.O_EXCL | getattr(os, "O_BINARY", 0), 0o600)
            except FileExistsError:
                fd = None                       # another process made it meanwhile: its key is read below
            if fd is not None:
                with os.fdopen(fd, "wb") as f:
                    f.write(os.urandom(CACHE_KEY_BYTES))
        key = p.read_bytes()
    except OSError as e:
        return None, f"its key cannot be read or made ({type(e).__name__})"
    if len(key) != CACHE_KEY_BYTES:
        return None, f"its key file is not {CACHE_KEY_BYTES} bytes"
    return key, ""


def signed(key: bytes, blob: bytes) -> bytes:
    """`blob` as a cache keeps it: its HMAC-SHA256 tag under `key` first."""
    import hashlib
    import hmac
    return hmac.new(key, blob, hashlib.sha256).digest() + blob


def scan_cache_path(scan: Path) -> Path | None:
    """Where the camera's cache keeps a page scan's screens (SCAN_READS); None where no camera is named."""
    import hashlib
    from camkit import paths
    root = paths.run_root(required=False)
    return (root / "_cache" / SCAN_READS / f"{hashlib.sha256(str(Path(scan).resolve()).encode()).hexdigest()[:16]}"
            ".pickle") if root is not None else None


def scan_screens(scan: Path, cycle: list) -> list:
    """The screens of the page scan's positions (camkit.screen.read of each one's saved frame), read by the kit as it is
    now: from the camera's cache (scan_cache_path) where it holds them for these very frames read by this very kit (a
    hash of the frames' bytes and kit_digest), else read afresh and kept there. A scan's 273 frames took 3.2 s to load
    and read at every run's start (0.9 s to load, 2.4 s to read), the same frames each time. A frame
    changed, a kit file changed, or a cache that cannot be read is read afresh; a cache that cannot be written changes
    nothing. Noted "cached" or "read" (camkit.budget).
    The cache is a pickle, and unpickling runs whatever the file says, while a runs folder can be packed and handed to
    another person: so its bytes are signed with this user's own random key (cache_secret, kept outside runs/ and the
    repository), the tag checked with hmac.compare_digest before anything is unpickled, and a cache with no valid tag
    is never unpickled: it is read afresh and replaced. Where the key cannot be read or made there is no cache at all
    (read afresh, the note saying why)."""
    import hashlib
    import hmac
    import pickle
    h = hashlib.sha256(SCAN_READS_FORMAT + b"\0" + kit_digest().encode())
    try:
        for pos in cycle:
            h.update(str(pos["frame"]).encode() + b"\0" + (scan / "shots" / pos["frame"]).read_bytes())
        key = h.hexdigest()
    except OSError:
        key = None              # a frame that cannot be read: no cache, the reading below says what is wrong
    secret, why = cache_secret() if key is not None else (None, "")
    kept = scan_cache_path(scan) if secret is not None else None
    if kept is not None:
        try:
            data = kept.read_bytes()
            tag, blob = data[:32], data[32:]
            if hmac.compare_digest(tag, hmac.new(secret, blob, hashlib.sha256).digest()):    # before any unpickling
                got_key, screens = pickle.loads(blob)
                if got_key == key and len(screens) == len(cycle):
                    budget.note("page scan", "cached")
                    return screens
        except Exception:       # noqa: BLE001 (no cache, or one that cannot be read: read afresh)
            pass
    screens = [screen.read(load(scan / "shots" / pos["frame"])) for pos in cycle]
    budget.note("page scan", f"read (no cache: {why})" if why else "read")
    if kept is not None:
        tmp = None
        try:
            kept.parent.mkdir(parents=True, exist_ok=True)
            with tempfile.NamedTemporaryFile(dir=kept.parent, delete=False, suffix=".tmp") as f:
                tmp = f.name
                f.write(signed(secret, pickle.dumps((key, screens), protocol=pickle.HIGHEST_PROTOCOL)))
            atomic.atomic_replace(Path(tmp), kept)
        except (OSError, pickle.PicklingError):
            if tmp is not None:
                with contextlib.suppress(OSError):
                    os.unlink(tmp)
    return screens


def scan_position(cam, cycle) -> int | None:
    """The position of the page scan's cycle the screen shows now (camkit.screen.same_position), or None."""
    return next((i for i, p in enumerate(cycle) if same_position(cam.read(), p["screen"])), None)


MENU_LATE, MENU_PAGES = live.MENU_LATE, live.MENU_PAGES     # the one helper's (camkit.live.menu_from_shooting)


def menu_check(cam, tag: str = "menu-check", clock=None, poll: float = 0.05):
    """camkit.live.menu_check on this module's clock unless the caller gives one."""
    return live.menu_check(cam, tag, clock=clock or time, poll=poll)


def menu_from_shooting(cam, **kw) -> None:
    """MENU from the shooting screen by the one helper (camkit.live.menu_from_shooting: never a second MENU without a
    fresh look just before it; its keywords as given), on this module's clock. MENU can go unanswered just after a
    download (two in a row); a second MENU on a menu that is only slow closes it again (
    )."""
    live.menu_from_shooting(cam, clock=time, **kw)


def write_text(path, text: str) -> None:
    """The file replaced whole, by a temporary file beside it renamed over it: a run stopped mid-write (a crash, a
    killed process, a power cut: the data reaches the disk before the rename) leaves the file as it was, never cut
    short (a walk's tables.json holds hours of walking). The file keeps its permissions, and a new one gets what
    open() would give it (the umask's, a private run's 0077 among it), not mkstemp's owner-only 0600. A symbolic link
    is written through, to the file it names, as open(path, "w") wrote through it."""
    path = Path(path)
    if path.is_symlink():
        path = path.resolve()
    fd, tmp = tempfile.mkstemp(prefix=f".{path.name}.", suffix=".tmp", dir=path.parent)
    try:
        with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
            f.flush()
            os.fsync(f.fileno())
        # a private run's folder (camkit.runs.UMASK_FLOOR: a --network or --owner run) gets no looser file than 0600
        from camkit import runs
        if os.name != "nt":
            os.chmod(tmp, stat.S_IMODE(os.stat(path).st_mode) if path.exists() else 0o666 & ~(_UMASK | runs.UMASK_FLOOR))
        atomic.atomic_replace(Path(tmp), path)
    except BaseException:
        with contextlib.suppress(OSError):
            os.chmod(tmp, stat.S_IREAD | stat.S_IWRITE)          # Windows will not delete a read-only file
        with contextlib.suppress(OSError):
            os.unlink(tmp)
        raise


def read_json(path):
    """A JSON file's contents, the file closed at once (json.load(open(...)) left it to the collector)."""
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def write_json(path, obj, **dump) -> None:
    """obj as JSON (json.dumps' keywords: indent, ensure_ascii), the file replaced whole (write_text)."""
    write_text(path, json.dumps(obj, **dump))


class OcrUnavailable(RuntimeError):
    """The OCR engine could not run at all (its helper missing, its library not installed, not one frame read): no
    frame is unread for a reason of its own, so a caller stops before writing anything rather than record every frame
    as unread over the readings it had."""


def read_frames(paths, eng: str | None = None) -> tuple[dict, dict]:
    """OCR of many frames that does not stop at one it cannot read: ({frame: its lines}, {frame: why it was not
    read}). camkit.ocr.read raises when the helper cannot read a frame (a torn PNG; it once came back as a frame
    without text), which would end an overnight batch of thousands at the first; here the batch is read whole when it
    can be, else frame by frame (the frames already read come from camkit.ocr's cache), and each frame that fails is
    named with the helper's reason. A caller records such a frame as unread, never as a frame without text. An engine
    that cannot run (an ImportError, the helper itself missing, or not one frame of the batch read) is no torn frame:
    OcrUnavailable, and the caller stops."""
    from camkit import ocr
    paths = [Path(p) for p in paths]
    try:
        return ocr.read(paths, eng), {}
    except ImportError as e:
        raise OcrUnavailable(f"the OCR engine {eng or ocr.engine()!r} will not load: {e}") from e
    except Exception:           # the helper's RuntimeError, its exit status, RapidOCR's LoadImageError, a file gone
        pass
    got, unread = {}, {}
    for p in paths:
        try:
            got.update(ocr.read([p], eng))
        except ImportError as e:
            raise OcrUnavailable(f"the OCR engine {eng or ocr.engine()!r} will not load: {e}") from e
        except FileNotFoundError as e:
            if e.filename and Path(e.filename) != p:        # the helper itself, not the frame
                raise OcrUnavailable(f"the OCR helper is not there ({e.filename}): build it with kit/setup.py") from e
            unread[p] = f"{type(e).__name__}: {e}"
        except Exception as e:
            unread[p] = f"{type(e).__name__}: {e}"
    if paths and not got:
        first = next(iter(unread.values()), "")
        raise OcrUnavailable(f"not one of {len(paths)} frames was read by OCR (the first: {first})")
    return got, unread


def changes_of(changes) -> list:
    """A diff's changes (camkit.camset.diff) as a proof line holds them."""
    return [{"key": c.key, "before": c.before, "after": c.after} for c in changes]


@contextlib.contextmanager
def restoring(what: str = "the restore", withhold: bool = False):
    """Around a restore: any exception it raises (an upload the camera refused or did not answer, a STOP while waiting
    for the shooting screen, camkit.live.close giving up with its SystemExit) is said and turned into exit
    EXIT_UNRESTORED, so a chain stops there instead of starting its next step from a camera that may not be on its
    start file. A traceback's exit status 1 once let it go on. A second Ctrl-C (KeyboardInterrupt) is left as it is.
    withhold (a --network or --owner run): the error's quoted texts withheld, as the run's first error line has them.
    One case is a run that did not start, not an unrestored camera: the eyes could not be opened (eyes_failed) and this
    run has sent no command to the camera at all (camkit.link.SENT); it says so, the eyes' own words kept, and exits as
    a run refused before anything is sent does (status 1). the capture dongle refused the mode asked (the
    camera's HDMI output on Auto) and a prove_run whose camera was exactly on its start file exited 4."""
    said = safety.quoted_withheld if withhold else str
    try:
        yield
    except SystemExit as e:
        if e.code in (None, 0, EXIT_UNRESTORED, EXIT_RESTORE_BY_HAND):     # the run's own word on how it ended stands
            raise
        print(f"{what} did not finish ({said(e)}): the camera may not be on its start file", flush=True)
        raise SystemExit(EXIT_UNRESTORED) from e
    except Exception as e:
        if camlink.SENT == 0 and eyes_failed(e):
            # said in the run's own terms, not the wrapper's (`what`, "putting the start file back", read as a restore
            # that failed): the run did not start
            raise SystemExit(f"The run did not start: the kit's eyes could not be opened: {said(e)}. Nothing was sent "
                             "to the camera, so it is as it was before this run: put right what that says, then run "
                             "this again.") from e
        print(f"{what} did not finish ({said(f'{type(e).__name__}: {e}')}): the camera may not be on its start file",
              flush=True)
        raise SystemExit(EXIT_UNRESTORED) from e


def eyes_failed(e: BaseException) -> bool:
    """Whether `e` was raised by the eyes themselves (camkit.frames: the capture dongle sent no frame or refused the
    mode asked, a device not found), told by the module its innermost frame ran in; a failure the eyes passed on from
    the link (OSD eyes: camkit.link's error) is the link's, not theirs."""
    tb = e.__traceback__
    while tb is not None and tb.tb_next is not None:
        tb = tb.tb_next
    return tb is not None and tb.tb_frame.f_globals.get("__name__") == "camkit.frames"


def end_session(link, eyes, start: Path, why: str = "the settings download after the rows", tag: str = "after",
                reach=None, show: int | None = None, expected=frozenset(), keys: bool = False):
    """The session's end (decision 15): back to the shooting screen, then camkit.session.finish (download, compare with
    `start`, upload it when anything differs). `reach(link, eyes, why)` gets there: prove_run's to_shooting by default
    (MENU until the shooting screen), wait_shooting for a walker that has closed the menu itself, each leaving the
    camera's playback view with its Playback button once (proving.nav.leave_playback). When the shooting
    screen does not come (to_shooting gives up after 5 minutes, wait_for after 15, the eyes' feed is gone), the screen
    on show is looked at afresh (restorable_now): over one that asks nothing by its shape and reads as no confirmation
    the restore is still tried (the download closes a menu itself, and finish says so when the camera refuses it); over
    any other, or one that cannot be looked at, nothing is downloaded or uploaded (an upload restarts the camera, and a
    session dropped with a question open can apply it): hold_for_owner writes RESTORE_BY_HAND, keeps the link open,
    asks the owner to clear the screen and closes once the shooting screen is back, exit EXIT_RESTORE_BY_HAND
    (a review).
    A STOP asked for while that wait goes on (camkit.session.wait_for's StopRequested) ends the wait as the other
    failures do, and the restore goes on all the same (it used to leave the camera unrestored and exit
    EXIT_UNRESTORED): the STOP still refuses every further press (camkit.link: no press, dial or set after a STOP but
    a cleanup press), never the download and the upload a restore is made of. A restore that raises (the upload
    refused or unanswered) exits EXIT_UNRESTORED (restoring). show=0 counts the records that differ from the start file
    and lists none (camkit.session.ended), for a prover that never prints a value the start file holds (afreg_run);
    keys=True with it lists their keys, never a value (a --network or --owner run: values_withheld).
    expected: records no settings file sets which the run is known to write (camkit.session.ended), said by key and
    left out (memreg_run: a memory slot's registration marks), or a function of the download giving them
    (camkit.not_by_file.filled_left_of: mode_switch --restore), passed on as it is (expected_arg). With keys (a --network or --owner run) an error's quoted
    texts are withheld in what it prints too (restoring), as that run's first error line has them."""
    if reach is None:
        from proving.nav import to_shooting as reach
    said = safety.quoted_withheld if keys else str
    with restoring(f"the session's end ({why})", withhold=keys):
        reached = False
        try:
            reach(link, eyes, why)
            reached = True
        except StopRequested:                   # the STOP holds for every press; only the restore goes on
            print("STOP file: the wait for the shooting screen ends here; restoring all the same", flush=True)
        except Disconnected as e:
            print(f"   {why}: {said(f'{type(e).__name__}: {e}')}", flush=True)
            raise
        except Exception as e:                  # Failed (no shooting screen), RuntimeError (the feed), LinkError
            print(f"   {why}: {said(f'{type(e).__name__}: {e}')}; restoring all the same", flush=True)
        if not reached:
            # the shooting screen did not come: the restore (a download, an upload that restarts the camera) goes only
            # over a screen that asks nothing, judged on a fresh frame; else the owner clears it first
            kind, why_not = restorable_now(link, eyes)
            if kind is None:
                with restore_options(show=show, expected=expected, tag=tag):
                    return hold_for_owner(link, eyes, start, why_not, keys=keys)
        # no wait first: camlink waits up to 5 s for the camera to allow a settings download (sdk_session.h,
        # downloadSettings: SaveOperationEnableStatus), and the session's end tries it four times (session.ended)
        return session.finish(link, start, tag=tag, **({} if show is None else {"show": show}),
                              **({"expected": expected_arg(expected)} if expected else {}), **({"keys": True} if keys else {}))


OWNER_CLEARS_POLL = 5.0          # s between looks while the owner clears a screen no restore may go over
OWNER_CLEARS_SAY = 120.0         # s between the reminders said meanwhile


def osd_picture(link):
    """(the camera's own picture of its screen, its reading), fetched as camkit.session.osd_shooting fetches it into a
    file in the run's own folder (owner-only on a --network or --owner run) taken away after with camlink's .part, or
    (None, None) when it cannot be fetched or read."""
    run = getattr(link, "run", None)
    run_dir = getattr(run, "dir", None)
    if not run_dir:
        return None, None
    path = Path(run_dir) / f"_restore_osd_{os.getpid()}.png"
    try:
        f = load(link.osd(path))
        return f, screen.read(f)
    except Exception:
        return None, None
    finally:
        for left in (path, path.with_name(path.name + ".part")):
            left.unlink(missing_ok=True)


def restorable_now(link, eyes) -> tuple:
    """(the screen's kind, "") when a restore may go over the screen on show now, else (None, why not): a fresh grab of
    `eyes`, or where the eyes cannot grab (their feed gone) the camera's own picture (osd_picture), judged alike; the
    shooting screen as it is, or a black frame the camera's own picture reads as the shooting screen
    (camkit.session.osd_shooting: HDMI blanked by Auto Framing); any other screen judged as restorable_after_close
    judges a last screen (a known kind that asks nothing by its shape and reads as no confirmation), its frame written
    for OCR into the run's own folder (owner-only on a --network or --owner run) and taken away after. The camera's word
    is asked first: while it says it is in Playback (camkit.session.in_playback_now), where a download is refused,
    nothing is restorable now, whatever the screen reads as (None, session.PLAYBACK_HELD, which says how it is left)."""
    if session.in_playback_now(link):
        return None, session.PLAYBACK_HELD
    try:
        f = eyes.grab(save=False)
        s = screen.read(f)
    except Exception as e:
        f, s = osd_picture(link)
        if f is None:
            return None, f"the screen cannot be looked at ({type(e).__name__}: {e}), nor the camera's own picture"
    s.kind = session.kind_seen(link, f, s)
    if s.kind == "shooting":
        return "shooting", ""
    if s.kind == session.PLAYBACK:
        return None, session.PLAYBACK_HELD
    from types import SimpleNamespace

    from PIL import Image
    path = Path(link.run.dir) / f"_restore_check_{os.getpid()}.png"
    try:
        Image.fromarray(f.image).save(path)
        return restorable_after_close(SimpleNamespace(read=lambda: s, frame=SimpleNamespace(image=f.image, path=path)))
    except Exception as e:
        return None, f"the screen cannot be judged ({type(e).__name__}: {e})"
    finally:
        path.unlink(missing_ok=True)


def hold_for_owner(link, eyes, start: Path, why: str, keys: bool = False, poll: float | None = None,
                   say_every: float | None = None, show: int | None = None, expected=frozenset(), tag: str = "after"):
    """The session's end found a screen no restore may go over (restorable_now): a download or an upload over a
    question can answer it, and a session dropped with it open can apply it (decision 15). RESTORE_BY_HAND is written
    first (camkit.runs: no link opens until kit/tools/upload_check.py has put the start file back), the link is kept
    open and nothing is pressed, the owner is asked to clear the screen by hand (MENU, or Cancel on the camera), and the
    run waits, looking every `poll` s, until the screen reads as the shooting screen; then, the link still healthy,
    the kit restores the start file itself (session.finish, the owner's word): a newly written marker is
    cleared only after the restore checks out (here when nothing differed, else in restore_checked), while any
    pre-existing marker (first_open/link_loss) stays untouched for its caller; a refused download or failed restore
    keeps the marker and exits EXIT_RESTORE_BY_HAND with the command that puts the start file back. With keys (a
    --network or --owner run) show=0 hides record values from the console and quoted texts are withheld.
    It leaves the wait, the marker kept, exit EXIT_RESTORE_BY_HAND, as soon as the link has gone (Link.gone: camlink
    exited, its output ended, or the camera's session dropped, a ping sent on every look asking): nothing can be kept
    open then. A STOP
    (its file, or a first Ctrl-C) ends nothing here: it is said once that the link stays open until the screen is
    cleared, since closing it could apply the screen, and that a second Ctrl-C closes it anyway, the marker kept. No
    time limit closes it: closing on a timer could apply the screen, so an unattended run keeps waiting and says the
    request again every `say_every` s (a review)."""
    opts = _RESTORE_OPTS.get() or {}
    if show is None:
        show = opts.get("show")
    if not expected and opts.get("expected"):
        expected = opts["expected"]
    if tag == "after" and opts.get("tag"):
        tag = opts["tag"]
    said = safety.quoted_withheld if keys else str
    poll = OWNER_CLEARS_POLL if poll is None else poll
    say_every = OWNER_CLEARS_SAY if say_every is None else say_every
    run = link.run
    had_marker = (run.root / RESTORE_BY_HAND).exists()
    marker = (
        run.root / RESTORE_BY_HAND if had_marker else
        mark_restore_by_hand(run.root, run.dir.name, start,
                             f"the session's end found a screen it may not restore over ({said(why)})"))
    run.log("restore_held", why=said(why), marker=str(marker))
    waits = "the link stays open, nothing is pressed, and the run waits for the shooting screen"
    # in Playback (restorable_now's session.PLAYBACK_HELD) MENU leaves nothing: the reason says how the view is left
    ask = (f"{why}; {waits}" if why == session.PLAYBACK_HELD else
           f"the camera shows a screen no restore may go over ({said(why)}): clear it on the camera by hand (MENU, or "
           f"Cancel), never with OK; {waits}")
    print(ask, flush=True)
    said_at, stop_said = time.monotonic(), False
    try:
        while True:
            if callable(getattr(link, "call", None)):
                with contextlib.suppress(Exception):
                    link.call("ping", timeout=5)    # a read: a camera that dropped says so ("connected": false)
            gone = link.gone() if callable(getattr(link, "gone", None)) else ""
            if gone:
                print(f"the link has gone ({gone}) and the camera may still show that screen: clear it by hand (MENU, "
                      f"or Cancel, never OK), then put the start file back with kit/tools/upload_check.py ({marker} "
                      "names it)", flush=True)
                run.log("restore_held_link_gone", why=gone, marker=str(marker))
                raise SystemExit(EXIT_RESTORE_BY_HAND)
            kind, _ = restorable_now(link, eyes)
            if kind == "shooting":
                break
            if not stop_said and run.stop_requested():
                print("a stop was asked for: the link stays open until the screen is cleared, since closing it with "
                      "that screen up could apply it. A second Ctrl-C closes it anyway; RESTORE_BY_HAND stays",
                      flush=True)
                run.log("restore_held_stop", marker=str(marker))
                stop_said = True
            if time.monotonic() - said_at >= say_every:
                print(f"   still waiting: {ask}", flush=True)
                said_at = time.monotonic()
            time.sleep(poll)
    except KeyboardInterrupt:
        print(f"a second Ctrl-C: the link closes with that screen up. Clear it on the camera by hand (MENU, or Cancel, "
              f"never OK), then put the start file back with kit/tools/upload_check.py ({marker} names it)", flush=True)
        run.log("restore_held_interrupted", marker=str(marker))
        raise
    print("the shooting screen is back; the kit restores the start file itself", flush=True)
    try:
        fin_kw = {"tag": tag}
        if keys:
            fin_kw.update(show=0, keys=True)
        elif show is not None:
            fin_kw["show"] = show
        if expected:
            fin_kw["expected"] = expected_arg(expected)
        ending = session.finish(link, start, **fin_kw)
    except Exception as e:
        print(f"   the restore failed ({said(f'{type(e).__name__}: {e}')}); put the start file back with "
              f"kit/tools/upload_check.py ({marker} names it)", flush=True)
        run.log("restore_held_restore_failed", marker=str(marker), why=said(f"{type(e).__name__}: {e}"))
        raise SystemExit(EXIT_RESTORE_BY_HAND) from None
    if isinstance(ending, session.Ending) and ending.after is None:
        run.log("restore_held_restore_failed", marker=str(marker), why="settings download refused")
        raise SystemExit(EXIT_RESTORE_BY_HAND)
    if getattr(ending, "uploaded", False):
        if not had_marker and isinstance(ending, session.Ending):
            ending.held_marker = True
        return ending
    if not had_marker:
        clear_restore_by_hand(run.root)
        run.log("restore_held_restored", marker=str(marker))
    return ending


def wait_shooting(link, eyes, why: str, wait=None):
    """end_session's reach for a walker that closed the menu itself, and kit/drive.py's before its restore: wait for the
    shooting screen (`wait`, by default camkit.session's wait_for: a black HDMI frame read on the SDK's OSD). The
    camera's playback view (read as the shooting screen while the camera says it is in Playback), where it refuses a
    download, is left with its Playback button once (proving.nav.leave_playback); RuntimeError when it is not, which the
    caller takes as a shooting screen that did not come (restorable_now: no restore over that view, hold_for_owner)."""
    if (wait or session.wait_for)(eyes, ("shooting", session.PLAYBACK), why, link=link) == session.PLAYBACK:
        from proving.nav import leave_playback
        if not leave_playback(link, eyes):
            raise RuntimeError(f"the camera stayed in its playback view ({why}), where it refuses a settings download")


# what the session's end says and keeps of the records that differ on a run whose records can hold an address, an
# identity, a credential or a value the owner did not choose to log (a --network or --owner run): their keys and their
# count, never a value (end_session, restore_checked, camkit.session.ended and verify_restore)
VALUES_WITHHELD = {"show": 0, "keys": True}


def values_withheld(on: bool) -> dict:
    """end_session's, restore_checked's and camkit.session.ended's keywords for a run that says no record's value (`on`:
    a --network or --owner run): VALUES_WITHHELD, else {}."""
    return dict(VALUES_WITHHELD) if on else {}


def changes_kept(changes, values: bool = True) -> list:
    """A run's changes as its results file keeps them: changes_of, or, where values are withheld (`values` False: a
    --network or --owner run whose decision does not log values), [{"key"}] alone, never a before or an after."""
    return changes_of(changes) if values else [{"key": c.key} for c in changes or ()]


def expected_arg(expected):
    """A session's `expected` as camkit.session takes it: a function of the download (camkit.not_by_file.filled_left_of)
    as it is, keys as a frozenset."""
    return expected if callable(expected) else frozenset(expected)


def restore_checked(run, ending, start: Path, note: str = "THE START FILE DID NOT TAKE: check the camera",
                    **kw) -> bool:
    """After end_session: when the start file was uploaded, reconnect and check it took (camkit.session.check_restore,
    which takes `kw`: show=0 says the count only); `note` is printed when it did not. True when the camera is as the
    start file has it, or nothing was uploaded. Clears a hold_for_owner marker only once check_restore succeeds."""
    if ending is None or not ending.uploaded:
        return ending is not None and ending.after is not None
    held_marker = bool(getattr(ending, "held_marker", False))
    if held_marker and "link_class" not in kw:
        kw = {**kw, "link_class": functools.partial(Link, pending_restore=True)}
    if session.check_restore(run, ending, start, **kw) != 0:
        print(note, flush=True)
        return False
    if held_marker:
        clear_restore_by_hand(run.root)
        run.log("restore_held_restored", marker=str(run.root / RESTORE_BY_HAND))
    return True


class CloseGaveUp(RuntimeError):
    """camkit.live.close gave up getting back to the shooting screen (8 tries, "please close it on the camera by
    hand"), as an exception a session's own error path takes: the camera closed again and the start file restored,
    else exit EXIT_UNRESTORED. Its SystemExit once ended the process with exit 1 and no restore."""


def close_screen(cam, link) -> None:
    """camkit.live.close for a session's body (back to the shooting screen with cleanup presses): as it is, but its
    SystemExit is CloseGaveUp, so the session's error path (prover_session, a prover's own except) tries the restore."""
    try:
        close(cam, link)
    except SystemExit as e:
        if e.code in (None, 0):
            raise
        raise CloseGaveUp(str(e.code)) from e


# The screens camkit.live.close may give up on with the restore still tried over them (the owner): kinds
# the reader knows, none of which executes anything on OK. A restore over an open option list was proved on the camera
# (runs/ILCE-1M2_fw4.00/kit2_dialog_restore, frame 00034_left-open.png: Grid Line Display one option along, its list
# left open; the download closed the list, the start file went up, 0 records differed after)
RESTORABLE_KINDS = frozenset({"menu", "submenu", "tiles", "list", "fields", "sidelist", "table", "checklist", "look",
                              "wbgrid", "notice"})


def restorable_after_close(cam) -> tuple:
    """(the last screen's kind, "") when the restore may be tried over it after camkit.live.close gave up: a kind
    RESTORABLE_KINDS names that asks nothing by its shape (safety.enter_refused: no question mark above its
    footer, and a notice, which has refused every MENU close sent, only with its OK plainly its only button,
    safety.lone_ok) and whose text safety.confirmation_refused does not take for a confirmation (its words run together
    too: a refusal only). (None, why not) when the kind is another (unknown, a dialog, a picker), the screen asks or may
    ask, the text asks to execute something, or the frame or its text cannot be read: then no restore is tried, and a
    person looks: an upload over an open question can answer it. A notice's lit button must read OK (safety.enter_refused:
    a lone "Recover" acts)."""
    try:
        kind = cam.read().kind
    except Exception as e:
        return None, f"its last screen cannot be read ({type(e).__name__}: {e})"
    if kind not in RESTORABLE_KINDS:
        return None, f"its last screen reads as {kind!r}, not a menu, list, panel or notice"
    try:
        text = text_of(cam)
    except Exception as e:
        return None, f"the text of its last screen ({kind}) cannot be read ({type(e).__name__}: {e})"
    if not text.strip():
        return None, f"no text could be read on its last screen ({kind}), so no confirmation check can judge it"
    try:
        body = body_of(cam)
        lone = lone_of(cam.frame.image, cam.frame.path) if kind == "notice" else None
        lit = lit_text(cam.frame.image, cam.frame.path) if kind == "notice" else ""
    except Exception as e:
        return None, f"the text of its last screen ({kind}) cannot be read ({type(e).__name__}: {e})"
    why = safety.enter_refused(kind, text, lit, body, "camkit.live.close's MENU refused" if kind == "notice" else "", lone)
    if why:
        return None, f"its last screen asks or may ask ({why})"
    why = safety.confirmation_refused(text)
    if why:
        return None, f"its last screen ({kind}) reads as a confirmation ({why})"
    return kind, ""


_RESTORE_OPTS: contextvars.ContextVar[dict | None] = contextvars.ContextVar("_RESTORE_OPTS", default=None)


@contextlib.contextmanager
def restore_options(**opts):
    """Carry restore options (show, expected, keys, tag) across 3-argument close_for_restore callers/mocks."""
    cur = _RESTORE_OPTS.get() or {}
    merged = {**cur, **{k: v for k, v in opts.items() if v is not None}}
    tok = _RESTORE_OPTS.set(merged)
    try:
        yield
    finally:
        _RESTORE_OPTS.reset(tok)


def close_for_restore(cam, link, start: Path, show: int | None = None, expected=frozenset(),
                      keys: bool | None = None, tag: str = "after"):
    """After a body failed: back to the shooting screen with cleanup presses (camkit.live.close), which go out after a
    STOP too. When that fails as well (the eyes' feed gone: a RuntimeError), it is said and the session goes on to
    end_session, whose reach closes what is still open and whose restore is tried all the same: an unguarded close
    once skipped the restore. When camkit.live.close gives up (its SystemExit after 8 tries, or CloseGaveUp), the last
    screen decides (restorable_after_close): on a menu, submenu, the Main tiles, a list, number fields, a
    side list, a table, a checklist, a look panel, the white balance grid or a notice, none of them reading as a
    confirmation, it is said ("closing gave up on a <kind> screen; restoring all the same") and the session goes on to
    end_session as after the other failures, the download closing what is open. On any other screen (unknown, a
    dialog), one that reads as a confirmation, or none that can be read, no restore is tried over it and the link is not
    closed over it either, since a session dropped with a question open can apply it: hold_for_owner writes
    RESTORE_BY_HAND for `start`, the run's start file, keeps the link open while the owner clears the screen, and exits
    EXIT_RESTORE_BY_HAND (a review: it closed the link over the screen, exit EXIT_UNRESTORED). On a
    --network or --owner run every line it prints has an error's quoted texts withheld (camkit.live.withheld_on), as the
    run's first error line has."""
    opts = _RESTORE_OPTS.get() or {}
    if show is None:
        show = opts.get("show")
    if not expected and opts.get("expected"):
        expected = opts["expected"]
    if keys is None and "keys" in opts:
        keys = opts["keys"]
    if tag == "after" and opts.get("tag"):
        tag = opts["tag"]
    withhold = bool(getattr(cam, "network", None) or getattr(cam, "owner", None) or getattr(cam, "look", False))
    use_keys = withhold if keys is None else bool(keys or withhold)
    with restoring("closing the camera before its restore", withhold=use_keys):
        try:
            close(cam, link)
        except (SystemExit, CloseGaveUp) as e:
            if isinstance(e, SystemExit) and e.code in (None, 0):
                raise
            kind, why_not = restorable_after_close(cam)
            if kind is None:
                print(f"closing gave up and {withheld_on(cam, why_not)}: no restore is tried over it", flush=True)
                with restore_options(show=show, expected=expected, tag=tag):
                    return hold_for_owner(link, getattr(cam, "hdmi", None), start, why_not, keys=use_keys)
            print(f"closing gave up on a {kind} screen; restoring all the same", flush=True)
        except Disconnected as e:
            print(f"closing: {withheld_on(cam, f'{type(e).__name__}: {e}')}", flush=True)
            raise
        except Exception as e:
            print(f"closing: {withheld_on(cam, f'{type(e).__name__}: {e}')}; restoring all the same", flush=True)


def close_menu_and_wait(link, eyes, why: str, read=None, wait=None) -> None:
    """A session's way to the shooting screen for a walker that closes a plain menu page alone (help_run,
    card_actions, and the starts of kit/drive.py and kit/crawl_run.py): MENU, a cleanup press, where the screen reads
    as a menu page or the Main tiles, then the shooting screen waited for (camkit.session.wait_for, whose 2 s grace
    covers the menu closing; on any other screen it asks for a hand, at most WAIT_LIMIT s). `read` and `wait`: the
    screen reader and the wait a runner reads the screen with itself (its own names: camkit.screen.read and
    camkit.session.wait_for as it imports them)."""
    if (read or screen.read)(eyes.grab(save=False)).kind in ("menu", "tiles"):
        link.press("menu", cleanup=True)
    (wait or session.wait_for)(eyes, ("shooting",), why, link=link)


# The Main tab's page (the a1 II's "Main 2/63", "Main 2/59" in Movie and S&Q): a status panel of tiles beside its group
# headings, no rows, and no page scan holds it. The camera reopens its menu where it was last closed, so a run that
# closed it there (tco_1fps_look's tab-column jump at S&Q 1fps, kit2_greyrow 04498) leaves it to the next
# (kit2_pp_cd_sq 00004): its breadcrumb, then its page count, lead the screen's text
MAIN_PAGE = re.compile(r"\s*main(?:\s*[12])?(?:\s+\d+\s*/\s*\d+|\s*$|\s+main[12]?\b)", re.I)


def on_main(text: str) -> bool:
    """Whether a menu screen's text (the breadcrumb leads it) is the Main tab's page (crawl_run.from_main leaves it;
    mode_switch's, prove_run's and page_scan's openers press no Right on it)."""
    return bool(MAIN_PAGE.match(text or ""))


def shows_main(cam) -> bool:
    """Whether the screen on show (cam.frame) is the Main tab's page (on_main on its whole text, camkit.live.text_of);
    False where its text cannot be read, as before this check (a test's frame with no file)."""
    try:
        return on_main(text_of(cam))
    except Exception:
        return False


def slow_or_exit(start, doing: str = "", mode: str | None = None) -> None:
    """Exit EXIT_REFUSED, nothing pressed, where the settings file `start` (a session's start download) holds a state in
    which this camera has been seen to act on one button press twice (camkit.slow_states, named by the definition: the
    a1 II's S&Q family with S&Q Frame Rate at 1fps), saying in plain words what the kit saw, why it will not
    press and what to do; nothing where it holds none, the definition names none, or the file cannot be read. `mode`:
    the shooting mode a switch would land in (kit/provers/mode_switch.py --to)."""
    from camkit import slow_states
    why = slow_states.refusal(definition(), start, mode=mode, doing=doing or Path(sys.argv[0]).name or "This run")
    if why:
        print(why, flush=True)
        raise SystemExit(EXIT_REFUSED)


def session_start(link, eyes, why: str = "the start download", tag: str = "before", reach=None, say: bool = True,
                  settle: float = SETTLE_S, prepare=None, lock=None, clock=None) -> Path:
    """A session's start, the one place a runner downloads its start file (decision 15), its link open and its eyes
    attached: the shooting screen (`reach(link, eyes, why)`: proving.nav.to_shooting by default, MENU until it shows),
    the start download (`tag`), judged (slow_or_exit: a state where the camera acts on one press twice ends the run
    there, EXIT_REFUSED, nothing pressed), its name said (`say`), `prepare(start)` (what a runner does with the start file before
    anything is pressed, while the lock runs from the download's reply: a check, whatever it raises ending the start
    there with no wait; kit/crawl_run.py's own line, its ledger's gate and its first opens), then the menu's lock after
    the download waited out from the download's reply: camkit.session.wait_lock (watched with HDMI eyes in a mode
    measured, else `settle` s), or `lock(eyes, since)`, a runner's own watch (kit/page_scan.py) or its own clock's
    (kit/drive.py). `clock`: the time module the download's reply is timed on and the wait sleeps on (a runner's own,
    which its tests make sleep nothing; else this module's time, looked up at the call). Returns the start file."""
    clock = clock or time
    if reach is None:
        from proving.nav import to_shooting as reach
    reach(link, eyes, why)
    start = link.download(tag)
    since = clock.monotonic()
    slow_or_exit(start)         # a state where the camera acts on one press twice: nothing pressed from here
    if say:
        print(f"start file: {start.name}", flush=True)
    if prepare is not None:
        prepare(start)
    if lock is None:
        session.wait_lock(since, eyes, clock=clock, longest=settle)
    else:
        lock(eyes, since)
    return start


def restart_watched(ending, eyes) -> dict:
    """restore_checked's keywords for a session's eyes: {"eyes": eyes} where the session's end uploaded the start file,
    so the check watches for the camera's restart (camkit.session.restarted: with HDMI eyes the shooting screen after
    the restart's notice, else RESTART_FIRST s), as prover_session's and kit/prove_run.py's checks do; {} where nothing
    was uploaded, the check then reconnecting to nothing."""
    return {"eyes": eyes} if ending is not None and getattr(ending, "uploaded", False) else {}


@dataclass
class ProverSession:
    link: object
    cam: object
    start: Path
    restored: bool = False          # set when the session has ended: the start file is back on, checked
    ending: object = None           # the session's end (camkit.session.Ending), once it has ended
    show: int | None = None
    expected: object = frozenset()
    keys: bool = False
    end_tag: str = "after"

    def close(self):
        """The camera back to the shooting screen with cleanup presses (close_for_restore), for a body that closes
        after its own except, as the walkers do; the session's end follows unless hold_for_owner already restored."""
        with restore_options(show=self.show, expected=self.expected, keys=self.keys, tag=self.end_tag):
            ending = close_for_restore(self.cam, self.link, self.start)
        if ending is not None:
            self.ending = ending
        return ending


@contextlib.contextmanager
def prover_session(run, eyes, start_tag: str = "before", may_open=(), settle: float = SETTLE_S, say_start: bool = True,
                   end_why: str = "the settings download after the rows", end_tag: str = "after",
                   note: str = "THE START FILE DID NOT TAKE: check the camera", close_eyes: bool = True,
                   exit_unrestored: bool = True, show: int | None = None, expected=frozenset(), *,
                   readers: bool = True, reach=None, start_why: str = "the start download", lock=None,
                   camera: bool = True, end_reach=None, keys: bool = False, on_end=None, watch_restart: bool = True,
                   allow_audio: bool = False):
    """Every runner's session with the camera (decision 15): the readers checked (check_readers), the link opened and
    the eyes attached, the start (session_start: the shooting screen, the start download, the menu's lock waited out),
    a LiveCamera (may_open: the never-open rows the owner allowed this run), then the body. An exception in the body (a
    Failed row, a STOP, a dropped press) is printed and the camera closed back to the shooting screen
    (close_for_restore); either way the session ends restoring the start file (end_session) and the restore is checked.
    The eyes are closed at the end, unless close_eyes is False (a run with a second session after this one). A start
    file that did not take (or a last download refused) ends the run, unless exit_unrestored is False, with status
    EXIT_UNRESTORED, after which kit/tools/chain.py stops the chain. Either way the verdict is left on the session
    (s.restored, s.ending), for a run with a second session to carry it to its own exit. show: how many records that
    differ from the start file the end lists (end_session); 0, the end and the restore's check count them without
    listing them, so no value the start file holds is printed; keys with it, their keys alone (values_withheld).
    expected: the keys of records no settings file sets which the body is known to write (a memory slot's registration
    marks: memreg_run): the end and the check say them by key and leave them out of the count (camkit.session.ended),
    so they never fail the restore.
    What a walker or a tool runs differently, each as it ran it before: readers False, a run that asks no reader
    (kit/page_scan.py); reach and start_why, how the shooting screen is reached for the start download and what its
    wait says, and lock, a runner's own watch of the lock (session_start); settle, the longest that wait takes; camera
    False, no LiveCamera (s.cam None: a body that presses through the link itself); end_reach and end_why, the same for
    the end (end_session); on_end(ending), what the run writes once the start file is back on, before the link closes;
    watch_restart False, a check that waits its fixed time after an upload rather than watch the eyes for the camera's
    restart (camkit.session.restarted). A body that closes after its own except calls s.close() itself."""
    ending = start = None
    restored = False
    try:
        if readers:
            check_readers()     # no reader listed: stop before the link opens, nothing pressed
        from proving import greyed
        greyed.say_marks()      # the grey readings this run will not enter on alone (proving.greyed's memory)
        with Link(run) as link:
            eyes.attach(link)
            start = session_start(link, eyes, start_why, start_tag, reach=reach, say=say_start, settle=settle,
                                  lock=lock)
            cam = LiveCamera(link, eyes, run, may_open=may_open,
                             **({"allow_audio": True} if allow_audio else {})) if camera else None
            ps = ProverSession(link, cam, start, show=show, expected=expected, keys=keys, end_tag=end_tag)
            try:
                yield ps
            except Exception as e:
                print(f"stopped: {type(e).__name__}: {e}", flush=True)
                if cam is not None:
                    ps.close()
            finally:
                if cam is not None and hasattr(cam, "release_secret"):
                    cam.release_secret()
            ending = ps.ending if ps.ending is not None else end_session(
                link, eyes, start, end_why, tag=end_tag, reach=end_reach, show=show, expected=expected, keys=keys)
            ps.ending = ending
            if on_end is not None:
                on_end(ending)
        restored = ps.restored = restore_checked(run, ending, start, note, **({"eyes": eyes} if watch_restart else {}),
                                                 **({"show": 0} if show == 0 else {}),
                                                 **({"keys": True} if keys else {}),
                                                 **({"expected": expected_arg(expected)} if expected else {}))
    finally:
        if close_eyes:
            eyes.close()
    if not restored and exit_unrestored:
        raise SystemExit(EXIT_UNRESTORED)


def proofs_file(run, context: str | None = None, extra: dict | None = None):
    """The run's proofs.jsonl opened for appending, each line tagged with `context` and the fields of `extra`
    (proving.base.Tagged; "allowance" for the never-open rows the owner allowed the run)."""
    from proving.base import Tagged
    return Tagged(open(run.dir / "proofs.jsonl", "a", encoding="utf-8", newline="\n"), context, extra)


def add_allow_argument(ap):
    """--allow LABEL, repeatable, as drive.py has it: a never-open row this run may enter (the owner's word, per row)."""
    ap.add_argument("--allow", action="append", default=[], help="a never-open label this run may enter")


def add_audio_argument(ap):
    """Register --allow-audio / --headphones to permit audio-output settings when headphones are attached."""
    ap.add_argument("--allow-audio", "--headphones", dest="allow_audio", action="store_true",
                    help="allow audio-output settings (beeps, volumes, audio signals, 4ch monitoring; never Screen Reader)")


def allowed_or_exit(labels) -> str:
    """Exit on a label no allowance opens (the cards, Initialize, Reset Network Set., credentials); print and return
    the allowance's words for the proof lines ("" with none)."""
    for label in labels:
        why = safety.allow_refused(label)
        if why:
            sys.exit(f"{label!r}: {why}")
    shut = [x for x in labels if x not in safety.ROW_QUESTIONS]     # a row's own question is said by row_questions_or_exit
    if shut:
        print(f"operator allowed these never-open rows: {', '.join(repr(x) for x in shut)}", flush=True)
    return safety.allowance(labels)


# --info-ok: the phrase naming a notice is the notice's whole text as written (info_ok_or_exit), compared by its letters,
# digits and single spaces alone (notice_words: punctuation and glyphs ignored, in the phrase and in the notice alike)
INFO_OK_MIN = 12                # letters and digits, at least
INFO_OK_WORDS = 3               # words, at least
INFO_OK_SLACK = 10              # the notice's letters and digits the phrase may leave unaccounted for (an icon, a slip)
INFO_OK_SIGNS = set("\\^$*+{}[]|")     # a regular expression's own signs, which no notice's text holds: refused


def add_info_ok_argument(ap) -> None:
    """--info-ok "ROW=PHRASE", repeatable, one row each, as kit/crawl_run.py and kit/prove_run.py take it: after Right on
    that row, the OK of the information notice whose whole text PHRASE is (by its letters, digits and spaces: notice_words)
    is taken, so the screen behind it is walked or proved (proving.screens.pass_named_notice judges the notice). Without
    it nothing changes: a notice is recorded, never passed."""
    ap.add_argument("--info-ok", action="append", default=[], metavar="ROW=PHRASE",
                    help="after Right on ROW, take the OK of the information notice whose whole text is PHRASE, as "
                         "written (its letters, digits and spaces are compared, punctuation and glyphs ignored; at most "
                         f"{INFO_OK_SLACK} of the notice's letters may go unaccounted for), only where the notice asks "
                         "nothing and shows OK alone; one row each, repeatable; without it a notice is recorded, never "
                         "passed")


def add_chose_info_ok_argument(ap) -> None:
    """--chose-info-ok "PHRASE", repeatable: after choosing a table/picker option, take the OK of an information notice
    whose whole text is PHRASE (notice_words), only where the notice asks nothing and shows OK alone."""
    ap.add_argument("--chose-info-ok", action="append", default=[], metavar="PHRASE",
                    help="after choosing a table/picker option, take the OK of an information notice whose whole text is "
                         "PHRASE as written (repeatable; never passes a confirmation, question, or multi-button notice)")


def chose_info_ok_or_exit(values) -> list[str]:
    """--chose-info-ok phrases normalized via notice_words; exits before connecting if any phrase is empty, has regex
    signs or '?', is shorter than INFO_OK_WORDS/INFO_OK_MIN, or reads as a confirmation or never-open screen."""
    out = []
    for given in values or ():
        s = str(given)
        phrase = notice_words(s)
        if not s.strip() or not phrase:
            sys.exit(f"--chose-info-ok {given!r}: give the notice's whole text as written")
        if INFO_OK_SIGNS & set(s):
            sys.exit(f"--chose-info-ok {given!r}: give the notice's whole text as written, with no sign such as "
                     f"{' '.join(sorted(INFO_OK_SIGNS & set(s)))} (compared word for word, never as a pattern)")
        if "?" in safety.fold(s):
            sys.exit(f"--chose-info-ok {given!r}: the phrase asks a question, and a notice that asks is never passed")
        if len(phrase.split()) < INFO_OK_WORDS or sum(c.isalnum() for c in phrase) < INFO_OK_MIN:
            sys.exit(f"--chose-info-ok {given!r}: give at least {INFO_OK_WORDS} words and {INFO_OK_MIN} letters: the "
                     "notice's whole text as written")
        why = safety.confirmation(s) or safety.plain_view(safety.screen_refused, s)
        if why:
            sys.exit(f"--chose-info-ok {given!r}: the phrase reads as what no notice passed may say ({why})")
        if phrase not in out:
            out.append(phrase)
    for phrase in out:
        print(f"--chose-info-ok: after choosing an option, the OK of an information notice reading {phrase!r} is taken",
              flush=True)
    return out


def notice_words(text) -> str:
    """A notice's text, or a phrase naming one, as --info-ok compares them: folded (safety.fold), case folded, its words
    alone, one space between ("Still/Mv." is "still mv"); a word is a run of letters and digits, an apostrophe inside it
    kept, so a negation stays one word ("isn't", "can't"; a curly apostrophe written straight); punctuation and glyphs
    ("☑") left out."""
    t = safety.fold(text).casefold().replace("\u2019", "'")
    return " ".join(re.findall(r"[^\W_]+(?:'[^\W_]+)*", t))


def joined(text, names) -> str | None:
    """The first of `names` (a never-open name or a confirmation's word, as written: "delete all", "reset") that a reading
    of `text` holds run together inside one of its words, its signs left out, or None. A word is what the reading's
    spaces part, so a name read across two words ("camera settings" holds "erase", "Pre-Capture Settings" "reset", "lens
    end" "send") is no hit, and the readings are those spaced as read (safety.plain_view of safety.readings: as read,
    folded, OCR's capital I as an l, slips undone), never the guards' run-together view, which takes every space out and
    so reads names across words. A name of several words is a hit anywhere inside one word ("Deleteall", "alldata"); a
    name of one word only where that word holds more than it, and what is beside it is no single letter ("SettingReset",
    "Formatthe"; never "Rotate" alone, the word "preset" or "deleted"). Names shorter than four letters are left out.
    The notice path's one check of words run together (--info-ok: a notice's text, CONFIRM_NAMES in proving.screens, and
    a row's name, run_together_refused), each word list made from camkit.safety's own."""
    keys = [(n, re.sub(r"[^a-z0-9]", "", n.lower()), " " in n.strip()) for n in names]
    for r in safety.plain_view(safety.readings, text):
        for word in r.split():
            al = re.sub(r"[^a-z0-9]", "", word)
            for name, key, spaced in keys:
                at = al.find(key) if len(key) >= 4 else -1
                while at >= 0:
                    beside = [x for x in (al[:at], al[at + len(key):]) if x]
                    if spaced or (beside and all(len(x) >= 2 for x in beside)):
                        return name
                    at = al.find(key, at + 1)
    return None


def _never_open_words() -> tuple:
    """The never-open list's names written out plainly: its actions', each other pattern that is letters, digits, spaces
    and signs alone ("screen reader", "audio signal", "access authen"), and "reset", for run_together_refused. A
    pattern's look-aheads and look-behinds, which only say where it may not match, are left out first, the innermost
    first ("cloud(?!y(?![a-z])|yweather)" is "cloud"): joined judges what is beside a name by its own rule."""
    def bare(p: str) -> str:
        while (q := re.sub(r"\(\?<?[=!][^()]*\)", "", p)) != p:
            p = q
        return p
    plain = [p for p in map(bare, (*safety._IDENTITY, *safety._CREDENTIALS, *safety._ANYWHERE, *safety._MOTION,
                                   *safety._NETWORK_SETTINGS)) if re.fullmatch(r"[a-z0-9 ./&'-]+", p)]
    return tuple(sorted({*safety._ACTION_NAMES, *plain, "reset"}))


def run_together_refused(row: str) -> str | None:
    """Why the row name `row` is refused for --info-ok read with its words run together inside one word ("Settingreset",
    "Screenreader", "Steady.Shot"), or None: a word of a reading of it spaced as read (safety.plain_view of
    safety.readings) that had signs in it is never-open with them left out (safety.never_open, which judges that one
    word alone: "steady.shot"), or a word holds one of the never-open list's names run together (joined,
    _never_open_words). A name read across two words, or a word that is a name alone ("File Format", "Zoom Ring Rotate",
    "Time Code Preset"), is safety.path_refused's to judge, which info_ok_or_exit asks first: it reads a
    name with its spaces taken out or its CamelCase set apart too ("DeleteAll", "ScreenReader"), as the walker judges the
    lit row before it opens it (camkit.live), and this check adds the words run together that no space or capital
    marks."""
    for r in safety.plain_view(safety.readings, row):
        for word in r.split():
            al = re.sub(r"[^a-z0-9]", "", word)
            why = safety.never_open(al) if al != word else None
            if why:
                return why
    name = joined(row, _never_open_words())
    return f"never-open: {name} (its words run together)" if name else None


def info_ok_or_exit(values, rows=None, labels=None) -> dict:
    """--info-ok's values as {row: the phrase's words (notice_words)}: each one row and the notice's whole text as
    written, compared by its letters, digits and single spaces (proving.screens.pass_named_notice). Exits before anything
    connects on a value without "=", a row or a phrase missing, a row named twice, a row with a label that is no row
    label the kit knows (`labels`: the definition's row labels by default, row_labels; the runners add the page model's
    or the map's), a row of which any label is on the never-open list, of any class (safety.path_refused, in every
    reading it judges, its words run together or split too, as the walker judges the lit row), or is so read with its
    words run together inside one word (run_together_refused); a phrase with a regular expression's own sign in it
    (INFO_OK_SIGNS: it is never a pattern) or a question mark (a notice that asks is never passed), of fewer than
    INFO_OK_WORDS words or INFO_OK_MIN letters and digits, or that itself reads as a confirmation (safety.confirmation) or
    names what the never-open list holds (safety.screen_refused, in the readings spaced as read: safety.plain_view, as
    proving.screens.pass_named_notice judges the notice; a phrase is prose, and read with every space taken out "a
    different screen" holds "ntsc"); and, given `rows` (kit/prove_run.py's --rows), a row --rows does not name. Prints the
    rows named, as allowed_or_exit does."""
    known = {safety.plain(x) for x in (row_labels(definition()) if labels is None else labels) if isinstance(x, str)}
    out = {}
    for v in values or ():
        row, _, given = str(v).partition("=")
        row, phrase = " ".join(row.split()), notice_words(given)
        if not safety.plain(row) or not given.strip():          # no "=" leaves no phrase
            sys.exit(f"--info-ok {v!r}: give one row and the notice's whole text, ROW=PHRASE")
        if any(safety.plain(r) == safety.plain(row) for r in out):
            sys.exit(f"--info-ok: {row!r} is named twice")
        unknown = [x for x in row.split(" > ") if safety.plain(x) not in known]
        if unknown:
            sys.exit(f"--info-ok: {', '.join(map(repr, unknown))} is no row label the kit knows (the definition's menu or "
                     "the page model): name the row as the camera writes it")
        why = safety.path_refused(row.split(" > ")) or run_together_refused(row)
        if why:
            sys.exit(f"--info-ok: {row!r} is never opened ({why}), so no notice of it is passed")
        if INFO_OK_SIGNS & set(given):
            sys.exit(f"--info-ok {row!r}: give the notice's whole text as written, one unbroken phrase with no sign such "
                     f"as {' '.join(sorted(INFO_OK_SIGNS & set(given)))} (it is compared word for word, never as a "
                     "pattern)")
        if "?" in safety.fold(given):
            sys.exit(f"--info-ok {row!r}: the phrase asks a question, and a notice that asks is never passed")
        if len(phrase.split()) < INFO_OK_WORDS or sum(c.isalnum() for c in phrase) < INFO_OK_MIN:
            sys.exit(f"--info-ok {row!r}: give at least {INFO_OK_WORDS} words and {INFO_OK_MIN} letters: the notice's "
                     "whole text as written")
        why = safety.confirmation(given) or safety.plain_view(safety.screen_refused, given)
        if why:
            sys.exit(f"--info-ok {row!r}: the phrase reads as what no notice passed may say ({why})")
        if rows is not None and not any(safety.plain(r.split(" / ")[0]) == safety.plain(row) for r in rows):
            # a table's cell is named "<row> / <cell>" (proving.tables.in_scope): its row is the part before " / "
            sys.exit(f"--info-ok: {row!r} is not one of the rows named with --rows")
        out[row] = phrase
    for row, phrase in out.items():
        print(f"--info-ok: after Right on {row!r} the OK of the information notice reading {phrase!r} is taken",
              flush=True)
    return out


def row_questions_or_exit(labels, only: bool = False) -> set:
    """The rows of a run's --allow whose own question the kit may answer with OK (safety.ROW_QUESTIONS: Exposure Std.
    Adjust's on the a1 II), the owner's word carried by the run (proving.screens.ROW_QUESTION, pass_row_question). With
    `only` (kit/crawl_run.py, whose --allow names such a row and nothing else) any other label exits before anything
    connects; without it (kit/prove_run.py, whose --allow also names never-open rows) the others are left to
    allowed_or_exit. Each row taken is said."""
    rows = {x for x in labels or () if x in safety.ROW_QUESTIONS}
    other = [x for x in labels or () if x not in safety.ROW_QUESTIONS]
    if only and other:
        sys.exit(f"--allow {other[0]!r}: no question the kit may answer (this run's --allow names only a row whose own "
                 f"question the kit knows: {', '.join(sorted(safety.ROW_QUESTIONS))}); nothing was sent to the camera")
    for row in sorted(rows):
        print(f"--allow {row!r}: the question it asks before it opens is answered with OK, on that row alone, where the "
              "screen reads as that question word for word", flush=True)
    return rows


def confirm_phrase_or_exit(value, flag: str = "--confirm") -> str:
    """A run's --confirm "SCREEN TEXT" without --owner (kit/drive.py, kit/tools/card_actions.py) as the phrase's words
    (notice_words): the whole text of the one screen the run will answer, compared as --info-ok compares a notice's
    (proving.screens.notice_cover: its words in order, at most INFO_OK_SLACK letters left over). It lifts the shape check
    (safety.enter_refused) for one Enter on that screen alone, never the confirmation words (a review: a
    flag an agent types lifted every Enter of the run): a screen that asks to format, delete or reset goes only by the
    owner route, drive.py --owner --confirm, whose row name the person at the terminal types. Exits before anything
    connects on a bare flag, a phrase with a pattern's sign, one of fewer than INFO_OK_WORDS words or INFO_OK_MIN letters,
    or one that reads as a confirmation (safety.confirmation_refused) or names what the never-open list holds."""
    if value is True or not str(value or "").strip():
        sys.exit(f"{flag} on a run without --owner names the one screen it answers: {flag} \"SCREEN TEXT\", the screen's "
                 "whole text as written (compared as --info-ok compares a notice's). It lifts the shape check for that "
                 "one Enter, never the confirmation words: a format, a delete or a reset goes only by the owner route "
                 "(drive.py --owner --confirm)")
    given, phrase = str(value), notice_words(value)
    if INFO_OK_SIGNS & set(given):
        sys.exit(f"{flag} {given!r}: give the screen's whole text as written, with no sign such as "
                 f"{' '.join(sorted(INFO_OK_SIGNS & set(given)))} (it is compared word for word, never as a pattern)")
    if len(phrase.split()) < INFO_OK_WORDS or sum(c.isalnum() for c in phrase) < INFO_OK_MIN:
        sys.exit(f"{flag} {given!r}: give at least {INFO_OK_WORDS} words and {INFO_OK_MIN} letters: the screen's whole "
                 "text as written")
    why = safety.confirmation_refused(given) or safety.plain_view(safety.screen_refused, given)
    if why:
        sys.exit(f"{flag} {given!r}: the screen reads as what only the owner route answers ({why}): drive.py --owner "
                 "--confirm, the row's name typed at the terminal; nothing was sent to the camera")
    print(f"{flag}: one Enter, on the screen reading {phrase!r} alone, past the shape check (never the confirmation "
          "words)", flush=True)
    return phrase


def screen_named(phrase: str, lines) -> str:
    """Why the screen whose OCR lines are `lines` is not the one `phrase` (confirm_phrase_or_exit's words) names, or "":
    proving.screens.notice_cover, every line counted (its buttons too), no word of three letters or more left out and at
    most INFO_OK_SLACK letters or digits over."""
    from proving.screens import notice_cover
    cover = notice_cover(phrase, list(lines or ()))
    if cover is None:
        return "the screen's words are not the phrase's, in order"
    left, why = cover
    if why or left > INFO_OK_SLACK:
        return f"the screen has {left} letters or digits beyond the phrase{f', {why}' if why else ''}"
    return ""


def notes_named_or_exit(values, rows) -> dict:
    """--info-ok for a prover that passes a note Right on one of `rows` opens before the row's own screen (Mode Dial
    Control Set's, kit/provers/mode_switch.py, afreg_run.py and framepos_run.py: proving.screens.pass_note): each value
    judged as info_ok_or_exit judges it, its row one of `rows`, and put into proving.screens.INFO_OK, the dict the notes
    are passed by. Since such a note's OK goes only as --info-ok names it, or where the camera refuses MENU on
    it and OK is its only button (camkit.live.leave_notice). Exits before anything connects on a value refused."""
    from proving import screens
    named = info_ok_or_exit(values, rows) if values else {}
    screens.INFO_OK.update(named)
    return named


def info_ok_for(named: dict, row: str):
    """The phrase --info-ok names for the row `row` ("A > B" for a submenu's row; info_ok_or_exit's {row: phrase},
    compared as safety.plain compares them, whole), or None."""
    want = safety.plain(row)
    return next((p for r, p in (named or {}).items() if want and safety.plain(r) == want), None)


SCOPE_FILE = "scope_draft.json"       # the camera's reviewed scope, in pass 1's run (proving.jobs reads it)
LEGACY_SCOPE_FILE = "pass2_scope_draft.json"


def reviewed_scope() -> Path:
    """The camera's reviewed scope, runs/<model>_fw<fw>/kit2_pass1/scope_draft.json (falling back to
    pass2_scope_draft.json when present): the file proving.jobs takes the rows to prove and the owner's dated
    decisions from (proving.base.PASS1)."""
    from proving import base
    scope = base.PASS1 / SCOPE_FILE
    if scope.exists():
        return scope
    legacy = base.PASS1 / LEGACY_SCOPE_FILE
    return legacy if legacy.exists() else scope


def add_network_argument(ap) -> None:
    """--network, as drive.py, crawl_run.py and prove_run.py take it: for drive.py and crawl_run.py a look lap, which
    opens every menu row to look at but what safety.look_lap_refused refuses (OWNER_NEVER's, a row whose opening acts,
    a format, delete or reset not yet seen opened on this body)
    (docs/decisions/0024); for all three, the options a dated owner decision in the reviewed scope names ({"lifts":
    "network", ...}: network_decided_or_exit) may be chosen. Without it nothing changes (docs/decisions/0008)."""
    ap.add_argument("--network", action="store_true",
                    help="a look lap (drive.py, crawl_run.py): open every menu row to look at, local readers only and "
                         "no screen's text kept, but what never opens and a format, delete or reset not yet seen "
                         "opened here (docs/decisions/0024); choose only the options a dated owner decision in the "
                         "reviewed scope names (\"lifts\": \"network\"; docs/decisions/0008)")


LOOK_LAP = ("a look lap (--network, local readers only, no screen's text kept): every menu row opens to look at, but what "
            "never opens and a format, delete or reset not yet seen opened on this body, whose first open is the owner's "
            "own run (docs/decisions/0024)")


def log_network_decided(run, rows: dict, options=None) -> None:
    """The rows a network decision opens for this run, in its events.jsonl ("network_decided": {row: date}, and the
    options it lets the kit choose), and the run's folder marked as a --network run's (camkit.vlm.LOCAL_MARKER): the
    tools that read its frames later (kit/crawl_labels.py, kit/tiebreak.py, kit/tools/reread_proofs.py...) then ask
    local readers only (camkit.vlm.local_only_runs)."""
    from camkit import vlm
    vlm.mark_local_only(run.dir)
    run.log("network_decided", rows=dict(rows), options=dict(options or {}), scope=str(reviewed_scope()))


def network_decided_or_exit(run=None, look: bool = False) -> tuple:
    """({row: the decision's date}, {row: [the options it lets the kit choose]}, the words a proof's allowance carries)
    of the dated owner decisions in the reviewed scope (reviewed_scope) that open Wi-Fi and Bluetooth rows
    (camkit.safety.network_decided, network_options), for a run given --network: stops, before anything connects and
    with nothing sent, when the camera has no reviewed scope (the template's decisions are no owner's), when the file
    cannot be read, when any such decision, a row or an "options" it names is refused (credentials, identity, an
    action, the serial number, a vague name, no valid date or no why), or, but on a look lap (`look`: drive.py,
    crawl_run.py, which open every row to look at but what safety.look_lap_refused refuses, docs/decisions/0024, a
    decision naming the options a run may choose), when no decision opens a row. Sets camkit.vlm.LOCAL_ONLY (a --network
    run asks local readers
    only), prints the dated rows (an address screen marked: only drive.py opens one; a row with no option named: to look
    only) and, given the run, logs them (log_network_decided); a run that knows its folder only later logs them
    itself."""
    from camkit import paths, vlm
    f = reviewed_scope()
    if not f.is_file():
        # a --network run reads the owner's decisions and statements from the reviewed scope, and without one it does
        # not start (the maintainer)
        sys.exit(f"--network reads the owner's decisions and statements from the camera's reviewed scope, and there is "
                 f"no reviewed scope ({paths.shown(f)}): nothing was sent to the camera. The owner starts one at their "
                 "own terminal with kit/tools/owner_statement.py cards (the blank-cards statement a look lap's first "
                 "opens need); a dated owner decision under its \"decisions\", {\"date\": \"YYYY-MM-DD\", \"lifts\": "
                 "\"network\", \"rows\": [\"<row as the camera writes it>\"], \"why\": \"<the owner's words>\", "
                 "\"options\": {\"<row>\": [\"<option>\"]}}, names the options the kit may choose (docs/decisions/0008, "
                 "0024).")
    scope = decisions_scope_or_exit(f, "--network")
    rows, refusals = safety.network_decided(scope)
    if refusals:
        sys.exit("--network: the reviewed scope's network decisions name what no decision opens, so nothing was sent "
                 f"to the camera ({paths.shown(f)}):\n" + "\n".join(f"  {r}" for r in refusals)
                 + "\nTake those rows out of the decision (they stay by hand, docs/decisions/0008 and 0009), then run "
                   "again.")
    if not rows and not look:
        sys.exit(f"--network: no dated owner decision in {paths.shown(f)} opens a row (\"lifts\": \"network\", \"date\", "
                 "\"rows\", \"why\"): nothing was sent to the camera")
    options = safety.network_options(scope)
    vlm.LOCAL_ONLY = True
    if rows:
        print("the owner decided that the kit may open these Wi-Fi and Bluetooth rows remotely (--network; local "
              "readers only):", flush=True)
    for row, day in rows.items():
        how = ("an address screen: only drive.py opens it, field names only" if safety.address_screen(row) else
               f"may choose {', '.join(options[row])}" if options.get(row) else "to look only")
        print(f"   {row}, {day} ({safety.lift_class(row)}; {how})", flush=True)
    if run is not None:
        log_network_decided(run, rows, options)
    return rows, options, safety.network_allowance(rows, options)


def _no_duplicate_keys(pairs):
    """json's object_pairs_hook: an object whose keys repeat is refused, never read as its last copy (a second "rows" or
    "link_loss" would otherwise stand in for the first unseen: a review)."""
    keys = [k for k, _ in pairs]
    twice = sorted({k for k in keys if keys.count(k) > 1})
    if twice:
        raise ValueError(f"the key {twice[0]!r} is written twice in one object")
    return dict(pairs)


def scope_tracked(f: Path) -> str:
    """Why the reviewed scope `f` is refused as a file git tracks, or "": a decision is the camera owner's and lives in
    their runs/, never in the public codebase (docs/decisions/0018), where every clone would carry it. Git is asked in
    the file's own folder; outside any repository nothing tracks it. When git cannot be asked although a repository
    holds the file, it is refused: nothing then says it is not tracked."""
    import subprocess
    f = Path(f).resolve()
    repo = next((p for p in (f.parent, *f.parents) if (p / ".git").exists()), None)
    if repo is None:
        return ""
    try:
        r = subprocess.run(["git", "-C", str(f.parent), "ls-files", "--error-unmatch", f.name], capture_output=True,
                           text=True, encoding="utf-8", timeout=30)
    except (OSError, subprocess.SubprocessError) as e:
        return f"git could not be asked whether it tracks the file ({type(e).__name__}), and a repository holds it"
    if r.returncode == 0:
        return "git tracks it: a decision is the owner's own and is never committed (docs/decisions/0018)"
    if r.returncode == 1:
        return ""                       # git's answer for a file it does not track (ls-files --error-unmatch)
    # any other answer (128: git could not read the repository, a safe.directory refusal...) says nothing of it
    return (f"git answered {r.returncode} when asked whether it tracks the file, and a repository holds it: nothing "
            "says it is not tracked (2026-11-14, a review)")


def decisions_scope_or_exit(f: Path, flag: str) -> dict:
    """The reviewed scope `f` read for its dated decisions (`flag`: the run's --network or --owner, for the words), or
    the run stops before anything connects: a file that cannot be read, JSON that writes a key twice in one object
    (_no_duplicate_keys), and a file git tracks (scope_tracked)."""
    from camkit import paths
    try:
        scope = json.loads(Path(f).read_text(encoding="utf-8"), object_pairs_hook=_no_duplicate_keys)
    except (OSError, ValueError) as e:
        sys.exit(f"{flag}: the reviewed scope {paths.shown(f)} cannot be read ({type(e).__name__}: {e}): nothing was "
                 "sent to the camera")
    why = scope_tracked(f)
    if why:
        sys.exit(f"{flag}: the reviewed scope {paths.shown(f)} is refused: {why}; nothing was sent to the camera")
    return scope


def statements_scope_or_exit(flag: str) -> tuple:
    """(the camera's reviewed scope as read, its file) for the owner's statements (camkit.statements): {} where the
    camera has none yet; one that cannot be read or that git tracks stops the run (decisions_scope_or_exit)."""
    f = reviewed_scope()
    return (decisions_scope_or_exit(f, flag) if f.is_file() else {}), f


def cards_statement_refused(flag: str) -> str:
    """Why the camera's reviewed scope holds no current blank-cards statement (camkit.statements.cards_refused: what to
    do, in plain words), or "": what a row's first open on the body needs (camkit.first_open). Where it holds one, its
    date is said: a statement holds until the owner withdraws it."""
    from camkit import statements
    scope = statements_scope_or_exit(flag)[0]
    why = statements.cards_refused(scope)
    if not why:
        print(f"the owner said on {statements.latest(scope, 'cards')[0]['date']} that the cards in the camera hold "
              "nothing they want kept (withdraw it with kit/tools/owner_statement.py cards --withdraw)", flush=True)
    return why


def known_places(model=None) -> list:
    """The menu places the kit knows, each a tuple of labels from the tab: (tab, group, row) for every menu row of the
    camera's definition and every row of the page scan's pages (model: {page key: page}, its breadcrumb "Tab > Group"),
    and (tab, group, row, ...) for every setting's row path of the definition. What an owner decision's row is told by
    (camkit.safety.owner_row_refused: a label alone must be in exactly one place, a path's tab, group and row in one)."""
    from camkit import definitions
    out = []
    target = definitions.active(required=False)
    if target is not None and target.exists():
        try:
            doc = read_json(target)
        except (OSError, ValueError):
            doc = {}
        for m in doc.get("menu") or []:
            if isinstance(m, dict):
                out.append((m.get("tab"), m.get("group"), *(m.get("path") or [m.get("label")])))
        for s in doc.get("settings") or []:
            if isinstance(s, dict) and isinstance(s.get("row"), list):
                out.append((s.get("tab"), s.get("group"), *s["row"]))
    for page in (model or {}).values():
        crumb = [x.strip() for x in str((page or {}).get("breadcrumb") or "").split(" > ")]
        if len(crumb) < 2:
            continue
        for row in (page or {}).get("rows") or []:
            out.append((crumb[0], crumb[1], row.get("label")))
    return [tuple(p) for p in out if all(isinstance(x, str) and x.strip() for x in p)]


def add_owner_argument(ap) -> None:
    """--owner, kit/drive.py's alone: open the row a dated owner decision in the reviewed scope names ({"lifts":
    "owner", ...}: owner_decided_or_exit), as the last label of --path, one per run. Without it nothing changes: every
    such row stays closed (docs/decisions/0004, 0005, 0008 and 0009)."""
    ap.add_argument("--owner", action="store_true",
                    help="open the row a dated owner decision in the reviewed scope names (\"lifts\": \"owner\"; "
                         "docs/decisions/0008), as the last label of --path: to look only, unless it names options, or "
                         "confirmations for a run given --confirm; without it every such row stays closed")


def log_owner_decided(run, rows: dict) -> None:
    """The owner rows a run was given, in its events.jsonl ("owner_decided"), and its folder marked twice: as a
    --network run's (camkit.vlm.LOCAL_MARKER: local readers only) and as one no batch tool reads with any reader
    (camkit.vlm.NO_READER_MARKER), since its frames may show credentials, the serial number or values the owner chose
    to log (docs/decisions/0009)."""
    from camkit import vlm
    vlm.mark_local_only(run.dir)
    vlm.mark_no_reader(run.dir)
    run.log("owner_decided", rows={e: {k: v for k, v in i.items() if k != "why"} for e, i in rows.items()},
            scope=str(reviewed_scope()))


def owner_decided_or_exit(model=None) -> dict:
    """{entry: info} of the dated owner decisions in the reviewed scope (camkit.safety.owner_decided, the menu places
    known_places gives), for a kit/drive.py run given --owner: stops, before anything connects and with nothing sent,
    when the camera has no reviewed scope, when it cannot be read or git tracks it (decisions_scope_or_exit), when any
    owner decision, a row, an option or a confirmation it names is refused, or when no owner decision opens a row. Sets
    camkit.vlm.LOCAL_ONLY (local readers only) and prints each row with what the decision lets the run do."""
    from camkit import paths, vlm
    f = reviewed_scope()
    if not f.is_file():
        sys.exit(f"--owner opens only a row a dated owner decision in the camera's reviewed scope names, and there is no "
                 f"reviewed scope ({paths.shown(f)}): nothing was sent to the camera. Write the owner's decision under "
                 "\"decisions\": {\"date\": \"YYYY-MM-DD\", \"lifts\": \"owner\", \"rows\": [\"<row, or Tab > Group > "
                 "Row>\"], \"why\": \"<the owner's words>\"} (docs/decisions/0008).")
    scope = decisions_scope_or_exit(f, "--owner")
    got = safety.owner_decided(scope, known_places(model))
    if got["refusals"]:
        sys.exit("--owner: the reviewed scope's owner decisions name what no decision opens, so nothing was sent to the "
                 f"camera ({paths.shown(f)}):\n" + "\n".join(f"  {r}" for r in got["refusals"])
                 + "\nTake those out of the decision (docs/decisions/0008), then run again.")
    if not got["rows"]:
        sys.exit(f"--owner: no dated owner decision in {paths.shown(f)} opens a row (\"lifts\": \"owner\", \"date\", "
                 "\"rows\", \"why\"): nothing was sent to the camera")
    vlm.LOCAL_ONLY = True
    print("the owner decided that the kit may open these rows remotely (--owner; drive.py alone, one per run, local "
          "readers only):", flush=True)
    for entry, info in got["rows"].items():
        print(f"   {entry}, {info['date']} ({info['class']}; {safety.owner_said(info)})", flush=True)
    return got["rows"]


_DEFINITION = {}          # the camera's definition as last read, by its file's path, time and size (definition)


def definition() -> dict:
    """The camera's definition (camkit.definitions.active) as read, {} when there is none or it cannot be read; read
    again only when its file changed (crawl_run.go_to asks for its group names on every row a run goes to)."""
    from camkit import definitions
    target = definitions.active(required=False)
    try:
        st = target.stat() if target is not None else None
    except OSError:
        st = None
    if st is None:
        return {}
    key = (str(target), st.st_mtime_ns, st.st_size)
    if key not in _DEFINITION:
        try:
            doc = read_json(target)
        except (OSError, ValueError):
            doc = {}
        _DEFINITION.clear()
        _DEFINITION[key] = doc if isinstance(doc, dict) else {}
    return _DEFINITION[key]


def _settings(doc) -> list:
    return [s for s in (doc or {}).get("settings") or [] if isinstance(s, dict)]


def _path(s: dict) -> list:
    """A definition setting's `row` path, a list of labels ([] when it has none, or one that is not)."""
    path = s.get("row")
    return path if isinstance(path, list) and path and all(isinstance(x, str) for x in path) else []


def value_names(s: dict) -> set:
    """The names a definition's setting gives its values and options (docs/DATA_CONTRACTS.md): each label of its
    `values`, each main option of its `option_tree` and each choice under one, and its `under_option`."""
    out = {v[1] for v in s.get("values") or [] if isinstance(v, list) and len(v) > 1 and isinstance(v[1], str)}
    for o in s.get("option_tree") or []:
        if isinstance(o, dict):
            out |= {o["label"]} if isinstance(o.get("label"), str) else set()
            out |= {v[1] for v in o.get("options") or [] if isinstance(v, list) and len(v) > 1 and isinstance(v[1], str)}
    if isinstance(s.get("under_option"), str):
        out.add(s["under_option"])
    return {x for x in out if x.strip()}


def row_labels(doc) -> set:
    """The row labels of a camera's definition: its menu's, and each setting's `row` path but the options in it. A path
    names an option of a row and then the rows of the page that option opens (docs/DATA_CONTRACTS.md, "Where a setting
    sits on the camera": "Picture Profile > PP2 > Black Gamma > Level", "Recognition Target > Auto > Car/Train"): an
    element that is the setting's `under_option`, or one of the value or option names (value_names) of a setting placed
    on the path up to it (the row's own setting), is that option, never a row label."""
    settings = _settings(doc)
    own = {}
    for s in settings:
        if _path(s):
            own.setdefault(tuple(_path(s)), set()).update(value_names(s))
    out = {m.get("label") for m in (doc or {}).get("menu") or [] if isinstance(m, dict)}
    for s in settings:
        path = _path(s)
        out |= {x for i, x in enumerate(path) if not i or (x != s.get("under_option") and x not in own.get(tuple(path[:i]), ()))}
    return {x for x in out if isinstance(x, str) and x.strip()}


def _model_rows(model) -> list:
    return [row for _, row in _page_rows(model)]


def _page_rows(model) -> list:
    """[(the page's group: its breadcrumb's second part, or "", a row)] for each row of each page of the page model."""
    out = []
    for page in (model or {}).values():
        if isinstance(page, dict):
            crumb = str(page.get("breadcrumb") or "").split(" > ")
            out += [(crumb[1] if len(crumb) > 1 else "", row) for row in page.get("rows") or [] if isinstance(row, dict)]
    return out


def _shown_values(row: dict) -> set:
    """Every value a page model shows beside one row: its value, and each reader's reading of it."""
    said = [row.get("value"), *(((row.get("readings") or {}).get("value") or {}).values())]
    return {v for v in said if isinstance(v, str) and v.strip()}


def row_values(model=None) -> dict:
    """{a row's label: the values the kit knows for it}: each value and option name (value_names) of every setting of the
    camera's definition whose row path ends in that label, and every value each page of the page model (model: {page
    key: page}) shows beside a row, filed under every reading the page model keeps of that row's label (row_readings:
    the value shown beside OCR's "LANIP Address Setting" counts for the vision reader's "IP Address Setting" too,
    ), every reader's reading of the value included. safety.blocker_known and label_alone judge a row's label
    and a value together by it."""
    out = {}
    for s in _settings(definition()):
        if _path(s):
            out.setdefault(_path(s)[-1], set()).update(value_names(s))
    for row in _model_rows(model):
        for label in dict.fromkeys(row_readings(row)):
            out.setdefault(label, set()).update(_shown_values(row))
    return out


def cut_names(doc) -> dict:
    """{a row label the screen cuts with an ellipsis, compared plain: {the name the camera's definition gives each setting
    whose row path ends in it, compared plain: its value and option names (value_names)}}: "Face Priority in Mul..." ->
    {"face priority in multi metering": {"On", "Off"}}. drive.glued_icon ties a lit row that shows more of such a label
    than the page scan read to it by these names."""
    out = {}
    for s in _settings(doc):
        path = _path(s)
        if path and isinstance(s.get("name"), str) and re.search(r"(?:\.\.\.|…)\s*$", path[-1]):
            out.setdefault(safety.plain(path[-1]), {}).setdefault(safety.plain(s["name"]), set()).update(value_names(s))
    return out


def defined_values() -> dict:
    """{a row's label: the value and option names the camera's definition gives the settings whose row path ends in that
    label} (value_names), the definition's alone: never a value a page model shows, which is the value the owner's camera
    held. What a withholding run shows of an option list (camkit.safety.kept_screen's options)."""
    out = {}
    for s in _settings(definition()):
        if _path(s):
            out.setdefault(_path(s)[-1], set()).update(value_names(s))
    return out


def known_values(model=None) -> set:
    """The values the kit knows for the menu's rows: each value and option name (value_names) of every setting of the
    camera's definition that is placed on a row (`row`: the options a row path names among them, row_labels), and every
    value each page of the page model (model: {page key: page}) shows beside a row, every reader's reading of it
    included ("Auto" beside IP Address Setting). safety.screen_fields and safety.address_fields never keep a line that
    is one of these, and known_labels holds none of them. A function list's values (a Custom Key's, an Fn Menu slot's)
    are row labels too: they count as values, failing closed (such a label is withheld where a --network run withholds a
    screen); a setting on no row (a My Menu item, whose values are every row label) gives none."""
    out = set()
    for s in _settings(definition()):
        if _path(s):
            out |= value_names(s)
    for row in _model_rows(model):
        out |= _shown_values(row)
    return out


def known_labels(model=None) -> set:
    """The menu's row labels the kit knows: every menu and setting row label of the camera's definition (row_labels:
    never an option a setting's row path names, such as Recognition Target's "Auto"), and those row labels of the page
    model (model: {page key: page}) that look like a label alone (label_alone): a page model's label is a reading, and
    one read with the row's value glued on ("Edit Device Name ILCE-...", "IP Address: 192.0.2.10", "Wi-Fi ConnectOn")
    would otherwise be kept whole; none that is one of the values the kit knows (known_values: a value that is also some
    row's label, "Auto" or a Custom Key's function, is withheld). A row's label is no value: safety.screen_fields keeps a
    line that is wholly one of these, and withholds the rest of a screen whose text a --network run withholds."""
    defined = row_labels(definition())
    told = {safety.plain(v) for v in known_values(model)}
    read = {x for x in (row.get("label") for row in _model_rows(model)) if isinstance(x, str) and x.strip()}
    values = row_values(model)
    labels = defined | {x for x in read if label_alone(x, defined, values, read)}
    return {x for x in labels if safety.plain(x) not in told}


def blocker_labels(model=None) -> set:
    """The labels a notice's blocker is named by (camkit.coverage.blocker_of, on what follows "as follows"): every row
    label and setting name of the camera's definition, as the coverage ledger names a blocker (camkit.coverage.
    known_labels: an item of a table among them, "Focus Mode Dial" under Mode Dial Control Set), and the menu's row
    labels the kit knows (known_labels, the page model's among them). None is withheld for being some row's value too
    ("Shoot Mode" and "Touch Operation" are Fn functions as well): blocker_of keeps the label alone, never what follows
    it, and the longest label the notice starts with, so a missing longer one ("Focus Mode Dial") gave the shorter
    ("Focus Mode") and a withheld one gave none (the first grey-row run on the a1 II). known_labels' own
    withholding is for a screen's text a --network run keeps (safety.screen_fields)."""
    from camkit import coverage
    return coverage.known_labels(definition()) | known_labels(model)


def known_groups(model=None) -> set:
    """The menu's group names the kit knows, for safety.group_refused: the camera's definition's menu groups and each
    page model page's group (its breadcrumb's second part, "Network > FTP Transfer")."""
    out = {m.get("group") for m in definition().get("menu") or [] if isinstance(m, dict)}
    for page in (model or {}).values():
        crumb = str((page or {}).get("breadcrumb") or "").split(" > ") if isinstance(page, dict) else []
        out |= {crumb[1]} if len(crumb) > 1 else set()
    return {x for x in out if isinstance(x, str) and x.strip()}


# what OCR reads a row's icon as, glued to its label or set before it: a letter or two ("G" in "GAirplane Mode On")
_ICON_BEFORE = re.compile(r"[0-9a-z]{1,2} ?")
# a page model's label this short (once plain) is an icon read as letters, never kept as a label alone unless the
# definition has it (a "B" kept as a field name on a menu page); and a withheld screen keeps a line this
# short only where it is a row label of the page shown (safety.screen_fields' page, safety.SHORT_LINE)
SHORT_LABEL = safety.SHORT_LINE


def label_alone(label: str, defined=frozenset(), values=None, bases=()) -> bool:
    """Whether a page model's row label may be kept whole on a screen a --network run withholds (known_labels): a label
    the definition has (`defined`), or one with no "label: value" shape (a colon), no address- or number-like part (two
    numbers joined by a stop or a colon, a run of digits), nothing that names identity or credentials
    (safety.identity_screen: a device's name, an SSID, a pairing), not a label the definition has with more after it (a
    value read glued on: "Wi-Fi Connect On"), and not a row's label (of `defined`, or of `bases`: the labels the page
    model read) followed, with a space or none, by one of that row's known values (`values`, {label: [values]}:
    row_values), with an icon's letter or two read before it or not ("Wi-Fi ConnectOn", "GAirplane Mode On")."""
    if label in defined:
        return True
    seen = safety.plain(label)
    if len(seen) <= SHORT_LABEL:
        return False            # one or two characters: an icon read as letters ("B"), no label the definition has
    if ":" in label or re.search(r"\d[.:]\d|\d{3}", label) or safety.identity_screen(label):
        return False
    if any(seen.startswith(safety.plain(d) + " ") for d in defined if safety.plain(d)):
        return False
    told = {}
    for k, vs in (values or {}).items():
        if isinstance(k, str) and safety.plain(k):
            told.setdefault(safety.plain(k), set()).update(safety.plain(v) for v in vs
                                                           if isinstance(v, str) and safety.plain(v))
    for base in {safety.plain(b) for b in (*defined, *bases) if isinstance(b, str)} - {"", seen}:
        for v in told.get(base, ()):
            for whole in (base + v, f"{base} {v}"):
                if seen == whole or (seen.endswith(whole) and _ICON_BEFORE.fullmatch(seen[:-len(whole)])):
                    return False
    return True


def label_readings(model=None) -> set:
    """Every label the kit knows a menu row by: the camera's definition's row labels (row_labels, its menu's among them)
    and every label and reading the page model (model: {page key: page}) keeps of each row (row_readings). What a tail a
    lit bar carries after a decided row's label, where no value of the row is known, must make no other of
    (camkit.safety.other_label: never "Wi-Fi Connect Settings" for Wi-Fi Connect)."""
    out = set(row_labels(definition()))
    for row in _model_rows(model):
        out |= set(row_readings(row))
    return {x for x in out if isinstance(x, str) and x.strip()}


def row_readings(row: dict) -> list:
    """Every reading a page model keeps of one menu row's label: its label, then each reader's reading of it."""
    said = [row.get("label"), *(((row.get("readings") or {}).get("label") or {}).values())]
    return [t for t in said if isinstance(t, str) and t.strip()]


def network_readings(decided, model=None) -> dict:
    """{row: [{"group", "readings"}]} for the rows a network decision opens: for each menu row of the page model (model:
    {page key: page}) one of whose readings is that row exactly (plain), every reading the page model keeps of it and
    the group of the page it is on (its breadcrumb's second part, "Wired LAN"). safety.network_lifted_row takes another
    reading of it, the row with its page's icon read as letters glued on ("LANIP Address Setting"), only where every
    reading of the row is of the row's class and the glued letters are a word of that group's name (safety.row_read_as,
    glued_icon, lifted_readings)."""
    out = {r: [] for r in decided}
    for group, row in _page_rows(model):
        texts = row_readings(row)
        said = {safety.plain(t) for t in texts}
        for r in decided:
            if safety.plain(r) in said:
                out[r].append({"group": group, "readings": texts})
    return {r: g for r, g in out.items() if g}


def network_values(decided, model=None) -> dict:
    """{row: the values the kit knows for it} for the rows a network decision opens: the value each page of the page
    model (model: {page key: page}) shows beside a row one of whose readings (row_readings: its label, each reader's
    reading of it) is that label, every reader's reading of the value included, as row_values files them, and the
    values the camera's definition gives the settings whose menu row ends in that label. A menu row's bar carries its
    value after its label: safety.network_lifted_row lets that through only where the value is one of these, or, where
    none is known, a short tail naming nothing (safety.unknown_tail)."""
    out = {r: set() for r in decided}

    def of(label):
        return [r for r in decided if safety.plain(r) == safety.plain(label or "")]
    for row in _model_rows(model):
        for r in dict.fromkeys(r for t in row_readings(row) for r in of(t)):
            out[r] |= _shown_values(row)
    for s in _settings(definition()):
        path = s.get("row")
        if path and isinstance(path, list) and isinstance(path[-1], str):
            for r in of(path[-1]):
                out[r] |= {str(v[1]) for v in s.get("values") or [] if isinstance(v, list) and len(v) > 1}
    return {r: sorted(v) for r, v in out.items()}



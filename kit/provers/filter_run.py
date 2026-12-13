"""Prove Playback Filter Condition: a checklist whose boxes open a chooser each.

    .venv/bin/python -u kit/provers/filter_run.py [--in Movie] [--scan RUN] [--run kit2_pass2] [--items Protect ...]

The row's screen lists the conditions a filtered playback can take (Date, Folder, Still Images/Movies, Rating,
Protect, Shot Mark, FTP Transfer Status, Smartphone Trans State, Voice Memo) with Cancel Filter and Execute Filter
under them. Enter on a box opens that condition's chooser instead of ticking it; choosing ticks the box and shows the
choice after its name, and the camera writes the condition to the settings file (Protect = No wrote three records).
The generic checklist prover expects Enter to tick, so it failed the row ("Enter did not flip 'Date'"); and the
camera answers "There are no target images." for every box while the playback target holds no image (the a1 II's
cards once).

Each item is proved as a list row of its own, path ["Playback Filter Condition", item]: its chooser's options in
turn, a download and a diff against the start file after each, the proofs tagged as one attempt. No option gives the
start state back (a box starts unticked, "-"), so the attempt is recorded finished with its records "not offered",
and the start file goes back on between items and at the end (every session starts from a known file and restores
it). A chooser that is no list (Date's calendar, Folder's list of the card's folders: data, not options) is noted and
left with MENU. Execute Filter, Cancel Filter and Fn (Reset Condition, a confirmation) are never pressed.

--run other than the main run (kit2_pass2) marks that run as one of the camera's proof runs (camkit.runs.PROOF_RUN), so
kit/proof_report.py reads its proofs beside the main run's; a run made only to check the kit loses its mark by hand.

--untick also proves each box's value 0, "Not ticked": with the box ticked (by the item's own proof just
made, else by choosing its chooser's option in force again), the cursor goes to the box column, a download is made, Enter
unticks the box, the screen must show it unticked, and a second download is diffed against the first. The proof is
a list row's too (label "Not ticked", its own attempt), `applied` only when the box's own record went 1 -> 0.
"""
import argparse
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(Path(__file__).resolve().parent))

from camkit import camset, coverage, definitions, first_open, live, ocr, safety, screen  # noqa: E402
import numpy as np  # noqa: E402
from camkit.frames import eyes_from_config  # noqa: E402
from camkit.link import Link, LinkError  # noqa: E402
from camkit.live import LiveCamera  # noqa: E402
from camkit.vlm import check_readers  # noqa: E402
from camkit.runs import MAIN_RUN, Run, clear_restore_by_hand, mark_proof_run, mark_restore_by_hand  # noqa: E402
from camkit.session import in_playback_now, wait_for  # noqa: E402
from mode_switch import find, open_menu  # noqa: E402
from runner import (EXIT_UNRESTORED, LATEST_SCAN, CloseGaveUp, add_in_argument, cards_statement_refused,  # noqa: E402
                    close_screen, end_session, in_mode, load_scan, proofs_file, restore_checked, scan_arg,
                    slow_or_exit)
from prove_run import (Failed, after_download, bar_text, check_box_label, check_state,  # noqa: E402
                       finish_attempt, focused_button, is_box, move_to, option_key, to_shooting, vlm_option)
from proving.base import wait_lock  # noqa: E402
from proving.screens import later, settled  # noqa: E402

ROW = "Playback Filter Condition"
ITEMS = ["Date", "Folder", "Still Images/Movies", "Rating", "Protect", "Shot Mark", "FTP Transfer Status",
         "Smartphone Trans State", "Voice Memo"]
DATA = {"Date", "Folder"}                     # choosers of data on the card, not of options
CONDITIONAL_ITEMS = {
    "Still Image File Format": ("Still Images/Movies", "Still Image", "File Format"),
    "Movie File Format": ("Still Images/Movies", "Movie", "File Format"),
}


def resolve_items(requested=None, all_items: bool = False) -> list[str]:
    """Resolve CLI filter items: `--items` if given, `--all` (all ITEMS + CONDITIONAL_ITEMS), else non-DATA ITEMS."""
    valid = list(ITEMS) + list(CONDITIONAL_ITEMS)
    if requested is not None:
        bad = [x for x in requested if x not in valid]
        if bad:
            sys.exit(f"unknown items {bad}: one of {valid}")
        return list(requested)
    if all_items:
        return list(ITEMS) + list(CONDITIONAL_ITEMS)
    return [x for x in ITEMS if x not in DATA]


def download(link, name: str, say) -> Path:
    """A download the camera can refuse for a moment after the menu closes ("camera does not allow a settings
    download now"): asked again a few times."""
    for i in range(6):
        try:
            return link.download(name)
        except LinkError as e:
            if "does not allow" not in str(e) or i == 5:
                raise
            say(f"the camera is not ready for a download yet ({e}); waiting")
            time.sleep(4)


def text(cam) -> str:
    return ocr.text_in(ocr.read([cam.frame.path])[cam.frame.path], (0, 0, 640, 480))


def box_key(definition: dict, item: str) -> str | None:
    """The record of an item's box in a definition ("Playback Filter Condition: <item> (box)"), None if it has none."""
    want = f"{ROW}: {item} (box)"
    return next((x.get("key") for x in definition.get("settings", []) if x.get("name") == want), None)


def untick_applied(changes: list, key: str | None) -> bool:
    """The untick took: the box's own record went 1 -> 0 (any record that did, when the definition names none)."""
    return any(c["key"] == key if key else True for c in changes if c["before"] == 1 and c["after"] == 0)


def box_column_state(kind: str, focus, row, boxes, slots) -> bool | None:
    """From a read screen: True/False when a checklist's cursor is the square on a box (box column: a row with no bar
    across it, so no `boxes`) and the box is ticked/unticked, else None (value column, a chooser, another screen)."""
    if kind != "checklist" or focus != "rows" or row is None or boxes or row >= len(slots):
        return None
    return slots[row] == "ticked"


def to_box(cam, target):
    """The checklist's cursor on `target` (int index into ITEMS or str dynamic row label): to the top first, then Down."""
    target_label = ITEMS[target] if isinstance(target, int) and 0 <= target < len(ITEMS) else str(target)
    prev_bar = None
    for _ in range(len(ITEMS) + 6):
        cur = box_label(cam)
        if is_box(cur, ITEMS, 0):
            break
        s_now = cam.read()
        if getattr(s_now, "at_start", False) or (prev_bar is not None and s_now.bar == prev_bar):
            break
        prev_bar = s_now.bar
        cam.press("up")
        if cam.read().kind != "checklist":
            raise Failed(f"Up left the checklist ({cam.read().kind}, {cam.frame.path.name})")
    want = option_key(target_label)
    for step in range(len(ITEMS) + 6):
        cur = box_label(cam)
        cur_k = option_key(cur)
        if isinstance(target, int) and is_box(cur, ITEMS, target):
            return
        if cur_k == want or (want and want in cur_k):
            return
        prev_bar = cam.read().bar
        cam.press("down")
        if cam.read().kind != "checklist":
            raise Failed(f"Down left the checklist ({cam.read().kind}, {cam.frame.path.name})")
        if step > 0 and (cam.read().bar == prev_bar or is_box(box_label(cam), ITEMS, 0)):
            break
    raise Failed(f"the cursor is not on {target_label!r} ({box_label(cam)!r}, {cam.frame.path.name})")


def open_row(cam, cycle, model):
    find(cam, cycle, model, ROW)
    cam.press("right")
    if cam.read().kind != "checklist":
        raise Failed(f"Right on {ROW!r} opened {cam.read().kind} ({cam.frame.path.name}): {text(cam)[:80]!r}")


def box_label(cam) -> str:
    """The item under the cursor, in the box column (the cursor a square on the box) or the value column (a bar
    across the row, where Right and a choice leave it)."""
    s, f = cam.read(), cam.frame
    if s.kind != "checklist" or not s.bar:
        return ""
    reads = [check_box_label(cam)] if s.focus == "rows" else []
    reads.append(ocr.text_in(ocr.read([f.path])[f.path], (60, s.bar[0] - 2, 500, s.bar[1] + 2)).strip())
    # on the orange bar OCR can drop the name and keep the value ("Yes" for "Protect  Yes"): the read that names
    # an item wins
    return next((r for r in reads if any(is_box(r, ITEMS, i) for i in range(len(ITEMS)))), reads[-1])


def on_filter_list(cam) -> bool:
    """The filter's own checklist is on screen (a row names one of its items), not a chooser (Rating's grid is a
    checklist too, of star boxes)."""
    return cam.read().kind == "checklist" and any(is_box(box_label(cam), ITEMS, i) for i in range(len(ITEMS)))


def open_chooser(cam):
    """The chooser of the box under the cursor: Right opens it from the value column, or moves the cursor there from
    the box column, where Enter then opens it (Enter in the box column ticks or unticks a box that holds a value)."""
    cam.press("right")
    if on_filter_list(cam):
        cam.press("enter")


def list_labels(cam) -> list:
    """The chooser's options, read from its top down (it opens on the option in force)."""
    for _ in range(12):
        if cam.read().at_start:
            break
        cam.press("up")
    labels = []
    for _ in range(16):
        labels.append(bar_text(cam))
        if cam.read().at_end:
            break
        cam.press("down")
    return labels


def _ensure_row_first_open(cam, link, run, cycle, model, start: Path, say) -> None:
    """Enforce Decision 24 first-open checks before entering Playback Filter Condition on an unseen body."""
    run_root = getattr(run, "root", None)
    if run_root is None:
        return
    seen = first_open.seen_record(run_root.name)
    if seen.seen([ROW]):
        return
    why_cards = cards_statement_refused("filter_run.py")
    if seen.skips([ROW], why_cards):
        raise Failed(f"{first_open.UNSEEN} ({why_cards or 'previous first open failed'})")
    mark_restore_by_hand(
        run_root,
        run.dir.name,
        start,
        f"the first open of {ROW!r} on this body may drop the link or act",
    )
    first_open.failed_look(run_root.name, run.dir.name, [ROW], "not_reached", note=first_open.PENDING)
    try:
        open_row(cam, cycle, model)
    except Exception:
        first_open.failed_look(run_root.name, run.dir.name, [ROW], "acted")
        raise
    opened_kind = cam.read().kind
    cam.press("menu")
    if cam.read().kind == "menu":
        cam.press("menu")
    view = wait_for(cam.hdmi, ("shooting", "playback"), "a first open's check", link=link)
    if view == "playback" or in_playback_now(link):
        first_open.failed_look(run_root.name, run.dir.name, [ROW], "acted")
        raise Failed(f"{ROW}: first open reached playback view; cannot verify settings")
    chk = download(link, "first-open", say)
    done = time.monotonic()
    changes = camset.diff(camset.read(start), camset.read(chk))
    if changes:
        first_open.failed_look(run_root.name, run.dir.name, [ROW], "changed", records=[c.key for c in changes])
        raise Failed(f"{ROW}: first open changed records: {[c.key for c in changes]}")
    clear_restore_by_hand(run_root)
    coverage.append_look(run_root.name, {
        "t": coverage.now(), "run": run.dir.name, "kit": coverage.kit_commit(),
        "by": "prove", "path": [ROW], "option": None, "did": "open",
        "screen": opened_kind, "result": "no_change", "records_changed": [],
    })
    after_download(cam, done)
    if cam.read().kind != "menu":
        open_menu(cam)


def prove_item(cam, link, run, cycle, model, i: int, start: Path, out, say) -> int:
    """Item i's chooser, every option; the number of proofs written."""
    name = f"{ROW} > {ITEMS[i]}"
    _ensure_row_first_open(cam, link, run, cycle, model, start, say)
    open_row(cam, cycle, model)
    to_box(cam, i)
    open_chooser(cam)
    s = cam.read()
    if s.kind == "checklist" and ITEMS[i] == "Rating":
        return prove_grid(cam, link, run, cycle, model, i, start, out, say)
    if ITEMS[i] == "Date":
        return prove_date(cam, link, run, cycle, model, i, start, out, say)
    if ITEMS[i] == "Folder":
        return prove_folder(cam, link, run, cycle, model, i, start, out, say)
    if s.kind != "list":
        t = text(cam)
        say(f"{name}: Enter opened {s.kind} ({cam.frame.path.name}), not a list: {t[:90]!r}; left with MENU")
        run.log("filter_item", item=ITEMS[i], opened=s.kind, frame=cam.frame.path.name, text=t[:200])
        cam.press("menu")
        return 0
    def _at_target_box(lbl: str) -> bool:
        return is_box(lbl, ITEMS, i) if isinstance(i, int) else (
            option_key(lbl) == option_key(str(i)) or option_key(str(i)) in option_key(lbl)
        )

    def _prove_list_options(box_target, item_label: str, list_base_path: Path) -> int:
        base = camset.read(list_base_path)
        list_name = f"{ROW} > {item_label}"
        labels = list_labels(cam)
        say(f"{list_name}: {len(labels)} options {labels}")
        attempt = f"{run.dir.name}-{time.time_ns():x}"
        cur, n, written = len(labels) - 1, len(labels), set()
        for j in range(n):
            if j:
                open_row(cam, cycle, model)
                to_box(cam, box_target)
                open_chooser(cam)
                if cam.read().kind != "list":
                    raise Failed(f"{list_name}: {cam.read().kind} ({cam.frame.path.name}), not the chooser, for option {j}")
                cur = j - 1                           # the chooser opens on the option chosen last
            move_to(cam, cur, j, n)
            shown, chosen, seen = bar_text(cam), cam.frame.path.name, later(vlm_option, cam)
            from proving.greyed import choice_refused
            why = choice_refused(cam, list_name, shown)
            if why:
                raise Failed(why)
            cam.press("enter")
            if cam.read().kind != "checklist" or not _at_target_box(box_label(cam)):
                raise Failed(f"{list_name}: after choosing {labels[j]!r} the screen is {cam.read().kind} "
                             f"({cam.frame.path.name}), not the checklist on the box")
            back = cam.frame.path.name
            cam.press("menu")                         # back to the row, where the download is made
            if cam.read().kind != "menu":
                raise Failed(f"{list_name}: MENU off the checklist left {cam.read().kind} ({cam.frame.path.name})")
            dat = link.download(f"{item_label}-{j}".replace("/", "-").replace(" ", "-"))
            done = time.monotonic()
            changes = camset.diff(base, camset.read(dat))
            written |= {c.key for c in changes}
            out.write(json.dumps({"path": [ROW, item_label], "kind": "list", "index": j, "label": labels[j],
                                  "shown": shown, "chosen_frame": chosen, "vlm": settled(seen), "row_frame": back,
                                  "dat": dat.name, "base": list_base_path.name, "applied": True, "attempt": attempt,
                                  "part_of": ROW,
                                  "changes": [{"key": c.key, "before": c.before, "after": c.after} for c in changes]})
                      + "\n")
            out.flush()
            brief = ", ".join(f"{c.key} {c.before!r}->{c.after!r}" for c in changes[:6]) or "no change"
            say(f"   {labels[j]!r:24s} {brief}")
            after_download(cam, done)                 # the saving banner clears; the menu back if it closed
        # a box starts unticked ("-"), which no option of its chooser gives back: the start file puts it back
        finish_attempt(run, attempt, list_name, {"kept": [], "not_offered": sorted(written)})
        return n

    return _prove_list_options(i, ITEMS[i], start)


def prove_conditional_item(cam, link, run, cycle, model, item_name: str, start: Path, out, say,
                           untick: bool = False, defn: dict | None = None) -> int:
    """Set prerequisite `Still Images/Movies` first so dynamic `File Format` appears, then prove all options."""
    prereq_item, prereq_opt, dyn_label = CONDITIONAL_ITEMS[item_name]
    prereq_i = ITEMS.index(prereq_item)
    _ensure_row_first_open(cam, link, run, cycle, model, start, say)
    open_row(cam, cycle, model)
    to_box(cam, prereq_i)
    open_chooser(cam)
    if cam.read().kind != "list":
        raise Failed(f"{ROW} > {prereq_item}: expected list to select {prereq_opt!r}, got {cam.read().kind}")
    p_labels = list_labels(cam)
    want_k = option_key(prereq_opt)
    p_idx = next((idx for idx, lbl in enumerate(p_labels) if option_key(lbl) == want_k), None)
    if p_idx is None:
        raise Failed(f"{ROW} > {prereq_item}: {prereq_opt!r} not in chooser {p_labels}")
    move_to(cam, len(p_labels) - 1, p_idx, len(p_labels))
    cam.press("enter")
    if cam.read().kind != "checklist":
        raise Failed(f"{ROW} > {prereq_item}: choosing {prereq_opt!r} left {cam.read().kind}")
    cam.press("menu")
    if cam.read().kind != "menu":
        raise Failed(f"{ROW} > {item_name}: MENU off checklist left {cam.read().kind}")
    base_dat = download(link, f"{item_name}-prereq".replace(" ", "-"), say)
    after_download(cam, time.monotonic())

    base = camset.read(base_dat)
    open_row(cam, cycle, model)
    to_box(cam, dyn_label)
    open_chooser(cam)
    if cam.read().kind != "list":
        t = text(cam)
        cam.press("menu")
        raise Failed(f"{ROW} > {item_name}: dynamic chooser opened {cam.read().kind}: {t[:80]!r}")
    labels = list_labels(cam)
    say(f"{ROW} > {item_name}: {len(labels)} options {labels}")
    attempt = f"{run.dir.name}-{time.time_ns():x}"
    cur, n, written = len(labels) - 1, len(labels), set()
    for j in range(n):
        if j:
            open_row(cam, cycle, model)
            to_box(cam, dyn_label)
            open_chooser(cam)
            if cam.read().kind != "list":
                raise Failed(f"{ROW} > {item_name}: {cam.read().kind}, not the chooser, for option {j}")
            cur = j - 1
        move_to(cam, cur, j, n)
        shown, chosen, seen = bar_text(cam), cam.frame.path.name, later(vlm_option, cam)
        from proving.greyed import choice_refused
        why = choice_refused(cam, f"{ROW} > {item_name}", shown)
        if why:
            raise Failed(why)
        cam.press("enter")
        if cam.read().kind != "checklist":
            raise Failed(f"{ROW} > {item_name}: choosing {labels[j]!r} left {cam.read().kind}")
        back = cam.frame.path.name
        cam.press("menu")
        if cam.read().kind != "menu":
            raise Failed(f"{ROW} > {item_name}: MENU off checklist left {cam.read().kind}")
        dat = link.download(f"{item_name}-{j}".replace("/", "-").replace(" ", "-"))
        done = time.monotonic()
        changes = camset.diff(base, camset.read(dat))
        written |= {c.key for c in changes}
        out.write(json.dumps({"path": [ROW, item_name], "kind": "list", "index": j, "label": labels[j],
                              "shown": shown, "chosen_frame": chosen, "vlm": settled(seen), "row_frame": back,
                              "dat": dat.name, "base": base_dat.name, "applied": True, "attempt": attempt,
                              "part_of": ROW,
                              "changes": [{"key": c.key, "before": c.before, "after": c.after} for c in changes]})
                  + "\n")
        out.flush()
        say(f"   {labels[j]!r:24s} " + (", ".join(f"{c.key} {c.before!r}->{c.after!r}" for c in changes[:6]) or "no change"))
        after_download(cam, done)
    finish_attempt(run, attempt, f"{ROW} > {item_name}", {"kept": [], "not_offered": sorted(written)})
    total = n
    if untick and n:
        total += int(untick_item(cam, link, run, cycle, model, dyn_label, box_key(defn or {}, item_name),
                                 out, say, proof_item=item_name))
    return total


def _orange_px(cam) -> int:
    return int(screen._orange(cam.frame.image).sum())


def _safe_array_enter(cam, name: str) -> None:
    """Guarded Enter inside Date/Folder multi-select choosers (never if text reads as a question/confirmation)."""
    t = text(cam)
    if not t.strip() or safety.question_mark(t) or safety.confirmation_refused(t):
        raise Failed(f"{name}: unexpected text before Enter ({t[:80]!r}, {cam.frame.path.name})")
    live.press(cam, "enter", answer=name)


def _close_to_filter(cam, name: str) -> str:
    if not on_filter_list(cam):
        live.press(cam, "menu")
    if not on_filter_list(cam):
        raise Failed(f"{name}: expected Playback Filter Condition checklist after MENU "
                     f"({cam.read().kind}, {cam.frame.path.name})")
    back = cam.frame.path.name
    live.press(cam, "menu")
    if cam.read().kind != "menu":
        raise Failed(f"{name}: MENU off the checklist left {cam.read().kind} ({cam.frame.path.name})")
    return back


def _download_array(cam, link, name: str, tag: str, say) -> tuple[str, Path, float]:
    """Close Playback menu back to shooting before downloading (Playback menu refuses DownloadSettingFile)."""
    back = _close_to_filter(cam, name)
    live.press(cam, "menu")
    to_shooting(link, cam.hdmi, f"shooting screen before {tag} download")
    dat = download(link, tag, say)
    return back, dat, time.monotonic()


def _open_array_chooser(cam, cycle, model, i: int, need_open_menu: bool = True) -> None:
    if need_open_menu and cam.read().kind != "menu":
        open_menu(cam)
    open_row(cam, cycle, model)
    to_box(cam, i)
    open_chooser(cam)
    time.sleep(1.5)
    cam.refresh("chooser-settled")


def prove_date(cam, link, run, cycle, model, i: int, start: Path, out, say) -> int:
    """Prove Date calendar multi-select array (1 date, then 2 dates) in Playback Filter Condition."""
    name = f"{ROW} > {ITEMS[i]}"
    base = camset.read(start)
    attempt = f"{run.dir.name}-{time.time_ns():x}"
    written = set()

    # Wait briefly after open_chooser for card thumbnails to finish loading.
    time.sleep(1.5)
    cam.refresh("date-settled")

    # Trial 1: toggle the currently selected date (opens on most recent photo date).
    chosen0 = cam.frame.path.name
    _safe_array_enter(cam, name)
    back0, dat0, done0 = _download_array(cam, link, name, "Date-0", say)
    changes0 = camset.diff(base, camset.read(dat0))
    written |= {c.key for c in changes0}
    out.write(json.dumps({"path": [ROW, ITEMS[i]], "kind": "list", "index": 0, "label": "1 date selected",
                          "shown": "1 date selected", "chosen_frame": chosen0, "vlm": "1 date selected",
                          "row_frame": back0, "dat": dat0.name, "base": start.name, "applied": bool(changes0),
                          "attempt": attempt, "part_of": ROW,
                          "changes": [{"key": c.key, "before": c.before, "after": c.after} for c in changes0]}) + "\n")
    out.flush()
    say(f"   {'Date (1 date)':24s} " + (", ".join(f"{c.key} {c.before!r}->{c.after!r}" for c in changes0[:6]) or "no change"))
    after_download(cam, done0)

    # Trial 2: reopen Date (1 date still selected) and find a second photo date to tick.
    _open_array_chooser(cam, cycle, model, i, need_open_menu=True)

    def _enter_toggled() -> bool:
        before_try = _orange_px(cam)
        before_img = cam.frame.image.astype(np.int16)
        _safe_array_enter(cam, name)
        return (abs(_orange_px(cam) - before_try) > 15
                or int(np.abs(cam.frame.image.astype(np.int16) - before_img).sum()) > 5000)

    # Try week above (+3 right covers Fri 20 from Tue 24), then scan week row if needed.
    for key, count in (("up", 1), ("right", 3)):
        for _ in range(count):
            live.press(cam, key)
    toggled = _enter_toggled()
    if not toggled:
        for step_key in ("left", "left", "left", "left", "left", "left"):
            live.press(cam, step_key)
            if _enter_toggled():
                toggled = True
                break
    if not toggled:
        say(f"{name}: could not find a second date with images on the same calendar view")
        _close_to_filter(cam, name)
        finish_attempt(run, attempt, name, {"kept": [], "not_offered": sorted(written)})
        return 1

    chosen1 = cam.frame.path.name
    back1, dat1, done1 = _download_array(cam, link, name, "Date-1", say)
    changes1 = camset.diff(base, camset.read(dat1))
    written |= {c.key for c in changes1}
    out.write(json.dumps({"path": [ROW, ITEMS[i]], "kind": "list", "index": 1, "label": "2 dates selected",
                          "shown": "2 dates selected", "chosen_frame": chosen1, "vlm": "2 dates selected",
                          "row_frame": back1, "dat": dat1.name, "base": start.name, "applied": bool(changes1),
                          "attempt": attempt, "part_of": ROW,
                          "changes": [{"key": c.key, "before": c.before, "after": c.after} for c in changes1]}) + "\n")
    out.flush()
    say(f"   {'Date (2 dates)':24s} " + (", ".join(f"{c.key} {c.before!r}->{c.after!r}" for c in changes1[:6]) or "no change"))
    after_download(cam, done1)
    finish_attempt(run, attempt, name, {"kept": [], "not_offered": sorted(written)})
    return 2


def prove_folder(cam, link, run, cycle, model, i: int, start: Path, out, say) -> int:
    """Prove Folder multi-select array (Folder 0, Folder 0+1, Folder 1 alone) in Playback Filter Condition."""
    name = f"{ROW} > {ITEMS[i]}"
    base = camset.read(start)
    attempt = f"{run.dir.name}-{time.time_ns():x}"
    written = set()

    def _row0_lit() -> bool:
        return int(screen._orange(cam.frame.image)[45:100, 60:540].sum()) > 200

    trials = [
        (0, "Folder 0", None),
        (1, "Folder 0+1", "down"),
        (2, "Folder 1", "up"),
    ]
    count_written = 0
    for idx, label, nav in trials:
        if idx > 0:
            _open_array_chooser(cam, cycle, model, i, need_open_menu=True)
        else:
            time.sleep(1.5)
            cam.refresh("folder-settled")
        if nav == "down" and _row0_lit():
            live.press(cam, "down")
            if _row0_lit():
                say(f"{name}: only 1 folder on card; stopping after {count_written} trial(s)")
                _close_to_filter(cam, name)
                break
        elif nav == "up" and not _row0_lit():
            live.press(cam, "up")
        chosen = cam.frame.path.name
        before_px = _orange_px(cam)
        _safe_array_enter(cam, name)
        if idx > 0 and abs(_orange_px(cam) - before_px) < 15:
            say(f"{name}: folder trial {label!r} did not toggle a checkbox")
            _close_to_filter(cam, name)
            break
        back, dat, done = _download_array(cam, link, name, f"Folder-{idx}", say)
        changes = camset.diff(base, camset.read(dat))
        written |= {c.key for c in changes}
        out.write(json.dumps({"path": [ROW, ITEMS[i]], "kind": "list", "index": idx, "label": label,
                              "shown": label, "chosen_frame": chosen, "vlm": label,
                              "row_frame": back, "dat": dat.name, "base": start.name, "applied": bool(changes),
                              "attempt": attempt, "part_of": ROW,
                              "changes": [{"key": c.key, "before": c.before, "after": c.after} for c in changes]}) + "\n")
        out.flush()
        say(f"   {label:24s} " + (", ".join(f"{c.key} {c.before!r}->{c.after!r}" for c in changes[:6]) or "no change"))
        after_download(cam, done)
        count_written += 1

    finish_attempt(run, attempt, name, {"kept": [], "not_offered": sorted(written)})
    return count_written


# Rating's chooser: a grid of star boxes, two columns, Down walking the left column then the right (the a1 II,
# ★, ★★, ★★★ on the left, ★★★★, ★★★★★ and ★OFF on the right, as the records 0x1282-0x1287 and the
# copies 0x16bd-0x16c2 Rating Set(Custom Key) mirrors confirm), then its Enter and Cancel buttons
STARS = ["★", "★★", "★★★", "★★★★", "★★★★★", "★OFF"]


def grid_top(cam):
    for _ in range(8):
        s = cam.read()
        if s.kind == "checklist" and s.focus == "rows" and s.row == 0:
            return
        cam.press("up")
    raise Failed(f"the grid's first box was not reached ({cam.read().kind}, {cam.frame.path.name})")


def grid_tick(cam, name: str, b: int):
    """Enter on box b of the grid, from its top; the box must flip."""
    grid_top(cam)
    for _ in range(b):
        cam.press("down")
    s = cam.read()
    if s.kind != "checklist" or s.focus != "rows" or s.row != b:
        raise Failed(f"{name}: the cursor is not on box {b} ({s.kind}, row {s.row}, {cam.frame.path.name})")
    from proving import greyed
    why = greyed.choice_refused(cam, name, f"box {b}")
    if why:
        raise Failed(why)
    judged, chosen = greyed.reading_of(cam), cam.frame.path.name
    before = check_state(cam)
    cam.press("enter")
    if judged and not before and cam.read().kind == "notice":
        # a box the band read white, ticked on, answered by a refusal notice (REFUSED_WORDS, as an axis value's): the
        # row is marked misjudged; any other notice marks nothing
        from proving.commit import REFUSED_WORDS
        said = ocr.text_in(ocr.read([cam.frame.path])[cam.frame.path], (0, 0, 640, 480))
        if REFUSED_WORDS.search(said):
            greyed.mark_misjudged(name, judged, None, chosen, {"frame": cam.frame.path.name})
    after = check_state(cam)
    if before is None or after is None or after == before:
        raise Failed(f"{name}: Enter did not flip box {b} ({before} -> {after}, {cam.frame.path.name})")
    return after


def grid_enter(cam, name: str):
    """Down to the grid's Enter button and press it: back on the filter's checklist."""
    for _ in range(len(STARS) + 2):
        if cam.read().focus == "button":
            break
        cam.press("down")
    if cam.read().focus != "button" or option_key(focused_button(cam)) != option_key("Enter"):
        raise Failed(f"{name}: the cursor is not on the grid's Enter ({focused_button(cam)!r}, {cam.frame.path.name})")
    cam.press("enter")


def prove_grid(cam, link, run, cycle, model, i: int, start: Path, out, say) -> int:
    """Rating's grid, open: each star box ticked alone (the one before unticked on the same visit), Enter, a download
    and a diff against the start file; proofs as a list row's, one per box."""
    name = f"{ROW} > {ITEMS[i]}"
    base = camset.read(start)
    attempt = f"{run.dir.name}-{time.time_ns():x}"
    written = set()
    say(f"{name}: a grid of {len(STARS)} boxes {STARS}")
    for b in range(len(STARS)):
        if b:
            open_row(cam, cycle, model)
            to_box(cam, i)
            open_chooser(cam)
            if cam.read().kind != "checklist" or cam.read().focus != "rows":
                raise Failed(f"{name}: {cam.read().kind} ({cam.frame.path.name}), not the grid, for box {b}")
            if grid_tick(cam, name, b - 1):
                raise Failed(f"{name}: box {b - 1} ticked again instead of unticked")
        if not grid_tick(cam, name, b):
            raise Failed(f"{name}: box {b} unticked instead of ticked")
        shown, chosen, seen = STARS[b], cam.frame.path.name, later(vlm_option, cam)
        grid_enter(cam, name)
        if cam.read().kind != "checklist" or not is_box(box_label(cam), ITEMS, i):
            raise Failed(f"{name}: after the grid's Enter the screen is {cam.read().kind} ({cam.frame.path.name}), "
                         f"not the checklist on the box")
        back = cam.frame.path.name
        cam.press("menu")
        if cam.read().kind != "menu":
            raise Failed(f"{name}: MENU off the checklist left {cam.read().kind} ({cam.frame.path.name})")
        dat = link.download(f"Rating-{b}")
        done = time.monotonic()
        changes = camset.diff(base, camset.read(dat))
        written |= {c.key for c in changes}
        out.write(json.dumps({"path": [ROW, ITEMS[i]], "kind": "list", "index": b, "label": STARS[b], "shown": shown,
                              "chosen_frame": chosen, "vlm": settled(seen), "row_frame": back, "dat": dat.name,
                              "base": start.name, "applied": True, "attempt": attempt, "part_of": ROW, "grid_box": b,
                              "changes": [{"key": c.key, "before": c.before, "after": c.after} for c in changes]})
                  + "\n")
        out.flush()
        brief = ", ".join(f"{c.key} {c.before!r}->{c.after!r}" for c in changes[:6]) or "no change"
        say(f"   {STARS[b]!r:24s} {brief}")
        after_download(cam, done)
    finish_attempt(run, attempt, name, {"kept": [], "not_offered": sorted(written)})
    return len(STARS)


def box_state(cam) -> bool | None:
    s = cam.read()
    return box_column_state(s.kind, s.focus, s.row, s.boxes, s.slots)


def in_box_column(cam) -> bool | None:
    """The cursor moved to the box column (Left from the value column, where Right and a choice leave it), and the
    box's state there: True ticked, False unticked, None when the cursor is on no box in the box column."""
    if box_state(cam) is None:
        cam.press("left")
    return box_state(cam)


def untick_item(cam, link, run, cycle, model, i, key: str | None, out, say, proof_item: str | None = None) -> bool:
    """Box `i` (index or dynamic label), ticked, unticked by Enter in the box column and proved by a download before
    and after. True when the proof was written applied."""
    item_label = proof_item or (ITEMS[i] if isinstance(i, int) else str(i))
    name = f"{ROW} > {item_label}"
    tag_stem = item_label.replace("/", "-").replace(" ", "-")

    def _on_target(lbl: str) -> bool:
        return is_box(lbl, ITEMS, i) if isinstance(i, int) else (
            option_key(lbl) == option_key(str(i)) or option_key(str(i)) in option_key(lbl)
        )

    dat0 = download(link, f"{tag_stem}-untick-before", say)
    done = time.monotonic()
    after_download(cam, done)
    open_row(cam, cycle, model)
    to_box(cam, i)
    state = in_box_column(cam)
    if state is None or not _on_target(box_label(cam)):
        raise Failed(f"{name}: the cursor is not on the box in the box column ({cam.read().kind}, {cam.frame.path.name})")
    if not state:                                 # unticked: its chooser's option in force ticks it again
        if item_label == "Rating":
            raise Failed(f"{name}: the box is not ticked and Rating's grid is not chosen again here")
        open_chooser(cam)
        if cam.read().kind != "list":
            raise Failed(f"{name}: {cam.read().kind} ({cam.frame.path.name}), not the chooser, to tick the box again")
        from proving.greyed import choice_refused
        why = choice_refused(cam, name, "the value the box held")      # no OCR here: the frame alone decides
        if why:
            raise Failed(why)
        cam.press("enter")                        # back on the checklist, the cursor in the value column
        if cam.read().kind != "checklist" or in_box_column(cam) is not True:
            raise Failed(f"{name}: the box did not tick ({cam.frame.path.name})")
        cam.press("menu")
        if cam.read().kind != "menu":
            raise Failed(f"{name}: MENU off the checklist left {cam.read().kind} ({cam.frame.path.name})")
        dat0 = download(link, f"{tag_stem}-untick-before2", say)
        after_download(cam, time.monotonic())
        open_row(cam, cycle, model)
        to_box(cam, i)
        if in_box_column(cam) is not True:
            raise Failed(f"{name}: the box is not ticked on the box column ({cam.frame.path.name})")
    ticked = cam.frame.path.name
    from proving.greyed import choice_refused
    why = choice_refused(cam, name, "the box")
    if why:
        raise Failed(why)
    cam.press("enter")
    if cam.read().kind != "checklist" or box_state(cam) is not False:
        raise Failed(f"{name}: Enter in the box column did not untick the box ({cam.read().kind}, "
                     f"{box_state(cam)}, {cam.frame.path.name})")
    chosen, seen = cam.frame.path.name, later(vlm_option, cam)
    cam.press("menu")
    if cam.read().kind != "menu":
        raise Failed(f"{name}: MENU off the checklist left {cam.read().kind} ({cam.frame.path.name})")
    back = cam.frame.path.name
    dat = download(link, f"{tag_stem}-unticked", say)
    done = time.monotonic()
    changes = [{"key": c.key, "before": c.before, "after": c.after} for c in camset.diff(camset.read(dat0), camset.read(dat))]
    applied = untick_applied(changes, key)
    attempt = f"{run.dir.name}-{time.time_ns():x}"
    out.write(json.dumps({"path": [ROW, item_label], "kind": "list", "index": 0, "label": "Not ticked",
                          "shown": "Not ticked", "chosen_frame": chosen, "vlm": settled(seen), "row_frame": back,
                          "dat": dat.name, "base": dat0.name, "applied": applied, "attempt": attempt,
                          "part_of": ROW, "untick": True, "ticked_frame": ticked, "changes": changes}) + "\n")
    out.flush()
    brief = ", ".join(f"{c['key']} {c['before']!r}->{c['after']!r}" for c in changes[:6]) or "no change"
    say(f"   {'Not ticked'!r:24s} {brief}" + ("" if applied else "   (box record did not go 1 -> 0)"))
    finish_attempt(run, attempt, name, {"kept": [], "not_offered": sorted(c["key"] for c in changes)})
    after_download(cam, done)
    return applied


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--scan", default=LATEST_SCAN, type=scan_arg,
                    help="the page scan of the menu the camera shows now (default: the camera's latest page scan "
                         "made in the mode --in names, runner.latest_scan)")
    add_in_argument(ap)
    ap.add_argument("--run", default="kit2_pass2")
    ap.add_argument("--untick", action="store_true",
                    help="after each item's proof, untick its box (Enter in the box column) and prove value 0")
    ap.add_argument("--all", action="store_true",
                    help="include Date, Folder, and conditional Still Image / Movie File Format items")
    ap.add_argument("--items", nargs="*", default=None, help="the items to prove (default: all but the data choosers)")
    a = ap.parse_args()
    run = Run(a.run)
    if mark_proof_run(run.dir, f"kit/provers/filter_run.py --run {run.dir.name}"):
        print(f"{run.dir.name} is marked as one of the camera's proof runs: kit/proof_report.py reads its proofs beside "
              f"{MAIN_RUN}'s", flush=True)
    say = lambda m: print(m, flush=True)
    cycle, model = load_scan(in_mode(a.scan, a.in_mode))
    if model:
        has_filter = any(
            option_key(str(r.get("label") or "")) == option_key(ROW)
            for pg in (model.values() if isinstance(model, dict) else model)
            if isinstance(pg, dict)
            for r in (pg.get("rows") or ())
            if isinstance(r, dict)
        )
        if not has_filter:
            say(f"filter_run: {ROW!r} is not on this body's menu; skipping")
            return 0
    items = resolve_items(a.items, all_items=a.all)
    defn = {}
    if a.untick:
        df = definitions.path(run.dir.parent.name)          # its box names are public (definitions.load_public)
        defn = definitions.load_public(df) if df.exists() else {}
    check_readers()     # no reader listed: stop before the link opens, nothing pressed
    from proving import greyed
    greyed.say_marks()  # the grey readings this run will not enter on alone (proving.greyed's memory)
    hdmi = eyes_from_config(run)
    proofs, unrestored = 0, False
    try:
        with proofs_file(run, None) as out:
            for item in items:
                stop = False
                with Link(run) as link:
                    hdmi.attach(link)
                    to_shooting(link, hdmi, "the start download")
                    start = download(link, "before", say)
                    slow_or_exit(start, "filter_run.py")   # a state where the camera acts on one press twice: no press
                    wait_lock(time.monotonic(), hdmi, clock=time)   # the menu's lock after it (camkit.session.wait_lock)
                    cam = LiveCamera(link, hdmi, run)
                    try:
                        if item in CONDITIONAL_ITEMS:
                            proofs += prove_conditional_item(
                                cam, link, run, cycle, model, item, start, out, say, untick=a.untick, defn=defn
                            )
                        else:
                            i = ITEMS.index(item)
                            open_menu(cam)
                            n = prove_item(cam, link, run, cycle, model, i, start, out, say)
                            proofs += n
                            if a.untick and n:
                                proofs += untick_item(cam, link, run, cycle, model, i, box_key(defn, item), out, say)
                    except (Failed, LinkError) as e:      # LinkError: a press the camera did not take ("button not
                        say(f"{item}: failed: {e}")        # accepted" while it drew Folder's list)
                        with open(run.dir / "failures.jsonl", "a", encoding="utf-8", newline="\n") as f:
                            f.write(json.dumps({"path": [ROW, item], "why": str(e), "frame": cam.frame.path.name}) + "\n")
                    except Exception as e:                # a STOP, the eyes' feed gone: the item's start goes back, then stop
                        say(f"{item}: stopped: {type(e).__name__}: {e}")
                        stop = True
                    finally:
                        try:
                            close_screen(cam, link)
                        except (CloseGaveUp, LinkError, RuntimeError) as e:
                            say(f"closing: {type(e).__name__}: {e}; restoring all the same")
                    # each item ends restoring its start file, whatever ended it (decision 15)
                    ending = end_session(link, hdmi, start, "the check after the item", tag="check")
                unrestored = not restore_checked(run, ending, start,
                                                 f"the start file did not take after {item}: stopping")
                if unrestored or stop:
                    break
    finally:
        hdmi.close()
    say(f"finished: {proofs} proofs of {len(items)} items")
    if unrestored:
        sys.exit(EXIT_UNRESTORED)            # the camera is not known to be as the start file (runner)


if __name__ == "__main__":
    main()

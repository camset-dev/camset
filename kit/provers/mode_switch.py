"""Put the camera in another shooting mode through the menu, for the rows only that mode's menu offers.

    .venv/bin/python -u kit/provers/mode_switch.py --to Movie [--mode P] --keep [--in Stills] [--scan RUN]
    ... the Movie-menu rows: kit/prove_run.py --scan kit2_page_scan_movie_dm_osd --map ... --context "Movie mode" ...
    .venv/bin/python -u kit/provers/mode_switch.py --restore
    .venv/bin/python kit/provers/mode_switch.py --forget --shows "Stills M"   # a stale record only: renamed, nothing sent

The Still/Movie/S&Q switch and the mode dial are physical, but the a1 II can be told to take both from the menu:
Mode Dial Control Set = Set with Menu (Right on the row gives a two-option list, or, as on the a1 II, a table of one
cell per dial with Set All buttons below, where the Shooting Mode Dial's cell alone is put on Set with Menu and the
buttons are never pressed), then Shoot Mode, a two-axis carousel (Up/Down the family: Stills, Movie, S&Q
Motion, Time-lapse; Left/Right the exposure mode within it, the orange title naming it). Choosing a Movie family mode
puts the whole camera in Movie mode, its own menu up. The memory-recall modes (MR, M1-M4) are never chosen: recalling
a memory rewrites dozens of settings.

The switch is a run of its own, bracketed as every run is (decision 15): the start file is downloaded first, and
   --keep     leaves the camera in the new mode, the start file's name kept in kit2_pass2/mode_switch.json; the
              prove runs that follow (--eyes osd-all) take the camera as they find it and put that back. Refused
              while a switch waits in any run folder (one kept switch at a time);
   --restore  uploads the kept start file (the camera restarts in its own mode, the dial's say restored) and
              checks it took, then forgets the switch. The start file is the camera's settings from before the
              switch: whatever was changed on the camera since is undone too;
   --forget   renames the kept record and sends nothing: for a record left over after the camera was put back
              another way (by hand, or by a later session's restore), which every run would otherwise stop on. It
              needs --shows MODE, what the camera's screen shows now (look, or ask the owner): the family first
              (Stills, Movie or S&Q), then the exposure mode when you say one (P, A, S, M or Auto): Movie,
              "Stills M", "Movie Auto"; a letter alone is refused, since Movie's and S&Q's screens show one too. It
              refuses while that is where the switch went (its family, and its --to or --mode when both say an
              exposure mode), the family it went to when that is not the one it started from, the bare Stills of a
              switch within Stills, or, on a record that does not say where it started, the family it went to (the
              switch may still be in effect: --restore); an empty or unreadable record is refused (remove it by hand
              only when sure, as the refusal says); the renamed record keeps the claim and its time, and renaming it
              back (the line it prints, its paths quoted) undoes it;
   neither    puts the start file back at once (a trial of the switch).
The switch navigates the menu of the mode the camera is in (--in, default Stills: its latest page scan by default,
runner.latest_scan); --set, with a switch waiting, the menu of the mode the switch left it in (the kept record's
"scan_mode", else its --to: a family, or P/A/S/M/Auto in Stills).
--set takes a list row ("ROW=OPTION", set_row), a side-strip dialog row DIALOG_ROWS names ("Picture Profile=PP11": its
entries told by the title and the mode's map, choose_in_dialog) or a two-box row's box, never a row its owner changes
by hand (hand_refused: safety.never_open's rows and SET_BY_HAND's, the flash among them; docs/decisions/0002, 0008) ("S&Q Settings > Frame Rate Settings > Rec
Frame Rate=24p"): a row the definition holds exactly two boxes under on that menu and boxes_run has proved
(two_box; anything else stops before the link opens when the definition and those proofs have the row on another
menu, or not that box). The box is set by boxes_run's own opening, look, stepping and OK (boxes_run.set_value: its
screen's consent, the drawn OK key, the dash check), and a download after it must show exactly one record moved, one
of that box's records in the definition (one for each movie format): the run says which records differ and stops
otherwise. Any stop exits 1, the switch waiting for --restore.
"""
import argparse
import contextlib
import json
import re
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import camset, live, match, ocr, paths, safety, screen, session, start  # noqa: E402
from camkit.frames import eyes_from_config  # noqa: E402
from camkit.link import Link, LinkError, configured_connection  # noqa: E402
from camkit.live import LiveCamera, lit_text, open_refused  # noqa: E402
from camkit.vlm import check_readers  # noqa: E402
from camkit.match import clean  # noqa: E402
from camkit.runs import Run  # noqa: E402
from camkit.session import verify_restore  # noqa: E402
from crawl_run import find_position, go_to  # noqa: E402
from prove_run import Failed, bar_text, enter_any, info_notice_ok, option_key, to_shooting  # noqa: E402
from proving.tables import (DIAL_ROW, cell_value, dial_cell, dial_option, dial_table, on_dial_cell,  # noqa: E402
                            to_dial_cell)
from runner import (EXIT_REFUSED, EXIT_UNRESTORED, LATEST_SCAN, SHOWN_EXPOSURES, SHOWN_MODES, SWITCH_KEPT, add_audio_argument,  # noqa: E402
                    add_in_argument, add_info_ok_argument, close_screen, end_session, forget_refused, in_mode, load_scan,
                    menu_from_shooting, notes_named_or_exit, read_json, restore_checked, restoring, scan_arg, scan_mode,
                    on_main, scan_position, session_start, shown_mode, switch_advice, switch_left, switch_waiting, write_json)
from shootmode_run import FAMILIES, auto_allowed_or_exit, families_for, mode_name  # noqa: E402
from camkit import slow_states  # noqa: E402
from proving.greyed import AUTO_ENTRY  # noqa: E402

BY_MENU, BY_DIAL = "Set with Menu", "Set with Dial"
SHOOTING_DIAL = "Shooting Mode Dial"           # the dial whose cell the table path puts on Set with Menu
# Mode Dial Control Set sits in Setup > Accessibility on firmware 4.00, under the Screen Reader row. The group is
# never-open for the Screen Reader's sake (decision 3); this run may step onto the group's page (Right on the group
# name), where the jump lands on the Screen Reader row and only presses Down past it: the Screen Reader row itself
# stays never-open (open_refused matches the names given against the lit row's own text)
MAY_OPEN = {"Accessibility"}
# --set never chooses in a row its owner changes by hand (docs/decisions/0002 and 0008), whatever screen its Right opens
# (hand_refused, before the link opens and before any press): every row safety.never_open names (sound, light, motion,
# the Screen Reader, Auto Power OFF Temp., USB, language, area and date, network identity and connections,
# credentials, actions), and these, which no list of camkit.safety names (the reviewer of set-dialog-row),
# by the words of a row's name: the flash rows (Flash Mode, Wireless Flash, Red Eye Reduction, Flash Comp., Flash Sync
# Spd. Prty., ...), the area and date rows never_open misses, and the network, connection and USB rows it misses
SET_BY_HAND = (
    ("a time/date row, which its owner sets by hand (docs/decisions/0008)",
     re.compile(r"time\s*zone|auto\s*time\s*corr|auto\s*area", re.I)),
    ("a network or connection row, which its owner sets by hand (docs/decisions/0008)",
     re.compile(r"(?<![a-z])ftp|ipsec|pc\s*remote\s*(?:function|cnct)|location\s*info|network|wi\s?-?\s?f[il1|]"
                r"(?!\s*freq)|bluetooth\s*(?:r(?:m|n|rn)t|remote)|(?<![a-z])lan(?![a-z])|remote\s*shoot|usb[\s-]*lan",
                re.I)),
    ("a USB row, which its owner sets by hand (docs/decisions/0008)",
     re.compile(r"(?<![a-z])usb(?!\s*(?:streaming|lun|power))", re.I)),
)
# The dialog rows --set chooses in (choose_in_dialog), by name, widened as a chain needs one, each addition a reviewed
# change. Shoot Mode is none: its Down crosses the families and its title names the mode alone, so an OK could switch to
# another family's mode behind the kept switch's record (--to is its path); the flash rows are the owner's (above)
DIALOG_ROWS = frozenset({"Picture Profile", "Drive Mode", "ISO", "Metering Mode"})
SUBMENU_RADIO_ROWS = frozenset({"Recognition Target"})
BUTTON_ROWS = frozenset({"Disp Set of Multi Media", "Play Set of Multi. Media"})
TABLE_CELL_ROWS = frozenset({"Image Quality Settings"})
KEPT = SWITCH_KEPT                             # in the run folder: the switch waiting for --restore (runner reads it)
MODES = {"P": "Program Auto", "A": "Aperture Priority", "S": "Shutter Priority", "M": "Manual Exposure",
         "Auto": "Intelligent Auto"}            # Flash Mode's Autoflash and Flash Off are offered in Auto alone
VIDEO_SYSTEM_ROW = "NTSC/PAL Selector"
VIDEO_SYSTEMS = ("NTSC", "PAL")


def text(cam) -> str:
    return ocr.text_in(ocr.read([cam.frame.path])[cam.frame.path], (0, 0, 640, 480))


def find(cam, cycle, model, label: str):
    """The menu open on the row labelled `label`, by the scan: from the position the screen shows, else from the one
    crawl_run.find_position reaches (a page the scan does not match, the group column, the Main tab's page)."""
    j = scan_position(cam, cycle)
    if j is None:
        j = find_position(cam, cycle, model)
    if j is None or go_to(cam, cycle, model, j, label) is None:
        raise Failed(f"could not reach {label!r} by the scan ({cam.read().kind}, {cam.frame.path.name})")


def open_menu(cam):
    menu_from_shooting(cam)              # MENU, once more if it went unanswered after a download
    # on the Main tab's page (crawl_run.on_main) a Right goes onto its headings or tiles: find takes it off the page by
    # the columns instead (crawl_run.from_main)
    if cam.read().kind == "menu" and cam.read().focus == "groups" and not on_main(text(cam)):
        # the menu reopens where a hand left it, the focus in the group column; a never-open group left lit there
        # (FTP Transfer, Accessibility) is stepped off first, since Right is refused on it (as prove_run's session)
        for key in ("up", "down", "down"):
            if not open_refused(lit_text(cam.frame.image, cam.frame.path), cam.may_open):
                break
            cam.press(key)
        cam.press("right")


def dial_by_menu(cam, cycle, model, say):
    """Mode Dial Control Set = Set with Menu. Right on the row shows a note about the setting first (its OK leads on,
    ), then one of two screens:
    - a two-option list: Down to Set with Menu, OK (choose_by_menu);
    - the table of one cell per dial with the Set All buttons below (the a1 II's: kit2_a1fin_movie_m
      00016_right.png), known as afreg_run knows it (proving.tables.dial_table): shooting_cell_by_menu puts the
      Shooting Mode Dial's cell alone on Set with Menu and never presses a Set All button.
    Any other screen stops the switch. The note's OK goes only as the run's --info-ok names it, or where the camera
    refuses MENU on it and OK is its only button (proving.screens.pass_note): MENU on a note the camera
    takes cancels the row, and the switch stops there."""
    from proving.screens import pass_note
    find(cam, cycle, model, DIAL_ROW)
    lit = lit_text(cam.frame.image, cam.frame.path)     # the lit bar before Right: --info-ok's judgement reads it
    cam.press("right")
    for _ in range(2):
        if cam.read().kind == "list":
            break
        t = text(cam)
        if dial_table(cam.read().kind, t):
            break
        if not re.search(r"mode dial", t, re.I):
            raise Failed(f"Right on {DIAL_ROW!r} opened {cam.read().kind} ({cam.frame.path.name}): {t[:80]!r}")
        got = pass_note(cam, DIAL_ROW, lit)     # the note's OK
        if "refused" in got:
            raise Failed(f"Right on {DIAL_ROW!r} showed a note not passed: {got['refused']}")
    if cam.read().kind != "list" and dial_table(cam.read().kind, text(cam)):
        shooting_cell_by_menu(cam, say)
        return
    if cam.read().kind != "list":
        raise Failed(f"{DIAL_ROW!r}: no list came ({cam.read().kind}, {cam.frame.path.name})")
    choose_by_menu(cam, DIAL_ROW, say)
    if cam.read().kind == "notice":
        from camkit.live import leave_notice
        say(f"   notice after OK: {text(cam)[:80]!r}")
        leave_notice(cam)


def choose_by_menu(cam, where: str, say):
    """The open two-option list put on Set with Menu: Down until the lit bar reads it (three presses at most), OK."""
    for _ in range(3):
        if option_key(bar_text(cam)) == option_key(BY_MENU):
            break
        cam.press("down")
    else:
        raise Failed(f"{where!r}: {BY_MENU!r} is not in its list ({bar_text(cam)!r})")
    say(f"{where}: choosing {BY_MENU!r}")
    cam.press("enter")


def shooting_cell_by_menu(cam, say):
    """Mode Dial Control Set's table (dial_by_menu): the Shooting Mode Dial's cell on Set with Menu, the other dials'
    cells and the Set All buttons untouched. The lit cell is brought to that dial's cell as the table walk found it and
    checked to be a cell whose dial, named at the right, is the Shooting Mode Dial (proving.tables.to_dial_cell, as
    afreg_run checks its dials), else the switch stops with nothing pressed but the close's MENU; that check is what keeps
    Enter off the Set All buttons (the playbook's rule 8). A cell already on Set with Menu gets no press: MENU back to the
    menu page. A cell on Set with Dial gets Enter, which must open the two-option list, chosen as the list path chooses
    (choose_by_menu); the table must then be back, its lit cell still that dial's and on Set with Menu, and MENU goes
    back to the menu page. A cell read as neither stops the switch, its reading (the camera's own setting) kept in the
    run's events.jsonl, never in the message; so does a menu page that MENU does not bring back."""
    where = f"{DIAL_ROW} / {SHOOTING_DIAL}"
    to_dial_cell(cam, dial_cell(SHOOTING_DIAL), SHOOTING_DIAL)
    shown = option_key(dial_option(cell_value(cam)))
    if shown == option_key(BY_MENU):
        say(f"{where}: already {BY_MENU!r}, nothing chosen")
        back_to_menu(cam, where)
        return
    if shown != option_key(BY_DIAL):
        cam.run.log("dial_cell_unread", step=where, frame=cam.frame.path.name, cell=cell_value(cam))
        raise Failed(f"{where}: its cell reads neither {BY_DIAL!r} nor {BY_MENU!r} ({cam.frame.path.name}; what it "
                     "read is in the run's events.jsonl)")
    if safety.confirmation(text(cam)):
        raise Failed(f"{DIAL_ROW}: the table reads like a confirmation ({cam.frame.path.name})")
    cam.press("enter")
    if cam.read().kind != "list":
        raise Failed(f"{where}: Enter opened {cam.read().kind}, not its list ({cam.frame.path.name})")
    choose_by_menu(cam, where, say)
    if not dial_table(cam.read().kind, text(cam)):
        raise Failed(f"{where}: after OK the screen is {cam.read().kind}, not the table ({cam.frame.path.name})")
    on_dial_cell(cam, SHOOTING_DIAL)
    if option_key(dial_option(cell_value(cam))) != option_key(BY_MENU):
        raise Failed(f"{where}: after OK its cell does not read {BY_MENU!r} ({cam.frame.path.name})")
    back_to_menu(cam, where)


def back_to_menu(cam, where: str):
    """MENU on Mode Dial Control Set's table, which must bring the menu page back (kit2_diffset_movie_switch_m
    00026_menu.png)."""
    cam.press("menu")
    if cam.read().kind != "menu":
        raise Failed(f"{where}: MENU on the table did not bring the menu page back ({cam.read().kind}, "
                     f"{cam.frame.path.name})")


def shoot_mode(cam, cycle, model, family: int, mode: str | None, say, auto: bool = False, opened: int = 0,
               families=None) -> str:
    """Shoot Mode's carousel: Down from `opened` to `family`, Right to `mode` (or the family's remembered one), OK.
    Returns the title chosen. auto: the owner's word for Intelligent Auto (auto_allowed_or_exit)."""
    fams = families if families is not None else families_for(definition(getattr(cam, "run", None)))
    if not (0 <= family < len(fams)):
        raise Failed(f"Shoot Mode: family index {family} out of range for {fams}")
    find(cam, cycle, model, "Shoot Mode")
    cam.press("right")
    head = ocr.text_in(ocr.read([cam.frame.path])[cam.frame.path], (0, 0, 640, 50))
    if cam.read().kind != "dialog" or "shoot mode" not in head.lower():
        raise Failed(f"Right on Shoot Mode opened {cam.read().kind} ({head!r}, {cam.frame.path.name})")
    steps = (family - opened) % len(fams)
    for _ in range(steps):
        cam.press("down")
    got = mode_name(cam)
    say(f"Shoot Mode: the {fams[family]} family is on {got!r}")
    if mode is not None:
        seen = [got]
        for _ in range(16):                     # stills: Auto, P, A, S, M and the memory recalls (MR 1-3, M1-M4)
            if option_key(got) == option_key(mode):
                break
            cam.press("right")
            got = mode_name(cam)
            seen.append(got)
        else:
            raise Failed(f"Shoot Mode: {mode!r} did not come round in the {fams[family]} family (saw {seen})")
    if got.startswith("MR"):
        raise Failed(f"Shoot Mode: the {fams[family]} family is on {got!r}, a memory recall: never chosen")
    from proving.greyed import choice_refused
    refused = choice_refused(cam, "Shoot Mode", f"{fams[family]}, {got}",       # never OK on a greyed entry
                             auto_allowed=auto and got == AUTO_ENTRY)
    if refused:
        raise Failed(refused)
    say(f"Shoot Mode: {fams[family]} family, {got!r}: OK")
    cam.press("enter")
    if cam.read().kind == "notice":
        from camkit.live import leave_notice
        t = text(cam)
        leave_notice(cam)
        raise Failed(f"Shoot Mode refused {got!r}: {t[:90]!r}")
    return got


def _map_labels(path: list, mode: str) -> tuple:
    """(labels, kind) of the row at `path` in the map of the shooting `mode` (unblock_run.labels_of): pass 1's in Stills,
    another mode's crawl as framepos_run.mode_map finds it for the row; (None, None) where no map of the mode has it."""
    from unblock_run import labels_of
    mp = None
    if mode != "Stills":
        from framepos_run import mode_map
        mp = mode_map(mode, path=list(path))
        if mp is None:
            return None, None
    try:
        return labels_of(list(path), mp)
    except (SystemExit, OSError, ValueError, KeyError):
        return None, None


def list_labels(path: list, mode: str = "Stills") -> list | None:
    """A list row's options as the map of the shooting `mode` names them (_map_labels: kit2_crawl_movie for Movie's
    File Format, the movie formats, a row pass 1's map has not); None where that map holds no list at `path` (or no map
    of the mode has the row): set_row then compares the bar with the option alone."""
    labels, kind = _map_labels(path, mode)
    return labels if kind == "list" else None


def dialog_labels(path: list, mode: str = "Stills") -> list | None:
    """A dialog row's entries as the map of the shooting `mode` names them (_map_labels: Picture Profile's Off, PP1 ...
    in kit2_crawl_movie), None where that map holds no dialog at `path`: set_row then chooses nothing in it."""
    labels, kind = _map_labels(path, mode)
    return labels if kind == "dialog" else None


def dialog_at(cam, labels: list) -> int | None:
    """Which of `labels` the open dialog's cursor is on, by its title (proving.options.option_index's dialog reading:
    the orange line under the title, its side strip watched first; the reader where OCR names no one label)."""
    from proving.options import option_index
    return option_index(cam, labels, "dialog")


def dialog_title(cam) -> str:
    """What the open dialog's title line reads (proving.screens.carousel_text), for the run's events only."""
    from proving.screens import carousel_text
    return carousel_text(cam)


def find_dialog_family(labels: list, option: str) -> tuple[int | None, bool]:
    """Locate `option` vertically in dialog `labels`: `(idx, sub_cycle)` where `sub_cycle` is True whenever
    `option` has a `prefix: sub` horizontal sub-option (exact match or prefix family), needing Right verification."""
    if not labels:
        return None, False
    want = match.index_of(labels, option)
    if want is not None:
        return want, ":" in option
    if ":" in option:
        prefix = option_key(option.split(":", 1)[0])
        for i, lbl in enumerate(labels):
            if ":" in lbl and option_key(lbl.split(":", 1)[0]) == prefix:
                return i, True
    return None, False


def choose_in_dialog(cam, path: list, option: str, mode: str) -> None:
    """The open dialog of the row at `path` brought onto `option`, nothing pressed after: Down until its title names
    the option (or its `prefix:` family, then Right for its horizontal sub-option) by the labels the map of `mode`
    gives the row (dialog_labels, dialog_at), one round and two more Downs at most (a dialog wraps); then the entry
    judged on the frame Enter would go on (proving.greyed.choice_refused: drawn grey, or a drawing no reading can tell,
    is no choice). Each refusal is a Failed after MENU alone closed the dialog (proving.greyed.leave); what the title
    read is the run's events', never the message's (it can name the owner's entry, the one the dialog opened on)."""
    from proving import greyed
    name = " > ".join(path)
    if option_key(path[-1]) not in {option_key(r) for r in DIALOG_ROWS}:
        greyed.leave(cam, name)
        raise Failed(f"{name!r} opened a dialog, and --set chooses only in the dialog rows DIALOG_ROWS names "
                     f"({', '.join(sorted(DIALOG_ROWS))}; each one added by a reviewed change): nothing was chosen, "
                     "MENU closed the dialog")
    labels = dialog_labels(path, mode)
    want, sub_cycle = find_dialog_family(labels, option) if labels else (None, False)
    if want is None:
        greyed.leave(cam, name)
        missing = (f"{option!r} is not among the labels the {mode} menu's map gives it" if labels else
                   f"no map of the {mode} menu holds {path[-1]!r} as a dialog, so its entries cannot be told")
        raise Failed(f"{name!r} opened a dialog, and {missing}: nothing was chosen, MENU closed the dialog")
    for _ in range(len(labels) + 2):
        if dialog_at(cam, labels) == want:
            break
        cam.press("down")
    else:
        cam.run.log("set_row_missed", step=name, frame=cam.frame.path.name, title=dialog_title(cam))
        frame = cam.frame.path.name
        greyed.leave(cam, name)
        raise Failed(f"{name!r}: {option!r} did not come round in its dialog ({frame}; what its title read is in the "
                     "run's events.jsonl): nothing was chosen, MENU closed the dialog")
    if sub_cycle:
        for _ in range(8):
            if match.same(dialog_title(cam), option):
                break
            cam.press("right")
        else:
            cam.run.log("set_row_missed", step=name, frame=cam.frame.path.name, title=dialog_title(cam))
            frame = cam.frame.path.name
            greyed.leave(cam, name)
            raise Failed(f"{name!r}: horizontal option {option!r} did not come round ({frame}): nothing was chosen, "
                         "MENU closed the dialog")
    refused = greyed.choice_refused(cam, name, option)
    if refused:
        greyed.leave(cam, name)
        raise Failed(f"{refused}; MENU closed the dialog")


def _button_text(cam) -> str:
    """Text on the currently lit box of an open 'buttons' screen (lit_text, else OCR over the lit box)."""
    lit = lit_text(cam.frame.image, cam.frame.path).strip()
    if lit:
        return lit
    s = cam.read()
    row = getattr(s, "row", None)
    rows = getattr(s, "rows", None) or ()
    boxes = getattr(s, "boxes", None) or ()
    if row is not None and 0 <= row < len(rows) and row < len(boxes):
        y0, y1 = rows[row]
        x0, x1 = boxes[row]
        return ocr.text_in(ocr.read([cam.frame.path])[cam.frame.path], (x0, y0, x1, y1)).strip()
    return ""


def _buttons_title_and_body(cam) -> tuple[str, str]:
    lines = ocr.read([cam.frame.path])[cam.frame.path]
    return (
        ocr.text_in(lines, (0, 0, 640, 60)).strip(),
        ocr.text_in(lines, (0, 0, 640, 430)).strip(),
    )


def choose_in_buttons(cam, path: list, option: str) -> str:
    """Select `option` on an open allowlisted 'buttons' screen, verify title and safety, and return the consent string."""
    name = " > ".join(path)
    s = cam.read()
    if s.kind != "buttons":
        raise Failed(f"{name!r}: expected 'buttons' screen, got {s.kind} ({cam.frame.path.name})")
    title, _ = _buttons_title_and_body(cam)
    if not option_key(title) or option_key(path[-1]) not in option_key(title):
        raise Failed(f"{name!r}: buttons screen title {title[:60]!r} does not name {path[-1]!r} ({cam.frame.path.name})")

    def matched() -> bool:
        got = _button_text(cam)
        return bool(got and (bar_names(got, option, None) or match.same(got, option)))

    limit = max(getattr(s, "count", 0) or 0, 4) + 1
    if not matched():
        for key in ("down", "up"):
            for _ in range(limit):
                prev = cam.read()
                cam.press(key)
                cur = cam.read()
                if cur.kind != "buttons" or screen.same_state(prev, cur):
                    break
                if matched():
                    break
            if matched():
                break
    if not matched():
        cam.run.log("set_row_missed", step=name, frame=cam.frame.path.name, bar=_button_text(cam))
        raise Failed(f"{name!r}: {option!r} did not come round on its buttons screen ({cam.frame.path.name}; "
                     "what it read is in the run's events.jsonl)")

    cur = cam.read()
    if cur.kind != "buttons":
        raise Failed(f"{name!r}: left buttons screen onto {cur.kind} ({cam.frame.path.name})")
    title, body = _buttons_title_and_body(cam)
    if not option_key(title) or option_key(path[-1]) not in option_key(title):
        raise Failed(f"{name!r}: buttons screen title changed to {title[:60]!r} ({cam.frame.path.name})")
    if safety.question_mark(body):
        raise Failed(f"{name!r}: buttons screen shows '?' above footer ({cam.frame.path.name})")
    said = safety.confirmation_refused(text(cam))
    if said:
        raise Failed(f"{name!r}: buttons screen reads as confirmation ({said}) ({cam.frame.path.name})")
    return f"{name} = {option}"


def definition(run=None) -> dict:
    """The camera's definition (camkit.definitions, its public part), as filter_run reads it; {} where there is none
    (no definition file, or a run folder no camera's: its --set items are then list rows, as before)."""
    if run is None or getattr(run, "dir", None) is None:
        return {}
    from camkit import definitions, paths
    try:
        p = definitions.path(run.dir.parent.name)
        return definitions.load_public(p) if p.exists() else {}
    except (OSError, ValueError, KeyError, paths.NoCamera):
        return {}


def _iter_box_proofs(run):
    """Yield valid boxes_run list proof entries from the `proofs.jsonl` beside `run` (never checklist entries)."""
    import boxes_run
    try:
        f = Path(run.dir).parent / boxes_run.PROOF_RUN / "proofs.jsonl"
        lines = f.read_text(encoding="utf-8").splitlines() if f.exists() else []
    except OSError:
        return
    for line in lines:
        if '"boxes"' not in line:
            continue
        try:
            r = json.loads(line)
        except ValueError:
            continue
        if r.get("boxes") is True and r.get("kind") == "list" and isinstance(r.get("path"), list):
            yield r


def box_proofs(run) -> set:
    """The paths boxes_run proved as boxes of a two-box screen: its proof lines (kind "list", "boxes": true; a
    checklist's carry "boxes" too, kind "checklist") in its run beside `run` (boxes_run.PROOF_RUN), each the row's path
    and a box's name; empty where there are none."""
    return {tuple(r["path"]) for r in _iter_box_proofs(run)}


def box_proof_keys(run) -> dict[tuple, set[str]]:
    """The changed record keys recorded per proved two-box path by boxes_run beside `run`."""
    out: dict[tuple, set[str]] = {}
    for r in _iter_box_proofs(run):
        keys = out.setdefault(tuple(r["path"]), set())
        for c in r.get("changes") or ():
            if isinstance(c, dict) and isinstance(c.get("key"), str):
                keys.add(c["key"])
    return out


def _fits(s: dict, mode: str) -> bool:
    return s.get("row_mode") in (None, "", mode)


def _boxes_under(row: list, depth: int, doc: dict, mode: str | None) -> list:
    """The definition's settings one level under `row` (their row `depth` long), on the menu of `mode` (None: any)."""
    return [s for s in doc.get("settings") or [] if isinstance(s.get("row"), list) and len(s["row"]) == depth
            and s["row"][:-1] == row and (mode is None or _fits(s, mode))]


# The S&Q menu's own family of rows: S&Q Settings and Time-lapse Settings, drawn on the S&Q menu whatever
# menu the definition names their two-box screens on (the a1 II's names the Movie menu for S&Q Settings > Frame Rate
# Settings, where the crawls first met it: row_mode Movie, row_menus Movie). On that menu two_box takes such a row only
# where the menu's own page scan draws its top label (family_row): the camera's own word, read from the scan.
FAMILY_ROWS = {"S&Q": ("S&Q Settings", "Time-lapse Settings")}


def family_row(path: list, mode: str, shown=None) -> bool:
    """Whether `path` is a row of the S&Q family (FAMILY_ROWS) on the menu of `mode`, whose own page scan draws its top
    label (`shown`: a callable giving the scan's row labels, called only here)."""
    return bool(path) and path[0] in FAMILY_ROWS.get(mode, ()) and shown is not None and path[0] in shown()


def two_box(path: list, mode: str, doc: dict, proved: set, shown=None, proof_keys: dict | None = None) -> dict | None:
    """The two-box row `path` names a box of, on the menu of the shooting `mode` (S&Q Settings > Frame Rate Settings >
    Rec Frame Rate): the definition (`doc`) holds exactly two boxes under the row on that menu (settings whose row is the
    row's path and a box's name, their row_mode that mode or none), and boxes_run has proved the row's boxes (`proved`,
    box_proofs). When `doc` has no settings yet (pre-definition mapping), falls back fail-closed to `proved` and
    `proof_keys` (`box_proof_keys`) when `shown` confirms the row's top label on this menu. {"row", "box", "names",
    "keys": the records at that row and box}, or None: a list row, set by set_row as before."""
    if len(path) < 2:
        return None
    row, box = list(path[:-1]), path[-1]
    under = _boxes_under(row, len(path), doc, mode)
    if not under and family_row(path, mode, shown):
        under = _boxes_under(row, len(path), doc, None)
    names = sorted({s["row"][-1] for s in under})
    if len(names) == 2 and any((*row, n) in proved for n in names):
        return {"row": row, "box": box, "names": names, "keys": [s["key"] for s in under if s["row"][-1] == box]}
    if not (doc.get("settings") or []) and proof_keys and shown is not None and row[0] in shown():
        pnames = sorted({p[-1] for p in proved if len(p) == len(path) and list(p[:-1]) == row})
        if len(pnames) == 2:
            keys = sorted(proof_keys.get((*row, box), ()))
            if box not in pnames or keys:
                return {"row": row, "box": box, "names": pnames, "keys": keys}
    return None


def hand_refused(path: list, allowed=(), *, connection: str | None = None, usb: bool = False,
                 allow_audio: bool = False) -> str:
    """Why --set does not choose in the row at `path`, or "": never-open / by-hand checks."""
    name = " > ".join(path)
    for part in path:
        link_why = safety.link_refused(part, usb=usb, connection=connection)
        if link_why:
            return f"{name!r} is not set by --set: {part!r} ({link_why})"
        why = safety.never_open(part)
        if why:
            if safety.transport_lifted(part, usb=usb, connection=connection):
                continue
            if allow_audio and safety.audio_row(part) and not safety.never_lifted(part) and not safety.network_words(part):
                continue
            if allowed and part in allowed and not safety.allow_refused(part):
                continue
            return (f"{name!r} is not set by --set: {part!r} is a row the kit never opens or its owner changes by hand "
                    f"({why}; docs/decisions/0002 and 0008)")
        if not safety.transport_lifted(part, usb=usb, connection=connection):
            said = next((words for words, rx in SET_BY_HAND if rx.search(part)), None)
            if said:
                return f"{name!r} is not set by --set: {part!r} is {said}"
    return ""


def set_plan(items: list, mode: str, doc: dict, proved: set, shown=None, proof_keys: dict | None = None, *,
             connection: str | None = None, usb: bool = False, allow_audio: bool = False) -> list:
    """[(path, option, two_box or None)] for --set's items on the menu of `mode`; stops before the link opens on an
    item with no value, on a row its owner changes by hand (hand_refused), on a box its two-box row does not have, and
    on a two-box row the definition holds on another mode's menu only, unless it is the S&Q family's own and the menu's
    page scan draws it (two_box's `shown`)."""
    plan = []
    for item in items:
        row, _, option = item.partition("=")
        path, option = [x.strip() for x in row.split(" > ")], option.strip()
        if not option:
            sys.exit(f"--set {item!r} names no value (ROW=OPTION): nothing was sent to the camera")
        why = hand_refused(path, connection=connection, usb=usb, allow_audio=allow_audio)
        if why:
            sys.exit(f"--set {item!r}: {why}: nothing was sent to the camera")
        box = two_box(path, mode, doc, proved, shown, proof_keys=proof_keys)
        if box is not None and box["box"] not in box["names"]:
            sys.exit(f"--set {item!r}: {box['box']!r} is not one of its two boxes ({' and '.join(box['names'])}): "
                     "nothing was sent to the camera")
        anywhere = _boxes_under(path[:-1], len(path), doc, None) if box is None and len(path) > 1 else []
        names = {s["row"][-1] for s in anywhere}
        if len(names) == 2 and any((*path[:-1], n) in proved for n in names):
            menus = sorted({s.get("row_mode") or "" for s in anywhere} - {""})
            sys.exit(f"--set {item!r}: not a two-box row on the {mode} menu: the definition has it on the "
                     f"{', '.join(menus)} menu only. Nothing was sent to the camera")
        if box is None and not (doc.get("settings") or []) and proof_keys and len(path) > 1:
            pnames = sorted({p[-1] for p in proved if len(p) == len(path) and list(p[:-1]) == list(path[:-1])})
            if len(pnames) == 2:
                sys.exit(f"--set {item!r}: not a two-box row on the {mode} menu (not drawn in its page scan or not yet "
                         "proved with record keys). Nothing was sent to the camera")
        plan.append((path, option, box))
    return plan


def box_moved(box: dict, ch: list) -> str:
    """Why the records that differ (`ch`, camset.diff) after a box was set are not exactly one of that box's records
    (box["keys"], the definition's), or "" when they are."""
    if not ch:
        return f"no record of {box['box']} moved"
    if len(ch) > 1:
        return f"{len(ch)} records moved ({', '.join(c.key for c in ch)}), not one of {box['box']}'s alone"
    if ch[0].key not in box["keys"]:
        return f"{ch[0].key} moved, which the definition names no record of {box['box']} ({', '.join(box['keys'])})"
    return ""


def bar_names(reading, option: str, labels: list | None) -> bool:
    """Whether the lit bar's `reading` names `option`: as read, the radio ring left out (camkit.match.clean); else, where
    the mode's map gives the row's options (`labels`: list_labels) and names `option` among them once, by the one
    option camkit.match.icon_named names in the reading, an icon read as text before the label ("16:9 16:9", Aspect
    Ratio; "XAVES XAVC S HD", Movie's File Format)."""
    if option_key(clean(reading)) == option_key(option):
        return True
    want = match.index_of(labels, option) if labels else None
    if want is None and labels:
        hits = [i for i, lbl in enumerate(labels) if match.icon_named([option], lbl) == 0]
        want = hits[0] if len(hits) == 1 else None
    return want is not None and match.icon_named(labels, reading) == want


def help_refused(kind: str, image) -> str:
    """drive.help_refused: why C4 may not be pressed here as Help, or "" (imported at the call: drive imports the
    provers)."""
    from drive import help_refused as refused
    return refused(kind, image)


def row_drawn(cam) -> tuple:
    """(whether the lit row of the menu or submenu page on show is drawn grey: True, False or None; the measure):
    proving.greyrow.row_grey, the reading kit/provers/greyrow_run.py judges a row by."""
    from proving.greyrow import row_grey
    return row_grey(cam)


def row_refused(cam, path: list) -> None:
    """Failed where the lit row (the last of `path`) is drawn grey: no Right on it, nothing pressed. Where its drawing
    cannot be told the row opens as before: a Right on a row that is grey after all brings the camera's notice, which
    set_row stops on, and chooses nothing."""
    grey, measure = row_drawn(cam)
    if grey:
        raise Failed(f"{' > '.join(path)}: the row is drawn grey (its label reads {measure:.0f}, {cam.frame.path.name}), "
                     "so it was not opened: kit/provers/greyrow_run.py asks the camera why; nothing was pressed on it")


def option_drawn(cam) -> tuple:
    """(whether the option under the cursor of the list on show is drawn grey: True, False, or None where neither eye
    can tell; the proving.greyed.Drawing it was judged by), by the provers' own reading (proving.greyed.drawing: a
    list's lit band by its pixels, as kit/prove_run.py --never-enter-grey judges a list's option; where the pixels
    cannot tell, the second reader's flag where it is asked, as greyed.judge takes it)."""
    from proving import greyed
    d = greyed.drawing(cam)
    if d.grey_by():
        return True, d
    if d.pixels is False or (d.pixels is None and d.reader is False):
        return False, d
    return None, d


def _option_text(cam, opened: str) -> str:
    """The lit option label on an open `list` (`bar_text`) or `sidelist` (`sidelists.side_text`, falling back to
    `bar_ocr` and `bar_text`)."""
    if opened != "sidelist":
        return bar_text(cam)
    from proving import sidelists
    got = sidelists.side_text(cam)
    if not got and getattr(cam.frame, "image", None) is not None and getattr(cam.read(), "bar", None):
        got = sidelists.bar_ocr(cam)
    return got or bar_text(cam)


def grey_refused(cam, path: list, option: str, labels, read_bar=None) -> str:
    """Why `option`, under the cursor of the open list or side list of the row at `path`, is not chosen, or "" where it
    is drawn white, judged on the frame on show, the one Enter would go on (option_drawn). Drawn grey: the camera's
    Help on it, through the kit's guarded Help alone where the screen allows it (proving.greyed.by_help: C4, the
    guide's OK, the list back on the option; drive.help_refused says where not), then MENU out of the list
    (proving.greyed.leave). A drawing neither eye can tell is no choice either (no guess): MENU alone. The words say
    what the option is, that it is drawn grey or not told, what Help named (its blocker only, never its text) and what
    was pressed."""
    from proving import greyed
    read_bar = read_bar or bar_text
    name = " > ".join(path)
    grey, d = option_drawn(cam)
    if grey is False:
        return ""
    frame = cam.frame.path.name
    level = f", its text reads {d.level:.0f}" if d.level is not None else ""
    if grey is None:
        greyed.leave(cam, name)
        return (f"{name}={option}: whether {option!r} is drawn grey cannot be told ({frame}{level}), so it was not "
                "chosen, no guess made: nothing was pressed on it but MENU, which closed its list")
    why = help_refused(cam.read().kind, cam.frame.image)
    if why:
        said, pressed = f"the camera's Help was not asked: {why}", "MENU"
    else:
        reason = greyed.by_help(cam, name, option, lambda: bar_names(read_bar(cam), option, labels))
        said = f"the camera's Help on it: {reason.said()}" if reason else "the camera's Help could not be asked"
        pressed = "Help (C4) and its guide's OK, then MENU"
    greyed.leave(cam, name)
    return (f"{name}={option}: {option!r} is drawn grey in its list (told by the {greyed.told(d.grey_by())}{level}, "
            f"{frame}), so it was not chosen; {said}; nothing was pressed on it but {pressed}, which closed its list")


def set_row(cam, cycle, model, path: list, option: str, say, mode: str = "Stills", allowed=(), *,
            connection: str | None = None, usb: bool = False, allow_audio: bool = False):
    """A list row (a top-level row, or a submenu's: "Proxy Settings > Px Proxy Recording"), a side-list row inside a
    panel ("Picture Profile > PP10 > Gamma=Movie"), or a side-strip dialog row put on `option` and left there: to the
    row by the scan, Right, Down through the list or side list to the option (by the bar's text), OK; an information
    screen with buttons after the choice is taken with its OK where it reads as a table (Exposure Ctrl Type), and where
    it reads as no known kind left with MENU, its OK only where the camera refuses MENU and OK is its only button
    (proving.screens.info_notice_ok); a notice closed with MENU. For the state a prove run needs; the switch's --restore puts the start file back over it. The bar is read
    without the radio ring OCR can put before the saved option ("o Set with Dial", kit2_tables 08452_enter.png), so a
    row already on `option` is found there too (camkit.match.clean), and, by the labels the map of the shooting `mode`
    (the menu the camera shows) gives the row (list_labels), with an icon OCR reads as text before the label
    (bar_names: Aspect Ratio's "16:9 16:9", Movie's File Format "XAVES XAVC S HD"). A row inside a panel ("Viewfinder Bright. >
    Brightness Setup"): OK brings the panel back, its title the panel's own, with its slider lit (an OK in its footer,
    kit2_hdmi_watch 02362 -> 02363), which is the choice made, no information to take. What a screen after the choice
    reads is never said nor put in a failure (it can show the owner's values: a panel's number, a notice): the frame is
    named and the words go to the run's events.jsonl.
    A row whose Right opens a side-strip dialog instead (Picture Profile on the a1 II: its entries a column of icons,
    the lit one's name in orange under the title; calib_grey_looks, kit2_calib_mv 00060_right.png) is brought onto
    `option` by its title and the map's labels for the row (choose_in_dialog), then OK, as a list's option is.
    Nothing drawn grey is entered to choose it (the owner's rule): a row the lit bar reads drawn grey is not opened
    (row_drawn; its notice is kit/provers/greyrow_run.py's to ask, after the camera's Help), and the option under the
    cursor is judged on the frame Enter would go on (grey_refused; a dialog's entry by greyed.choice_refused): drawn
    grey, or a drawing neither eye can tell, is no choice; the run stops with status 1, the switch waiting for its
    --restore. A row its owner changes by hand (hand_refused: decision 2's and 8's) is refused before any press, and a
    dialog row only DIALOG_ROWS names is chosen in."""
    why = hand_refused(path, allowed=allowed, connection=connection, usb=usb, allow_audio=allow_audio)
    if why:
        raise Failed(why)
    find(cam, cycle, model, path[0])
    row_refused(cam, path[:1])
    if len(path) >= 2 and option_key(path[0]) in {option_key(r) for r in TABLE_CELL_ROWS}:
        from proving.tables import set_table_cell

        set_table_cell(
            cam,
            cycle,
            model,
            path[0],
            path[1],
            option,
            say,
            col_label=path[2] if len(path) >= 3 else None,
        )
        return
    if len(path) > 1:
        enter_any(cam, path, 0)
        row_refused(cam, path)
    cam.press("right")
    screen_now = cam.read()
    opened = screen_now.kind
    commit_answer = None
    if opened == "dialog":
        choose_in_dialog(cam, path, option, mode)
    elif opened == "submenu" and (
        (getattr(screen_now, "features", None) or {}).get("sub_radios")
        or option_key(path[-1]) in {option_key(r) for r in SUBMENU_RADIO_ROWS}
    ):
        for _ in range(24):
            if bar_names(bar_text(cam), option, None):
                break
            cam.press("down")
        else:
            cam.run.log("set_row_missed", step=" > ".join(path), frame=cam.frame.path.name, bar=bar_text(cam))
            raise Failed(f"{' > '.join(path)!r}: {option!r} did not come round in its submenu ({cam.frame.path.name}; "
                         "what its bar read is in the run's events.jsonl)")
        row_refused(cam, [*path, option])
    elif opened == "buttons" and option_key(path[-1]) in {option_key(r) for r in BUTTON_ROWS}:
        commit_answer = choose_in_buttons(cam, path, option)
    elif opened not in ("list", "sidelist"):
        raise Failed(f"Right on {' > '.join(path)!r} opened {opened}, not a list or a dialog, or a sidelist ({cam.frame.path.name})")
    else:
        labels = list_labels(path, mode) if opened == "list" else None
        read_bar = (lambda c: _option_text(c, opened)) if opened == "sidelist" else bar_text
        steps = 32 if opened == "sidelist" else 24
        for _ in range(steps):
            if bar_names(read_bar(cam), option, labels):
                break
            cam.press("down")
        else:
            # the option the list was on can be the owner's: kept in the run's events, never in the message
            cam.run.log("set_row_missed", step=" > ".join(path), frame=cam.frame.path.name, bar=read_bar(cam))
            raise Failed(f"{' > '.join(path)!r}: {option!r} did not come round in its list ({cam.frame.path.name}; "
                         "what its bar read is in the run's events.jsonl)")
        refused = grey_refused(cam, path, option, labels, read_bar=read_bar)
        if refused:
            raise Failed(refused)
    say(f"{' > '.join(path)}: choosing {option!r}")
    if commit_answer:
        live.press(cam, "enter", answer=commit_answer)
    else:
        cam.press("enter")
    kind = cam.read().kind
    if kind == opened:
        # OK went unanswered (the press already waited for a late one, camkit.live.OK_LATE): one fresh look, and
        # then the step stops, as prove_run stops a row whose OK leaves the list open; no second OK (no run of the
        # kit's has shown a list or a dialog still open after OK on its option)
        kind = cam.refresh("after-ok").kind
        if kind == opened:
            raise Failed(f"{' > '.join(path)!r}: OK on {option!r} went unanswered, its {opened} still open "
                         f"({cam.frame.path.name})")
    if commit_answer and kind == "unknown" and session.in_playback_now(getattr(cam, "link", None)):
        time.sleep(0.8)
        kind = cam.refresh("playback-settle").kind
    if kind == "playback":
        return
    if len(path) > 1 and option_key(path[0]) in option_key(ocr.text_in(ocr.read([cam.frame.path])[cam.frame.path],
                                                                       (0, 0, 640, 52))):
        return                                   # back in the panel (or submenu) the row is in: the choice is made
    if kind == "notice":
        from camkit.live import leave_notice
        from proving.commit import REFUSED_WORDS
        n_txt = " ".join(text(cam).split())
        cam.run.log("set_row_notice", step=" > ".join(path), frame=cam.frame.path.name, notice=n_txt)
        say(f"   notice after OK ({cam.frame.path.name}; its words are in the run's events.jsonl)")
        leave_notice(cam)
        if REFUSED_WORDS.search(n_txt):
            raise Failed(f"{' > '.join(path)!r}: refused by notice ({cam.frame.path.name})")
    elif kind in ("table", "unknown"):
        info = info_notice_ok(cam, " > ".join(path), kinds=("table", "unknown"), words=False)
        if info:
            cam.run.log("set_row_information", step=" > ".join(path), frame=info["frame"], text=" ".join(info["text"].split()),
                        left_by=info.get("left_by"))
            how = "closed with MENU" if info.get("left_by") == "menu" else "taken with its OK"
            say(f"   information after the choice, {how} ({info['frame']}; its words are in the run's events.jsonl)")


def target_mode(doc: dict, to: str) -> str | None:
    """The live mode's name (the camera file's live_mode, in the definition) a switch to `to` lands in: a stills
    exposure mode (MODES) Stills', a family its own, by its place in the Shoot Mode carousel's Down order
    (shootmode_run.FAMILIES), which is its live-mode code on the a1 II (0 Stills, 1 Movie, 2 S&Q, 3 Time-lapse); None
    where the definition names none."""
    family = 0 if to in MODES else FAMILIES.index(to) if to in FAMILIES else None
    modes = ((doc.get("camera") or {}).get("live_mode") or {}).get("modes") or {}
    return modes.get(str(family)) if family is not None else None


def switch_refused(doc: dict, start, to: str) -> str:
    """Why the switch to `to` is not made from the start file `start`: it would land the camera in a state where it acts
    on one press twice (camkit.slow_states: the S&Q family with S&Q Frame Rate at 1fps on the a1 II), "" otherwise."""
    mode = target_mode(doc, to)
    return slow_states.refusal(doc, start, mode=mode, doing=f"mode_switch --to {to!r}") if mode else ""


def set_refused(doc: dict, sets) -> str:
    """Why a --set item is never made: it would set such a state (camkit.slow_states.sets_state), "" otherwise."""
    for item in sets or ():
        path, sep, option = str(item).rpartition("=")
        why = slow_states.sets_state(doc, [x.strip() for x in path.split(" > ")], option) if sep else ""
        if why:
            return why
    return ""


def switched_mode(to: str) -> str:
    """The shooting mode whose menu the camera shows after a switch to `to` (runner.SCAN_MODES): a stills exposure
    mode (MODES: P, A, S, M, Auto) is Stills, a family its own (S&Q Motion and Time-lapse: S&Q)."""
    return "Stills" if to in MODES else scan_mode(to)


def restore_left(after) -> frozenset:
    """--restore's `expected`, a function of each download `after` (camkit.session calls it): the registration records
    of every memory slot that download shows filled (camkit.not_by_file.filled_left_of), none of a slot it shows empty;
    none where the file cannot be read."""
    from camkit.not_by_file import filled_left_of
    return filled_left_of(after)


def forget(kept: Path, shows: str, say) -> Path:
    """--forget --shows MODE: the kept record renamed mode_switch.forgotten-<date-time>.json beside it, nothing sent to
    the camera; runner.switch_waiting reads only the record's own name, so no run stops on it any more. `shows` is what
    the camera's screen shows now, as its owner or the mapper looked: refused while that is the mode the switch went to
    and not the one it started from (runner.forget_refused: the switch is still in effect, --restore puts it back). The
    renamed file keeps the record, with the claim and its time ("forgotten"), as the run's own note of the switch, and
    the way to undo it is said (rename it back)."""
    if not kept.exists():
        sys.exit(f"no switch is waiting ({kept}): nothing to forget")
    try:
        info = read_json(kept)
    except (OSError, ValueError):
        info = {}
    info = info if isinstance(info, dict) else {}
    if not info:
        sys.exit(f"not forgotten: {kept} is empty or cannot be read, so nothing says which mode the switch left the "
                 "camera in, and the kit cannot check what the screen shows against it. Nothing was sent to the camera "
                 "and the record stays. Only if you are sure the camera is in the mode it should be, remove the record "
                 f"by hand:\n  rm {_quoted(kept)}\n(Windows: del \"{kept}\")")
    why = forget_refused(info, shows, switch_left(info))
    if why:
        sys.exit(f"not forgotten: {why}, so the switch is still in effect. Nothing was sent to the camera and the record "
                 f"stays. Put the camera back with\n  "
                 f"{start.kit_command('kit/provers/mode_switch.py', '--restore', '--run', kept.parent.name)}\n"
                 f"(it uploads the settings file from before the switch: whatever was changed on "
                 "the camera since is undone). If the screen shows another mode, say that one with --shows.")
    to = kept.with_name(f"{kept.stem}.forgotten-{time.strftime('%Y%m%d-%H%M%S')}{kept.suffix}")
    write_json(to, {**info, "forgotten": {"shows": shows, "t": time.strftime("%Y-%m-%d %H:%M:%S"),
                                          "said": "the camera's screen showed this mode when the record was forgotten"}},
               indent=1)
    kept.unlink()
    say(f"forgotten: {kept.name} renamed {to.name}, with what the screen shows ({shows}) and when; nothing was sent to "
        "the camera, and no run takes the camera for left in another mode by this record any more")
    say(f"to undo it, rename it back: mv {_quoted(to)} {_quoted(kept)}  (Windows: ren \"{to}\" \"{kept.name}\")")
    return to


def _quoted(p) -> str:
    """A path in single quotes for a POSIX shell, a quote inside it written so the shell reads it back."""
    return "'" + str(p).replace("'", "'\\''") + "'"


def _read_kept(kept: Path, required: tuple[str, ...] = ()) -> dict:
    """Read a waiting mode_switch.json safely; exit in plain words if corrupt or missing required string fields."""
    try:
        info = read_json(kept)
    except (OSError, ValueError):
        info = None
    if not isinstance(info, dict) or not info or any(not isinstance(info.get(k), str) or not info[k] for k in required):
        sys.exit(f"{kept} is corrupt, empty, or missing required fields, so nothing was sent to the camera. "
                 f"Inspect it or, only if you are sure the camera is in the mode it should be, remove it by hand:\n"
                 f"  rm {_quoted(kept)}\n(Windows: del \"{kept}\")")
    return info


def _connect_after_reboot(run, eyes, *, pending_restore: bool = False, pause: float = 20.0, ceiling: float = 300.0,
                          link_class=Link, clock=time, say=None) -> Link:
    """Wait out a camera reboot and reconnect the link cleanly within `ceiling` seconds."""
    say = say or (lambda m: print(m, flush=True))
    t0 = clock.monotonic()
    deadline = t0 + ceiling
    session.restarted(eyes, clock, pause)
    attempt = 0
    while True:
        attempt += 1
        link = None
        try:
            link = link_class(run, pending_restore=pending_restore)
            link.open()
            if hasattr(eyes, "attach"):
                eyes.attach(link)
            clock.sleep(3.0)
            return link
        except Exception as e:
            if link is not None:
                with contextlib.suppress(Exception):
                    link.close()
            gap = session.RESTART_RETRY if session._connect_failed(e) else 5.0
            if clock.monotonic() + gap > deadline:
                raise Failed(f"{VIDEO_SYSTEM_ROW}: camera did not reconnect within {ceiling:g} s ({e})") from e
            say(f"reconnect {attempt} failed ({str(e)[:80]}); retrying in {gap:g} s")
            clock.sleep(gap)


def _nearest_open_before(cycle, model, label: str) -> str | None:
    """If `label` sits in a group_closed group, return the label of the closest earlier cycle position
    whose group is not group_closed (verified to map back to that exact cycle index), so navigation can
    jump via the tab/group columns and then step strictly DOWN into `label`'s group."""
    from crawl_run import group_closed, known_groups, page_group, target_of
    if not cycle or not model:
        return None
    target, _, _ = target_of(cycle, model, label)
    if target is None:
        return None
    kg = known_groups(model)
    t_grp = page_group(model.get(cycle[target].get("page")))
    if not group_closed(None, t_grp, kg):
        return None
    n = len(cycle)
    for step in range(1, n):
        idx = (target - step) % n
        pos = cycle[idx]
        if pos.get("kind") != "menu" or pos.get("row") is None:
            continue
        pg = model.get(pos.get("page"))
        if not pg:
            continue
        grp = page_group(pg)
        if grp and grp != t_grp and not group_closed(None, grp, kg):
            rows = pg.get("rows") or []
            if pos["row"] < len(rows):
                lbl = rows[pos["row"]].get("label")
                if lbl and target_of(cycle, model, lbl)[0] == idx:
                    return lbl
    return None


def switch_video_system(run, target: str, *, scan=LATEST_SCAN, mode: str = "Stills", pending_restore: bool = False,
                        say=None, pause: float = 20.0, ceiling: float = 300.0, link_class=Link,
                        eyes_factory=eyes_from_config, clock=time) -> str:
    """Switch the camera's video system (NTSC/PAL Selector) to `target` ("NTSC" or "PAL") and verify after reboot."""
    say = say or (lambda m: print(m, flush=True))
    if target not in VIDEO_SYSTEMS:
        raise ValueError(f"video system must be NTSC or PAL, got {target!r}")
    eyes = eyes_factory(run)
    link = None
    try:
        try:
            link = link_class(run, pending_restore=pending_restore)
            link.open()
            if hasattr(eyes, "attach"):
                eyes.attach(link)
            to_shooting(link, eyes, "the video system check")
            before = link.download("video-system-before")
            dl_at = clock.monotonic()
            cur = camset.peek_video_system(before.read_bytes())
            if cur == target:
                say(f"{VIDEO_SYSTEM_ROW}: camera is already on {target}, nothing to switch")
                return cur
            if cur not in VIDEO_SYSTEMS:
                raise Failed(f"{VIDEO_SYSTEM_ROW}: unexpected video system {cur!r} in {before.name}")
            session.wait_lock(dl_at, eyes, clock=clock)
            cycle, model = load_scan(in_mode(scan, mode))
            check_readers()
            cam = LiveCamera(link, eyes, run, may_open=MAY_OPEN)
            rebooting = False
            try:
                open_menu(cam)
                via = _nearest_open_before(cycle, model, VIDEO_SYSTEM_ROW)
                if via:
                    find(cam, cycle, model, via)
                find(cam, cycle, model, VIDEO_SYSTEM_ROW)
                cam.press("right")
                kind = cam.read().kind
                screen_txt = text(cam)
                if kind != "notice" or f"change to {target.lower()}" not in screen_txt.lower() or "reboot" not in screen_txt.lower():
                    cam.press("menu")
                    raise Failed(f"{VIDEO_SYSTEM_ROW}: unexpected screen ({kind}, {cam.frame.path.name})")
                lit = lit_text(cam.frame.image, cam.frame.path)
                if "cancel" in lit.lower():
                    cam.press("up")
                    lit = lit_text(cam.frame.image, cam.frame.path)
                if "enter" not in lit.lower():
                    cam.press("menu")
                    raise Failed(f"{VIDEO_SYSTEM_ROW}: could not highlight Enter ({cam.frame.path.name})")
                say(f"{VIDEO_SYSTEM_ROW}: switching {cur} -> {target} (camera will reboot)")
                cam.confirm_once = f"{VIDEO_SYSTEM_ROW} -> {target}"
                rebooting = True
                try:
                    cam.press("enter")
                except LinkError as e:
                    say(f"{VIDEO_SYSTEM_ROW}: link dropped during reboot as expected ({e})")
            finally:
                try:
                    if not rebooting:
                        with contextlib.suppress(Exception):
                            close_screen(cam, link)
                finally:
                    if hasattr(cam, "release_secret"):
                        cam.release_secret()
            with contextlib.suppress(Exception):
                link.close()
            link = None
            link = _connect_after_reboot(run, eyes, pending_restore=pending_restore, pause=pause, ceiling=ceiling,
                                         link_class=link_class, clock=clock, say=say)
            to_shooting(link, eyes, "the video system check after reboot")
            after = link.download("video-system-after")
            got = camset.peek_video_system(after.read_bytes())
            if got != target:
                raise Failed(f"{VIDEO_SYSTEM_ROW}: after reboot camera reports {got!r}, expected {target!r} ({after.name})")
            say(f"{VIDEO_SYSTEM_ROW}: camera is now on {got} ({after.name})")
            return got
        finally:
            if link is not None:
                with contextlib.suppress(Exception):
                    link.close()
    finally:
        eyes.close()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--to", help="Stills, Movie, S&Q Motion or Time-lapse (the family's remembered mode), or P, A, S, M "
                                 "(a stills exposure mode) or Auto (Intelligent Auto)")
    ap.add_argument("--mode", default=None, help="with a family (--to Movie): its exposure mode, P, A, S, M or Auto, "
                                                 "instead of the one the family remembers")
    ap.add_argument("--keep", action="store_true", help="leave the camera in the new mode for the runs that follow")
    ap.add_argument("--allow", action="append", default=[], metavar="ENTRY",
                    help=f"{AUTO_ENTRY!r} alone: the owner's word for this run that Shoot Mode's Intelligent Auto, whose "
                         "green icon the grey reading cannot judge, may be chosen where it is drawn in its normal look "
                         "(proving.greyed.auto_look); without it --to Auto and --mode Auto are refused as before")
    ap.add_argument("--restore", action="store_true",
                    help="put the kept start file back and check it took: the settings from before the switch, so "
                         "whatever was changed on the camera since is undone too")
    ap.add_argument("--forget", action="store_true",
                    help="rename the kept record and send nothing: for a stale record, the camera put back since by "
                         "hand or by a later session's restore; needs --shows")
    ap.add_argument("--shows", default=None, metavar="MODE",
                    help=f"with --forget: the mode the camera's screen shows now, looked at on the camera or asked of "
                         f"its owner: the family ({', '.join(SHOWN_MODES)}), then the exposure mode when you say one "
                         f"({', '.join(SHOWN_EXPOSURES)}): Movie, \"Stills M\", \"Movie Auto\"")
    ap.add_argument("--set", action="append", default=[], metavar="ROW=OPTION",
                    help="with a switch waiting (--keep): put this list row on OPTION and leave it, for the state a prove "
                         "run needs (a submenu's row as 'Proxy Settings > Px Proxy Recording=On'; a side-strip dialog "
                         "row DIALOG_ROWS names, as 'Picture Profile=PP11'; never a row its owner sets by hand: the "
                         "flash, sound, light, motion, USB, language, area, date, network), or a two-box row's "
                         "box, named as boxes_run names it ('S&Q Settings > Frame Rate Settings > Rec Frame Rate=24p'), "
                         "checked by a download that one of that box's records moved; --restore covers it")
    ap.add_argument("--video-system", choices=VIDEO_SYSTEMS, default=None,
                    help="switch the camera's video system via NTSC/PAL Selector (NTSC or PAL) and verify after reboot")
    ap.add_argument("--scan", default=LATEST_SCAN, type=scan_arg,
                    help="the page scan of the menu the camera shows now (a run in runs/<model>_fw<fw>/, or a path; "
                         "default: the camera's latest page scan made in that mode, runner.latest_scan)")
    add_in_argument(ap, default=None, said="Stills for a switch; with --set, the mode the waiting switch left")
    ap.add_argument("--run", default="kit2_pass2")
    add_info_ok_argument(ap)    # Mode Dial Control Set's note before its list (dial_by_menu: proving.screens.pass_note)
    add_audio_argument(ap)
    a = ap.parse_args()
    notes_named_or_exit(a.info_ok, [DIAL_ROW])
    run = Run(a.run)
    say = lambda m: print(m, flush=True)
    kept = run.dir / KEPT
    if a.forget:
        if a.restore or a.to or a.set:
            sys.exit("--forget only renames the kept record: give it alone (with --shows and --run)")
        if not a.shows:
            sys.exit("--forget needs --shows MODE, what the camera's screen shows now (look at it, or ask its owner): "
                     f"the family ({', '.join(SHOWN_MODES)}), then the exposure mode when you say one "
                     f"({', '.join(SHOWN_EXPOSURES)}), as in --shows Movie or --shows \"Stills M\". Nothing was changed.")
        try:
            shows = shown_mode(a.shows)
        except ValueError as e:
            sys.exit(f"--shows {e}. Nothing was changed.")
        forget(kept, shows, say)
        return
    if a.shows:
        sys.exit("--shows goes with --forget only")
    if a.video_system:
        if a.to or a.set or a.restore or a.forget:
            sys.exit("--video-system goes alone (with --scan, --in and --run)")
        try:
            switch_video_system(run, a.video_system, scan=a.scan, mode=a.in_mode or "Stills", say=say)
        except (Failed, LinkError, safety.Refused) as e:
            say(f"stopped: {type(e).__name__}: {e}")
            sys.exit(1)
        return
    if a.restore:
        if not kept.exists():
            sys.exit(f"no switch is waiting ({kept})")
        info = _read_kept(kept, ("start",))
        start = Path(info["start"])
        hdmi = eyes_from_config(run)
        # a memory slot the switch's session registered (memreg_run in a Movie, S&Q or Time-lapse slot) stays filled:
        # its registration records no settings file sets back are said by key and left out of the count, only where
        # the camera's own download shows that slot filled (camkit.not_by_file.filled_left_of, the session's expected
        # as a function of each download: restore_left), as upload_check leaves them out; every other record counts
        left = restore_left
        try:
            # the start file goes back when anything differs from it, even if the shooting screen does not come; a
            # restore that raises exits EXIT_UNRESTORED (runner.restoring) and the kept record stays
            with restoring("mode_switch --restore"), Link(run) as link:
                hdmi.attach(link)
                ending = end_session(link, hdmi, start, "the restore", tag="restore", expected=left)
        finally:
            hdmi.close()
        # checked after an upload (a reconnect, 40 s); with nothing to upload, the end download already said 0 differ
        if not restore_checked(run, ending, start, expected=left):
            sys.exit(EXIT_UNRESTORED)        # the kept record stays for another --restore (runner.EXIT_UNRESTORED)
        kept.unlink()
        return
    if a.set and not a.to:
        if not kept.exists():
            sys.exit(f"--set wants a switch waiting for --restore ({kept}), whose start file covers what it changes")
        info = _read_kept(kept)
        if info.get("scan_mode"):
            raw_mode, resolve = info["scan_mode"], scan_mode
        else:
            raw_mode, resolve = info.get("to"), switched_mode
        if not isinstance(raw_mode, str) or not raw_mode:
            sys.exit(f"{kept} is corrupt or missing \"to\"/\"scan_mode\", so nothing was sent to the camera. "
                     f"Inspect or remove it by hand:\n  rm {_quoted(kept)}\n(Windows: del \"{kept}\")")
        try:
            now = resolve(raw_mode)
        except ValueError as e:
            sys.exit(f"{kept} has an unknown mode {raw_mode!r}: {e}")
        if a.in_mode and a.in_mode != now:
            sys.exit(f"--in {a.in_mode}: the switch waiting in {kept} left the camera in {now} mode; nothing was sent")
        scanned = []

        def shown() -> set:
            """The row labels this menu's page scan draws (two_box's word for the S&Q family's rows), read once."""
            if not scanned:
                scanned.append(load_scan(in_mode(a.scan, now)))
            return {r.get("label") for p in scanned[0][1].values() for r in p.get("rows") or [] if r.get("label")}
        # a box no two-box row here has: stopped before the link opens
        doc = definition(run)
        why = set_refused(doc, a.set)
        if why:
            sys.exit(why)
        keys = box_proof_keys(run)
        plan = set_plan(a.set, now, doc, box_proofs(run), shown, **({"proof_keys": keys} if keys else {}),
                        connection=configured_connection(), allow_audio=bool(a.allow_audio))
        cycle, model = scanned[0] if scanned else load_scan(in_mode(a.scan, now))
        check_readers()     # no reader listed: stop before the link opens, nothing pressed
        import boxes_run
        hdmi = eyes_from_config(run)
        try:
            with Link(run) as link:
                hdmi.attach(link)
                # the session's start (runner.session_start): the shooting screen, the download, the menu's lock waited
                # out; the session leaves its settings for the waiting switch's --restore
                before = last = session_start(link, hdmi, "the download before the settings", "before-set",
                                              reach=to_shooting, say=False)
                cam = LiveCamera(link, hdmi, run, may_open=MAY_OPEN,
                                 **({"allow_audio": True} if a.allow_audio else {}))
                try:
                    for path, option, box in plan:
                        if box is None:
                            open_menu(cam)
                            set_row(cam, cycle, model, path, option, say, mode=now,
                                    connection=getattr(link, "connection", None),
                                    allow_audio=bool(a.allow_audio))
                            close_screen(cam, link)
                            time.sleep(1.0)
                            continue
                        # a two-box row's box: boxes_run's own opening, look, stepping and OK (from the shooting
                        # screen), then a download that says the records that moved: exactly one of that box's
                        got = boxes_run.set_value(cam, link, cycle, model, box["row"], box["names"], box["box"], option)
                        say(f"{' > '.join(path)}: {option!r} chosen (its values {', '.join(got['values'])}; it held "
                            f"{got['held']!r})")
                        close_screen(cam, link)
                        to_shooting(link, hdmi, f"the download after {box['box']}")
                        time.sleep(2)
                        now_dat = link.download("after-box")
                        moved = camset.diff(camset.read(last), camset.read(now_dat))
                        say(f"   {len(moved)} records moved: {', '.join(f'{c.key} {c.before!r} -> {c.after!r}' for c in moved)}")
                        why = box_moved(box, moved)
                        if why:
                            raise Failed(f"{' > '.join(path)}={option}: {why}")
                        last = now_dat
                finally:
                    try:
                        close_screen(cam, link)
                    finally:
                        if hasattr(cam, "release_secret"):
                            cam.release_secret()
                to_shooting(link, hdmi, "the download after the settings")
                time.sleep(2)
                after = link.download("after-set")
                ch = camset.diff(camset.read(before), camset.read(after))
                say(f"{len(ch)} records differ after the settings:")
                for c in ch[:12]:
                    say(f"   {c.key}: {c.before!r} -> {c.after!r}")
                if not ch:
                    raise Failed("the settings changed nothing")
        except (Failed, boxes_run.NotOffered, safety.Refused) as e:
            # the switch stays waiting: its --restore puts the start file back over whatever was set
            say(f"stopped: {type(e).__name__}: {e}")
            sys.exit(1)
        finally:
            hdmi.close()
        return
    if not a.to:
        sys.exit("--to names the mode (Movie, S&Q Motion, Time-lapse, Stills, or P/A/S/M), --video-system, or --restore")
    if kept.exists():
        sys.exit(f"A switch is still waiting in {kept}; nothing was sent to the camera.\n{switch_advice(kept)}")
    if a.keep:
        # a second kept switch, in another run folder, would leave the kit's record saying the camera is in two modes,
        # and every run would then refuse to start (runner.refuse_switched): one waits at a time, whatever its folder
        for folder, left in switch_waiting():
            f = folder / KEPT
            where = f"{left} mode" if left else "a mode its record does not name"
            sys.exit(f"A switch is still waiting in {paths.shown(f)} (it left the camera in {where}): a second kept "
                     "switch would leave the kit's record naming two modes, and every run would then refuse to start. "
                     f"Nothing was sent to the camera.\n{switch_advice(f)}")
    active_families = families_for(definition(run))
    auto = auto_allowed_or_exit(a.allow)
    if a.to in MODES:
        family, mode = 0, MODES[a.to]
    elif a.to in active_families:
        if a.mode is not None and a.mode not in MODES:
            sys.exit(f"--mode {a.mode!r}: one of {sorted(MODES)}")
        family, mode = active_families.index(a.to), MODES.get(a.mode)
    else:
        sys.exit(f"--to {a.to!r}: one of {active_families} or {sorted(MODES)}")
    cycle, model = load_scan(in_mode(a.scan, a.in_mode or "Stills"))
    check_readers()     # no reader listed: stop before the link opens, nothing pressed
    from proving import greyed
    greyed.say_marks()  # the grey readings this run will not enter on alone (proving.greyed's memory)
    hdmi = eyes_from_config(run)
    start = after = None
    switch_failed = False           # a switch that did not happen exits 1, so --keep's chain does not go on in the old mode
    switched = False                # the switch made, so a failure after it is the upload's, not the switch's
    try:
        with Link(run) as link:
            hdmi.attach(link)
            # the session's start (runner.session_start): the shooting screen, the start download, the menu's lock
            # waited out; the session ends in the switch kept, or with the start file uploaded, its own
            start = session_start(link, hdmi, reach=to_shooting, say=False)
            why = switch_refused(definition(run), start, a.to)
            if why:
                print(why, flush=True)
                raise SystemExit(EXIT_REFUSED)          # nothing pressed after the start download; not an Exception
            has_dial_row = (not model) or any(
                match.key(str(r.get("label") or "")) == match.key(DIAL_ROW)
                for pg in (model.values() if isinstance(model, dict) else model)
                if isinstance(pg, dict)
                for r in (pg.get("rows") or ())
                if isinstance(r, dict)
            )
            cam = LiveCamera(link, hdmi, run, may_open=MAY_OPEN)
            try:
                open_menu(cam)
                if has_dial_row:
                    dial_by_menu(cam, cycle, model, say)
                    close_screen(cam, link)
                    time.sleep(1.0)
                    open_menu(cam)
                else:
                    say(f"{DIAL_ROW} not in page scan; switching via Shoot Mode directly")
                opened = next((i for i, f in enumerate(active_families) if scan_mode(f) == scan_mode(a.in_mode or "Stills")), 0)
                title = shoot_mode(cam, cycle, model, family, mode, say, **({'auto': True} if auto else {}),
                                   opened=opened, **({'families': active_families} if len(active_families) != len(FAMILIES) else {}))
                # the camera's mode is the switch's from here: the menu's lock after a download goes by it
                # (camkit.session.MODE, which runner.load_scan set to the mode the run started in)
                session.MODE = switched_mode(a.to)
            finally:
                try:
                    close_screen(cam, link)
                finally:
                    if hasattr(cam, "release_secret"):
                        cam.release_secret()
            to_shooting(link, hdmi, "the download after the switch")
            time.sleep(2)
            after = link.download(f"mode-{re.sub(r'[^A-Za-z0-9]+', '-', a.to)}")
            ch = camset.diff(camset.read(start), camset.read(after))
            say(f"{len(ch)} records differ after the switch to {a.to} ({title}):")
            for c in ch[:12]:
                say(f"   {c.key}: {c.before!r} -> {c.after!r}")
            if not ch:
                doc = definition(run)
                lm = ((doc.get("camera") or {}).get("live_mode") or {}) if isinstance(doc, dict) else {}
                lm_key, lm_modes = lm.get("key"), lm.get("modes") or {}
                want_mode = target_mode(doc, a.to)
                already = False
                if lm_key and want_mode:
                    from prove_run import held_value
                    cur_live = held_value(camset.read(start), lm_key)
                    if cur_live is not None and lm_modes.get(str(cur_live)) == want_mode and (
                            a.mode is None or option_key(title) == option_key(a.mode)):
                        already = True
                elif want_mode and option_key(title) == option_key(a.to if a.mode is None else a.mode):
                    already = True
                if not already:
                    raise Failed("the switch changed nothing: the camera is as it was")
                say(f"camera is already in {a.to} ({title}); treating no-delta switch as success")
            if a.keep:
                write_json(kept, {"start": str(start), "after": str(after), "to": a.to, "title": title,
                                  **({"mode": a.mode} if a.mode else {}),   # a family's exposure mode (runner.is_auto)
                                  "scan_mode": switched_mode(a.to),        # the menu now up (runner.switch_waiting)
                                  "from": a.in_mode or "Stills",           # the menu it started in (runner.forget_refused)
                                  "t": time.strftime("%Y-%m-%d %H:%M:%S")}, indent=1)     # whole: --restore reads it
                say(f"kept: the camera stays in {a.to}; {kept.name} holds the start file for --restore")
                return
            say(f"restoring the start file {start.name} (the camera restarts)")
            switched = True
            link.upload(start)
            session.MODE = a.in_mode or "Stills"        # the start file's mode again (the lock's rule with it)
    except Exception as e:      # a Failed switch, and anything else after it (a press refused, the feed, a STOP)
        if switched:            # the switch was made and shown; the upload that puts the start file back failed
            say(f"the switch to {a.to} was made; putting the start file back failed: {type(e).__name__}: {e}")
        else:
            say(f"stopped: {e}" if isinstance(e, Failed) else f"stopped: {type(e).__name__}: {e}")
            switch_failed = True
        if start is not None and not kept.exists():
            try:
                with Link(run) as link:
                    hdmi.attach(link)
                    # the start file goes back when anything differs from it, even if the shooting screen does not come
                    ending = end_session(link, hdmi, start, "the restore after a stop", tag="check")
                session.MODE = a.in_mode or "Stills"    # back on the start file, or as it was: the start's mode
                if ending.after is not None and not ending.uploaded:
                    say("the camera is as it was")
                    sys.exit(1 if switch_failed else 0)     # as it was; exit 1 when the switch did not happen
            except Exception as e2:
                say(f"the restore could not start: {e2}")
    finally:
        hdmi.close()
    if start is not None:
        n = verify_restore(run, start)
        say(f"after the restore: {n} records differ from the start file")
        if n != 0:
            sys.exit(EXIT_UNRESTORED)        # the camera is not known to be as the start file (runner)
    if switch_failed:
        sys.exit(1)


if __name__ == "__main__":
    main()

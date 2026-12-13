"""Read-only walk of the screens pass 1 could not read: setting tables and the function picker.

    .venv/bin/python -u kit/table_walk.py [--rows "Image Quality Settings"] [--max-options 400]
        [--info-ok "Custom Key/Dial Set.=<the first-time screen's whole text>"]

Screens (TABLES): Image Quality Settings (SLOT 1/2 cells, each opening a list), Mode Dial Control Set
(Shooting / Drive / Focus Mode Dial rows, each a Set with Dial / Set with Menu list), My Dial Settings
(dial x My Dial 1-3 cells) and Fn Menu Settings (2 x 6 tiles for stills, 2 x 6 for movies; the
second row of that name, 2 x 6 for playback), whose cells open the function picker; Custom Key/Dial Set. for stills and movies (walk_keyset: six page
tabs of keys and the Dial/Wheel grid, each opening the picker). Per table, from its menu row:
  1. Right opens the table; every (cell, arrow) is pressed once, travelling by moves already seen,
     so every cell and button the cursor can reach is found (screen.Screen.marker = its centre). A first-time screen
     before it ("Don't show this again." and OK, Custom Key/Dial Set.'s after a settings reset) is passed as
     proving.screens.notice_before passes it: its OK where --info-ok names it by its whole text, or where the camera
     refuses MENU on it and OK is its only button; else the walk stops, saying the --info-ok to add (right_on_row);
  2. per cell: its row and column labels (OCR), Enter opens its list or picker, Down runs through
     every option until the first comes round, each option's label read; MENU cancels (nothing is
     chosen). A cell that opens a notice ("not available as follows ...") is recorded and OKed only
     when the notice is information, never a confirmation;
  3. MENU leaves the screen: a table's OK button is never pressed.
Settings are downloaded before and after and must not differ. A STOP file cancels and stops.
Results: runs/<model>_fw<fw>/kit2_tables/tables.json {row: {"cells": [...], "buttons": [...], "moves": [...]}}.
"""
import argparse
import collections
import contextlib
import re
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from camkit import coverage, first_open, ocr, paths, safety, screen  # noqa: E402
from camkit.frames import eyes_from_config  # noqa: E402
from camkit.link import StopRequested  # noqa: E402
from camkit.live import leave_notice, lit_text  # noqa: E402
from camkit.runs import Run, clear_restore_by_hand, mark_restore_by_hand  # noqa: E402
from camkit.screen import same_position, same_state  # noqa: E402
from camkit.session import compared, in_playback_now, wait_for  # noqa: E402
from crawl_run import find_position, go_to, target_of  # noqa: E402
from prove_run import Failed, at_label, bar_text, place, same_place  # noqa: E402
from proving import base, prereq, screens  # noqa: E402
from proving.nav import step_option  # noqa: E402
from runner import (EXIT_INCOMPLETE, add_allow_argument, add_info_ok_argument, add_scan_argument,  # noqa: E402
                    allowed_or_exit, cards_statement_refused, info_ok_or_exit, load_scan, menu_from_shooting,
                    prover_session, read_json, recorded_mode, scan_dir, write_json)

TABLES = {
    "Image Quality Settings": {"path": ["Image Quality Settings"], "screen": "table"},
    "My Dial Settings": {"path": ["My Dial Settings"], "screen": "table"},
    "Fn Menu Settings": {"path": ["Fn Menu Settings"], "screen": "fnmenu"},
    # the second row of that name: the playback Fn menu, one section of 2 x 6 tiles
    "Fn Menu Settings (playback)": {"path": ["Fn Menu Settings"], "screen": "fnmenu", "nth": 1,
                                    "fn_rows": ["Playback Upper", "Playback Lower"]},
    # three rows (Shooting / Drive / Focus Mode Dial), each Set with Dial or Set with Menu, taken at
    # once; its Set All buttons act at once too and are never pressed
    "Mode Dial Control Set": {"path": ["Mode Dial Control Set"], "screen": "table", "commit": "menu"},
    # two rows read "Custom Key/Dial Set.": stills first, then movies (their icons tell them apart)
    "Custom Key/Dial Set.": {"path": ["Custom Key/Dial Set."], "screen": "keyset"},
    "Custom Key/Dial Set. (movie)": {"path": ["Custom Key/Dial Set."], "screen": "keyset", "nth": 1},
    "Custom Key Setting": {"path": ["Custom Key Setting"], "screen": "keyset"},       # Playback: three pages
}
FN_ROWS = ["Still Upper", "Still Lower", "Movie Upper", "Movie Lower"]   # by the section icons (camera, movie)
ARROWS = ("down", "right", "up", "left")


def pos_of(s) -> tuple | None:
    """The cursor's place: a table's cell or button and its centre to 4 px (the grid never moves),
    or an Fn Menu tile by its row and column."""
    if s.kind == "fnmenu" and s.row is not None:
        return "cell", s.row, s.field
    if s.kind != "table" or s.marker is None:
        return None
    return s.focus, s.marker[0] // 4 * 4, s.marker[1] // 4 * 4


def picker_text(cam) -> str:
    """OCR of the function under the picker's bar (right of the radio)."""
    s, f = cam.read(), cam.frame
    if s.kind != "picker" or not s.bar:
        return ""
    return ocr.text_in(ocr.read([f.path])[f.path], (370, s.bar[0] - 2, 636, s.bar[1] + 2)).strip()


def picker_where(cam) -> dict:
    """The picker's title (the slot or key), page counter and the selected group's name."""
    s, f = cam.read(), cam.frame
    lines = ocr.read([f.path])[f.path]
    group = ""
    if s.group is not None:
        t = screen.PICK_ROW_TOP + screen.PICK_ROW_PITCH * s.group
        group = ocr.text_in(lines, (95, t, 336, t + screen.PICK_ROW_PITCH))
    return {"title": ocr.text_in(lines, (0, 0, 520, 40)), "page": ocr.text_in(lines, (520, 0, 640, 40)).replace(" ", ""),
            "group": group, "tab": s.field}


def cell_labels(cam, fn_rows=FN_ROWS) -> dict:
    """The cursor cell's row label (text left of the grid on its line), column header (text over the
    grid in its column) and value, by OCR; the evidence frame goes with them. An Fn Menu tile is named
    by its section and place; its value is the function named at the top right."""
    s, f = cam.read(), cam.frame
    lines = ocr.read([f.path])[f.path]
    if s.kind == "fnmenu":
        return {"row_label": fn_rows[s.row], "col_label": str(s.field + 1),
                "value": ocr.text_in(lines, (330, 55, 640, 105)), "frame": f.path.name}
    (x0, x1), (y0, y1) = s.boxes[0], s.bar
    if s.focus == "cell" and x0 < 100:
        # a row bar (Mode Dial Control Set): the row is named in orange under the drawing
        under = sorted((ln for ln in lines if ln.inside((370, 300, 640, 424))), key=lambda ln: ln.y)
        return {"row_label": under[0].text if under else "", "col_label": "",
                "value": ocr.text_in(lines, (x0, y0, x1, y1)), "frame": f.path.name}
    return {"row_label": ocr.text_in(lines, (0, y0, x0 - 4, y1)) if s.focus == "cell" else "",
            "col_label": ocr.text_in(lines, (x0, 52, x1, 110)) if s.focus == "cell" else "",
            "value": ocr.text_in(lines, (x0, y0, x1, y1)), "frame": f.path.name}


class Grid:
    """What the walk knows of one table: each (place, arrow) -> place, and the travel between them.
    A place whose move once ended somewhere else is "unsure": My Dial's OK button keeps a column it
    does not show (Left/Right on it move that column; Up goes back up into it), so
    travel re-plans after every press from where the cursor really is, and routes round unsure places
    when it can."""

    def __init__(self, start):
        self.start, self.moves, self.seen, self.unsure = start, {}, {start}, set()

    def route(self, a, b) -> list | None:
        for avoid in (self.unsure - {a}, set()):
            prev, todo = {a: None}, collections.deque([a])
            while todo:
                p = todo.popleft()
                if p == b:
                    keys = []
                    while prev[p]:
                        p, k = prev[p]
                        keys.append(k)
                    return keys[::-1]
                for (q, k), r in self.moves.items():
                    if q == p and r not in prev and (q == a or q not in avoid):
                        prev[r] = (p, k)
                        todo.append(r)
        return None

    def record(self, here, key, to):
        if (here, key) in self.moves and self.moves[(here, key)] != to:
            self.unsure.add(here)
        self.moves[(here, key)] = to
        self.seen.add(to)

    def travel(self, cam, here, there, exploring=False):
        """Press by press to `there`; exploring, a place with no known way on yet is where it stops."""
        for _ in range(40):
            if here == there:
                return there
            keys = self.route(here, there)
            if keys is None:
                if exploring:
                    return here
                raise Failed(f"no known way from {here} to {there}")
            cam.press(keys[0])
            to = pos_of(cam.read())
            if to is None:
                raise Failed(f"{keys[0]} at {here} left the screen ({cam.read().kind}, {cam.frame.path.name})")
            self.record(here, keys[0], to)
            here = to
        raise Failed(f"travelling to {there} the cursor did not get there in 40 presses ({cam.frame.path.name})")


def explore(cam, grid: Grid, row_place=None, name: str = ""):
    """Press every arrow once at every place the cursor can reach (fails closed off the table). An
    arrow that leaves for the table's own menu row (Left on Mode Dial Control Set) is
    noted as an exit, never used again, and Right goes back in. On a single-column table (Image
    Quality Settings with one slot) Right on a cell opens its chooser: cancel with MENU, re-entering
    via row_place if leaving a notice closed the table too."""
    here = grid.start
    for _ in range(1000):
        untried = [(p, k) for p in sorted(grid.seen) for k in ARROWS if (p, k) not in grid.moves]
        if not untried:
            return here
        # the nearest untried place first
        best = min(untried, key=lambda pk: len(r) if (r := grid.route(here, pk[0])) is not None else 99)
        here = grid.travel(cam, here, best[0], exploring=True)
        if here != best[0]:                 # a move went elsewhere this time: choose again from here
            continue
        cam.press(best[1])
        to = pos_of(cam.read())
        if to is None and row_place is not None and same_place(place(cam), row_place):
            grid.moves[best] = ("exit",)
            print(f"   {best[1]} at {best[0][1:]} leaves for the menu row: back in with Right", flush=True)
            right_on_row(cam, name)
            to = pos_of(cam.read())
            if to is None:
                raise Failed(f"Right from the menu row did not go back into the table ({cam.read().kind}, "
                             f"{cam.frame.path.name})")
            grid.seen.add(to)
            here = to
            continue
        if to is None and best[1] == "right" and best[0][0] == "cell" and cam.read().kind in (
                "list", "picker", "notice", "dialog", "sidelist", "fields", "submenu"):
            opened = cam.read().kind
            if opened == "notice":
                text = ocr.text_in(ocr.read([cam.frame.path])[cam.frame.path], (0, 0, 640, 480))
                if safety.confirmation(text):
                    raise Failed(f"right at {best[0]} opened a confirmation notice ({cam.frame.path.name})")
                if re.search(r"not available|invalid", text, re.I):
                    leave_notice(cam)
                else:
                    cam.press("menu")
            else:
                cam.press("menu")
            grid.moves[best] = ("opens",)
            print(f"   right at {best[0][1:]} opens its {opened}: cancelled with MENU", flush=True)
            to = pos_of(cam.read())
            if to is not None:
                grid.seen.add(to)
                here = to
                continue
            if row_place is not None and same_place(place(cam), row_place):
                right_on_row(cam, name)
                to = pos_of(cam.read())
                if to is None:
                    raise Failed(f"Right from the menu row did not go back into the table ({cam.read().kind}, "
                                 f"{cam.frame.path.name})")
                grid.seen.add(to)
                here = to
                continue
            raise Failed(f"MENU after right at {best[0]} did not return to the cell ({cam.read().kind}, "
                         f"{cam.frame.path.name})")
        if to is None:
            raise Failed(f"{best[1]} at {best[0]} left the screen ({cam.read().kind}, {cam.frame.path.name})")
        grid.record(*best, to)
        here = to
    raise Failed(f"exploring the table did not finish in 1000 steps ({len(grid.seen)} places seen)")


def walk_options(cam, kind: str, limit: int) -> dict:
    """Down through a list or picker until its first state comes round; labels and frames per option."""
    first = cam.read()
    opts = []
    for _ in range(limit):
        s = cam.read()
        if kind == "picker":
            opts.append({"label": picker_text(cam), "frame": cam.frame.path.name, "saved": s.current == s.row,
                         **picker_where(cam)})
        else:
            opts.append({"label": bar_text(cam), "frame": cam.frame.path.name, "saved": s.current == s.row})
        step_option(cam, "down", expected_kinds=(kind,), retries=1)
        if cam.read().kind != kind:
            raise Failed(f"Down in the {kind} left it ({cam.read().kind}, {cam.frame.path.name})")
        if same_state(cam.read(), first):
            return {"options": opts, "wrapped": True}
    return {"options": opts, "wrapped": False}


def open_and_walk(cam, info: dict, limit: int):
    """Enter on the cell or key under the cursor: walk the list or picker it opens and cancel it with
    MENU. A notice is recorded and closed with MENU (OK only on the camera's refusal, "not available", where the camera
    refuses MENU and OK is its only button: camkit.live.leave_notice; never on a confirmation)."""
    cam.press("enter")
    s = cam.read()
    if s.kind in ("list", "picker"):
        info.update(opens=s.kind, **walk_options(cam, s.kind, limit))
        cam.press("menu")                           # cancel: nothing chosen
    elif s.kind == "notice":
        text = ocr.text_in(ocr.read([cam.frame.path])[cam.frame.path], (0, 0, 640, 480))
        info.update(opens="notice", notice=text, notice_frame=cam.frame.path.name)
        if safety.confirmation(text) or not re.search(r"not available|invalid", text, re.I):
            cam.press("menu")
        else:
            # the camera's refusal: MENU, and its OK only where the camera refuses MENU and OK is its only button
            info.update(notice_left_by=leave_notice(cam))
    else:
        info.update(opens=s.kind, frame_opened=cam.frame.path.name)
        cam.press("menu")


def right_on_row(cam, name: str) -> None:
    """Right on the table `name`'s row, and the screen the camera may show before the table's own passed as
    proving.screens.notice_before passes it (a first-time screen, "Don't show this again." and OK; the notice --info-ok
    names for the row); one not passed stops the walk, its message giving the --info-ok to add. No name: Right alone."""
    if not name:
        cam.press("right")
        return
    row = " > ".join(TABLES[name]["path"])
    lit = lit_text(cam.frame.image, cam.frame.path)     # the lit bar before Right: --info-ok's judgement reads it
    cam.press("right")
    got = screens.notice_before(cam, row, lit)
    if got is not None and "refused" in got:
        raise Failed(f"Right on {name!r} opened a notice before its screen, not passed: {got['refused']}")


def _near_pos(pos, candidates, tol: int = 6):
    """Return the closest (x, y) in `candidates` within `tol` px on both axes, else None."""
    best = None
    best_dist = None
    for cx, cy in candidates:
        dx, dy = abs(pos[0] - cx), abs(pos[1] - cy)
        if dx <= tol and dy <= tol:
            dist = dx + dy
            if best_dist is None or dist < best_dist:
                best = (cx, cy)
                best_dist = dist
    return best


def walk_table(cam, name: str, limit: int, only=None, had=None) -> dict:
    """only: the cells (their pos, as recorded) to open this time; the others keep what `had` holds."""
    row_place = place(cam)
    right_on_row(cam, name)
    start = pos_of(cam.read())
    if start is None or cam.read().kind != TABLES[name]["screen"]:
        raise Failed(f"Right on {name!r} opened {cam.read().kind}, not a {TABLES[name]['screen']} ({cam.frame.path.name})")
    grid = Grid(start)
    here = explore(cam, grid, row_place, name=name)
    print(f"{name}: {sum(p[0] == 'cell' for p in grid.seen)} cells, "
          f"{sum(p[0] == 'button' for p in grid.seen)} buttons, {len(grid.moves)} moves", flush=True)
    cells, buttons = [], []
    kept = {tuple(c["pos"]): c for c in (had or {}).get("cells", [])} if only else {}
    for p in sorted(grid.seen, key=lambda q: (q[0], q[2], q[1])):
        if only and p[0] == "cell" and _near_pos(tuple(p[1:]), only) is None:
            prev = _near_pos(tuple(p[1:]), kept)
            if prev is not None:
                cells.append(kept[prev])
            continue
        here = grid.travel(cam, here, p)
        info = {"pos": list(p[1:]), **cell_labels(cam, TABLES[name].get("fn_rows", FN_ROWS))}
        if p[0] == "button":
            buttons.append(info)
            print(f"   button {info['value']!r}", flush=True)
            continue
        if TABLES[name]["screen"] == "table" and re.search(r"set\s*all|rec\.?\s*media|^\s*ok\s*$", info["value"], re.I):
            # reads like a button (they act at once): never Enter, whatever the shape said. Not on
            # the Fn Menu, whose tiles show functions ("Rec. Media Settings" is one)
            info["reads_as_button"] = True
            buttons.append(info)
            print(f"   cell {p[1:]} reads like a button ({info['value']!r}): not entered", flush=True)
            continue
        open_and_walk(cam, info, limit)
        if pos_of(cam.read()) != p:
            if same_place(place(cam), row_place):
                right_on_row(cam, name)
                here = pos_of(cam.read())
                if here is None:
                    raise Failed(f"{name}: Right from the menu row did not go back into the table "
                                 f"({cam.read().kind}, {cam.frame.path.name})")
            else:
                raise Failed(f"{name}: after the {info['opens']} the cursor is not back on its cell "
                             f"({cam.read().kind}, {cam.frame.path.name})")
        else:
            here = p
        n = len(info.get("options", []))
        print(f"   {info['row_label']!r} / {info['col_label']!r} = {info['value']!r}: {info['opens']}"
              + (f", {n} options{'' if info.get('wrapped', True) else ' (did not come round)'}" if n else ""), flush=True)
        cells.append(info)
    cam.press("menu")                                   # leave without OK (Fn Menu: back to the row)
    if not same_place(place(cam), row_place):
        raise Failed(f"MENU on {name!r} did not go back to its row ({cam.read().kind}, {cam.frame.path.name})")
    return {"path": TABLES[name]["path"], "screen": TABLES[name]["screen"], "commit": TABLES[name].get("commit", "ok"),
            "nth": TABLES[name].get("nth", 0), "start": list(start[1:]),
            "columns": sorted({c["pos"][0] for c in cells}),
            "cells": cells, "buttons": buttons,
            "moves": [[list(a[0]), a[1], list(b)] for a, b in grid.moves.items()]}


def key_tabs(cam, g: int):
    """On the Custom Key tabs: Down (the tabs wrap round their six pages) to page tab g."""
    for _ in range(7):
        s = cam.read()
        if s.kind != "keyset" or s.focus != "tabs":
            raise Failed(f"not on the Custom Key tabs ({s.kind}, {cam.frame.path.name})")
        if s.group == g:
            return
        cam.press("down")
    raise Failed(f"Custom Key page tab {g} not reached")


def reopen(cam, row_place, g: int, focus: str, step=None, name: str = ""):
    """Back where the walk was after MENU left the screen for the menu row: Right (right_on_row, for the table `name`),
    the page's tab, Enter, then `step` (moves along the keys or grid cells) checked by the caller."""
    if not same_place(place(cam), row_place):
        raise Failed(f"not on the Custom Key row ({cam.read().kind}, {cam.frame.path.name})")
    right_on_row(cam, name)
    key_tabs(cam, g)
    cam.press("enter")
    if cam.read().kind != "keyset" or cam.read().focus != focus:
        raise Failed(f"Enter on page tab {g} did not go into its {focus} ({cam.read().focus}, {cam.frame.path.name})")
    for k in step or []:
        cam.press(k)


def key_info(cam) -> dict:
    """The key or dial under the cursor: its name (orange, under the drawing; a dial's function under
    it), the function in its row or cell, and on the Dial/Wheel grid the column header (M / Other)."""
    s, f = cam.read(), cam.frame
    lines = ocr.read([f.path])[f.path]
    (x0, x1), (y0, y1) = s.boxes[0], s.bar
    # the name is the first line there: on the Dial/Wheel page the dial's function follows on the next
    # line, and that is the user's own setting, not a name
    under = sorted((ln for ln in lines if ln.inside((370, 300, 640, 424))), key=lambda ln: ln.y)
    name = " ".join(ln.text for ln in sorted((ln for ln in under if abs(ln.y - under[0].y) <= 12),
                                             key=lambda ln: ln.x)) if under else ""
    out = {"key": name, "value": ocr.text_in(lines, (x0, y0, x1, y1)), "frame": f.path.name}
    if s.focus == "cell":
        out["col_label"] = ocr.text_in(lines, (x0, 140, x1, 190))
    return out


def back_on(cam, row_place, g, focus, test, step, name: str = "") -> None:
    """After a list or picker was cancelled: on the same key or cell again (MENU may have left the
    whole screen, in which case the walk goes back in the same way)."""
    if test(cam.read()):
        return
    if cam.read().kind == "keyset" and cam.read().focus == "tabs":
        cam.press("enter")
        for k in step:
            cam.press(k)
    elif same_place(place(cam), row_place):
        reopen(cam, row_place, g, focus, step, name)
    if not test(cam.read()):
        raise Failed(f"after the picker the cursor is not back where it was ({cam.read().kind}, {cam.frame.path.name})")


def walk_keyset(cam, name: str, limit: int) -> dict:
    """Custom Key/Dial Set.: per page tab (they wrap round six pages), Enter goes into its keys (or, on
    Dial/Wheel, its grid); each key or cell opens the function picker, walked and cancelled. The
    grid is walked as a snake (Right, Down, Left, Down...): each move must land on a new cell. Its
    checkbox ("Separate M mode and other modes") is never pressed. MENU leaves to the row."""
    row_place = place(cam)
    right_on_row(cam, name)
    s = cam.read()
    if s.kind != "keyset" or s.focus != "tabs":
        raise Failed(f"Right on {name!r} opened {s.kind} ({s.focus}), not the Custom Key tabs ({cam.frame.path.name})")
    pages, order = [], []
    for _ in range(6):
        g = cam.read().group
        if g in order:
            break
        order.append(g)
        lines = ocr.read([cam.frame.path])[cam.frame.path]
        page = {"tab": g, "title": ocr.text_in(lines, (60, 50, 365, 105)),
                "counter": ocr.text_in(lines, (520, 0, 640, 40)).replace(" ", ""), "frame": cam.frame.path.name}
        cam.press("enter")
        s = cam.read()
        if s.kind != "keyset" or s.focus not in ("keys", "cell"):
            raise Failed(f"Enter on page tab {g} opened {s.kind} ({s.focus}, {cam.frame.path.name})")
        page["focus"], items, step = s.focus, [], []
        if s.focus == "keys":
            while True:
                r = cam.read().row
                info = {"row": r, **key_info(cam)}
                open_and_walk(cam, info, limit)
                back_on(cam, row_place, g, "keys",
                        lambda x, r=r: x.kind == "keyset" and x.focus == "keys" and x.row == r, step, name)
                items.append(info)
                print(f"   page {g} key {r} {info['key']!r} = {info['value']!r}: {info['opens']}, "
                      f"{len(info.get('options', []))} options", flush=True)
                cam.press("down")
                step = step + ["down"]
                s = cam.read()
                if s.kind != "keyset" or s.focus != "keys" or s.row is None or s.row <= r:
                    break                                  # round to the first key, or out of the keys
        else:
            # a snake through the grid: along the row, then Down and back. Left is never pressed in
            # the first column, where it could take the focus out to the tabs
            seen, direction, left_x = [], "right", cam.read().marker[0]
            one_col = bool(s.boxes) and (s.boxes[0][1] - s.boxes[0][0]) >= 200
            while True:
                here = cam.read().marker
                seen.append(here)
                info = {"pos": list(here), **key_info(cam)}
                open_and_walk(cam, info, limit)
                back_on(cam, row_place, g, "cell",
                        lambda x, h=here: x.kind == "keyset" and x.focus == "cell" and x.marker == h, step, name)
                items.append(info)
                print(f"   page {g} cell {here} = {info['value']!r}: {info['opens']}, "
                      f"{len(info.get('options', []))} options", flush=True)

                def new_cell(x, seen=seen):
                    return x.kind == "keyset" and x.focus == "cell" and x.marker not in seen
                moved = False
                if not one_col and (direction == "right" or here[0] > left_x + 6):
                    cam.press(direction)
                    step = step + [direction]
                    s = cam.read()
                    if s.kind != "keyset" or s.focus != "cell":
                        raise Failed(f"{direction} in the Dial/Wheel grid left it ({s.kind}, {s.focus}, {cam.frame.path.name})")
                    moved = new_cell(s) and abs(s.marker[1] - here[1]) <= 6
                if not moved:
                    cam.press("down")
                    step = step + ["down"]
                    s = cam.read()
                    if not new_cell(s) or s.marker[1] <= here[1]:
                        break                              # the bottom row: the grid is done
                    if not one_col:
                        direction = "left" if direction == "right" else "right"
        page["items"] = items
        pages.append(page)
        cam.press("menu")                                  # out of the keys: the camera goes back to the row
        if same_place(place(cam), row_place):
            right_on_row(cam, name)
            key_tabs(cam, g)
        elif not (cam.read().kind == "keyset" and cam.read().focus == "tabs"):
            raise Failed(f"MENU from page {g}'s keys went to {cam.read().kind} ({cam.frame.path.name})")
        cam.press("down")                                  # the next page
    for _ in range(3):
        if cam.read().kind != "keyset":
            break
        cam.press("menu")
    if not same_place(place(cam), row_place):
        raise Failed(f"MENU on {name!r} did not go back to its row ({cam.read().kind}, {cam.frame.path.name})")
    return {"path": TABLES[name]["path"], "screen": "keyset", "nth": TABLES[name].get("nth", 0), "pages": pages}


def _picker_slots(tbl: dict) -> list[tuple[str, list[str]]]:
    slots: list[tuple[str, list[str]]] = []
    seen_names: set[str] = set()

    def add(name: str, options: list) -> None:
        if not options:
            return
        label = name
        n = 2
        while label in seen_names:
            label = f"{name} #{n}"
            n += 1
        seen_names.add(label)
        slots.append((label, [str(x) for x in options]))

    if tbl.get("screen") == "keyset":
        for page in tbl.get("pages") or ():
            tab = page.get("tab")
            for item in page.get("items") or ():
                if item.get("opens") in ("picker", "list") and item.get("options"):
                    name = str(item.get("key") or item.get("value") or f"page{tab}:{item.get('pos') or item.get('row')}")
                    add(name, item.get("options") or [])
    else:
        for cell in tbl.get("cells") or ():
            if cell.get("options"):
                row_l, col_l = cell.get("row_label"), cell.get("col_label")
                name = " / ".join(str(x) for x in (row_l, col_l) if x) or str(cell.get("label") or cell.get("pos") or "")
                add(name, cell.get("options") or [])
    return slots


def diff_pickers(tables_data: dict, table_names=None, baseline: str | None = None) -> dict:
    """Compare picker/list option sets across slots within each walked table without touching any camera."""
    names = list(tables_data) if table_names is None else [n for n in table_names if n in tables_data]
    out: dict = {}
    for tname in names:
        slots = _picker_slots(tables_data.get(tname) or {})
        if not slots:
            out[tname] = {"baseline": None, "baseline_count": 0, "slots": {}, "differing": []}
            continue
        clusters: dict[tuple[str, ...], list[str]] = {}
        for slot_name, opts in slots:
            clusters.setdefault(tuple(opts), []).append(slot_name)
        base_slot = None
        if baseline:
            needle = baseline.lower()
            base_slot = next((s for s, _ in slots if needle in s.lower()), None)
        if base_slot is None:
            best_opts = max(clusters, key=lambda k: len(clusters[k]))
            base_slot = clusters[best_opts][0]
        base_opts = dict(slots)[base_slot]
        base_set = set(base_opts)
        slot_diffs = {}
        differing = []
        for slot_name, opts in slots:
            slot_set = set(opts)
            only_here = [o for o in opts if o not in base_set]
            missing = [o for o in base_opts if o not in slot_set]
            slot_diffs[slot_name] = {
                "count": len(opts),
                "matches_baseline": (opts == base_opts),
                "only_here": only_here,
                "missing_from_baseline": missing,
            }
            if opts != base_opts:
                differing.append(slot_name)
        out[tname] = {
            "baseline": base_slot,
            "baseline_count": len(base_opts),
            "slots": slot_diffs,
            "differing": differing,
        }
    return out


def _table_in_model(table_spec: dict, model: dict, cycle: list | None = None) -> bool:
    """Whether the table's root menu row exists in the page scan's model."""
    path = table_spec.get("path") or []
    if not path or not model:
        return True
    label = path[0]
    if cycle:
        return target_of(cycle, model, label)[0] is not None
    from page_model import same_text

    return any(
        same_text(row.get("label"), label)
        for page in model.values()
        if isinstance(page, dict)
        for row in (page.get("rows") or ())
        if isinstance(row, dict)
    )


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--rows", action="append", default=None, help="tables to walk (default: all)")
    ap.add_argument("--max-options", type=int, default=400, help="Down presses at most per list or picker")
    ap.add_argument("--cell", action="append", default=None,
                    help="with one --rows table: open only this cell (its pos as in tables.json, e.g. 1,5) and "
                         "keep the others' earlier walk")
    ap.add_argument("--diff-pickers", action="store_true",
                    help="offline: diff walked picker/list options across slots in tables.json")
    ap.add_argument("--tables-file", default=None, type=paths.run_arg,
                    help="path or run folder of tables.json (for --diff-pickers or --set table cells; default: "
                         "runs/<camera>/kit2_tables/tables.json)")
    ap.add_argument("--baseline", default=None,
                    help="with --diff-pickers: slot name substring to use as baseline instead of largest cluster")
    ap.add_argument("--run", default="kit2_tables",
                    help="run folder in runs/<camera>/ (default kit2_tables)")
    add_scan_argument(ap)
    add_info_ok_argument(ap)
    prereq.add_set_argument(ap)
    add_allow_argument(ap)
    a = ap.parse_args()
    if a.diff_pickers:
        tf = Path(a.tables_file) if a.tables_file else (Run("kit2_tables").dir / "tables.json")
        src = (tf / "tables.json") if tf.is_dir() else tf
        if not src.exists():
            sys.exit(f"tables file not found: {src}")
        tables_data = read_json(src)
        report = diff_pickers(tables_data, table_names=a.rows, baseline=a.baseline)
        for tname, info in report.items():
            print(f"{tname}: baseline={info['baseline']!r} ({info['baseline_count']} options), "
                  f"{len(info['differing'])}/{len(info['slots'])} differ", flush=True)
            for sname in info["differing"]:
                sd = info["slots"][sname]
                print(f"  {sname}: +{len(sd['only_here'])} only_here={sd['only_here'][:5]}, "
                      f"-{len(sd['missing_from_baseline'])} missing={sd['missing_from_baseline'][:5]}", flush=True)
        return 0
    if a.allow:
        allowed_or_exit(a.allow)
    if a.tables_file:
        tf = Path(a.tables_file)
        base.TABLES = (tf / "tables.json") if tf.is_dir() else tf
    sets = prereq.parse_sets(a.set, a.allow)
    todo = [t for t in TABLES if not a.rows or t in a.rows]
    # --info-ok names a table's first-time screen by its row ("Custom Key/Dial Set.") and the screen's whole text
    screens.INFO_OK.update(info_ok_or_exit(a.info_ok, [" > ".join(TABLES[t]["path"]) for t in todo],
                                           labels={x for t in todo for x in TABLES[t]["path"]}))
    cycle, model = load_scan(a.scan)
    if model:
        applicable = []
        for name in todo:
            if _table_in_model(TABLES[name], model, cycle):
                applicable.append(name)
            else:
                print(f"{name}: not on this body's menu; skipped", flush=True)
        todo = applicable
    run = Run(a.run)
    out_path = run.dir / "tables.json"
    found = read_json(out_path) if out_path.exists() else {}
    hdmi = eyes_from_config(run)
    set_mode = recorded_mode(scan_dir(a.scan)) or "Stills" if sets else "Stills"
    # a read-only walk in the session every runner runs (runner.prover_session): closed with cleanup presses after it
    # whatever stopped it; if anything changed, the start goes back, and a camera not known to be as the start file
    # exits EXIT_UNRESTORED
    failed_tables: list[str] = []
    unhandled = False
    with prover_session(run, hdmi, start_why="the settings download", say_start=False,
                        end_why="the settings download after the walk", watch_restart=bool(sets),
                        **({"may_open": set(a.allow)} if a.allow else {})) as s:
        cam = s.cam
        try:
            if sets:
                prereq.apply_sets(
                    cam,
                    s.link,
                    hdmi,
                    cycle,
                    model,
                    s.start,
                    sets,
                    mode=set_mode,
                    allowed=tuple(a.allow),
                )
            if todo or not model:
                menu_from_shooting(cam)
                j = next((i for i, p in enumerate(cycle) if same_position(cam.read(), p["screen"])), None)
                if j is None and cam.read().kind == "menu":
                    j = find_position(cam, cycle, model)
                if j is None:
                    raise Failed(f"the menu opened on a screen the scan does not know ({cam.read().kind})")
            for idx_t, name in enumerate(todo):
                t = TABLES[name]
                row_path = t["path"]
                try:
                    if idx_t > 0:
                        if cam.read().kind != "menu":
                            menu_from_shooting(cam)
                        j = next((i for i, p in enumerate(cycle) if same_position(cam.read(), p["screen"])), None)
                        if j is None and cam.read().kind == "menu":
                            j = find_position(cam, cycle, model)
                        if j is None:
                            raise Failed(f"before {name!r}, the menu did not match scan")
                    seen = first_open.seen_record(run.root.name)
                    is_first = not seen.seen(row_path)
                    if is_first:
                        why_cards = cards_statement_refused("table_walk.py")
                        if seen.skips(row_path, why_cards):
                            print(f"{name}: {first_open.UNSEEN} ({why_cards or 'previous first open failed'}): skipped",
                                  flush=True)
                            continue
                    j = go_to(cam, cycle, model, j, t["path"][0])
                    for _ in range(t.get("nth", 0)):            # the next row with the same label
                        cam.press("down")
                        j = (j + 1) % len(cycle)
                        if not same_position(cam.read(), cycle[j]["screen"]):
                            j = None
                            break
                    if j is None or not at_label(cam, "menu", t["path"][0]):
                        raise Failed(f"on the way to {name!r} a screen was not the one the scan recorded")
                    if is_first:
                        mark_restore_by_hand(
                            run.root,
                            run.dir.name,
                            s.start,
                            f"the first open of {' > '.join(row_path)!r} on this body may drop the link or act",
                        )
                        first_open.failed_look(run.root.name, run.dir.name, row_path, "not_reached",
                                               note=first_open.PENDING)
                        try:
                            right_on_row(cam, name)
                        except Exception:
                            first_open.failed_look(run.root.name, run.dir.name, row_path, "acted")
                            raise
                        opened_kind = cam.read().kind
                        cam.press("menu")
                        if cam.read().kind not in ("menu", "shooting", "playback"):
                            cam.press("menu")
                        if cam.read().kind == "menu":
                            cam.press("menu")
                        view = wait_for(hdmi, ("shooting", "playback"), "a first open's check", link=s.link)
                        if view == "playback" or in_playback_now(s.link):
                            first_open.failed_look(run.root.name, run.dir.name, row_path, "acted")
                            raise Failed(f"{name}: first open reached playback view; cannot verify settings")
                        after = s.link.download("first-open")
                        done = time.monotonic()
                        changes = compared(s.start, after, say=lambda m: None)
                        if changes:
                            first_open.failed_look(run.root.name, run.dir.name, row_path, "changed",
                                                   records=[c.key for c in changes])
                            raise Failed(f"{name}: first open changed records: {[c.key for c in changes]}")
                        clear_restore_by_hand(run.root)
                        coverage.append_look(run.root.name, {
                            "t": coverage.now(), "run": run.dir.name, "kit": coverage.kit_commit(),
                            "by": "prove", "path": [str(x) for x in row_path], "option": None, "did": "open",
                            "screen": opened_kind, "result": "no_change", "records_changed": [],
                        })
                        base.wait_lock(done, hdmi, clock=time)
                        menu_from_shooting(cam)
                        j = find_position(cam, cycle, model)
                        if j is None:
                            raise Failed(f"{name}: menu after first-open check did not match scan")
                        j = go_to(cam, cycle, model, j, t["path"][0])
                        for _ in range(t.get("nth", 0)):
                            cam.press("down")
                            j = (j + 1) % len(cycle)
                            if not same_position(cam.read(), cycle[j]["screen"]):
                                j = None
                                break
                        if j is None or not at_label(cam, "menu", t["path"][0]):
                            raise Failed(f"after first-open check on {name!r}, row did not match scan")
                    if t["screen"] == "keyset":
                        found[name] = walk_keyset(cam, name, a.max_options)
                    else:
                        only = {tuple(int(v) for v in c.split(",")) for c in a.cell} if a.cell else None
                        found[name] = walk_table(cam, name, a.max_options, only, found.get(name))
                    write_json(out_path, found, indent=1, ensure_ascii=False)     # whole: the earlier tables' walks stay
                    if not same_position(cam.read(), cycle[j]["screen"]):
                        raise Failed(f"back on {name!r}, the row does not look as the scan recorded it")
                except Failed as exc:
                    print(f"{name}: failed: {exc}", flush=True)
                    failed_tables.append(name)
                    try:
                        import json as _json
                        with open(run.dir / "failures.jsonl", "a", encoding="utf-8", newline="\n") as ff:
                            ff.write(_json.dumps({"path": [str(x) for x in row_path], "table": name,
                                                  "why": str(exc)}) + "\n")
                    except OSError:
                        pass
                    with contextlib.suppress(Exception):
                        s.close()
        except StopRequested:
            print("STOP file: cancelling", flush=True)
        except Exception as e:
            print(f"error: {type(e).__name__}: {e}; cancelling", flush=True)
            unhandled = True
        s.close()               # cleanup presses; when they fail too, the restore all the same
    return EXIT_INCOMPLETE if (failed_tables or unhandled) else 0


if __name__ == "__main__":
    sys.exit(main())

"""Prove a checkbox grid: Focus Area Limit (24 focus areas in 7 columns, two rows in view).

    .venv/bin/python -u kit/provers/grid_run.py [--row "Focus Area Limit"] [--scan kit2_page_scan]

Like kit/prove_run.py's checklists: one visit per cell puts the previous cell back and flips the next
(neighbours are one Right apart), OK, a settings download, a diff with the start; a last visit puts
the last cell back and must leave nothing changed. The pixel reader gives the cursor's cell and every
cell's tick ("checkgrid"); the cell's name is the subtitle over the grid (OCR), checked against pass 1's
labels before Enter. Down from the grid reaches the buttons; OK is the left one. The screen after OK is read by
proving.commit.after_ok: a cell the camera will not untick ("Item not selected.", a refusal) is recorded as refused, and
an information notice is closed with MENU, the visit applied (any notice was a refusal). Proofs go to
runs/<model>_fw<fw>/kit2_pass2/proofs.jsonl as kind "checklist", so the report and definition_update read them unchanged;
the start file goes back on at the end and is checked.
"""
import argparse
import json
import re
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import camset, ocr, paths, safety, screen  # noqa: E402
from camkit.frames import eyes_from_config  # noqa: E402
from camkit.runs import Run  # noqa: E402
from crawl_run import go_to  # noqa: E402
from prove_run import PASS1, Failed, enter_any, option_key, to_shooting, vlm_option  # noqa: E402
from proving.base import wait_lock  # noqa: E402
from proving.commit import after_ok  # noqa: E402
from proving.screens import later, settled  # noqa: E402
from runner import (add_in_argument, add_scan_argument, changes_of, in_mode, load_scan,  # noqa: E402
                    menu_from_shooting, proofs_file, prover_session, read_json, scan_position)

# a notice after the grid's OK that refuses the visit: prove_row's words, and the a1 II's "Item not selected." where
# the OK would leave a cell it will not (kit2_pass2 80289, 80897)
REFUSED = re.compile(r"not available|invalid|not selected", re.I)
SUBTITLE = (0, 60, 640, 118)
OK_BOX = (73, 362, 313, 418)             # the OK button under the grid; Cancel is right of it
COLS = 7


def lines(cam):
    return ocr.read([cam.frame.path])[cam.frame.path]


def subtitle(cam) -> str:
    return ocr.text_in(lines(cam), SUBTITLE).strip()


def ok_lit(cam) -> bool:
    x0, y0, x1, y1 = OK_BOX
    return float(screen._orange(cam.frame.image)[y0:y1, x0:x1].mean()) > 0.5


def grid_cols(path: list, run_root: Path | None = None) -> int:
    """Return grid column count from Pass 1 map for `path`, falling back to `COLS`."""
    try:
        rr = run_root if run_root is not None else paths.run_root(required=False)
        base_dir = (rr / "kit2_pass1") if rr is not None else PASS1
        map_path = base_dir / ("map.json" if (base_dir / "map.json").exists() else "map_all.json")
        if map_path.is_file():
            row = next((r for r in read_json(map_path)["rows"] if r["path"] == path), None)
            if isinstance(row, dict) and row.get("options"):
                cols = max(int((o.get("index") or [0, 0])[1]) for o in row["options"] if len(o.get("index") or ()) >= 2) + 1
                if cols > 0:
                    return cols
    except Exception:
        pass
    return COLS


def tick(cam, cols: int = COLS) -> bool | None:
    s = cam.read()
    if s.kind != "checkgrid" or s.focus != "rows" or s.row is None or s.field is None:
        return None
    use_cols = getattr(s, "cols", None) or cols
    i = s.row * use_cols + s.field
    return s.slots[i] == "ticked" if i < len(s.slots) else None


def labels_of(path: list, run_root: Path | None = None) -> list:
    rr = run_root if run_root is not None else paths.run_root(required=False)
    base_dir = (rr / "kit2_pass1") if rr is not None else PASS1
    map_path = base_dir / ("map.json" if (base_dir / "map.json").exists() else "map_all.json")
    row = next(r for r in read_json(map_path)["rows"] if r["path"] == path)
    if row["kind"] != "checkgrid":
        sys.exit(f"{' > '.join(path)} is a {row['kind']}, not a checkbox grid")
    return [o["label"] for o in sorted(row["options"], key=lambda o: tuple(o["index"]))]


def open_grid(cam, cycle, model, path):
    menu_from_shooting(cam)              # MENU, once more if it went unanswered after a download
    j = scan_position(cam, cycle)
    if j is None or go_to(cam, cycle, model, j, path[0]) is None:
        raise Failed(f"could not reach {path[0]!r} by the scan")
    enter_any(cam, path, 0)
    cam.press("right")
    title = ocr.text_in(lines(cam), (0, 0, 640, 52))
    if cam.read().kind != "checkgrid" or option_key(path[-1]) not in option_key(title):
        raise Failed(f"Right on {path[-1]!r} opened {cam.read().kind} ({title!r}), not its grid")


def cell_now(cam, labels: list, cols: int = COLS) -> int | None:
    keys = [option_key(x) for x in labels]
    sub = option_key(subtitle(cam))
    cur = tick(cam) if cols == COLS else tick(cam, cols=cols)
    return keys.index(sub) if cur is not None and sub in keys else None


def to_cell(cam, labels: list, k: int, cols: int = COLS):
    """To cell k by rows and columns: the subtitle says which cell the cursor is on; Left/Right stay in
    a grid row, Up/Down change rows (Right from a row's last cell does not go on)."""
    for _ in range(12):
        at = cell_now(cam, labels) if cols == COLS else cell_now(cam, labels, cols=cols)
        if at is None:
            raise Failed(f"cannot tell which cell the cursor is on (subtitle {subtitle(cam)!r})")
        if at == k:
            return
        use_cols = getattr(cam.read(), "cols", None) or cols
        (r, c), (tr, tc) = divmod(at, use_cols), divmod(k, use_cols)
        # along the row first: the last row is short (3 cells), and Down where no cell lies below goes
        # to the buttons
        key, steps = (("right" if tc > c else "left"), abs(tc - c)) if c != tc else (("down" if tr > r else "up"), abs(tr - r))
        for _ in range(steps):
            cam.press(key)
    raise Failed(f"cell {labels[k]!r} never took the cursor (subtitle {subtitle(cam)!r})")


def to_ok(cam):
    for _ in range(6):
        if cam.read().focus == "button":
            break
        cam.press("down")
    if cam.read().focus == "button" and not ok_lit(cam):
        cam.press("left")                         # Down from a right-hand column lands on Cancel
    word = ocr.text_in(lines(cam), OK_BOX)
    if cam.read().focus != "button" or not ok_lit(cam) or option_key(word) != option_key("OK"):
        raise Failed(f"the cursor is not on OK ({word!r}, {cam.frame.path.name})")


def visit(cam, link, hdmi, cycle, model, path, labels, cells: list, cols: int = COLS) -> dict:
    """Flip `cells` in order, OK, download. Returns what the proof record needs."""
    open_grid(cam, cycle, model, path)
    flipped = []
    for k in sorted(cells):
        if cols == COLS:
            to_cell(cam, labels, k)
        else:
            to_cell(cam, labels, k, cols=cols)
        from proving.greyed import choice_refused
        why = choice_refused(cam, " > ".join(path), labels[k])     # a grid cell: no reading tells one, so refused
        if why:
            raise Failed(why)
        before = tick(cam) if cols == COLS else tick(cam, cols=cols)
        cam.press("enter")
        after = tick(cam) if cols == COLS else tick(cam, cols=cols)
        if before is None or after is None or after == before:
            raise Failed(f"Enter did not flip {labels[k]!r} ({before} -> {after})")
        flipped.append({"box": k, "label": labels[k], "ticked": after})
    to_ok(cam)
    full = ocr.text_in(lines(cam), (0, 0, 640, 480))
    if safety.confirmation(full):
        raise Failed(f"the grid reads like a confirmation ({safety.confirmation(full)}): no OK")
    chosen, seen_vlm = cam.frame.path.name, later(vlm_option, cam)
    cam.press("enter")
    # what the camera did with it (proving.commit.after_ok, the grid's refusal words): a refusal or an information
    # notice closed with MENU, never OK, and only the refusal is no applied visit (any notice was)
    got = after_ok(cam, " > ".join(path), refusal=REFUSED)
    row_frame = cam.frame.path.name
    to_shooting(link, hdmi, "the download after OK")    # camlink waits up to 5 s for the camera to allow the download
    dat = link.download(f"{path[-1]}-cells{'-'.join(map(str, sorted(cells)))}")
    wait_lock(time.monotonic(), hdmi, clock=time)       # the menu's lock after it (camkit.session.wait_lock)
    return {"boxes": flipped, "chosen_frame": chosen, "row_frame": row_frame, "vlm": seen_vlm,
            "dat": dat, "notice": got.notice, "applied": got.applied}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--row", default="Focus Area Limit", help="the grid row's path, ' > ' between submenus")
    add_scan_argument(ap)
    add_in_argument(ap)
    ap.add_argument("--context", default=None, help="the state these proofs are made in")
    ap.add_argument("--first", type=int, default=0, help="start at this cell (the cells before it proved already)")
    a = ap.parse_args()
    path = a.row.split(" > ")
    if any(safety.never_open(p) for p in path):
        sys.exit("that row is on the never-open list")
    run = Run("kit2_pass2")
    scan_dir = in_mode(a.scan, a.in_mode)
    labels = labels_of(path)
    cols = grid_cols(path)
    n = len(labels)
    cycle, model = load_scan(scan_dir)
    hdmi = eyes_from_config(run)
    with proofs_file(run, a.context) as out, \
            prover_session(run, hdmi, say_start=False, end_why="the settings download after the grid") as s:
        cam, link, start = s.cam, s.link, s.start
        base = camset.read(start)
        print(f"start file: {start.name}; {n} cells ({cols} cols): {labels}", flush=True)
        flipped = []
        for i in range(a.first, n + 1):
            got = visit(cam, link, hdmi, cycle, model, path, labels, flipped + ([i] if i < n else []), cols=cols)
            ch = camset.diff(base, camset.read(got["dat"]))
            label = labels[i] if i < n else "(all back)"
            rec = {"path": path, "kind": "checklist", "index": i, "label": label, "boxes": got["boxes"],
                   "chosen_frame": got["chosen_frame"], "vlm": settled(got["vlm"]), "row_frame": got["row_frame"],
                   "dat": got["dat"].name, "base": start.name, "notice": got["notice"],
                   "applied": got["applied"], "grid": True, "changes": changes_of(ch)}
            out.write(json.dumps(rec) + "\n")
            out.flush()
            what = ", ".join(f"{b['label']!r} {'ticked' if b['ticked'] else 'unticked'}" for b in got["boxes"])
            brief = ", ".join(f"{c.key} {c.before!r}->{c.after!r}" for c in ch[:6]) or "no change"
            print(f"   {what:52s} {brief}", flush=True)
            flipped = [] if not got["applied"] or i >= n else [i]
            if i == n and ch:
                # unticking the area in use moves the focus area (and spot size) in use, and
                # ticking it again leaves them: the start file puts them back below
                print(f"   every cell back; {len(ch)} records moved with the area in use: "
                      f"{[c.key for c in ch][:8]}", flush=True)


if __name__ == "__main__":
    main()

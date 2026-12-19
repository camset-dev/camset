"""Checklists: a box's label (stars counted where it has no text), its tick and a radio sub-option's dot, the OK
button, and the prover that flips one box per visit and puts the last one back."""
import json
import re
import time
from pathlib import Path

import numpy as np

from camkit import ROOT, camset, definitions, ocr, paths, safety, screen
from camkit.frames import load
from camkit.live import lit_text
from page_model import same_text
from runner import changes_of, info_ok_for

from . import nav
from .base import Failed, RestoreAfter, finish_attempt, frame_file, job_meta, new_attempt
from .nav import after_download, to_row
from .putback import mirrored_boxes, put_back_leftovers, say_put_back, untick_merged
from .screens import INFO_OK, later, option_key, pass_named_notice, place, same_place, settled, vlm_option

CHECK_LATER = ("DISP",)          # DISP (Screen Disp) Set: radio sub-options inside, done last, by itself (--rows names it)
OK_RIGHT = ("DISP (Screen Disp) Set", "DISP (Screen Display)")   # checklists whose OK/Cancel sit right of the boxes (Down wraps)
# --info-ok: {row: the notice's whole text as its words} (runner.info_ok_or_exit), set by kit/prove_run.py's main(): the
# information notice Right opens on such a row before its checklist (the a1 II's Different Set for Still/Mv) is taken
# with its OK on each visit, by pass_named_notice's judgement; a row not named, or a notice it refuses, fails as before.
# INFO_OK is proving.screens.INFO_OK, the one dict every runner's --info-ok fills

def _camera_data_file(cam_or_model: str | tuple | None) -> Path | None:
    """Resolve data/<model>_fw<fw>/camera_<model>_fw<fw>.json for a key, (model, fw) tuple, or bare model name."""
    if not cam_or_model:
        return None
    if isinstance(cam_or_model, tuple):
        if len(cam_or_model) != 2 or not all(cam_or_model):
            return None
        key = paths.key(*cam_or_model)
        p = definitions.camera_file(key)
        return p if p.is_file() else None
    text = str(cam_or_model)
    if paths.KEY.match(text):
        p = definitions.camera_file(text)
        return p if p.is_file() else None
    matches = sorted((ROOT / "data").glob(f"{text}_fw*/camera_{text}_fw*.json"))
    return matches[0] if matches else None


def camera_proving(
    cam_or_model: str | tuple | None,
    doc: dict | None = None,
) -> tuple[dict[str, list[str]], dict[str, list[str]], set[str]]:
    """Load per-camera (labels, icon_rows, disp_modes) from camera_<model>_fw<fw>.json['proving']."""
    p = _camera_data_file(cam_or_model)
    if p is not None:
        try:
            raw = (json.loads(p.read_text(encoding="utf-8")).get("proving") or {})
        except (OSError, ValueError):
            raw = {}
    else:
        raw = {}
    labels = {str(k): list(v) for k, v in (raw.get("labels") or {}).items()}
    icon_rows = {str(k): list(v) for k, v in (raw.get("icon_rows") or {}).items()}
    disp = {str(k) for k in (raw.get("disp_modes") or ())}
    if not disp and doc is not None:
        disp = disp_mode_keys(doc)
    return labels, icon_rows, disp


def disp_mode_keys(doc: dict | None) -> set[str]:
    """Return global record keys tracking current monitor/finder DISP mode from `doc`."""
    out: set[str] = set()
    for s in (doc or {}).get("settings") or ():
        key = s.get("key") or ""
        if not key.startswith("global:") or "[" in key:
            continue
        name = (s.get("name") or "").lower()
        note = (s.get("note") or "").lower()
        if ("disp" in name or "display mode" in name) and (
            "monitor" in name or "finder" in name or "display mode" in name or "in use" in note
        ) and "screen disp" not in name and bool(s.get("values")) and "set" not in name:
            out.add(key)
    return out


DISP_MODES = camera_proving(paths.A1II)[2]   # the display mode in use, on the monitor and in the finder


def star_label(map_path, fr: str) -> str | None:
    """A star-only checklist box (Rating Set(Custom Key)) from pass 1's saved frame: "★" times the
    stars counted on the cursor row (OCR and the VLMs read "* ** *" and "1 star"). None when the frame
    is missing or the row shows any text."""
    f = frame_file(map_path, fr)
    if f is None:
        return None
    fr_ = load(f)
    s = screen.read(fr_)
    n = screen.box_stars(fr_.image, s)
    if not n or re.search(r"[A-Za-z0-9]", box_text(fr_, s)):
        return None
    return "★" * n


def box_text(f, s) -> str:
    """OCR on a checklist's cursor row, after its checkbox, inside its own column."""
    x0, x1 = s.boxes[0] if s.boxes else (10, 630)
    left = (
        (max(128, x0 + 36) if s.row is None else max(100, x0 + 42))
        if (s.features or {}).get("sub_checklist")
        else max(60, x0 + 50)
    )
    return ocr.text_in(ocr.read([f.path])[f.path], (left, s.bar[0] - 2, min(620, x1), s.bar[1] + 2)).strip()


def check_box_label(cam) -> str:
    s, f = cam.read(), cam.frame
    if s.kind != "checklist" or not s.bar or s.focus != "rows":
        return ""
    return box_text(f, s)


def on_box(cam, labels: list, box: int) -> bool:
    """The checklist's cursor is on box `box`: star boxes by their star count, others by label."""
    if set(labels[box]) == {"★"}:
        return screen.box_stars(cam.frame.image, cam.read()) == len(labels[box])
    return is_box(check_box_label(cam), labels, box)


def is_box(read: str, labels: list, box: int) -> bool:
    """The row read is box `box`: the longest box label inside the reading is that box's. A row can
    show its value after its name and an icon before it ("4 Shutter Speed Range 1/60 - 1/200"), and
    one label can sit inside another ("Eye" in "Eye/Head")."""
    if same_text(read, labels[box]) or option_key(read) == option_key(labels[box]):
        return True
    inside = [i for i, l in enumerate(labels) if option_key(l) and option_key(l) in option_key(read)]
    return bool(inside) and max(inside, key=lambda i: len(option_key(labels[i]))) == box


def check_state(cam) -> bool | None:
    s = cam.read()
    if s.kind != "checklist" or s.focus != "rows" or s.row is None or s.row >= len(s.slots):
        return radio_state(cam)
    return s.slots[s.row] == "ticked"


def on_radio(cam) -> bool:
    """The cursor is on a radio sub-option: an indented bar the reader gives no slot (DISP Set's
    "Exposure: On" / "Exposure: TimeOut" under a box)."""
    s = cam.read()
    return s.kind == "checklist" and s.focus == "rows" and s.row is None and bool(s.bar) and \
        bool(s.boxes) and s.boxes[0][0] >= 20


def radio_parent_label(labels: list[str], index: int, radio_indices: set[int] | None = None) -> str | None:
    """Parent checkbox label directly above an indented radio sub-option at `index`, or None."""
    if not radio_indices or index < 0 or index >= len(labels) or index not in radio_indices:
        return None
    for j in range(index - 1, -1, -1):
        if j not in radio_indices and labels[j]:
            return labels[j]
    return None


def on_sub_button(cam) -> bool:
    """Non-checkbox sub-settings icon button inside a checklist (e.g. DISP Custom 1..3 wrench button)."""
    s = cam.read()
    return s.kind == "checklist" and s.focus is None and s.row is None and s.bar is None


def radio_state(cam) -> bool | None:
    """A radio sub-option's dot on the cursor row: red/orange when chosen, grey when not."""
    if not on_radio(cam):
        return None
    s = cam.read()
    if (s.features or {}).get("sub_checklist"):
        img = cam.frame.image
        for _rx, ry, _rw, rh, ticked in screen._inline_radios(screen._grey(img), screen._orange(img)):
            cy = ry + rh // 2
            if s.bar[0] - 4 <= cy <= s.bar[1] + 4:
                return ticked
        return None
    y = (s.bar[0] + s.bar[1]) // 2
    r, g, b = cam.frame.image[y - 3:y + 3, 54:60].reshape(-1, 3).mean(0)
    if r > 140 and g < 90:
        return True
    if r > 140 and abs(r - g) < 25 and abs(g - b) < 25:
        return False
    return None


def focused_button(cam) -> str:
    """OCR of the orange button the cursor is on (OK or Cancel)."""
    s, f = cam.read(), cam.frame
    if s.kind != "checklist" or s.focus != "button" or not s.bar:
        return ""
    o = screen._orange(f.image)[s.bar[0]:s.bar[1] + 1]
    xs = np.nonzero(o.sum(axis=0) > 3)[0]
    if not len(xs):
        return ""
    # the widest unbroken orange span: a red tick in a box row beside the button (DISP Set's OK sits
    # level with "For viewfinder") must not widen the box
    runs = np.split(xs, np.nonzero(np.diff(xs) > 1)[0] + 1)
    xs = max(runs, key=len)
    box = (int(xs.min()), s.bar[0], int(xs.max()) + 1, s.bar[1] + 1)
    text = ocr.text_in(ocr.read([f.path])[f.path], box).strip()
    if not text and (eng := ocr.second()):
        text = ocr.text_in(ocr.read([f.path], eng=eng)[f.path], box).strip()
    return text


def read_boxes(cam, name: str, labels: list) -> tuple[set, set] | tuple[set, set, set]:
    """Before the first visit: Right into the checklist, Down through every box reading its state, then
    MENU (Cancel) back to the row. Returns (radio, held) or (radio, held, skip) where `skip` holds
    non-checkbox sub-settings icon buttons. Only lists with radio sub-options need it; others return at
    once with nothing read."""
    if not name.startswith(CHECK_LATER):
        return set(), set()
    cam.press("right")
    radio, held, skip = set(), set(), set()
    for i in range(len(labels)):
        if i:
            cam.press("down")
        if on_sub_button(cam):
            skip.add(i)
            continue
        if not on_box(cam, labels, i):
            raise Failed(f"{name}: reading the boxes, the cursor is on {check_box_label(cam)!r}, not {labels[i]!r}")
        state = check_state(cam)
        if state is None:
            raise Failed(f"{name}: cannot read {labels[i]!r} ({cam.frame.path.name})")
        if on_radio(cam):
            radio.add(i)
        if state:
            held.add(i)
    print(f"   boxes ticked or chosen: {[labels[i] for i in sorted(held)]}; radio sub-options: "
          f"{[labels[i] for i in sorted(radio)]}"
          + (f"; sub-settings skipped: {[labels[i] for i in sorted(skip)]}" if skip else ""), flush=True)
    cam.press("menu")
    return (radio, held, skip) if skip else (radio, held)


def prove_check_row(cam, link, run, job, base_path: Path, out, top=None) -> Path:
    try:
        return _prove_check_row(cam, link, run, job, base_path, out, top)
    finally:
        nav.QUIET_SHOOTING = False


def _prove_check_row(cam, link, run, job, base_path: Path, out, top=None) -> Path:
    """A checklist, one box per visit: each visit puts the previous box back and flips the next, then
    OK on the OK button, download, diff with the row's base (so only the flipped box's records show);
    a last visit puts the last box back and must leave nothing changed. Each box is found by counting
    Downs from the top row and checked by its label; its tick is read before and after Enter.
    A box the camera will not untick on its own (the only one ticked: Rating Set's "Item not
    selected.") is proved afterwards together with the box below it, then both put back.
    Records written on every OK whatever the boxes (Rating Set's second copy of the 1-star box stays
    0 until the screen is first saved) do not fail the last visit; they are kept as "written_on_ok".
    A row --info-ok names (INFO_OK) has its information notice taken with its OK after each Right, once a visit, where
    pass_named_notice passes it (the lit bar read before Right as the row); each proof line then carries "info_ok":
    {"row", "passed": true, "frame"}. A notice it refuses fails the row, nothing pressed on it."""
    path, name, labels = job["path"], " > ".join(job["path"]), job["labels"]
    phrase = info_ok_for(INFO_OK, name)
    attempt = new_attempt(run)
    n = len(labels)
    partner: dict = {}                          # radio sub-option -> the one it is put back with
    nav.QUIET_SHOOTING = name.startswith(OK_RIGHT)
    row_place = place(cam)
    base = camset.read(base_path)
    last, flipped = base_path, []               # flipped: the boxes the last visit left changed
    every, applied = None, 0                    # record keys every applied box visit changed, and how many
    history, flips = [], []                     # each download's records differing from the start, and its flipped boxes
    put_back = None                             # why the last visit left records differing (all_back)

    def visit(boxes: list, index, label: str, first: bool, extra: dict) -> tuple:
        nonlocal last, every, applied
        if not first:
            to_row(cam, path, top, row_place)
            if not same_place(place(cam), row_place):
                raise Failed(f"{name}: back at the row, the page or cursor row is not the one proved before")
        lit = lit_text(cam.frame.image, cam.frame.path) if phrase is not None else ""
        cam.press("right")
        info = None
        if phrase is not None and cam.read().kind == "notice":
            got = pass_named_notice(cam, name, phrase, lit)
            if "refused" in got:
                raise Failed(f"{name}: Right opened a notice, not passed: {got['refused']}")
            info = {"row": got["row"], "passed": True, "frame": got["frame"]}
        if cam.read().kind != "checklist" or cam.read().focus != "rows":
            raise Failed(f"{name}: Right opened {cam.read().kind}, not the checklist's rows")
        at, changed_boxes, judged = 0, [], None     # judged: the uncalibrated reading the boxes went by (greyed)
        for box in sorted(boxes):                # Down only: the boxes in screen order
            for _ in range(box - at):
                cam.press("down")
            at = box
            if not on_box(cam, labels, box):
                seen = screen.box_stars(cam.frame.image, cam.read())
                raise Failed(f"{name}: the cursor is on {('★' * seen) if seen else check_box_label(cam)!r}, "
                             f"not {labels[box]!r}")
            from . import greyed
            if greyed.NEVER_ENTER:              # --never-enter-grey: a box drawn grey, or not told, is not flipped
                why = greyed.choice_refused(cam, name, labels[box])
                if why:
                    raise Failed(why)
                judged = greyed.reading_of(cam) or judged
            before = check_state(cam)
            cam.press("enter")
            after = check_state(cam)
            if before is None or after is None or after == before:
                raise Failed(f"{name}: Enter did not flip {labels[box]!r} ({before} -> {after})")
            parent_lbl = radio_parent_label(labels, box, radio)
            changed_boxes.append({"box": box, "label": labels[box], "ticked": after,
                                  **({"radio": labels[partner[box]]} if box in partner else {}),
                                  **({"parent": parent_lbl} if parent_lbl else {})})
        if name.startswith(OK_RIGHT):         # the buttons sit right of the boxes; Down only wraps round
            cam.press("right")
        for _ in range(n + 3):                  # down to the buttons; the first is OK (Enter on Rating Set)
            if cam.read().focus == "button":
                break
            cam.press("down")
        if cam.read().focus != "button" or option_key(focused_button(cam)) not in (option_key("OK"), option_key("Enter")):
            raise Failed(f"{name}: the cursor is not on OK ({focused_button(cam)!r})")
        chosen, seen_vlm = cam.frame.path.name, later(vlm_option, cam)
        cam.press("enter")
        s = cam.read()
        notice, refused = None, False
        if s.kind == "notice":
            text_n = ocr.text_in(ocr.read([cam.frame.path])[cam.frame.path], (0, 0, 640, 480))
            if safety.confirmation(text_n):
                raise Failed(f"{name}: after OK a confirmation came up ({cam.frame.path.name})")
            refused = True
            notice = {"text": text_n, "frame": cam.frame.path.name}
            print(f"   refused: {text_n[:90]!r}", flush=True)
            cam.cancel_to_menu()
            from .commit import REFUSED_WORDS
            if judged and any(b["ticked"] for b in changed_boxes) and REFUSED_WORDS.search(text_n):
                # a box ticked on that the band read white, and the camera refused the OK with a refusal notice
                # (REFUSED_WORDS, as an axis value's; an untick refused, as the last box of a list that needs one, or an
                # unrelated notice, says nothing of grey): the row is marked misjudged
                from . import greyed
                greyed.mark_misjudged(name, judged, greyed.run_name(run), chosen, notice)
        elif s.kind != "shooting" and not same_place(place(cam), row_place):
            raise Failed(f"{name}: after OK the screen is {s.kind} ({cam.frame.path.name}), not the row")
        dat = link.download(f"{path[-1]}-box{index}")
        done = time.monotonic()
        changes = camset.diff(base, camset.read(dat))
        history.append({ch.key: ch.after for ch in changes})
        flips.append({} if refused else {b["box"]: b["ticked"] for b in changed_boxes})
        rec = {"path": path, **job_meta(job), "kind": "checklist", "index": index, "label": label, "attempt": attempt,
               "boxes": changed_boxes, "chosen_frame": chosen, "vlm": settled(seen_vlm), "row_frame": cam.frame.path.name, "dat": dat.name,
               "base": base_path.name, "notice": notice, "applied": not refused, **extra,
               **({"info_ok": info} if info else {}), "changes": changes_of(changes)}
        if judged:
            from . import greyed
            rec["grey_judged"] = greyed.UNMEASURED[judged]
        out.write(json.dumps(rec) + "\n")
        out.flush()
        brief = ", ".join(f"{ch.key} {ch.before!r}->{ch.after!r}" for ch in changes[:6]) or "no change"
        what = ", ".join(f"{b['label']!r} {'ticked' if b['ticked'] else 'unticked'}" for b in changed_boxes)
        print(f"   {what:48s} {brief}", flush=True)
        last = dat
        after_download(cam, done)
        if not refused and label != "(all back)" and not extra:      # one-box visits only
            applied += 1
            every = {ch.key for ch in changes} if every is None else every & {ch.key for ch in changes}
        return refused, changes

    def all_back(changes):
        nonlocal put_back
        # DISP Set: unticking the display mode in use moves the current mode (0x04e5 monitor, 0x04e6
        # finder) and ticking it again does not move it back; the start file does
        rest = [ch for ch in changes if (applied < 2 or ch.key not in (every or set())) and
                not (name.startswith(OK_RIGHT) and ch.key in DISP_MODES)]
        if rest and name.startswith(OK_RIGHT) and not DISP_MODES and len(rest) == 1:
            only = rest[0]
            held_since_flips = (
                only.key.startswith("global:")
                and isinstance(only.after, int)
                and len(history) >= 2
                and all(h.get(only.key) == only.after for h in history[-2:])
            )
            if held_since_flips:
                DISP_MODES.add(only.key)
                print(f"   {name}: tolerating active DISP mode record {only.key} left changed (start file restores)",
                      flush=True)
                rest = []
        if rest:
            # a record the camera keeps once touched (Rating Set(Custom Key)'s second copies, 0 until a box is
            # ticked and 1 from then on): no failure, the session's upload puts it back
            why = (
                put_back_leftovers(rest, history)
                or mirrored_boxes(rest, history, flips, labels)
                or untick_merged(rest, history, flips, labels)
            )
            if why is None:
                raise Failed(f"{name}: every box back, {len(rest)} records still differ")
            say_put_back(name, why)
            put_back = why
        if changes:
            print(f"   written on every OK: {[ch.key for ch in changes]}", flush=True)

    got = read_boxes(cam, name, labels)
    radio, held, skip = got if len(got) == 3 else (*got, set())
    if radio or skip:
        to_row(cam, path, top, row_place)
    groups, g = [], []                          # runs of radio sub-options under one box
    for i in range(n):
        if i in radio:
            g.append(i)
        elif g:
            groups.append(g)
            g = []
    if g:
        groups.append(g)
    chosen = {i: next((j for j in grp if j in held), None) for grp in groups for i in grp}
    # a radio sub-option's partner: the one chosen before (for the one chosen, the first other)
    partner = {i: (chosen[i] if chosen[i] != i else next(j for grp in groups if i in grp for j in grp if j != i))
               for i in radio if chosen.get(i) is not None}
    alone = []                                  # boxes refused on their own
    for i in range(n + 1):
        if i < n and i in skip:
            print(f"   {labels[i]!r} is a sub-settings button; skipping", flush=True)
            continue
        if i < n and i in radio and i in held:  # the chosen sub-option: its partners' visits prove it
            print(f"   {labels[i]!r} is the chosen sub-option; its partners prove it", flush=True)
            continue
        boxes = flipped + ([i] if i < n else [])
        refused, changes = visit(boxes, i, labels[i] if i < n else "(all back)", bool(radio or skip) is False and i == 0, {})
        if refused and i < n:
            alone.append(i)
        back = chosen.get(i) if i in radio else i       # a radio is put back by choosing the one chosen before
        flipped = [] if refused or i >= n or back is None else [back]
        if i == n:
            all_back(changes)
    if len(skip) < n:
        for i in alone:                             # with the box below it changed too (proved on its own)
            j = (i + 1) % n
            while j in skip:
                j = (j + 1) % n
            refused, _ = visit([i, j], i, labels[i], False, {"together_with": labels[j]})
            if refused:
                print(f"   {labels[i]!r} refused together with {labels[j]!r} too", flush=True)
                continue
            _, changes = visit([i, j], n, "(all back)", False, {})
            all_back(changes)
    finish_attempt(run, attempt, name, put_back)
    if (put_back or {}).get("merged"):
        raise RestoreAfter(f"{name}: unticking a box merged camera settings; the session's upload puts the start file back")
    to_row(cam, path, top, row_place)
    return last

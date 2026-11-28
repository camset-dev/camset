# SPDX-License-Identifier: MIT
"""Safely prove parameter-form rows (such as Playback > Edit > Copy) without pressing OK/action buttons."""
from __future__ import annotations

import argparse
import json
import re
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.path.insert(1, str(Path(__file__).resolve().parent))

from camkit import camset, live, ocr, safety, screen  # noqa: E402
from camkit.frames import eyes_from_config  # noqa: E402
from camkit.runs import MAIN_RUN, Run, mark_proof_run  # noqa: E402
import filter_run  # noqa: E402
from mode_switch import find, open_menu  # noqa: E402
from prove_run import Failed, after_download, bar_text, move_to, to_shooting, vlm_option  # noqa: E402
from proving.greyed import choice_refused  # noqa: E402
from proving.screens import frame_lines, later, settled  # noqa: E402
from runner import (LATEST_SCAN, add_in_argument, changes_of, in_mode,  # noqa: E402
                    load_scan, proofs_file, prover_session, scan_arg)

RUN = "kit2_copy_send"
_ACTION_BUTTON_RE = re.compile(r"\b(?:ok|cancel|send|execute|start|pair|reset)\b", re.I)
_SAFE_SEND_PREF_RE = re.compile(
    r"size\s*of\s*sending|send\s*target|sending\s*target|movie\s*with\s*shot\s*mark", re.I
)


def is_safe_send_pref(label: str) -> bool:
    """Return True only for known pure preference sub-rows inside Select on Cam & Send (never 'Send')."""
    txt = str(label or "").strip()
    if not txt or safety.never_open(txt):
        return False
    return bool(_SAFE_SEND_PREF_RE.search(safety.plain(txt)))


def button_or_action_focused(frame) -> bool:
    """Return True if an OK/Cancel/action button or the lower button band is focused (never press Enter there)."""
    sc = screen.read(frame)
    if sc.kind == "form" and sc.focus == "button":
        return True
    arr = frame.image
    orange = screen._orange(arr)
    # Bottom-right button band (y 280..424, x 370..625): filled button is >12,000 px orange; parameter rows are <300 px.
    if int(orange[280:424, 370:625].sum()) > 1500:
        return True
    if frame.path is not None and Path(frame.path).exists():
        lit = live.lit_text(arr, frame.path) or ""
        if _ACTION_BUTTON_RE.search(lit):
            return True
    return False


def _form_row_label(cam) -> str:
    s = cam.read()
    if s.kind != "form" or s.focus != "rows" or not s.bar:
        return ""
    y0, y1 = s.bar
    return ocr.text_in(frame_lines(cam), (16, max(54, y0 - 2), 375, min(424, y1 + 2))).strip()


def _leave_button_focus(cam, name: str) -> None:
    for _ in range(4):
        s = cam.read()
        if s.kind == "form" and s.focus == "rows" and not button_or_action_focused(cam.frame):
            return
        if s.kind != "form":
            raise Failed(f"{name}: expected form screen, got {s.kind} ({cam.frame.path.name})")
        cam.press("up")
    raise Failed(f"{name}: could not move focus off buttons onto form rows ({cam.frame.path.name})")


def _form_to_bottom_row(cam, name: str) -> None:
    """Place focus on the bottom parameter row (Press Up from OK, or Down onto button then Up)."""
    s = cam.read()
    if s.kind != "form":
        raise Failed(f"{name}: expected form screen, got {s.kind} ({cam.frame.path.name})")
    if s.focus != "button" and not button_or_action_focused(cam.frame):
        for _ in range(12):
            prev = cam.read()
            cam.press("down")
            cur = cam.read()
            if cur.kind != "form":
                raise Failed(f"{name}: left form moving down ({cur.kind}, {cam.frame.path.name})")
            if cur.focus == "button" or button_or_action_focused(cam.frame) or screen.same_state(prev, cur):
                break
    _leave_button_focus(cam, name)


def discover_form_rows(cam, name: str) -> list[str]:
    """Walk parameter rows of an open `"form"` bottom-up from above OK, stopping at top or wrap."""
    _form_to_bottom_row(cam, name)
    labels = [_form_row_label(cam)]
    for _ in range(12):
        prev = cam.read()
        cam.press("up")
        cur = cam.read()
        if cur.kind != "form":
            raise Failed(f"{name}: left form during row scan ({cur.kind}, {cam.frame.path.name})")
        if cur.focus == "button" or button_or_action_focused(cam.frame):
            break
        if screen.same_state(prev, cur):
            break
        lbl = _form_row_label(cam)
        if lbl:
            labels.append(lbl)
    labels.reverse()
    return labels


def open_form(cam, cycle, model, menu_path: list[str], name: str) -> None:
    if cam.read().kind != "menu":
        open_menu(cam)
    find(cam, cycle, model, menu_path[-1])
    cam.press("right")
    s = cam.read()
    if s.kind != "form":
        raise Failed(f"{name}: Right on {menu_path[-1]!r} opened {s.kind} ({cam.frame.path.name}), not 'form'")


def _record_form_choice(cam, link, base, base_path: Path, menu_path: list[str], field_label: str,
                        root_name: str, item_name: str, out, say, *, idx: int, label: str, shown: str,
                        chosen: str, seen, attempt: str, tag: str, extra: dict | None = None) -> set:
    """Exit form -> menu -> shooting, download CAMSET.DAT, diff, write proof, and wait out download lock."""
    back = cam.frame.path.name
    live.press(cam, "menu")
    if cam.read().kind != "menu":
        raise Failed(f"{item_name}: MENU off form left {cam.read().kind} ({cam.frame.path.name})")
    live.press(cam, "menu")
    to_shooting(link, cam.hdmi, f"shooting screen before {tag} download")
    dat = filter_run.download(link, tag, say)
    done = time.monotonic()
    ch = camset.diff(base, camset.read(dat))
    out.write(json.dumps({
        "path": [*menu_path, field_label],
        "kind": "list",
        "index": idx,
        "label": label,
        "shown": shown,
        "chosen_frame": chosen,
        "vlm": settled(seen),
        "row_frame": back,
        "dat": dat.name,
        "base": base_path.name,
        "applied": bool(ch),
        "attempt": attempt,
        "part_of": root_name,
        **(extra or {}),
        "changes": changes_of(ch),
    }) + "\n")
    out.flush()
    brief = ", ".join(f"{c.key} {c.before!r}->{c.after!r}" for c in ch[:6]) or "no change"
    say(f"   {label!r:24s} {brief}")
    after_download(cam, done)
    return {c.key for c in ch}


def _row_key(label: str) -> str:
    return re.sub(r"[^a-z0-9]", "", safety.plain(label))


def _go_to_form_row(cam, idx: int, total_rows: int, expected: str, name: str) -> None:
    _form_to_bottom_row(cam, name)
    for _ in range(total_rows - 1 - idx):
        cam.press("up")
        s = cam.read()
        if s.kind != "form" or s.focus != "rows" or button_or_action_focused(cam.frame):
            raise Failed(f"{name}: hit {s.kind}/{s.focus} before row {idx} ({expected!r})")
    got = _form_row_label(cam)
    kgot, kexp = _row_key(got), _row_key(expected)
    if kgot and kgot != kexp and kexp not in kgot and kgot not in kexp:
        raise Failed(f"{name}: row {idx} reads {got!r}, expected {expected!r} ({cam.frame.path.name})")


def _open_field_chooser(cam, field_label: str, name: str) -> None:
    s = cam.read()
    if s.kind != "form" or s.focus != "rows" or button_or_action_focused(cam.frame):
        raise Failed(f"{name}: refusing Enter while focus is {s.kind}/{s.focus} ({cam.frame.path.name})")
    rows_text = ocr.text_in(frame_lines(cam), (0, 0, 640, 280)).strip()
    if not rows_text or safety.question_mark(rows_text) or safety.confirmation_refused(rows_text):
        raise Failed(f"{name}: form text unsafe for Enter ({rows_text[:80]!r})")
    live.press(cam, "enter", answer=f"{name} > {field_label}")


def _grid_move_to(cam, name: str, b: int) -> None:
    """Move cursor in a checklist grid onto box `b` using closed-loop screen row reads."""
    for _ in range(12):
        s = cam.read()
        if s.kind != "checklist":
            break
        if s.focus == "button":
            cam.press("up")
            continue
        if s.focus == "rows" and s.row == b:
            return
        if s.focus == "rows" and s.row is not None:
            cam.press("down" if s.row < b else "up")
            continue
        break
    s = cam.read()
    raise Failed(f"{name}: cursor did not reach box {b} ({s.kind}/{s.focus}, row {s.row}, {cam.frame.path.name})")


def _grid_tick(cam, name: str, b: int) -> bool:
    """Toggle box `b` of a rating checklist grid using closed-loop movement and return new ticked state."""
    _grid_move_to(cam, name, b)
    from proving import greyed
    why = greyed.choice_refused(cam, name, f"box {b}")
    if why:
        raise Failed(why)
    judged, chosen = greyed.reading_of(cam), cam.frame.path.name
    before = filter_run.check_state(cam)
    cam.press("enter")
    if judged and not before and cam.read().kind == "notice":
        from proving.commit import REFUSED_WORDS
        said = live.text_of(cam)
        if REFUSED_WORDS.search(said):
            greyed.mark_misjudged(name, judged, None, chosen, {"frame": cam.frame.path.name})
    after = filter_run.check_state(cam)
    if before is None or after is None or after == before:
        raise Failed(f"{name}: Enter did not flip box {b} ({before} -> {after}, {cam.frame.path.name})")
    return bool(after)


def _prove_star_grid_box(cam, item_name: str, b: int, expected_after: bool | None) -> bool:
    """Toggle box `b` of a 6-box rating checklist, un-toggling `b - 1` first; return `expected_after` (`True`=tick)."""
    if b == 0:
        _grid_move_to(cam, item_name, 0)
        before = filter_run.check_state(cam)
        if before is None:
            raise Failed(f"{item_name}: could not read initial checkbox state ({cam.frame.path.name})")
        expected_after = not before
    else:
        if expected_after is None:
            raise Failed(f"{item_name}: internal error, missing expected_after for box {b}")
        if _grid_tick(cam, item_name, b - 1) == expected_after:
            raise Failed(f"{item_name}: box {b - 1} did not toggle back from {expected_after}")
    if _grid_tick(cam, item_name, b) != expected_after:
        want = "ticked" if expected_after else "unticked"
        raise Failed(f"{item_name}: box {b} was not {want}")
    return expected_after


def _prove_list_field(cam, link, run, reopen_fn, *, menu_path: list[str], field_label: str,
                      root_name: str, base, base_path: Path, out, say, row_idx: int,
                      return_kind: str, tag_prefix: str, skip_grey: bool = False) -> tuple[int, set[str]]:
    """Shared list-option prover for both `'form'` fields and safe `'submenu'` preference rows."""
    item_name = f"{root_name} > {field_label}"
    labels = filter_run.list_labels(cam)
    say(f"{item_name}: {len(labels)} options {labels}")
    attempt = f"{run.dir.name}-{time.time_ns():x}"
    cur, n, written, count = len(labels) - 1, len(labels), set(), 0
    for j in range(n):
        if j:
            reopen_fn()
            if cam.read().kind != "list":
                raise Failed(f"{item_name}: expected list for option {j}, got {cam.read().kind}")
            for _ in range(n + 2):
                if cam.read().at_start:
                    break
                cam.press("up")
            cur = 0
        move_to(cam, cur, j, n)
        shown, chosen, seen = bar_text(cam), cam.frame.path.name, later(vlm_option, cam)
        why = choice_refused(cam, item_name, shown)
        if why:
            if not skip_grey:
                raise Failed(why)
            say(f"   {labels[j]!r:24s} skipped grey: {why}")
            while cam.read().kind != "menu":
                cam.press("menu")
            continue
        cam.press("enter")
        if cam.read().kind != return_kind:
            raise Failed(f"{item_name}: Enter on {labels[j]!r} left {cam.read().kind} ({cam.frame.path.name})")
        written |= _record_form_choice(
            cam, link, base, base_path, menu_path, field_label, root_name, item_name, out, say,
            idx=j, label=labels[j], shown=shown, chosen=chosen, seen=seen, attempt=attempt,
            tag=f"{tag_prefix}-{row_idx}-{j}",
        )
        count += 1
    filter_run.finish_attempt(run, attempt, item_name, {"kept": [], "not_offered": sorted(written)})
    return count, written


def prove_form(cam, link, run, cycle, model, menu_path: list[str], base_path: Path, out, say,
               only_fields: list[str] | None = None) -> int:
    """Discover parameter rows on a `'form'` screen and prove every list/star-grid field safely."""
    root_name = " > ".join(menu_path)
    base = camset.read(base_path)
    open_form(cam, cycle, model, menu_path, root_name)
    fields = discover_form_rows(cam, root_name)
    say(f"{root_name}: discovered {len(fields)} form rows: {fields}")
    cam.press("menu")
    if cam.read().kind != "menu":
        raise Failed(f"{root_name}: MENU off form left {cam.read().kind} ({cam.frame.path.name})")

    want_fields = [safety.plain(x) for x in only_fields] if only_fields else []
    total = 0
    for row_idx, field_label in enumerate(fields):
        if want_fields and not any(w in safety.plain(field_label) for w in want_fields):
            continue
        item_name = f"{root_name} > {field_label}"

        def reopen_field(idx=row_idx, lbl=field_label):
            open_form(cam, cycle, model, menu_path, root_name)
            _go_to_form_row(cam, idx, len(fields), lbl, root_name)
            _open_field_chooser(cam, lbl, root_name)

        reopen_field()
        s = cam.read()
        if s.kind == "checklist" and "rating" in field_label.lower():
            n_stars = len(filter_run.STARS)
            say(f"{item_name}: star checklist ({n_stars} boxes)")
            attempt = f"{run.dir.name}-{time.time_ns():x}"
            written = set()
            expected_after: bool | None = None
            for b in range(n_stars):
                if b:
                    reopen_field()
                    if cam.read().kind != "checklist" or cam.read().focus != "rows":
                        raise Failed(f"{item_name}: expected rating grid for box {b}")
                expected_after = _prove_star_grid_box(cam, item_name, b, expected_after)
                shown, chosen, seen = filter_run.STARS[b], cam.frame.path.name, later(vlm_option, cam)
                filter_run.grid_enter(cam, item_name)
                if cam.read().kind != "form":
                    raise Failed(f"{item_name}: grid Enter left {cam.read().kind} ({cam.frame.path.name}), not 'form'")
                written |= _record_form_choice(
                    cam, link, base, base_path, menu_path, field_label, root_name, item_name, out, say,
                    idx=b, label=shown, shown=shown, chosen=chosen, seen=seen, attempt=attempt,
                    tag=f"copy-{row_idx}-{b}", extra={"grid_box": b, "ticked": expected_after},
                )
                total += 1
            filter_run.finish_attempt(run, attempt, item_name, {"kept": [], "not_offered": sorted(written)})
            continue

        if s.kind != "list":
            txt = live.text_of(cam)
            say(f"{item_name}: Enter opened {s.kind} ({cam.frame.path.name}), not list: {txt[:90]!r}; leaving")
            run.log("form_field_other", field=field_label, kind=s.kind, frame=cam.frame.path.name, text=txt[:200])
            while cam.read().kind != "menu":
                cam.press("menu")
            continue

        cnt, written = _prove_list_field(
            cam, link, run, reopen_field, menu_path=menu_path, field_label=field_label,
            root_name=root_name, base=base, base_path=base_path, out=out, say=say,
            row_idx=row_idx, return_kind="form", tag_prefix="copy",
        )
        total += cnt
        if not written and row_idx == 0:
            say(f"{root_name}: 0 CAMSET diffs on {field_label!r} after MENU exit (form may require OK); stopping form walk")
            break
    return total


def _submenu_row_label(cam) -> str:
    s = cam.read()
    if s.kind != "submenu" or not s.bar:
        return ""
    y0, y1 = s.bar
    return ocr.text_in(frame_lines(cam), (55, max(42, y0 - 2), 425, min(424, y1 + 2))).strip()


def _open_submenu(cam, cycle, model, menu_path: list[str], name: str) -> None:
    if cam.read().kind != "menu":
        open_menu(cam)
    find(cam, cycle, model, menu_path[-1])
    cam.press("right")
    s = cam.read()
    if s.kind != "submenu":
        raise Failed(f"{name}: Right on {menu_path[-1]!r} opened {s.kind} ({cam.frame.path.name}), not 'submenu'")


def _discover_submenu_rows(cam, name: str) -> list[tuple[int, str]]:
    rows: list[tuple[int, str]] = []
    seen_rows: set[int] = set()
    for _ in range(12):
        s = cam.read()
        if s.kind != "submenu" or s.row is None:
            raise Failed(f"{name}: left submenu during row discovery ({s.kind}, {cam.frame.path.name})")
        if s.row in seen_rows:
            break
        seen_rows.add(s.row)
        rows.append((s.row, _submenu_row_label(cam)))
        prev = s
        cam.press("down")
        if screen.same_state(prev, cam.read()) or cam.read().row in seen_rows:
            break
    return rows


def _go_to_submenu_row(cam, idx: int, expected: str, name: str) -> None:
    for _ in range(12):
        s = cam.read()
        if s.kind != "submenu" or s.row is None:
            raise Failed(f"{name}: left submenu stepping to row {idx} ({s.kind}, {cam.frame.path.name})")
        if s.row == idx:
            break
        cam.press("down" if s.row < idx else "up")
    else:
        raise Failed(f"{name}: did not reach submenu row {idx} ({expected!r})")
    got = _submenu_row_label(cam)
    kgot, kexp = _row_key(got), _row_key(expected)
    if kgot and kgot != kexp and kexp not in kgot and kgot not in kexp:
        raise Failed(f"{name}: submenu row {idx} reads {got!r}, expected {expected!r} ({cam.frame.path.name})")
    if not is_safe_send_pref(got):
        raise Failed(f"{name}: refusing non-preference submenu row {got!r} ({cam.frame.path.name})")


def prove_send_prefs(cam, link, run, cycle, model, menu_path: list[str], base_path: Path, out, say,
                     only_fields: list[str] | None = None) -> int:
    """Safely prove pure preference list rows inside Select on Cam & Send (never Send/Connect/Pairing)."""
    root_name = " > ".join(menu_path)
    base = camset.read(base_path)
    _open_submenu(cam, cycle, model, menu_path, root_name)
    rows = _discover_submenu_rows(cam, root_name)
    say(f"{root_name}: discovered {len(rows)} submenu rows: {rows}")
    cam.press("menu")
    if cam.read().kind != "menu":
        raise Failed(f"{root_name}: MENU off submenu left {cam.read().kind} ({cam.frame.path.name})")

    want_fields = [safety.plain(x) for x in only_fields] if only_fields else []
    total = 0
    for row_idx, field_label in rows:
        if not is_safe_send_pref(field_label):
            say(f"{root_name} > {field_label!r}: skipped non-preference / action row")
            continue
        if want_fields and not any(w in safety.plain(field_label) for w in want_fields):
            continue
        item_name = f"{root_name} > {field_label}"

        def reopen_pref(idx=row_idx, lbl=field_label):
            _open_submenu(cam, cycle, model, menu_path, root_name)
            _go_to_submenu_row(cam, idx, lbl, root_name)
            cam.press("right")

        reopen_pref()
        s = cam.read()
        if s.kind != "list":
            txt = live.text_of(cam)
            say(f"{item_name}: Right opened {s.kind} ({cam.frame.path.name}), not list: {txt[:90]!r}; leaving")
            run.log("submenu_field_other", field=field_label, kind=s.kind, frame=cam.frame.path.name, text=txt[:200])
            while cam.read().kind != "menu":
                cam.press("menu")
            continue

        cnt, _ = _prove_list_field(
            cam, link, run, reopen_pref, menu_path=menu_path, field_label=field_label,
            root_name=root_name, base=base, base_path=base_path, out=out, say=say,
            row_idx=row_idx, return_kind="submenu", tag_prefix="sendpref", skip_grey=True,
        )
        total += cnt
    return total


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="Safely prove Sony parameter form and safe send-preference settings.")
    ap.add_argument("--scan", default=LATEST_SCAN, type=scan_arg, help="page scan in Stills mode")
    add_in_argument(ap)
    ap.add_argument("--run", default=RUN)
    ap.add_argument("--target", choices=("copy", "send-prefs"), default="copy")
    ap.add_argument("--fields", nargs="*", default=None, help="optional subset of form/submenu field labels to prove")
    a = ap.parse_args(argv)
    run = Run(a.run)
    if mark_proof_run(run.dir, f"kit/provers/copy_send_run.py --run {run.dir.name} --target {a.target}"):
        print(f"{run.dir.name} marked as a proof run alongside {MAIN_RUN}", flush=True)
    say = lambda m: print(m, flush=True)
    cycle, model = load_scan(in_mode(a.scan, a.in_mode))
    hdmi = eyes_from_config(run)
    menu_path = ["Copy"] if a.target == "copy" else ["Select on Cam & Send"]
    runner = prove_form if a.target == "copy" else prove_send_prefs
    with proofs_file(run, None) as out, prover_session(run, hdmi) as s:
        count = runner(s.cam, s.link, run, cycle, model, menu_path, s.start, out, say, only_fields=a.fields)
        say(f"finished: {count} proofs written to {run.dir / 'proofs.jsonl'}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

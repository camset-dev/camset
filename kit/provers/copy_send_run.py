# SPDX-License-Identifier: MIT
"""Safely prove parameter-form rows (such as Playback > Edit > Copy) without pressing OK/action buttons."""
from __future__ import annotations

import argparse
import contextlib
import json
import re
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.path.insert(1, str(Path(__file__).resolve().parent))

from camkit import camset, live, ocr, safety, screen, session  # noqa: E402
from camkit.frames import eyes_from_config  # noqa: E402
from camkit.runs import MAIN_RUN, Run, mark_proof_run  # noqa: E402
import filter_run  # noqa: E402
import mode_switch  # noqa: E402
from mode_switch import find, open_menu  # noqa: E402
from prove_run import Failed, after_download, bar_text, option_key, to_shooting, vlm_option  # noqa: E402
from proving import prereq  # noqa: E402
from proving.base import wait_lock  # noqa: E402
from proving.greyed import choice_refused  # noqa: E402
from proving.nav import leave_playback  # noqa: E402
from proving.screens import frame_lines, later, settled  # noqa: E402
from runner import (LATEST_SCAN, add_in_argument, changes_of, in_mode,  # noqa: E402
                    load_scan, proofs_file, prover_session, scan_arg)

RUN = "kit2_copy_send"
_ACTION_BUTTON_RE = re.compile(r"\b(?:ok|cancel|send|execute|start|pair|reset)\b", re.I)
_SAFE_SEND_PREF_RE = re.compile(
    r"size\s*of\s*sending|send\s*target|sending\s*target|movie\s*with\s*shot\s*mark", re.I
)
_REFUSED_FILTER_BUTTON_RE = re.compile(r"cancel|reset|delete|format", re.I)


def is_safe_send_pref(label: str) -> bool:
    """Return True only for known pure preference sub-rows inside Select on Cam & Send (never 'Send')."""
    txt = str(label or "").strip()
    if not txt or safety.never_open(txt):
        return False
    return bool(_SAFE_SEND_PREF_RE.search(safety.plain(txt)))


def is_safe_execute_filter_button(label: str) -> bool:
    """Return True only when the focused button clearly reads Execute Filter (never Cancel/Reset)."""
    txt = safety.plain(label or "")
    if not txt or _REFUSED_FILTER_BUTTON_RE.search(txt):
        return False
    return "execut" in txt and bool(re.search(r"fi[l1i]t", txt))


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


def _normalize_form_label(label: str) -> str:
    """Normalize trailing OCR icon spacing such as 'Target Movie ( S' or 'Target Movie (S' -> 'Target Movie (S)'."""
    return re.sub(r"\(\s*S\)?$", "(S)", (label or "").strip())


def _form_row_label(cam) -> str:
    s = cam.read()
    if s.kind != "form" or s.focus != "rows" or not s.bar:
        return ""
    y0, y1 = s.bar
    return _normalize_form_label(ocr.text_in(frame_lines(cam), (16, max(54, y0 - 2), 375, min(424, y1 + 2))))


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
                        chosen: str, seen, attempt: str, tag: str, kind: str = "list",
                        context: str | None = None,
                        extra: dict | None = None) -> tuple[Path, object, set[str]]:
    """Exit form -> menu -> shooting, download CAMSET.DAT, diff, write proof, and wait out download lock."""
    back = cam.frame.path.name
    live.press(cam, "menu")
    if cam.read().kind != "menu":
        raise Failed(f"{item_name}: MENU off form left {cam.read().kind} ({cam.frame.path.name})")
    live.press(cam, "menu")
    to_shooting(link, cam.hdmi, f"shooting screen before {tag} download")
    dat = filter_run.download(link, tag, say)
    done = time.monotonic()
    dat_cs = camset.read(dat)
    ch = camset.diff(base, dat_cs)
    entry = {
        "path": [*menu_path, field_label],
        "kind": kind,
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
    }
    if context:
        entry["context"] = context
    out.write(json.dumps(entry) + "\n")
    out.flush()
    brief = ", ".join(f"{c.key} {c.before!r}->{c.after!r}" for c in ch[:6]) or "no change"
    say(f"   {label!r:24s} {brief}")
    after_download(cam, done)
    return dat, dat_cs, {c.key for c in ch}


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


def _list_to_index(cam, j: int, n: int, item_name: str) -> None:
    """Move cursor explicitly from top of option list (`at_start`) down `j` steps without assuming wraparound."""
    for _ in range(n + 2):
        if cam.read().kind != "list":
            raise Failed(f"{item_name}: expected list before reset, got {cam.read().kind} ({cam.frame.path.name})")
        if cam.read().at_start:
            break
        cam.press("up")
    else:
        raise Failed(f"{item_name}: could not reach top of option list ({cam.frame.path.name})")
    for _ in range(j):
        cam.press("down")
        if cam.read().kind != "list":
            raise Failed(f"{item_name}: Down in list left it ({cam.read().kind}, {cam.frame.path.name})")


def _prove_list_field(cam, link, run, reopen_fn, *, menu_path: list[str], field_label: str,
                      root_name: str, base, base_path: Path, out, say, row_idx: int,
                      return_kind: str, tag_prefix: str, skip_grey: bool = False,
                      context: str | None = None) -> tuple[int, set[str], object, Path]:
    """Shared list-option prover for both `'form'` fields and safe `'submenu'` preference rows."""
    item_name = f"{root_name} > {field_label}"
    labels = filter_run.list_labels(cam)
    say(f"{item_name}: {len(labels)} options {labels}")
    attempt = f"{run.dir.name}-{time.time_ns():x}"
    n, written, count = len(labels), set(), 0
    cur_base, cur_base_path = base, base_path
    unchanged: list[int] = []

    def _try_idx(j: int, *, reopen: bool, tag_suffix: str) -> set[str] | None:
        nonlocal cur_base, cur_base_path, count
        if reopen:
            reopen_fn()
            if cam.read().kind != "list":
                raise Failed(f"{item_name}: expected list for option {j}, got {cam.read().kind}")
        _list_to_index(cam, j, n, item_name)
        shown, chosen, seen = bar_text(cam), cam.frame.path.name, later(vlm_option, cam)
        why = choice_refused(cam, item_name, shown)
        if why:
            if not skip_grey:
                raise Failed(why)
            say(f"   {labels[j]!r:24s} skipped grey: {why}")
            while cam.read().kind != "menu":
                cam.press("menu")
            return None
        cam.press("enter")
        if cam.read().kind != return_kind:
            raise Failed(f"{item_name}: Enter on {labels[j]!r} left {cam.read().kind} ({cam.frame.path.name})")
        dat, dat_cs, ch_keys = _record_form_choice(
            cam, link, cur_base, cur_base_path, menu_path, field_label, root_name, item_name, out, say,
            idx=j, label=labels[j], shown=shown, chosen=chosen, seen=seen, attempt=attempt,
            tag=f"{tag_prefix}-{row_idx}-{j}{tag_suffix}", context=context,
        )
        if ch_keys:
            cur_base, cur_base_path = dat_cs, dat
        count += 1
        return ch_keys

    for j in range(n):
        ch_keys = _try_idx(j, reopen=bool(j), tag_suffix="")
        if ch_keys is None:
            continue
        if ch_keys:
            written |= ch_keys
        else:
            unchanged.append(j)
    if unchanged and written:
        for j in unchanged:
            ch_keys = _try_idx(j, reopen=True, tag_suffix="-revisit")
            if ch_keys:
                written |= ch_keys
    filter_run.finish_attempt(run, attempt, item_name, {"kept": [], "not_offered": sorted(written)})
    return count, written, cur_base, cur_base_path


def prove_form(cam, link, run, cycle, model, menu_path: list[str], base_path: Path, out, say,
               only_fields: list[str] | None = None, context: str | None = None) -> int:
    """Discover parameter rows on a `'form'` screen and prove every list/star-grid field safely."""
    root_name = " > ".join(menu_path)
    cur_base_path = base_path
    cur_base = camset.read(cur_base_path)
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
            for b in range(n_stars):
                first_ticked: bool | None = None
                for pass_idx, pass_tag in enumerate(("a", "b")):
                    if b or pass_idx:
                        reopen_field()
                        if cam.read().kind != "checklist" or cam.read().focus != "rows":
                            raise Failed(f"{item_name}: expected rating grid for box {b}")
                    ticked = _grid_tick(cam, item_name, b)
                    if pass_idx == 0:
                        first_ticked = ticked
                    elif ticked == first_ticked:
                        raise Failed(f"{item_name}: box {b} did not toggle back from {first_ticked}")
                    shown, chosen, seen = filter_run.STARS[b], cam.frame.path.name, later(vlm_option, cam)
                    filter_run.grid_enter(cam, item_name)
                    if cam.read().kind != "form":
                        raise Failed(f"{item_name}: grid Enter left {cam.read().kind} ({cam.frame.path.name}), not 'form'")
                    dat, dat_cs, ch_keys = _record_form_choice(
                        cam, link, cur_base, cur_base_path, menu_path, field_label, root_name, item_name, out, say,
                        idx=b, label=shown, shown=shown, chosen=chosen, seen=seen, attempt=attempt,
                        tag=f"copy-{row_idx}-{b}-{pass_tag}", kind="checklist", context=context,
                        extra={"boxes": [{"box": b, "label": shown, "ticked": ticked}],
                               "grid_box": b, "ticked": ticked},
                    )
                    if ch_keys:
                        cur_base, cur_base_path = dat_cs, dat
                        written |= ch_keys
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

        cnt, written, cur_base, cur_base_path = _prove_list_field(
            cam, link, run, reopen_field, menu_path=menu_path, field_label=field_label,
            root_name=root_name, base=cur_base, base_path=cur_base_path, out=out, say=say,
            row_idx=row_idx, return_kind="form", tag_prefix="copy", context=context,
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
                     only_fields: list[str] | None = None, context: str | None = None) -> int:
    """Safely prove pure preference list rows inside Select on Cam & Send (never Send/Connect/Pairing)."""
    root_name = " > ".join(menu_path)
    cur_base_path = base_path
    cur_base = camset.read(cur_base_path)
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

        cnt, _, cur_base, cur_base_path = _prove_list_field(
            cam, link, run, reopen_pref, menu_path=menu_path, field_label=field_label,
            root_name=root_name, base=cur_base, base_path=cur_base_path, out=out, say=say,
            row_idx=row_idx, return_kind="submenu", tag_prefix="sendpref", skip_grey=True,
            context=context,
        )
        total += cnt
    return total


def _open_buttons(cam, cycle, model, menu_path: list[str], name: str):
    if cam.read().kind != "menu":
        open_menu(cam)
    find(cam, cycle, model, menu_path[-1])
    cam.press("right")
    s = cam.read()
    if s.kind != "buttons" or (getattr(s, "count", 0) or 0) < 2:
        raise Failed(f"{name}: Right on {menu_path[-1]!r} opened {s.kind} "
                     f"(count={getattr(s, 'count', None)}, {cam.frame.path.name}), expected buttons")
    return s


def _discover_button_options(cam, count: int, name: str) -> list[tuple[int, str]]:
    limit = count + 2
    for _ in range(limit):
        prev = cam.read()
        if prev.kind != "buttons":
            raise Failed(f"{name}: left buttons moving to top ({prev.kind}, {cam.frame.path.name})")
        if prev.row == 0:
            break
        cam.press("up")
        cur = cam.read()
        if screen.same_state(prev, cur):
            break
    found: list[tuple[int, str]] = []
    seen_rows: set[int] = set()
    for _ in range(limit):
        s = cam.read()
        if s.kind != "buttons" or s.row is None:
            raise Failed(f"{name}: left buttons during option scan ({s.kind}, row={s.row}, {cam.frame.path.name})")
        if s.row in seen_rows:
            break
        seen_rows.add(s.row)
        found.append((s.row, mode_switch._button_text(cam)))
        prev = s
        cam.press("down")
        cur = cam.read()
        if cur.kind != "buttons" or screen.same_state(prev, cur) or cur.row in seen_rows:
            break
    cam.press("menu")
    if cam.read().kind != "menu":
        raise Failed(f"{name}: MENU off buttons left {cam.read().kind} ({cam.frame.path.name})")
    return found


def prove_buttons(cam, link, run, cycle, model, menu_path: list[str], base_path: Path, out, say,
                  only_fields: list[str] | None = None, context: str | None = None) -> int:
    """Safely prove an allowlisted multi-button row (such as Disp Set of Multi Media or Play Set of Multi. Media)."""
    root_name = " > ".join(menu_path)
    if option_key(menu_path[-1]) not in {option_key(r) for r in mode_switch.BUTTON_ROWS}:
        raise Failed(f"{root_name}: not an allowlisted --target buttons row")
    s = _open_buttons(cam, cycle, model, menu_path, root_name)
    discovered = _discover_button_options(cam, getattr(s, "count", 0) or 0, root_name)
    options = [(idx, lbl) for idx, lbl in discovered if lbl]
    if len(options) < 2:
        raise Failed(f"{root_name}: discovered fewer than 2 non-empty buttons in {discovered!r}")
    say(f"{root_name}: discovered {len(options)} button options {[lbl for _, lbl in options]}")

    cur_base_path = base_path
    cur_base = camset.read(cur_base_path)
    attempt = f"{run.dir.name}-{time.time_ns():x}"
    written: set[str] = set()
    unchanged: list[tuple[int, str]] = []
    total = 0

    def run_option(idx: int, label: str, tag: str) -> tuple[bool, bool]:
        nonlocal cur_base, cur_base_path, total
        _open_buttons(cam, cycle, model, menu_path, root_name)
        answer = mode_switch.choose_in_buttons(cam, menu_path, label)
        chosen, seen = cam.frame.path.name, later(vlm_option, cam)
        live.press(cam, "enter", answer=answer)
        back = cam.frame.path.name
        cur_kind = cam.read().kind
        if cur_kind == "unknown" and session.in_playback_now(link):
            time.sleep(0.8)
            cur_kind = cam.refresh("playback-settle").kind
            if cur_kind == "unknown" and session.in_playback_now(link):
                osd_fn = getattr(link, "osd", None)
                if callable(osd_fn):
                    with contextlib.suppress(Exception):
                        osd_fn(run.shot_path("playback-osd"))
                raise Failed(f"{root_name}: entered Playback but neither HDMI nor OSD classified as playback view "
                             f"({cam.frame.path.name})")
        if cur_kind == "notice":
            notice_txt = live.text_of(cam)
            live.leave_notice(cam)
            if cam.read().kind not in ("menu", "shooting", "tiles"):
                cam.press("menu")
            entry = {
                "path": list(menu_path),
                "kind": "list",
                "index": idx,
                "label": label,
                "shown": label,
                "chosen_frame": chosen,
                "vlm": settled(seen),
                "row_frame": back,
                "dat": cur_base_path.name,
                "base": cur_base_path.name,
                "applied": False,
                "notice": notice_txt,
                "attempt": attempt,
                "changes": [],
            }
            if context:
                entry["context"] = context
            out.write(json.dumps(entry) + "\n")
            out.flush()
            total += 1
            say(f"   {label!r:24s} refused: {notice_txt[:80]!r}")
            return False, True
        if cur_kind == "playback":
            leave_playback(link, cam.hdmi)
        to_shooting(link, cam.hdmi, f"shooting screen before {tag} download")
        dat = filter_run.download(link, tag, say)
        done = time.monotonic()
        dat_cs = camset.read(dat)
        ch = camset.diff(cur_base, dat_cs)
        entry = {
            "path": list(menu_path),
            "kind": "list",
            "index": idx,
            "label": label,
            "shown": label,
            "chosen_frame": chosen,
            "vlm": settled(seen),
            "row_frame": back,
            "dat": dat.name,
            "base": cur_base_path.name,
            "applied": bool(ch),
            "attempt": attempt,
            "changes": changes_of(ch),
        }
        if context:
            entry["context"] = context
        out.write(json.dumps(entry) + "\n")
        out.flush()
        brief = ", ".join(f"{c.key} {c.before!r}->{c.after!r}" for c in ch[:6]) or "no change"
        say(f"   {label!r:24s} {brief}")
        if ch:
            cur_base, cur_base_path = dat_cs, dat
            written.update(c.key for c in ch)
        total += 1
        after_download(cam, done)
        return bool(ch), False

    for idx, label in options:
        changed, refused = run_option(idx, label, f"btn-{idx}")
        if not changed and not refused:
            unchanged.append((idx, label))
    if unchanged and written:
        for idx, label in unchanged:
            run_option(idx, label, f"btn-{idx}-revisit")
    filter_run.finish_attempt(run, attempt, root_name, {"kept": [], "not_offered": sorted(written)})
    return total


def _apply_playback_filter(cam, link, hdmi, cycle, model, start: Path, say) -> Path:
    """Turn on a safe Playback Filter Condition ('Still Images/Movies') and execute the filter."""
    item_idx = filter_run.ITEMS.index("Still Images/Movies")
    item_name = f"{filter_run.ROW} > {filter_run.ITEMS[item_idx]}"
    open_menu(cam)
    filter_run.open_row(cam, cycle, model)
    filter_run.to_box(cam, item_idx)
    filter_run.open_chooser(cam)
    if cam.read().kind != "list":
        raise Failed(f"{item_name}: expected list chooser, got {cam.read().kind} ({cam.frame.path.name})")
    labels = filter_run.list_labels(cam)
    n = len(labels)
    for j, _lab in enumerate(labels):
        _list_to_index(cam, j, n, item_name)
        why = choice_refused(cam, item_name, bar_text(cam))
        if not why:
            cam.press("enter")
            break
    else:
        raise Failed(f"{item_name}: no non-grey option in {labels!r}")
    if cam.read().kind != "checklist":
        raise Failed(f"{item_name}: expected checklist after choice, got {cam.read().kind} ({cam.frame.path.name})")
    for _ in range(14):
        s = cam.read()
        if s.kind == "checklist" and s.focus == "button":
            break
        if s.kind != "checklist":
            raise Failed(f"{filter_run.ROW}: left checklist moving to buttons ({s.kind}, {cam.frame.path.name})")
        cam.press("down")
    else:
        raise Failed(f"{filter_run.ROW}: did not reach checklist buttons ({cam.frame.path.name})")
    btn = filter_run.focused_button(cam)
    if btn and _REFUSED_FILTER_BUTTON_RE.search(btn):
        cam.press("right")
        btn = filter_run.focused_button(cam)
    if not is_safe_execute_filter_button(btn):
        raise Failed(f"{filter_run.ROW}: refusing button {btn!r} ({cam.frame.path.name})")
    live.press(cam, "enter", answer="Execute Filter")
    if cam.read().kind == "notice":
        txt = live.text_of(cam)
        cam.press("menu")
        raise Failed(f"{filter_run.ROW}: Execute Filter notice {txt!r} ({cam.frame.path.name})")
    if cam.read().kind == "playback":
        leave_playback(link, hdmi)
    to_shooting(link, hdmi, "post-filter download")
    base = filter_run.download(link, "after-filter", say)
    done = time.monotonic()
    diffs = camset.diff(camset.read(start), camset.read(base))
    if not diffs:
        raise Failed(f"{filter_run.ROW}: Execute Filter left 0 diffs from start file")
    say(f"playback filter active ({filter_run.ITEMS[item_idx]}); {len(diffs)} records now differ from start file")
    wait_lock(done, hdmi, clock=time)
    return base


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="Safely prove Sony parameter form and safe send-preference settings.")
    ap.add_argument("--scan", default=LATEST_SCAN, type=scan_arg, help="page scan in Stills mode")
    add_in_argument(ap)
    prereq.add_set_argument(ap)
    ap.add_argument("--context", help="optional condition label recorded in proofs.jsonl")
    ap.add_argument("--with-filter", action="store_true",
                    help="activate a safe Playback Filter Condition before proving the form")
    ap.add_argument("--run", default=RUN)
    ap.add_argument("--target", choices=("copy", "send-prefs", "buttons"), default="copy")
    ap.add_argument("--row", default=None, help="menu row label for --target buttons")
    ap.add_argument("--fields", nargs="*", default=None, help="optional subset of form/submenu field labels to prove")
    a = ap.parse_args(argv)
    if a.target == "buttons":
        allowed_btn = {option_key(r) for r in mode_switch.BUTTON_ROWS}
        if not a.row or option_key(a.row) not in allowed_btn:
            ap.error(f"--target buttons requires --row in {{{', '.join(sorted(mode_switch.BUTTON_ROWS))}}}")
    sets = prereq.parse_sets(a.set)
    ctx_extra = a.context or ("Playback Filter Condition active" if a.with_filter else None)
    context = prereq.format_context(sets, given=ctx_extra)
    run = Run(a.run)
    by = f"kit/provers/copy_send_run.py --run {run.dir.name} --target {a.target}"
    if a.row:
        by += f" --row {a.row}"
    if mark_proof_run(run.dir, by):
        print(f"{run.dir.name} marked as a proof run alongside {MAIN_RUN}", flush=True)
    say = lambda m: print(m, flush=True)
    cycle, model = load_scan(in_mode(a.scan, a.in_mode))
    hdmi = eyes_from_config(run)
    if a.target == "buttons":
        menu_path, runner = [a.row], prove_buttons
    elif a.target == "copy":
        menu_path, runner = ["Copy"], prove_form
    else:
        menu_path, runner = ["Select on Cam & Send"], prove_send_prefs
    with proofs_file(run, None) as out, prover_session(run, hdmi) as s:
        base_path = prereq.apply_sets(s.cam, s.link, hdmi, cycle, model, s.start, sets, mode=a.in_mode) if sets else s.start
        if a.with_filter:
            base_path = _apply_playback_filter(s.cam, s.link, hdmi, cycle, model, base_path, say)
        count = runner(s.cam, s.link, run, cycle, model, menu_path, base_path, out, say,
                       only_fields=a.fields, context=context)
        say(f"finished: {count} proofs written to {run.dir / 'proofs.jsonl'}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

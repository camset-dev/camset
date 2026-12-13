"""Probe DISP (Screen Display) checklists (Monitor, Finder, Movie DISP, and Custom sub-buttons).

Supports:
- Toggling radio sub-options cleanly with parent checkbox attribution (`build_radio_parents`, `checklists.radio_parent_label`).
- Sole-ticked mode sweeps (`plan_sole_modes`) placing originally-unticked items before ticked ones and `"Display All Info."` last.
- Safe Decision-24 first-open inspection & probing of wrench sub-settings (`--custom-sub`, e.g. `Finder > Custom 1..3`).
"""
import argparse
import difflib
import json
import re
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.path.insert(1, str(Path(__file__).resolve().parent))

from camkit import camset, coverage, first_open, runs, safety  # noqa: E402
from camkit.frames import eyes_from_config  # noqa: E402
from camkit.link import LinkError  # noqa: E402
from camkit.live import lit_text, menu_from_shooting, text_of  # noqa: E402
from camkit.runs import Run, mark_proof_run  # noqa: E402
from crawl_run import find_position, go_to  # noqa: E402
from mode_switch import find, open_menu  # noqa: E402
from proving import nav  # noqa: E402
from proving.checklists import (check_box_label, check_state, focused_button, is_box,  # noqa: E402
                                on_radio, on_sub_button, radio_parent_label)
from proving.screens import option_key  # noqa: E402
from runner import (LATEST_SCAN, add_in_argument, add_scan_argument,  # noqa: E402
                    cards_statement_refused, changes_of, load_scan, prover_session, scan_arg, scan_position)

DISP_ROW_LABELS = ("DISP (Screen Display)", "DISP (Screen Disp) Set")
PROG = "kit/provers/disp_run.py"
SAFE_TEXT_RE = re.compile(r"\b(?:enter text|input character|keyboard|delete all|format|initialize|reset)\b", re.I)


def find_disp_slots(model: list | dict) -> list[dict]:
    """Return ordered DISP row occurrences found in a page-model dict (`{page_key: page}`) or page list."""
    pages = list(model.values()) if isinstance(model, dict) else list(model or ())
    wanted = {option_key(lbl) for lbl in DISP_ROW_LABELS}
    out = []
    for page in pages:
        if not isinstance(page, dict):
            continue
        rows = sorted(page.get("rows") or [], key=lambda r: r.get("slot", 0))
        page_occ = 0
        for row in rows:
            lbl = row.get("label") or ""
            if option_key(lbl) in wanted:
                out.append({
                    "slot": len(out),
                    "label": lbl,
                    "page_key": page.get("key"),
                    "page": page.get("page"),
                    "breadcrumb": page.get("breadcrumb") or [],
                    "row_slot": row.get("slot"),
                    "down_on_page": page_occ,
                })
                page_occ += 1
    return out


def normalize_disp_label(text: str) -> str:
    """Clean OCR whitespace, leading checkbox/bullet/slash glyphs, and stray spaces before punctuation."""
    s = str(text or "").strip()
    s = re.sub(r"^(?:[\[\]\(\)☐☑✓✔□■•·*\-_]+|/)\s*", "", s)
    s = re.sub(r"^[oO]\s+(?=Exposure\b)", "", s)
    s = re.sub(r"\s+", " ", s).strip()
    s = re.sub(r"\s+([:.,])", r"\1", s)
    return s


def build_radio_parents(items: list[dict]) -> dict[int, str]:
    """Map each radio sub-option's item index to the label of its enclosing parent checkbox.

    Non-radio items (such as `"Display All Info."` checkboxes and `"sub_button"` entries) have no
    parent radio entry and are omitted (`parents.get(idx) is None`).
    """
    if not items:
        return {}
    labels = [
        normalize_disp_label(it.get("label") or "") if it.get("kind") != "sub_button" else ""
        for it in items
    ]
    radio_positions = {pos for pos, it in enumerate(items) if it.get("kind") == "radio"}
    out: dict[int, str] = {}
    for pos, it in enumerate(items):
        if pos not in radio_positions:
            continue
        parent = radio_parent_label(labels, pos, radio_positions)
        if parent:
            out[it.get("index", pos)] = parent
    return out


def plan_sole_modes(checkbox_indices, labels=None, initial_ticked=None) -> list[int]:
    """Order checkbox indices for sole-ticked mode proving:
    1) originally-unticked items first (when `initial_ticked` is provided), then originally-ticked;
    2) `"Display All Info."` last so Monitor finishes in a full-OSD state;
    3) original sequence order on ties.
    """
    indices = list(checkbox_indices)
    if initial_ticked is None:
        ticked_set = set()
    elif isinstance(initial_ticked, dict):
        ticked_set = {int(k) for k, v in initial_ticked.items() if v}
    else:
        ticked_set = {int(x) for x in initial_ticked}

    def label_for(pos: int, idx: int) -> str:
        if labels is None:
            return ""
        if isinstance(labels, dict):
            return str(labels.get(idx, ""))
        if 0 <= idx < len(labels):
            return str(labels[idx] or "")
        if 0 <= pos < len(labels):
            return str(labels[pos] or "")
        return ""

    display_all_key = option_key("Display All Info.")

    def sort_key(pair: tuple[int, int]) -> tuple[bool, bool, int]:
        pos, idx = pair
        lbl = normalize_disp_label(label_for(pos, idx))
        is_all = option_key(lbl) == display_all_key or "displayallinfo" in option_key(lbl)
        is_ticked = (idx in ticked_set) if initial_ticked is not None else False
        return (is_all, is_ticked, pos)

    return [idx for _, idx in sorted(enumerate(indices), key=sort_key)]


def dl_retry(link, tag: str) -> Path:
    for i in range(6):
        try:
            return link.download(tag)
        except LinkError as e:
            if "does not allow" not in str(e) or i == 5:
                raise
            print(f"   camera busy for download ({e}); waiting 4s", flush=True)
            time.sleep(4)
    raise RuntimeError("unreachable")


def text_all(cam) -> str:
    return text_of(cam)


def ensure_menu(cam, after_dl: bool = False) -> None:
    if cam.read().kind == "submenu":
        cam.press("menu")
    if nav.shooting_like(cam.read()):
        menu_from_shooting(cam, pressed=after_dl, shooting=nav.shooting_like)
    if cam.read().kind == "menu" and cam.read().focus == "groups":
        open_menu(cam)


def goto_disp_slot(cam, cycle, model, slot_info: dict, after_dl: bool = False) -> None:
    ensure_menu(cam, after_dl=after_dl)
    label = slot_info["label"]
    first_slot = find_disp_slots(model)
    first_page_key = first_slot[0]["page_key"] if first_slot else None
    if slot_info.get("page_key") and first_page_key and slot_info["page_key"] != first_page_key:
        j = scan_position(cam, cycle)
        if j is None:
            j = find_position(cam, cycle, model)
        if j is not None and go_to(cam, cycle, model, j, slot_info["page_key"]) is not None:
            for _ in range(int(slot_info.get("row_slot") or 1) - 1):
                cam.press("down")
        else:
            find(cam, cycle, model, label)
            for _ in range(int(slot_info.get("down_on_page") or 0)):
                cam.press("down")
    else:
        find(cam, cycle, model, label)
        for _ in range(int(slot_info.get("down_on_page") or 0)):
            cam.press("down")
    lit = lit_text(cam.frame.image, cam.frame.path)
    if "disp" not in lit.lower():
        raise RuntimeError(f"Expected {label!r}, got {lit!r} ({cam.frame.path.name})")


def goto_disp_sub(cam, cycle, model, slot_info: dict, sub_label: str, after_dl: bool = False) -> bool:
    """Navigate to DISP submenu/checklist `sub_label`; returns True if DISP opened directly as a checklist."""
    goto_disp_slot(cam, cycle, model, slot_info, after_dl=after_dl)
    cam.press("right")
    opened_kind = cam.read().kind
    if opened_kind == "checklist" and cam.read().focus == "rows":
        return True
    if opened_kind != "submenu":
        raise RuntimeError(f"Right on {slot_info['label']!r} opened {opened_kind} ({cam.frame.path.name})")
    if not nav.find_row(cam, sub_label):
        raise RuntimeError(f"Could not find {sub_label!r} in DISP submenu")
    cam.press("right")
    if cam.read().kind != "checklist" or cam.read().focus != "rows":
        raise RuntimeError(f"Right on {sub_label!r} opened {cam.read().kind}/{cam.read().focus} ({cam.frame.path.name})")
    hdr = text_all(cam)
    if sub_label.lower() not in hdr.lower():
        raise RuntimeError(f"Checklist header {hdr!r} does not name {sub_label!r} ({cam.frame.path.name})")
    return False


def catalog_items(cam) -> list[dict]:
    items: list[dict] = []
    first_bar = cam.read().bar
    first_lbl = normalize_disp_label(check_box_label(cam))
    for i in range(30):
        if on_sub_button(cam):
            items.append({"index": i, "kind": "sub_button", "label": None, "state": None})
        elif on_radio(cam):
            lbl = normalize_disp_label(check_box_label(cam))
            items.append({"index": i, "kind": "radio", "label": lbl, "state": check_state(cam)})
        else:
            lbl = normalize_disp_label(check_box_label(cam))
            if i > 0 and cam.read().bar == first_bar and option_key(lbl) == option_key(first_lbl):
                break
            items.append({"index": i, "kind": "checkbox", "label": lbl, "state": check_state(cam)})
        cam.press("down")
        if cam.read().kind != "checklist":
            raise RuntimeError(f"Down in checklist left it ({cam.read().kind}, {cam.frame.path.name})")
    return items


def check_target_at(cam, label: str, idx: int, all_labels: list[str] | None = None) -> None:
    got = normalize_disp_label(check_box_label(cam))
    if is_box(got, [label], 0) or option_key(got) == option_key(label):
        return
    kg, kl = option_key(got), option_key(label)
    ratio = difflib.SequenceMatcher(None, kg, kl).ratio() if kg and kl else 0.0
    if ratio >= 0.75:
        others = [difflib.SequenceMatcher(None, kg, option_key(x)).ratio()
                  for x in (all_labels or []) if option_key(x) != kl]
        if not others or ratio >= max(others):
            return
    raise RuntimeError(f"Expected item {idx} {label!r}, cursor on {got!r} ({cam.frame.path.name})")


def press_ok(cam, n: int) -> str:
    if on_sub_button(cam):
        cam.press("down")
    cam.press("right")
    for _ in range(n + 3):
        if cam.read().focus == "button":
            break
        cam.press("down")
    ok_txt = focused_button(cam)
    if cam.read().focus != "button" or option_key(ok_txt) not in (option_key("OK"), option_key("Enter")):
        raise RuntimeError(f"Not on OK button: focus={cam.read().focus}, txt={ok_txt!r} ({cam.frame.path.name})")
    chosen_frame = cam.frame.path.name
    cam.press("enter")
    return chosen_frame


def _slug(s: str) -> str:
    return re.sub(r"[^a-z0-9]+", "-", str(s).lower()).strip("-") or "item"


def _proof_path(slot_info: dict, sub_label: str, *extra: str) -> list[str]:
    base = slot_info["label"] if slot_info["slot"] == 0 else f"{slot_info['label']}#{slot_info['slot']}"
    return [base, sub_label, *extra]


def _safety_path(slot_info: dict, sub_label: str, *extra: str) -> list[str]:
    return [slot_info["label"], sub_label, *extra]


def probe_toggles(cam, link, cycle, model, slot_info: dict, sub_label: str, items: list[dict],
                  prev_dat: Path, prev_cs, out, do_boxes: bool = False) -> tuple[Path, object, bool]:
    """Toggle each radio pair (and individual checkboxes if `do_boxes`) and restore back to initial state."""
    n = len(items)
    all_lbls = [it["label"] for it in items if it.get("label")]
    radio_parents = build_radio_parents(items)
    radios = [it for it in items if it["kind"] == "radio"]
    targets: list[tuple[str, int, str]] = []

    j = 0
    while j + 1 < len(radios):
        if radios[j + 1]["index"] == radios[j]["index"] + 1:
            chosen_r = radios[j] if radios[j]["state"] else radios[j + 1]
            other_r = radios[j + 1] if radios[j]["state"] else radios[j]
            targets.append(("radio", other_r["index"], other_r["label"]))
            targets.append(("radio", chosen_r["index"], chosen_r["label"]))
            j += 2
        else:
            j += 1

    if do_boxes:
        for b in [it for it in items if it["kind"] == "checkbox"]:
            targets.append(("checkbox", b["index"], b["label"]))
            targets.append(("checkbox", b["index"], b["label"]))

    after_dl = False
    path = _proof_path(slot_info, sub_label)
    for step_i, (kind_step, t_idx, t_lbl) in enumerate(targets):
        print(f"  -> Toggle [{kind_step}] idx={t_idx} {t_lbl!r}", flush=True)
        goto_disp_sub(cam, cycle, model, slot_info, sub_label, after_dl=after_dl)
        after_dl = False
        for _ in range(t_idx):
            cam.press("down")
        check_target_at(cam, t_lbl, t_idx, all_lbls)
        cam.press("enter")
        if cam.read().kind == "notice":
            txt = text_all(cam)
            if safety.confirmation(txt):
                raise RuntimeError(f"Confirmation notice toggling {t_lbl!r}: {txt!r}")
            print(f"     notice toggling {t_lbl!r}: {txt!r}", flush=True)
            cam.cancel_to_menu()
            continue
        chosen_frame = press_ok(cam, n)
        if cam.read().kind == "notice":
            txt = text_all(cam)
            if safety.confirmation(txt):
                raise RuntimeError(f"Confirmation on OK toggling {t_lbl!r}: {txt!r}")
            print(f"     refused on OK toggling {t_lbl!r}: {txt!r}", flush=True)
            cam.cancel_to_menu()
            out.write(json.dumps({
                "path": path,
                "slot_index": slot_info["slot"],
                "kind": "disp_toggle",
                "box_index": t_idx,
                "item_kind": kind_step,
                "label": t_lbl,
                **({"parent": radio_parents[t_idx]} if t_idx in radio_parents else {}),
                "chosen_frame": chosen_frame,
                "dat": None,
                "base": prev_dat.name,
                "applied": False,
                "notice": txt,
                "changes": [],
            }) + "\n")
            out.flush()
            continue

        dat = dl_retry(link, f"disp-s{slot_info['slot']}-{_slug(sub_label)}-tog{step_i}")
        done_at = time.monotonic()
        cs = camset.read(dat)
        ch = camset.diff(prev_cs, cs)
        print(f"     {t_lbl!r}: {[(c.key, c.before, c.after) for c in ch[:6]]}", flush=True)
        out.write(json.dumps({
            "path": path,
            "slot_index": slot_info["slot"],
            "kind": "disp_toggle",
            "box_index": t_idx,
            "item_kind": kind_step,
            "label": t_lbl,
            **({"parent": radio_parents[t_idx]} if t_idx in radio_parents else {}),
            "chosen_frame": chosen_frame,
            "dat": dat.name,
            "base": prev_dat.name,
            "applied": True,
            "changes": changes_of(ch),
        }) + "\n")
        out.flush()
        prev_dat, prev_cs = dat, cs
        nav.after_download(cam, done_at)
        after_dl = True
    return prev_dat, prev_cs, after_dl


def probe_sole_modes(cam, link, cycle, model, slot_info: dict, sub_label: str, items: list[dict],
                     prev_dat: Path, prev_cs, out, after_dl: bool = False) -> tuple[Path, object, bool]:
    """Leave only one checkbox ticked at a time using `plan_sole_modes`."""
    n = len(items)
    all_lbls = [it["label"] for it in items if it.get("label")]
    boxes = [it for it in items if it["kind"] == "checkbox"]
    cb_map = {b["index"]: b["label"] for b in boxes}
    ticked_init = {b["index"] for b in boxes if b["state"] is True}
    order = plan_sole_modes(list(cb_map.keys()), cb_map, ticked_init)
    path = _proof_path(slot_info, sub_label)

    for visit_i, t_idx in enumerate(order):
        t_lbl = cb_map[t_idx]
        print(f"  -> Sole ticked mode [{t_idx}] {t_lbl!r}", flush=True)
        goto_disp_sub(cam, cycle, model, slot_info, sub_label, after_dl=after_dl)
        after_dl = False
        for _ in range(t_idx):
            cam.press("down")
        check_target_at(cam, t_lbl, t_idx, all_lbls)
        if check_state(cam) is False:
            cam.press("enter")
            if cam.read().kind == "notice":
                txt = text_all(cam)
                raise RuntimeError(f"Unexpected notice ticking {t_lbl!r}: {txt!r}")
            if check_state(cam) is not True:
                raise RuntimeError(f"Failed to tick {t_lbl!r} ({cam.frame.path.name})")

        aborted_notice = None
        for step in range(1, n):
            cam.press("down")
            cur = (t_idx + step) % n
            if cur in cb_map:
                check_target_at(cam, cb_map[cur], cur, all_lbls)
                if check_state(cam) is True:
                    cam.press("enter")
                    if cam.read().kind == "notice":
                        txt = text_all(cam)
                        if safety.confirmation(txt):
                            raise RuntimeError(f"Confirmation notice unticking {cb_map[cur]!r}: {txt!r}")
                        aborted_notice = txt
                        print(f"     notice unticking {cb_map[cur]!r}: {txt!r}", flush=True)
                        cam.cancel_to_menu()
                        break
                    if check_state(cam) is not False:
                        raise RuntimeError(f"Failed to untick {cb_map[cur]!r} ({cam.frame.path.name})")

        if aborted_notice is not None:
            out.write(json.dumps({
                "path": path,
                "slot_index": slot_info["slot"],
                "kind": "disp_sole_mode",
                "index": visit_i,
                "box_index": t_idx,
                "label": t_lbl,
                "dat": None,
                "base": prev_dat.name,
                "applied": False,
                "notice": aborted_notice,
                "changes": [],
            }) + "\n")
            out.flush()
            continue

        chosen_frame = press_ok(cam, n)
        if cam.read().kind == "notice":
            txt = text_all(cam)
            if safety.confirmation(txt):
                raise RuntimeError(f"Confirmation on OK sole {t_lbl!r}: {txt!r}")
            print(f"     refused sole {t_lbl!r}: {txt!r}", flush=True)
            cam.cancel_to_menu()
            out.write(json.dumps({
                "path": path,
                "slot_index": slot_info["slot"],
                "kind": "disp_sole_mode",
                "index": visit_i,
                "box_index": t_idx,
                "label": t_lbl,
                "chosen_frame": chosen_frame,
                "dat": None,
                "base": prev_dat.name,
                "applied": False,
                "notice": txt,
                "changes": [],
            }) + "\n")
            out.flush()
            continue

        dat = dl_retry(link, f"disp-s{slot_info['slot']}-{_slug(sub_label)}-sole{visit_i}")
        done_at = time.monotonic()
        cs = camset.read(dat)
        ch = camset.diff(prev_cs, cs)
        print(f"     sole {t_lbl!r}: {[(c.key, c.before, c.after) for c in ch[:6]]}", flush=True)
        out.write(json.dumps({
            "path": path,
            "slot_index": slot_info["slot"],
            "kind": "disp_sole_mode",
            "index": visit_i,
            "box_index": t_idx,
            "label": t_lbl,
            "chosen_frame": chosen_frame,
            "dat": dat.name,
            "base": prev_dat.name,
            "applied": True,
            "changes": changes_of(ch),
        }) + "\n")
        out.flush()
        prev_dat, prev_cs = dat, cs
        nav.after_download(cam, done_at)
        after_dl = True
    return prev_dat, prev_cs, after_dl


def _sub_button_name(items: list[dict], idx: int, ordinal: int) -> str:
    """Nearest preceding checkbox label above a wrench sub-button, falling back to `Custom <ordinal>`."""
    for pos in range(idx - 1, -1, -1):
        if items[pos]["kind"] == "checkbox" and items[pos].get("label"):
            return items[pos]["label"]
    return f"Custom {ordinal}"


def _custom_enter_or_exit(cam, run, seen_path: list[str], prev_dat: Path, prev_cs, link,
                          cycle, model, slot_info: dict, sub_label: str, sub_idx: int,
                          after_dl: bool) -> tuple[str, str, Path, object, bool, bool]:
    """Open a wrench sub-button enforcing Decision 24 first-open checks if unseen.

    Returns `(open_kind, open_frame, prev_dat, prev_cs, after_dl, greyed_or_blocked)`.
    """
    seen = first_open.seen_record(run.root.name)
    is_seen = seen.seen(seen_path)
    if not is_seen:
        why_cards = cards_statement_refused(PROG)
        if why_cards:
            raise RuntimeError(why_cards)
        if seen.skips(seen_path, ""):
            raise RuntimeError(f"First open of {' > '.join(seen_path)!r} previously failed; skipping")
        runs.mark_restore_by_hand(
            run.root, run.dir.name, prev_dat,
            f"first open of {' > '.join(seen_path)!r} may drop the link or change settings",
        )
        first_open.failed_look(run.root.name, run.dir.name, seen_path, "not_reached", note=first_open.PENDING)

    goto_disp_sub(cam, cycle, model, slot_info, sub_label, after_dl=after_dl)
    after_dl = False
    for _ in range(sub_idx):
        cam.press("down")
    if not on_sub_button(cam):
        raise RuntimeError(f"Expected wrench sub-button at idx={sub_idx}, got {cam.read()} ({cam.frame.path.name})")

    try:
        cam.press("enter")
    except Exception:
        if not is_seen:
            first_open.failed_look(run.root.name, run.dir.name, seen_path, "acted")
        raise

    open_s = cam.read()
    open_frame = cam.frame.path.name
    open_txt = text_all(cam)
    if open_s.kind == "notice":
        if safety.confirmation(open_txt):
            cam.cancel_to_menu()
            if not is_seen:
                first_open.failed_look(run.root.name, run.dir.name, seen_path, "acted")
            raise RuntimeError(f"{' > '.join(seen_path)}: confirmation notice on open: {open_txt!r}")
        cam.cancel_to_menu()
        if not is_seen:
            ensure_menu(cam)
            cam.press("menu")
            chk_dat = dl_retry(link, f"disp-firstopen-grey-{_slug(seen_path[-1])}")
            done_at = time.monotonic()
            ch = camset.diff(prev_cs, camset.read(chk_dat))
            if ch:
                first_open.failed_look(run.root.name, run.dir.name, seen_path, "changed",
                                       records=[c.key for c in ch])
                raise RuntimeError(f"First open notice changed records: {[c.key for c in ch]}")
            runs.clear_restore_by_hand(run.root)
            coverage.append_look(run.root.name, {
                "t": coverage.now(), "run": run.dir.name, "kit": coverage.kit_commit(), "by": "prove",
                "path": [str(x) for x in seen_path], "option": None, "did": "open",
                "screen": "notice", "result": "greyed", "records_changed": [],
            })
            nav.after_download(cam, done_at)
            after_dl = True
        return "notice", open_frame, prev_dat, prev_cs, after_dl, True

    if safety.confirmation(open_txt) or SAFE_TEXT_RE.search(open_txt):
        cam.press("menu")
        if not is_seen:
            first_open.failed_look(run.root.name, run.dir.name, seen_path, "acted")
        raise RuntimeError(f"{' > '.join(seen_path)}: unsafe screen text ({open_s.kind}, {open_frame}): {open_txt!r}")

    if not is_seen:
        # Leave cleanly to top-level menu to verify opening alone wrote zero settings records
        _exit_menu_layers(cam)
        chk_dat = dl_retry(link, f"disp-firstopen-{_slug(seen_path[-1])}")
        done_at = time.monotonic()
        ch = camset.diff(prev_cs, camset.read(chk_dat))
        if ch:
            first_open.failed_look(run.root.name, run.dir.name, seen_path, "changed",
                                   records=[c.key for c in ch])
            raise RuntimeError(f"First open of {' > '.join(seen_path)!r} changed records: {[c.key for c in ch]}")
        runs.clear_restore_by_hand(run.root)
        coverage.append_look(run.root.name, {
            "t": coverage.now(), "run": run.dir.name, "kit": coverage.kit_commit(), "by": "prove",
            "path": [str(x) for x in seen_path], "option": None, "did": "open",
            "screen": open_s.kind, "result": "no_change", "records_changed": [],
        })
        prev_dat = chk_dat
        prev_cs = camset.read(chk_dat)
        nav.after_download(cam, done_at)
        after_dl = True
        return open_s.kind, open_frame, prev_dat, prev_cs, after_dl, False

    return open_s.kind, open_frame, prev_dat, prev_cs, after_dl, False


def _find_ok_mode(cam, n: int) -> str | None:
    """Detect non-destructively how a checklist commits (`"below"`, `"right"`, or None if live-on-Enter)."""
    screen_txt = text_all(cam)
    if not re.search(r"\b(?:OK|Enter)\b", screen_txt):
        return None
    for _ in range(n + 2):
        if cam.read().focus == "button" and option_key(focused_button(cam)) in (option_key("OK"), option_key("Enter")):
            return "below"
        cam.press("down")
    cam.press("right")
    for _ in range(n + 2):
        if cam.read().focus == "button" and option_key(focused_button(cam)) in (option_key("OK"), option_key("Enter")):
            return "right"
        cam.press("down")
    return None


def _press_ok_mode(cam, n: int, ok_mode: str) -> str:
    if on_sub_button(cam):
        cam.press("down")
    if ok_mode == "right":
        cam.press("right")
    for _ in range(n + 3):
        if cam.read().focus == "button":
            break
        cam.press("down")
    ok_txt = focused_button(cam)
    if cam.read().focus != "button" or option_key(ok_txt) not in (option_key("OK"), option_key("Enter")):
        raise RuntimeError(f"Not on OK button: focus={cam.read().focus}, txt={ok_txt!r} ({cam.frame.path.name})")
    chosen_frame = cam.frame.path.name
    cam.press("enter")
    return chosen_frame


def _exit_menu_layers(cam) -> None:
    for _ in range(6):
        if cam.read().kind in ("checklist", "submenu", "list", "notice", "dialog"):
            cam.press("menu")
        else:
            break


def probe_custom_subs(cam, link, run, cycle, model, slot_info: dict, sub_label: str, items: list[dict],
                      prev_dat: Path, prev_cs, out, after_dl: bool = False) -> tuple[Path, object, bool]:
    """Open and probe wrench sub-buttons (`Custom 1..3`) inside a DISP checklist."""
    subs = [it for it in items if it["kind"] == "sub_button"]
    if not subs:
        return prev_dat, prev_cs, after_dl

    for ord_i, sub_it in enumerate(subs, 1):
        sub_idx = sub_it["index"]
        sub_name = _sub_button_name(items, sub_idx, ord_i)
        seen_path = _safety_path(slot_info, sub_label, sub_name)
        proof_path = _proof_path(slot_info, sub_label, sub_name)
        why_ref = safety.path_refused(seen_path)
        if why_ref:
            print(f"  -> {sub_name!r} refused by safety: {why_ref}", flush=True)
            continue

        print(f"\n  -> Inspecting wrench sub-button [{sub_idx}] {sub_name!r}", flush=True)
        open_kind, open_frame, prev_dat, prev_cs, after_dl, blocked = _custom_enter_or_exit(
            cam, run, seen_path, prev_dat, prev_cs, link, cycle, model, slot_info, sub_label, sub_idx, after_dl
        )
        print(f"     {sub_name!r} opened screen kind={open_kind!r} ({open_frame}), blocked={blocked}", flush=True)
        if blocked:
            continue

        if open_kind == "checklist":
            # Re-open if first-open exited to verify zero diffs
            if cam.read().kind != "checklist" or after_dl:
                goto_disp_sub(cam, cycle, model, slot_info, sub_label, after_dl=after_dl)
                after_dl = False
                for _ in range(sub_idx):
                    cam.press("down")
                cam.press("enter")
            sub_items = catalog_items(cam)
            sub_n = len(sub_items)
            sub_lbls = [it["label"] for it in sub_items if it.get("label")]
            ok_mode = _find_ok_mode(cam, sub_n)
            _exit_menu_layers(cam)
            print(f"     {sub_name} checklist items ({len(sub_items)}, ok_mode={ok_mode!r}):", flush=True)
            for it in sub_items:
                print(f"       [{it['index']}] {it['kind']:10s} {it['label']!r} state={it['state']}", flush=True)

            toggles: list[tuple[str, int, str]] = []
            sub_radios = [it for it in sub_items if it["kind"] == "radio"]
            j = 0
            while j + 1 < len(sub_radios):
                if sub_radios[j + 1]["index"] == sub_radios[j]["index"] + 1:
                    chosen_r = sub_radios[j] if sub_radios[j]["state"] else sub_radios[j + 1]
                    other_r = sub_radios[j + 1] if sub_radios[j]["state"] else sub_radios[j]
                    toggles.append(("radio", other_r["index"], other_r["label"]))
                    toggles.append(("radio", chosen_r["index"], chosen_r["label"]))
                    j += 2
                else:
                    j += 1
            for it in [x for x in sub_items if x["kind"] == "checkbox"]:
                toggles.append(("checkbox", it["index"], it["label"]))
                toggles.append(("checkbox", it["index"], it["label"]))

            sub_parents = build_radio_parents(sub_items)
            for k, (k_kind, k_idx, k_lbl) in enumerate(toggles):
                goto_disp_sub(cam, cycle, model, slot_info, sub_label, after_dl=after_dl)
                after_dl = False
                for _ in range(sub_idx):
                    cam.press("down")
                cam.press("enter")
                for _ in range(k_idx):
                    cam.press("down")
                check_target_at(cam, k_lbl, k_idx, sub_lbls)
                chosen_frame = cam.frame.path.name
                cam.press("enter")
                if cam.read().kind == "notice":
                    txt = text_all(cam)
                    if safety.confirmation(txt):
                        raise RuntimeError(f"{sub_name} > {k_lbl}: confirmation notice {txt!r}")
                    cam.cancel_to_menu()
                    continue
                if ok_mode:
                    chosen_frame = _press_ok_mode(cam, sub_n, ok_mode)
                    if cam.read().kind == "notice":
                        txt = text_all(cam)
                        if safety.confirmation(txt):
                            raise RuntimeError(f"{sub_name} > {k_lbl}: confirmation on OK {txt!r}")
                        cam.cancel_to_menu()
                        continue
                _exit_menu_layers(cam)
                dat = dl_retry(link, f"disp-{_slug(sub_name)}-{k}")
                done_at = time.monotonic()
                cs = camset.read(dat)
                ch = camset.diff(prev_cs, cs)
                print(f"       {sub_name} > {k_lbl!r}: {[(c.key, c.before, c.after) for c in ch[:6]]}", flush=True)
                out.write(json.dumps({
                    "path": proof_path,
                    "slot_index": slot_info["slot"],
                    "kind": "disp_custom_sub",
                    "box_index": k_idx,
                    "item_kind": k_kind,
                    "label": k_lbl,
                    **({"parent": sub_parents[k_idx]} if k_idx in sub_parents else {}),
                    "chosen_frame": chosen_frame,
                    "dat": dat.name,
                    "base": prev_dat.name,
                    "applied": True,
                    "changes": changes_of(ch),
                }) + "\n")
                out.flush()
                prev_dat, prev_cs = dat, cs
                nav.after_download(cam, done_at)
                after_dl = True
        else:
            if not after_dl:
                _exit_menu_layers(cam)
            out.write(json.dumps({
                "path": proof_path,
                "slot_index": slot_info["slot"],
                "kind": "disp_custom_sub_screen",
                "screen": open_kind,
                "frame": open_frame,
            }) + "\n")
            out.flush()

    return prev_dat, prev_cs, after_dl


def run_disp(a) -> int:
    run = Run(a.run)
    cycle, model = load_scan(scan_arg(a.scan, a.in_mode), mode=a.in_mode)
    nav.CYCLE, nav.MODEL = cycle, model
    slots = find_disp_slots(model)
    if not slots:
        print("disp_run: no DISP row found in page model; skipping", flush=True)
        return 0
    if a.slots is not None:
        want = set(a.slots)
        slots = [sl for sl in slots if sl["slot"] in want]
        if not slots:
            sys.exit(f"disp_run: requested --slots {sorted(want)} not in model slots")

    hdmi = eyes_from_config(run)
    proof_path = run.dir / "proofs.jsonl"
    wrote_proof = False
    try:
        with prover_session(run, hdmi, show=0, end_why="end of DISP probe") as s:
            cam, link = s.cam, s.link
            prev_dat = s.start
            prev_cs = camset.read(prev_dat)
            after_dl = False
            try:
                with open(proof_path, "a", encoding="utf-8", newline="\n") as out:
                    for slot_info in slots:
                        direct_only = False
                        for sub_label in a.screens:
                            if direct_only:
                                print(f"  skipping {sub_label!r} on slot {slot_info['slot']}: DISP opened directly as a checklist",
                                      flush=True)
                                continue
                            nav.QUIET_SHOOTING = (slot_info["slot"] > 0 or sub_label == "Monitor")
                            print(f"\n=== DISP slot {slot_info['slot']} ({slot_info['label']}) > {sub_label} ===",
                                  flush=True)
                            try:
                                seen = first_open.seen_record(run.root.name)
                                disp_path = _safety_path(slot_info, sub_label)
                                disp_first = not seen.seen(disp_path)
                                if disp_first:
                                    unseen_path = disp_path if seen.seen(disp_path[:1]) else disp_path[:1]
                                    why_cards = cards_statement_refused(PROG)
                                    if seen.skips(unseen_path, why_cards) or seen.skips(disp_path, why_cards):
                                        raise RuntimeError(
                                            f"{first_open.UNSEEN} for {' > '.join(disp_path)!r}: "
                                            f"{why_cards or 'previous first open failed'}"
                                        )
                                    runs.mark_restore_by_hand(
                                        run.root,
                                        run.dir.name,
                                        prev_dat,
                                        f"first open of {' > '.join(disp_path)!r} may drop the link or change settings",
                                    )
                                    first_open.failed_look(
                                        run.root.name, run.dir.name, disp_path, "not_reached", note=first_open.PENDING
                                    )
                                try:
                                    is_direct = goto_disp_sub(cam, cycle, model, slot_info, sub_label, after_dl=after_dl)
                                    after_dl = False
                                except Exception:
                                    if disp_first:
                                        first_open.failed_look(run.root.name, run.dir.name, disp_path, "acted")
                                    raise
                                if is_direct:
                                    direct_only = True
                                if disp_first:
                                    _exit_menu_layers(cam)
                                    chk_dat = dl_retry(link, f"disp-firstopen-{_slug(sub_label)}")
                                    done_at = time.monotonic()
                                    ch = camset.diff(prev_cs, camset.read(chk_dat))
                                    if ch:
                                        first_open.failed_look(
                                            run.root.name,
                                            run.dir.name,
                                            disp_path,
                                            "changed",
                                            records=[c.key for c in ch],
                                        )
                                        raise RuntimeError(
                                            f"First open of {' > '.join(disp_path)!r} changed records: "
                                            f"{[c.key for c in ch]}"
                                        )
                                    runs.clear_restore_by_hand(run.root)
                                    coverage.append_look(run.root.name, {
                                        "t": coverage.now(), "run": run.dir.name, "kit": coverage.kit_commit(),
                                        "by": "prove", "path": [str(x) for x in disp_path], "option": None,
                                        "did": "open", "screen": "checklist", "result": "no_change",
                                        "records_changed": [],
                                    })
                                    prev_dat = chk_dat
                                    prev_cs = camset.read(chk_dat)
                                    nav.after_download(cam, done_at)
                                    goto_disp_sub(cam, cycle, model, slot_info, sub_label, after_dl=True)
                                    after_dl = False
                            except Exception as e:
                                print(f"  skipping {sub_label!r} on slot {slot_info['slot']}: {e}", flush=True)
                                ensure_menu(cam)
                                continue
                            items = catalog_items(cam)
                            cam.press("menu")
                            print(f"  Cataloged {len(items)} items:", flush=True)
                            for it in items:
                                print(f"    [{it['index']}] {it['kind']:10s} {it['label']!r} state={it['state']}",
                                      flush=True)

                            if not a.no_toggles:
                                prev_dat, prev_cs, after_dl = probe_toggles(
                                    cam, link, cycle, model, slot_info, sub_label, items,
                                    prev_dat, prev_cs, out, do_boxes=a.no_sole,
                                )
                                wrote_proof = True
                            if not a.no_sole:
                                prev_dat, prev_cs, after_dl = probe_sole_modes(
                                    cam, link, cycle, model, slot_info, sub_label, items,
                                    prev_dat, prev_cs, out, after_dl=after_dl,
                                )
                                wrote_proof = True
                            if a.custom_sub:
                                prev_dat, prev_cs, after_dl = probe_custom_subs(
                                    cam, link, run, cycle, model, slot_info, sub_label, items,
                                    prev_dat, prev_cs, out, after_dl=after_dl,
                                )
                                wrote_proof = True
            finally:
                nav.QUIET_SHOOTING = False
    finally:
        hdmi.close()
    if wrote_proof:
        mark_proof_run(run.dir, PROG)
    print(f"Session restored={s.restored}", flush=True)
    return 0 if s.restored else 1


def build_parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(description="Probe DISP (Screen Display) checklists and Custom sub-buttons")
    add_in_argument(ap)
    add_scan_argument(ap, default=LATEST_SCAN, mode="Stills")
    ap.add_argument("--run", default="kit2_disp", help="run directory name under runs/<camera>/")
    ap.add_argument("--slots", nargs="+", type=int, default=None, help="0-based DISP row slot indices (default: all)")
    ap.add_argument("--screens", nargs="+", default=["Monitor", "Finder"],
                    help="DISP submenu names to probe (default: Monitor Finder)")
    ap.add_argument("--no-toggles", action="store_true", help="skip radio / toggle sweep")
    ap.add_argument("--no-sole", action="store_true", help="skip sole-ticked checkbox mode sweep")
    ap.add_argument("--custom-sub", action="store_true",
                    help="inspect and probe wrench sub-buttons (e.g. Finder > Custom 1..3) under Decision 24")
    return ap


def main(argv=None) -> int:
    ap = build_parser()
    a = ap.parse_args(argv)
    return run_disp(a)


if __name__ == "__main__":
    raise SystemExit(main())

# SPDX-License-Identifier: MIT
"""Prove unattended Focus extras: last-left Spot/Tracking memory, Focus Magnifier position, and Enlarge Screen."""
from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.path.insert(1, str(Path(__file__).resolve().parent))

from camkit import camset, first_open, live, memory_profile, safety, statements  # noqa: E402
from camkit.frames import eyes_from_config  # noqa: E402
from camkit.runs import MAIN_RUN, Run, mark_proof_run  # noqa: E402
import afreg_run  # noqa: E402
import framepos_run  # noqa: E402
import memreg_run  # noqa: E402
from mode_switch import MAY_OPEN, find, open_menu  # noqa: E402
import unblock_run  # noqa: E402
from prove_run import AXES, Failed, bar_text, info_notice_ok  # noqa: E402
from runner import (  # noqa: E402
    LATEST_SCAN,
    add_allow_argument,
    add_in_argument,
    add_info_ok_argument,
    add_scan_argument,
    allowed_or_exit,
    changes_of,
    definition,
    in_mode,
    load_scan,
    notes_named_or_exit,
    proofs_file,
    prover_session,
    read_json,
    write_json,
)

RUN = "kit2_focus_extras"
MAGNIFIER_ROW = "Focus Magnifier"
ENLARGE_ROW = "Enlarge Screen"
ACCESSIBILITY_ROW = "Accessibility"
MAGNIFIER_LEFT_PRESSES = 2
MAGNIFIER_UP_PRESSES = 2


def _letters(label: str) -> str:
    return re.sub(r"[^a-z]", "", safety.plain(label))


def expand_focus_areas(labels: list[str], axes: dict[str, dict] | None) -> list[str]:
    """Expand top-level Focus Area labels with multi-value axes (e.g. `Spot: XS` / `Spot` -> `axes['Spot']`)."""
    axes_dict = axes or {}
    axes_by_plain = {safety.plain(k): info for k, info in axes_dict.items() if isinstance(info, dict)}
    by_member: dict[str, dict] = {}
    for info in axes_dict.values():
        vals = info.get("values") if isinstance(info, dict) else None
        if isinstance(vals, list) and len(vals) > 1:
            for v in vals:
                by_member[safety.plain(str(v))] = info
    expanded: list[str] = []
    seen: set[str] = set()
    for lab in labels:
        info = axes_dict.get(lab) or axes_by_plain.get(safety.plain(lab)) or by_member.get(safety.plain(lab))
        vals = (info or {}).get("values") if isinstance(info, dict) else None
        items = [str(v) for v in vals] if isinstance(vals, list) and len(vals) > 1 else [str(lab)]
        for item in items:
            if item not in seen:
                seen.add(item)
                expanded.append(item)
    return expanded


def classify_focus_areas(labels: list[str]) -> dict[str, object]:
    """Group Focus Area labels into anchor (`Wide` fallback), Spot options, and Tracking options."""
    spot: list[str] = []
    tracking: list[str] = []
    other: list[str] = []
    anchor = None
    for lab in labels:
        plain = safety.plain(lab)
        if plain == "wide":
            anchor = lab
        elif re.match(r"^tracking\s*:", lab, re.I):
            tracking.append(lab)
        elif re.match(r"^spot\b", lab, re.I) or "spot:" in plain:
            spot.append(lab)
        else:
            other.append(lab)
    if anchor is None:
        anchor = other[0] if other else (labels[0] if labels else None)
    return {"anchor": anchor, "spot": spot, "tracking": tracking, "other": other}


def magnifier_axis_deltas(diff_changes: list[dict[str, object]]) -> dict[str, int]:
    """Return `{record_key: after - before}` for numeric record changes from a magnifier move."""
    deltas: dict[str, int] = {}
    for ch in diff_changes:
        before, after = ch.get("before"), ch.get("after")
        if isinstance(before, (int, float)) and isinstance(after, (int, float)) and before != after:
            deltas[str(ch["key"])] = after - before
    return deltas


def enlarge_magnification_guard(
    seen,
    scope: dict | None,
    allow,
) -> tuple[bool, str]:
    """Judge whether opening `Enlarge Screen > Magnification` is permitted (already seen opened or clean cards)."""
    if not safety.named(ENLARGE_ROW, allow):
        return False, f'--allow "{ENLARGE_ROW}" is required'
    if seen.seen([ENLARGE_ROW, "Magnification"]) or seen.seen(["Magnification"]):
        return True, "already seen opened on this body"
    cards_why = statements.cards_refused(scope or {})
    if cards_why:
        return False, cards_why
    return True, "unseen row allowed under blank-cards first-open check"


def _active_model_name(run: Run) -> str:
    name = run.root.name
    return name.split("_fw", 1)[0] if "_fw" in name else name


def _profile_slots(run: Run) -> dict[str, tuple[str, str, int]]:
    return memory_profile.load_profile(definition(run), camera=run.root.name).slots


def _slot_setup(allow, slot: str, start_cs, model_name: str, require: bool = False,
                slots: dict | None = None, camera: str | None = None) -> tuple[bool, str | None, int | None, frozenset]:
    """Resolve optional or required filled memory slot registration settings."""
    if not memreg_run.memory_allowed(allow):
        if require:
            sys.exit(f'--allow "{memreg_run.MEMORY_ROW}" is required')
        return False, None, None, frozenset()
    slot_map = slots or memreg_run.SLOTS
    if slot not in slot_map:
        sys.exit(f"unknown --slot {slot!r}; choose from {', '.join(slot_map)}")
    unseen = memreg_run.slot_unseen(slot, camera=camera, slots=slot_map)
    if unseen:
        sys.exit(unseen)
    _, tab, section = slot_map[slot]
    why_fam = memreg_run.family_refused(start_cs, model_name, slot, slots=slot_map)
    if why_fam:
        sys.exit(why_fam)
    if model_name not in memreg_run.FILLED_MARK:
        sys.exit(f"{model_name}: not_by_file has no memory slot marker yet")
    if not memreg_run.slot_filled(start_cs, model_name, section):
        sys.exit(f"slot {slot!r} (set{section}) is empty in start file; never fill an empty slot")
    return True, tab, section, memreg_run.expected_keys(model_name, section)


def _peek_memory_expected(scan_dir: Path, run: Run, allow, slot: str,
                          slots: dict | None = None) -> frozenset:
    """Compute `expected_keys` for `prover_session` before opening the link when memory allow is set."""
    slot_map = slots or _profile_slots(run)
    if not memreg_run.memory_allowed(allow) or slot not in slot_map:
        return frozenset()
    model_name = _active_model_name(run)
    _, _, section = slot_map[slot]
    try:
        return memreg_run.expected_keys(model_name, section)
    except Exception:
        return frozenset()


def _menu_context_scope(run: Run) -> dict:
    for name in ("scope_draft.json", "pass2_scope_draft.json"):
        p = run.root / "kit2_pass1" / name
        if p.is_file():
            return read_json(p)
    return {}


def _prepare_focus_continuous(cam, cycle, model, say) -> None:
    """Set Drive Mode (Single Shooting) and Focus Mode (Continuous AF) via dial+row so Tracking options appear."""
    dials = afreg_run.available_dials()
    if dials is None or afreg_run.match.key(afreg_run.DRIVE_DIAL) in dials:
        open_menu(cam)
        try:
            afreg_run.focus_dial_by_menu(cam, cycle, model, afreg_run.DRIVE_DIAL)
        except Exception as exc:  # noqa: BLE001
            say(f"note: drive dial step skipped ({exc})")
    open_menu(cam)
    try:
        afreg_run.drive_single(cam, cycle, model)
    except Exception as exc:  # noqa: BLE001
        say(f"note: drive single step skipped ({exc})")
    if dials is None or afreg_run.match.key(afreg_run.FOCUS_DIAL) in dials:
        open_menu(cam)
        try:
            afreg_run.focus_dial_by_menu(cam, cycle, model, afreg_run.FOCUS_DIAL)
        except Exception as exc:  # noqa: BLE001
            say(f"note: focus dial step skipped ({exc})")
    open_menu(cam)
    afreg_run.set_setup_row(cam, cycle, model, [afreg_run.FOCUS_ROW], afreg_run.CONTINUOUS)


def _focus_area_keys(doc: dict | None, model_name: str | None = None) -> set[str]:
    """Resolve `global:*` Focus Area keys from `doc`, falling back to a1 II defaults only on ILCE-1M2."""
    keys = {
        s["key"]
        for s in (doc or {}).get("settings") or ()
        if isinstance(s.get("key"), str)
        and s["key"].startswith("global:")
        and "[" not in s["key"]
        and (s.get("row") == ["Focus Area"] or s.get("name") == "Focus Area")
    }
    if keys:
        return keys
    if model_name is None or str(model_name).startswith("ILCE-1M2"):
        return {"global:0x0188", "global:0x0b8a", "global:0x02b1"}
    return set()


def _download_from_shooting(cam, link, hdmi, tag: str) -> Path:
    return memreg_run.download(cam, link, hdmi, tag)


def _emit_mirror_for_keys(
    out,
    *,
    setting_name: str,
    live_to_set: list[dict],
    section: int,
    slot: str,
    label: str,
    base_path: Path,
    dat_path: Path,
    allowance: str,
    index: int | None = None,
) -> None:
    """Write `registration mirror` proof lines for each matching live/set pair."""
    for ch in live_to_set:
        key = str(ch["key"])
        hexid = key.split(":", 1)[1] if ":" in key else key
        set_key = f"set{section}:{hexid}"
        set_ch = {"key": set_key, "before": ch["before"], "after": ch["after"]}
        line = {
            "path": [memreg_run.MEMORY_ROW, setting_name],
            "menu": memreg_run.MEMORY_ROW,
            "kind": memreg_run.KIND,
            "record": f"set:{hexid}",
            "live": f"global:{hexid}",
            "key": set_key,
            "index": ch["after"] if index is None else index,
            "label": label,
            "slot": str(slot),
            "base": base_path.name,
            "dat": dat_path.name,
            "changes": [set_ch],
            "applied": True,
            "allowance": allowance,
        }
        out.write(json.dumps(line) + "\n")
    out.flush()


def _mode_map_rel(in_mode_name: str, run_root: Path) -> str | None:
    slug = {"Movie": "movie", "S&Q": "sq"}.get(in_mode_name)
    if not slug:
        return None
    rel = f"kit2_crawl_{slug}/map.json"
    return rel if (run_root / rel).is_file() else None


def run_last_left(a, run: Run, say) -> list[dict]:
    """Prove `Spot size when Spot was last left` and `Tracking start area when Tracking was last left`."""
    scan_dir = in_mode(a.scan, a.in_mode)
    cycle, model = load_scan(scan_dir)
    labels, kind = unblock_run.labels_of([afreg_run.ROW], mp=_mode_map_rel(a.in_mode, run.root))
    if kind != "dialog" or not labels:
        raise Failed(f"{afreg_run.ROW}: no Focus Area carousel in {scan_dir.name}")
    axes_doc = read_json(AXES) if Path(AXES).is_file() else {}
    axes = {o: info for o, info in (axes_doc.get(afreg_run.ROW) or {}).items() if len(info.get("values") or ()) > 1}
    groups = classify_focus_areas(expand_focus_areas(labels, axes))
    anchor = groups["anchor"]
    if not anchor:
        raise Failed(f"{afreg_run.ROW}: could not pick a non-Spot/non-Tracking anchor from {labels}")

    anchor_r = afreg_run.route(anchor, labels, axes)
    if anchor_r is None:
        raise Failed(f"{afreg_run.ROW}: anchor {anchor!r} has no route")

    if a.list:
        print(f"--last-left plan on {run.dir.name}:")
        print(f"  anchor: {anchor}")
        print(f"  spot ({len(groups['spot'])}): {groups['spot']}")
        print(f"  tracking ({len(groups['tracking'])}): {groups['tracking']}")
        return []

    slots = _profile_slots(run)
    expected = _peek_memory_expected(scan_dir, run, a.allow, a.slot, slots=slots)
    hdmi = eyes_from_config(run)
    model_name = _active_model_name(run)
    rows_written: list[dict] = []
    may_open = set(MAY_OPEN) | ({memreg_run.MEMORY_ROW} if memreg_run.memory_allowed(a.allow) else set())
    ok = False
    with prover_session(run, hdmi, may_open=may_open, expected=expected, end_why="focus last-left finished") as s:
        start_cs = camset.read(s.start)
        use_mem, slot_tab, section, _ = _slot_setup(a.allow, a.slot, start_cs, model_name, require=False,
                                                    slots=slots, camera=run.root.name)
        _prepare_focus_continuous(s.cam, cycle, model, say)
        afreg_run.choose_area(s.cam, run, cycle, model, labels, axes, anchor_r, None)
        fa_keys = _focus_area_keys(definition(run), model_name)
        base_wide_path = _download_from_shooting(s.cam, s.link, hdmi, "wide-base")
        prev_wide_path = base_wide_path
        prev_wide_cs = camset.read(prev_wide_path)

        with proofs_file(run, a.context, None) as out:
            for group_name, sub_title in (("spot", "Spot when last left"), ("tracking", "Tracking when last left")):
                areas = list(groups[group_name])
                if not areas:
                    continue
                first_had_no_change = False
                mem_samples: list[tuple[str, Path]] = []
                live_moved_hexids: set[str] = set()
                for pass_idx in range(2):
                    queue = areas if pass_idx == 0 else ([areas[0]] if first_had_no_change and len(areas) > 1 else [])
                    for idx, area in enumerate(queue):
                        r = afreg_run.route(area, labels, axes)
                        if r is None:
                            say(f"  skip {area!r}: no route")
                            continue
                        afreg_run.choose_area(s.cam, run, cycle, model, labels, axes, r, None)
                        afreg_run.choose_area(s.cam, run, cycle, model, labels, axes, anchor_r, None)
                        tag = f"left-{group_name}-{afreg_run.slug(area)}" + ("-re" if pass_idx else "")
                        cur_path = _download_from_shooting(s.cam, s.link, hdmi, tag)
                        cur_cs = camset.read(cur_path)
                        all_chs = changes_of(camset.diff(prev_wide_cs, cur_cs))
                        chs = [c for c in all_chs if str(c["key"]).startswith("global:") and str(c["key"]) not in fa_keys]
                        side = [c["key"] for c in all_chs if c not in chs]
                        for ch in chs:
                            if ":" in str(ch["key"]):
                                live_moved_hexids.add(str(ch["key"]).split(":", 1)[1])
                        if pass_idx == 0 and idx == 0 and not chs:
                            first_had_no_change = True
                        if chs or not (pass_idx == 0 and idx == 0 and len(areas) > 1):
                            rec = {
                                "path": [afreg_run.ROW, sub_title],
                                "menu": afreg_run.ROW,
                                "kind": "list",
                                "index": chs[0]["after"] if len(chs) == 1 and isinstance(chs[0]["after"], int) else idx,
                                "label": area,
                                "via": f"Focus Area = {area!r}, then {anchor!r}",
                                "base": base_wide_path.name,
                                "diffed_with": prev_wide_path.name,
                                "dat": cur_path.name,
                                "changes": chs,
                                "side_effects": side,
                                "applied": bool(chs),
                            }
                            if a.context:
                                rec["context"] = a.context
                            out.write(json.dumps(rec) + "\n")
                            out.flush()
                            rows_written.append(rec)
                            say(f"  {sub_title} {area!r}: {chs}")
                        prev_wide_path, prev_wide_cs = cur_path, cur_cs

                        if use_mem and chs and len(mem_samples) < 2:
                            memreg_run.register_slot(s.cam, cycle, model, a.slot, say, allow=tuple(a.allow))
                            mpath = _download_from_shooting(s.cam, s.link, hdmi, f"mem-{tag}")
                            mem_samples.append((area, mpath))

                if use_mem and len(mem_samples) == 2:
                    lbl = mem_samples[1][0]
                    ma, mb = mem_samples[0][1], mem_samples[1][1]
                    set_diff = changes_of(camset.diff(camset.read(ma), camset.read(mb), sections={section}))
                    filtered = [
                        {"key": c["key"].replace(f"set{section}:", "global:"), "before": c["before"], "after": c["after"]}
                        for c in set_diff
                        if ":" in str(c["key"]) and str(c["key"]).split(":", 1)[1] in live_moved_hexids
                    ]
                    _emit_mirror_for_keys(
                        out,
                        setting_name=sub_title,
                        live_to_set=filtered,
                        section=section,
                        slot=slot_tab,
                        label=lbl,
                        base_path=ma,
                        dat_path=mb,
                        allowance=safety.allowance([memreg_run.MEMORY_ROW]),
                    )
        ok = True
    if not ok or not getattr(s, "restored", False):
        raise SystemExit(1)
    return rows_written


def pick_magnifier_focus_option(labels: list[str]) -> str | None:
    """Pick Manual Focus (safe, no lens motor move) or Single-shot AF to unblock Stills Focus Magnifier."""
    by_plain = {safety.plain(lab): lab for lab in labels}
    for want in ("manual focus", "single-shot af", "dmf"):
        key = safety.plain(want)
        if key in by_plain:
            return by_plain[key]
    return None


def _set_focus_for_magnifier(cam, cycle, model, say) -> None:
    dials = afreg_run.available_dials()
    if dials is None or afreg_run.match.key(afreg_run.FOCUS_DIAL) in dials:
        open_menu(cam)
        try:
            afreg_run.focus_dial_by_menu(cam, cycle, model, afreg_run.FOCUS_DIAL)
        except Exception as exc:  # noqa: BLE001
            say(f"note: focus dial step skipped ({exc})")
    try:
        fm_labels, _ = unblock_run.labels_of([afreg_run.FOCUS_ROW])
    except SystemExit:
        fm_labels = []
    choice = pick_magnifier_focus_option(fm_labels) or "Manual Focus"
    open_menu(cam)
    afreg_run.set_setup_row(cam, cycle, model, [afreg_run.FOCUS_ROW], choice)


def _open_magnifier(cam, cycle, model) -> None:
    open_menu(cam)
    find(cam, cycle, model, MAGNIFIER_ROW)
    cam.press("right")
    kind = cam.read().kind
    if kind != "shooting":
        txt = " ".join(live.text_of(cam).split())[:100]
        if kind == "notice":
            cam.press("menu")
        raise Failed(f"{MAGNIFIER_ROW}: Right opened {kind!r} ({txt!r}), expected 'shooting' ({cam.frame.path.name})")


def run_magnifier(a, run: Run, say) -> list[dict]:
    """Prove `Focus Magnifier` position records (`ms_left`, `ms_up`) and optional Slot mirror."""
    if not safety.named(MAGNIFIER_ROW, a.allow):
        sys.exit(f'--allow "{MAGNIFIER_ROW}" is required to run --magnifier')
    scan_dir = in_mode(a.scan, a.in_mode)
    cycle, model = load_scan(scan_dir)
    if a.list:
        print(f"--magnifier plan on {run.dir.name}:")
        print(f"  open {MAGNIFIER_ROW!r}, exit via MENU, ms_left x{MAGNIFIER_LEFT_PRESSES}, ms_up x{MAGNIFIER_UP_PRESSES} (never C4)")
        return []

    slots = _profile_slots(run)
    expected = _peek_memory_expected(scan_dir, run, a.allow, a.slot, slots=slots)
    hdmi = eyes_from_config(run)
    model_name = _active_model_name(run)
    events: list[dict] = []
    may_open = set(MAY_OPEN) | {MAGNIFIER_ROW} | ({memreg_run.MEMORY_ROW} if memreg_run.memory_allowed(a.allow) else set())
    ok = False
    with prover_session(run, hdmi, may_open=may_open, expected=expected, end_why="focus magnifier finished") as s:
        start_cs = camset.read(s.start)
        use_mem, slot_tab, section, _ = _slot_setup(a.allow, a.slot, start_cs, model_name, require=False,
                                                    slots=slots, camera=run.root.name)
        if a.in_mode == "Stills":
            _set_focus_for_magnifier(s.cam, cycle, model, say)

        _open_magnifier(s.cam, cycle, model)
        s.cam.press("menu")
        open_path = _download_from_shooting(s.cam, s.link, hdmi, "mag-open")
        open_cs = camset.read(open_path)
        events.append({"step": "open", "dat": open_path.name, "changes": changes_of(camset.diff(start_cs, open_cs, sections={0}))})

        if use_mem:
            memreg_run.register_slot(s.cam, cycle, model, a.slot, say, allow=tuple(a.allow))
            mem_a = _download_from_shooting(s.cam, s.link, hdmi, "mag-mem-open")
        else:
            mem_a = None

        live_moved_hexids: set[str] = set()
        _open_magnifier(s.cam, cycle, model)
        framepos_run.press_moves(s.cam, [("ms_left", MAGNIFIER_LEFT_PRESSES)], [], [], run=run)
        s.cam.press("menu")
        left_path = _download_from_shooting(s.cam, s.link, hdmi, "mag-left")
        left_cs = camset.read(left_path)
        left_changes = changes_of(camset.diff(open_cs, left_cs, sections={0}))
        for ch in left_changes:
            if ":" in str(ch["key"]):
                live_moved_hexids.add(str(ch["key"]).split(":", 1)[1])
        events.append({"step": "left", "dat": left_path.name, "deltas": magnifier_axis_deltas(left_changes), "changes": left_changes})
        say(f"  magnifier left x{MAGNIFIER_LEFT_PRESSES}: {left_changes}")

        _open_magnifier(s.cam, cycle, model)
        framepos_run.press_moves(s.cam, [("ms_up", MAGNIFIER_UP_PRESSES)], [], [], run=run)
        s.cam.press("menu")
        up_path = _download_from_shooting(s.cam, s.link, hdmi, "mag-up")
        up_cs = camset.read(up_path)
        up_changes = changes_of(camset.diff(left_cs, up_cs, sections={0}))
        for ch in up_changes:
            if ":" in str(ch["key"]):
                live_moved_hexids.add(str(ch["key"]).split(":", 1)[1])
        events.append({"step": "up", "dat": up_path.name, "deltas": magnifier_axis_deltas(up_changes), "changes": up_changes})
        say(f"  magnifier up x{MAGNIFIER_UP_PRESSES}: {up_changes}")

        with proofs_file(run, a.context, None) as out:
            if use_mem and mem_a is not None:
                memreg_run.register_slot(s.cam, cycle, model, a.slot, say, allow=tuple(a.allow))
                mem_b = _download_from_shooting(s.cam, s.link, hdmi, "mag-mem-moved")
                mem_diff = changes_of(camset.diff(camset.read(mem_a), camset.read(mem_b), sections={section}))
                filtered = [
                    {"key": c["key"].replace(f"set{section}:", "global:"), "before": c["before"], "after": c["after"]}
                    for c in mem_diff
                    if ":" in str(c["key"]) and str(c["key"]).split(":", 1)[1] in live_moved_hexids
                ]
                _emit_mirror_for_keys(
                    out,
                    setting_name=MAGNIFIER_ROW,
                    live_to_set=filtered,
                    section=section,
                    slot=slot_tab,
                    label="magnifier position moved",
                    base_path=mem_a,
                    dat_path=mem_b,
                    allowance=safety.allowance([MAGNIFIER_ROW, memreg_run.MEMORY_ROW]),
                )
        write_json(run.dir / "magnifier.json", {"run": run.dir.name, "steps": events}, indent=2)
        ok = True
    if not ok or not getattr(s, "restored", False):
        raise SystemExit(1)
    return events


def split_enlarge_changes(diff_to_on: list[dict], diff_on_to_off: list[dict]) -> tuple[list[dict], list[dict]]:
    """Separate Enlarge Menu Scrn's own record(s) from custom-button overwrite side effects model-agnostically."""
    off_keys = {str(c["key"]) for c in diff_on_to_off}
    if not off_keys:
        return diff_to_on, []
    own = [c for c in diff_to_on if str(c["key"]) in off_keys]
    side = [c for c in diff_to_on if str(c["key"]) not in off_keys]
    return own, side


def _open_enlarge_submenu(cam, cycle, model) -> None:
    open_menu(cam)
    find(cam, cycle, model, ENLARGE_ROW)
    lit = live.lit_text(cam.frame.image, cam.frame.path) or ""
    ll = _letters(lit)
    if "screenreader" in ll or "enlargescreen" not in ll:
        raise Failed(f"unexpected lit row {lit!r} before Right ({cam.frame.path.name})")
    cam.press("right")
    if cam.read().kind not in ("menu", "submenu"):
        raise Failed(f"{ENLARGE_ROW}: Right opened {cam.read().kind!r}, expected submenu ({cam.frame.path.name})")


def _collect_chooser_options(cam, limit: int = 8) -> list[str]:
    seen_opts: list[str] = []
    for step in range(limit):
        lit = (bar_text(cam) if cam.read().kind in ("list", "sidelist")
               else live.lit_text(cam.frame.image, cam.frame.path)) or ""
        label = re.sub(r"^[•○●\-\*]+\s+", "", " ".join(lit.split()))
        if step > 0 and label in seen_opts:
            break
        if label:
            seen_opts.append(label)
        cam.press("down")
    return seen_opts


def _choose_chooser_option(cam, opt_label: str, steps: int, answer: str) -> None:
    for _ in range(steps + 2):
        lit = (bar_text(cam) if cam.read().kind in ("list", "sidelist")
               else live.lit_text(cam.frame.image, cam.frame.path)) or ""
        if _letters(lit) == _letters(opt_label):
            break
        cam.press("down")
    else:
        raise Failed(f"{answer}: option {opt_label!r} not found")
    live.press(cam, "enter", answer=answer)
    post_kind = cam.read().kind
    post_text = live.text_of(cam)
    if post_kind == "notice":
        live.leave_notice(cam)
    elif post_kind in ("table", "unknown") and re.search(r"\bOK\b", post_text):
        info_notice_ok(cam, answer, kinds=("table", "unknown"), words=False)
    elif post_kind in ("buttons", "dialog"):
        cam.press("menu")


def run_enlarge_screen(a, run: Run, say) -> list[dict]:
    """Prove `Enlarge Screen > Enlarge Menu Scrn` and (when safe/permitted) `Magnification`."""
    if not safety.named(ENLARGE_ROW, a.allow):
        sys.exit(f'--allow "{ENLARGE_ROW}" is required to run --enlarge-screen')
    scan_dir = in_mode(a.scan, a.in_mode)
    cycle, model = load_scan(scan_dir)
    if a.list:
        print(f"--enlarge-screen plan on {run.dir.name}:")
        print(f"  open {ENLARGE_ROW!r}, prove Enlarge Menu Scrn options, and inspect Magnification under seen/first_open")
        return []

    hdmi = eyes_from_config(run)
    results: list[dict] = []
    ok = False
    with prover_session(run, hdmi, may_open={ACCESSIBILITY_ROW, ENLARGE_ROW}, end_why="enlarge screen finished") as s:
        start_cs = camset.read(s.start)
        _open_enlarge_submenu(s.cam, cycle, model)
        s.cam.press("right")
        kind = s.cam.read().kind
        if kind not in ("list", "sidelist", "unknown"):
            raise Failed(f"Enlarge Menu Scrn: expected chooser, got {kind!r} ({s.cam.frame.path.name})")

        seen_opts = _collect_chooser_options(s.cam, limit=4)
        s.cam.press("menu")
        ordered = [x for x in seen_opts if "off" not in safety.plain(x)] + [x for x in seen_opts if "off" in safety.plain(x)]
        prev_path, prev_cs = s.start, start_cs
        steps_data: list[tuple[str, Path, Path, list[dict]]] = []
        for idx, opt_label in enumerate(ordered):
            _open_enlarge_submenu(s.cam, cycle, model)
            s.cam.press("right")
            _choose_chooser_option(s.cam, opt_label, len(seen_opts), "Enlarge Screen > Enlarge Menu Scrn")
            cur_path = _download_from_shooting(s.cam, s.link, hdmi, f"enlarge-{idx}")
            cur_cs = camset.read(cur_path)
            diff = changes_of(camset.diff(prev_cs, cur_cs))
            steps_data.append((opt_label, prev_path, cur_path, diff))
            prev_path, prev_cs = cur_path, cur_cs

        off_step = next((diff for lbl, _p, _c, diff in steps_data if "off" in safety.plain(lbl)), [])
        enlarge_allowance = safety.allowance([ENLARGE_ROW])
        with proofs_file(run, a.context, None) as out:
            for idx, (opt_label, diff_base, cur_path, diff) in enumerate(steps_data):
                if "off" in safety.plain(opt_label):
                    target_chs, side_chs = diff, []
                else:
                    target_chs, side_chs = split_enlarge_changes(diff, off_step)
                rec = {
                    "path": [ACCESSIBILITY_ROW, ENLARGE_ROW, "Enlarge Menu Scrn"],
                    "menu": "Enlarge Menu Scrn",
                    "kind": "list",
                    "index": idx,
                    "label": opt_label,
                    "base": s.start.name,
                    "diffed_with": diff_base.name,
                    "dat": cur_path.name,
                    "changes": target_chs,
                    "side_effects": [c["key"] for c in side_chs],
                    "applied": True,
                    "allowance": enlarge_allowance,
                }
                out.write(json.dumps(rec) + "\n")
                out.flush()
                results.append(rec)
                say(f"  Enlarge Menu Scrn {opt_label!r}: changes={target_chs}, side={side_chs}")

            # Inspect row 2: Enlarge Screen > Magnification under first_open rules
            seen = first_open.seen_record(run.root.name)
            scope = _menu_context_scope(run)
            ok_mag, why_mag = enlarge_magnification_guard(seen, scope, a.allow)
            say(f"  Enlarge Screen > Magnification guard: {ok_mag} ({why_mag})")
            if ok_mag:
                _open_enlarge_submenu(s.cam, cycle, model)
                s.cam.press("down")
                row_lit = bar_text(s.cam) or live.lit_text(s.cam.frame.image, s.cam.frame.path) or ""
                if "magnific" in safety.plain(row_lit):
                    mag_path = [ENLARGE_ROW, "Magnification"]
                    was_seen = seen.seen(mag_path) or seen.seen(["Magnification"])
                    if not was_seen:
                        marker = first_open.mark_restore_by_hand(
                            run.root, run.dir.name, s.start, "first open of Enlarge Screen > Magnification"
                        )
                        first_open.failed_look(run.root.name, run.dir.name, mag_path, "not_reached", note=first_open.PENDING)
                    else:
                        marker = None
                    s.cam.press("right")
                    mag_kind = s.cam.read().kind
                    mag_text = live.text_of(s.cam)
                    s.cam.press("menu")
                    check_path = _download_from_shooting(s.cam, s.link, hdmi, "enlarge-mag-look")
                    open_diff = changes_of(camset.diff(prev_cs, camset.read(check_path), sections={0}))
                    if marker is not None:
                        if open_diff:
                            first_open.failed_look(
                                run.root.name, run.dir.name, mag_path, "changed",
                                records=[c["key"] for c in open_diff], note="first open changed records",
                            )
                            raise Failed(f"Magnification first open changed {[c['key'] for c in open_diff]}; stopping safely")
                        first_open.clear_restore_by_hand(run.root)
                        first_open.coverage.append_look(
                            run.root.name,
                            {"t": first_open.coverage.now(), "run": run.dir.name, "kit": first_open.coverage.kit_commit(),
                             "by": "crawl", "path": mag_path, "option": None, "did": "open", "screen": mag_kind,
                             "result": "looked", "fields": [], "records_changed": []},
                        )
                    say(f"  Magnification look: kind={mag_kind!r}, text={mag_text[:80]!r}, diff={open_diff}")
                    results.append({"path": mag_path, "kind": "look", "screen": mag_kind, "open_diff": open_diff})

                    if not open_diff and mag_kind in ("list", "sidelist") and not safety.confirmation(mag_text):
                        _open_enlarge_submenu(s.cam, cycle, model)
                        s.cam.press("down")
                        s.cam.press("right")
                        mag_opts = _collect_chooser_options(s.cam, limit=8)
                        s.cam.press("menu")
                        mag_order = (mag_opts[1:] + mag_opts[:1]) if len(mag_opts) > 1 else mag_opts
                        mag_prev_p, mag_prev_cs = check_path, camset.read(check_path)
                        for m_idx, m_label in enumerate(mag_order):
                            _open_enlarge_submenu(s.cam, cycle, model)
                            s.cam.press("down")
                            s.cam.press("right")
                            _choose_chooser_option(s.cam, m_label, len(mag_opts), "Enlarge Screen > Magnification")
                            m_cur_p = _download_from_shooting(s.cam, s.link, hdmi, f"enlarge-mag-{m_idx}")
                            m_cur_cs = camset.read(m_cur_p)
                            m_diff = changes_of(camset.diff(mag_prev_cs, m_cur_cs))
                            m_rec = {
                                "path": [ACCESSIBILITY_ROW, ENLARGE_ROW, "Magnification"],
                                "menu": "Magnification",
                                "kind": "list",
                                "index": m_idx,
                                "label": m_label,
                                "base": check_path.name,
                                "diffed_with": mag_prev_p.name,
                                "dat": m_cur_p.name,
                                "changes": m_diff,
                                "side_effects": [],
                                "applied": bool(m_diff) or len(mag_order) == 1,
                                "allowance": enlarge_allowance,
                            }
                            out.write(json.dumps(m_rec) + "\n")
                            out.flush()
                            results.append(m_rec)
                            say(f"  Magnification {m_label!r}: {m_diff}")
                            mag_prev_p, mag_prev_cs = m_cur_p, m_cur_cs
        ok = True
    if not ok or not getattr(s, "restored", False):
        raise SystemExit(1)
    return results


def build_parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--last-left", action="store_true", help="prove Focus Area Spot/Tracking when last left")
    ap.add_argument("--magnifier", action="store_true", help="prove Focus Magnifier position records (requires --allow)")
    ap.add_argument("--enlarge-screen", action="store_true", help="prove Enlarge Screen options (requires --allow)")
    ap.add_argument("--slot", default="1", help="optional filled memory slot to check mirror for (default: 1)")
    add_scan_argument(ap, default=LATEST_SCAN, mode="Stills")
    add_in_argument(ap)
    ap.add_argument("--context", default=None, help="condition note written to proofs.jsonl")
    ap.add_argument("--run", default=None, help=f"output run folder name (default: {RUN})")
    ap.add_argument("--list", action="store_true", help="print plan without opening camera link")
    add_allow_argument(ap)
    add_info_ok_argument(ap)
    return ap


def main(argv: list[str] | None = None) -> int:
    ap = build_parser()
    a = ap.parse_args(argv)
    if not (a.last_left or a.magnifier or a.enlarge_screen):
        ap.error("specify at least one of --last-left, --magnifier, or --enlarge-screen")
    allowed_or_exit(a.allow)
    notes_named_or_exit(a.info_ok, [afreg_run.ROW, ENLARGE_ROW])
    if a.magnifier and not safety.named(MAGNIFIER_ROW, a.allow):
        sys.exit(f'--allow "{MAGNIFIER_ROW}" is required for --magnifier')
    if a.enlarge_screen and not safety.named(ENLARGE_ROW, a.allow):
        sys.exit(f'--allow "{ENLARGE_ROW}" is required for --enlarge-screen')

    run_name = a.run or (
        "kit2_focus_last_left" if a.last_left and not (a.magnifier or a.enlarge_screen)
        else "kit2_focus_magnifier" if a.magnifier and not (a.last_left or a.enlarge_screen)
        else "kit2_enlarge_screen" if a.enlarge_screen and not (a.last_left or a.magnifier)
        else RUN
    )
    run = Run(run_name)
    if not a.list and mark_proof_run(run.dir, f"kit/provers/focus_extras_run.py --run {run.dir.name}"):
        print(f"{run.dir.name} marked as a proof run alongside {MAIN_RUN}", flush=True)
    say = lambda msg: print(msg, flush=True)
    if a.last_left:
        run_last_left(a, run, say)
    if a.magnifier:
        run_magnifier(a, run, say)
    if a.enlarge_screen:
        run_enlarge_screen(a, run, say)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

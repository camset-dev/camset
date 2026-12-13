# SPDX-License-Identifier: MIT
"""Prove unattended memory-slot extras: Custom box defaults, Finder Frame Rate mirror, WB Custom grid, AF Area memory."""
from __future__ import annotations

import argparse
import json
import re
import sys
import time
from pathlib import Path
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.path.insert(1, str(Path(__file__).resolve().parent))

from camkit import camset, definitions, live, memory_profile, safety  # noqa: E402
from camkit.frames import eyes_from_config  # noqa: E402
from camkit.runs import MAIN_RUN, Run, mark_proof_run  # noqa: E402
import afreg_run  # noqa: E402
import boxsize_run  # noqa: E402
import focus_extras_run  # noqa: E402
import framepos_run  # noqa: E402
import memreg_run  # noqa: E402
from mode_switch import MAY_OPEN, find, open_menu, set_row  # noqa: E402
import unblock_run  # noqa: E402
from prove_run import AXES, Failed, held_value  # noqa: E402
from proving.nav import move_to, to_shooting  # noqa: E402
from proving.options import option_index  # noqa: E402
from proving.wbgrid import WB_AXES, wb_reading  # noqa: E402
from runner import (  # noqa: E402
    LATEST_SCAN,
    add_allow_argument,
    add_in_argument,
    add_info_ok_argument,
    add_scan_argument,
    allowed_or_exit,
    changes_of,
    close_screen,
    definition,
    in_mode,
    load_scan,
    notes_named_or_exit,
    proofs_file,
    prover_session,
    read_json,
    write_json,
)
from writer import hand_tables  # noqa: E402

RUN = "kit2_memreg_extras"
ASPECT_ROW = "Aspect Ratio"
FINDER_RATE_ROW = "Finder Frame Rate"
WB_ROW = "White Balance"
AFREG_ROW = "AF Area Registration"
VH_ROW = "Switch V/H AF Area"
WB_PROBE_POINTS = (-7000, 7000, 0)
MOVE_SEQ = (("ms_left", 1), ("ms_up", 1))
UNMOVE_SEQ = (("ms_down", 1), ("ms_right", 1))


def wb_custom_presets(labels: list[str]) -> list[tuple[int, str]]:
    """Return `[(index, label)]` for White Balance Custom presets (`Custom 1`, `Custom 2`, ...)."""
    return [(i, lab) for i, lab in enumerate(labels) if re.fullmatch(r"custom\s*\d+", safety.plain(lab))]


def custom_box_labels(labels: list[str], axes: dict | None = None) -> list[str]:
    """Return expanded `Custom N` Focus Area box labels (`Custom 1`, `Custom 2`, `Custom 3`)."""
    expanded = focus_extras_run.expand_focus_areas(labels, axes)
    return [lab for lab in expanded if re.fullmatch(r"custom\s*\d+", safety.plain(lab))]


def zone_label(code: int, zone_table=None) -> str:
    """Resolve Zone grid label for `code` from `hand_tables.active().ZONE`, or fallback string."""
    table = zone_table if zone_table is not None else getattr(hand_tables.active(), "ZONE", ())
    labels = dict(table or ())
    if code in labels:
        return str(labels[code])
    return f"Zone code {code}"


def resolve_row_labels(row_path: list[str], run_root: Path | None = None) -> tuple[list[str], str]:
    """Resolve `(labels, kind)` from `pass1/map_all.json`, fallback run maps under `run_root`, or active definition."""
    try:
        return unblock_run.labels_of(row_path)
    except SystemExit:
        pass
    want = [safety.plain(x) for x in row_path]
    if run_root and Path(run_root).is_dir():
        for mp in sorted(Path(run_root).glob("*/map*.json"), key=lambda p: p.as_posix()):
            try:
                doc = read_json(mp)
            except (OSError, ValueError):
                continue
            for r in doc.get("rows") or []:
                if [safety.plain(x) for x in (r.get("path") or [])] == want and r.get("options"):
                    by = {}
                    for o in r["options"]:
                        by.setdefault(o["index"], o["label"])
                    return [by[i] for i in sorted(by)], str(r.get("kind") or "list")
    from camkit import definitions
    try:
        active = definitions.active()
        doc = read_json(active) if active and Path(active).is_file() else {}
    except Exception:
        doc = {}
    target_name = safety.plain(row_path[-1])
    for s in doc.get("settings") or []:
        if safety.plain(s.get("name") or "") == target_name and isinstance(s.get("values"), list) and s["values"]:
            return [str(lab) for _code, lab in s["values"]], "list"
    raise Failed(f"{row_path}: not found in pass 1 map, run maps, or active definition")


def diff_set_non_twins(cs_a, cs_b, section: int) -> list[dict]:
    """Return `set{section}:0x...` changes where the record ID has no live section-0 counterpart."""
    out: list[dict] = []
    for ch in camset.diff(cs_a, cs_b, sections={section}):
        if cs_a.get(0, ch.id) is None and cs_b.get(0, ch.id) is None:
            out.append({"key": ch.key, "before": ch.before, "after": ch.after})
    return out


def build_mirror_line(
    *,
    setting_name: str,
    set_key: str,
    before,
    after,
    slot: str,
    label: str,
    base_name: str,
    dat_name: str,
    allowance: str,
    diffed_with: str | None = None,
    live_key: str | None = None,
    index: int | None = None,
    context: str | None = None,
) -> dict:
    """Build a `replay_proofs`-compatible `registration mirror` line (set-only unless `live_key` matches ID)."""
    hexid = set_key.split(":", 1)[1] if ":" in set_key else set_key
    rec = {
        "path": [memreg_run.MEMORY_ROW, setting_name],
        "menu": memreg_run.MEMORY_ROW,
        "kind": memreg_run.KIND,
        "record": f"set:{hexid}",
        "key": set_key,
        "label": label,
        "via": f"{setting_name} ({label}) registered into slot {slot}",
        "slot": str(slot),
        "base": base_name,
        "dat": dat_name,
        "changes": [] if before == after else [{"key": set_key, "before": before, "after": after}],
        "applied": True,
        "allowance": allowance,
    }
    if diffed_with and diffed_with != base_name:
        rec["diffed_with"] = diffed_with
    if live_key:
        rec["live"] = live_key
    if index is not None:
        rec["index"] = int(index)
    if context:
        rec["context"] = context
    return rec


def _active_model_name(run: Run) -> str:
    name = run.root.name
    return name.split("_fw", 1)[0] if "_fw" in name else name


def _profile_slots(run: Run) -> dict[str, tuple[str, str, int]]:
    return memory_profile.load_profile(definition(run), camera=run.root.name).slots


def _validate_slot_and_expected(a, run: Run) -> tuple[str, int, str, frozenset]:
    if not memreg_run.memory_allowed(a.allow):
        sys.exit(f'--allow "{memreg_run.MEMORY_ROW}" is required')
    slots = _profile_slots(run)
    if a.slot not in slots:
        sys.exit(f"unknown --slot {a.slot!r}; choose from {', '.join(slots)}")
    unseen = memreg_run.slot_unseen(a.slot, camera=run.root.name, slots=slots)
    if unseen:
        sys.exit(unseen)
    model_name = _active_model_name(run)
    _, slot_tab, section = slots[a.slot]
    try:
        expected = memreg_run.expected_keys(model_name, section)
    except Exception:
        expected = frozenset()
    return model_name, section, slot_tab, expected


def _assert_slot_ready(start_cs, model_name: str, slot: str, section: int) -> None:
    why_fam = memreg_run.family_refused(start_cs, model_name, slot)
    if why_fam:
        sys.exit(why_fam)
    if model_name not in memreg_run.FILLED_MARK:
        sys.exit(f"{model_name}: not_by_file has no memory slot marker yet")
    if not memreg_run.slot_filled(start_cs, model_name, section):
        sys.exit(f"slot {slot!r} (set{section}) is empty in start file; never fill an empty slot")


def _chooser_start_first_order(cam, cycle, model, row_label: str, labels: list[str]) -> list[str]:
    """Open `row_label` list/sidelist, detect currently selected option, close, and place start option last."""
    open_menu(cam)
    find(cam, cycle, model, row_label)
    cam.press("right")
    kind = cam.read().kind
    if kind == "notice":
        msg = " ".join(live.text_of(cam).split())
        live.leave_notice(cam)
        if cam.read().kind in ("list", "sidelist", "dialog"):
            cam.press("menu")
        raise Failed(f"{row_label}: currently greyed ({msg[:100]})")
    cur = option_index(cam, labels, kind) if kind in ("list", "sidelist") else None
    cam.press("menu")
    if cur is None or not 0 <= cur < len(labels):
        return list(labels)
    return [lab for i, lab in enumerate(labels) if i != cur] + [labels[cur]]


def _set_list_row(cam, cycle, model, path: list[str], option: str, say) -> None:
    open_menu(cam)
    set_row(cam, cycle, model, path, option, say)


def run_box_defaults(a, run: Run, say) -> list[dict]:
    """Prove Custom box default width/height `set:` records by stepping Aspect Ratio + registering."""
    model_name, section, slot_tab, expected = _validate_slot_and_expected(a, run)
    scan_dir = in_mode(a.scan, a.in_mode)
    cycle, model = load_scan(scan_dir)
    labels, kind = unblock_run.labels_of([ASPECT_ROW])
    if kind not in ("list", "sidelist") or not labels:
        raise Failed(f"{ASPECT_ROW}: expected list row in {scan_dir.name}, got {kind!r}")
    if a.list:
        print(f"--box-defaults plan on {run.dir.name}: options={labels}, slot={a.slot}")
        return []

    hdmi = eyes_from_config(run)
    written: list[dict] = []
    allowance = safety.allowance([memreg_run.MEMORY_ROW])
    ok = False
    with prover_session(run, hdmi, may_open={memreg_run.MEMORY_ROW}, expected=expected, end_why="box defaults finished") as s:
        start_cs = camset.read(s.start)
        _assert_slot_ready(start_cs, model_name, a.slot, section)
        order = _chooser_start_first_order(s.cam, cycle, model, ASPECT_ROW, labels)

        memreg_run.register_slot(s.cam, cycle, model, a.slot, say, allow=tuple(a.allow))
        base_mem_path = memreg_run.download(s.cam, s.link, hdmi, "boxdef-base")
        prev_mem_path, prev_mem_cs = base_mem_path, camset.read(base_mem_path)
        steps_log: list[dict] = []
        with proofs_file(run, a.context, None) as out:
            for idx, opt_label in enumerate(order):
                _set_list_row(s.cam, cycle, model, [ASPECT_ROW], opt_label, say)
                memreg_run.register_slot(s.cam, cycle, model, a.slot, say, allow=tuple(a.allow))
                cur_path = memreg_run.download(s.cam, s.link, hdmi, f"boxdef-{idx}-{afreg_run.slug(opt_label)}")
                cur_cs = camset.read(cur_path)
                non_twin = diff_set_non_twins(prev_mem_cs, cur_cs, section)
                steps_log.append({"option": opt_label, "dat": cur_path.name, "non_twin_set_changes": non_twin})
                say(f"  {ASPECT_ROW}={opt_label!r}: set non-twin changes={non_twin}")
                for ch in non_twin:
                    line = build_mirror_line(
                        setting_name=f"{ASPECT_ROW} default box copy",
                        set_key=ch["key"],
                        before=ch["before"],
                        after=ch["after"],
                        slot=slot_tab,
                        label=opt_label,
                        base_name=base_mem_path.name,
                        diffed_with=prev_mem_path.name,
                        dat_name=cur_path.name,
                        allowance=allowance,
                        context=a.context,
                    )
                    out.write(json.dumps(line) + "\n")
                    written.append(line)
                out.flush()
                prev_mem_path, prev_mem_cs = cur_path, cur_cs
        write_json(run.dir / "box_defaults.json", {"run": run.dir.name, "steps": steps_log}, indent=2)
        ok = True
    if not ok or not getattr(s, "restored", False):
        raise SystemExit(1)
    return written


def run_finder_rate(a, run: Run, say) -> list[dict]:
    """Prove Finder Frame Rate's live and memory-set copy records."""
    model_name, section, slot_tab, expected = _validate_slot_and_expected(a, run)
    scan_dir = in_mode(a.scan, a.in_mode)
    cycle, model = load_scan(scan_dir)
    labels, kind = resolve_row_labels([FINDER_RATE_ROW], run.root)
    if kind not in ("list", "sidelist") or not labels:
        raise Failed(f"{FINDER_RATE_ROW}: expected list row in {scan_dir.name}, got {kind!r}")
    if a.list:
        print(f"--finder-rate plan on {run.dir.name}: options={labels}, slot={a.slot}")
        return []

    hdmi = eyes_from_config(run)
    written: list[dict] = []
    allowance = safety.allowance([memreg_run.MEMORY_ROW])
    ok = False
    with prover_session(run, hdmi, may_open={memreg_run.MEMORY_ROW}, expected=expected, end_why="finder rate finished") as s:
        start_cs = camset.read(s.start)
        _assert_slot_ready(start_cs, model_name, a.slot, section)
        order = _chooser_start_first_order(s.cam, cycle, model, FINDER_RATE_ROW, labels)

        memreg_run.register_slot(s.cam, cycle, model, a.slot, say, allow=tuple(a.allow))
        base_mem_path = memreg_run.download(s.cam, s.link, hdmi, "finder-base")
        prev_mem_path, prev_mem_cs = base_mem_path, camset.read(base_mem_path)
        prev_live_cs = start_cs

        steps_log: list[dict] = []
        with proofs_file(run, a.context, None) as out:
            for idx, opt_label in enumerate(order):
                _set_list_row(s.cam, cycle, model, [FINDER_RATE_ROW], opt_label, say)
                live_path = memreg_run.download(s.cam, s.link, hdmi, f"finder-live-{idx}")
                live_cs = camset.read(live_path)
                live_chs = changes_of(camset.diff(prev_live_cs, live_cs, sections={0}))
                live_hexids = {str(c["key"]).split(":", 1)[1] for c in live_chs if ":" in str(c["key"])}
                prev_live_cs = live_cs

                memreg_run.register_slot(s.cam, cycle, model, a.slot, say, allow=tuple(a.allow))
                cur_mem_path = memreg_run.download(s.cam, s.link, hdmi, f"finder-mem-{idx}")
                cur_mem_cs = camset.read(cur_mem_path)
                set_chs = changes_of(camset.diff(prev_mem_cs, cur_mem_cs, sections={section}))
                steps_log.append({"option": opt_label, "live_changes": live_chs, "set_changes": set_chs})
                say(f"  {FINDER_RATE_ROW}={opt_label!r}: live={live_chs}, set={set_chs}")

                for ch in set_chs:
                    hexid = str(ch["key"]).split(":", 1)[1]
                    after_v = ch["after"]
                    live_key = f"global:{hexid}" if hexid in live_hexids else None
                    line = build_mirror_line(
                        setting_name=FINDER_RATE_ROW,
                        set_key=str(ch["key"]),
                        before=ch["before"],
                        after=after_v,
                        slot=slot_tab,
                        label=opt_label,
                        base_name=base_mem_path.name,
                        diffed_with=prev_mem_path.name,
                        dat_name=cur_mem_path.name,
                        allowance=allowance,
                        live_key=live_key,
                        index=int(after_v) if isinstance(after_v, int) else None,
                        context=a.context,
                    )
                    out.write(json.dumps(line) + "\n")
                    written.append(line)
                out.flush()
                prev_mem_path, prev_mem_cs = cur_mem_path, cur_mem_cs
        write_json(run.dir / "finder_rate.json", {"run": run.dir.name, "steps": steps_log}, indent=2)
        ok = True
    if not ok or not getattr(s, "restored", False):
        raise SystemExit(1)
    return written


def _open_wb_grid(cam, cycle, model, preset_idx: int, labels: list[str], name: str) -> None:
    open_menu(cam)
    find(cam, cycle, model, WB_ROW)
    cam.press("right")
    if cam.read().kind != "dialog":
        raise Failed(f"{name}: Right opened {cam.read().kind!r}, not carousel ({cam.frame.path.name})")
    cur = option_index(cam, labels, "dialog")
    if cur is None:
        raise Failed(f"{name}: could not read current carousel preset")
    move_to(cam, cur, preset_idx, len(labels), "dialog")
    if option_index(cam, labels, "dialog") != preset_idx:
        raise Failed(f"{name}: carousel failed to land on {labels[preset_idx]!r}")
    cam.press("right")
    # Custom preset: first Right lands on SET (never pressed!); second Right opens the WB fine-tune grid
    if cam.read().kind == "dialog":
        cam.press("right")
    if cam.read().kind != "wbgrid":
        raise Failed(f"{name}: expected wbgrid, got {cam.read().kind!r} ({cam.frame.path.name})")


def _read_wb_axis(cam, axis: str) -> int:
    for _ in range(2):
        val = wb_reading(cam, axis)
        if val is not None:
            return val
        time.sleep(0.4)
        cam.refresh("reread")
    raise Failed(f"WB {axis}: grid readout unreadable ({cam.frame.path.name})")


def _step_wb_axis(cam, axis: str, target: int, name: str) -> None:
    to_neg, to_pos = WB_AXES[axis][0], WB_AXES[axis][1]
    for _ in range(70):
        v = _read_wb_axis(cam, axis)
        if v == target:
            return
        cam.press(to_neg if target < v else to_pos)
        if cam.read().kind != "wbgrid":
            raise Failed(f"{name} {axis}: press left wbgrid ({cam.read().kind!r})")
    raise Failed(f"{name} {axis}: never reached {target}")


def run_wb_custom(a, run: Run, say) -> list[dict]:
    """Prove Custom 1..3 WB fine-tune A-B and G-M copies inside memory slot, always restoring live (ab0, gm0)."""
    model_name, section, slot_tab, expected = _validate_slot_and_expected(a, run)
    scan_dir = in_mode(a.scan, a.in_mode)
    cycle, model = load_scan(scan_dir)
    labels, kind = unblock_run.labels_of([WB_ROW])
    if kind != "dialog" or not labels:
        raise Failed(f"{WB_ROW}: expected carousel in {scan_dir.name}, got {kind!r}")
    presets = wb_custom_presets(labels)
    wanted = {safety.plain(x) for x in str(getattr(a, "presets", "") or "").split(",") if x.strip()}
    if wanted:
        presets = [(i, lab) for i, lab in presets if safety.plain(lab) in wanted]
    if not presets:
        raise Failed(f"{WB_ROW}: no Custom N presets matched in {labels}")
    if a.list:
        print(f"--wb-custom plan on {run.dir.name}: presets={presets}, slot={a.slot}")
        return []

    hdmi = eyes_from_config(run)
    written: list[dict] = []
    allowance = safety.allowance([memreg_run.MEMORY_ROW])
    ok = False
    with prover_session(run, hdmi, may_open={memreg_run.MEMORY_ROW}, expected=expected, end_why="wb custom finished") as s:
        start_cs = camset.read(s.start)
        _assert_slot_ready(start_cs, model_name, a.slot, section)

        with proofs_file(run, a.context, None) as out:
            for preset_idx, preset_label in presets:
                name = f"{WB_ROW} {preset_label}"
                _open_wb_grid(s.cam, cycle, model, preset_idx, labels, name)
                ab0 = _read_wb_axis(s.cam, "A-B")
                gm0 = _read_wb_axis(s.cam, "G-M")
                say(f"{name}: start (A-B={ab0}, G-M={gm0})")
                s.cam.press("enter")
                if s.cam.read().kind == "notice":
                    txt = live.text_of(s.cam)
                    live.leave_notice(s.cam)
                    raise Failed(f"{name}: notice on baseline preset select ({txt[:60]!r})")
                memreg_run.register_slot(s.cam, cycle, model, a.slot, say, allow=tuple(a.allow))
                preset_base_path = memreg_run.download(s.cam, s.link, hdmi, f"wb-{afreg_run.slug(preset_label)}-base")
                preset_base_cs = camset.read(preset_base_path)
                prev_mem_path, prev_mem_cs = preset_base_path, preset_base_cs
                preset_hexids: set[str] = set()
                at_baseline = True
                try:
                    for axis, orig in (("A-B", ab0), ("G-M", gm0)):
                        targets = [t for t in WB_PROBE_POINTS if t != orig] + [orig]
                        for target in targets:
                            _open_wb_grid(s.cam, cycle, model, preset_idx, labels, name)
                            at_baseline = False
                            _step_wb_axis(s.cam, axis, target, name)
                            s.cam.press("enter")
                            if s.cam.read().kind == "notice":
                                text_n = live.text_of(s.cam)
                                live.leave_notice(s.cam)
                                raise Failed(f"{name} {axis}: notice after OK ({text_n[:60]!r})")
                            if target == orig:
                                at_baseline = True
                            memreg_run.register_slot(s.cam, cycle, model, a.slot, say, allow=tuple(a.allow))
                            tag = f"wb-{afreg_run.slug(preset_label)}-{axis.lower()}-{target}"
                            cur_path = memreg_run.download(s.cam, s.link, hdmi, tag)
                            cur_cs = camset.read(cur_path)
                            set_chs = changes_of(camset.diff(prev_mem_cs, cur_cs, sections={section}))
                            say(f"  {preset_label} {axis}={target}: set_changes={set_chs}")
                            for ch in set_chs:
                                hexid = str(ch["key"]).split(":", 1)[1]
                                preset_hexids.add(hexid)
                                live_key = (
                                    f"global:{hexid}"
                                    if cur_cs.get(0, int(hexid, 16)) is not None
                                    else None
                                )
                                line = build_mirror_line(
                                    setting_name=f"{preset_label} {axis}",
                                    set_key=str(ch["key"]),
                                    before=ch["before"],
                                    after=ch["after"],
                                    slot=slot_tab,
                                    label=f"{preset_label} {axis} {target}",
                                    base_name=preset_base_path.name,
                                    diffed_with=prev_mem_path.name,
                                    dat_name=cur_path.name,
                                    allowance=allowance,
                                    live_key=live_key,
                                    context=a.context,
                                )
                                out.write(json.dumps(line) + "\n")
                                written.append(line)
                            out.flush()
                            prev_mem_path, prev_mem_cs = cur_path, cur_cs
                finally:
                    # Restore live Custom WB (ab0, gm0) unconditionally if left off-start, then return to shooting
                    close_screen(s.cam, s.link)
                    if not at_baseline:
                        _open_wb_grid(s.cam, cycle, model, preset_idx, labels, name)
                        cur_ab = _read_wb_axis(s.cam, "A-B")
                        cur_gm = _read_wb_axis(s.cam, "G-M")
                        if cur_ab != ab0 or cur_gm != gm0:
                            if cur_ab != ab0:
                                _step_wb_axis(s.cam, "A-B", ab0, name)
                            if cur_gm != gm0:
                                _step_wb_axis(s.cam, "G-M", gm0, name)
                            s.cam.press("enter")
                        else:
                            s.cam.press("menu")
                        close_screen(s.cam, s.link)

                memreg_run.register_slot(s.cam, cycle, model, a.slot, say, allow=tuple(a.allow))
                preset_check = memreg_run.download(
                    s.cam, s.link, hdmi, f"wb-{afreg_run.slug(preset_label)}-verify"
                )
                preset_check_cs = camset.read(preset_check)
                wb_left = [
                    ch for ch in changes_of(camset.diff(preset_base_cs, preset_check_cs, sections={section}))
                    if str(ch["key"]).split(":", 1)[1] in preset_hexids
                ]
                if wb_left:
                    raise Failed(f"{preset_label} restore mismatch after finally: {wb_left}")
        ok = True
    if not ok or not getattr(s, "restored", False):
        raise SystemExit(1)
    return written


def _resize_custom_box(
    cam,
    cycle,
    model,
    box: str,
    route: tuple,
    labels: list[str],
    axes: dict,
    clicks: int,
) -> None:
    """Open Custom box size editor, apply equal clicks to rear_l (width) and front (height), and keep OK."""
    sw = SimpleNamespace(cam=cam, box=box, r=route, cycle=cycle, model=model, labels=labels, axes=axes)
    boxsize_run.open_editor(sw)
    boxsize_run.turn(cam, box, "rear_l", clicks)
    boxsize_run.turn(cam, box, "front", clicks)
    boxsize_run.keep_size(cam, box)


def _reset_custom_box(cam, cycle, model, box: str, route: tuple, labels: list[str], axes: dict) -> None:
    sw = SimpleNamespace(cam=cam, box=box, r=route, cycle=cycle, model=model, labels=labels, axes=axes)
    boxsize_run.open_editor(sw)
    boxsize_run.press_reset(cam, box)
    boxsize_run.keep_size(cam, box)


def run_afreg_memory(a, run: Run, say) -> list[dict]:
    """Prove AF Area Registration status, Spot/Zone/Custom registered position & size copies in memory slot."""
    if not afreg_run.hold_allowed(a.allow):
        sys.exit(f'--allow "{afreg_run.FN_HOLD}" is required for --afreg-memory')
    model_name, section, slot_tab, expected = _validate_slot_and_expected(a, run)
    scan_dir = in_mode(a.scan, a.in_mode)
    cycle, model = load_scan(scan_dir)
    labels, kind = unblock_run.labels_of([afreg_run.ROW])
    if kind != "dialog" or not labels:
        raise Failed(f"{afreg_run.ROW}: expected carousel in {scan_dir.name}, got {kind!r}")
    axes_doc = read_json(AXES) if Path(AXES).is_file() else {}
    axes = {o: info for o, info in (axes_doc.get(afreg_run.ROW) or {}).items() if len(info.get("values") or ()) > 1}
    expanded = focus_extras_run.expand_focus_areas(labels, axes)
    spot_candidates = [lab for lab in expanded if re.match(r"^spot\b", lab, re.I)]
    spot_label = next(
        (lab for lab in spot_candidates if afreg_run.bare(lab) == "spotm"),
        spot_candidates[0] if spot_candidates else None,
    )
    zone_area = next((lab for lab in expanded if safety.plain(lab) == "zone"), None)
    custom_labels = custom_box_labels(labels, axes)
    areas = [x for x in (spot_label, zone_area, *custom_labels) if x is not None]
    if not areas:
        raise Failed(f"{afreg_run.ROW}: no Spot/Zone/Custom areas found to register")

    if a.list:
        print(f"--afreg-memory plan on {run.dir.name}: areas={areas}, resize={boxsize_run.set_allowed(a.allow)}, slot={a.slot}")
        return []

    hdmi = eyes_from_config(run)
    can_resize = boxsize_run.set_allowed(a.allow)
    can_reset = boxsize_run.reset_allowed(a.allow)
    written: list[dict] = []
    may_open = set(MAY_OPEN) | {memreg_run.MEMORY_ROW}
    allowance_fn = safety.allowance([memreg_run.MEMORY_ROW, afreg_run.FN_HOLD])
    allowance_resize = safety.allowance([memreg_run.MEMORY_ROW, afreg_run.FN_HOLD, boxsize_run.SET_WORD])
    ok = False
    with prover_session(run, hdmi, may_open=may_open, expected=expected, end_why="afreg memory finished") as s:
        start_cs = camset.read(s.start)
        _assert_slot_ready(start_cs, model_name, a.slot, section)
        afreg_run.prepare(s.cam, s.link, hdmi, run, cycle, model, None, True, True, s.start)

        memreg_run.register_slot(s.cam, cycle, model, a.slot, say, allow=tuple(a.allow))
        init_mem_path = memreg_run.download(s.cam, s.link, hdmi, "afreg-mem-init")
        init_mem_cs = camset.read(init_mem_path)
        summary_rows: list[dict] = []

        with proofs_file(run, a.context, None) as out:
            for area_label in areas:
                r = afreg_run.route(area_label, labels, axes)
                if r is None:
                    say(f"  skip {area_label!r}: no route")
                    continue
                is_custom = bool(re.fullmatch(r"custom\s*\d+", safety.plain(area_label)))
                is_zone = safety.plain(area_label) == "zone"
                slug_a = afreg_run.slug(area_label)

                # Choose and hold Fn once at starting geometry -> establishes per-area base and proves status flip
                afreg_run.choose_area(s.cam, run, cycle, model, labels, axes, r, None)
                memreg_run.download(s.cam, s.link, hdmi, f"afreg-live-pre-{slug_a}")
                afreg_run.ready_to_hold(s.cam, time.monotonic(), run=run)
                afreg_run.hold_fn(s.cam, run, None, allowed=True)
                time.sleep(afreg_run.MESSAGE_S)
                memreg_run.register_slot(s.cam, cycle, model, a.slot, say, allow=tuple(a.allow))
                base_path = memreg_run.download(s.cam, s.link, hdmi, f"afreg-{slug_a}-base")
                base_cs = camset.read(base_path)

                # Record status flip (unregistered -> registered) if seen vs initial registration
                status_chs = diff_set_non_twins(init_mem_cs, base_cs, section)
                for ch in status_chs:
                    if isinstance(ch["after"], int):
                        line = build_mirror_line(
                            setting_name=f"Registered AF area status ({area_label})",
                            set_key=ch["key"],
                            before=ch["before"],
                            after=ch["after"],
                            slot=slot_tab,
                            label=f"Registered ({area_label})",
                            base_name=init_mem_path.name,
                            dat_name=base_path.name,
                            allowance=allowance_fn,
                            index=ch["after"],
                            context=a.context,
                        )
                        out.write(json.dumps(line) + "\n")
                        written.append(line)

                moved_ok = False
                resized_ok = False
                moved_keys: set[str] = set()
                try:
                    afreg_run.ready_to_hold(s.cam, time.monotonic(), run=run)
                    framepos_run.press_moves(s.cam, [list(m) for m in MOVE_SEQ], [], [], run=run)
                    moved_ok = True
                    if is_custom and can_resize:
                        _resize_custom_box(s.cam, cycle, model, area_label, r, labels, axes, 1)
                        resized_ok = True
                    afreg_run.ready_to_hold(s.cam, time.monotonic(), run=run)
                    afreg_run.hold_fn(s.cam, run, None, allowed=True)
                    time.sleep(afreg_run.MESSAGE_S)
                    memreg_run.register_slot(s.cam, cycle, model, a.slot, say, allow=tuple(a.allow))
                    moved_path = memreg_run.download(s.cam, s.link, hdmi, f"afreg-{slug_a}-moved")
                    moved_cs = camset.read(moved_path)
                    area_chs = diff_set_non_twins(base_cs, moved_cs, section)
                    say(f"  {area_label} moved/resized: set_changes={area_chs}")
                    summary_rows.append({"area": area_label, "changes": area_chs})
                    for ch in area_chs:
                        moved_keys.add(str(ch["key"]))
                        idx_val = ch["after"] if (is_zone and isinstance(ch["after"], int)) else None
                        line = build_mirror_line(
                            setting_name=f"AF Area Reg memory ({area_label})",
                            set_key=str(ch["key"]),
                            before=ch["before"],
                            after=ch["after"],
                            slot=slot_tab,
                            label=f"{area_label} moved" if idx_val is None else zone_label(idx_val),
                            base_name=base_path.name,
                            dat_name=moved_path.name,
                            allowance=allowance_resize if resized_ok else allowance_fn,
                            index=idx_val,
                            context=a.context,
                        )
                        out.write(json.dumps(line) + "\n")
                        written.append(line)
                    out.flush()
                finally:
                    if resized_ok:
                        _resize_custom_box(s.cam, cycle, model, area_label, r, labels, axes, -1)
                    if moved_ok:
                        if resized_ok:
                            afreg_run.ready_to_hold(s.cam, time.monotonic(), run=run)
                        else:
                            afreg_run.choose_area(s.cam, run, cycle, model, labels, axes, r, None)
                        framepos_run.press_moves(s.cam, [list(m) for m in UNMOVE_SEQ], [], [], run=run)
                    afreg_run.ready_to_hold(s.cam, time.monotonic(), run=run)
                    afreg_run.hold_fn(s.cam, run, None, allowed=True)
                    time.sleep(afreg_run.MESSAGE_S)
                    memreg_run.register_slot(s.cam, cycle, model, a.slot, say, allow=tuple(a.allow))
                    back_path = memreg_run.download(s.cam, s.link, hdmi, f"afreg-{slug_a}-back")
                    back_cs = camset.read(back_path)
                    still_off = [ch for ch in diff_set_non_twins(base_cs, back_cs, section) if str(ch["key"]) in moved_keys]
                    if still_off and is_custom and can_reset:
                        _reset_custom_box(s.cam, cycle, model, area_label, r, labels, axes)
                        afreg_run.ready_to_hold(s.cam, time.monotonic(), run=run)
                        afreg_run.hold_fn(s.cam, run, None, allowed=True)
                        time.sleep(afreg_run.MESSAGE_S)
                        memreg_run.register_slot(s.cam, cycle, model, a.slot, say, allow=tuple(a.allow))
                        back_path = memreg_run.download(s.cam, s.link, hdmi, f"afreg-{slug_a}-reset-back")
                        back_cs = camset.read(back_path)
                        still_off = [ch for ch in diff_set_non_twins(base_cs, back_cs, section) if str(ch["key"]) in moved_keys]
                    if still_off:
                        raise Failed(f"{area_label}: failed to restore live place/size in slot {a.slot}: {still_off}")
                    # Update init_mem_cs snapshot for next area's status delta check
                    init_mem_path, init_mem_cs = back_path, back_cs
        write_json(run.dir / "afreg_memory.json", {"run": run.dir.name, "areas": summary_rows}, indent=2)
        ok = True
    if not ok or not getattr(s, "restored", False):
        raise SystemExit(1)
    return written


def _zone_current_key(index: dict | None, section: int) -> str:
    """Resolve current Zone position key in `set{section}` for the active camera."""
    for k, s in (index or {}).items():
        if k.startswith("set:") and s.get("name") in (framepos_run.ZONE_CURRENT_NAME, "Zone position (current)"):
            return f"set{section}:{k.split(':', 1)[1]}"
    return framepos_run.zone_current_key(index).replace("set1:", f"set{section}:", 1)


def zone_grid_mirror_lines(
    prev_cs,
    cur_cs,
    section: int,
    expected_code: int,
    want_name: str,
    slot_tab: str,
    prev_name: str,
    cur_name: str,
    allowance: str,
    context: str | None = None,
) -> list[dict]:
    """Build `registration mirror` proof lines for non-twin `set:` records matching `expected_code`."""
    lines: list[dict] = []
    for ch in diff_set_non_twins(prev_cs, cur_cs, section):
        after = ch.get("after")
        if isinstance(after, int) and after == expected_code:
            lines.append(
                build_mirror_line(
                    setting_name="AF Area Reg memory (Zone)",
                    set_key=str(ch["key"]),
                    before=ch["before"],
                    after=after,
                    slot=slot_tab,
                    label=want_name,
                    base_name=prev_name,
                    dat_name=cur_name,
                    allowance=allowance,
                    index=expected_code,
                    context=context,
                )
            )
    return lines


def run_afreg_zone_grid(a, run: Run, say) -> list[dict]:
    """Prove all 9 Zone 3x3 grid places in Registered AF Area memory slot records (`set:0x0f5f`/`0x0f61`/`0x0f63`)."""
    if not afreg_run.hold_allowed(a.allow):
        sys.exit(f'--allow "{afreg_run.FN_HOLD}" is required for --afreg-zone-grid')
    model_name, section, slot_tab, expected = _validate_slot_and_expected(a, run)
    zone_table = getattr(hand_tables.active(), "ZONE", ())
    if not zone_table:
        raise Failed("hand_tables.active().ZONE is empty")
    place_codes = {framepos_run.place_of(name): int(code) for code, name in zone_table}
    def_path = definitions.active(required=False)
    doc = read_json(def_path) if def_path and Path(def_path).exists() else {}
    index = {s["key"]: s for s in doc.get("settings") or ()}
    zone_cur = _zone_current_key(index, section)

    scan_dir = in_mode(a.scan, a.in_mode)
    cycle, model = load_scan(scan_dir)
    labels, kind = unblock_run.labels_of([afreg_run.ROW])
    if kind != "dialog" or not labels:
        raise Failed(f"{afreg_run.ROW}: expected carousel in {scan_dir.name}, got {kind!r}")
    axes_doc = read_json(AXES) if Path(AXES).is_file() else {}
    axes = {o: info for o, info in (axes_doc.get(afreg_run.ROW) or {}).items() if len(info.get("values") or ()) > 1}
    expanded = focus_extras_run.expand_focus_areas(labels, axes)
    zone_area = next((lab for lab in expanded if safety.plain(lab) == "zone"), None)
    if not zone_area:
        raise Failed(f"{afreg_run.ROW}: no Zone option found")
    r = afreg_run.route(zone_area, labels, axes)
    if r is None:
        raise Failed(f"{afreg_run.ROW}: no route for {zone_area!r}")

    if a.list:
        print(f"--afreg-zone-grid plan on {run.dir.name}: places={len(place_codes)}, slot={a.slot}, zone_cur={zone_cur}")
        return []

    hdmi = eyes_from_config(run)
    written: list[dict] = []
    rows_log: list[dict] = []
    may_open = set(MAY_OPEN) | {memreg_run.MEMORY_ROW}
    allowance_fn = safety.allowance([memreg_run.MEMORY_ROW, afreg_run.FN_HOLD])
    ok = False
    with prover_session(run, hdmi, may_open=may_open, expected=expected, end_why="afreg zone grid finished") as s:
        start_cs = camset.read(s.start)
        _assert_slot_ready(start_cs, model_name, a.slot, section)
        afreg_run.prepare(s.cam, s.link, hdmi, run, cycle, model, None, False, False, s.start)

        afreg_run.choose_area(s.cam, run, cycle, model, labels, axes, r, None)
        to_shooting(s.link, hdmi, "the shooting screen with Zone chosen")
        memreg_run.register_slot(s.cam, cycle, model, a.slot, say, allow=tuple(a.allow))
        start_path = memreg_run.download(s.cam, s.link, hdmi, "afreg-zone-start")
        cs0 = camset.read(start_path)
        start_code = held_value(cs0, zone_cur)
        place0 = framepos_run.code_place(start_code, zone_table)
        if place0 is None:
            raise Failed(f"the start download holds no zone place the table names ({zone_cur}, {start_path.name})")
        say(f"  afreg zone sweep: start place read from download ({start_path.name})")
        afreg_run.ready_to_hold(s.cam, time.monotonic(), run=run)

        done: list = []
        sent: list = []
        prev_path, prev_cs = start_path, cs0
        body_ok = False
        try:
            corner = framepos_run.corner_moves(place0)
            if corner:
                framepos_run.press_moves(s.cam, corner, sent, done, None, run)
            with proofs_file(run, a.context, None) as out:
                for k, (step, expected_place) in enumerate(framepos_run.sweep_route()):
                    if step:
                        framepos_run.press_moves(s.cam, [[step, 1]], sent, done, None, run)
                    expected_code = place_codes[expected_place]
                    want_name = framepos_run.place_name(expected_place, zone_table)
                    afreg_run.ready_to_hold(s.cam, time.monotonic(), run=run)
                    afreg_run.hold_fn(s.cam, run, None, allowed=True)
                    time.sleep(afreg_run.MESSAGE_S)
                    memreg_run.register_slot(s.cam, cycle, model, a.slot, say, allow=tuple(a.allow))
                    cur_path = memreg_run.download(s.cam, s.link, hdmi, f"afreg-zone-{framepos_run.slug(want_name)}")
                    cur_cs = camset.read(cur_path)
                    actual_code = held_value(cur_cs, zone_cur)
                    if actual_code != expected_code:
                        raise Failed(
                            f"zone place {k + 1}/9 ({want_name}): expected code {expected_code}, got {actual_code}"
                        )
                    lines = zone_grid_mirror_lines(
                        prev_cs,
                        cur_cs,
                        section,
                        expected_code,
                        want_name,
                        slot_tab,
                        prev_path.name,
                        cur_path.name,
                        allowance_fn,
                        context=a.context,
                    )
                    for ln in lines:
                        out.write(json.dumps(ln) + "\n")
                    out.flush()
                    written.extend(lines)
                    keys_written = [ln["key"] for ln in lines]
                    rows_log.append({"place": expected_code, "name": want_name, "dat": cur_path.name, "keys": keys_written})
                    say(f"  afreg zone {k + 1}/9: {want_name} (code {expected_code}), keys={keys_written}")
                    prev_path, prev_cs = cur_path, cur_cs
                    afreg_run.ready_to_hold(s.cam, time.monotonic(), run=run)
            body_ok = True
        finally:
            if done:
                if s.cam.read().kind != "shooting":
                    close_screen(s.cam, s.link)
                    to_shooting(s.link, hdmi, "putting Zone back")
                    afreg_run.ready_to_hold(s.cam, time.monotonic(), run=run)
                back = framepos_run.net_back(done)
                if back:
                    framepos_run.press_moves(s.cam, back, [], [], None, run)
                afreg_run.ready_to_hold(s.cam, time.monotonic(), run=run)
                afreg_run.hold_fn(s.cam, run, None, allowed=True)
                time.sleep(afreg_run.MESSAGE_S)
                memreg_run.register_slot(s.cam, cycle, model, a.slot, say, allow=tuple(a.allow))
                back_path = memreg_run.download(s.cam, s.link, hdmi, "afreg-zone-back")
                back_cs = camset.read(back_path)
                now_code = held_value(back_cs, zone_cur)
                now_place = framepos_run.code_place(now_code, zone_table)
                if now_code != start_code and now_place is not None:
                    fixed = framepos_run.zone_back_presses(now_place, place0, framepos_run.KEY_MAPS[0])
                    if fixed:
                        afreg_run.ready_to_hold(s.cam, time.monotonic(), run=run)
                        framepos_run.press_moves(s.cam, fixed, [], [], None, run)
                        afreg_run.ready_to_hold(s.cam, time.monotonic(), run=run)
                        afreg_run.hold_fn(s.cam, run, None, allowed=True)
                        time.sleep(afreg_run.MESSAGE_S)
                        memreg_run.register_slot(s.cam, cycle, model, a.slot, say, allow=tuple(a.allow))
                        back_path = memreg_run.download(s.cam, s.link, hdmi, "afreg-zone-back2")
                        back_cs = camset.read(back_path)
                        now_code = held_value(back_cs, zone_cur)
                if now_code != start_code:
                    say(f"  afreg zone put-back mismatch ({back_path.name})")
                    if body_ok:
                        raise Failed(f"afreg zone put-back did not match start position ({back_path.name})")
                else:
                    say(f"  afreg zone put-back matched start position ({back_path.name})")
        write_json(run.dir / "afreg_zone_grid.json", {"run": run.dir.name, "places": rows_log}, indent=2)
        ok = True
    if not ok or not getattr(s, "restored", False):
        raise SystemExit(1)
    return written


def build_parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--box-defaults", action="store_true", help="prove Custom 1..3 default box size copies in slot")
    ap.add_argument("--finder-rate", action="store_true", help="prove Finder Frame Rate live and memory slot copy")
    ap.add_argument("--wb-custom", action="store_true", help="prove White Balance Custom 1..3 A-B / G-M slot copies")
    ap.add_argument("--afreg-memory", action="store_true", help="prove Spot/Zone/Custom registered place/size/status copies")
    ap.add_argument(
        "--afreg-zone-grid",
        action="store_true",
        help="prove all 9 Zone 3x3 grid positions in Registered AF Area memory slot records (set:0x0f5f/0x0f61/0x0f63)",
    )
    ap.add_argument("--presets", default=None, help="comma-separated WB Custom presets to probe (default: all)")
    ap.add_argument("--slot", default="1", help="filled memory slot name (default: 1)")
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
    if not (a.box_defaults or a.finder_rate or a.wb_custom or a.afreg_memory or a.afreg_zone_grid):
        ap.error("specify at least one of --box-defaults, --finder-rate, --wb-custom, --afreg-memory, or --afreg-zone-grid")
    allowed_or_exit(a.allow)
    notes_named_or_exit(a.info_ok, [ASPECT_ROW, FINDER_RATE_ROW, WB_ROW, afreg_run.ROW, boxsize_run.SET_WORD])
    if not memreg_run.memory_allowed(a.allow):
        sys.exit(f'--allow "{memreg_run.MEMORY_ROW}" is required')
    if (a.afreg_memory or a.afreg_zone_grid) and not afreg_run.hold_allowed(a.allow):
        flag = "--afreg-zone-grid" if a.afreg_zone_grid else "--afreg-memory"
        sys.exit(f'--allow "{afreg_run.FN_HOLD}" is required for {flag}')
    mode_count = sum(bool(x) for x in (a.box_defaults, a.finder_rate, a.wb_custom, a.afreg_memory, a.afreg_zone_grid))
    default_run = (
        "kit2_mem_box_defaults" if a.box_defaults
        else "kit2_mem_finder_rate" if a.finder_rate
        else "kit2_mem_wb_custom" if a.wb_custom
        else "kit2_mem_afreg" if a.afreg_memory
        else "kit2_mem_afreg_zone"
    ) if mode_count == 1 else RUN
    run = Run(a.run or default_run)
    slots = _profile_slots(run)
    if a.slot not in slots:
        sys.exit(f"unknown --slot {a.slot!r}; choose from {', '.join(slots)}")
    unseen = memreg_run.slot_unseen(a.slot, camera=run.root.name, slots=slots)
    if unseen:
        sys.exit(unseen)
    if not a.list and mark_proof_run(run.dir, f"kit/provers/memreg_extras_run.py --run {run.dir.name}"):
        print(f"{run.dir.name} marked as a proof run alongside {MAIN_RUN}", flush=True)
    say = lambda msg: print(msg, flush=True)
    if a.box_defaults:
        run_box_defaults(a, run, say)
    if a.finder_rate:
        run_finder_rate(a, run, say)
    if a.wb_custom:
        run_wb_custom(a, run, say)
    if a.afreg_memory:
        run_afreg_memory(a, run, say)
    if a.afreg_zone_grid:
        run_afreg_zone_grid(a, run, say)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

# SPDX-License-Identifier: MIT
"""Batch unattended grey-out blocker sweeper across harvested leads and known Sony blocker families."""
from __future__ import annotations

import argparse
import copy
import json
import os
import re
import subprocess
import sys
from pathlib import Path
from typing import Any

_KIT_DIR = Path(__file__).resolve().parents[1]
_PROVERS_DIR = Path(__file__).resolve().parent
if str(_KIT_DIR) not in sys.path:
    sys.path.insert(0, str(_KIT_DIR))
if str(_PROVERS_DIR) not in sys.path:
    sys.path.insert(1, str(_PROVERS_DIR))

from camkit import ROOT, definitions, jsonl, match, paths, safety, slow_states  # noqa: E402
from camkit.runs import MAIN_RUN, Run, mark_proof_run  # noqa: E402
import greyrow_run  # noqa: E402
from runner import (  # noqa: E402
    AUTO as AUTO_ENTRY,
    EXIT_RESTORE_BY_HAND,
    EXIT_UNRESTORED,
    LATEST_SCAN,
    add_allow_argument,
    add_audio_argument,
    add_in_argument,
    allowed_or_exit,
    current_eyes,
    latest_scan,
    read_json,
    scan_arg,
    scan_mode,
    write_json,
)
from tools import grey_harvest  # noqa: E402

RUN = "kit2_grey_sweep"
OSD_EYES = frozenset({"osd", "osd-all"})
_MODE_ALIAS = {
    "p": ("P", "Program Auto"),
    "programauto": ("P", "Program Auto"),
    "a": ("A", "Aperture Priority"),
    "aperturepriority": ("A", "Aperture Priority"),
    "s": ("S", "Shutter Priority"),
    "shutterpriority": ("S", "Shutter Priority"),
    "m": ("M", "Manual Exposure"),
    "manualexposure": ("M", "Manual Exposure"),
    "auto": ("Auto", AUTO_ENTRY),
    "intelligentauto": ("Auto", AUTO_ENTRY),
}
SHOOT_MODE_TARGETS: tuple[tuple[str, ...], ...] = (
    ("ISO",),
    ("Exposure Comp.",),
    ("Metering Mode",),
    ("White Balance",),
    ("Priority Set in AWB",),
    ("D-Range Optimizer",),
    ("Creative Look",),
    ("Picture Profile",),
    ("AF Lvl for Crossing",),
    ("Switch V/H AF Area",),
    ("Subject Recog in AF",),
    ("High ISO NR",),
)

# Model-agnostic blocker -> target row families (paths matched against active camera scan/definition).
KNOWN_SWEEP_FAMILIES: tuple[tuple[str, tuple[str, ...], tuple[tuple[str, ...], ...]], ...] = (
    ("Stills", ("Shutter Type",), (("Pre-Capture Settings", "Pre-Capture"), ("Long Exposure NR",))),
    ("Stills", ("JPEG/HEIF Switch",), (("HLG Still Image",),)),
    (
        "Any",
        ("Log Shooting Setting", "Log Shooting"),
        (
            ("Select LUT",),
            ("Display LUT",),
            ("Log Shooting Setting", "Color Gamut"),
            ("Log Shooting Setting", "Embed LUT File"),
            ("Gamma Display Assist",),
            ("Picture Profile",),
            ("Creative Look",),
            ("D-Range Optimizer",),
        ),
    ),
    (
        "Any",
        ("Exposure Ctrl Type",),
        (
            ("Auto/Manual Swt. Set.", "Av Auto/Manual Switch"),
            ("Auto/Manual Swt. Set.", "Tv Auto/Manual Switch"),
            ("Auto/Manual Swt. Set.", "ISO Auto/Manual Set"),
        ),
    ),
    (
        "Any",
        ("Recognition Target",),
        (
            ("Face Priority in Mul...",),
            ("Right/Left Eye Select",),
            ("Regist. Face Priority",),
            ("Soft Skin Effect",),
        ),
    ),
    ("Stills", ("Drive Mode",), (("Long Exposure NR",), ("Pre-Capture Settings", "Pre-Capture"))),
    (
        "Any",
        ("Auto Framing Settings", "Auto Framing"),
        (
            ("Auto Framing Settings", "Framing Oper. Mode"),
            ("Auto Framing Settings", "Framing Tracking Speed"),
            ("Auto Framing Settings", "Crop Level"),
            ("Auto Framing Settings", "Movie Rec/Streaming"),
            ("Auto Framing Settings", "HDMI Output"),
        ),
    ),
    ("Any", ("SteadyShot Adjust.",), (("Focal Length",),)),
    ("Any", ("Touch Operation",), (("Framing Stabilizer",),)),
    ("Any", ("Proxy Settings", "Proxy File Format"), (("Proxy Settings", "Proxy Rec. Settings"),)),
    ("Any", ("Marker Display",), (("Grid Line Display",), ("Grid Line Type",))),
    ("Stills", ("Gamma Display Assist",), (("Display LUT",),)),
    ("Any", ("Picture Profile",), (("D-Range Optimizer",), ("Creative Look",))),
    ("Stills", ("HLG Still Image",), (("Picture Profile",), ("Creative Look",), ("D-Range Optimizer",))),
    ("Any", ("Anti-flicker Set.", "Var. Shutter"), (("Anti-flicker Set.", "Var. Shutter Set."),)),
    (
        "Any",
        ("HDMI Info. Display",),
        (
            ("Aspect Marker Level",),
            ("Aspect Marker Disp.", "Aspect Marker Level"),
            ("Touch Panel Settings", "Shooting Screen", "Touch Func. in Shooting"),
        ),
    ),
    (
        "Any",
        ("HDMI Output Settings", "Rec. Media dur HDMI Output"),
        (("HDMI Output Settings", "4K Output Set. (HDMI Only)"), ("HDMI Output Settings", "Output Resolution")),
    ),
    ("Any", ("HDMI Output Settings", "Time Code Output"), (("HDMI Output Settings", "REC Control"),)),
    ("Movie", ("File Format",), (("4K angle of view Priority",),)),
    ("Movie", ("Movie Settings", "Rec Frame Rate"), (("4K angle of view Priority",),)),
    (
        "Any",
        ("Focus Mode",),
        (
            ("Priority Set in AF-S",),
            ("Priority Set in AF-C",),
            ("AF Lvl for Crossing",),
            ("Focus Area",),
            ("Subject Recog in AF",),
            ("Full Time DMF",),
            ("Focus Area Limit",),
        ),
    ),
    (
        "Any",
        ("Picture Profile", "PP1", "Gamma"),
        (
            ("Picture Profile", "PP1", "Black Gamma", "Range"),
            ("Picture Profile", "PP1", "Black Gamma", "Level"),
            ("Picture Profile", "PP1", "Knee"),
        ),
    ),
    (
        "Any",
        ("Picture Profile", "PP1", "Knee", "Mode"),
        (
            ("Picture Profile", "PP1", "Knee", "Auto Set"),
            ("Picture Profile", "PP1", "Knee", "Manual Set"),
        ),
    ),
    (
        "Stills",
        ("Image Quality Settings", "File Format"),
        (
            ("Color Space",),
            ("HLG Still Image",),
            ("Soft Skin Effect",),
            ("Zoom Range",),
        ),
    ),
    ("S&Q", ("S&Q Settings", "Frame Rate Settings", "Frame Rate"), (("Zoom Range",),)),
    (
        "Stills",
        ("Rec. Media Settings", "Recording Media"),
        (
            ("Rec. Media Settings", "Auto Switch Media Card"),
            ("Color Space",),
            ("HLG Still Image",),
            ("Soft Skin Effect",),
        ),
    ),
)

KNOWN_OPTION_SWEEP_FAMILIES: tuple[tuple[str, tuple[str, ...], tuple[tuple[str, ...], ...]], ...] = (
    ("Any", ("Picture Profile", "PP1", "Gamma"), (("Picture Profile", "PP1", "Color Mode"),)),
)


def _norm_key(path: list[str] | tuple[str, ...]) -> tuple[str, ...]:
    return tuple(match.key(str(x)) for x in path if str(x).strip())


def _plain_key(path: list[str] | tuple[str, ...]) -> tuple[str, ...]:
    return tuple(safety.plain(str(x)) for x in path if str(x).strip())


def _resolve_scan_dir(run_root: Path, scan_name: str, in_mode_name: str, eyes: str | None) -> tuple[Path | None, str]:
    eff_eyes = "osd" if eyes == "osd-all" else (eyes if eyes in ("hdmi", "osd") else current_eyes())
    if scan_name and scan_name != LATEST_SCAN:
        p = Path(scan_name)
        cand = p if p.is_absolute() else (run_root / p)
        return (cand if cand.is_dir() else None), cand.name
    found = latest_scan(in_mode_name, root=run_root, eyes=eff_eyes)
    if found is not None:
        return found, found.name
    return None, "kit2_page_scan"


def _menu_modes_for(doc: dict | None) -> dict[str, set[str]]:
    menus = ((doc or {}).get("camera") or {}).get("menus") or ()
    return {
        str(m["name"]): {str(x) for x in (m.get("modes") or ())}
        for m in menus
        if isinstance(m, dict) and m.get("name")
    }


def _collect_mode_rows_and_mapped(
    scan_dir_path: Path | None,
    doc: dict | None,
    in_mode_name: str,
    run_root: Path | None,
) -> tuple[dict[tuple[str, ...], list[str]], set[tuple[str, ...]], dict[tuple[str, ...], list[str]]]:
    """Return `(known_paths, mapped_targets, options_by_row)` available in `in_mode_name`."""
    top_rows: set[str] = set()
    known_paths: dict[tuple[str, ...], list[str]] = {}
    options_by_row: dict[tuple[str, ...], list[str]] = {}

    if scan_dir_path is not None and (scan_dir_path / "model.json").is_file():
        try:
            pages = json.loads((scan_dir_path / "model.json").read_text(encoding="utf-8"))
            for page in pages or ():
                for row in page.get("rows") or ():
                    lbl = str(row.get("label") or "").strip()
                    if lbl:
                        top_rows.add(match.key(lbl))
                        k = _norm_key([lbl])
                        known_paths.setdefault(k, [lbl])
        except (OSError, ValueError):
            pass

    if run_root is not None and run_root.is_dir():
        map_files = [run_root / "kit2_pass1" / "map_all.json", *sorted(run_root.glob("*/map*.json"), key=lambda p: p.as_posix())]
        for mp in map_files:
            if not mp.is_file():
                continue
            try:
                mdoc = json.loads(mp.read_text(encoding="utf-8"))
            except (OSError, ValueError):
                continue
            for r in mdoc.get("rows") or ():
                rpath = [str(x).strip() for x in (r.get("path") or ()) if str(x).strip()]
                if not rpath:
                    continue
                if top_rows and match.key(rpath[0]) not in top_rows:
                    continue
                for k_end in range(2, len(rpath)):
                    known_paths.setdefault(_norm_key(rpath[:k_end]), rpath[:k_end])
                rk = _norm_key(rpath)
                known_paths.setdefault(rk, rpath)
                if r.get("kind") == "dialog" or rk not in options_by_row:
                    opts = greyrow_run._extract_map_options(r)
                    if opts:
                        options_by_row[rk] = opts

    if run_root is not None and run_root.is_dir():
        tables_path = run_root / "kit2_tables" / "tables.json"
        if tables_path.is_file():
            try:
                tdoc = json.loads(tables_path.read_text(encoding="utf-8"))
            except (OSError, ValueError):
                tdoc = {}
            for tk, t in (tdoc or {}).items():
                if not isinstance(t, dict):
                    continue
                if t.get("screen", "table") != "table" or t.get("commit", "ok") != "ok":
                    continue
                tpath = [str(x).strip() for x in (t.get("path") or [tk]) if str(x).strip()]
                if not tpath:
                    continue
                if top_rows and match.key(tpath[0]) not in top_rows:
                    continue
                cells = t.get("cells") or ()
                try:
                    cnames = match.walked_cell_names(t)
                except Exception:
                    continue
                for cell_doc, cname in zip(cells, cnames, strict=True):
                    base_n = cname.split(" @", 1)[0]
                    row_part = match.clean(base_n.split(" / ", 1)[0]).strip()
                    if not row_part:
                        continue
                    rpath = [*tpath, row_part]
                    rk = _norm_key(rpath)
                    known_paths.setdefault(rk, rpath)
                    dedup_opts: list[str] = []
                    seen_opt: set[str] = set()
                    for o in cell_doc.get("options") or ():
                        lab = match.clean(o.get("label") or "")
                        ok = match.key(lab)
                        if lab and ok and ok not in seen_opt:
                            seen_opt.add(ok)
                            dedup_opts.append(lab)
                    if dedup_opts and rk not in options_by_row:
                        options_by_row[rk] = dedup_opts

    menu_modes = _menu_modes_for(doc)
    mapped_targets: set[tuple[str, ...]] = set()
    settings = (doc or {}).get("settings") or ()
    doc_tier = definitions.doc_evidence_tier(doc) if doc else "camera_proved"

    # Group definition values preserving primary settings (without " / ") first
    primary_vals: dict[tuple[str, ...], list[str]] = {}
    fallback_vals: dict[tuple[str, ...], list[str]] = {}
    for st in settings:
        row = [str(x).strip() for x in (st.get("row") or ()) if str(x).strip()]
        if not row:
            continue
        rk = _norm_key(row)
        p = st.get("proved")
        is_unv = ((p.get("evidence_tier") if isinstance(p, dict) else None) or doc_tier) == "unverified"
        has_mode_rule = any(
            st.get(f) for f in ("inactive_rules", "grey_in")
        ) or (not is_unv and bool(st.get("inactive_when")))
        if not has_mode_rule and isinstance(st.get("inactive_if"), dict):
            fam = st["inactive_if"].get("family")
            has_mode_rule = not fam or in_mode_name in fam
        if has_mode_rule:
            mapped_targets.add(rk)
        rmenus = st.get("row_menus")
        if isinstance(rmenus, list) and menu_modes:
            served = {m for name in rmenus for m in menu_modes.get(name, ())}
            if served and in_mode_name not in served:
                continue
        if st.get("row_mode") and st["row_mode"] != in_mode_name and not top_rows:
            continue
        if top_rows and match.key(row[0]) not in top_rows:
            continue
        for k_end in range(2, len(row)):
            known_paths.setdefault(_norm_key(row[:k_end]), row[:k_end])
        known_paths.setdefault(rk, row)
        if st.get("values"):
            bucket = primary_vals if " / " not in str(st.get("name") or "") else fallback_vals
            seen = {match.key(x) for x in bucket.setdefault(rk, [])}
            for _, lab in st.get("values") or ():
                slab = str(lab).strip()
                if slab and match.key(slab) not in seen:
                    bucket[rk].append(slab)
                    seen.add(match.key(slab))

    for rk, vals in primary_vals.items():
        if rk not in options_by_row and vals:
            options_by_row[rk] = vals
    for rk, vals in fallback_vals.items():
        if rk not in options_by_row and vals:
            options_by_row[rk] = vals

    # Extract immediate child labels for submenu radio rows (e.g. Recognition Target > Auto/Human/...) if no value list exists
    for pk, _ppath in list(known_paths.items()):
        if pk in options_by_row:
            continue
        children: list[str] = []
        seen_c: set[str] = set()
        for ck, cp in known_paths.items():
            if len(cp) > len(pk) and ck[:len(pk)] == pk:
                seg = cp[len(pk)]
                if match.key(seg) not in seen_c:
                    seen_c.add(match.key(seg))
                    children.append(seg)
        if len(children) >= 2:
            options_by_row[pk] = children

    return known_paths, mapped_targets, options_by_row


def _sub_run_name(run_prefix: str, mode_name: str, blocker: list[str]) -> str:
    mode_slug = re.sub(r"[^a-z0-9]+", "", mode_name.lower()) or "mode"
    blocker_slug = re.sub(r"[^a-z0-9]+", "_", " ".join(blocker).lower()).strip("_") or "blocker"
    return f"{run_prefix}_{mode_slug}_{blocker_slug}"


def build_sweep_jobs(
    camera: str,
    run_root: Path,
    *,
    in_mode_name: str = "Stills",
    scan_name: str = LATEST_SCAN,
    eyes: str | None = None,
    harvest_path: Path | None = None,
    run_name: str = RUN,
    allow: list[str] | tuple[str, ...] = (),
    limit: int = 0,
    blockers: list[str] | tuple[str, ...] = (),
    use_known_families: bool = True,
    force: bool = False,
    hdmi: str | None = None,
    shoot_modes: list[str] | tuple[str, ...] = (),
    allow_audio: bool = False,
) -> dict[str, Any]:
    """Build prioritized safe grey-out sweep jobs and cross-mode look rows for one camera/mode."""
    in_mode_name = scan_mode(in_mode_name)
    allow_list = list(allow or ())
    never_open_allows = [w for w in allow_list if w != AUTO_ENTRY]
    auto_allowed = AUTO_ENTRY in allow_list
    eff_eyes = eyes if eyes in ("hdmi", "osd", "osd-all") else current_eyes()
    scan_dir_path, resolved_scan_name = _resolve_scan_dir(run_root, scan_name, in_mode_name, eff_eyes)
    def_file = definitions.path(camera)
    doc = definitions.load_public(def_file) if def_file.is_file() else None
    live_mode_key = ((doc or {}).get("camera") or {}).get("live_mode", {}).get("key")

    if harvest_path is not None and harvest_path.is_file():
        harvest_doc = read_json(harvest_path)
    elif (run_root / "grey_harvest.json").is_file() and harvest_path is None:
        harvest_doc = read_json(run_root / "grey_harvest.json")
    else:
        harvest_doc = grey_harvest.harvest(run_root, definition=doc, allowed=tuple(never_open_allows))

    known_paths, mapped_targets, options_by_row = _collect_mode_rows_and_mapped(
        scan_dir_path, doc, in_mode_name, run_root
    )
    option_mapped_targets = {
        _norm_key(st["row"])
        for st in ((doc or {}).get("settings") or ())
        if isinstance(st, dict) and st.get("row") and st.get("option_inactive")
    }
    blocker_filter = {_plain_key([x.strip() for x in b.split(" > ") if x.strip()]) for b in (blockers or ()) if b.strip()}

    # Index candidates by folded blocker path: combine harvested sweep_plan + active camera Known Families
    grouped: dict[tuple[str, ...], dict[str, Any]] = {}

    def _add_candidate(blocker_path: list[str], target_paths: list[list[str]], *,
                       source: str, opts: list[str] = (), blocker_key: str | None = None) -> None:
        bk_norm = _norm_key(blocker_path)
        bk_plain = _plain_key(blocker_path)
        canon_blocker = known_paths.get(bk_norm, list(blocker_path))
        entry = grouped.setdefault(
            bk_plain,
            {
                "blocker": canon_blocker,
                "blocker_key": blocker_key,
                "targets": {},
                "sources": set(),
                "options": list(opts),
            },
        )
        if blocker_key and not entry["blocker_key"]:
            entry["blocker_key"] = blocker_key
        if not entry["options"] and opts:
            entry["options"] = list(opts)
        for tp in target_paths:
            tk_norm = _norm_key(tp)
            tk_plain = _plain_key(tp)
            if not tk_norm or tk_plain == bk_plain:
                continue
            if not force and tk_norm in mapped_targets:
                continue
            if known_paths and tk_norm not in known_paths:
                continue
            entry["targets"].setdefault(tk_plain, known_paths.get(tk_norm, list(tp)))
        entry["sources"].add(source)

    for item in harvest_doc.get("sweep_plan") or ():
        if item.get("mode") not in (in_mode_name, "Any"):
            continue
        bpath = list(item.get("blocker") or ())
        targets = list(item.get("targets") or ())
        if bpath and targets:
            _add_candidate(
                bpath,
                targets,
                source="harvest:" + ",".join(item.get("sources") or ("obs",)),
                opts=list(item.get("options") or ()),
                blocker_key=item.get("blocker_key"),
            )

    if use_known_families:
        for scope, btuple, target_tuples in KNOWN_SWEEP_FAMILIES:
            if scope not in ("Any", in_mode_name):
                continue
            b_list = list(btuple)
            if _norm_key(b_list) not in known_paths:
                continue
            matched_targets = [
                known_paths[_norm_key(list(tt))]
                for tt in target_tuples
                if _norm_key(list(tt)) in known_paths
            ]
            if matched_targets:
                _add_candidate(b_list, matched_targets, source="known_family")

    scheduled: list[dict[str, Any]] = []
    skipped: list[dict[str, Any]] = []

    ordered_items = sorted(
        grouped.values(),
        key=lambda e: (
            0 if any(s.startswith("harvest:") for s in e["sources"]) else 1,
            " > ".join(e["blocker"]),
        ),
    )
    for entry in ordered_items:
        bpath = entry["blocker"]
        bk_plain = _plain_key(bpath)
        if blocker_filter and bk_plain not in blocker_filter:
            continue
        targets = [entry["targets"][k] for k in sorted(entry["targets"])]
        if not targets:
            continue
        refused = grey_harvest.blocker_refused(
            bpath,
            allowed=tuple(never_open_allows),
            live_mode_key=live_mode_key,
            blocker_key=entry.get("blocker_key"),
        )
        if refused:
            skipped.append({"blocker": bpath, "targets": targets, "reason": refused})
            continue
        need_osd = grey_harvest.requires_osd_blocker(bpath)
        if need_osd and eff_eyes not in OSD_EYES:
            skipped.append({
                "blocker": bpath,
                "targets": targets,
                "reason": "requires --eyes osd (blocker changes HDMI output/signal)",
            })
            continue
        raw_opts = options_by_row.get(_norm_key(bpath)) or entry.get("options") or []
        opts = [o for o in raw_opts if not slow_states.sets_state(doc, bpath, o)]
        if len(opts) < 2 and bk_plain not in blocker_filter:
            skipped.append({
                "blocker": bpath,
                "targets": targets,
                "reason": "fewer than 2 safe options in definition or crawl maps",
            })
            continue
        sub_run = _sub_run_name(run_name, in_mode_name, bpath)
        sum_path = run_root / sub_run / "sweep_summary.json"
        if sum_path.is_file() and not force:
            rerun_undecoded = False
            if (doc or {}).get("settings"):
                try:
                    prev_sum = json.loads(sum_path.read_text(encoding="utf-8"))
                    rerun_undecoded = (
                        prev_sum.get("decoded_rules", 0) == 0
                        and bool(prev_sum.get("undecoded_blockers"))
                    )
                except (OSError, ValueError):
                    pass
            if not rerun_undecoded:
                skipped.append({
                    "blocker": bpath,
                    "targets": targets,
                    "reason": f"already swept ({sub_run}/sweep_summary.json exists); pass --force to re-run",
                })
                continue
        scheduled.append({
            "blocker": bpath,
            "targets": targets,
            "options": list(opts),
            "requires_osd": need_osd,
            "sources": sorted(entry["sources"]),
            "sub_run": sub_run,
        })

    if limit > 0:
        scheduled = scheduled[:limit]

    option_scheduled: list[dict[str, Any]] = []
    if use_known_families:
        for scope, btuple, target_tuples in KNOWN_OPTION_SWEEP_FAMILIES:
            if scope not in ("Any", in_mode_name):
                continue
            b_list = list(btuple)
            if _norm_key(b_list) not in known_paths:
                continue
            canon_blocker = known_paths[_norm_key(b_list)]
            bk_plain = _plain_key(canon_blocker)
            if blocker_filter and bk_plain not in blocker_filter:
                continue
            targets: list[list[str]] = []
            for tt in target_tuples:
                tk = _norm_key(list(tt))
                if tk not in known_paths:
                    continue
                if not force and tk in option_mapped_targets:
                    continue
                targets.append(known_paths[tk])
            if not targets:
                continue
            refused = grey_harvest.blocker_refused(
                canon_blocker,
                allowed=tuple(never_open_allows),
                live_mode_key=live_mode_key,
            )
            if refused:
                skipped.append({"blocker": canon_blocker, "targets": targets, "reason": refused})
                continue
            need_osd = grey_harvest.requires_osd_blocker(canon_blocker)
            if need_osd and eff_eyes not in OSD_EYES:
                skipped.append({
                    "blocker": canon_blocker,
                    "targets": targets,
                    "reason": "requires --eyes osd (blocker changes HDMI output/signal)",
                })
                continue
            raw_opts = options_by_row.get(_norm_key(canon_blocker)) or []
            opts = [o for o in raw_opts if not slow_states.sets_state(doc, canon_blocker, o)]
            if len(opts) < 2 and bk_plain not in blocker_filter:
                skipped.append({
                    "blocker": canon_blocker,
                    "targets": targets,
                    "reason": "fewer than 2 safe options for option-level sweep",
                })
                continue
            sub_run = f"{_sub_run_name(run_name, in_mode_name, canon_blocker)}_options"
            if (run_root / sub_run / "sweep_summary.json").is_file() and not force:
                skipped.append({
                    "blocker": canon_blocker,
                    "targets": targets,
                    "reason": f"already swept ({sub_run}/sweep_summary.json exists); pass --force to re-run",
                })
                continue
            option_scheduled.append({
                "blocker": canon_blocker,
                "targets": targets,
                "options": list(opts),
                "requires_osd": need_osd,
                "sources": ["known_option_family"],
                "sub_run": sub_run,
                "option_looks": True,
            })

    if limit > 0:
        option_scheduled = option_scheduled[:limit]

    mode_slug = re.sub(r"[^a-z0-9]+", "", in_mode_name.lower()) or "mode"
    cross_mode_run = f"{run_name}_{mode_slug}_cross_mode"
    cm_looked: set[tuple[str, ...]] = set()
    if not force:
        cm_greyrows = run_root / cross_mode_run / "greyrows.jsonl"
        if cm_greyrows.is_file():
            for row in jsonl.read(cm_greyrows, bad="skip"):
                if isinstance(row, dict) and row.get("path"):
                    cm_looked.add(_norm_key(list(row["path"])))
    cross_mode_rows: list[list[str]] = []
    seen_cm: set[tuple[str, ...]] = set()
    for cm in harvest_doc.get("cross_mode_leads") or ():
        if cm.get("already_mapped") and not force:
            continue
        if in_mode_name not in (cm.get("grey_modes") or ()):
            continue
        cpath = list(cm.get("path") or ())
        ck = _norm_key(cpath)
        if not ck or ck in seen_cm or ck in cm_looked:
            continue
        if known_paths and ck not in known_paths:
            continue
        if safety.path_refused(cpath, allowed=tuple(never_open_allows), allow_audio=allow_audio):
            continue
        seen_cm.add(ck)
        cross_mode_rows.append(known_paths.get(ck, cpath))

    shoot_mode_entries: list[dict[str, str]] = []
    shoot_mode_rows: list[list[str]] = []
    if shoot_modes:
        mode_slug = re.sub(r"[^a-z0-9]+", "", in_mode_name.lower()) or "mode"
        seen_sm: set[str] = set()
        for tok in shoot_modes:
            key = re.sub(r"[^a-z0-9]+", "", str(tok or "").lower())
            mapped = _MODE_ALIAS.get(key)
            if not mapped:
                continue
            to_tok, mode_label = mapped
            if to_tok in seen_sm:
                continue
            seen_sm.add(to_tok)
            if to_tok == "Auto" and not auto_allowed:
                skipped.append({
                    "blocker": ["Shoot Mode", mode_label],
                    "targets": [],
                    "reason": f"requires explicit --allow {AUTO_ENTRY!r} (never auto-granted)",
                })
                continue
            sub = f"{run_name}_{mode_slug}_shoot_{to_tok.lower()}"
            if (run_root / sub / "greyrows.jsonl").is_file() and not force:
                skipped.append({
                    "blocker": ["Shoot Mode", mode_label],
                    "targets": [],
                    "reason": f"already swept ({sub}/greyrows.jsonl exists); pass --force to re-run",
                })
                continue
            shoot_mode_entries.append({"to": to_tok, "label": mode_label, "sub_run": sub})

        seen_sr: set[tuple[str, ...]] = set()
        for r in [*SHOOT_MODE_TARGETS, *[tuple(x) for x in cross_mode_rows]]:
            rlist = list(r)
            rk = _norm_key(rlist)
            if not rk or rk in seen_sr:
                continue
            if known_paths and rk not in known_paths:
                continue
            if not force and rk in mapped_targets:
                continue
            canon = known_paths.get(rk, rlist)
            if safety.path_refused(canon, allowed=tuple(never_open_allows), allow_audio=allow_audio):
                continue
            if grey_harvest.blocker_refused(canon, allowed=tuple(never_open_allows)):
                continue
            seen_sr.add(rk)
            shoot_mode_rows.append(canon)

    mode_slug = re.sub(r"[^a-z0-9]+", "", in_mode_name.lower()) or "mode"
    return {
        "camera": camera,
        "mode": in_mode_name,
        "scan": resolved_scan_name,
        "eyes": eff_eyes,
        "hdmi": hdmi or ("in" if eff_eyes == "hdmi" else None),
        "run": run_name,
        "harvest_path": str(harvest_path) if harvest_path else str(run_root / "grey_harvest.json"),
        "scheduled": scheduled,
        "option_scheduled": option_scheduled,
        "shoot_modes": shoot_mode_entries,
        "shoot_mode_rows": shoot_mode_rows,
        "skipped": skipped,
        "cross_mode_run": cross_mode_run,
        "cross_mode_rows": cross_mode_rows,
    }


def _dedupe_dicts(items: list[dict]) -> list[dict]:
    """Return dict entries in first-seen order without structural duplicates."""
    out: list[dict] = []
    seen: set[str] = set()
    for item in items:
        sig = json.dumps(item, sort_keys=True, ensure_ascii=False)
        if sig not in seen:
            seen.add(sig)
            out.append(copy.deepcopy(item))
    return out


def _merge_grey_fix_entries(dst: dict[str, dict], key: str, entry: dict) -> None:
    """Merge a per-run `GREY_RULES` entry `entry` into `dst[key]` without dropping prior clauses or modes."""
    cur = dst.get(key)
    if not isinstance(cur, dict):
        dst[key] = copy.deepcopy(entry)
        return
    if "name" in entry and not cur.get("name"):
        cur["name"] = entry["name"]
    if isinstance(entry.get("grey_in"), list):
        prev = list(cur.get("grey_in") or ()) if isinstance(cur.get("grey_in"), list) else []
        for mode in entry["grey_in"]:
            if mode not in prev:
                prev.append(mode)
        cur["grey_in"] = prev
    for list_field in ("inactive_rules", "option_inactive"):
        if isinstance(entry.get(list_field), list):
            prev = list(cur.get(list_field) or ()) if isinstance(cur.get(list_field), list) else []
            cur[list_field] = _dedupe_dicts([*prev, *entry[list_field]])
    for scalar_field in ("inactive_when", "inactive_if"):
        if scalar_field in entry and (scalar_field not in cur or cur[scalar_field] is None):
            cur[scalar_field] = copy.deepcopy(entry[scalar_field])


def aggregate_draft_rules(run_root: Path, run_name: str, mode_name: str, scheduled_or_prefix: str | None = None) -> dict[str, Any]:
    """Combine sub-run `draft_grey_rules.json` files and cross-mode help looks into one summary."""
    prefix = f"{run_name}_"
    combined_fixes: dict[str, dict] = {}
    combined_looks: dict[str, dict] = {}
    combined_unmatched: dict[str, dict] = {}
    combined_undecoded: dict[str, dict] = {}
    combined_unverified: dict[str, dict] = {}
    combined_problems: dict[str, list[str]] = {}
    cross_mode_evidence: list[dict[str, Any]] = []

    if run_root.is_dir():
        for d in sorted((p for p in run_root.iterdir() if p.is_dir() and p.name.startswith(prefix)), key=lambda p: p.name):
            draft_f = d / "draft_grey_rules.json"
            if draft_f.is_file():
                try:
                    sub = json.loads(draft_f.read_text(encoding="utf-8"))
                except (OSError, ValueError):
                    continue
                for k, v in (sub.get("GREY_RULES") or {}).items():
                    if isinstance(v, dict):
                        _merge_grey_fix_entries(combined_fixes, k, v)
                ev_part = sub.get("evidence") or {}
                for k, v in (ev_part.get("GREY_RULES") or {}).items():
                    if isinstance(v, dict) and isinstance(v.get("looks"), list):
                        prev_ev = combined_looks.setdefault(k, {"looks": []})
                        prev_looks = list(prev_ev.get("looks") or ())
                        prev_ev["looks"] = _dedupe_dicts([*prev_looks, *v["looks"]])
                    elif k not in combined_looks:
                        combined_looks[k] = copy.deepcopy(v)
                for k, v in (sub.get("unmatched_targets") or {}).items():
                    combined_unmatched[k] = v
                for k, v in (sub.get("undecoded_blockers") or {}).items():
                    combined_undecoded[k] = v
                for k, v in (sub.get("unverified_candidates") or {}).items():
                    combined_unverified[k] = v
                for k, v in (sub.get("problems") or {}).items():
                    combined_problems[k] = v
            if d.name.endswith("_cross_mode") and (d / "greyrows.jsonl").is_file():
                for idx, ln in enumerate(jsonl.read(d / "greyrows.jsonl", bad="skip"), 1):
                    if ln.get("outcome") in greyrow_run.GREY_OUTCOMES and "shoot mode" in str(
                        (ln.get("help") or {}).get("text") or ""
                    ).lower():
                        cross_mode_evidence.append({
                            "path": ln.get("path"),
                            "look": {
                                "run": d.name,
                                "line": idx,
                                "mode": ln.get("mode") or mode_name,
                                "drawn": "grey",
                                "kit_set": ["mode"],
                                "help": "shoot mode",
                            },
                        })

    out = {
        "mode": mode_name,
        "run": run_name,
        "GREY_RULES": combined_fixes,
        "evidence": {"GREY_RULES": combined_looks},
        "unmatched_targets": combined_unmatched,
        "undecoded_blockers": combined_undecoded,
        "unverified_candidates": combined_unverified,
        "problems": combined_problems,
        "cross_mode_shoot_mode_looks": cross_mode_evidence,
    }
    return out


def format_plan_lines(plan: dict[str, Any]) -> list[str]:
    lines = [
        f"grey_sweep ({plan['camera']}, mode={plan['mode']}, scan={plan['scan']}, eyes={plan['eyes']}):",
        f"  scheduled blocker sweeps: {len(plan['scheduled'])}",
    ]
    for i, job in enumerate(plan["scheduled"], 1):
        osd_tag = " [OSD]" if job["requires_osd"] else ""
        tlist = ", ".join(" > ".join(t) for t in job["targets"])
        lines.append(
            f"  {i:2d}. {' > '.join(job['blocker'])}{osd_tag} -> {len(job['targets'])} target(s) [{tlist}] "
            f"(run={job['sub_run']})"
        )
    if plan.get("option_scheduled"):
        lines.append(f"  scheduled option-level sweeps: {len(plan['option_scheduled'])}")
        for i, job in enumerate(plan["option_scheduled"], 1):
            osd_tag = " [OSD]" if job["requires_osd"] else ""
            tlist = ", ".join(" > ".join(t) for t in job["targets"])
            lines.append(
                f"  opt-{i:02d}. {' > '.join(job['blocker'])}{osd_tag} -> {len(job['targets'])} target(s) "
                f"[{tlist}] (run={job['sub_run']})"
            )
    if plan.get("shoot_modes") and plan.get("shoot_mode_rows"):
        modes_s = ", ".join(m["to"] for m in plan["shoot_modes"])
        lines.append(f"  shoot-mode sweeps ({modes_s} -> {len(plan['shoot_mode_rows'])} row(s)):")
        for r in plan["shoot_mode_rows"]:
            lines.append(f"      - {' > '.join(r)}")
    if plan["cross_mode_rows"]:
        lines.append(f"  cross-mode Help looks ({len(plan['cross_mode_rows'])} rows -> {plan['cross_mode_run']}):")
        for r in plan["cross_mode_rows"]:
            lines.append(f"      - {' > '.join(r)}")
    if plan["skipped"]:
        lines.append(f"  skipped ({len(plan['skipped'])}):")
        for sk in plan["skipped"]:
            lines.append(f"      - {' > '.join(sk['blocker'])}: {sk['reason']}")
    return lines


def build_parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--scan", default=LATEST_SCAN, type=scan_arg,
                    help="page scan to use (default: latest scan in --in mode)")
    add_in_argument(ap)
    ap.add_argument("--eyes", choices=("hdmi", "osd", "osd-all"), default=None,
                    help="override eyes ('osd' enables HDMI-signal-affecting blocker sweeps)")
    ap.add_argument("--hdmi", choices=("in", "out"), default=None,
                    help="explicit physical HDMI socket state to pass through to greyrow_run.py --sweep")
    ap.add_argument("--harvest", type=Path, default=None,
                    help="path to grey_harvest.json (default: runs/<camera>/grey_harvest.json or live offline harvest)")
    ap.add_argument("--run", default=RUN, help=f"output umbrella run folder/prefix (default: {RUN})")
    ap.add_argument("--limit", type=int, default=0, help="run at most N blocker sweeps")
    ap.add_argument("--blocker", action="append", default=[],
                    help="only sweep this blocker row (' > ' separated, repeatable)")
    ap.add_argument("--no-known-families", action="store_true",
                    help="only sweep blockers harvested from prior runs (skip generic known families)")
    ap.add_argument("--force", action="store_true",
                    help="re-run sweeps even when sweep_summary.json exists or targets are already mapped")
    ap.add_argument("--shoot-modes", default=None, metavar="M1,M2,...",
                    help="Stills shoot modes to sweep via mode_switch.py --to (e.g. P,A,S,M or P,A,S,M,Auto with --allow 'Intelligent Auto')")
    ap.add_argument("--list", action="store_true", help="print planned/skipped sweeps without opening camera link")
    add_allow_argument(ap)
    add_audio_argument(ap)
    return ap


def main(argv: list[str] | None = None) -> int:
    ap = build_parser()
    a = ap.parse_args(argv)
    allow_list = list(a.allow or ())
    auto_allowed = AUTO_ENTRY in allow_list
    never_open_allows = [w for w in allow_list if w != AUTO_ENTRY]
    if never_open_allows:
        allowed_or_exit(never_open_allows)
    shoot_modes = [x.strip() for x in a.shoot_modes.split(",") if x.strip()] if a.shoot_modes else []
    if shoot_modes:
        if scan_mode(a.in_mode) != "Stills":
            sys.exit("--shoot-modes runs in Stills mode only")
        for tok in shoot_modes:
            key = re.sub(r"[^a-z0-9]+", "", tok.lower())
            mapped = _MODE_ALIAS.get(key)
            if not mapped:
                sys.exit(f"--shoot-modes: unknown shoot mode {tok!r} (choose P, A, S, M, Auto)")
            if mapped[0] == "Auto" and not auto_allowed:
                sys.exit(f"--shoot-modes Auto requires explicit --allow {AUTO_ENTRY!r} (never auto-granted)")
    run_root = paths.run_root()
    camera = run_root.name

    plan = build_sweep_jobs(
        camera,
        run_root,
        in_mode_name=a.in_mode,
        scan_name=a.scan,
        eyes=a.eyes,
        harvest_path=a.harvest,
        run_name=a.run,
        allow=allow_list,
        limit=a.limit,
        blockers=a.blocker,
        use_known_families=not a.no_known_families,
        force=a.force,
        hdmi=a.hdmi,
        shoot_modes=shoot_modes,
        allow_audio=bool(a.allow_audio),
    )
    print("\n".join(format_plan_lines(plan)), flush=True)
    if a.list:
        return 0

    run = Run(a.run)
    if mark_proof_run(run.dir, f"kit/provers/grey_sweep_run.py --in {plan['mode']} --run {run.dir.name}"):
        print(f"{run.dir.name} marked alongside {MAIN_RUN}", flush=True)

    stop_file = run.dir / "STOP"
    if stop_file.exists():
        print(f"grey_sweep_run: STOP file exists at {paths.shown(stop_file)}", flush=True)
        return 1

    env = dict(os.environ)
    env["PYTHONUTF8"] = "1"
    env[paths.ENV] = camera
    if plan["eyes"] in OSD_EYES:
        env["CAMSET_EYES"] = "osd"
    elif plan["eyes"] == "hdmi":
        env["CAMSET_EYES"] = "hdmi"

    greyrow_script = str(ROOT / "kit" / "provers" / "greyrow_run.py")
    mode_switch_script = str(ROOT / "kit" / "provers" / "mode_switch.py")
    allow_args = [arg for w in never_open_allows for arg in ("--allow", w)]
    audio_args = ["--allow-audio"] if a.allow_audio else []

    if plan["cross_mode_rows"] and not a.blocker and not shoot_modes:
        if stop_file.exists():
            print(f"grey_sweep_run: stopped by {paths.shown(stop_file)}", flush=True)
            return 1
        cm_cmd = [
            sys.executable,
            "-u",
            greyrow_script,
            "--in",
            plan["mode"],
            "--scan",
            plan["scan"],
            "--run",
            plan["cross_mode_run"],
            "--context",
            f"{plan['mode']} cross-mode check",
            *allow_args,
            *audio_args,
        ]
        for rpath in plan["cross_mode_rows"]:
            cm_cmd.extend(["--row", " > ".join(rpath)])
        rc = subprocess.run(cm_cmd, cwd=ROOT, env=env, check=False).returncode
        if rc != 0:
            return rc

    if not shoot_modes:
        for job in plan["scheduled"]:
            if run.stop_requested() or stop_file.exists():
                print(f"grey_sweep_run: stopped by {paths.shown(stop_file)}", flush=True)
                return 1
            cmd = [
                sys.executable,
                "-u",
                greyrow_script,
                "--in",
                plan["mode"],
                "--scan",
                plan["scan"],
                "--sweep",
                " > ".join(job["blocker"]),
                "--run",
                job["sub_run"],
                *allow_args,
                *audio_args,
            ]
            if plan["hdmi"]:
                cmd.extend(["--hdmi", plan["hdmi"]])
            for tpath in job["targets"]:
                cmd.extend(["--row", " > ".join(tpath)])
            rc = subprocess.run(cmd, cwd=ROOT, env=env, check=False).returncode
            if rc == EXIT_UNRESTORED or rc != 0:
                return rc

        for job in plan.get("option_scheduled") or ():
            if run.stop_requested() or stop_file.exists():
                print(f"grey_sweep_run: stopped by {paths.shown(stop_file)}", flush=True)
                return 1
            cmd = [
                sys.executable,
                "-u",
                greyrow_script,
                "--option-looks",
                "--in",
                plan["mode"],
                "--scan",
                plan["scan"],
                "--sweep",
                " > ".join(job["blocker"]),
                "--run",
                job["sub_run"],
                *allow_args,
                *audio_args,
            ]
            if plan["hdmi"]:
                cmd.extend(["--hdmi", plan["hdmi"]])
            for tpath in job["targets"]:
                cmd.extend(["--row", " > ".join(tpath)])
            rc = subprocess.run(cmd, cwd=ROOT, env=env, check=False).returncode
            if rc == EXIT_UNRESTORED or rc != 0:
                return rc

    if plan.get("shoot_modes") and plan.get("shoot_mode_rows"):
        for sm in plan["shoot_modes"]:
            if run.stop_requested() or stop_file.exists():
                print(f"grey_sweep_run: stopped by {paths.shown(stop_file)}", flush=True)
                return 1
            to_tok = sm["to"]
            target_scan = plan["scan"]
            if to_tok == "Auto":
                auto_scan_dir = latest_scan("Stills", root=run_root, eyes=plan["eyes"], auto=True)
                if auto_scan_dir is None:
                    sys.exit("grey_sweep_run: no Intelligent Auto page scan found (run kit/page_scan.py after --to Auto)")
                target_scan = auto_scan_dir.name
            ms_run = f"{a.run}_ms_{to_tok.lower()}"
            ms_cmd = [
                sys.executable,
                "-u",
                mode_switch_script,
                "--to",
                to_tok,
                "--keep",
                "--in",
                plan["mode"],
                "--scan",
                plan["scan"],
                "--run",
                ms_run,
                *audio_args,
            ]
            if to_tok == "Auto":
                ms_cmd.extend(["--allow", AUTO_ENTRY])
            rc = subprocess.run(ms_cmd, cwd=ROOT, env=env, check=False).returncode
            if rc != 0:
                return rc
            rc = 0
            try:
                look_cmd = [
                    sys.executable,
                    "-u",
                    greyrow_script,
                    "--look",
                    "--in",
                    plan["mode"],
                    "--scan",
                    target_scan,
                    "--run",
                    sm["sub_run"],
                    "--context",
                    f"Shoot Mode {sm['label']}",
                    *allow_args,
                    *audio_args,
                ]
                for rpath in plan["shoot_mode_rows"]:
                    look_cmd.extend(["--row", " > ".join(rpath)])
                rc = subprocess.run(look_cmd, cwd=ROOT, env=env, check=False).returncode
            finally:
                restore_cmd = [sys.executable, "-u", mode_switch_script, "--restore", "--run", ms_run]
                restore_rc = (
                    rc
                    if rc == EXIT_RESTORE_BY_HAND
                    else subprocess.run(restore_cmd, cwd=ROOT, env=env, check=False).returncode
                )
            if restore_rc != 0:
                return restore_rc
            if rc != 0:
                return rc

    aggregated = aggregate_draft_rules(run_root, a.run, plan["mode"])
    write_json(run.dir / "draft_grey_rules.json", aggregated, indent=1)
    print(
        f"wrote {paths.shown(run.dir / 'draft_grey_rules.json')}: "
        f"{len(aggregated['GREY_RULES'])} draft rule setting(s), "
        f"{len(aggregated['unmatched_targets'])} unmatched, "
        f"{len(aggregated['cross_mode_shoot_mode_looks'])} cross-mode shoot-mode look(s)",
        flush=True,
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())

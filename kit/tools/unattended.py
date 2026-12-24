"""Unified unattended mapping runner (CLI-only, chain-delegated).

Plans safe unattended menu mapping stages for a camera, renders and validates a
``kit/tools/chain.py`` TOML manifest, and delegates execution to ``chain.py`` so
every step shares Camset's restore-at-end and STOP-file guarantees.

Examples:
    .venv/bin/python kit/tools/unattended.py --plan
    .venv/bin/python kit/tools/unattended.py --plan --json
    .venv/bin/python kit/tools/unattended.py --dry --allow "Camera Set. Memory" --custom-sub
    .venv/bin/python kit/tools/unattended.py --write-chain runs/ILCE-7M5_fw2.00/kit2_unattended/chain.toml
"""
from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Any

_TOOLS_DIR = Path(__file__).resolve().parent
_KIT_DIR = _TOOLS_DIR.parent
if str(_KIT_DIR) not in sys.path:
    sys.path.insert(0, str(_KIT_DIR))

from camkit import (  # noqa: E402
    ROOT,
    atomic,
    camset,
    coverage as ledger,
    datafiles,
    definitions,
    first_open,
    frames,
    jsonl,
    link as cam_link,
    match,
    not_by_file,
    paths,
    provenance,
    runs,
    safety,
)
import tomllib  # noqa: E402
import runner  # noqa: E402

try:
    from tools import chain  # noqa: E402
except ImportError:  # direct script execution (`python kit/tools/unattended.py`)
    import chain  # type: ignore[no-redef]  # noqa: E402


STAGES = (
    "preflight",
    "calibrate",
    "page_scan",
    "crawl",
    "axis_walk",
    "table_walk",
    "pass2",
    "prove_tables",
    "disp",
    "filter",
    "shootmode",
    "focus_last_left",
    "focus_magnifier",
    "enlarge_screen",
    "afreg",
    "framepos",
    "boxsize",
    "memreg",
    "memreg_shutter",
    "memreg_aperture",
    "memreg_box_defaults",
    "memreg_finder_rate",
    "memreg_wb_custom",
    "memreg_afreg",
    "customshoot",
    "mymenu",
    "pp_reset",
    "unlock_prove",
    "grey_harvest",
    "grey_sweep",
    "grey_sweep_modes",
    "report",
)

SCAN_DEFAULTS = {
    "Stills": "kit2_page_scan",
    "Movie": "kit2_page_scan_movie",
    "S&Q": "kit2_page_scan_sq",
}

CRAWL_DEFAULTS = {
    "Stills": "kit2_crawl",
    "Movie": "kit2_crawl_movie",
    "S&Q": "kit2_crawl_sq",
}

DEFAULT_MODE_SLOTS = {
    "Stills": ((1, "1"), (2, "2"), (3, "3")),
    "Movie": ((4, "Movie 1"), (5, "Movie 2"), (6, "Movie 3")),
    "S&Q": ((7, "S&Q 1"), (8, "S&Q 2"), (9, "S&Q 3")),
}
MODE_SLOTS = DEFAULT_MODE_SLOTS

MEMORY_ROW = "Camera Set. Memory"
CUSTOMSHOOT_ROW = "Reg. Custom Shoot Set"
FOCUS_MAGNIFIER_ROW = "Focus Magnifier"
ENLARGE_SCREEN_ROW = "Enlarge Screen"
AFREG_ALLOW = "Fn hold on the shooting screen"
FOCUS_AREA_SET_ALLOW = "Focus Area's SET"
CUSTOM_BOX_RESET_ALLOW = "Custom box Reset"
MYMENU_ALLOW = "Add Item"
PP_RESET_ALLOW = safety.PROFILE_RESET
AUTO_ALLOW = runner.AUTO


def resolve_camera(camera_arg: str | None) -> tuple[str, Path]:
    """Return `(camera_key, run_root)` from `--camera` or the active Camset camera."""
    if camera_arg:
        key = paths.checked(camera_arg, "--camera")
        return key, paths.run_root(key)
    root = paths.run_root()
    return root.name, root


def select_stages(
    stages: list[str] | tuple[str, ...] | None = None,
    skip: list[str] | tuple[str, ...] | None = None,
    start_from: str | None = None,
) -> list[str]:
    """Resolve the ordered list of stages after applying `--stages`, `--from`, and `--skip`."""
    valid = set(STAGES)
    for label, seq in (("--stages", stages), ("--skip", skip)):
        bad = [s for s in (seq or ()) if s not in valid]
        if bad:
            raise ValueError(f"{label}: unknown stage {bad[0]!r}; choose from {', '.join(STAGES)}")
    if start_from is not None and start_from not in valid:
        raise ValueError(f"--from: unknown stage {start_from!r}; choose from {', '.join(STAGES)}")

    wanted = set(stages) if stages else set(STAGES)
    selected = [s for s in STAGES if s in wanted]
    if start_from is not None:
        start_idx = STAGES.index(start_from)
        tail = set(STAGES[start_idx:])
        selected = [s for s in selected if s in tail]
    if skip:
        skipped = set(skip)
        selected = [s for s in selected if s not in skipped]
    return selected


def detect_scan(
    run_root: Path,
    in_mode: str,
    scan_arg: str = runner.LATEST_SCAN,
    eyes: str | None = None,
) -> tuple[str | None, str]:
    """Return `(ready_scan_name_or_None, target_scan_name)` for `in_mode`."""
    scan_eyes = "osd" if eyes == "osd-all" else (eyes if eyes in runner.EYES else runner.current_eyes())
    if scan_arg and scan_arg != runner.LATEST_SCAN:
        p = Path(scan_arg)
        cand = p if p.is_absolute() else run_root / p
        ready = (
            (cand / "scan_rekeyed.json").is_file()
            and (cand / "model.json").is_file()
            and runner.scan_unready(cand) is None
        )
        return (cand.name if ready else None), cand.name

    found = runner.latest_scan(in_mode, root=run_root, eyes=scan_eyes)
    if found is not None:
        return found.name, found.name
    return None, SCAN_DEFAULTS[in_mode]


def latest_dat_file(run_root: Path) -> Path | None:
    """Return the newest existing CAMSET `.DAT` download under `run_root`, or None."""
    newest = provenance.newest_start(run_root)
    if newest is not None and newest.is_file():
        return newest
    for entry in reversed(provenance.entries(run_root)):
        if entry.get("kind") == "ftp":
            continue
        rel = entry.get("path")
        if not isinstance(rel, str) or not rel:
            continue
        cand = Path(run_root) / rel
        if cand.is_file() and cand.suffix.upper() == ".DAT":
            return cand
    if not Path(run_root).is_dir():
        return None
    dats = [p for p in Path(run_root).glob("*/dat/*.DAT") if p.is_file()]
    if not dats:
        return None
    return max(dats, key=lambda p: (p.stat().st_mtime, p.name))


def _parse_memory_modes(cam_data: dict[str, Any] | None) -> dict[str, tuple[tuple[int, str], ...]] | None:
    """Parse `camera_*.json`'s `memory_sets.modes` into `{mode: ((section, slot_name), ...)}`."""
    if not isinstance(cam_data, dict):
        return None
    modes = (cam_data.get("memory_sets") or {}).get("modes")
    if not isinstance(modes, dict) or not modes:
        return None
    out: dict[str, tuple[tuple[int, str], ...]] = {}
    for mode_name, secs in modes.items():
        if not isinstance(secs, (list, tuple)) or not secs:
            continue
        entries = []
        for idx, sec in enumerate(secs, 1):
            label = str(idx) if mode_name == "Stills" else f"{mode_name} {idx}"
            entries.append((int(sec), label))
        if entries:
            out[str(mode_name)] = tuple(entries)
    return out or None


def mode_slots_for(
    camera: str | None = None,
    model: str | None = None,
    camera_files=None,
) -> dict[str, tuple[tuple[int, str], ...]]:
    """Return `{mode: ((section, slot_name), ...)}` from `camera_*.json` / definition metadata, else defaults."""
    target_model = model or (camera.split("_fw")[0] if isinstance(camera, str) and "_fw" in camera else None)

    if camera_files is not None:
        for path in camera_files:
            p = Path(path)
            if not p.is_file():
                continue
            try:
                cam_doc = json.loads(p.read_text(encoding="utf-8"))
            except (OSError, ValueError):
                continue
            doc_model = cam_doc.get("model")
            stem_match = bool(camera and p.stem == f"camera_{camera}")
            model_match = bool(target_model and doc_model == target_model)
            if stem_match or model_match or (not camera and not target_model):
                parsed = _parse_memory_modes(cam_doc)
                if parsed:
                    return parsed
        return dict(DEFAULT_MODE_SLOTS)

    if camera:
        try:
            cam_path = definitions.camera_file(camera)
            if cam_path.is_file():
                parsed = _parse_memory_modes(json.loads(cam_path.read_text(encoding="utf-8")))
                if parsed:
                    return parsed
        except (SystemExit, ValueError, OSError):
            pass
        try:
            def_path = definitions.path(camera)
            if def_path.is_file():
                parsed = _parse_memory_modes((definitions.load_public(def_path) or {}).get("camera"))
                if parsed:
                    return parsed
        except (SystemExit, ValueError, OSError):
            pass

    if target_model:
        for p in camset.CAMERA_FILES:
            if not p.is_file():
                continue
            try:
                cam_doc = json.loads(p.read_text(encoding="utf-8"))
            except (OSError, ValueError):
                continue
            if cam_doc.get("model") == target_model:
                parsed = _parse_memory_modes(cam_doc)
                if parsed:
                    return parsed

    return dict(DEFAULT_MODE_SLOTS)


def detect_filled_slots(
    run_root: Path,
    in_mode: str,
    dat_file: Path | None = None,
    camera_files=None,
    camera: str | None = None,
) -> tuple[list[str], Path | None]:
    """Detect all filled memory slots matching `in_mode`, returning `([slot_names], dat_path)`."""
    dat_path = Path(dat_file) if dat_file is not None else latest_dat_file(run_root)
    if dat_path is None or not dat_path.is_file():
        return [], None
    try:
        cs = camset.read(dat_path)
    except (OSError, ValueError):
        return [], dat_path
    filled = set(not_by_file.filled_sections(cs, camera_files=camera_files))
    slots_by_mode = mode_slots_for(
        camera=camera or Path(run_root).name,
        model=cs.model,
        camera_files=camera_files,
    )
    slots = [slot_name for section, slot_name in slots_by_mode.get(in_mode, ()) if section in filled]
    return slots, dat_path


def detect_filled_slot(
    run_root: Path,
    in_mode: str,
    dat_file: Path | None = None,
    camera_files=None,
    camera: str | None = None,
) -> tuple[str | None, Path | None]:
    """Detect the first filled memory slot matching `in_mode`, returning `(slot_name, dat_path)`."""
    slots, dat_path = detect_filled_slots(
        run_root,
        in_mode,
        dat_file=dat_file,
        camera_files=camera_files,
        camera=camera,
    )
    return (slots[0] if slots else None), dat_path


def _memreg_slot_args(filled_slots: list[str], filled_slot: str) -> tuple[list[str], str]:
    """Return `(cli_args, title_label)` using `--slots` when multiple filled slots exist, else `--slot`."""
    if len(filled_slots) > 1:
        return ["--slots", ",".join(filled_slots)], f"slots {', '.join(filled_slots)}"
    return ["--slot", filled_slot], f"slot {filled_slot}"


def has_allow(allow_list: list[str] | tuple[str, ...] | None, target: str) -> bool:
    """True only when `allow_list` explicitly includes `target` (never auto-granted)."""
    return bool(allow_list) and safety.named(target, list(allow_list))


def _has_custom_box_table(camera: str) -> bool:
    """Return True when `camera` hand tables define `FRAME_TRAVEL['Custom']`."""
    try:
        from writer import hand_tables
        return bool((hand_tables.load(camera, evidence=False).FRAME_TRAVEL or {}).get("Custom"))
    except Exception:
        return False


def chain_rel_path(path: str | Path, run_root: Path) -> str:
    """Format a path for `chain.py` TOML without ever emitting a leading ``runs/`` prefix."""
    p = Path(path)
    run_resolved = Path(run_root).resolve()
    if p.is_absolute():
        resolved = p.resolve()
        try:
            return resolved.relative_to(run_resolved).as_posix()
        except ValueError:
            return resolved.as_posix()
    if p.parts[:1] == ("runs",):
        if len(p.parts) >= 2 and p.parts[1] == Path(run_root).name:
            return Path(*p.parts[2:]).as_posix() if len(p.parts) > 2 else "."
        resolved = (ROOT / p).resolve()
        try:
            return resolved.relative_to(run_resolved).as_posix()
        except ValueError:
            return resolved.as_posix()
    return p.as_posix()


def _decorate_step(
    step: dict[str, Any],
    *,
    stage: str,
    index: int,
    run_name: str,
    step_limit: int,
    logs: bool,
    continue_on_error: bool,
) -> dict[str, Any]:
    out = dict(step)
    if logs and "log" not in out:
        slug = re.sub(r"[^a-z0-9]+", "_", step["title"].lower()).strip("_") or "step"
        out["log"] = f"{run_name}/{index:02d}_{stage}_{slug}.log"
    if step_limit > 0 and "stop" in out and "limit" not in out:
        out["limit"] = int(step_limit)
    if continue_on_error and "upload" not in out:
        out["go_on_after_error"] = True
    return out


def _norm_row(path: list[str] | tuple[str, ...]) -> tuple[str, ...]:
    return tuple(match.key(str(x)) for x in (path or ()) if str(x).strip())


def _load_public_def(camera: str) -> dict[str, Any]:
    def_path = definitions.path(camera)
    if not def_path.is_file():
        return {}
    try:
        return definitions.load_public(def_path) or {}
    except (OSError, ValueError):
        return {}


def _proof_has_completed(run_dir: Path, row_prefix: list[str] | tuple[str, ...] | None = None) -> bool:
    attempts_f = run_dir / "attempts.jsonl"
    proofs_f = run_dir / "proofs.jsonl"
    if not proofs_f.is_file():
        return False
    complete = (
        {
            a.get("attempt")
            for a in jsonl.read(attempts_f, bad="skip")
            if isinstance(a, dict) and a.get("complete") and a.get("attempt")
        }
        if attempts_f.is_file()
        else set()
    )
    want = _norm_row(list(row_prefix or ()))
    for r in jsonl.read(proofs_f, bad="skip"):
        if not isinstance(r, dict):
            continue
        if r.get("attempt") and r["attempt"] not in complete:
            continue
        if r.get("applied") is False:
            continue
        if not want or _norm_row(r.get("path") or ())[:len(want)] == want:
            return True
    return False


def _same_table_label(a: str, b: str) -> bool:
    ka, kb = match.key(a), match.key(b)
    if ka and ka == kb:
        return True
    ta = sorted(match.key(w) for w in str(a or "").split() if match.key(w))
    tb = sorted(match.key(w) for w in str(b or "").split() if match.key(w))
    return bool(ta and ta == tb)


def _pending_table_jobs_count(run_root: Path, doc: dict[str, Any] | None = None) -> int:
    tables_file = run_root / "kit2_tables" / "tables.json"
    if not tables_file.is_file():
        return 0
    try:
        from proving.jobs import job_key, planned, proof_key
        from proving.tables import sample_pickers, table_jobs

        jobs = sample_pickers(table_jobs(tables_path=tables_file))
    except paths.NoCamera:
        return 0
    if not jobs:
        return 0
    pass2_dir = run_root / "kit2_pass2"
    proof_dirs = [pass2_dir]
    for mark in sorted(run_root.glob(f"*/{runs.PROOF_RUN}"), key=lambda p: p.as_posix()):
        if mark.parent not in proof_dirs:
            proof_dirs.append(mark.parent)
    done_labels: dict[Any, list[str]] = {}
    for pdir in proof_dirs:
        pf = pdir / "proofs.jsonl"
        if not pf.is_file():
            continue
        af = pdir / "attempts.jsonl"
        complete = (
            {
                a.get("attempt")
                for a in jsonl.read(af, bad="skip")
                if isinstance(a, dict) and a.get("complete") and a.get("attempt")
            }
            if af.is_file()
            else set()
        )
        for r in jsonl.read(pf, bad="skip"):
            if not isinstance(r, dict) or r.get("kind") != "table":
                continue
            if r.get("attempt") and r["attempt"] not in complete:
                continue
            if isinstance(r.get("label"), str):
                done_labels.setdefault(proof_key(r), []).append(r["label"])
    failed = (
        {proof_key(r) for r in jsonl.read(pass2_dir / "failures.jsonl", bad="skip") if isinstance(r, dict)}
        if (pass2_dir / "failures.jsonl").is_file()
        else set()
    )
    pending = 0
    for j in jobs:
        jk = job_key(j)
        had = done_labels.get(jk, [])
        if jk in failed and not had:
            continue
        done_idx = {
            k for k in planned(j)
            if k < len(j["labels"]) and any(_same_table_label(j["labels"][k], lab) for lab in had)
        }
        if not (planned(j) <= done_idx):
            pending += 1
    return pending


def pending_unlock_prove_jobs(
    camera: str,
    run_root: Path,
    in_mode: str = "Stills",
    allow: list[str] | tuple[str, ...] = (),
    *,
    scan: str = "kit2_page_scan",
    eyes: str | None = None,
    allow_audio: bool = False,
) -> list[dict[str, Any]]:
    """Return safe unlocked prover jobs whose prerequisite setting lives behind another menu option."""
    if in_mode != "Stills":
        return []
    doc = _load_public_def(camera)
    doc_tier = definitions.doc_evidence_tier(doc) if doc else "camera_proved"
    settings = doc.get("settings") or ()
    tables_file = run_root / "kit2_tables" / "tables.json"
    tables_doc: dict[str, Any] = {}
    if tables_file.is_file():
        try:
            loaded_tables = json.loads(tables_file.read_text(encoding="utf-8"))
            if isinstance(loaded_tables, dict):
                tables_doc = loaded_tables
        except (OSError, ValueError):
            tables_doc = {}
    seen = first_open.seen_record(camera)
    eye_args = ["--eyes", eyes] if eyes in ("hdmi", "osd", "osd-all") else []
    audio_args = ["--allow-audio"] if allow_audio else []
    jobs: list[dict[str, Any]] = []

    def _is_unverified(st: dict[str, Any]) -> bool:
        p = st.get("proved")
        return ((p.get("evidence_tier") if isinstance(p, dict) else None) or doc_tier) == "unverified"

    def _proved_labels(st: dict[str, Any]) -> set[str]:
        if _is_unverified(st):
            return set()
        p = st.get("proved")
        if isinstance(p, dict) and "values" in p:
            allowed_codes = set(p.get("values") or ())
            return {match.key(str(lab)) for code, lab in (st.get("values") or ()) if code in allowed_codes}
        return {match.key(str(lab)) for _, lab in (st.get("values") or ())}

    # 1. Picture Profile > PP1 > Color Mode under Gamma=HLG (unlocks BT.2020 and 709)
    pp1_cm_row = _norm_row(["Picture Profile", "PP1", "Color Mode"])
    pp1_cm = [st for st in settings if _norm_row(st.get("row") or ()) == pp1_cm_row]
    if pp1_cm:
        have_vals = {lab for st in pp1_cm for lab in _proved_labels(st)}
        if not ({match.key("BT.2020"), match.key("709")} <= have_vals) and not _proof_has_completed(
            run_root / "kit2_pass2_pp_hlg_colormode", ["Picture Profile", "PP1", "Color Mode"]
        ):
            jobs.append({
                "id": "pp_hlg_color_mode",
                "title": "prove PP1 Color Mode under Gamma=HLG",
                "steps": [{
                    "title": "prove PP1 Color Mode (Gamma=HLG)",
                    "run": [
                        "kit/prove_run.py",
                        "--scan",
                        scan,
                        *audio_args,
                        *eye_args,
                        "--pp",
                        "PP1",
                        "--set",
                        "Picture Profile > PP1 > Gamma=HLG",
                        "--rows",
                        "Picture Profile > PP1 > Color Mode",
                        "--run",
                        "kit2_pass2_pp_hlg_colormode",
                    ],
                    "stop": "kit2_pass2_pp_hlg_colormode/STOP",
                }],
            })

    iq = tables_doc.get("Image Quality Settings")
    if isinstance(iq, dict) and iq.get("commit", "ok") == "ok" and seen.seen(["Image Quality Settings"]):
        # 2. Image Quality Settings > RAW File Type (blocked under File Format JPEG)
        iq_prefix = _norm_row(["Image Quality Settings"])
        raw_ft_key = match.key("RAW File Type")
        has_iq_raw = any(
            not _is_unverified(st)
            and _norm_row(st.get("row") or ())[:1] == iq_prefix
            and raw_ft_key in match.key(st.get("name") or "")
            for st in settings
        )
        if not has_iq_raw and not _proof_has_completed(run_root / "kit2_pass2_raw_file_type", ["Image Quality Settings"]):
            raw_cell = None
            raw_cell_name = None
            for c, cname in zip(iq.get("cells") or (), match.walked_cell_names(iq), strict=True):
                cleaned = cname.split(" @", 1)[0].strip()
                row_part = match.clean(cleaned.split(" / ", 1)[0])
                if match.key(row_part) == raw_ft_key:
                    raw_cell = c
                    raw_cell_name = cleaned
                    break
            raw_steps: list[dict[str, Any]] = []
            if raw_cell is not None and (raw_cell.get("opens") != "list" or not raw_cell.get("options")):
                pos = raw_cell.get("pos") or [464, 176]
                raw_steps.append({
                    "title": "walk Image Quality RAW File Type cell",
                    "run": [
                        "kit/table_walk.py",
                        "--scan",
                        scan,
                        "--rows",
                        "Image Quality Settings",
                        "--cell",
                        f"{int(pos[0])},{int(pos[1])}",
                        "--set",
                        "Image Quality Settings > File Format=RAW",
                    ],
                    "stop": "kit2_tables/STOP",
                })
            raw_steps.append({
                "title": "prove Image Quality RAW File Type",
                "run": [
                    "kit/prove_run.py",
                    "--tables",
                    "--scan",
                    scan,
                    *audio_args,
                    *eye_args,
                    "--set",
                    "Image Quality Settings > File Format=RAW",
                    "--rows",
                    f"Image Quality Settings / {raw_cell_name}" if raw_cell_name else "Image Quality Settings / RAW File Type / SLOT 1",
                    "--run",
                    "kit2_pass2_raw_file_type",
                ],
                "stop": "kit2_pass2_raw_file_type/STOP",
            })
            jobs.append({
                "id": "iq_raw_file_type",
                "title": "prove Image Quality Settings RAW File Type under File Format=RAW",
                "steps": raw_steps,
            })

        # 3. Image Quality Settings HEIF File Format / Quality / Image Size under JPEG/HEIF Switch=HEIF(4:2:0)
        heif_key = match.key("HEIF")
        raw_heif_key = match.key("RAW & HEIF")
        has_heif_ff = any(
            _norm_row(st.get("row") or ())[:1] == iq_prefix
            and {heif_key, raw_heif_key} <= _proved_labels(st)
            for st in settings
        )
        has_heif_cell = any(
            not _is_unverified(st)
            and _norm_row(st.get("row") or ())[:1] == iq_prefix
            and heif_key in match.key(st.get("name") or "")
            for st in settings
        )
        if not (has_heif_ff and has_heif_cell) and not _proof_has_completed(
            run_root / "kit2_pass2_heif", ["Image Quality Settings"]
        ):
            heif_steps: list[dict[str, Any]] = []
            if not (run_root / "kit2_tables_heif" / "tables.json").is_file():
                heif_steps.append({
                    "title": "walk Image Quality Settings in HEIF(4:2:0)",
                    "run": [
                        "kit/table_walk.py",
                        "--scan",
                        scan,
                        "--rows",
                        "Image Quality Settings",
                        "--set",
                        "JPEG/HEIF Switch=HEIF(4:2:0)",
                        "--run",
                        "kit2_tables_heif",
                    ],
                    "stop": "kit2_tables_heif/STOP",
                })
            heif_steps.append({
                "title": "prove Image Quality Settings in HEIF(4:2:0)",
                "run": [
                    "kit/prove_run.py",
                    "--tables",
                    "--tables-file",
                    "kit2_tables_heif",
                    "--scan",
                    scan,
                    *audio_args,
                    *eye_args,
                    "--set",
                    "JPEG/HEIF Switch=HEIF(4:2:0)",
                    "--rows",
                    "Image Quality Settings",
                    "--run",
                    "kit2_pass2_heif",
                ],
                "stop": "kit2_pass2_heif/STOP",
            })
            jobs.append({
                "id": "iq_heif",
                "title": "prove Image Quality Settings HEIF cells under JPEG/HEIF Switch=HEIF(4:2:0)",
                "steps": heif_steps,
            })

    # 4. Anti-flicker Set. > Var. Shutter Set. only if seen and crawled as a provable list/sidelist/dialog
    vss_path = ["Anti-flicker Set.", "Var. Shutter Set."]
    if seen.seen(vss_path) and not safety.path_refused(vss_path, allowed=allow, allow_audio=allow_audio):
        has_vss = any(
            not _is_unverified(st) and _norm_row(st.get("row") or ()) == _norm_row(vss_path) and st.get("values")
            for st in settings
        )
        if not has_vss and not _proof_has_completed(run_root / "kit2_pass2_var_shutter", vss_path):
            map_file = run_root / "kit2_pass1" / "map_all.json"
            if map_file.is_file():
                try:
                    rows = (json.loads(map_file.read_text(encoding="utf-8")).get("rows") or ())
                except (OSError, ValueError):
                    rows = ()
                for r in rows:
                    if _norm_row(r.get("path") or ()) == _norm_row(vss_path) and r.get("kind") in (
                        "list",
                        "sidelist",
                        "dialog",
                    ):
                        jobs.append({
                            "id": "var_shutter_set",
                            "title": "prove Anti-flicker Set. > Var. Shutter Set. under Var. Shutter=On",
                            "steps": [{
                                "title": "prove Var. Shutter Set. (Var. Shutter=On)",
                                "run": [
                                    "kit/prove_run.py",
                                    "--scan",
                                    scan,
                                    *audio_args,
                                    *eye_args,
                                    "--set",
                                    "Anti-flicker Set. > Var. Shutter=On",
                                    "--rows",
                                    "Anti-flicker Set. > Var. Shutter Set.",
                                    "--run",
                                    "kit2_pass2_var_shutter",
                                ],
                                "stop": "kit2_pass2_var_shutter/STOP",
                            }],
                        })
                        break
    return jobs


def build_plan(
    camera: str,
    run_root: Path,
    *,
    in_mode: str = "Stills",
    scan: str = runner.LATEST_SCAN,
    allow: list[str] | None = None,
    stages: list[str] | None = None,
    skip: list[str] | None = None,
    start_from: str | None = None,
    rescan: bool = False,
    custom_sub: bool = False,
    no_vlm: bool = False,
    limit: int = 0,
    eyes: str | None = None,
    shootmode_start: str | None = None,
    holds: list[int] | None = None,
    end_file: str | None = None,
    run_name: str = "kit2_unattended",
    step_limit: int = 0,
    logs: bool = False,
    continue_on_error: bool = False,
    dat_file: Path | None = None,
    camera_files=None,
    profile: str = "reduced",
    link: str = "auto",
    allow_audio: bool = False,
    headphones: bool = False,
    high_temp: bool = False,
    keep_standard_temp: bool = False,
    allow_battery: bool = False,
    skip_preflight: bool = False,
    recalibrate: bool = False,
    skip_calibrate: bool = False,
    skip_settled: bool = False,
    never_enter_grey: bool = False,
    include_aperture: bool = False,
) -> dict[str, Any]:
    """Build a structured unattended execution plan and raw `chain.py` steps."""
    in_mode = runner.scan_mode(in_mode)
    allow_list = list(allow or ())
    audio_on = bool(allow_audio or headphones)
    chosen_stages = select_stages(stages, skip, start_from)
    chosen_set = set(chosen_stages)

    active_eyes = "osd" if eyes == "osd-all" else (eyes if eyes in runner.EYES else runner.current_eyes())
    active_conn = link if link in ("lan", "usb") else (cam_link.configured_connection() or "")
    timing_profile = frames.timing_profile_name(active_eyes, active_conn)
    stale_reason = None
    try:
        is_calibrated = frames.timing_calibrated(active_eyes, active_conn)
        stale_reason = frames.timing_stale_reason(active_eyes, active_conn)
    except ValueError:
        is_calibrated = False
        stale_reason = None

    ready_scan, target_scan = detect_scan(run_root, in_mode, scan, eyes=eyes)
    filled_slots, slot_dat = detect_filled_slots(
        run_root,
        in_mode,
        dat_file=dat_file,
        camera_files=camera_files,
        camera=camera,
    )
    filled_slot = filled_slots[0] if filled_slots else None
    has_def = definitions.path(camera).is_file()
    has_map = (run_root / "kit2_pass1" / "map_all.json").is_file()
    mode_map_rel = f"{CRAWL_DEFAULTS[in_mode]}/map.json" if in_mode != "Stills" else None
    has_mode_map = has_map if mode_map_rel is None else (run_root / mode_map_rel).is_file()
    survey_exists = (run_root / "kit2_memtwins" / "set_twins.json").is_file()
    has_menu_tree = datafiles.menu_tree_file(camera).is_file()
    proofs_exist = (run_root / "kit2_pass2" / "proofs.jsonl").is_file() or any(
        (p.parent / "proofs.jsonl").is_file() and (p.parent / "proofs.jsonl").stat().st_size > 0
        for p in run_root.glob(f"*/{runs.PROOF_RUN}")
    )
    tables_exist = (run_root / "kit2_tables" / "tables.json").is_file()

    env: dict[str, str] = {}
    if eyes == "osd-all":
        env["CAMSET_EYES"] = "osd"
    elif eyes in ("hdmi", "osd"):
        env["CAMSET_EYES"] = eyes
    if link == "usb":
        env["CAMSET_USB"] = "1"
    elif link == "lan":
        env["CAMSET_USB"] = "0"

    selected: list[dict[str, Any]] = []
    skipped: list[dict[str, str]] = []
    for stage in STAGES:
        if stage not in chosen_set:
            skipped.append({"stage": stage, "reason": "excluded by --stages/--skip/--from"})

    crawl_scheduled = False
    table_walk_scheduled = False
    proving_scheduled = False

    for stage in chosen_stages:
        stage_steps: list[dict[str, Any]] = []
        skip_reason: str | None = None

        if stage == "preflight":
            if skip_preflight:
                skip_reason = "skipped via --skip-preflight"
            else:
                pf_cmd = ["kit/tools/preflight.py", "--camera", camera]
                if not getattr(first_open.seen_record(camera), "opened", True):
                    pf_cmd.append("--require-cards")
                if high_temp:
                    pf_cmd.append("--high-temp")
                if keep_standard_temp:
                    pf_cmd.append("--keep-standard-temp")
                if allow_battery:
                    pf_cmd.append("--allow-battery")
                if audio_on:
                    pf_cmd.append("--allow-audio")
                if headphones:
                    pf_cmd.append("--headphones")
                stage_steps.append({
                    "title": "camera preflight",
                    "run": pf_cmd,
                })

        elif stage == "calibrate":
            if skip_calibrate:
                skip_reason = "skipped via --skip-calibrate"
            elif is_calibrated and not recalibrate:
                skip_reason = (
                    f"PC timing already calibrated for {timing_profile!r} in private/config.json; "
                    "pass --recalibrate to re-benchmark"
                )
            else:
                cal_title = (
                    f"re-benchmark PC timing ({timing_profile}: setup changed)"
                    if stale_reason
                    else f"benchmark PC timing ({timing_profile})"
                )
                stage_steps.append({
                    "title": cal_title,
                    "run": ["kit/tools/settle_probe.py", "calibrate", "--write"],
                    "stop": "kit2_settle_calibrate/STOP",
                })

        elif stage == "page_scan":
            if ready_scan is not None and not rescan:
                skip_reason = f"ready {in_mode} page scan already exists ({ready_scan}); pass --rescan to force"
            else:
                stage_steps.append({
                    "title": f"page scan ({in_mode})",
                    "run": ["kit/page_scan.py", "--mode", in_mode, "--run", target_scan],
                    "stop": f"{target_scan}/STOP",
                })
                stage_steps.append({
                    "title": f"page model ({target_scan})",
                    "run": ["kit/page_model.py", *([] if no_vlm else ["--vlm"]), target_scan],
                })

        elif stage == "crawl":
            crawl_run = CRAWL_DEFAULTS[in_mode]
            crawl_cmd = ["kit/crawl_run.py", "--scan", target_scan, "--run", crawl_run]
            if audio_on:
                crawl_cmd.append("--allow-audio")
            if limit > 0:
                crawl_cmd.extend(["--limit", str(limit)])
            stage_steps.append({
                "title": f"pass 1 crawl ({in_mode})",
                "run": crawl_cmd,
                "stop": f"{crawl_run}/STOP",
            })
            stage_steps.append({
                "title": f"pass 1 labels ({crawl_run})",
                "run": ["kit/crawl_labels.py", crawl_run],
            })
            use_own = (in_mode != "Stills") or has_map
            map_cmd = ["kit/crawl_map.py", crawl_run, *(["--own"] if use_own else [])]
            stage_steps.append({
                "title": f"pass 1 map ({crawl_run})",
                "run": map_cmd,
            })
            crawl_scheduled = True

        elif stage == "axis_walk":
            if not has_mode_map and not crawl_scheduled:
                skip_reason = f"no {mode_map_rel or 'kit2_pass1/map_all.json'} yet (include crawl stage or build pass 1 map first)"
            else:
                stage_steps.append({
                    "title": f"axis walk ({in_mode})",
                    "run": ["kit/axis_walk.py", "--scan", target_scan, *(["--map", mode_map_rel] if mode_map_rel else [])],
                    "stop": "kit2_axes/STOP",
                })

        elif stage == "table_walk":
            if in_mode != "Stills":
                skip_reason = f"table_walk runs in Stills mode only (not {in_mode})"
            elif not has_map and not crawl_scheduled:
                skip_reason = "no kit2_pass1/map_all.json yet (include crawl stage or build pass 1 map first)"
            elif tables_exist and not rescan:
                skip_reason = "kit2_tables/tables.json already exists; pass --rescan to force"
            else:
                stage_steps.append({
                    "title": "table walk (Stills)",
                    "run": ["kit/table_walk.py", "--scan", target_scan],
                    "stop": "kit2_tables/STOP",
                })
                table_walk_scheduled = True

        elif stage == "pass2":
            if not has_mode_map and not crawl_scheduled:
                skip_reason = f"no {mode_map_rel or 'kit2_pass1/map_all.json'} yet (include crawl stage or build pass 1 map first)"
            else:
                cmd = ["kit/prove_run.py", "--scan", target_scan]
                if mode_map_rel:
                    cmd.extend(["--map", mode_map_rel])
                if profile == "full":
                    cmd.append("--full")
                if audio_on:
                    cmd.append("--allow-audio")
                if skip_settled:
                    cmd.append("--skip-settled")
                if never_enter_grey:
                    cmd.append("--never-enter-grey")
                if limit > 0:
                    cmd.extend(["--limit", str(limit)])
                if eyes in ("hdmi", "osd", "osd-all"):
                    cmd.extend(["--eyes", eyes])
                stage_steps.append({
                    "title": "pass 2 prove",
                    "run": cmd,
                    "stop": "kit2_pass2/STOP",
                })
                proving_scheduled = True

        elif stage == "prove_tables":
            if in_mode != "Stills":
                skip_reason = f"prove_tables runs in Stills mode only (not {in_mode})"
            elif not tables_exist and not table_walk_scheduled:
                skip_reason = "no kit2_tables/tables.json yet (include table_walk stage first)"
            else:
                cmd = ["kit/prove_run.py", "--tables"]
                if profile == "full":
                    cmd.append("--full")
                cmd.extend(["--scan", target_scan])
                if audio_on:
                    cmd.append("--allow-audio")
                if limit > 0:
                    cmd.extend(["--limit", str(limit)])
                if eyes in ("hdmi", "osd", "osd-all"):
                    cmd.extend(["--eyes", eyes])
                stage_steps.append({
                    "title": "prove table cells",
                    "run": cmd,
                    "stop": "kit2_pass2/STOP",
                })
                proving_scheduled = True

        elif stage == "unlock_prove":
            if in_mode != "Stills":
                skip_reason = f"unlock_prove runs in Stills mode only (not {in_mode})"
            else:
                unlock_jobs = pending_unlock_prove_jobs(
                    camera,
                    run_root,
                    in_mode=in_mode,
                    allow=allow_list,
                    scan=target_scan,
                    eyes=eyes,
                    allow_audio=audio_on,
                )
                if not unlock_jobs:
                    skip_reason = f"no pending safe unlocked proof jobs for {in_mode}"
                else:
                    for job in unlock_jobs:
                        stage_steps.extend(job["steps"])
                    proving_scheduled = True

        elif stage == "disp":
            disp_run = f"{run_name}_disp"
            cmd = ["kit/provers/disp_run.py", "--scan", target_scan, "--in", in_mode, "--run", disp_run]
            if custom_sub:
                cmd.append("--custom-sub")
            stage_steps.append({
                "title": f"disp checklist{' + custom sub' if custom_sub else ''}",
                "run": cmd,
                "stop": f"{disp_run}/STOP",
            })
            proving_scheduled = True

        elif stage == "filter":
            if _row_known_absent(run_root, target_scan, _load_public_def(camera), ["Playback Filter Condition"]):
                skip_reason = "Playback Filter Condition not on this body's menu"
            else:
                filter_run = f"{run_name}_filter"
                stage_steps.append({
                    "title": "playback filter condition",
                    "run": [
                        "kit/provers/filter_run.py",
                        "--scan",
                        target_scan,
                        "--in",
                        in_mode,
                        "--all",
                        "--untick",
                        "--run",
                        filter_run,
                    ],
                    "stop": f"{filter_run}/STOP",
                })
                proving_scheduled = True

        elif stage == "shootmode":
            if not shootmode_start:
                skip_reason = "requires --shootmode-start FILE (dial-menu start .DAT)"
            else:
                stage_steps.append({
                    "title": "shoot mode carousel",
                    "run": [
                        "kit/provers/shootmode_run.py",
                        "--start",
                        chain_rel_path(shootmode_start, run_root),
                        "--scan",
                        target_scan,
                    ],
                    "stop": "kit2_pass2/STOP",
                })
                proving_scheduled = True

        elif stage == "focus_last_left":
            last_left_run = "kit2_focus_last_left"
            cmd = [
                "kit/provers/focus_extras_run.py",
                "--last-left",
                "--scan",
                target_scan,
                "--in",
                in_mode,
                "--run",
                last_left_run,
            ]
            if filled_slot is not None:
                cmd.extend(["--slot", filled_slot])
            stage_steps.append({
                "title": f"focus area last-left ({in_mode})",
                "run": cmd,
                "stop": f"{last_left_run}/STOP",
            })
            proving_scheduled = True

        elif stage == "focus_magnifier":
            if not has_allow(allow_list, FOCUS_MAGNIFIER_ROW):
                skip_reason = f"requires explicit --allow {FOCUS_MAGNIFIER_ROW!r} (never auto-granted)"
            else:
                mag_run = "kit2_focus_magnifier"
                cmd = [
                    "kit/provers/focus_extras_run.py",
                    "--magnifier",
                    "--scan",
                    target_scan,
                    "--in",
                    in_mode,
                    "--allow",
                    FOCUS_MAGNIFIER_ROW,
                    "--run",
                    mag_run,
                ]
                if filled_slot is not None:
                    cmd.extend(["--slot", filled_slot])
                stage_steps.append({
                    "title": f"focus magnifier ({in_mode})",
                    "run": cmd,
                    "stop": f"{mag_run}/STOP",
                })
                proving_scheduled = True

        elif stage == "enlarge_screen":
            if not has_allow(allow_list, ENLARGE_SCREEN_ROW):
                skip_reason = f"requires explicit --allow {ENLARGE_SCREEN_ROW!r} (never auto-granted)"
            else:
                enlarge_run = "kit2_enlarge_screen"
                stage_steps.append({
                    "title": f"enlarge screen ({in_mode})",
                    "run": [
                        "kit/provers/focus_extras_run.py",
                        "--enlarge-screen",
                        "--scan",
                        target_scan,
                        "--in",
                        in_mode,
                        "--allow",
                        ENLARGE_SCREEN_ROW,
                        "--run",
                        enlarge_run,
                    ],
                    "stop": f"{enlarge_run}/STOP",
                })
                proving_scheduled = True

        elif stage == "afreg":
            if in_mode != "Stills":
                skip_reason = f"afreg runs in Stills mode only (not {in_mode})"
            elif not has_allow(allow_list, AFREG_ALLOW):
                skip_reason = f"requires explicit --allow {AFREG_ALLOW!r} (never auto-granted)"
            else:
                cmd = [
                    "kit/provers/afreg_run.py",
                    *(["--areas", "missing"] if has_def else ["--discover"]),
                    "--scan",
                    target_scan,
                    "--allow",
                    AFREG_ALLOW,
                ]
                if limit > 0:
                    cmd.extend(["--limit", str(limit)])
                stage_steps.append({
                    "title": "af area registration" if has_def else "discover af area registration records",
                    "run": cmd,
                    "stop": "kit2_afreg2/STOP",
                })
                proving_scheduled = True

        elif stage == "framepos":
            if in_mode != "Stills":
                skip_reason = f"framepos runs in Stills mode only (not {in_mode})"
            elif not has_allow(allow_list, MEMORY_ROW):
                skip_reason = f"requires explicit --allow {MEMORY_ROW!r} (never auto-granted)"
            elif filled_slot != "1":
                skip_reason = "no filled Stills memory slot 1 detected in latest settings download (never fills empty slots)"
            elif not has_def:
                skip_reason = "requires camera definition for Focus Area records"
            elif not has_map and not crawl_scheduled:
                skip_reason = "no kit2_pass1/map_all.json yet (include crawl stage or build pass 1 map first)"
            else:
                fp_cmd = ["kit/provers/framepos_run.py", "--scan", target_scan, "--allow", MEMORY_ROW]
                edges_cmd = ["kit/provers/framepos_run.py", "--edges", "--scan", target_scan, "--allow", MEMORY_ROW]
                if limit > 0:
                    fp_cmd.extend(["--limit", str(limit)])
                    edges_cmd.extend(["--limit", str(limit)])
                stage_steps.append({"title": "focus frame positions", "run": fp_cmd, "stop": "kit2_framepos/STOP"})
                stage_steps.append({"title": "focus frame travel edges", "run": edges_cmd, "stop": "kit2_framepos_edges/STOP"})
                proving_scheduled = True

        elif stage == "boxsize":
            box_allows = [MEMORY_ROW, FOCUS_AREA_SET_ALLOW, CUSTOM_BOX_RESET_ALLOW]
            missing_allows = [w for w in box_allows if not has_allow(allow_list, w)]
            if in_mode != "Stills":
                skip_reason = f"boxsize runs in Stills mode only (not {in_mode})"
            elif missing_allows:
                skip_reason = (
                    f"requires explicit --allow {', '.join(repr(w) for w in missing_allows)} (never auto-granted)"
                )
            elif filled_slot != "1":
                skip_reason = "no filled Stills memory slot 1 detected in latest settings download (never fills empty slots)"
            elif not has_def:
                skip_reason = "requires camera definition for Custom box records"
            elif not _has_custom_box_table(camera):
                skip_reason = "requires FRAME_TRAVEL 'Custom' entry in camera hand tables"
            elif not has_map and not crawl_scheduled:
                skip_reason = "no kit2_pass1/map_all.json yet (include crawl stage or build pass 1 map first)"
            else:
                allow_args = [arg for w in box_allows for arg in ("--allow", w)]
                box_probe_run = f"{run_name}_boxsize_probe"
                box_run = f"{run_name}_boxsize"
                stage_steps.append({
                    "title": "custom box size probe",
                    "run": [
                        "kit/provers/boxsize_run.py",
                        "--box",
                        "Custom 1",
                        "--probe",
                        "front",
                        "--scan",
                        target_scan,
                        "--run",
                        box_probe_run,
                        *allow_args,
                    ],
                    "stop": f"{box_probe_run}/STOP",
                })
                stage_steps.append({
                    "title": "custom box size walk + tracking",
                    "run": [
                        "kit/provers/boxsize_run.py",
                        "--box",
                        "Custom 1",
                        "--tracking",
                        "--scan",
                        target_scan,
                        "--run",
                        box_run,
                        *allow_args,
                    ],
                    "stop": f"{box_run}/STOP",
                })
                proving_scheduled = True

        elif stage == "memreg":
            if in_mode != "Stills":
                skip_reason = f"memreg row spot-check runs in Stills mode only (not {in_mode})"
            elif not has_allow(allow_list, MEMORY_ROW):
                skip_reason = f"requires explicit --allow {MEMORY_ROW!r} (never auto-granted)"
            elif filled_slot is None:
                skip_reason = "no filled Stills memory slot detected in latest settings download (never fills empty slots)"
            elif not survey_exists and not (has_def and has_menu_tree):
                skip_reason = "no kit2_memtwins/set_twins.json and missing definition or menu tree to build it"
            else:
                if not survey_exists:
                    stage_steps.append({
                        "title": "survey memory slot twins",
                        "run": ["kit/tools/set_twins.py", "--evidenced", "", "--scan", target_scan],
                    })
                cmd = [
                    "kit/provers/memreg_run.py",
                    "--scan",
                    target_scan,
                    "--in",
                    in_mode,
                    "--slot",
                    filled_slot,
                    "--allow",
                    MEMORY_ROW,
                ]
                if limit > 0:
                    cmd.extend(["--limit", str(limit)])
                stage_steps.append({
                    "title": f"memory registration spot-check (slot {filled_slot})",
                    "run": cmd,
                    "stop": "kit2_memtwins/STOP",
                })
                proving_scheduled = True

        elif stage == "memreg_shutter":
            if not has_allow(allow_list, MEMORY_ROW):
                skip_reason = f"requires explicit --allow {MEMORY_ROW!r} (never auto-granted)"
            elif filled_slot is None:
                skip_reason = f"no filled {in_mode} memory slot detected in latest settings download (never fills empty slots)"
            elif not has_def:
                skip_reason = "requires camera definition for exposure mirror layout"
            else:
                shutter_run = f"{run_name}_memreg_shutter"
                slot_args, slot_title = _memreg_slot_args(filled_slots, filled_slot)
                cmd = [
                    "kit/provers/memreg_run.py",
                    "--shutter",
                    "--scan",
                    target_scan,
                    "--in",
                    in_mode,
                    *slot_args,
                    "--allow",
                    MEMORY_ROW,
                    "--run",
                    shutter_run,
                ]
                if limit > 0:
                    cmd.extend(["--limit", str(limit)])
                stage_steps.append({
                    "title": f"memory shutter speed mirror ({slot_title})",
                    "run": cmd,
                    "stop": f"{shutter_run}/STOP",
                })
                proving_scheduled = True

        elif stage == "memreg_aperture":
            if not include_aperture:
                skip_reason = "requires explicit --include-aperture (moves lens aperture blades, ADR 0002; never auto-granted)"
            elif not has_allow(allow_list, MEMORY_ROW):
                skip_reason = f"requires explicit --allow {MEMORY_ROW!r} (never auto-granted)"
            elif filled_slot is None:
                skip_reason = f"no filled {in_mode} memory slot detected in latest settings download (never fills empty slots)"
            elif not has_def:
                skip_reason = "requires camera definition for exposure mirror layout"
            else:
                ap_run = f"{run_name}_memreg_aperture"
                slot_args, slot_title = _memreg_slot_args(filled_slots, filled_slot)
                cmd = [
                    "kit/provers/memreg_run.py",
                    "--aperture",
                    "--scan",
                    target_scan,
                    "--in",
                    in_mode,
                    *slot_args,
                    "--allow",
                    MEMORY_ROW,
                    "--run",
                    ap_run,
                ]
                if limit > 0:
                    cmd.extend(["--limit", str(limit)])
                stage_steps.append({
                    "title": f"memory aperture mirror ({slot_title})",
                    "run": cmd,
                    "stop": f"{ap_run}/STOP",
                })
                proving_scheduled = True

        elif stage == "memreg_box_defaults":
            if not has_allow(allow_list, MEMORY_ROW):
                skip_reason = f"requires explicit --allow {MEMORY_ROW!r} (never auto-granted)"
            elif filled_slot is None:
                skip_reason = f"no filled {in_mode} memory slot detected in latest settings download (never fills empty slots)"
            else:
                box_def_run = "kit2_mem_box_defaults"
                stage_steps.append({
                    "title": f"memory custom box defaults (slot {filled_slot})",
                    "run": [
                        "kit/provers/memreg_extras_run.py",
                        "--box-defaults",
                        "--scan",
                        target_scan,
                        "--in",
                        in_mode,
                        "--slot",
                        filled_slot,
                        "--allow",
                        MEMORY_ROW,
                        "--run",
                        box_def_run,
                    ],
                    "stop": f"{box_def_run}/STOP",
                })
                proving_scheduled = True

        elif stage == "memreg_finder_rate":
            if _row_known_absent(run_root, target_scan, _load_public_def(camera), ["Finder Frame Rate"]):
                skip_reason = "Finder Frame Rate not on this body's menu (no EVF)"
            elif not has_allow(allow_list, MEMORY_ROW):
                skip_reason = f"requires explicit --allow {MEMORY_ROW!r} (never auto-granted)"
            elif filled_slot is None:
                skip_reason = f"no filled {in_mode} memory slot detected in latest settings download (never fills empty slots)"
            else:
                finder_run = "kit2_mem_finder_rate"
                stage_steps.append({
                    "title": f"memory finder frame rate (slot {filled_slot})",
                    "run": [
                        "kit/provers/memreg_extras_run.py",
                        "--finder-rate",
                        "--scan",
                        target_scan,
                        "--in",
                        in_mode,
                        "--slot",
                        filled_slot,
                        "--allow",
                        MEMORY_ROW,
                        "--run",
                        finder_run,
                    ],
                    "stop": f"{finder_run}/STOP",
                })
                proving_scheduled = True

        elif stage == "memreg_wb_custom":
            if not has_allow(allow_list, MEMORY_ROW):
                skip_reason = f"requires explicit --allow {MEMORY_ROW!r} (never auto-granted)"
            elif filled_slot is None:
                skip_reason = f"no filled {in_mode} memory slot detected in latest settings download (never fills empty slots)"
            else:
                wb_run = "kit2_mem_wb_custom"
                stage_steps.append({
                    "title": f"memory WB Custom grid (slot {filled_slot})",
                    "run": [
                        "kit/provers/memreg_extras_run.py",
                        "--wb-custom",
                        "--scan",
                        target_scan,
                        "--in",
                        in_mode,
                        "--slot",
                        filled_slot,
                        "--allow",
                        MEMORY_ROW,
                        "--run",
                        wb_run,
                    ],
                    "stop": f"{wb_run}/STOP",
                })
                proving_scheduled = True

        elif stage == "memreg_afreg":
            afreg_mem_allows = [MEMORY_ROW, AFREG_ALLOW]
            missing_allows = [w for w in afreg_mem_allows if not has_allow(allow_list, w)]
            if in_mode != "Stills":
                skip_reason = f"memreg_afreg runs in Stills mode only (not {in_mode})"
            elif missing_allows:
                skip_reason = (
                    f"requires explicit --allow {', '.join(repr(w) for w in missing_allows)} (never auto-granted)"
                )
            elif filled_slot is None:
                skip_reason = "no filled Stills memory slot detected in latest settings download (never fills empty slots)"
            else:
                afreg_mem_run = "kit2_mem_afreg"
                stage_steps.append({
                    "title": f"memory AF area registration (slot {filled_slot})",
                    "run": [
                        "kit/provers/memreg_extras_run.py",
                        "--afreg-memory",
                        "--scan",
                        target_scan,
                        "--in",
                        in_mode,
                        "--slot",
                        filled_slot,
                        "--allow",
                        MEMORY_ROW,
                        "--allow",
                        AFREG_ALLOW,
                        "--run",
                        afreg_mem_run,
                    ],
                    "stop": f"{afreg_mem_run}/STOP",
                })
                proving_scheduled = True

        elif stage == "customshoot":
            if not has_allow(allow_list, CUSTOMSHOOT_ROW):
                skip_reason = f"requires explicit --allow {CUSTOMSHOOT_ROW!r} (never auto-granted)"
            else:
                cs_run = f"{run_name}_customshoot"
                for hold in holds or [1]:
                    stage_steps.append({
                        "title": f"custom shoot hold {hold}",
                        "run": [
                            "kit/provers/customshoot_run.py",
                            "--hold",
                            str(hold),
                            "--scan",
                            target_scan,
                            "--allow",
                            CUSTOMSHOOT_ROW,
                            "--run",
                            cs_run,
                        ],
                        "stop": f"{cs_run}/STOP",
                    })
                    stage_steps.append({
                        "title": f"custom shoot hold {hold} (M mode)",
                        "run": [
                            "kit/provers/customshoot_run.py",
                            "--hold",
                            str(hold),
                            "--prepare",
                            "Shoot Mode=Manual Exposure",
                            "--first",
                            "1",
                            "--count",
                            "2",
                            "--scan",
                            target_scan,
                            "--allow",
                            CUSTOMSHOOT_ROW,
                            "--run",
                            cs_run,
                        ],
                        "stop": f"{cs_run}/STOP",
                    })
                proving_scheduled = True

        elif stage == "mymenu":
            if not has_allow(allow_list, MYMENU_ALLOW):
                skip_reason = f"requires explicit --allow {MYMENU_ALLOW!r} (never auto-granted)"
            elif not has_def:
                skip_reason = "requires camera definition for My Menu item names"
            else:
                mymenu_run = f"{run_name}_mymenu"
                cmd = [
                    "kit/provers/mymenu_run.py",
                    "--scan",
                    target_scan,
                    "--in",
                    in_mode,
                    "--allow",
                    MYMENU_ALLOW,
                    "--run",
                    mymenu_run,
                ]
                if limit > 0:
                    cmd.extend(["--limit", str(limit)])
                stage_steps.append({
                    "title": f"my menu add item ({in_mode})",
                    "run": cmd,
                    "stop": f"{mymenu_run}/STOP",
                })
                proving_scheduled = True

        elif stage == "pp_reset":
            if in_mode not in ("Stills", "Movie"):
                skip_reason = f"pp_reset runs in Stills or Movie mode only (not {in_mode})"
            elif not has_allow(allow_list, PP_RESET_ALLOW):
                skip_reason = f"requires explicit --allow {PP_RESET_ALLOW!r} (never auto-granted)"
            else:
                pp_run = f"kit2_pp_reset_{in_mode.lower()}"
                stage_steps.append({
                    "title": f"picture profile reset ({in_mode})",
                    "run": [
                        "kit/provers/pp_reset_run.py",
                        "--in",
                        in_mode,
                        "--scan",
                        target_scan,
                        "--allow",
                        PP_RESET_ALLOW,
                        "--run",
                        pp_run,
                    ],
                    "stop": f"{pp_run}/STOP",
                })
                proving_scheduled = True

        elif stage == "grey_harvest":
            if not (crawl_scheduled or proving_scheduled or proofs_exist or has_map):
                skip_reason = "no crawl or proof runs yet to harvest grey observations from"
            else:
                stage_steps.append({
                    "title": "harvest grey-out candidates",
                    "run": ["kit/tools/grey_harvest.py", "--write"],
                })

        elif stage == "grey_sweep":
            if not has_def:
                skip_reason = "requires camera definition to decode blocker records (run definition_update first)"
            else:
                gs_cmd = [
                    "kit/provers/grey_sweep_run.py",
                    "--scan",
                    target_scan,
                    "--in",
                    in_mode,
                    "--run",
                    "kit2_grey_sweep",
                ]
                if eyes in ("osd", "osd-all"):
                    gs_cmd.extend(["--eyes", "osd"])
                if limit > 0:
                    gs_cmd.extend(["--limit", str(limit)])
                if audio_on:
                    gs_cmd.append("--allow-audio")
                for allowed_row in allow_list:
                    if safety.never_open(allowed_row) and not safety.allow_refused(allowed_row):
                        gs_cmd.extend(["--allow", allowed_row])
                stage_steps.append({
                    "title": f"sweep grey-out blockers ({in_mode})",
                    "run": gs_cmd,
                    "stop": "kit2_grey_sweep/STOP",
                })
                proving_scheduled = True

        elif stage == "grey_sweep_modes":
            if in_mode != "Stills":
                skip_reason = f"grey_sweep_modes runs in Stills mode only (not {in_mode})"
            elif not has_def:
                skip_reason = "requires camera definition for Shoot Mode metadata"
            else:
                from provers import grey_sweep_run

                requested_sm = ["P", "A", "S", "M", AUTO_ALLOW] if has_allow(allow_list, AUTO_ALLOW) else ["P", "A", "S", "M"]
                sm_plan = grey_sweep_run.build_sweep_jobs(
                    camera,
                    run_root,
                    in_mode_name="Stills",
                    scan_name=target_scan,
                    eyes=eyes,
                    run_name="kit2_grey_sweep",
                    allow=allow_list,
                    shoot_modes=requested_sm,
                    allow_audio=audio_on,
                )
                if not sm_plan.get("shoot_modes") or not sm_plan.get("shoot_mode_rows"):
                    skip_reason = "no unmapped Shoot Mode grey-out targets remain"
                else:
                    modes_arg = ",".join(m["to"] for m in sm_plan["shoot_modes"])
                    sm_cmd = [
                        "kit/provers/grey_sweep_run.py",
                        "--scan",
                        target_scan,
                        "--in",
                        "Stills",
                        "--run",
                        "kit2_grey_sweep",
                        "--shoot-modes",
                        modes_arg,
                    ]
                    if eyes in ("osd", "osd-all"):
                        sm_cmd.extend(["--eyes", "osd"])
                    if audio_on:
                        sm_cmd.append("--allow-audio")
                    if has_allow(allow_list, AUTO_ALLOW) and any(m["to"] == "Auto" for m in sm_plan["shoot_modes"]):
                        sm_cmd.extend(["--allow", AUTO_ALLOW])
                    stage_steps.append({
                        "title": f"sweep Stills shoot modes ({modes_arg})",
                        "run": sm_cmd,
                        "stop": "kit2_grey_sweep/STOP",
                    })
                    proving_scheduled = True

        elif stage == "report":
            if proofs_exist or proving_scheduled:
                stage_steps.append({
                    "title": "pass 2 report",
                    "run": ["kit/proof_report.py", *([] if has_def else ["--no-definition"])],
                })
            if has_def:
                stage_steps.append({"title": "update leads", "run": ["kit/tools/leads.py", "--write"]})
                stage_steps.append({"title": "update coverage ledger", "run": ["kit/tools/coverage.py", "--write"]})
            if not stage_steps:
                skip_reason = "no proofs or definition yet to report"

        if skip_reason is not None:
            skipped.append({"stage": stage, "reason": skip_reason})
        else:
            selected.append({"stage": stage, "steps": stage_steps})

    flat_steps: list[dict[str, Any]] = []
    step_idx = 0
    for item in selected:
        decorated_stage: list[dict[str, Any]] = []
        for s in item["steps"]:
            step_idx += 1
            ds = _decorate_step(
                s,
                stage=item["stage"],
                index=step_idx,
                run_name=run_name,
                step_limit=step_limit,
                logs=logs,
                continue_on_error=continue_on_error,
            )
            decorated_stage.append(ds)
            flat_steps.append(ds)
        item["steps"] = decorated_stage

    return {
        "camera": camera,
        "run_root": paths.shown(run_root),
        "in_mode": in_mode,
        "scan": target_scan,
        "ready_scan": ready_scan,
        "filled_slot": filled_slot,
        "filled_slots": filled_slots,
        "filled_slot_source": paths.shown(slot_dat) if slot_dat is not None else None,
        "allow": allow_list,
        "profile": profile,
        "link": link,
        "timing_profile": timing_profile,
        "timing_calibrated": is_calibrated,
        "end": chain_rel_path(end_file, run_root) if end_file else None,
        "env": env,
        "selected": selected,
        "skipped": skipped,
        "steps": flat_steps,
    }


def _mode_slug(mode_name: str) -> str:
    return re.sub(r"[^a-z0-9]+", "", mode_name.lower()) or "mode"


_MODE_TO_FAMILY = {
    "Stills": "Stills",
    "Movie": "Movie",
    "S&Q": "S&Q Motion",
}


def _row_known_absent(
    run_root: Path,
    scan_dir: str | None,
    doc: dict[str, Any] | None,
    labels: list[str] | tuple[str, ...],
) -> bool:
    """Return True when a complete scan, map, or definition exists and confirms none of `labels` exist on the body."""
    wanted = {match.key(str(x)) for x in labels if str(x).strip()}
    map_file = run_root / "kit2_pass1" / "map_all.json"
    if map_file.is_file():
        try:
            rows = json.loads(map_file.read_text(encoding="utf-8")).get("rows") or []
        except (OSError, ValueError):
            rows = []
        if len(rows) >= 20:
            return not any(
                match.key(str(p)) in wanted
                for r in rows if isinstance(r, dict)
                for p in (r.get("path") or ())
            )
    if scan_dir:
        for fname in ("page_model.json", "model.json"):
            pm_file = run_root / scan_dir / fname
            if not pm_file.is_file():
                continue
            try:
                raw_pm = json.loads(pm_file.read_text(encoding="utf-8"))
                pages = list(raw_pm.values()) if isinstance(raw_pm, dict) else (raw_pm if isinstance(raw_pm, list) else [])
            except (OSError, ValueError):
                pages = []
            if len(pages) >= 10:
                found = any(
                    match.key(str(row.get("label") or "")) in wanted
                    or any(match.key(str(t)) in wanted for t in (row.get("readings") or {}).values() if isinstance(t, str))
                    for pg in pages if isinstance(pg, dict)
                    for row in (pg.get("rows") or ())
                )
                return not found
    if doc and (len(doc.get("settings") or ()) >= 50 or len(doc.get("menu") or ()) >= 20):
        in_doc = any(
            match.key(str(s.get("name") or "")) in wanted
            or any(match.key(str(x)) in wanted for x in (s.get("row") or ()))
            for s in (doc.get("settings") or ())
        ) or any(match.key(str(m.get("label") or "")) in wanted for m in (doc.get("menu") or ()))
        return not in_doc
    return False


def _supports_menu_mode_switch(camera: str, run_root: Path, stills_scan: str | None = None) -> tuple[bool, str]:
    """Return whether `camera` is known (or still unknown) to switch modes via Mode Dial Control Set or dial-less Shoot Mode."""
    want = match.key("Mode Dial Control Set")
    want_sm = match.key("Shoot Mode")
    map_file = run_root / "kit2_pass1" / "map_all.json"
    if map_file.is_file():
        try:
            rows = json.loads(map_file.read_text(encoding="utf-8")).get("rows") or []
        except (OSError, ValueError):
            rows = []
        if any(any(match.key(str(p)) == want for p in (r.get("path") or ())) for r in rows):
            return (True, "kit2_pass1/map_all.json")
        if any(
            [match.key(str(p)) for p in (r.get("path") or ())] == [want_sm]
            and any(k in match.key(str(o.get("label") or "")) for o in (r.get("options") or ()) for k in ("movie", "sq", "stills"))
            for r in rows if isinstance(r, dict)
        ):
            return (True, "kit2_pass1/map_all.json (Shoot Mode)")
        if len(rows) >= 20:
            return (False, "kit2_pass1/map_all.json")
    if stills_scan:
        for fname in ("page_model.json", "model.json"):
            pm_file = run_root / stills_scan / fname
            if not pm_file.is_file():
                continue
            try:
                raw_pm = json.loads(pm_file.read_text(encoding="utf-8"))
                pages = list(raw_pm.values()) if isinstance(raw_pm, dict) else (raw_pm if isinstance(raw_pm, list) else [])
            except (OSError, ValueError):
                pages = []
            if any(
                match.key(str(row.get("label") or "")) == want
                or any(match.key(str(t)) == want for t in (row.get("readings") or {}).values() if isinstance(t, str))
                for pg in pages if isinstance(pg, dict)
                for row in (pg.get("rows") or ())
            ):
                return (True, f"{stills_scan}/{fname}")
            if len(pages) >= 10:
                return (False, f"{stills_scan}/{fname}")
    doc = _load_public_def(camera)
    if doc:
        has_row = any(
            match.key(str(s.get("name") or "")) == want
            or any(match.key(str(x)) == want for x in (s.get("row") or ()))
            for s in (doc.get("settings") or ())
        ) or any(match.key(str(m.get("label") or "")) == want for m in (doc.get("menu") or ()))
        if has_row:
            return (True, f"definition {camera}")
        mem_sets = ((doc.get("camera") or {}).get("memory_sets") or {}) if isinstance(doc.get("camera"), dict) else {}
        dial_list = mem_sets.get("dial") if isinstance(mem_sets, dict) else None
        has_dialless_sm = isinstance(dial_list, list) and len(dial_list) == 0 and any(
            [match.key(str(x)) for x in (s.get("row") or ())] == [want_sm]
            for s in (doc.get("settings") or ())
        )
        if has_dialless_sm:
            return (True, f"definition {camera} (dial-less Shoot Mode)")
        if len(doc.get("settings") or ()) >= 50 or len(doc.get("menu") or ()) >= 20:
            return (False, f"definition {camera}")
    return (True, "unknown body")


def build_multi_mode_plan(
    camera: str,
    run_root: Path,
    *,
    scan: str = runner.LATEST_SCAN,
    allow: list[str] | None = None,
    stages: list[str] | None = None,
    skip: list[str] | None = None,
    start_from: str | None = None,
    rescan: bool = False,
    custom_sub: bool = False,
    no_vlm: bool = False,
    limit: int = 0,
    eyes: str | None = None,
    shootmode_start: str | None = None,
    holds: list[int] | None = None,
    end_file: str | None = None,
    run_name: str = "kit2_unattended",
    step_limit: int = 0,
    logs: bool = False,
    continue_on_error: bool = False,
    dat_file: Path | None = None,
    camera_files=None,
    profile: str = "reduced",
    link: str = "auto",
    allow_audio: bool = False,
    headphones: bool = False,
    high_temp: bool = False,
    keep_standard_temp: bool = False,
    allow_battery: bool = False,
    skip_preflight: bool = False,
    recalibrate: bool = False,
    skip_calibrate: bool = False,
    skip_settled: bool = False,
    never_enter_grey: bool = False,
    include_aperture: bool = False,
) -> dict[str, Any]:
    """Build a single chained plan spanning ready (or fresh-scan) camera modes (Stills, Movie, S&Q)."""
    scans = {m: detect_scan(run_root, m, runner.LATEST_SCAN, eyes=eyes) for m in ("Stills", "Movie", "S&Q")}
    stills_ready, stills_target = scans["Stills"]
    any_ready = any(r is not None for r, _ in scans.values())
    scan_selected = "page_scan" in select_stages(stages, skip, start_from)
    fresh_all = (not any_ready or rescan) and scan_selected
    can_switch, switch_source = _supports_menu_mode_switch(camera, run_root, stills_ready)
    target_modes = ("Stills", "Movie", "S&Q") if can_switch else ("Stills",)
    shared_kw: dict[str, Any] = dict(
        profile=profile,
        link=link,
        allow_audio=allow_audio,
        headphones=headphones,
        high_temp=high_temp,
        keep_standard_temp=keep_standard_temp,
        allow_battery=allow_battery,
        recalibrate=recalibrate,
        skip_settled=skip_settled,
        never_enter_grey=never_enter_grey,
        include_aperture=include_aperture,
    )
    active_modes: list[str] = []
    per_mode: list[dict[str, Any]] = []
    for mode_name in target_modes:
        ready, _target = scans[mode_name]
        if ready is None and not fresh_all:
            continue
        sub_run = run_name if mode_name == "Stills" else f"{run_name}_{_mode_slug(mode_name)}"
        p = build_plan(
            camera,
            run_root,
            in_mode=mode_name,
            scan=scan if mode_name == "Stills" else runner.LATEST_SCAN,
            allow=allow,
            stages=stages,
            skip=skip,
            start_from=start_from,
            rescan=rescan,
            custom_sub=custom_sub,
            no_vlm=no_vlm,
            limit=limit,
            eyes=eyes,
            shootmode_start=shootmode_start if mode_name == "Stills" else None,
            holds=holds,
            end_file=None,
            run_name=sub_run,
            step_limit=step_limit,
            logs=logs,
            continue_on_error=continue_on_error,
            dat_file=dat_file,
            camera_files=camera_files,
            skip_preflight=skip_preflight or bool(per_mode),
            skip_calibrate=skip_calibrate or bool(per_mode),
            **shared_kw,
        )
        if p["steps"]:
            active_modes.append(mode_name)
            per_mode.append(p)

    mode_switch_skipped: list[dict[str, Any]] = []
    if not can_switch:
        why_no_switch = (
            f"no Mode Dial Control Set in {switch_source}; switch to Movie/S&Q physically and run --in Movie / --in S&Q"
        )
        for skipped_mode in ("Movie", "S&Q"):
            mode_switch_skipped.append({"stage": "mode_switch", "mode": skipped_mode, "reason": why_no_switch})

    if not per_mode:
        base = build_plan(
            camera,
            run_root,
            in_mode="Stills",
            scan=scan,
            allow=allow,
            stages=stages,
            skip=skip,
            start_from=start_from,
            rescan=rescan,
            custom_sub=custom_sub,
            no_vlm=no_vlm,
            limit=limit,
            eyes=eyes,
            shootmode_start=shootmode_start,
            holds=holds,
            end_file=end_file,
            run_name=run_name,
            step_limit=step_limit,
            logs=logs,
            continue_on_error=continue_on_error,
            dat_file=dat_file,
            camera_files=camera_files,
            skip_preflight=skip_preflight,
            skip_calibrate=skip_calibrate,
            **shared_kw,
        )
        base["all_modes"] = True
        base["modes"] = []
        base["skipped"].extend(mode_switch_skipped)
        return base

    combined_steps: list[dict[str, Any]] = []
    combined_selected: list[dict[str, Any]] = []
    combined_skipped: list[dict[str, Any]] = list(mode_switch_skipped)
    combined_env: dict[str, str] = {}
    if per_mode[0]["in_mode"] != "Stills":
        while per_mode[0]["steps"]:
            first_step = per_mode[0]["steps"][0]
            cmd0 = str((first_step.get("run") or [""])[0])
            if "preflight.py" in cmd0 or "settle_probe.py" in cmd0:
                combined_steps.append(per_mode[0]["steps"].pop(0))
            else:
                break
    switch_scan = stills_ready or stills_target
    for p in per_mode:
        combined_env.update(p.get("env") or {})
        m = p["in_mode"]
        if m != "Stills":
            ms_run = f"{run_name}_ms_{_mode_slug(m)}"
            combined_steps.append(_decorate_step(
                {
                    "title": f"switch camera to {m}",
                    "run": [
                        "kit/provers/mode_switch.py",
                        "--to",
                        _MODE_TO_FAMILY.get(m, m),
                        "--keep",
                        "--in",
                        "Stills",
                        "--scan",
                        switch_scan,
                        "--run",
                        ms_run,
                    ],
                },
                stage="mode_switch",
                index=len(combined_steps) + 1,
                run_name=run_name,
                step_limit=step_limit,
                logs=logs,
                continue_on_error=continue_on_error,
            ))
        for stage_entry in p["selected"]:
            combined_selected.append({**stage_entry, "mode": m})
        for sk in p["skipped"]:
            combined_skipped.append({**sk, "mode": m})
        combined_steps.extend(p["steps"])
        if m != "Stills":
            ms_run = f"{run_name}_ms_{_mode_slug(m)}"
            combined_steps.append(_decorate_step(
                {
                    "title": f"restore camera from {m}",
                    "run": ["kit/provers/mode_switch.py", "--restore", "--run", ms_run],
                },
                stage="mode_switch",
                index=len(combined_steps) + 1,
                run_name=run_name,
                step_limit=step_limit,
                logs=logs,
                continue_on_error=continue_on_error,
            ))

    first = per_mode[0]
    return {
        "camera": camera,
        "run_root": paths.shown(run_root),
        "all_modes": True,
        "modes": active_modes,
        "in_mode": ", ".join(active_modes),
        "scan": first["scan"],
        "ready_scan": first["ready_scan"],
        "filled_slot": first["filled_slot"],
        "filled_slots": first.get("filled_slots") or ([first["filled_slot"]] if first.get("filled_slot") else []),
        "filled_slot_source": first["filled_slot_source"],
        "allow": list(allow or ()),
        "profile": profile,
        "link": link,
        "timing_profile": first["timing_profile"],
        "timing_calibrated": first["timing_calibrated"],
        "end": chain_rel_path(end_file, run_root) if end_file else None,
        "env": combined_env,
        "selected": combined_selected,
        "skipped": combined_skipped,
        "steps": combined_steps,
    }


def audit_camera(
    camera: str,
    run_root: Path,
    *,
    scan: str = runner.LATEST_SCAN,
    allow: list[str] | tuple[str, ...] = (),
    eyes: str | None = None,
    link: str = "auto",
    allow_audio: bool = False,
) -> dict[str, Any]:
    """Read-only audit across Stills/Movie/S&Q and coverage.todo returning remaining gaps."""
    from provers import grey_sweep_run

    allow_list = list(allow or ())
    eff_conn = link if link in ("usb", "lan") else None
    doc = _load_public_def(camera)
    has_def = bool(doc)
    has_map = (run_root / "kit2_pass1" / "map_all.json").is_file()
    tables_file = run_root / "kit2_tables" / "tables.json"

    unattended_ready: list[dict[str, Any]] = []
    needs_allow: list[dict[str, Any]] = []
    by_hand_or_hardware: list[dict[str, Any]] = []
    covered_rows: set[tuple[str, ...]] = set()

    if has_map and not tables_file.is_file():
        _, stills_scan = detect_scan(run_root, "Stills", scan, eyes=eyes)
        unattended_ready.append({
            "source": "table_walk",
            "mode": "Stills",
            "reason": "kit2_tables/tables.json not yet built",
            "command": ["kit/table_walk.py", "--scan", stills_scan],
        })

    pending_tables = _pending_table_jobs_count(run_root, doc)
    if pending_tables > 0:
        _, stills_scan = detect_scan(run_root, "Stills", scan, eyes=eyes)
        unattended_ready.append({
            "source": "prove_tables",
            "mode": "Stills",
            "count": pending_tables,
            "reason": f"{pending_tables} table cell job(s) have incomplete proofs in kit2_pass2",
            "command": ["kit/prove_run.py", "--tables", "--picker-sample", "--scan", stills_scan],
        })

    _, stills_scan = detect_scan(run_root, "Stills", scan, eyes=eyes)
    unlock_jobs = pending_unlock_prove_jobs(
        camera,
        run_root,
        in_mode="Stills",
        allow=allow_list,
        scan=stills_scan,
        eyes=eyes,
        allow_audio=allow_audio,
    )
    for job in unlock_jobs:
        unattended_ready.append({
            "source": "unlock_prove",
            "mode": "Stills",
            "id": job["id"],
            "title": job["title"],
            "commands": [st["run"] for st in job["steps"]],
        })
        if job["id"] == "pp_hlg_color_mode":
            covered_rows.add(_norm_row(["Picture Profile", "PP1", "Color Mode"]))
        elif job["id"] in ("iq_raw_file_type", "iq_heif"):
            covered_rows.add(_norm_row(["Image Quality Settings"]))
        elif job["id"] == "var_shutter_set":
            covered_rows.add(_norm_row(["Anti-flicker Set.", "Var. Shutter Set."]))

    for mode_name in ("Stills", "Movie", "S&Q"):
        ready_scan, target_scan = detect_scan(run_root, mode_name, runner.LATEST_SCAN if mode_name != "Stills" else scan, eyes=eyes)
        if ready_scan is None:
            continue
        shoot_modes_req = (
            (["P", "A", "S", "M", AUTO_ALLOW] if has_allow(allow_list, AUTO_ALLOW) else ["P", "A", "S", "M"])
            if mode_name == "Stills" and has_def
            else ()
        )
        sw_plan = grey_sweep_run.build_sweep_jobs(
            camera,
            run_root,
            in_mode_name=mode_name,
            scan_name=target_scan,
            eyes=eyes,
            run_name="kit2_grey_sweep",
            allow=allow_list,
            shoot_modes=shoot_modes_req,
        )
        for job in sw_plan.get("scheduled") or ():
            unattended_ready.append({
                "source": "grey_sweep",
                "mode": mode_name,
                "blocker": job["blocker"],
                "targets": job["targets"],
                "sub_run": job["sub_run"],
            })
        for job in sw_plan.get("option_scheduled") or ():
            unattended_ready.append({
                "source": "grey_sweep_options",
                "mode": mode_name,
                "blocker": job["blocker"],
                "targets": job["targets"],
                "sub_run": job["sub_run"],
            })
        if sw_plan.get("cross_mode_rows"):
            unattended_ready.append({
                "source": "cross_mode_help",
                "mode": mode_name,
                "targets": sw_plan["cross_mode_rows"],
                "sub_run": sw_plan["cross_mode_run"],
            })
        if sw_plan.get("shoot_modes") and sw_plan.get("shoot_mode_rows"):
            unattended_ready.append({
                "source": "grey_sweep_modes",
                "mode": mode_name,
                "shoot_modes": [m["to"] for m in sw_plan["shoot_modes"]],
                "targets": sw_plan["shoot_mode_rows"],
            })
        for sk in sw_plan.get("skipped") or ():
            reason = str(sk.get("reason") or "")
            if "requires explicit --allow" in reason or "never-open" in reason:
                needs_allow.append({
                    "source": "grey_sweep",
                    "mode": mode_name,
                    "blocker": sk.get("blocker"),
                    "targets": sk.get("targets") or (),
                    "reason": reason,
                })

    if has_def:
        from proving import prereq

        with prereq._provers_on_path():
            from provers import mode_switch
        try:
            src = ledger.load_sources(camera, public=False)
            led = ledger.build(camera, src=src, validity=False) if src.definition else None
            items = ledger.todo(led) if led is not None else []
        except Exception:
            items = []
        seen = first_open.seen_record(camera)
        for item in items:
            e = item["entry"]
            rpath = list(e.get("path") or ())
            needs = item.get("needs")
            entry_info = {
                "source": "coverage",
                "mode": e.get("mode") or "Stills",
                "tab": e.get("tab"),
                "group": e.get("group"),
                "path": rpath,
                "status": e.get("status"),
                "needs": needs,
                "next": item.get("next"),
                "yield": item.get("yield"),
                "left": item.get("left"),
                "inferred": item.get("inferred"),
            }
            if needs in ("hand", "decision", "equipment", "kit"):
                by_hand_or_hardware.append(entry_info)
                continue
            if any(safety.link_refused(part, connection=eff_conn) for part in rpath):
                by_hand_or_hardware.append({**entry_info, "reason": "Decision 8 link-conflicting row"})
                continue
            if any(
                rx.search(part) and not safety.transport_lifted(part, connection=eff_conn)
                for part in rpath
                for _, rx in mode_switch.SET_BY_HAND
            ):
                by_hand_or_hardware.append({**entry_info, "reason": "Decision 2/8 owner-only row"})
                continue
            never_parts = [p for p in rpath if safety.path_refused((p,), connection=eff_conn, allow_audio=allow_audio)]
            if any(safety.allow_refused(p) for p in never_parts):
                by_hand_or_hardware.append({**entry_info, "reason": "Decision 2/8/9 never allowed remotely"})
                continue
            if never_parts and not all(has_allow(allow_list, p) for p in never_parts):
                needs_allow.append({**entry_info, "required_allow": never_parts})
                continue
            if safety.path_refused(rpath, allowed=allow_list, connection=eff_conn, allow_audio=allow_audio):
                by_hand_or_hardware.append({**entry_info, "reason": "Decision 2/8/9 never allowed remotely"})
                continue
            if not e.get("unproved_values") and item.get("left", 0) > 0 and e.get("settings"):
                needs_allow.append({**entry_info, "required_allow": [AFREG_ALLOW, MEMORY_ROW]})
                continue
            if _norm_row(rpath) in covered_rows:
                continue
            entry_info["seen_before"] = bool(seen.seen(rpath))
            unattended_ready.append(entry_info)

    return {
        "camera": camera,
        "run_root": paths.shown(run_root),
        "allow": allow_list,
        "unattended_ready": unattended_ready,
        "needs_allow": needs_allow,
        "by_hand_or_hardware": by_hand_or_hardware,
        "summary": {
            "unattended_ready": len(unattended_ready),
            "needs_allow": len(needs_allow),
            "by_hand_or_hardware": len(by_hand_or_hardware),
        },
    }


def format_audit_text(audit: dict[str, Any]) -> str:
    """Format a concise human-readable audit report."""
    s = audit["summary"]
    lines = [
        f"audit: {audit['camera']} ({audit['run_root']}/)",
        f"allow: {audit['allow'] or '(none)'}",
        f"unattended_ready ({s['unattended_ready']}):",
    ]
    for item in audit["unattended_ready"]:
        src = item.get("source")
        mode = item.get("mode", "?")
        if src == "grey_sweep":
            lines.append(f"  - [{mode}] sweep {' > '.join(item['blocker'])} -> {len(item['targets'])} target(s)")
        elif src == "grey_sweep_options":
            lines.append(f"  - [{mode}] option sweep {' > '.join(item['blocker'])} -> {len(item['targets'])} target(s)")
        elif src == "grey_sweep_modes":
            lines.append(
                f"  - [{mode}] shoot modes {','.join(item['shoot_modes'])} -> {len(item['targets'])} target(s)"
            )
        elif src == "cross_mode_help":
            lines.append(f"  - [{mode}] cross-mode help looks: {len(item['targets'])} row(s)")
        elif src == "unlock_prove":
            lines.append(f"  - [{mode}] unlock_prove {item['id']}: {item['title']}")
        elif src == "coverage":
            lines.append(
                f"  - [{mode}] coverage {' > '.join(item['path'])} ({item['status']}; {item['needs']}; "
                f"seen={item.get('seen_before')})"
            )
        else:
            lines.append(f"  - [{mode}] {src}: {item.get('reason') or ''}")
    lines.append(f"needs_allow ({s['needs_allow']}):")
    for item in audit["needs_allow"]:
        label = " > ".join(item.get("path") or item.get("blocker") or ())
        lines.append(f"  - [{item.get('mode', '?')}] {item.get('source')}: {label} ({item.get('reason') or item.get('required_allow')})")
    lines.append(f"by_hand_or_hardware ({s['by_hand_or_hardware']}):")
    for item in audit["by_hand_or_hardware"]:
        lines.append(f"  - [{item.get('mode', '?')}] {' > '.join(item.get('path') or ())} ({item.get('needs')}: {item.get('status')})")
    return "\n".join(lines)


def _toml_str(value: str) -> str:
    return json.dumps(str(value), ensure_ascii=False)


def render_chain_toml(plan: dict[str, Any], name: str | None = None) -> str:
    """Render `plan` as a UTF-8 TOML file accepted by `kit/tools/chain.py`."""
    chain_name = name or f"unattended_{plan['camera']}"
    lines = [
        "# Generated by kit/tools/unattended.py; executed via kit/tools/chain.py",
        f"name = {_toml_str(chain_name)}",
    ]
    if plan.get("end"):
        lines.append(f"end = {_toml_str(plan['end'])}")
    env = plan.get("env") or {}
    if env:
        lines.append("")
        lines.append("[env]")
        for k, v in env.items():
            lines.append(f"{k} = {_toml_str(str(v))}")
    for step in plan.get("steps") or ():
        lines.append("")
        lines.append("[[step]]")
        lines.append(f"title = {_toml_str(step['title'])}")
        if "upload" in step:
            lines.append(f"upload = {_toml_str(step['upload'])}")
        else:
            argv = ", ".join(_toml_str(arg) for arg in step["run"])
            lines.append(f"run = [{argv}]")
        for key in ("log", "stop"):
            if key in step:
                lines.append(f"{key} = {_toml_str(step[key])}")
        if "limit" in step:
            lines.append(f"limit = {int(step['limit'])}")
        if step.get("go_on_after_error") is True:
            lines.append("go_on_after_error = true")
    lines.append("")
    return "\n".join(lines)


def validate_chain_toml(toml_text: str) -> dict[str, Any]:
    """Validate generated TOML syntax and `chain.py` invariants (`marks_refused`, no `runs/` paths)."""
    doc = tomllib.loads(toml_text)
    steps = doc.get("step", [])
    refused = chain.marks_refused(steps)
    if refused:
        raise ValueError(refused)

    def _check_rel(value: Any, where: str) -> None:
        if isinstance(value, str) and not Path(value).is_absolute() and Path(value).parts[:1] == ("runs",):
            raise ValueError(f"{where}: chain TOML path must not start with 'runs/': {value!r}")

    _check_rel(doc.get("end"), "end")
    for idx, step in enumerate(steps, 1):
        for field in ("upload", "log", "stop"):
            if field in step:
                _check_rel(step[field], f"step {idx}.{field}")
    return doc


def format_plan_text(plan: dict[str, Any]) -> str:
    """Format a concise human-readable plan summary."""
    lines = [
        f"camera: {plan['camera']} ({plan['run_root']}/)",
        f"mode: {plan['in_mode']}   scan: {plan['scan']}"
        + (" (ready)" if plan["ready_scan"] else " (not yet scanned)"),
        f"filled slot: {plan['filled_slot'] or '(none)'}"
        + (f" (from {plan['filled_slot_source']})" if plan["filled_slot_source"] else ""),
        f"allow: {plan['allow'] or '(none)'}",
        f"scheduled stages ({len(plan['selected'])}, {len(plan['steps'])} steps):",
    ]
    step_no = 0
    for stage_entry in plan["selected"]:
        m_prefix = f"[{stage_entry['mode']}] " if "mode" in stage_entry else ""
        lines.append(f"  + {m_prefix}{stage_entry['stage']}")
        for step in stage_entry["steps"]:
            step_no += 1
            lines.append(f"      {step_no:2d}. {step['title']}: {' '.join(step['run'])}")
    if plan["skipped"]:
        lines.append(f"skipped stages ({len(plan['skipped'])}):")
        for item in plan["skipped"]:
            m_prefix = f"[{item['mode']}] " if "mode" in item else ""
            lines.append(f"  - {m_prefix}{item['stage']}: {item['reason']}")
    return "\n".join(lines)


def write_status_file(
    status_path: str | Path,
    plan: dict[str, Any],
    *,
    mode: str,
    chain_path: Path | None,
    returncode: int,
) -> Path:
    """Write a machine-readable JSON status summary atomically."""
    out_path = Path(status_path)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    payload = {
        "camera": plan["camera"],
        "in_mode": plan["in_mode"],
        "mode": mode,
        "scan": plan["scan"],
        "ready_scan": plan["ready_scan"],
        "filled_slot": plan["filled_slot"],
        "allow": plan["allow"],
        "planned_stages": [item["stage"] for item in plan["selected"]],
        "skipped": plan["skipped"],
        "step_count": len(plan["steps"]),
        "chain_path": str(chain_path) if chain_path is not None else None,
        "returncode": returncode,
        "timestamp_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
    }
    atomic.atomic_write_text(out_path, json.dumps(payload, indent=2, ensure_ascii=False) + "\n")
    return out_path


def build_parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(
        description="Unified CLI orchestrator for unattended Camset mapping chains.",
    )
    ap.add_argument("--camera", default=None, help="camera key (<model>_fw<fw>)")
    ap.add_argument(
        "--in",
        dest="in_mode",
        default="Stills",
        type=runner.scan_mode,
        help="shooting mode whose menu is mapped (Stills, Movie, S&Q; default: Stills)",
    )
    ap.add_argument("--scan", default=runner.LATEST_SCAN, help="page scan folder name or 'latest'")
    ap.add_argument(
        "--allow",
        action="append",
        default=[],
        metavar="ROW",
        help=(
            "explicit owner allowance for never-open rows/actions ("
            "'Camera Set. Memory', 'Reg. Custom Shoot Set', 'Focus Magnifier', "
            "'Enlarge Screen', 'Fn hold on the shooting screen', "
            "\"Focus Area's SET\", 'Custom box Reset', 'Add Item', 'Picture Profile Reset')"
        ),
    )
    ap.add_argument("--plan", action="store_true", help="print the planned and skipped stages and exit 0")
    ap.add_argument("--audit", action="store_true", help="read-only gap audit across Stills/Movie/S&Q and coverage")
    ap.add_argument("--all-modes", action="store_true", help="plan/run across all ready modes (Stills, Movie, S&Q)")
    ap.add_argument("--dry", action="store_true", help="validate chain TOML and run chain.py --dry without camera")
    ap.add_argument("--json", action="store_true", help="with --plan, print JSON plan to stdout")
    ap.add_argument("--write-chain", default=None, metavar="PATH", help="write validated chain TOML to PATH")
    ap.add_argument("--status-file", default=None, metavar="PATH", help="write JSON run summary to PATH")
    ap.add_argument("--stages", nargs="+", choices=STAGES, default=None, help="only consider these stages")
    ap.add_argument("--skip", nargs="+", choices=STAGES, default=None, help="omit these stages")
    ap.add_argument("--from", dest="start_from", choices=STAGES, default=None, help="start from this stage")
    ap.add_argument("--rescan", action="store_true", help="force page_scan even when a ready scan exists")
    ap.add_argument("--custom-sub", action="store_true", help="pass --custom-sub to disp_run.py (Decision 24)")
    ap.add_argument("--no-vlm", action="store_true", help="omit --vlm on page_model.py during page_scan")
    ap.add_argument(
        "--limit",
        type=int,
        default=0,
        help="cap rows/areas/items on crawl, pass2, afreg, framepos, memreg, memreg_shutter, memreg_aperture, mymenu, and grey_sweep",
    )
    ap.add_argument("--eyes", choices=("hdmi", "osd", "osd-all"), default=None, help="eyes passed to prove_run.py")
    ap.add_argument("--shootmode-start", default=None, metavar="PATH", help="dial-menu start DAT for shootmode stage")
    ap.add_argument("--holds", nargs="+", type=int, choices=(1, 2, 3), default=[1], help="holds for customshoot stage")
    ap.add_argument("--end", default=None, metavar="PATH", help="owner DAT file uploaded at the end of the chain")
    ap.add_argument("--run", default="kit2_unattended", help="run prefix inside runs/<camera>/ (default: kit2_unattended)")
    ap.add_argument("--step-limit", type=int, default=0, metavar="SECONDS", help="per-step limit in seconds")
    ap.add_argument("--logs", action="store_true", help="write per-step logs under --run directory")
    ap.add_argument(
        "--continue-on-error",
        action="store_true",
        help="set go_on_after_error = true on non-upload steps",
    )
    ap.add_argument(
        "--profile",
        choices=("reduced", "full"),
        default="reduced",
        help="proving profile: reduced (default, statistical sampling) or full (every option)",
    )
    ap.add_argument(
        "--link",
        choices=("auto", "lan", "usb"),
        default="auto",
        help="camera connection transport: auto (default), lan, or usb",
    )
    ap.add_argument("--allow-audio", action="store_true", help="allow remote audio settings (requires headphones)")
    ap.add_argument("--headphones", action="store_true", help="confirm headphones are plugged in (enables audio)")
    ap.add_argument("--high-temp", action="store_true", help="confirm High Auto Power OFF Temp. usage for preflight")
    ap.add_argument("--keep-standard-temp", action="store_true", help="allow Standard Auto Power OFF Temp. in preflight")
    ap.add_argument("--allow-battery", action="store_true", help="allow running without external/charging power")
    ap.add_argument("--skip-preflight", action="store_true", help="omit preflight readiness check stage")
    ap.add_argument("--recalibrate", action="store_true", help="force PC timing calibration stage even when private/config.json already has it")
    ap.add_argument("--skip-calibrate", action="store_true", help="omit PC timing calibration stage")
    ap.add_argument("--skip-settled", action="store_true", help="pass --skip-settled to prove_run.py")
    ap.add_argument("--never-enter-grey", action="store_true", help="pass --never-enter-grey to prove_run.py")
    ap.add_argument(
        "--include-aperture",
        action="store_true",
        help="also schedule memreg_aperture (moves lens aperture blades; requires --allow 'Camera Set. Memory', ADR 0002)",
    )
    return ap


def _run_chain(args: list[str], camera: str) -> subprocess.CompletedProcess:
    env = {**os.environ, "PYTHONUTF8": "1", paths.ENV: camera}
    return subprocess.run(
        [sys.executable, "-u", str(_TOOLS_DIR / "chain.py"), *args],
        cwd=ROOT,
        env=env,
        text=True,
    )


def main(argv=None) -> int:
    ap = build_parser()
    a = ap.parse_args(argv)
    camera, run_root = resolve_camera(a.camera)
    if a.audit:
        audit = audit_camera(
            camera,
            run_root,
            scan=a.scan,
            allow=a.allow,
            eyes=a.eyes,
            link=a.link,
            allow_audio=bool(a.allow_audio or a.headphones),
        )
        if a.json:
            print(json.dumps(audit, indent=2, ensure_ascii=False))
        else:
            print(format_audit_text(audit))
        return 0

    plan_fn = build_multi_mode_plan if a.all_modes else build_plan
    plan_kwargs: dict[str, Any] = dict(
        scan=a.scan,
        allow=a.allow,
        stages=a.stages,
        skip=a.skip,
        start_from=a.start_from,
        rescan=a.rescan,
        custom_sub=a.custom_sub,
        no_vlm=a.no_vlm,
        limit=a.limit,
        eyes=a.eyes,
        shootmode_start=a.shootmode_start,
        holds=a.holds,
        end_file=a.end,
        run_name=a.run,
        step_limit=a.step_limit,
        logs=a.logs,
        continue_on_error=a.continue_on_error,
        profile=a.profile,
        link=a.link,
        allow_audio=a.allow_audio,
        headphones=a.headphones,
        high_temp=a.high_temp,
        keep_standard_temp=a.keep_standard_temp,
        allow_battery=a.allow_battery,
        skip_preflight=a.skip_preflight,
        recalibrate=a.recalibrate,
        skip_calibrate=a.skip_calibrate,
        skip_settled=a.skip_settled,
        never_enter_grey=a.never_enter_grey,
        include_aperture=a.include_aperture,
    )
    if not a.all_modes:
        plan_kwargs["in_mode"] = a.in_mode
    plan = plan_fn(camera, run_root, **plan_kwargs)

    if a.plan:
        if a.json:
            print(json.dumps(plan, indent=2, ensure_ascii=False))
        else:
            print(format_plan_text(plan))
        if a.status_file:
            write_status_file(a.status_file, plan, mode="plan", chain_path=None, returncode=0)
        return 0

    toml_text = render_chain_toml(plan)
    validate_chain_toml(toml_text)

    if a.write_chain and not a.dry:
        out_path = Path(a.write_chain)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(toml_text, encoding="utf-8", newline="\n")
        chain.load(out_path)
        print(f"wrote {out_path} ({len(plan['steps'])} steps)")
        if a.status_file:
            write_status_file(a.status_file, plan, mode="write_chain", chain_path=out_path, returncode=0)
        return 0

    if a.dry:
        if a.write_chain:
            chain_path = Path(a.write_chain)
            chain_path.parent.mkdir(parents=True, exist_ok=True)
            chain_path.write_text(toml_text, encoding="utf-8", newline="\n")
            res = _run_chain(["--dry", str(chain_path)], camera)
            if a.status_file:
                write_status_file(a.status_file, plan, mode="dry", chain_path=chain_path, returncode=res.returncode)
            return res.returncode
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp_chain = Path(tmpdir) / "chain.toml"
            tmp_chain.write_text(toml_text, encoding="utf-8", newline="\n")
            res = _run_chain(["--dry", str(tmp_chain)], camera)
            if a.status_file:
                write_status_file(a.status_file, plan, mode="dry", chain_path=None, returncode=res.returncode)
            return res.returncode

    if not plan["steps"]:
        print("nothing to run: all requested stages were skipped")
        if a.status_file:
            write_status_file(a.status_file, plan, mode="execute", chain_path=None, returncode=0)
        return 0

    run_dir = run_root / a.run
    run_dir.mkdir(parents=True, exist_ok=True)
    chain_path = run_dir / "chain.toml"
    chain_path.write_text(toml_text, encoding="utf-8", newline="\n")
    chain.load(chain_path)
    res = _run_chain([str(chain_path)], camera)
    if a.status_file:
        write_status_file(a.status_file, plan, mode="execute", chain_path=chain_path, returncode=res.returncode)
    return res.returncode


if __name__ == "__main__":
    sys.exit(main())

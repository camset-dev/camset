#!/usr/bin/env python3
"""Identify equipment-, accessory-, and remote-session-gated menu rows and diff post-hardware sweeps.

Camera-agnostic helper (no hardcoded record IDs): inspects a coverage ledger or JSON report to
group rows waiting on hardware changes (flash, HDMI, lens, audio shoe, battery grip, viewfinder)
or active remote links, compares post-hardware look logs, and performs safe additive value merges.
"""
from __future__ import annotations

import argparse
import collections
import json
import sys
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import coverage, paths, safety  # noqa: E402

GATED_STATUSES = frozenset({"needs equipment", "greyed in state"})


def _row_path_str(entry: dict[str, Any]) -> str:
    p = entry.get("path") or ()
    return " > ".join(str(x) for x in p) if isinstance(p, (list, tuple)) else str(p)


def _normalize_category(entry: dict[str, Any]) -> str | None:
    """Return the normalized hardware/session category gating `entry`, or None."""
    status = entry.get("status")
    if status not in GATED_STATUSES:
        return None
    eq = entry.get("equipment")
    if isinstance(eq, str) and eq.strip():
        return eq.strip()
    blocker = entry.get("blocker")
    if isinstance(blocker, dict):
        if isinstance(blocker.get("equipment"), str) and blocker["equipment"].strip():
            return blocker["equipment"].strip()
        if isinstance(blocker.get("remote"), str) and blocker["remote"].strip():
            return "remote session"
    for text_field in (entry.get("reason"), entry.get("sony_note"), entry.get("header")):
        if not text_field:
            continue
        found = coverage.equipment_in(text_field)
        if found:
            return found
        if safety.NOTICE_REMOTE.search(str(text_field)):
            return "remote session"
    if status == "needs equipment":
        return "equipment (unspecified)"
    return None


def find_gated_rows(coverage_doc: dict[str, Any]) -> dict[str, list[dict[str, Any]]]:
    """Group coverage rows blocked by external hardware or a remote session by requirement."""
    grouped: dict[str, list[dict[str, Any]]] = collections.defaultdict(list)
    for row in coverage_doc.get("rows") or ():
        if not isinstance(row, dict):
            continue
        cat = _normalize_category(row)
        if cat is None:
            continue
        grouped[cat].append({
            "mode": row.get("mode") or "",
            "tab": row.get("tab") or "",
            "group": row.get("group") or "",
            "path": list(row.get("path") or ()),
            "path_str": _row_path_str(row),
            "status": row.get("status") or "",
            "blocker": row.get("blocker"),
            "equipment": row.get("equipment"),
            "reason": row.get("reason") or row.get("sony_note") or "",
        })
    for cat in grouped:
        grouped[cat].sort(key=lambda r: (r["mode"], r["tab"], r["path_str"]))
    return dict(sorted(grouped.items()))


def classify_unlocked(
    before_rows: list[dict[str, Any]],
    looks: list[dict[str, Any]],
) -> dict[str, list[dict[str, Any]]]:
    """Classify baseline gated rows against post-hardware look observations."""
    latest_by_path: dict[tuple[str, tuple[str, ...]], dict[str, Any]] = {}
    latest_any_mode: dict[tuple[str, ...], dict[str, Any]] = {}
    for lk in looks or ():
        path = tuple(str(x) for x in (lk.get("path") or ()))
        if not path:
            continue
        mode = str(lk.get("mode") or "")
        latest_by_path[(mode, path)] = lk
        latest_any_mode[path] = lk

    unlocked: list[dict[str, Any]] = []
    still_gated: list[dict[str, Any]] = []
    unchanged: list[dict[str, Any]] = []

    for row in before_rows or ():
        path = tuple(str(x) for x in (row.get("path") or ()))
        mode = str(row.get("mode") or "")
        lk = latest_by_path.get((mode, path)) or latest_any_mode.get(path)
        item = {
            "mode": mode,
            "path": list(path),
            "path_str": " > ".join(path),
            "before_status": row.get("status") or "",
        }
        if lk is None:
            unchanged.append(item)
            continue
        res = str(lk.get("result") or "")
        item["after_result"] = res
        item["blocker"] = lk.get("blocker")
        if res in ("looked", "changed", "no_change"):
            item["options"] = lk.get("options") or []
            unlocked.append(item)
        elif res in ("greyed", "refused"):
            still_gated.append(item)
        else:
            unchanged.append(item)
    return {
        "unlocked": unlocked,
        "still_gated": still_gated,
        "unchanged": unchanged,
    }


def merge_additive_values(
    existing: list[list[Any]],
    observed: list[list[Any]],
) -> dict[str, Any]:
    """Merge `[code, label]` value pairs additively without overwriting existing meanings."""
    by_code: dict[Any, str] = {}
    for pair in existing or ():
        if isinstance(pair, (list, tuple)) and len(pair) >= 2:
            by_code[pair[0]] = str(pair[1])

    added: list[list[Any]] = []
    conflicts: list[dict[str, Any]] = []
    for pair in observed or ():
        if not isinstance(pair, (list, tuple)) or len(pair) < 2:
            continue
        code, label = pair[0], str(pair[1])
        if code not in by_code:
            by_code[code] = label
            added.append([code, label])
        elif by_code[code] != label:
            conflicts.append({"value": code, "existing": by_code[code], "observed": label})

    merged = [
        [code, lab]
        for code, lab in sorted(
            by_code.items(),
            key=lambda kv: (0, kv[0], "") if isinstance(kv[0], (int, float)) else (1, 0, str(kv[0])),
        )
    ]
    return {"merged": merged, "added": added, "conflicts": conflicts}


def _suggested_commands(category: str, rows: list[dict[str, Any]]) -> list[str]:
    cmds: list[str] = []
    for row in rows:
        leaf = row["path"][-1] if row.get("path") else ""
        path_str = row.get("path_str") or leaf
        if not leaf:
            continue
        if safety.never_open(leaf):
            cmds.append(f"# Manual check (safety rule on {leaf!r}): observe and download/record via kit/tools/coverage.py --record")
        else:
            cmds.append(f".venv/bin/python3 kit/drive.py --path {path_str!r} --press right")
            cmds.append(f".venv/bin/python3 kit/prove_run.py --rows {leaf!r}")
    return cmds


def _load_coverage_doc(camera: str | None, cov_path: Path | None) -> tuple[str, dict[str, Any]]:
    if cov_path is not None:
        doc = json.loads(cov_path.read_text(encoding="utf-8"))
        return str(doc.get("camera") or camera or cov_path.stem), doc
    cam = camera or (paths.camera() or (None,))[0]
    if not cam:
        sys.exit(paths.no_camera_message())
    led = coverage.build(cam, public=False)
    return cam, coverage.private_doc(led) if led.src.private else coverage.public_doc(led)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="Inspect equipment/remote-gated menu rows and plan sweeps.")
    ap.add_argument("--camera", help="Camera key (<model>_fw<fw>).")
    ap.add_argument("--coverage", type=Path, help="Optional coverage JSON file (public or private ledger).")
    ap.add_argument("--list", action="store_true", help="List gated rows grouped by equipment/remote category (default).")
    ap.add_argument("--probe", action="store_true", help="Print suggested follow-up commands for the selected --equipment.")
    ap.add_argument("--equipment", help="Filter to one equipment category (case-insensitive substring).")
    ap.add_argument("-o", "--out", type=Path, help="Write JSON report to this path.")
    args = ap.parse_args(argv)

    cam, cov_doc = _load_coverage_doc(args.camera, args.coverage)
    grouped = find_gated_rows(cov_doc)
    if args.equipment:
        needle = args.equipment.lower()
        grouped = {k: v for k, v in grouped.items() if needle in k.lower()}

    report = {
        "camera": cam,
        "categories": len(grouped),
        "total_rows": sum(len(v) for v in grouped.values()),
        "gated": grouped,
    }
    if args.out is not None:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        print(f"wrote {args.out}")

    print(f"equipment_sweep ({cam}): {report['categories']} categories, {report['total_rows']} gated rows")
    for cat, rows in grouped.items():
        print(f"  [{cat}] ({len(rows)} rows)")
        for r in rows[:15]:
            mode_tag = f"{r['mode']} > " if r["mode"] else ""
            print(f"    - {mode_tag}{r['path_str']} ({r['status']})")
        if len(rows) > 15:
            print(f"    ... +{len(rows) - 15} more")
        if args.probe:
            for cmd in _suggested_commands(cat, rows[:10]):
                print(f"      {cmd}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

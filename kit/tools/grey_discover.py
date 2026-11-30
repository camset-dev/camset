#!/usr/bin/env python3
"""Turn grey-vs-white harvest findings into safe discovery plans and Playbook Phase 3 inactive_if rules.

Camera-agnostic tool (zero hardcoded record IDs or firmware knowledge): builds discovery plans
that respect camkit.safety (identity_row, never_open) and provers.mode_switch.SET_BY_HAND so
restricted blockers stay manual-only, and validates candidate grey-out observations for contradictions
and completeness before proposing inactive_if rules.
"""
from __future__ import annotations

import argparse
import collections
import json
import sys
from pathlib import Path
from typing import Any

_KIT_DIR = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(_KIT_DIR))
sys.path.insert(0, str(_KIT_DIR / "provers"))
from camkit import coverage, definitions, paths, safety  # noqa: E402
from provers import mode_switch  # noqa: E402
from tools import grey_harvest  # noqa: E402


def _manual_restriction(label: str | None) -> str | None:
    """Return restriction reason if `label` may not be changed by an automated prover, else None."""
    if not label:
        return None
    for fn in (safety.identity_row, safety.never_open):
        why = fn(label)
        if why:
            return why
    for words, rx in mode_switch.SET_BY_HAND:
        if rx.search(label):
            return words
    return None


def _known_row_labels(defn: dict[str, Any] | None) -> set[str]:
    labels: set[str] = set()
    for s in (defn or {}).get("settings") or ():
        if s.get("name"):
            labels.add(str(s["name"]))
        for part in s.get("row") or ():
            if isinstance(part, str) and part:
                labels.add(part)
    for m in (defn or {}).get("menu") or ():
        if isinstance(m, dict) and m.get("label"):
            labels.add(str(m["label"]))
    return labels


def build_discovery_plan(
    harvest_report: dict[str, Any],
    defn: dict[str, Any] | None = None,
) -> dict[str, Any]:
    """Turn harvested grey/white contrasts into prioritized automated vs manual-only verification steps."""
    known_labels = _known_row_labels(defn)
    by_key = {s["key"]: s for s in (defn or {}).get("settings") or () if s.get("key")}
    automated: list[dict[str, Any]] = []
    manual_only: list[dict[str, Any]] = []
    unmapped_total = 0

    for item in harvest_report.get("findings") or ():
        if item.get("already_mapped"):
            continue
        unmapped_total += 1
        notices = item.get("notices") or []
        notice_blocker = next(
            (b for n in notices if (b := coverage.blocker_of(n, known_labels)) is not None),
            None,
        )
        ranked: list[dict[str, Any]] = []
        any_manual = False
        manual_reasons: list[str] = []

        if notice_blocker:
            if notice_blocker.get("equipment") or notice_blocker.get("remote"):
                any_manual = True
                manual_reasons.append(f"notice names {notice_blocker}")
            elif notice_blocker.get("row"):
                why = _manual_restriction(notice_blocker["row"])
                if why:
                    any_manual = True
                    manual_reasons.append(f"{notice_blocker['row']}: {why}")

        for cand in item.get("candidates") or ():
            ckey = str(cand.get("key") or "")
            cname = cand.get("name") or (by_key.get(ckey) or {}).get("name")
            crow = (by_key.get(ckey) or {}).get("row") or []
            why = _manual_restriction(cname) or (
                _manual_restriction(crow[-1]) if crow else None
            )
            c_entry = {
                "key": ckey,
                "name": cname,
                "in_all_pairs": bool(cand.get("in_all_pairs")),
                "pair_hits": int(cand.get("pair_hits") or 0),
                "pair_total": int(cand.get("pair_total") or 0),
                "grey_values": list(cand.get("grey_values") or ()),
                "white_values": list(cand.get("white_values") or ()),
                "manual_only": bool(why),
                **({"manual_reason": why} if why else {}),
            }
            ranked.append(c_entry)

        top = ranked[0] if ranked else None
        is_manual = any_manual or (top is not None and top["manual_only"])
        if top and top["manual_only"] and top.get("manual_reason"):
            manual_reasons.append(f"{top.get('name') or top['key']}: {top['manual_reason']}")

        step = {
            "mode": item.get("mode") or "Any",
            "path": list(item.get("path") or ()),
            "grey_states": int(item.get("grey_states") or 0),
            "white_states": int(item.get("white_states") or 0),
            "common_candidate_count": int(item.get("common_candidate_count") or 0),
            "notice_blocker": notice_blocker,
            "candidates": ranked,
            "manual_only": is_manual,
            **({"manual_reasons": manual_reasons} if manual_reasons else {}),
        }
        (manual_only if is_manual else automated).append(step)

    return {
        "total_unmapped": unmapped_total,
        "automated": automated,
        "manual_only": manual_only,
    }


def propose_rules(
    target_path: list[str],
    blocker_key: str,
    all_blocker_values: list[int],
    observations: list[dict[str, Any]],
) -> dict[str, Any]:
    """Validate observed blocker values against Playbook Phase 3 and emit a clean rule or refusal."""
    seen: dict[int, set[str]] = collections.defaultdict(set)
    for obs in observations or ():
        if not isinstance(obs, dict):
            continue
        bval = obs.get("blocker_value")
        drawn = obs.get("drawn")
        if isinstance(bval, int) and not isinstance(bval, bool) and drawn in ("grey", "white"):
            seen[bval].add(drawn)

    conflicts = sorted(v for v, states in seen.items() if len(states) > 1)
    if conflicts:
        return {
            "target": list(target_path),
            "blocker_key": blocker_key,
            "status": "contradiction",
            "conflicting_values": conflicts,
        }

    expected = sorted({v for v in all_blocker_values if isinstance(v, int) and not isinstance(v, bool)})
    missing = [v for v in expected if v not in seen]
    if missing:
        return {
            "target": list(target_path),
            "blocker_key": blocker_key,
            "status": "incomplete",
            "missing_values": missing,
        }

    grey_values = sorted(v for v, states in seen.items() if states == {"grey"})
    white_values = sorted(v for v, states in seen.items() if states == {"white"})
    if not grey_values:
        return {
            "target": list(target_path),
            "blocker_key": blocker_key,
            "status": "always_white",
            "white_values": white_values,
        }

    return {
        "target": list(target_path),
        "blocker_key": blocker_key,
        "status": "rule",
        "inactive_if": {"setting": blocker_key, "values": grey_values},
        "white_values": white_values,
    }


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="Build safe grey-out discovery plans and validate Phase 3 rule proposals.")
    ap.add_argument("--camera", help="Camera key (<model>_fw<fw>) under runs/.")
    ap.add_argument("--runs-dir", type=Path, help="Explicit runs/<camera>/ directory (overrides --camera).")
    ap.add_argument("--definition", type=Path, help="Optional definition JSON path.")
    ap.add_argument("--harvest", type=Path, help="Optional precomputed grey_harvest JSON file.")
    ap.add_argument("--plan", action="store_true", help="Build and print prioritized grey discovery plan (default).")
    ap.add_argument("--propose", type=Path, help="Validate blocker observations JSON and propose an inactive_if rule.")
    ap.add_argument("-o", "--out", type=Path, help="Write JSON output to this path.")
    args = ap.parse_args(argv)

    if args.propose is not None:
        payload = json.loads(args.propose.read_text(encoding="utf-8"))
        out = propose_rules(
            payload.get("target") or payload.get("target_path") or [],
            str(payload.get("blocker_key") or ""),
            list(payload.get("all_blocker_values") or []),
            list(payload.get("observations") or []),
        )
        if args.out is not None:
            args.out.parent.mkdir(parents=True, exist_ok=True)
            args.out.write_text(json.dumps(out, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
            print(f"wrote {args.out}")
        print(json.dumps(out, indent=2, ensure_ascii=False))
        return 0 if out["status"] in ("rule", "always_white") else 1

    runs_root = args.runs_dir if args.runs_dir is not None else paths.run_root(args.camera)
    camera_key = args.camera or (runs_root.name if paths.KEY.match(runs_root.name) else None)
    defn = definitions.load_public(args.definition) if args.definition else (
        definitions.load_public(definitions.path(camera_key)) if camera_key and definitions.path(camera_key).is_file() else None
    )
    harvest_report = json.loads(args.harvest.read_text(encoding="utf-8")) if args.harvest else grey_harvest.harvest(runs_root, definition=defn)
    plan = build_discovery_plan(harvest_report, defn=defn)

    if args.out is not None:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(json.dumps(plan, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        print(f"wrote {args.out}")

    print(
        f"grey_discover ({runs_root.name}): unmapped={plan['total_unmapped']}, "
        f"automated={len(plan['automated'])}, manual_only={len(plan['manual_only'])}"
    )
    for bucket_name in ("automated", "manual_only"):
        for step in plan[bucket_name][:15]:
            top = (step["candidates"] or [None])[0]
            cand_str = (
                f"{top['key']}({top['name'] or '?'},{top['pair_hits']}/{top['pair_total']})"
                if top else "no diff candidate"
            )
            tag = "AUTO" if not step["manual_only"] else "MANUAL"
            print(f"  [{tag:6s}] [{step['mode']}] {' > '.join(step['path'])}: {cand_str}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

#!/usr/bin/env python3
"""Harvest greyed-out vs unlocked observations and rank candidate blocker records offline."""
from __future__ import annotations

import argparse
import json
import sys
from collections import Counter, defaultdict
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import camset, definitions, grey_obs, jsonl, paths  # noqa: E402

OBS_FILENAME = grey_obs.OBS_FILE


def _resolve_dat(run_dir: Path, name: str | None) -> Path | None:
    if not name:
        return None
    p = Path(name)
    if p.is_absolute():
        return p if p.is_file() else None
    for cand in (run_dir / name, run_dir / "dat" / name):
        if cand.is_file():
            return cand
    return None


def _single_crawl_before_dat(run_dir: Path) -> Path | None:
    dat_dir = run_dir / "dat"
    if not dat_dir.is_dir():
        return None
    befores = sorted(dat_dir.glob("*_before.DAT"))
    if len(befores) != 1:
        return None
    return befores[0]


def _decode_mode_from_dat(cs: camset.Camset, live_mode_def: dict[str, Any] | None) -> str | None:
    if not live_mode_def:
        return None
    key = str(live_mode_def.get("key") or "")
    modes = live_mode_def.get("modes") or {}
    if not key.startswith("global:0x") or not modes:
        return None
    try:
        rec_id = int(key.split(":")[1].split("[")[0], 16)
    except (IndexError, ValueError):
        return None
    rec = cs.get(0, rec_id)
    if rec is None or not rec.raw:
        return None
    val = int.from_bytes(rec.raw[:min(len(rec.raw), 4)], "little", signed=False)
    return modes.get(str(val))


def _load_dat_cached(
    dat_path: Path,
    cache: dict[Path, tuple[camset.Camset, str] | None],
) -> tuple[camset.Camset, str] | None:
    resolved = dat_path.resolve()
    if resolved in cache:
        return cache[resolved]
    try:
        sha = grey_obs.file_sha256(resolved)
        cs = camset.read(resolved, check=False)
    except (OSError, ValueError):
        cache[resolved] = None
        return None
    if not sha:
        cache[resolved] = None
        return None
    val = (cs, sha)
    cache[resolved] = val
    return val


def _extra_volatile_keys(definition: dict[str, Any] | None) -> set[str]:
    cam = (definition or {}).get("camera") or {}
    raw = cam.get("volatile_records") or ()
    return {str(k) for k in raw if isinstance(k, str)}


def _collect_observations(runs_root: Path) -> list[dict[str, Any]]:
    """Collect normalized grey/white observations from direct logs and retrospective run logs."""
    obs: list[dict[str, Any]] = []
    if not runs_root.is_dir():
        return obs

    for run_dir in sorted(p for p in runs_root.iterdir() if p.is_dir()):
        obs_file = run_dir / OBS_FILENAME
        if obs_file.is_file():
            for entry in jsonl.read(obs_file, bad="skip"):
                if entry.get("drawn") in ("grey", "white") and entry.get("path"):
                    dat_p = _resolve_dat(run_dir, entry.get("dat"))
                    if dat_p is not None:
                        obs.append({
                            "source": entry.get("source") or "obs",
                            "run": run_dir.name,
                            "mode": entry.get("mode"),
                            "path": list(entry["path"]),
                            "option": entry.get("option"),
                            "drawn": entry["drawn"],
                            "dat_path": dat_p,
                            "notice": entry.get("notice"),
                        })
            continue

        # Retrospective fallback for runs created before passive grey_obs logging
        gr_file = run_dir / "greyrows.jsonl"
        if gr_file.is_file():
            for o in jsonl.read(gr_file, bad="skip"):
                if o.get("kit_set") or not o.get("path"):
                    continue
                dat_p = _resolve_dat(run_dir, o.get("start"))
                if dat_p is None:
                    continue
                outcome = str(o.get("outcome") or "")
                nt = grey_obs.notice_text(o.get("notice"))
                if outcome in ("drawn grey", "help only", "help gave a reason") or grey_obs.is_grey_notice(nt):
                    drawn = "grey"
                elif outcome == "not drawn grey":
                    drawn = "white"
                else:
                    continue
                obs.append({
                    "source": "greyrow",
                    "run": run_dir.name,
                    "mode": o.get("mode"),
                    "path": list(o["path"]),
                    "option": None,
                    "drawn": drawn,
                    "dat_path": dat_p,
                    "notice": nt,
                })

        pr_file = run_dir / "proofs.jsonl"
        if pr_file.is_file():
            prev_dat_by_attempt: dict[str, Path] = {}
            for o in jsonl.read(pr_file, bad="skip"):
                path = o.get("path")
                if not path or any(str(p) == "(withheld)" for p in path):
                    continue
                attempt = str(o.get("attempt") or "")
                base_p = _resolve_dat(run_dir, o.get("base"))
                dat_p = _resolve_dat(run_dir, o.get("dat"))
                pre_p = prev_dat_by_attempt.get(attempt) or base_p
                nt = grey_obs.notice_text(o.get("notice"))
                is_grey = (
                    o.get("greyed") == "drawn"
                    or o.get("entered") == "for its reason"
                    or grey_obs.is_grey_notice(nt)
                )
                if is_grey and pre_p is not None:
                    obs.append({
                        "source": "prove",
                        "run": run_dir.name,
                        "mode": o.get("mode"),
                        "path": list(path),
                        "option": o.get("label"),
                        "drawn": "grey",
                        "dat_path": pre_p,
                        "notice": nt,
                    })
                elif o.get("applied") is True and dat_p is not None:
                    obs.append({
                        "source": "prove",
                        "run": run_dir.name,
                        "mode": o.get("mode"),
                        "path": list(path),
                        "option": None,
                        "drawn": "white",
                        "dat_path": dat_p,
                        "notice": None,
                    })
                if attempt and o.get("applied") is True and dat_p is not None:
                    prev_dat_by_attempt[attempt] = dat_p

        rows_file = run_dir / "rows.jsonl"
        before_p = _single_crawl_before_dat(run_dir)
        if rows_file.is_file() and before_p is not None:
            for o in jsonl.read(rows_file, bad="skip"):
                _visit_crawl_node(o, obs, run_dir.name, before_p)

    return obs


def _visit_crawl_node(
    node: dict[str, Any],
    obs: list[dict[str, Any]],
    run_name: str,
    dat_path: Path,
    prefix: tuple[str, ...] = (),
) -> None:
    lbl = node.get("label")
    if not isinstance(lbl, str) or not lbl or lbl == "(withheld)":
        return
    cpath = prefix + (lbl,)
    outcome = str(node.get("outcome") or "")
    nt = grey_obs.notice_text(node.get("notice"))
    if not outcome.startswith("skipped:"):
        if outcome in grey_obs._CRAWL_WHITE_OUTCOMES or outcome.startswith("incomplete:"):
            obs.append({
                "source": "crawl",
                "run": run_name,
                "mode": None,
                "path": list(cpath),
                "option": None,
                "drawn": "white",
                "dat_path": dat_path,
                "notice": None,
            })
        elif nt and grey_obs.is_grey_notice(nt):
            obs.append({
                "source": "crawl",
                "run": run_name,
                "mode": None,
                "path": list(cpath),
                "option": None,
                "drawn": "grey",
                "dat_path": dat_path,
                "notice": nt,
            })
    for sub in node.get("submenu") or ():
        _visit_crawl_node(sub, obs, run_name, dat_path, cpath)


def _setting_index(definition: dict[str, Any] | None) -> tuple[dict[str, dict[str, Any]], dict[str, list[dict[str, Any]]]]:
    by_key: dict[str, dict[str, Any]] = {}
    by_row_leaf: dict[str, list[dict[str, Any]]] = defaultdict(list)
    for st in (definition or {}).get("settings") or ():
        key = st.get("key")
        if key:
            by_key[key] = st
        row = st.get("row")
        if isinstance(row, list) and row:
            by_row_leaf[row[-1]].append(st)
        elif st.get("name"):
            by_row_leaf[st["name"]].append(st)
    return by_key, by_row_leaf


def _already_mapped_blockers(settings: list[dict[str, Any]]) -> bool:
    return any(any(k in st for k in ("inactive_when", "inactive_if", "inactive_rules", "grey_in", "option_inactive")) for st in settings)


def harvest(
    runs_root: Path,
    *,
    definition: dict[str, Any] | None = None,
    max_pairs: int = 20,
    max_states_per_side: int = 8,
) -> dict[str, Any]:
    """Cross-correlate grey vs white snapshots to extract ranked blocker candidates per row/mode."""
    raw_obs = _collect_observations(runs_root)
    by_path_sides: dict[tuple[str, ...], set[str]] = defaultdict(set)
    for item in raw_obs:
        by_path_sides[tuple(item["path"])].add(item["drawn"])
    contrast_paths = {p for p, sides in by_path_sides.items() if sides == {"grey", "white"}}

    dat_cache: dict[Path, tuple[camset.Camset, str] | None] = {}
    live_mode_def = ((definition or {}).get("camera") or {}).get("live_mode")
    extra_vol = _extra_volatile_keys(definition)
    by_key, by_row_leaf = _setting_index(definition)

    # Deduplicate by DAT sha256 BEFORE full binary parse, preferring distinct runs/modes per side
    pre_seen: dict[tuple[tuple[str, ...], str], dict[str, dict[str, Any]]] = defaultdict(dict)
    for item in raw_obs:
        pt = tuple(item["path"])
        if pt not in contrast_paths:
            continue
        sha = grey_obs.file_sha256(item["dat_path"])
        if not sha:
            continue
        bucket_pre = pre_seen[(pt, item["drawn"])]
        if sha not in bucket_pre:
            bucket_pre[sha] = {**item, "sha": sha}

    grouped: dict[tuple[str, tuple[str, ...]], dict[str, dict[str, dict[str, Any]]]] = defaultdict(
        lambda: {"grey": {}, "white": {}}
    )
    for (pt, drawn), by_sha in sorted(pre_seen.items()):
        # Prefer observations from distinct runs first, capped generously before mode split
        ordered = sorted(by_sha.values(), key=lambda x: (x["run"], x["dat_path"].name))
        seen_runs: set[str] = set()
        picked: list[dict[str, Any]] = []
        remainder: list[dict[str, Any]] = []
        cap = max_states_per_side * 3
        for item in ordered:
            if item["run"] not in seen_runs and len(picked) < cap:
                seen_runs.add(item["run"])
                picked.append(item)
            else:
                remainder.append(item)
        for item in (picked + remainder)[:cap]:
            loaded = _load_dat_cached(item["dat_path"], dat_cache)
            if loaded is None:
                continue
            cs, sha = loaded
            mode = item.get("mode") or _decode_mode_from_dat(cs, live_mode_def) or "Any"
            bucket = grouped[(mode, pt)][drawn]
            if sha not in bucket and len(bucket) < max_states_per_side:
                bucket[sha] = {
                    "cs": cs,
                    "sha": sha,
                    "run": item["run"],
                    "dat": item["dat_path"].name,
                    "notice": item.get("notice"),
                    "option": item.get("option"),
                }

    findings: list[dict[str, Any]] = []
    for (mode, path), states in sorted(grouped.items()):
        greys = list(states["grey"].values())
        whites = list(states["white"].values())
        if not greys or not whites:
            continue
        # Only compare pairs with different non-volatile DAT content
        pairs_diffs: list[tuple[dict[str, Any], dict[str, Any], dict[str, tuple[Any, Any]]]] = []
        for g in greys:
            for w in whites:
                if g["sha"] == w["sha"]:
                    continue
                changes = camset.diff(g["cs"], w["cs"], include_volatile=False)
                changed = {
                    ch.key: (ch.before, ch.after)
                    for ch in changes
                    if ch.key not in extra_vol
                }
                if changed:
                    pairs_diffs.append((g, w, changed))
        if not pairs_diffs:
            continue

        # Sort smallest-diff pairs first so cleanest natural pairs anchor the analysis
        pairs_diffs.sort(key=lambda t: len(t[2]))
        sampled = pairs_diffs[:max_pairs]
        common_keys = set.intersection(*(set(chg.keys()) for _, _, chg in sampled))
        freq = Counter(k for _, _, chg in sampled for k in chg)

        matched_settings = by_row_leaf.get(path[-1], [])

        candidates: list[dict[str, Any]] = []
        for rec_key, count in freq.most_common(12):
            rec_st = by_key.get(rec_key)
            g_vals = sorted({str(chg[rec_key][0]) for _, _, chg in sampled if rec_key in chg})
            w_vals = sorted({str(chg[rec_key][1]) for _, _, chg in sampled if rec_key in chg})
            candidates.append({
                "key": rec_key,
                "name": rec_st.get("name") if rec_st else None,
                "in_all_pairs": rec_key in common_keys,
                "pair_hits": count,
                "pair_total": len(sampled),
                "grey_values": g_vals[:6],
                "white_values": w_vals[:6],
            })

        # Prioritize candidates appearing in all pairs & highest hit frequency
        candidates.sort(
            key=lambda c: (not c["in_all_pairs"], -c["pair_hits"], c["key"])
        )
        findings.append({
            "mode": mode,
            "path": list(path),
            "already_mapped": _already_mapped_blockers(matched_settings),
            "grey_states": len(greys),
            "white_states": len(whites),
            "diff_pairs": len(pairs_diffs),
            "common_candidate_count": len(common_keys),
            "notices": sorted({g["notice"] for g in greys if g.get("notice")})[:4],
            "candidates": candidates[:8],
        })

    findings.sort(key=lambda f: (f["already_mapped"], -int(bool(f["common_candidate_count"])), -f["diff_pairs"], f["path"]))
    return {
        "runs_root": str(runs_root),
        "observations_total": len(raw_obs),
        "distinct_targets": len(by_path_sides),
        "harvested_targets": len(findings),
        "findings": findings,
    }


def _resolve_definition(camera_key: str | None) -> dict[str, Any] | None:
    if not camera_key:
        return None
    p = definitions.path(camera_key)
    if p.is_file():
        try:
            return definitions.load_public(p)
        except Exception:
            return None
    return None


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="Harvest grey vs white observations and rank candidate blockers.")
    ap.add_argument("--camera", help="Camera key (<model>_fw<fw>) under runs/.")
    ap.add_argument("--runs-dir", type=Path, help="Explicit runs/<camera>/ directory (overrides --camera).")
    ap.add_argument("--definition", type=Path, help="Optional definition JSON path for setting names & volatile keys.")
    ap.add_argument("-o", "--out", type=Path, help="Write full harvested JSON report to this path.")
    ap.add_argument("--top", type=int, default=30, help="Maximum findings to print (default: 30).")
    args = ap.parse_args(argv)

    runs_root = args.runs_dir if args.runs_dir is not None else paths.run_root(args.camera)
    camera_key = args.camera or (runs_root.name if paths.KEY.match(runs_root.name) else None)
    defn = definitions.load_public(args.definition) if args.definition else _resolve_definition(camera_key)

    report = harvest(runs_root, definition=defn)
    if args.out is not None:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        print(f"wrote {args.out}")

    unmapped = [f for f in report["findings"] if not f["already_mapped"]]
    print(
        f"grey_harvest ({runs_root.name}): obs={report['observations_total']}, "
        f"targets={report['distinct_targets']}, contrast_pairs={report['harvested_targets']}, "
        f"unmapped={len(unmapped)}"
    )
    for item in report["findings"][: max(0, args.top)]:
        tag = "mapped" if item["already_mapped"] else "NEW"
        top_cands = ", ".join(
            f"{c['key']}({c['name'] or '?'},{c['pair_hits']}/{c['pair_total']})"
            for c in item["candidates"][:3]
        )
        print(
            f"  [{tag:6s}] [{item['mode']}] {' > '.join(item['path'])} "
            f"(g={item['grey_states']}, w={item['white_states']}, common={item['common_candidate_count']}): "
            f"{top_cands or 'no common diff'}"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

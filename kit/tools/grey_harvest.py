#!/usr/bin/env python3
"""Harvest greyed-out vs unlocked observations and rank candidate blocker records offline."""
from __future__ import annotations

import argparse
import contextlib
import json
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import camset, coverage, definitions, grey_obs, jsonl, paths, safety  # noqa: E402

OBS_FILENAME = grey_obs.OBS_FILE
_PROVERS_DIR = str(Path(__file__).resolve().parents[1] / "provers")
_UNSETTABLE_MODE_ROWS = frozenset({
    "shoot mode",
    "s&q shoot mode",
    "mode dial control set",
    "focus mode dial",
})
_OSD_BLOCKER_TERMS = (
    "hdmi info display",
    "hdmi output settings",
    "rec media dur hdmi output",
    "output resolution",
    "4k output set",
    "time code output",
    "file format",
    "rec frame rate",
    "record setting",
    "ntsc pal selector",
    "auto framing",
    "auto framing settings",
    "framing stabilizer",
    "select finder monitor",
    "auto monitor off",
    "hdmi resolution",
    "rec control",
    "4ch audio output",
    "ctrl for hdmi",
)
_SET_BY_HAND_RULES = None


def _set_by_hand_rules() -> tuple:
    """Return `mode_switch.SET_BY_HAND` lazily after camkit is loaded."""
    global _SET_BY_HAND_RULES
    if _SET_BY_HAND_RULES is not None:
        return _SET_BY_HAND_RULES
    added = False
    if _PROVERS_DIR not in sys.path:
        sys.path.insert(0, _PROVERS_DIR)
        added = True
    try:
        import mode_switch  # type: ignore[import-not-found]
        _SET_BY_HAND_RULES = tuple(mode_switch.SET_BY_HAND)
    finally:
        if added:
            with contextlib.suppress(ValueError):
                sys.path.remove(_PROVERS_DIR)
    return _SET_BY_HAND_RULES


def blocker_refused(
    path: list[str] | tuple[str, ...],
    allowed: tuple[str, ...] | list[str] = (),
    live_mode_key: str | None = None,
    blocker_key: str | None = None,
) -> str | None:
    """Return refusal reason if `path` (or `blocker_key`) must never be swept via `set_row`, else None."""
    segs = [str(p).strip() for p in (path or ()) if isinstance(p, str) and str(p).strip()]
    if not segs or len(segs) != len(list(path or ())):
        return "empty or invalid blocker path"
    if live_mode_key and blocker_key and blocker_key == live_mode_key:
        return f"live-mode record ({live_mode_key}) is never swept directly"
    for part in segs:
        if safety.plain(part) in _UNSETTABLE_MODE_ROWS:
            return f"mode/dial row ({' > '.join(segs)}) is never swept via set_row"
        id_why = safety.identity_row(part)
        if id_why:
            return id_why
        for words, rx in _set_by_hand_rules():
            if rx.search(part):
                return words
    why = safety.path_refused(segs, allowed=allowed)
    if why:
        return f"never-open ({why})"
    return None


def requires_osd_blocker(path: list[str] | tuple[str, ...]) -> bool:
    """True when changing `path` affects HDMI output/signal and must run with OSD eyes."""
    for part in path or ():
        seg = re.sub(r"[^a-z0-9]+", " ", str(part).lower()).strip()
        if any(seg == term or seg.startswith(term + " ") for term in _OSD_BLOCKER_TERMS):
            return True
    return False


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
    befores = sorted(dat_dir.glob("*_before.DAT"), key=lambda p: p.name)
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

    for run_dir in sorted((p for p in runs_root.iterdir() if p.is_dir()), key=lambda p: p.name):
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


def _setting_index(
    definition: dict[str, Any] | None,
) -> tuple[
    dict[str, dict[str, Any]],
    dict[str, list[dict[str, Any]]],
    dict[tuple[str, ...], list[dict[str, Any]]],
    dict[str, list[str]],
    dict[str, list[str]],
]:
    by_key: dict[str, dict[str, Any]] = {}
    by_row_leaf: dict[str, list[dict[str, Any]]] = defaultdict(list)
    by_row_plain: dict[tuple[str, ...], list[dict[str, Any]]] = defaultdict(list)
    path_by_plain: dict[str, list[str]] = {}
    options_by_plain: dict[str, list[str]] = {}
    for st in (definition or {}).get("settings") or ():
        key = st.get("key")
        if key:
            by_key[key] = st
        row = st.get("row")
        if isinstance(row, list) and row:
            by_row_leaf[row[-1]].append(st)
            rp = tuple(safety.plain(str(x)) for x in row)
            by_row_plain[rp].append(st)
            leaf_p = rp[-1]
            if leaf_p not in path_by_plain or len(row) < len(path_by_plain[leaf_p]):
                path_by_plain[leaf_p] = [str(x) for x in row]
            full_p = " > ".join(str(x) for x in row)
            if st.get("values") and "/" not in str(st.get("name") or ""):
                existing = set(options_by_plain.setdefault(full_p, []))
                for _, lab in st.get("values") or []:
                    slab = str(lab)
                    if slab not in existing:
                        options_by_plain[full_p].append(slab)
                        existing.add(slab)
        elif st.get("name"):
            by_row_leaf[st["name"]].append(st)
    return by_key, by_row_leaf, by_row_plain, path_by_plain, options_by_plain


def _is_unverified_setting(st: dict[str, Any], doc_tier: str | None = None) -> bool:
    p = st.get("proved")
    return ((p.get("evidence_tier") if isinstance(p, dict) else None) or doc_tier) == "unverified"


def _already_mapped_blockers(settings: list[dict[str, Any]], *, doc_tier: str | None = None) -> bool:
    for st in settings:
        unverified = _is_unverified_setting(st, doc_tier)
        if any(k in st for k in ("inactive_if", "inactive_rules", "grey_in", "option_inactive")):
            return True
        if not unverified and "inactive_when" in st:
            return True
    return False


def _norm_words(s: str) -> str:
    return re.sub(r"[^a-z0-9]+", " ", str(s).lower()).strip()


def _resolve_notice_blocker_paths(
    notices: list[str],
    known_labels: set[str],
    path_by_plain: dict[str, list[str]],
    obs_path_by_plain: dict[str, list[str]],
) -> list[list[str]]:
    """Resolve `{"row": ...}` blocker paths named inside camera notices."""
    resolved: list[list[str]] = []
    seen: set[tuple[str, ...]] = set()
    ordered_labels = sorted((x for x in known_labels if _norm_words(x)), key=lambda x: (-len(x), x))
    for text in notices:
        info = coverage.blocker_of(text, known_labels)
        if info and ("equipment" in info or "remote" in info):
            continue
        lbl = str(info["row"]) if (info and "row" in info) else ""
        t = " ".join(str(text or "").split())
        tail = t.split("as follows", 1)[-1].strip(" .:") if "as follows" in t else t
        ntail = _norm_words(tail)
        norm_match = next(
            (
                x
                for x in ordered_labels
                if (nx := _norm_words(x)) and (ntail == nx or ntail.startswith(nx + " "))
            ),
            "",
        )
        if norm_match and (not lbl or len(norm_match) > len(lbl)):
            lbl = norm_match
        if not lbl:
            continue
        lp = safety.plain(lbl)
        cand = path_by_plain.get(lp) or obs_path_by_plain.get(lp) or [lbl]
        key = tuple(safety.plain(x) for x in cand)
        if key not in seen:
            seen.add(key)
            resolved.append(list(cand))
    return resolved


def harvest(
    runs_root: Path,
    *,
    definition: dict[str, Any] | None = None,
    max_pairs: int = 20,
    max_states_per_side: int = 8,
    allowed: tuple[str, ...] | list[str] = (),
) -> dict[str, Any]:
    """Cross-correlate grey vs white snapshots to extract ranked blocker candidates per row/mode."""
    raw_obs = _collect_observations(runs_root)
    by_path_sides: dict[tuple[str, ...], set[str]] = defaultdict(set)
    obs_path_by_plain: dict[str, list[str]] = {}
    for item in raw_obs:
        pt = tuple(item["path"])
        by_path_sides[pt].add(item["drawn"])
        lp = safety.plain(pt[-1])
        if lp not in obs_path_by_plain or len(pt) < len(obs_path_by_plain[lp]):
            obs_path_by_plain[lp] = list(pt)
    contrast_paths = {p for p, sides in by_path_sides.items() if sides == {"grey", "white"}}

    dat_cache: dict[Path, tuple[camset.Camset, str] | None] = {}
    mode_by_sha: dict[str, str] = {}
    live_mode_def = ((definition or {}).get("camera") or {}).get("live_mode")
    live_mode_key = (live_mode_def or {}).get("key")
    extra_vol = _extra_volatile_keys(definition)
    doc_tier = definitions.doc_evidence_tier(definition) if definition else "camera_proved"
    by_key, by_row_leaf, by_row_plain, path_by_plain, options_by_plain = _setting_index(definition)
    known_labels = (coverage.known_labels(definition) if definition else set()) | {
        seg for pt in by_path_sides for seg in pt
    }

    # Summarize grey/white counts & notices per (mode, path) deduplicating DAT mode reads by sha256
    mode_summary: dict[tuple[str, tuple[str, ...]], dict[str, Any]] = defaultdict(
        lambda: {"grey": 0, "white": 0, "notices": set()}
    )
    by_path_modes: dict[tuple[str, ...], dict[str, dict[str, int]]] = defaultdict(
        lambda: defaultdict(lambda: {"grey": 0, "white": 0})
    )
    by_path_notices: dict[tuple[str, ...], set[str]] = defaultdict(set)
    for item in raw_obs:
        pt = tuple(item["path"])
        mode = item.get("mode")
        if not mode:
            sha_m = grey_obs.file_sha256(item["dat_path"])
            if sha_m and sha_m in mode_by_sha:
                mode = mode_by_sha[sha_m]
            else:
                loaded = _load_dat_cached(item["dat_path"], dat_cache)
                if loaded is not None:
                    mode = _decode_mode_from_dat(loaded[0], live_mode_def) or "Any"
                    mode_by_sha[loaded[1]] = mode
                else:
                    mode = "Any"
        ms = mode_summary[(mode, pt)]
        ms[item["drawn"]] += 1
        if item["drawn"] == "grey" and item.get("notice"):
            ms["notices"].add(str(item["notice"]))
            by_path_notices[pt].add(str(item["notice"]))
        by_path_modes[pt][mode][item["drawn"]] += 1

    def _matched_settings_for(path: tuple[str, ...] | list[str]) -> list[dict[str, Any]]:
        rp = tuple(safety.plain(str(x)) for x in path)
        return by_row_plain.get(rp) or by_row_leaf.get(path[-1], [])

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
            mode_by_sha.setdefault(sha, mode)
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

        matched_settings = _matched_settings_for(path)

        candidates: list[dict[str, Any]] = []
        for rec_key, count in freq.most_common(12):
            rec_st = by_key.get(rec_key)
            g_vals = sorted({str(chg[rec_key][0]) for _, _, chg in sampled if rec_key in chg})
            w_vals = sorted({str(chg[rec_key][1]) for _, _, chg in sampled if rec_key in chg})
            candidates.append({
                "key": rec_key,
                "name": rec_st.get("name") if rec_st else None,
                "row": list(rec_st["row"]) if isinstance((rec_st or {}).get("row"), list) and rec_st["row"] else None,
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
        notices = sorted({str(g["notice"]) for g in greys if g.get("notice")})[:4]
        notice_blockers = _resolve_notice_blocker_paths(notices, known_labels, path_by_plain, obs_path_by_plain)
        findings.append({
            "mode": mode,
            "path": list(path),
            "already_mapped": _already_mapped_blockers(matched_settings, doc_tier=doc_tier),
            "grey_states": len(greys),
            "white_states": len(whites),
            "diff_pairs": len(pairs_diffs),
            "common_candidate_count": len(common_keys),
            "notices": notices,
            "notice_blockers": notice_blockers,
            "candidates": candidates[:8],
        })

    findings.sort(key=lambda f: (f["already_mapped"], -int(bool(f["common_candidate_count"])), -f["diff_pairs"], f["path"]))

    grey_only_leads: list[dict[str, Any]] = []
    for (mode, pt), info in sorted(mode_summary.items()):
        if info["grey"] <= 0 or info["white"] > 0:
            continue
        notices = sorted(info["notices"])[:4]
        if not notices:
            continue
        notice_blockers = _resolve_notice_blocker_paths(notices, known_labels, path_by_plain, obs_path_by_plain)
        has_eq_or_remote = any(
            (b := coverage.blocker_of(n, known_labels)) and ("equipment" in b or "remote" in b)
            for n in notices
        )
        has_actionable_text = any("as follows" in n.lower() or "disabled" in n.lower() for n in notices)
        if not notice_blockers and (has_eq_or_remote or not has_actionable_text):
            continue
        white_in_modes = sorted(m for m, counts in by_path_modes[pt].items() if m != mode and counts["white"] > 0)
        grey_only_leads.append({
            "mode": mode,
            "path": list(pt),
            "already_mapped": _already_mapped_blockers(_matched_settings_for(pt), doc_tier=doc_tier),
            "grey_observations": info["grey"],
            "notices": notices,
            "notice_blockers": notice_blockers,
            "white_in_modes": white_in_modes,
        })

    cross_mode_leads: list[dict[str, Any]] = []
    for pt, modes in sorted(by_path_modes.items()):
        grey_modes = sorted(m for m, counts in modes.items() if m != "Any" and counts["grey"] > 0 and counts["white"] == 0)
        white_modes = sorted(m for m, counts in modes.items() if m != "Any" and counts["white"] > 0)
        if grey_modes and white_modes:
            cross_mode_leads.append({
                "path": list(pt),
                "grey_modes": grey_modes,
                "white_modes": white_modes,
                "already_mapped": _already_mapped_blockers(_matched_settings_for(pt), doc_tier=doc_tier),
                "notices": sorted(by_path_notices[pt])[:4],
            })

    # Build deduplicated sweep plan & skipped_unsafe from unmapped findings + unmapped grey_only_leads
    grouped_jobs: dict[tuple[str, tuple[str, ...]], dict[str, Any]] = {}

    def _add_job_target(mode_name: str, blocker_path: list[str], target_path: list[str], *,
                        source: str, blocker_key: str | None = None, notices_list: list[str] = ()) -> None:
        bp_clean = [str(x).strip() for x in blocker_path if str(x).strip()]
        if not bp_clean:
            return
        bp_key = tuple(safety.plain(x) for x in bp_clean)
        tp_key = tuple(safety.plain(x) for x in target_path)
        if bp_key == tp_key:
            return
        job = grouped_jobs.setdefault(
            (mode_name, bp_key),
            {
                "mode": mode_name,
                "blocker": bp_clean,
                "blocker_key": blocker_key,
                "targets": {},
                "sources": set(),
                "notices": set(),
            },
        )
        if blocker_key and not job["blocker_key"]:
            job["blocker_key"] = blocker_key
        job["targets"].setdefault(tp_key, list(target_path))
        job["sources"].add(source)
        for n in notices_list:
            if n:
                job["notices"].add(n)

    for f in findings:
        if f["already_mapped"]:
            continue
        f_mode = f["mode"]
        target_p = f["path"]
        tp_key = tuple(safety.plain(x) for x in target_p)
        if f.get("notice_blockers"):
            for nb in f["notice_blockers"]:
                _add_job_target(f_mode, nb, target_p, source="contrast_notice", notices_list=f.get("notices") or ())
            continue
        for c in f.get("candidates") or ():
            if not c.get("in_all_pairs"):
                continue
            cand_row = c.get("row")
            if not cand_row:
                continue
            if tuple(safety.plain(x) for x in cand_row) == tp_key:
                continue
            if c.get("key") == live_mode_key:
                continue
            st = by_key.get(c["key"]) or {}
            if len(st.get("values") or []) < 2:
                continue
            _add_job_target(
                f_mode,
                cand_row,
                target_p,
                source="contrast_diff",
                blocker_key=c["key"],
                notices_list=f.get("notices") or (),
            )
            break

    for lead in grey_only_leads:
        if lead["already_mapped"]:
            continue
        for nb in lead.get("notice_blockers") or ():
            _add_job_target(
                lead["mode"],
                nb,
                lead["path"],
                source="grey_only_notice",
                notices_list=lead.get("notices") or (),
            )

    sweep_plan: list[dict[str, Any]] = []
    skipped_unsafe: list[dict[str, Any]] = []
    for (_, _), job in sorted(grouped_jobs.items(), key=lambda kv: (kv[0][0], " > ".join(kv[1]["blocker"]))):
        bpath = job["blocker"]
        bkey = job["blocker_key"]
        targets = [job["targets"][k] for k in sorted(job["targets"])]
        reason = blocker_refused(bpath, allowed=allowed, live_mode_key=live_mode_key, blocker_key=bkey)
        if reason:
            skipped_unsafe.append({
                "mode": job["mode"],
                "blocker": bpath,
                "reason": reason,
                "targets": targets,
            })
            continue
        b_str = " > ".join(bpath)
        sweep_plan.append({
            "mode": job["mode"],
            "blocker": bpath,
            "blocker_key": bkey,
            "options": list(options_by_plain.get(b_str, ())),
            "targets": targets,
            "requires_osd": requires_osd_blocker(bpath),
            "sources": sorted(job["sources"]),
            "notices": sorted(job["notices"])[:4],
        })

    return {
        "runs_root": str(runs_root),
        "observations_total": len(raw_obs),
        "distinct_targets": len(by_path_sides),
        "harvested_targets": len(findings),
        "findings": findings,
        "grey_only_leads": grey_only_leads,
        "cross_mode_leads": cross_mode_leads,
        "sweep_plan": sweep_plan,
        "skipped_unsafe": skipped_unsafe,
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
    ap.add_argument("--write", action="store_true", help="Write grey_harvest.json inside runs/<camera>/.")
    ap.add_argument("-o", "--out", type=Path, help="Write full harvested JSON report to this path.")
    ap.add_argument("--top", type=int, default=30, help="Maximum findings to print (default: 30).")
    args = ap.parse_args(argv)

    runs_root = args.runs_dir if args.runs_dir is not None else paths.run_root(args.camera)
    camera_key = args.camera or (runs_root.name if paths.KEY.match(runs_root.name) else None)
    defn = definitions.load_public(args.definition) if args.definition else _resolve_definition(camera_key)

    report = harvest(runs_root, definition=defn)
    out_path = args.out if args.out is not None else (runs_root / "grey_harvest.json" if args.write else None)
    if out_path is not None:
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        print(f"wrote {out_path}")

    unmapped = [f for f in report["findings"] if not f["already_mapped"]]
    print(
        f"grey_harvest ({runs_root.name}): obs={report['observations_total']}, "
        f"targets={report['distinct_targets']}, contrast_pairs={report['harvested_targets']}, "
        f"unmapped={len(unmapped)}, sweep_plan={len(report['sweep_plan'])}, "
        f"cross_mode={len(report['cross_mode_leads'])}, skipped_unsafe={len(report['skipped_unsafe'])}"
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

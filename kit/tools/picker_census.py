#!/usr/bin/env python3
"""Cross-check walked picker option lists in tables.json against the definition's master vocabularies.

Camera-agnostic tool (zero hardcoded record IDs): builds normalized function vocabularies per
picker family or setting in a definition, matches walked picker items across keyset/table/fnmenu
layouts in kit2_tables/tables.json, and reports offered vs missing (and already not_offered) codes.
"""
from __future__ import annotations

import argparse
import collections
import json
import sys
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import definitions, match, paths  # noqa: E402
from writer.labels import picker_family  # noqa: E402


def _family_of(setting: dict[str, Any]) -> str:
    name = str(setting.get("name") or "")
    fam = picker_family(name)
    if fam:
        return fam
    return name.split(":", 1)[0].strip() if ":" in name else name


def _int_values(setting: dict[str, Any]) -> dict[int, str]:
    out: dict[int, str] = {}
    for pair in setting.get("values") or ():
        if isinstance(pair, (list, tuple)) and len(pair) >= 2:
            code, label = pair[0], str(pair[1])
            if isinstance(code, int) and not isinstance(code, bool):
                out[code] = label
    return out


def _not_offered_codes(setting: dict[str, Any]) -> set[int]:
    out: set[int] = set()
    for item in setting.get("not_offered") or ():
        if isinstance(item, dict):
            val = item.get("value")
            if isinstance(val, int) and not isinstance(val, bool):
                out.add(val)
    return out


def master_vocabulary(defn: dict[str, Any], key: str) -> dict[int, str]:
    """Return `{code: label}` for a setting key, picker family name, or setting belonging to a family."""
    settings = defn.get("settings") or ()
    target = next((s for s in settings if s.get("key") == key), None)
    fam = _family_of(target) if target is not None else key
    vocab: dict[int, str] = {}
    matched = [s for s in settings if _family_of(s) == fam and _int_values(s)]
    if not matched and target is not None:
        return _int_values(target)
    for s in matched:
        for code, lab in _int_values(s).items():
            vocab.setdefault(code, lab)
    return dict(sorted(vocab.items()))


def _match_code(label: str, vocab: dict[int, str]) -> int | None:
    fn = match.function_name(label)
    if not fn:
        return None
    exact = [code for code, lab in vocab.items() if match.function_name(lab) == fn]
    if len(exact) == 1:
        return exact[0]
    if len(exact) > 1:
        same_nums = [c for c in exact if match.label_numbers(vocab[c]) == match.label_numbers(label)]
        return same_nums[0] if len(same_nums) == 1 else exact[0]

    # Nearness fallback with matching numeric tokens (handles stray OCR marks in picker icons)
    want_nums = match.label_numbers(label)
    best: tuple[float, int] | None = None
    second = 0.0
    for code, lab in vocab.items():
        if match.label_numbers(lab) != want_nums:
            continue
        score = match.nearness(label, lab)
        if score < 0.85:
            continue
        if best is None or score > best[0]:
            if best is not None:
                second = best[0]
            best = (score, code)
        elif score > second:
            second = score
    if best is not None and best[0] - second >= 0.05:
        return best[1]
    return None


def census_diff(
    master_vocab: dict[int, str],
    walked_labels: list[str],
    *,
    existing_not_offered: set[int] | None = None,
) -> dict[str, Any]:
    """Compare walked picker labels against a `{code: label}` vocabulary."""
    not_off = set(existing_not_offered or ())
    offered: set[int] = set()
    unmatched: list[str] = []
    for raw in walked_labels or ():
        label = str(raw or "").strip()
        if not label:
            continue
        code = _match_code(label, master_vocab)
        if code is not None:
            offered.add(code)
        else:
            unmatched.append(label)

    missing = set(master_vocab) - offered
    return {
        "master_count": len(master_vocab),
        "walked_count": len(walked_labels or ()),
        "offered": sorted(offered),
        "already_not_offered": sorted(missing & not_off),
        "newly_missing": [
            {"code": c, "label": master_vocab[c]}
            for c in sorted(missing - not_off)
        ],
        "unmatched_walked": unmatched,
    }


def _candidate_pools(defn: dict[str, Any]) -> list[dict[str, Any]]:
    """Build distinct candidate vocabularies from all picker-like settings in `defn`."""
    grouped: dict[str, dict[str, Any]] = {}
    for s in defn.get("settings") or ():
        vals = _int_values(s)
        if not vals:
            continue
        if (s.get("proved") or {}).get("sampled"):
            continue
        fam = _family_of(s)
        if not (":" in str(s.get("name") or "") or picker_family(str(s.get("name") or "")) or len(vals) >= 12):
            continue
        bucket = grouped.setdefault(fam, {
            "family": fam,
            "rows": set(),
            "vocab": {},
            "not_offered": set(),
        })
        if s.get("row"):
            bucket["rows"].add(s["row"][0])
        for code, lab in vals.items():
            bucket["vocab"].setdefault(code, lab)
        bucket["not_offered"] |= _not_offered_codes(s)
    return list(grouped.values())


def _extract_walked_pickers(tables_doc: dict[str, Any]) -> list[dict[str, Any]]:
    slots: list[dict[str, Any]] = []
    for screen_key, t in sorted(tables_doc.items()):
        if not isinstance(t, dict):
            continue
        top_path = (t.get("path") or [screen_key])[0]
        if t.get("screen") == "keyset":
            for page in t.get("pages") or ():
                for it in page.get("items") or ():
                    if it.get("opens") != "picker" or not it.get("wrapped"):
                        continue
                    _cell, slot_name = match.walked_key(screen_key, t, page, it)
                    slots.append({
                        "screen_key": screen_key,
                        "top_row": top_path,
                        "slot": slot_name,
                        "labels": [str(o.get("label") or "") for o in it.get("options") or ()],
                    })
        else:
            cells = t.get("cells") or []
            names = match.walked_cell_names(t)
            for cell, slot_name in zip(cells, names, strict=True):
                if cell.get("opens") != "picker" or not cell.get("wrapped"):
                    continue
                slots.append({
                    "screen_key": screen_key,
                    "top_row": top_path,
                    "slot": slot_name,
                    "labels": [str(o.get("label") or "") for o in cell.get("options") or ()],
                })
    return slots


def _choose_pool(slot: dict[str, Any], pools: list[dict[str, Any]]) -> dict[str, Any] | None:
    top = slot["top_row"]
    sk_lower = slot["screen_key"].lower()
    slot_lower = slot["slot"].lower()
    cands = [p for p in pools if top in p["rows"]] or pools
    if not cands:
        return None

    def score(p: dict[str, Any]) -> tuple[int, int, int, int]:
        fam_lower = p["family"].lower()
        mode_bonus = 0
        if "(playback)" in sk_lower or "playback" in sk_lower or top == "Custom Key Setting":
            mode_bonus = 1 if "playback" in fam_lower else -1
        elif "(movie)" in sk_lower:
            mode_bonus = 1 if "movie" in fam_lower else -1
        else:
            mode_bonus = 1 if ("playback" not in fam_lower and "movie" not in fam_lower) else 0
        dial_hint = 1 if (("dial" in slot_lower or "wheel" in slot_lower) == ("dial" in fam_lower or "wheel" in fam_lower)) else 0
        hits = sum(1 for lab in slot["labels"] if _match_code(lab, p["vocab"]) is not None)
        size_closeness = -abs(len(p["vocab"]) - len(slot["labels"]))
        return (hits, mode_bonus, dial_hint, size_closeness)

    return max(cands, key=score)


def census_tables(defn: dict[str, Any], tables_doc: dict[str, Any]) -> dict[str, Any]:
    """Compare all wrapped picker slots in `tables.json` against the definition's vocabularies."""
    pools = _candidate_pools(defn)
    walked_slots = _extract_walked_pickers(tables_doc)
    slot_reports: list[dict[str, Any]] = []
    by_family: dict[str, dict[str, Any]] = collections.defaultdict(lambda: {
        "slots": 0,
        "offered_union": set(),
        "already_not_offered": set(),
        "missing_across_all_slots": None,
        "vocab": {},
    })

    for slot in walked_slots:
        pool = _choose_pool(slot, pools)
        if pool is None:
            continue
        diff = census_diff(pool["vocab"], slot["labels"], existing_not_offered=pool["not_offered"])
        fam = pool["family"]
        slot_reports.append({
            "screen": slot["screen_key"],
            "slot": slot["slot"],
            "family": fam,
            **diff,
        })
        agg = by_family[fam]
        agg["slots"] += 1
        agg["vocab"] = pool["vocab"]
        agg["already_not_offered"] |= set(pool["not_offered"])
        offered_set = set(diff["offered"])
        agg["offered_union"] |= offered_set
        slot_missing = set(pool["vocab"]) - offered_set
        agg["missing_across_all_slots"] = (
            slot_missing if agg["missing_across_all_slots"] is None else (agg["missing_across_all_slots"] & slot_missing)
        )

    families_summary: dict[str, Any] = {}
    for fam, agg in sorted(by_family.items()):
        never_offered = sorted((agg["missing_across_all_slots"] or set()) - agg["already_not_offered"])
        families_summary[fam] = {
            "slots": agg["slots"],
            "master_count": len(agg["vocab"]),
            "offered_union_count": len(agg["offered_union"]),
            "already_not_offered": sorted(agg["already_not_offered"]),
            "newly_missing_in_every_slot": [
                {"code": c, "label": agg["vocab"][c]} for c in never_offered
            ],
        }

    return {
        "total_slots": len(slot_reports),
        "families": families_summary,
        "slots": slot_reports,
    }


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="Cross-check walked picker tables against definition vocabularies.")
    ap.add_argument("--camera", help="Camera key (<model>_fw<fw>).")
    ap.add_argument("--definition", type=Path, help="Optional definition JSON path.")
    ap.add_argument("--tables", type=Path, help="Optional tables.json path (defaults to runs/<cam>/kit2_tables/tables.json).")
    ap.add_argument("-o", "--out", type=Path, help="Write JSON report to this path.")
    args = ap.parse_args(argv)

    cam = args.camera or (definitions.key(definitions.load_public(args.definition)) if args.definition is not None and args.definition.is_file() else (paths.camera() or (None,))[0])
    if not cam and (args.definition is None or args.tables is None):
        sys.exit(paths.no_camera_message())

    defn_path = args.definition if args.definition is not None else definitions.path(cam)
    tables_path = args.tables if args.tables is not None else paths.run_root(cam) / "kit2_tables" / "tables.json"
    if not defn_path.is_file():
        sys.exit(f"picker_census: definition not found: {defn_path}")
    if not tables_path.is_file():
        sys.exit(f"picker_census: tables.json not found: {tables_path}")

    defn = definitions.load_public(defn_path)
    tables_doc = json.loads(tables_path.read_text(encoding="utf-8"))
    report = census_tables(defn, tables_doc)
    report["camera"] = args.camera or definitions.key(defn)

    if args.out is not None:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        print(f"wrote {args.out}")

    print(f"picker_census ({report['camera']}): {report['total_slots']} wrapped picker slots across {len(report['families'])} families")
    for fam, info in report["families"].items():
        print(
            f"  {fam:32s}: slots={info['slots']:2d}, master={info['master_count']:3d}, "
            f"offered_union={info['offered_union_count']:3d}, not_offered={len(info['already_not_offered']):2d}, "
            f"unexplained_missing={len(info['newly_missing_in_every_slot']):2d}"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

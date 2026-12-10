# SPDX-License-Identifier: MIT
"""Layer camera-proved settings from one public definition onto a base (Draft or mixed) definition.

Useful when a second mapper proves settings for a model and firmware already holding unverified Draft entries or
camera-proved settings from another contributor whose private runs/evidence live elsewhere:

    .venv/bin/python kit/tools/layer_definition.py \\
        --base editor/definitions/ILCE-7RM5_fw4.00.json \\
        --overlay /path/to/your_ILCE-7RM5_fw4.00.json \\
        --out editor/definitions/ILCE-7RM5_fw4.00.json --write
"""
from __future__ import annotations

import argparse
import copy
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import ROOT, definitions, standards  # noqa: E402
from writer import fromdata, labels  # noqa: E402

DEFINITION_SCHEMA = ROOT / "schemas" / "definition.schema.json"
_PLACEMENT_FIELDS = ("row", "row_at", "under_option", "row_tab", "row_group", "row_mode")


def _tier(doc: dict) -> str | None:
    prov = doc.get("provenance")
    return prov.get("evidence_tier") if isinstance(prov, dict) else None


def is_camera_proved(setting: dict, doc_tier: str | None = None) -> bool:
    """Return True when `setting` carries camera-proved evidence rather than an unverified Draft tier."""
    p = setting.get("proved")
    if not isinstance(p, dict):
        return False
    return (p.get("evidence_tier") or doc_tier) != "unverified"


def _strip_camera_tier(setting: dict) -> dict:
    """Drop redundant 'unverified'/'camera_proved' tier tags once a setting is promoted as camera-proved."""
    out = copy.deepcopy(setting)
    p = out.get("proved")
    if isinstance(p, dict) and p.get("evidence_tier") in ("unverified", "camera_proved"):
        p.pop("evidence_tier", None)
    return out


def _tag_unverified(setting: dict, doc_tier: str | None) -> dict:
    """Ensure an unverified setting carries explicit per-setting `evidence_tier: 'unverified'` under mixed tier."""
    out = copy.deepcopy(setting)
    p = out.get("proved")
    if isinstance(p, dict) and (p.get("evidence_tier") or doc_tier) == "unverified":
        p["evidence_tier"] = "unverified"
    return out


def _check_compatible(base: dict, overlay: dict) -> tuple[str, str, str]:
    """Verify model, firmware, and layout signature match between `base` and `overlay`."""
    b_lays = base.get("layouts") or []
    o_lays = overlay.get("layouts") or []
    if not b_lays or not o_lays:
        raise ValueError("Both base and overlay definitions must declare at least one entry in 'layouts'.")
    b_lay, o_lay = b_lays[0], o_lays[0]
    b_meta = (base.get("model"), b_lay.get("firmware"), b_lay.get("signature"))
    o_meta = (overlay.get("model"), o_lay.get("firmware"), o_lay.get("signature"))
    if b_meta != o_meta:
        raise ValueError(
            f"Incompatible definitions: base is {b_meta[0]}_fw{b_meta[1]} (sig {b_meta[2]}), "
            f"overlay is {o_meta[0]}_fw{o_meta[1]} (sig {o_meta[2]})."
        )
    return str(b_meta[0]), str(b_meta[1]), str(b_meta[2])


def _merge_proved(base_p: dict, ov_p: dict) -> dict:
    """Merge two camera-proved `proved` dicts, unioning values and preferring whole-walked lists over sampled."""
    out = {}
    b_vals = list(base_p.get("values") or [])
    o_vals = list(ov_p.get("values") or [])
    if ("values" in ov_p and not ov_p.get("sampled")) or ("values" in base_p and not base_p.get("sampled")):
        merged_vals = sorted(set(b_vals) | set(o_vals))
        out["values"] = merged_vals
        if base_p.get("shared") is True or ov_p.get("shared") is True:
            out["shared"] = True
    elif b_vals or o_vals:
        out["values"] = sorted(set(b_vals) | set(o_vals))
        if base_p.get("shared") is True or ov_p.get("shared") is True:
            out["shared"] = True
        if base_p.get("sampled") or ov_p.get("sampled"):
            out["sampled"] = copy.deepcopy(ov_p.get("sampled") or base_p.get("sampled"))
    elif base_p.get("sampled") or ov_p.get("sampled"):
        out["sampled"] = copy.deepcopy(ov_p.get("sampled") or base_p.get("sampled"))
    return out


def _merge_setting(base_s: dict, ov_s: dict, stats: dict) -> dict:
    """Merge an overlapping camera-proved `ov_s` onto `base_s`, preserving base identity/structure."""
    out = _strip_camera_tier(base_s)

    if "row" not in out and "row" in ov_s:
        for f in _PLACEMENT_FIELDS:
            if f in ov_s:
                out[f] = copy.deepcopy(ov_s[f])
    if "row_menus" not in out and "row_menus" in ov_s:
        out["row_menus"] = copy.deepcopy(ov_s["row_menus"])
        if "row_places" not in out and "row_places" in ov_s:
            out["row_places"] = copy.deepcopy(ov_s["row_places"])
    if "option_tree" not in out and "option_tree" in ov_s:
        out["option_tree"] = copy.deepcopy(ov_s["option_tree"])

    base_vals = list(out.get("values") or [])
    ov_vals = list(ov_s.get("values") or [])
    if "values" in out or "values" in ov_s:
        by_code = {v: lab for v, lab in base_vals}
        for v, ov_lab in ov_vals:
            if v not in by_code:
                by_code[v] = ov_lab
                stats["added_values"] += 1
            elif by_code[v] != ov_lab:
                stats["label_diffs"].append({
                    "key": out["key"],
                    "value": v,
                    "base": by_code[v],
                    "overlay": ov_lab,
                })
        out["values"] = [[v, lab] for v, lab in sorted(by_code.items(), key=lambda kv: labels.value_order(kv[0]))]

    out["proved"] = _merge_proved(out.get("proved") or {}, ov_s.get("proved") or {})

    if out.get("video_system_values") or ov_s.get("video_system_values"):
        bv = out.get("video_system_values") or {}
        ov = ov_s.get("video_system_values") or {}
        merged_vs = {}
        for sys_name in ("NTSC", "PAL"):
            codes = sorted(set(bv.get(sys_name) or ()) | set(ov.get(sys_name) or ()))
            if codes:
                merged_vs[sys_name] = codes
        if merged_vs:
            out["video_system_values"] = merged_vs

    base_proved_vals = set((base_s.get("proved") or {}).get("values") or ())
    ov_proved_vals = set((ov_s.get("proved") or {}).get("values") or ())
    newly_proved = ov_proved_vals - base_proved_vals
    if "not_offered" in out and newly_proved:
        kept_marks = [copy.deepcopy(m) for m in out["not_offered"] if m.get("value") not in newly_proved]
        if kept_marks:
            out["not_offered"] = kept_marks
        else:
            out.pop("not_offered", None)

    out.pop("unproved_reason", None)
    out.pop("unproved_sets", None)
    return out


def _with_provenance(doc: dict, base_prov: dict | None, tier: str | None) -> dict:
    if tier is None:
        return {k: v for k, v in doc.items() if k != "provenance"}
    prov = copy.deepcopy(base_prov) if isinstance(base_prov, dict) else {}
    prov["evidence_tier"] = tier
    out = {}
    placed = False
    for k, v in doc.items():
        if k == "provenance":
            continue
        if k == "settings" and not placed:
            out["provenance"] = prov
            placed = True
        out[k] = v
    if not placed:
        out["provenance"] = prov
    return out


def layer(base_doc: dict, overlay_doc: dict) -> tuple[dict, dict]:
    """Layer camera-proved settings from `overlay_doc` onto `base_doc` and return `(public_doc, stats)`."""
    base_pub, _ = definitions.split(copy.deepcopy(base_doc))
    ov_pub, _ = definitions.split(copy.deepcopy(overlay_doc))
    model, firmware, _sig = _check_compatible(base_pub, ov_pub)

    base_tier = _tier(base_pub)
    ov_tier = _tier(ov_pub)
    ov_by_key = {s["key"]: s for s in ov_pub.get("settings") or ()}
    seen_keys: set[str] = set()

    stats: dict = {
        "camera": f"{model}_fw{firmware}",
        "kept_base": 0,
        "promoted": 0,
        "merged": 0,
        "added": 0,
        "added_values": 0,
        "label_diffs": [],
        "total": 0,
        "camera_proved": 0,
        "unverified": 0,
        "evidence_tier": None,
    }

    merged_settings: list[dict] = []
    for base_s in base_pub.get("settings") or ():
        key = base_s["key"]
        seen_keys.add(key)
        ov_s = ov_by_key.get(key)
        if ov_s is None or not is_camera_proved(ov_s, ov_tier):
            merged_settings.append(_tag_unverified(base_s, base_tier))
            stats["kept_base"] += 1
        elif not is_camera_proved(base_s, base_tier):
            merged_settings.append(_strip_camera_tier(ov_s))
            stats["promoted"] += 1
        else:
            merged_settings.append(_merge_setting(base_s, ov_s, stats))
            stats["merged"] += 1

    for ov_s in ov_pub.get("settings") or ():
        key = ov_s["key"]
        if key not in seen_keys and is_camera_proved(ov_s, ov_tier):
            seen_keys.add(key)
            merged_settings.append(_strip_camera_tier(ov_s))
            stats["added"] += 1

    has_proved = any(is_camera_proved(s, None) for s in merged_settings)
    has_unverified = any((s.get("proved") or {}).get("evidence_tier") == "unverified" for s in merged_settings)
    if has_proved and has_unverified:
        final_tier: str | None = "mixed"
    elif has_proved:
        final_tier = None
    else:
        final_tier = base_tier

    merged = dict(base_pub)
    base_tabs = list(base_pub.get("tabs") or [])
    for t in ov_pub.get("tabs") or ():
        if t not in base_tabs:
            base_tabs.append(t)
    if base_tabs:
        merged["tabs"] = base_tabs
    merged["settings"] = merged_settings
    merged = _with_provenance(merged, base_pub.get("provenance"), final_tier)

    camera_key = definitions.key(merged)
    if definitions.camera_file(camera_key).exists():
        merged = fromdata.from_data(merged, rebuild=False)
    pub, _ = definitions.split(merged)

    leaks = definitions.evidence_in_public(pub)
    if leaks:
        raise ValueError(f"Merged definition is not lean for public export: {leaks[0]}")
    standards.validate_draft202012(pub, DEFINITION_SCHEMA, f"{camera_key}.json")

    stats["total"] = len(pub.get("settings") or ())
    stats["camera_proved"] = sum(1 for s in pub.get("settings") or () if is_camera_proved(s, final_tier))
    stats["unverified"] = sum(
        1 for s in pub.get("settings") or () if ((s.get("proved") or {}).get("evidence_tier") or final_tier) == "unverified"
    )
    stats["evidence_tier"] = final_tier or "camera_proved"
    return pub, stats


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--base", type=Path, required=True, help="Existing base public definition (.json)")
    ap.add_argument("--overlay", type=Path, required=True, help="Second mapper's definition (.json)")
    ap.add_argument("--out", type=Path, help="Output definition path (defaults to --base when --write is set)")
    ap.add_argument("--write", action="store_true", help="Write the merged public definition to --out")
    ap.add_argument("--json", action="store_true", help="Print machine-readable merge summary as JSON")
    args = ap.parse_args(argv)

    base_doc = json.loads(args.base.read_text(encoding="utf-8"))
    ov_doc = json.loads(args.overlay.read_text(encoding="utf-8"))
    pub, stats = layer(base_doc, ov_doc)

    if args.write:
        out_path = args.out or args.base
        definitions._dump(out_path, definitions.public_text(pub))

    if args.json:
        print(json.dumps(stats, indent=2, ensure_ascii=False))
    else:
        target = (args.out or args.base) if args.write else None
        action = f"Wrote {target}" if target else "Dry-run"
        print(
            f"{action} ({stats['camera']}, tier={stats['evidence_tier']}): "
            f"{stats['total']} settings ({stats['camera_proved']} camera-proved, {stats['unverified']} unverified); "
            f"promoted={stats['promoted']}, merged={stats['merged']} (+{stats['added_values']} values), "
            f"added={stats['added']}, kept_base={stats['kept_base']}, label_diffs={len(stats['label_diffs'])}"
        )
        for d in stats["label_diffs"]:
            print(f"  label diff {d['key']} value {d['value']}: base={d['base']!r} overlay={d['overlay']!r}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

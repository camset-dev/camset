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
import contextlib
import copy
import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import ROOT, definitions, grey_rules, menu_rows, standards  # noqa: E402
from writer import fromdata, hand_evidence, hand_facts, hand_tables, labels, listgaps  # noqa: E402

DEFINITION_SCHEMA = ROOT / "schemas" / "definition.schema.json"
_PLACEMENT_FIELDS = ("row", "row_at", "under_option", "row_tab", "row_group", "row_mode", "row_icons")
_RAW_OVERLAY_COORD = re.compile(r"@\d+(?:,\d+|\.key\.\d+)")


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


def _copy_placement(dst: dict, src: dict) -> bool:
    """Copy missing camera menu placement fields from `src` to `dst`; return True when copied."""
    copied = False
    if "row" not in dst and "row" in src:
        for f in _PLACEMENT_FIELDS:
            if f in src:
                dst[f] = copy.deepcopy(src[f])
        copied = True
    if "row_menus" not in dst and "row_menus" in src:
        dst["row_menus"] = copy.deepcopy(src["row_menus"])
        if "row_places" not in dst and "row_places" in src:
            dst["row_places"] = copy.deepcopy(src["row_places"])
    return copied


def _is_empty_sampled(setting: dict) -> bool:
    """Return True for a sampled-only stub lacking option values, numeric range, or text."""
    if setting.get("values") or setting.get("range") or setting.get("text"):
        return False
    p = setting.get("proved")
    if not isinstance(p, dict) or "values" in p:
        return False
    return isinstance(p.get("sampled"), dict)


def _is_raw_overlay_name(name: str) -> bool:
    """Return True when `name` looks like an unfixed menu-path or picker-coordinate placeholder."""
    return " / " in name or " > " in name or bool(_RAW_OVERLAY_COORD.search(name))


def _is_clean_base_name(name: str) -> bool:
    """Return True when a Draft base name is clean enough to prefer over a raw overlay placeholder."""
    stripped = name.strip()
    return bool(stripped) and not stripped.lower().startswith("unknown") and not _is_raw_overlay_name(stripped)


def _apply_hand_label_fixes(setting: dict, label_fixes: dict, value_fixes: dict) -> set:
    """Apply public `VALUE_FIXES` and `LABEL_FIXES` to `setting['values']` in place; return changed value codes."""
    vals = setting.get("values")
    if not isinstance(vals, list) or not (label_fixes or value_fixes):
        return set()
    key = setting.get("key")
    fixed_codes: set = set()
    for pair in vals:
        if not isinstance(pair, list) or len(pair) != 2:
            continue
        code, lab = pair
        new_lab = value_fixes.get((key, code))
        if new_lab is None:
            new_lab = label_fixes.get(lab)
        if new_lab is not None and new_lab != lab:
            pair[1] = new_lab
            fixed_codes.add(code)
    return fixed_codes


_GREY_FIX_FIELDS = ("inactive_when", "inactive_if", "inactive_rules", "grey_in", "option_inactive")


def _extract_clause_rules(field: str, val) -> list[dict]:
    if field in ("inactive_when", "inactive_if"):
        return [val] if isinstance(val, dict) else []
    if field in ("inactive_rules", "option_inactive") and isinstance(val, list):
        return [
            r
            for c in val
            if isinstance(c, dict)
            for r in (c.get("all") or ())
            if isinstance(r, dict)
        ]
    return []


def _sync_proved_grey_rules(
    settings: list[dict],
    grey_rules_tbl: dict,
    stats: dict,
    camera: dict | None = None,
) -> None:
    """Sync hand-table grey rules atomically while preserving valid base firmware grey rules on unmanaged settings."""
    by_slot: dict[tuple[int, int | None], list[dict]] = {}
    for s in settings:
        slot = grey_rules._slot_from_setting(s)
        if slot is not None:
            by_slot.setdefault(slot, []).append(s)

    for s in settings:
        key = s.get("key")
        fix = grey_rules_tbl.get(key)
        grey_keys = [f for f in _GREY_FIX_FIELDS if isinstance(fix, dict) and f in fix]
        if not is_camera_proved(s, None):
            for f in grey_keys:
                stats["skipped_unverified_grey_rules"].append({
                    "key": key,
                    "field": f,
                    "reason": "target is unverified",
                })
            continue

        if not isinstance(fix, dict):
            continue

        unproved_blocker = None
        for f in grey_keys:
            val = fix[f]
            if val is None or f == "grey_in":
                continue
            for r in _extract_clause_rules(f, val):
                rec = r.get("record")
                idx = r.get("index") if grey_rules._is_int(r.get("index")) else None
                if not grey_rules._is_int(rec):
                    raise ValueError(f"GREY_RULES[{key!r}].{f} has invalid blocker record {rec!r}")
                hits = by_slot.get((rec, idx), [])
                if not hits:
                    slot_s = f"0x{rec:04x}[{idx}]" if idx is not None else f"0x{rec:04x}"
                    raise ValueError(f"GREY_RULES[{key!r}].{f} references missing blocker record {slot_s}")
                if not any(is_camera_proved(b, None) for b in hits):
                    unproved_blocker = rec
                    break
            if unproved_blocker is not None:
                break

        skip_all = unproved_blocker is not None
        if skip_all:
            for f in grey_keys:
                stats["skipped_unverified_grey_rules"].append({
                    "key": key,
                    "field": f,
                    "blocker_record": unproved_blocker,
                    "reason": "blocker missing or unverified",
                })
        else:
            for f in grey_keys:
                val = fix[f]
                if val is None:
                    if f in s:
                        s.pop(f, None)
                        stats["grey_rules_applied"] += 1
                elif s.get(f) != val:
                    s[f] = copy.deepcopy(val)
                    stats["grey_rules_applied"] += 1

        for f in grey_rules.FIELDS:
            if (skip_all or f not in fix) and f in s:
                s.pop(f, None)
                stats["grey_rules_applied"] += 1

        if skip_all and "inactive_when" in fix and "inactive_when" in s:
            s.pop("inactive_when", None)
            stats["grey_rules_applied"] += 1

        iw = s.get("inactive_when")
        if isinstance(iw, dict):
            rec = iw.get("record")
            idx = iw.get("index") if grey_rules._is_int(iw.get("index")) else None
            if grey_rules._is_int(rec):
                hits = by_slot.get((rec, idx), [])
                if hits and not any(is_camera_proved(b, None) for b in hits):
                    s.pop("inactive_when", None)
                    stats["grey_rules_applied"] += 1

    grey_fields = ("inactive_when", *grey_rules.FIELDS)
    for s in settings:
        if isinstance(grey_rules_tbl.get(s.get("key")), dict):
            continue
        others = [{k: v for k, v in o.items() if k not in grey_fields} for o in settings if o is not s]
        for gf in grey_fields:
            if gf not in s:
                continue
            test_s = {k: v for k, v in s.items() if k not in grey_fields}
            test_s[gf] = s[gf]
            errs = (
                grey_rules.problems({"camera": camera or {}, "settings": [test_s]})
                + grey_rules.reference_problems({"camera": camera or {}, "settings": [test_s, *others]})
            )
            if errs:
                s.pop(gf, None)
                stats["grey_rules_applied"] += 1


def _apply_hand_record_fixes(setting: dict, setting_overrides: dict) -> int:
    """Apply public `SETTING_OVERRIDES` fields to a camera-proved setting in place."""
    fix = setting_overrides.get(setting.get("key"))
    if not isinstance(fix, dict):
        return 0
    changed = 0
    for field in ("name", "tab", "group", "range", "unit", "modes", "note"):
        if field not in fix:
            continue
        val = fix[field]
        if val is not None and setting.get(field) != val:
            setting[field] = copy.deepcopy(val)
            changed += 1
    return changed


def _adapt_option_tree(out: dict) -> None:
    """Prune `option_tree` to match `values` (dropping absent codes); clear invalid trees and `screen`."""
    if "option_tree" not in out or "values" not in out:
        return
    if menu_rows.option_tree(out) is not None:
        return
    valid_codes = {v for v, _ in out.get("values") or [] if not isinstance(v, (list, dict))}
    pruned = []
    for node in out.get("option_tree") or []:
        if not isinstance(node, dict) or not node.get("label"):
            continue
        if node.get("options"):
            opts = [list(o) for o in node["options"] if isinstance(o, (list, tuple)) and o and o[0] in valid_codes]
            if len(opts) >= 2:
                pruned.append({"label": node["label"], "options": opts})
            elif len(opts) == 1:
                pruned.append({"label": node["label"], "value": opts[0][0]})
        elif node.get("value") is not None and node["value"] in valid_codes:
            pruned.append({"label": node["label"], "value": node["value"]})
    candidate = {**out, "option_tree": pruned}
    if len(pruned) >= 2 and menu_rows.option_tree(candidate) is not None:
        out["option_tree"] = pruned
    else:
        out.pop("option_tree", None)
        out.pop("screen", None)


def _apply_menu_scope(s: dict, menus: list[str], base_s: dict | None = None) -> None:
    """Constrain `s`'s `row_menus` to `menus`, filtering/copying `row_places` and preserving `row_mode`."""
    s["row_menus"] = copy.deepcopy(menus)
    want_menus = set(menus)
    if base_s and isinstance(base_s.get("row_places"), dict):
        rp = {m: copy.deepcopy(v) for m, v in base_s["row_places"].items() if m in want_menus}
        if rp:
            s["row_places"] = rp
        else:
            s.pop("row_places", None)
    elif isinstance(s.get("row_places"), dict):
        rp = {m: v for m, v in s["row_places"].items() if m in want_menus}
        if rp:
            s["row_places"] = rp
        else:
            s.pop("row_places", None)
    if "Still" not in want_menus and base_s and base_s.get("row_mode") and not s.get("row_mode"):
        s["row_mode"] = base_s["row_mode"]


def _reconcile_split_mode_siblings(settings: list[dict], base_by_key: dict[str, dict]) -> None:
    """Prevent split-mode sibling records sharing one row from tripping linked_refusal with overlapping row_menus."""
    groups: dict[tuple, list[dict]] = {}
    for s in settings:
        if s.get("row") and "row_menus" in s and not s.get("copy_of"):
            k = (s.get("name"), tuple(s["row"]), tuple(s.get("row_at") or ()), s.get("under_option"))
            groups.setdefault(k, []).append(s)
    for ss in groups.values():
        for i, a in enumerate(ss):
            for b in ss[i + 1:]:
                ma = list(a.get("row_menus") or ())
                mb = list(b.get("row_menus") or ())
                if ma == mb or not (set(ma) & set(mb)):
                    continue
                ba = base_by_key.get(a.get("key")) or {}
                bb = base_by_key.get(b.get("key")) or {}
                b_ma = list(ba.get("row_menus") or ())
                b_mb = list(bb.get("row_menus") or ())
                if b_ma and b_mb and not (set(b_ma) & set(b_mb)):
                    _apply_menu_scope(a, b_ma, ba)
                    _apply_menu_scope(b, b_mb, bb)
                elif set(ma) < set(mb) and (set(mb) - set(ma)):
                    _apply_menu_scope(b, [m for m in mb if m not in ma], bb)
                elif set(mb) < set(ma) and (set(ma) - set(mb)):
                    _apply_menu_scope(a, [m for m in ma if m not in mb], ba)


def _promote_setting(base_s: dict, ov_s: dict, base_tabs: list[str], stats: dict) -> dict:
    """Promote unverified `base_s` with camera-proved `ov_s`, keeping base placement, tab/group, and clean names."""
    out = _strip_camera_tier(ov_s)
    for f in (*grey_rules.FIELDS, "inactive_when"):
        out.pop(f, None)
    valid_tabs = set(base_tabs)
    cross_tab = bool(
        valid_tabs
        and base_s.get("tab") in valid_tabs
        and out.get("tab") in valid_tabs
        and base_s.get("tab") != out.get("tab")
    )
    if _copy_placement(out, base_s):
        stats["preserved_placement"] += 1
    elif (
        not cross_tab
        and base_s.get("row") and out.get("row")
        and isinstance(base_s.get("row_at"), list) and base_s["row_at"]
        and isinstance(out.get("row_at"), list) and out["row_at"]
        and menu_rows.norm(menu_rows.drawn(base_s["row"][0])) == menu_rows.norm(menu_rows.drawn(out["row"][0]))
        and (base_s.get("row_icons") or []) == (out.get("row_icons") or base_s.get("row_icons") or [])
    ):
        out["row_at"] = [base_s["row_at"][0], *out["row_at"][1:]]
        if "row_icons" not in out and "row_icons" in base_s:
            out["row_icons"] = copy.deepcopy(base_s["row_icons"])
        base_menus = base_s.get("row_menus")
        if base_menus and ("row_menus" not in out or set(base_menus) < set(out.get("row_menus") or ())):
            out["row_menus"] = copy.deepcopy(base_menus)
        if isinstance(base_s.get("row_places"), dict):
            want_menus = set(out.get("row_menus") or ())
            rp = (
                {m: copy.deepcopy(v) for m, v in base_s["row_places"].items() if m in want_menus}
                if want_menus else copy.deepcopy(base_s["row_places"])
            )
            if rp:
                out["row_places"] = rp
            else:
                out.pop("row_places", None)
        elif "row_places" in out and ov_s.get("row_at") != base_s.get("row_at"):
            out.pop("row_places", None)
        if "Still" not in (out.get("row_menus") or ()) and base_s.get("row_mode") and not out.get("row_mode"):
            out["row_mode"] = base_s["row_mode"]

    ov_tab = out.get("tab") or ""
    base_tab = base_s.get("tab") or ""
    if (not ov_tab or (valid_tabs and ov_tab not in valid_tabs)) and base_tab and (not valid_tabs or base_tab in valid_tabs):
        out["tab"] = base_tab
        if (not out.get("group") or out.get("group") == ov_s.get("name") or (valid_tabs and ov_tab and ov_tab not in valid_tabs)) and base_s.get("group"):
            out["group"] = base_s["group"]
    elif not out.get("group") and base_s.get("group"):
        out["group"] = base_s["group"]

    ov_name = out.get("name") or ""
    base_name = base_s.get("name") or ""
    if (
        (_is_raw_overlay_name(ov_name) and _is_clean_base_name(base_name))
        or (ov_name and base_name in (f"{ov_name} (Movie)", f"{ov_name} (S&Q)", f"{ov_name} (Stills)"))
    ):
        if out.get("group") == ov_name and base_s.get("group"):
            out["group"] = base_s["group"]
        out["name"] = base_name
        stats["preserved_names"].append({"key": out["key"], "base": base_name, "overlay": ov_s.get("name")})

    for meta_f in (
        "option_tree", "range", "step", "unit", "shown_as", "frame",
        "copies", "copy_of", "copy_for", "at_most", "at_least", "screen", "pane",
        "menu_code",
    ):
        if meta_f not in out and meta_f in base_s:
            out[meta_f] = copy.deepcopy(base_s[meta_f])

    ov_proved_codes = list((ov_s.get("proved") or {}).get("values") or ())
    if not out.get("values") and not ov_proved_codes and out.get("range") == [0, 32767] and base_s.get("values"):
        out["values"] = copy.deepcopy(base_s["values"])
        out.pop("range", None)
    elif out.get("values") and base_s.get("values") and len(base_s["values"]) <= 20:
        ov_vals = list(out["values"])
        ov_codes = {v for v, _ in ov_vals}
        ov_labels = {lab.strip().lower() for _, lab in ov_vals if isinstance(lab, str)}
        merged_vals = list(ov_vals)
        for v, b_lab in base_s["values"]:
            if v in ov_codes or not isinstance(b_lab, str):
                continue
            cleaned = b_lab.strip()
            if cleaned and cleaned != "-" and cleaned.lower() not in ov_labels:
                merged_vals.append([v, b_lab])
                ov_codes.add(v)
                ov_labels.add(cleaned.lower())
        if len(merged_vals) > len(ov_vals):
            out["values"] = [[v, lab] for v, lab in sorted(merged_vals, key=lambda kv: labels.value_order(kv[0]))]

    valid_codes = {v for v, _ in out.get("values") or () if isinstance(v, int) and not isinstance(v, bool)}
    for gf in ("inactive_when", *grey_rules.FIELDS):
        if gf not in base_s:
            continue
        if gf == "option_inactive" and valid_codes and "range" not in out:
            entries = [
                copy.deepcopy(e)
                for e in (base_s.get("option_inactive") or ())
                if isinstance(e, dict)
                and e.get("option_values")
                and all(v in valid_codes for v in e["option_values"])
            ]
            if entries:
                out["option_inactive"] = entries
        else:
            out[gf] = copy.deepcopy(base_s[gf])

    _adapt_option_tree(out)
    return out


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

    _copy_placement(out, ov_s)
    for meta_f in (
        "option_tree", "range", "step", "unit", "shown_as", "frame",
        "copies", "copy_of", "copy_for", "keeps_apart",
        "at_most", "at_least", "screen", "pane", "menu_code",
    ):
        if meta_f not in out and meta_f in ov_s:
            out[meta_f] = copy.deepcopy(ov_s[meta_f])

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
    all_proved_vals = base_proved_vals | ov_proved_vals
    newly_by_ov = ov_proved_vals - base_proved_vals
    newly_by_base = base_proved_vals - ov_proved_vals
    combined_marks = []
    seen_mark_vals = set()
    for m, drop_vals in (
        *((m, newly_by_ov) for m in (out.get("not_offered") or ())),
        *((m, newly_by_base) for m in (ov_s.get("not_offered") or ())),
    ):
        if not isinstance(m, dict):
            continue
        mv = m.get("value")
        m_key = json.dumps(mv, sort_keys=True)
        if (mv in drop_vals and not m.get("held")) or m_key in seen_mark_vals:
            continue
        seen_mark_vals.add(m_key)
        m_clean = copy.deepcopy(m)
        m_clean.pop("evidence", None)
        combined_marks.append(m_clean)
    if combined_marks:
        out["not_offered"] = combined_marks
    else:
        out.pop("not_offered", None)

    ur = out.get("unproved_reason") or ov_s.get("unproved_reason")
    listed_vals = {v for v, _ in out.get("values") or () if not isinstance(v, (list, dict))}
    has_unproved_vals = bool(listed_vals - all_proved_vals) if listed_vals else (not all_proved_vals)
    out.pop("unproved_reason", None)
    if isinstance(ur, dict) and ur.get("kind") == "state" and has_unproved_vals:
        out["unproved_reason"] = {"kind": "state", "why": ur["why"]}
    out.pop("unproved_sets", None)
    valid_codes = {v for v, _ in out.get("values") or () if isinstance(v, int) and not isinstance(v, bool)}
    for gf in ("inactive_when", *grey_rules.FIELDS):
        if gf not in base_s:
            continue
        if gf == "option_inactive" and valid_codes and "range" not in out:
            entries = [
                copy.deepcopy(e)
                for e in (base_s.get("option_inactive") or ())
                if isinstance(e, dict)
                and e.get("option_values")
                and all(v in valid_codes for v in e["option_values"])
            ]
            if entries:
                out["option_inactive"] = entries
        else:
            out[gf] = copy.deepcopy(base_s[gf])

    _adapt_option_tree(out)
    return out


def _enforce_relational_integrity(doc: dict, *, all_input_keys: set[str] | None = None) -> None:
    """Repair or prune any dangling `copies`/`copy_of`, `screen`/`pane`, `at_most`/`at_least`, or `keeps_apart`."""
    settings = doc.get("settings") or []
    by_key = {s["key"]: s for s in settings if isinstance(s, dict) and "key" in s}
    real_doc = len(settings) >= 20
    known_keys = set(by_key) | (all_input_keys or set())

    for s in settings:
        k = s.get("key")
        if "copies" in s:
            kept = [
                c for c in (s.get("copies") or ())
                if (c in by_key and by_key[c].get("copy_of") == k)
                or (not real_doc and c not in known_keys)
            ]
            if kept:
                s["copies"] = kept
            else:
                s.pop("copies", None)
        co = s.get("copy_of")
        if co is not None:
            if co in by_key:
                if k not in (by_key[co].get("copies") or ()):
                    s.pop("copy_of", None)
                    s.pop("copy_for", None)
            elif real_doc or co in known_keys:
                s.pop("copy_of", None)
                s.pop("copy_for", None)

    for s in settings:
        k = s.get("key")
        am = s.get("at_most")
        if isinstance(am, dict):
            up_k = am.get("setting")
            if up_k in by_key:
                up = by_key[up_k]
                if not isinstance(up.get("at_least"), dict) or up["at_least"].get("setting") != k:
                    s.pop("at_most", None)
            elif real_doc or up_k in known_keys:
                s.pop("at_most", None)
        al = s.get("at_least")
        if isinstance(al, dict):
            lo_k = al.get("setting")
            if lo_k in by_key:
                lo = by_key[lo_k]
                if not isinstance(lo.get("at_most"), dict) or lo["at_most"].get("setting") != k:
                    s.pop("at_least", None)
            elif real_doc or lo_k in known_keys:
                s.pop("at_least", None)

    screen_masters = {
        (tuple(m["row"]), m.get("row_mode"))
        for m in settings
        if m.get("screen") is True and m.get("row")
    }
    for s in settings:
        if "pane" in s:
            r = tuple(s.get("row") or ())
            rm = s.get("row_mode")
            if not r or ((r, rm) not in screen_masters and (r, None) not in screen_masters):
                s.pop("pane", None)

    for s in settings:
        ka = s.get("keeps_apart")
        if isinstance(ka, list):
            kept_ka = [
                e for e in ka
                if isinstance(e, dict) and e.get("setting") in by_key and bool(by_key[e["setting"]].get("copies"))
            ]
            if kept_ka:
                s["keeps_apart"] = kept_ka
            else:
                s.pop("keeps_apart", None)


def _with_provenance(doc: dict, base_prov: dict | None, tier: str | None) -> dict:
    if tier is None:
        return {k: v for k, v in doc.items() if k != "provenance"}
    prov = copy.deepcopy(base_prov) if isinstance(base_prov, dict) else {}
    prov["evidence_tier"] = tier
    if tier != "unverified":
        prov.pop("bundle_sha256", None)
        prov.pop("bundle_sri", None)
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


def layer(
    base_doc: dict,
    overlay_doc: dict,
    *,
    apply_hand_fixes: bool = True,
    refresh_only: bool = False,
    quiet: bool = False,
) -> tuple[dict, dict]:
    """Layer camera-proved settings from `overlay_doc` onto `base_doc` and return `(public_doc, stats)`."""
    base_pub, _ = definitions.split(copy.deepcopy(base_doc))
    ov_pub, _ = definitions.split(copy.deepcopy(overlay_doc))
    model, firmware, _sig = _check_compatible(base_pub, ov_pub)

    camera_key = f"{model}_fw{firmware}"
    has_camera_file = definitions.camera_file(camera_key).exists()
    label_fixes: dict = {}
    value_fixes: dict = {}
    setting_overrides: dict = {}
    grey_rules_tbl: dict = {}
    unproved_tbl: dict = {}
    screen_panes_tbl: dict = {}
    hand_ev_loaded = None
    if apply_hand_fixes and has_camera_file:
        tables = hand_tables.load(camera_key, evidence=False)
        label_fixes = dict(tables.LABEL_FIXES)
        value_fixes = dict(tables.VALUE_FIXES)
        setting_overrides = dict(tables.SETTING_OVERRIDES)
        grey_rules_tbl = dict(tables.GREY_RULES)
        unproved_tbl = dict(getattr(tables, "UNPROVED", None) or {})
        screen_panes_tbl = dict(getattr(tables, "SCREEN_PANES", None) or {})
        hand_ev_loaded = getattr(tables, "HAND_EVIDENCE", None)

    base_tier = _tier(base_pub)
    ov_tier = _tier(ov_pub)
    base_tabs = list(base_pub.get("tabs") or [])
    ov_by_key = {s["key"]: s for s in ov_pub.get("settings") or ()}
    seen_keys: set[str] = set()

    stats: dict = {
        "camera": camera_key,
        "kept_base": 0,
        "promoted": 0,
        "merged": 0,
        "added": 0,
        "added_values": 0,
        "preserved_placement": 0,
        "preserved_names": [],
        "skipped_empty_sampled": [],
        "skipped_one_short": [],
        "label_fixes_applied": 0,
        "label_diffs": [],
        "grey_rules_applied": 0,
        "skipped_unverified_grey_rules": [],
        "total": 0,
        "camera_proved": 0,
        "unverified": 0,
        "evidence_tier": None,
    }

    merged_settings: list[dict] = []
    promoted_meta: dict[str, tuple[dict, int, int]] = {}
    added_keys: set[str] = set()
    for base_s in base_pub.get("settings") or ():
        key = base_s["key"]
        seen_keys.add(key)
        ov_s = ov_by_key.get(key)
        base_proved = is_camera_proved(base_s, base_tier)
        ov_proved = ov_s is not None and is_camera_proved(ov_s, ov_tier)

        if refresh_only:
            s_out = _strip_camera_tier(base_s) if base_proved else _tag_unverified(base_s, base_tier)
            if base_proved:
                stats["label_fixes_applied"] += len(_apply_hand_label_fixes(s_out, label_fixes, value_fixes))
                _apply_hand_record_fixes(s_out, setting_overrides)
            merged_settings.append(s_out)
            stats["kept_base"] += 1
            continue

        if ov_proved and _is_empty_sampled(ov_s):
            s_out = _strip_camera_tier(base_s) if base_proved else _tag_unverified(base_s, base_tier)
            if base_proved:
                stats["label_fixes_applied"] += len(_apply_hand_label_fixes(s_out, label_fixes, value_fixes))
                _apply_hand_record_fixes(s_out, setting_overrides)
            merged_settings.append(s_out)
            stats["kept_base"] += 1
            stats["skipped_empty_sampled"].append(key)
            continue

        if not ov_proved:
            s_out = _tag_unverified(base_s, base_tier)
            if base_proved:
                stats["label_fixes_applied"] += len(_apply_hand_label_fixes(s_out, label_fixes, value_fixes))
                _apply_hand_record_fixes(s_out, setting_overrides)
            merged_settings.append(s_out)
            stats["kept_base"] += 1
        elif not base_proved:
            prev_pl = stats["preserved_placement"]
            prev_nm = len(stats["preserved_names"])
            s_out = _promote_setting(base_s, ov_s, base_tabs, stats)
            stats["label_fixes_applied"] += len(_apply_hand_label_fixes(s_out, label_fixes, value_fixes))
            _apply_hand_record_fixes(s_out, setting_overrides)
            merged_settings.append(s_out)
            promoted_meta[key] = (base_s, stats["preserved_placement"] - prev_pl, len(stats["preserved_names"]) - prev_nm)
            stats["promoted"] += 1
        else:
            b_copy = copy.deepcopy(base_s)
            o_copy = copy.deepcopy(ov_s)
            fixed_b = _apply_hand_label_fixes(b_copy, label_fixes, value_fixes)
            fixed_o = _apply_hand_label_fixes(o_copy, label_fixes, value_fixes)
            stats["label_fixes_applied"] += len(fixed_b) + len(fixed_o - fixed_b)
            s_out = _merge_setting(b_copy, o_copy, stats)
            _apply_hand_record_fixes(s_out, setting_overrides)
            merged_settings.append(s_out)
            stats["merged"] += 1

    if not refresh_only:
        for ov_s in ov_pub.get("settings") or ():
            key = ov_s["key"]
            if key not in seen_keys and is_camera_proved(ov_s, ov_tier):
                seen_keys.add(key)
                if _is_empty_sampled(ov_s):
                    stats["skipped_empty_sampled"].append(key)
                    continue
                s_out = _strip_camera_tier(ov_s)
                stats["label_fixes_applied"] += len(_apply_hand_label_fixes(s_out, label_fixes, value_fixes))
                _apply_hand_record_fixes(s_out, setting_overrides)
                merged_settings.append(s_out)
                added_keys.add(key)
                stats["added"] += 1

    cam_f = definitions.camera_file(camera_key)
    cam_is_partial = bool(json.loads(cam_f.read_text(encoding="utf-8")).get("partial")) if cam_f.exists() else False
    base_is_partial_no_draft = cam_is_partial or (
        base_tier == "mixed"
        and not any(((s.get("proved") or {}).get("evidence_tier") or base_tier) == "unverified" for s in (base_pub.get("settings") or ()))
        and not cam_f.exists()
    )
    has_proved = any(is_camera_proved(s, None) for s in merged_settings)
    has_unverified = any((s.get("proved") or {}).get("evidence_tier") == "unverified" for s in merged_settings)
    if (has_proved and has_unverified) or base_is_partial_no_draft:
        final_tier: str | None = "mixed"
    elif has_proved:
        final_tier = None
    else:
        final_tier = base_tier

    merged = dict(base_pub)
    merged_tabs = list(base_tabs)
    for t in ov_pub.get("tabs") or ():
        if t not in merged_tabs:
            merged_tabs.append(t)
    if merged_tabs:
        merged["tabs"] = merged_tabs
    merged["settings"] = merged_settings
    merged = _with_provenance(merged, base_pub.get("provenance"), final_tier)
    if apply_hand_fixes and has_camera_file and unproved_tbl:
        for s_out in merged["settings"]:
            k = s_out.get("key")
            if not is_camera_proved(s_out, None) or s_out.get("unproved_reason"):
                continue
            entry = unproved_tbl.get(k)
            if not (isinstance(entry, (tuple, list)) and len(entry) >= 3 and entry[0] == "state"):
                continue
            p_vals = set((s_out.get("proved") or {}).get("values") or ())
            listed_vals = {v for v, _ in s_out.get("values") or () if not isinstance(v, (list, dict))}
            if (bool(listed_vals - p_vals) if listed_vals else (not p_vals)):
                s_out["unproved_reason"] = {"kind": "state", "why": entry[2]}

    drop_added: list[int] = []
    for idx, s_out in enumerate(merged["settings"]):
        key = s_out.get("key")
        if key not in promoted_meta and key not in added_keys:
            continue
        if listgaps.one_short({"settings": [s_out]}):
            stats["skipped_one_short"].append(key)
            if key in promoted_meta:
                orig_base, pl_delta, nm_delta = promoted_meta[key]
                merged["settings"][idx] = _tag_unverified(orig_base, base_tier)
                stats["promoted"] -= 1
                stats["kept_base"] += 1
                stats["preserved_placement"] -= pl_delta
                if nm_delta:
                    stats["preserved_names"] = [e for e in stats["preserved_names"] if e.get("key") != key]
            else:
                drop_added.append(idx)
                stats["added"] -= 1
    if drop_added:
        for idx in reversed(drop_added):
            merged["settings"].pop(idx)

    if stats["skipped_one_short"]:
        has_proved = any(is_camera_proved(s, None) for s in merged["settings"])
        has_unverified = any((s.get("proved") or {}).get("evidence_tier") == "unverified" for s in merged["settings"])
        if (has_proved and has_unverified) or base_is_partial_no_draft:
            final_tier = "mixed"
        elif has_proved:
            final_tier = None
        else:
            final_tier = base_tier
        merged = _with_provenance(merged, base_pub.get("provenance"), final_tier)

    if apply_hand_fixes and has_camera_file:
        _sync_proved_grey_rules(merged["settings"], grey_rules_tbl, stats, camera=merged.get("camera"))
        active_grey_keys = {
            s["key"]
            for s in merged["settings"]
            if is_camera_proved(s, None) and ("grey_in" in s or "inactive_if" in s)
        }
        unbacked = hand_facts.unbacked_grey_rules(
            grey_rules_tbl, base_pub, ov_pub, active_keys=active_grey_keys
        )
        if unbacked:
            if hand_ev_loaded is not None:
                ev_tables = {"GREY_RULES": grey_rules_tbl}
            else:
                ev_doc, _ = hand_evidence.read_doc(camera_key)
                ev_tables = (ev_doc or {}).get("tables") or {}
            gaps = hand_facts.grey_look_gaps(unbacked, ev_tables, hand_facts.camera_modes(camera_key))
            if gaps:
                raise ValueError(hand_facts.grey_look_stop(camera_key, gaps))

    base_by_key = {s["key"]: s for s in base_pub.get("settings") or () if "key" in s}
    all_input_keys = set(base_by_key) | set(ov_by_key)
    _reconcile_split_mode_siblings(merged.get("settings") or [], base_by_key)
    fromdata._reconcile_mixed_places(merged.get("settings") or [], merged.get("menu") or [], final_tier)
    merged_keys = {s.get("key") for s in merged.get("settings") or () if isinstance(s, dict)}
    active_screens = {mk: pk for mk, pk in screen_panes_tbl.items() if mk in merged_keys}
    if active_screens:
        if quiet:
            with contextlib.redirect_stdout(sys.stderr):
                fromdata.with_screens(merged, active_screens)
        else:
            fromdata.with_screens(merged, active_screens)
    _enforce_relational_integrity(merged, all_input_keys=all_input_keys)
    camera_key = definitions.key(merged)
    if definitions.camera_file(camera_key).exists():
        with fromdata.screen_panes_scope(active_screens):
            if quiet:
                with contextlib.redirect_stdout(sys.stderr):
                    merged = fromdata.from_data(merged, rebuild=False)
            else:
                merged = fromdata.from_data(merged, rebuild=False)
        _enforce_relational_integrity(merged, all_input_keys=all_input_keys)
    pub, _ = definitions.split(merged)

    leaks = definitions.evidence_in_public(pub)
    if leaks:
        raise ValueError(f"Merged definition is not lean for public export: {leaks[0]}")
    proved_pub = [s for s in pub.get("settings") or () if is_camera_proved(s, final_tier)]
    short_errs = listgaps.one_short({"settings": proved_pub})
    if short_errs:
        bad_k = short_errs[0][0].get("key")
        raise ValueError(f"Merged definition has a public list one value short (Decision 16): {bad_k}")
    grey_errs = grey_rules.problems(pub) + grey_rules.reference_problems(pub)
    if grey_errs:
        raise ValueError(f"Merged definition has invalid grey rule(s): {grey_errs[0]}")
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
    ap.add_argument("--overlay", type=Path, default=None, help="Second mapper's definition (.json)")
    ap.add_argument(
        "--refresh-hand-fixes",
        action="store_true",
        help="Re-apply public hand_tables fixes onto --base without a separate --overlay file",
    )
    ap.add_argument("--out", type=Path, help="Output definition path (defaults to --base when --write is set)")
    ap.add_argument("--write", action="store_true", help="Write the merged public definition to --out")
    ap.add_argument("--json", action="store_true", help="Print machine-readable merge summary as JSON")
    args = ap.parse_args(argv)

    if args.overlay is None and not args.refresh_hand_fixes:
        ap.error("pass --overlay PATH or --refresh-hand-fixes")

    base_doc = json.loads(args.base.read_text(encoding="utf-8"))
    ov_doc = json.loads(args.overlay.read_text(encoding="utf-8")) if args.overlay else base_doc
    pub, stats = layer(
        base_doc,
        ov_doc,
        refresh_only=bool(args.refresh_hand_fixes and args.overlay is None),
        quiet=bool(args.json),
    )

    if args.write:
        out_path = args.out or args.base
        definitions.write(out_path, definitions.with_evidence(pub, out_path))

    if args.json:
        print(json.dumps(stats, indent=2, ensure_ascii=False))
    else:
        target = (args.out or args.base) if args.write else None
        action = f"Wrote {target}" if target else "Dry-run"
        print(
            f"{action} ({stats['camera']}, tier={stats['evidence_tier']}): "
            f"{stats['total']} settings ({stats['camera_proved']} camera-proved, {stats['unverified']} unverified); "
            f"promoted={stats['promoted']} (kept placement={stats['preserved_placement']}, names={len(stats['preserved_names'])}), "
            f"merged={stats['merged']} (+{stats['added_values']} values), "
            f"added={stats['added']}, kept_base={stats['kept_base']}, "
            f"skipped_empty_sampled={len(stats['skipped_empty_sampled'])}, "
            f"skipped_one_short={len(stats['skipped_one_short'])}, "
            f"label_fixes={stats['label_fixes_applied']}, grey_rules={stats['grey_rules_applied']}, "
            f"skipped_unverified_grey_rules={len(stats['skipped_unverified_grey_rules'])}, "
            f"label_diffs={len(stats['label_diffs'])}"
        )
        skipped = stats["skipped_empty_sampled"]
        if skipped:
            shown = ", ".join(skipped[:10])
            more = f" (+{len(skipped) - 10} more)" if len(skipped) > 10 else ""
            print(f"  skipped empty sampled stubs: {shown}{more}")
        short_skipped = stats["skipped_one_short"]
        if short_skipped:
            shown = ", ".join(short_skipped[:10])
            more = f" (+{len(short_skipped) - 10} more)" if len(short_skipped) > 10 else ""
            print(f"  skipped one-value-short promotions (Decision 16): {shown}{more}")
        for d in stats["label_diffs"]:
            print(f"  label diff {d['key']} value {d['value']}: base={d['base']!r} overlay={d['overlay']!r}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

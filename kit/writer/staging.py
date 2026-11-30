"""Generic detection and definition synthesis for trailing hold working-copy staging slots.

Cameras with multi-slot hold banks (such as N hold slots 0..N-1 plus a trailing [N] staging slot)
copy whichever hold's registration screen was opened last into slot [N] during hold proofs.
This module detects those lockstep moves directly from camera proof diffs (zero firmware tables
and zero hardcoded record IDs) and materializes the trailing [N] setting as an Expert-only
working copy sharing the established value table of slot [0].
"""
from __future__ import annotations

import collections
import copy
import re

STAGING_SUFFIX = " (working copy)"
_TRAILING_SLOT_NUM = re.compile(r"\s+\d+$")


def is_staging_setting(setting: dict) -> bool:
    """Return True when `setting` is an auto-synthesized trailing working-copy slot."""
    name = str(setting.get("name") or "")
    return name.endswith(STAGING_SUFFIX) and "row" not in setting


def _staging_group(slot0: dict) -> str:
    raw = str(slot0.get("group") or "Recall Custom hold").strip()
    base = _TRAILING_SLOT_NUM.sub("", raw).strip() or raw
    return f"{base}{STAGING_SUFFIX}"


def _staging_menu_label(path: list | tuple | None) -> str:
    if path and isinstance(path[0], str) and path[0].strip():
        return f"{path[0].strip()} (hold screen opened last)"
    return "Hold registration screen opened last"


def _is_int_code(val) -> bool:
    return isinstance(val, int) and not isinstance(val, bool)


def credit_whole_array(
    key: str,
    rec: dict,
    row_label: str,
    by_key: dict,
    menus: dict,
    proved: dict,
    came: dict,
    allowed: dict,
    *,
    default_run: str | None = None,
) -> bool:
    """Credit an unindexed non-scalar setting when pass 2 splits an array diff into base[idx]."""
    if "[" not in key or key in by_key:
        return False
    base = key.split("[", 1)[0]
    bs = by_key.get(base)
    if bs is None or bs.get("scalar") or bs.get("values") or "view only" in (bs.get("note") or "").lower():
        return False
    menus[base].add(row_label)
    allowed[base] |= set(rec.get("allowances") or ())
    runs = rec.get("runs") or ({default_run: None} if default_run is not None else {})
    for by, day in runs.items():
        came[base][by] = max(filter(None, (came[base].get(by), day)), default=None)
    proved.setdefault(base, set())
    return True


def detect_staging_slots(
    doc: dict,
    all_proofs: list[dict],
    *,
    cut_short: set[int] | None = None,
) -> list[dict]:
    """Identify trailing [N] staging slots from array hold records and proof lockstep moves."""
    groups: dict[str, dict[int, dict]] = collections.defaultdict(dict)
    counts: dict[str, int] = {}
    for s in doc.get("settings") or ():
        if s.get("area") != "global":
            continue
        key = str(s.get("key") or "")
        idx = s.get("index")
        count = s.get("count")
        if "[" not in key or not isinstance(idx, int) or not isinstance(count, int) or count < 3:
            continue
        base = key.split("[", 1)[0]
        groups[base][idx] = s
        counts.setdefault(base, count)

    eligible: dict[str, tuple[int, list[dict]]] = {}
    for base, by_idx in sorted(groups.items()):
        count = counts[base]
        n = count - 1
        if not all(i in by_idx for i in range(n)):
            continue
        if n in by_idx and not is_staging_setting(by_idx[n]):
            continue
        eligible[base] = (n, [by_idx[i] for i in range(n)])

    if not eligible:
        return []

    observed: dict[str, set[int]] = collections.defaultdict(set)
    menus: dict[str, set[str]] = collections.defaultdict(set)
    runs: dict[str, dict[str, str | None]] = collections.defaultdict(dict)
    allowances: dict[str, set[str]] = collections.defaultdict(set)
    skip = cut_short or set()

    for idx_proof, proof in enumerate(all_proofs or ()):
        if idx_proof in skip:
            continue
        for ch in proof.get("changes") or ():
            if not isinstance(ch, dict):
                continue
            base = str(ch.get("key") or "")
            if base not in eligible:
                continue
            n, _slots = eligible[base]
            before = ch.get("before")
            after = ch.get("after")
            if not isinstance(before, list) or not isinstance(after, list):
                continue
            if len(before) != n + 1 or len(after) != n + 1:
                continue
            after_n = after[n]
            if before[n] == after_n or not _is_int_code(after_n):
                continue
            if any(after_n == after[i] for i in range(n)):
                # Only record post-change values produced by the camera during the run;
                # never expose initial `before[n]` values (Decision 16).
                observed[base].add(after_n)
                menus[base].add(_staging_menu_label(proof.get("path")))
                run_name = proof.get("run")
                if isinstance(run_name, str) and run_name:
                    day = proof.get("date")
                    prev = runs[base].get(run_name)
                    runs[base][run_name] = max(filter(None, (prev, day)), default=None)
                allowance = proof.get("allowance")
                if isinstance(allowance, str) and allowance.strip():
                    allowances[base].add(allowance)

    out = []
    for base, (n, slots) in eligible.items():
        if not observed.get(base):
            continue
        out.append({
            "base": base,
            "index": n,
            "key": f"{base}[{n}]",
            "count": n + 1,
            "slots": slots,
            "observed_values": sorted(observed[base]),
            "menus": set(menus[base]),
            "runs": dict(runs[base]),
            "allowances": set(allowances[base]),
        })
    return out


def apply_staging_slots(
    doc: dict,
    by_key: dict,
    all_proofs: list[dict],
    proved: dict,
    menus: dict,
    came: dict,
    derived: dict,
    changed: list,
    allowed: dict,
    *,
    cut_short: set[int] | None = None,
    default_run: str | None = None,
    default_date: str | None = None,
) -> list[str]:
    """Synthesize/update staging-slot settings and record proofs + derived tables idempotently."""
    cands = detect_staging_slots(doc, all_proofs, cut_short=cut_short)
    touched: list[str] = []
    for cand in cands:
        slot0 = cand["slots"][0]
        key = cand["key"]
        name = f"{slot0['name']}{STAGING_SUFFIX}"
        group = _staging_group(slot0)
        note = (
            f"Working copy slot of {slot0['name']} that tracks the hold registration screen "
            "opened last, sharing the same value table as the hold slots."
        )
        want_values = copy.deepcopy(slot0.get("values") or [])
        s = by_key.get(key)
        if s is None:
            s = {
                f: copy.deepcopy(slot0[f])
                for f in ("tab", "order", "size", "count", "area", "id", "modes", "unit", "range")
                if f in slot0
            }
            s.update(
                key=key,
                index=cand["index"],
                name=name,
                source="Derived",
                group=group,
                values=want_values,
                note=note,
                in_sets=False,
                scalar=True,
            )
            doc["settings"].append(s)
            by_key[key] = s
            changed.append((key, name, "new", None, copy.deepcopy(want_values)))
        else:
            if s.get("source") != "Derived":
                s["source"] = "Derived"
            for f, want in (
                ("name", name),
                ("group", group),
                ("note", note),
                ("values", want_values),
                ("scalar", True),
                ("in_sets", False),
            ):
                if s.get(f) != want:
                    changed.append((key, name, f, copy.deepcopy(s.get(f)), copy.deepcopy(want)))
                    s[f] = copy.deepcopy(want)
            for f in ("modes", "unit", "range"):
                if f in slot0 and s.get(f) != slot0[f]:
                    changed.append((key, name, f, copy.deepcopy(s.get(f)), copy.deepcopy(slot0[f])))
                    s[f] = copy.deepcopy(slot0[f])
            for strip in ("row", "row_at", "row_menus", "row_places", "row_icons", "row_tab", "row_group", "row_mode", "under_option", "help"):
                s.pop(strip, None)

        proved.setdefault(key, set()).update(cand["observed_values"])
        menus[key] |= cand["menus"] or {_staging_menu_label(None)}
        allowed[key] |= cand["allowances"]
        if cand["runs"]:
            for run_name, day in cand["runs"].items():
                came[key][run_name] = max(filter(None, (came[key].get(run_name), day)), default=None)
        elif default_run is not None and not came.get(key):
            came[key][default_run] = default_date

        slot0_est = (
            set(proved.get(slot0["key"], ()))
            | set(derived.get(slot0["key"], ()))
            | set((slot0.get("proved") or {}).get("values") or ())
        )
        for pair in s.get("values") or ():
            if isinstance(pair, list) and len(pair) >= 2 and pair[0] in slot0_est:
                derived[key][pair[0]] = "derived"
        touched.append(key)
    return touched

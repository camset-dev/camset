"""Statistical sampling and linearity verification helpers for faster camera proving."""

from __future__ import annotations

import math
from collections.abc import Iterable


def sample_scale_indices(n: int, home_idx: int) -> list[int]:
    """Return boundary + interior sample indices for a scale of length *n*, ending at *home_idx*.

    Selects 4 points via boundary-value analysis (low endpoint ``0``, asymmetric interior
    quarter point, midpoint ``(n - 1) // 2``, high endpoint ``n - 1``) when ``n > 4``,
    or all indices when ``n <= 4``. Always places *home_idx* last so the menu restores
    where the row started.
    """
    if n <= 0:
        return []
    if not 0 <= home_idx < n:
        raise ValueError(f"home_idx {home_idx} out of range for scale length {n}")
    if n <= 4:
        return [i for i in range(n) if i != home_idx] + [home_idx]
    mid = (n - 1) // 2
    quarter = max(1, min(n - 2, (n - 1) // 4))
    if quarter == mid and mid + 1 < n - 1:
        quarter = mid + 1
    chosen = sorted({0, quarter, mid, n - 1})
    return [i for i in chosen if i != home_idx] + [home_idx]


def verify_scale_linearity(points: list[tuple[float, int]]) -> dict:
    """Verify exact collinearity across ``(shown_number, raw_code)`` samples with zero residual.

    Detects dead zones (zero total span), wrap-around, non-uniform steps, and conflicting
    readings for the same scale label.
    """
    by_x: dict[float, int] = {}
    for x_raw, y in points:
        x = float(x_raw)
        if x in by_x and by_x[x] != y:
            return {
                "linear": False,
                "slope": None,
                "intercept": None,
                "step": None,
                "reason": f"conflicting raw values for {x}: {by_x[x]} vs {y}",
            }
        by_x[x] = y
    pts = sorted(by_x.items())
    if len(pts) < 3:
        return {
            "linear": False,
            "slope": None,
            "intercept": None,
            "step": None,
            "reason": f"need at least 3 distinct points (got {len(pts)})",
        }
    (x0, y0), (x1, y1) = pts[0], pts[-1]
    dx = x1 - x0
    dy = y1 - y0
    if dx == 0:
        return {"linear": False, "slope": None, "intercept": None, "step": None, "reason": "zero label span"}
    if dy == 0:
        return {
            "linear": False,
            "slope": 0.0,
            "intercept": float(y0),
            "step": 0,
            "reason": "dead zone: endpoints hold the same raw value",
        }
    slope = dy / dx
    intercept = y0 - slope * x0
    for x, y in pts[1:-1]:
        pred = y0 + dy * (x - x0) / dx
        if abs(pred - y) > 1e-6:
            return {
                "linear": False,
                "slope": None,
                "intercept": None,
                "step": None,
                "reason": f"non-linear at {x}: expected {pred:.4g}, got {y}",
            }
    step = int(round(slope)) if abs(slope - round(slope)) < 1e-6 else None
    return {
        "linear": True,
        "slope": slope,
        "intercept": intercept,
        "step": step,
        "reason": "exact linear fit across endpoints and interior points",
    }


def hypergeometric_catch_prob(N: int, D: int, k: int) -> float:  # noqa: N803
    """Return exact ``P(X >= 1) = 1 - C(N - D, k) / C(N, k)`` without replacement."""
    if N <= 0 or D <= 0 or k <= 0:
        return 0.0
    if k >= N or N - k < D:
        return 1.0
    return 1.0 - math.comb(N - D, k) / math.comb(N, k)


def stratified_sample_indices(n: int, k: int, *, include: Iterable[int] = ()) -> list[int]:
    """Deterministically select *k* evenly stratified indices in ``0..n-1`` plus *include*."""
    if n <= 0:
        return []
    inc = sorted({i for i in include if 0 <= i < n})
    if k <= 0:
        return inc
    if k >= n:
        return list(range(n))
    base = [round(i * (n - 1) / (k - 1)) for i in range(k)] if k >= 2 else [0]
    chosen = set(base) | set(inc)
    while len(chosen) < k:
        best = max((i for i in range(n) if i not in chosen), key=lambda i: min(abs(i - c) for c in chosen))
        chosen.add(best)
    return sorted(chosen)


def plan_picker_sample(
    options: list[str],
    donor_options: list[str],
    k: int = 8,
    *,
    include_unique: bool = True,
) -> dict:
    """Plan which indices of *options* to probe given an already-proved *donor_options* list.

    Includes all options unique to *options* when *include_unique* is true, plus up to *k*
    stratified shared options for c=0 equivalence verification.
    """
    donor_set = set(donor_options)
    shared = [i for i, opt in enumerate(options) if opt in donor_set]
    unique = [i for i, opt in enumerate(options) if opt not in donor_set]
    picked_shared = [shared[idx] for idx in stratified_sample_indices(len(shared), k)] if shared and k > 0 else []
    indices = sorted(set(picked_shared) | (set(unique) if include_unique else set()))
    n_shared = len(shared)
    k_shared = len(picked_shared)
    if n_shared > 0:
        p1 = hypergeometric_catch_prob(n_shared, max(1, math.ceil(0.01 * n_shared)), k_shared)
        p5 = hypergeometric_catch_prob(n_shared, max(1, math.ceil(0.05 * n_shared)), k_shared)
    else:
        p1 = p5 = 1.0
    return {
        "indices": indices,
        "n_total": len(options),
        "n_shared": n_shared,
        "n_unique": len(unique),
        "k_shared": k_shared,
        "catch_prob_1pct": p1,
        "catch_prob_5pct": p5,
    }


def verify_picker_equivalence(observed: dict[str, int], donor_codes: dict[str, int]) -> dict:
    """Zero-acceptance (c = 0) check comparing observed ``{label: code}`` against *donor_codes*."""
    checked = 0
    mismatches: list[tuple[str, int, int]] = []
    for label, got in observed.items():
        if label not in donor_codes:
            continue
        checked += 1
        expected = donor_codes[label]
        if got != expected:
            mismatches.append((label, expected, got))
    return {"match": checked > 0 and not mismatches, "checked": checked, "mismatches": mismatches}


def anchor_code_map(proofs: list[dict], record_key: str) -> dict[str, int]:
    """Extract ``{option_label: code}`` for *record_key* from completed anchor picker proofs."""
    codes: dict[str, int] = {}
    before_vals: set[int] = set()
    zero_change_labels: list[str] = []
    for rec in proofs:
        if not rec.get("applied", True):
            continue
        label = rec.get("label")
        if not label:
            continue
        matched = False
        for ch in rec.get("changes") or ():
            if ch.get("key") == record_key and isinstance(ch.get("after"), int):
                codes[label] = ch["after"]
                if isinstance(ch.get("before"), int):
                    before_vals.add(ch["before"])
                matched = True
        if not matched and not rec.get("changes"):
            zero_change_labels.append(label)
    if len(before_vals) == 1:
        home_code = next(iter(before_vals))
        for label in zero_change_labels:
            codes.setdefault(label, home_code)
    return codes


def format_sampling_summary(plan: dict) -> str:
    """Format a compact one-line summary of a :func:`plan_picker_sample` plan."""
    n_chosen = len(plan["indices"])
    n_total = plan["n_total"]
    return (
        f"sampled {n_chosen}/{n_total} options "
        f"({plan['k_shared']}/{plan['n_shared']} shared + {plan['n_unique']} unique; "
        f"P(catch>=5%)={plan['catch_prob_5pct']:.1%}, P(catch>=1%)={plan['catch_prob_1pct']:.1%})"
    )

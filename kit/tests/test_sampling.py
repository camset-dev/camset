"""Unit tests for statistical sampling and linearity checks (kit/proving/sampling.py)."""

from __future__ import annotations

import math

import pytest

from proving.sampling import (anchor_code_map, format_sampling_summary,
                              hypergeometric_catch_prob, plan_picker_sample,
                              sample_scale_indices, stratified_sample_indices,
                              verify_picker_equivalence, verify_scale_linearity)


def test_sample_scale_indices_boundaries_interior_and_home_last():
    assert sample_scale_indices(0, 0) == []
    assert sample_scale_indices(1, 0) == [0]
    assert sample_scale_indices(4, 2) == [0, 1, 3, 2]

    # Length 5: 4 chosen points (0, 1, 2, 4), home at end
    s5 = sample_scale_indices(5, 2)
    assert s5 == [0, 1, 4, 2]

    # Length 15 (-7..+7), home in middle (7) and at endpoints (0, 14)
    s15_mid = sample_scale_indices(15, 7)
    assert len(s15_mid) == 4 and s15_mid[-1] == 7
    assert {0, 14, 7}.issubset(s15_mid)
    assert len(set(s15_mid)) == 4

    s15_low = sample_scale_indices(15, 0)
    assert len(s15_low) == 4 and s15_low[-1] == 0 and {0, 14}.issubset(s15_low)

    s75 = sample_scale_indices(75, 37)
    assert len(s75) == 4 and s75[-1] == 37 and {0, 37, 74}.issubset(s75)

    with pytest.raises(ValueError):
        sample_scale_indices(5, 5)


def test_verify_scale_linearity_handles_linear_deadzone_nonlinear_and_conflicts():
    # Signed scale (-7..+7) encoded as signed two's-complement-free offset bytes or signed codes
    res = verify_scale_linearity([(-7.0, 0), (-4.0, 3), (0.0, 7), (7.0, 14)])
    assert res["linear"] is True and res["slope"] == pytest.approx(1.0) and res["step"] == 1

    # Reversed floating slope (e.g., Exposure Std. Adjust)
    rev = verify_scale_linearity([(-6.0 / 6, 12), (-2.0 / 6, 8), (0.0, 6), (6.0 / 6, 0)])
    assert rev["linear"] is True and rev["slope"] == pytest.approx(-6.0) and rev["step"] == -6

    # Fractional step
    frac = verify_scale_linearity([(0.0, 100), (2.0, 101), (4.0, 102), (10.0, 105)])
    assert frac["linear"] is True and frac["slope"] == pytest.approx(0.5) and frac["step"] is None

    # Dead zone: endpoints hold identical raw value
    dz = verify_scale_linearity([(-7.0, 5), (-4.0, 5), (0.0, 5), (7.0, 5)])
    assert dz["linear"] is False and "dead zone" in dz["reason"]

    # Non-linear curve / wrap-around
    nl = verify_scale_linearity([(0.0, 0), (3.0, 3), (7.0, 10), (14.0, 14)])
    assert nl["linear"] is False and "non-linear" in nl["reason"]

    # Conflicting label values
    dup = verify_scale_linearity([(0.0, 1), (0.0, 2), (1.0, 3), (2.0, 4)])
    assert dup["linear"] is False and "conflicting" in dup["reason"]

    # Too few points
    few = verify_scale_linearity([(0.0, 1), (1.0, 2)])
    assert few["linear"] is False and "at least 3" in few["reason"]


def test_hypergeometric_catch_prob_and_edges():
    # Exact analytical check: N=100, D=5, k=8 -> 1 - C(95, 8)/C(100, 8)
    expected = 1.0 - math.comb(95, 8) / math.comb(100, 8)
    assert hypergeometric_catch_prob(100, 5, 8) == pytest.approx(expected)
    assert hypergeometric_catch_prob(100, 0, 8) == 0.0
    assert hypergeometric_catch_prob(0, 5, 8) == 0.0
    assert hypergeometric_catch_prob(10, 5, 0) == 0.0
    assert hypergeometric_catch_prob(10, 5, 10) == 1.0
    assert hypergeometric_catch_prob(10, 6, 5) == 1.0


def test_stratified_sample_indices():
    assert stratified_sample_indices(0, 5) == []
    assert stratified_sample_indices(10, 15) == list(range(10))
    assert stratified_sample_indices(10, 0, include=[3, 7]) == [3, 7]

    pts = stratified_sample_indices(100, 8)
    assert len(pts) == 8 and pts[0] == 0 and pts[-1] == 99

    pts_inc = stratified_sample_indices(100, 8, include=[11, 50])
    assert {0, 11, 50, 99}.issubset(pts_inc) and len(pts_inc) >= 8


def test_plan_picker_sample_and_summary():
    donor = [f"Fn {i}" for i in range(40)]
    target = [f"Fn {i}" for i in range(40)] + ["Unique Alpha", "Unique Beta"]

    plan = plan_picker_sample(target, donor, k=8, include_unique=True)
    assert plan["n_total"] == 42
    assert plan["n_shared"] == 40
    assert plan["n_unique"] == 2
    assert plan["k_shared"] == 8
    assert {40, 41}.issubset(plan["indices"])
    assert len(plan["indices"]) == 10
    assert 0.0 < plan["catch_prob_5pct"] <= 1.0

    plan_no_uniq = plan_picker_sample(target, donor, k=8, include_unique=False)
    assert 40 not in plan_no_uniq["indices"] and len(plan_no_uniq["indices"]) == 8

    summary = format_sampling_summary(plan)
    assert "10/42" in summary and "8/40 shared" in summary and "2 unique" in summary


def test_verify_picker_equivalence_and_anchor_code_map():
    donor = {"Fn 0": 10, "Fn 1": 11, "Fn 2": 12}
    ok = verify_picker_equivalence({"Fn 0": 10, "Fn 2": 12, "Unshared": 99}, donor)
    assert ok == {"match": True, "checked": 2, "mismatches": []}

    bad = verify_picker_equivalence({"Fn 0": 10, "Fn 1": 77}, donor)
    assert bad == {"match": False, "checked": 2, "mismatches": [("Fn 1", 11, 77)]}

    zero_empty = verify_picker_equivalence({}, donor)
    assert zero_empty == {"match": False, "checked": 0, "mismatches": []}
    zero_unshared = verify_picker_equivalence({"Only Unique": 55}, donor)
    assert zero_unshared == {"match": False, "checked": 0, "mismatches": []}

    proofs = [
        {"label": "Fn 1", "applied": True, "changes": [{"key": "global:0x0100", "before": 10, "after": 11}]},
        {"label": "Fn 2", "applied": True, "changes": [{"key": "global:0x0100", "before": 10, "after": 12}]},
        {"label": "Fn 0", "applied": True, "changes": []},
        {"label": "Ignored", "applied": False, "changes": [{"key": "global:0x0100", "before": 10, "after": 99}]},
    ]
    assert anchor_code_map(proofs, "global:0x0100") == {"Fn 1": 11, "Fn 2": 12, "Fn 0": 10}

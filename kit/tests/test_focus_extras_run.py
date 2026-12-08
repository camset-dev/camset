# SPDX-License-Identifier: MIT
"""Offline unit tests for kit/provers/focus_extras_run.py."""
from __future__ import annotations

import subprocess
import sys
from pathlib import Path

import pytest

KIT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(KIT))
sys.path.insert(1, str(KIT / "provers"))

import focus_extras_run  # noqa: E402
from camkit import first_open, safety  # noqa: E402
from writer import notes  # noqa: E402


def test_help_exits_cleanly():
    res = subprocess.run(
        [sys.executable, str(KIT / "provers" / "focus_extras_run.py"), "--help"],
        capture_output=True,
        text=True,
    )
    assert res.returncode == 0
    assert "--last-left" in res.stdout
    assert "--magnifier" in res.stdout
    assert "--enlarge-screen" in res.stdout


def test_expand_focus_areas():
    labels = ["Wide", "Zone", "Spot: XS", "Custom 1", "Tracking: Spot S"]
    axes = {
        "Spot": {"values": ["Spot: XS", "Spot: XL", "Spot: L", "Spot: M", "Spot: S"]},
        "Custom 1": {"values": ["Custom 1", "Custom 2", "Custom 3"]},
        "Tracking": {"values": ["Tracking: Spot S", "Tracking: Wide", "Tracking: Zone"]},
    }
    expanded = focus_extras_run.expand_focus_areas(labels, axes)
    assert expanded == [
        "Wide", "Zone", "Spot: XS", "Spot: XL", "Spot: L", "Spot: M", "Spot: S",
        "Custom 1", "Custom 2", "Custom 3",
        "Tracking: Spot S", "Tracking: Wide", "Tracking: Zone",
    ]


def test_split_enlarge_changes_model_agnostic():
    diff_on = [
        {"key": "global:0x040c", "before": 302, "after": 2547},
        {"key": "global:0x15ad", "before": 0, "after": 2},
    ]
    diff_off = [{"key": "global:0x15ad", "before": 2, "after": 0}]
    own, side = focus_extras_run.split_enlarge_changes(diff_on, diff_off)
    assert own == [{"key": "global:0x15ad", "before": 0, "after": 2}]
    assert side == [{"key": "global:0x040c", "before": 302, "after": 2547}]


def test_classify_focus_areas_groups_anchor_spot_tracking():
    labels = [
        "Wide",
        "Zone",
        "Center Fix",
        "Spot: S",
        "Spot: M",
        "Spot: L",
        "Spot: XL",
        "Tracking: Wide",
        "Tracking: Spot S",
        "Tracking: Spot M",
    ]
    got = focus_extras_run.classify_focus_areas(labels)
    assert got["anchor"] == "Wide"
    assert got["spot"] == ["Spot: S", "Spot: M", "Spot: L", "Spot: XL"]
    assert got["tracking"] == ["Tracking: Wide", "Tracking: Spot S", "Tracking: Spot M"]


def test_classify_focus_areas_fallback_anchor():
    got = focus_extras_run.classify_focus_areas(["Zone", "Spot: M", "Tracking: Zone"])
    assert got["anchor"] == "Zone"
    assert got["spot"] == ["Spot: M"]
    assert got["tracking"] == ["Tracking: Zone"]


def test_magnifier_axis_deltas():
    chs = [
        {"key": "global:0x0f45", "before": 320, "after": 288},
        {"key": "global:0x0f47", "before": 240, "after": 240},
        {"key": "global:0x0f49", "before": 320, "after": 288},
        {"key": "global:0x0f4b", "before": 240, "after": 216},
    ]
    assert focus_extras_run.magnifier_axis_deltas(chs) == {
        "global:0x0f45": -32,
        "global:0x0f49": -32,
        "global:0x0f4b": -24,
    }


def test_magnifier_refuses_without_allow():
    with pytest.raises(SystemExit) as exc:
        focus_extras_run.main(["--magnifier"])
    assert "Focus Magnifier" in str(exc.value)


def test_enlarge_screen_refuses_without_allow():
    with pytest.raises(SystemExit) as exc:
        focus_extras_run.main(["--enlarge-screen"])
    assert "Enlarge Screen" in str(exc.value)


def test_enlarge_magnification_guard():
    seen = first_open.Seen(opened={("enlarge screen", "magnification")})
    ok, _why = focus_extras_run.enlarge_magnification_guard(seen, {}, ["Enlarge Screen"])
    assert ok

    unseen = first_open.Seen()
    ok2, why2 = focus_extras_run.enlarge_magnification_guard(unseen, {}, ["Enlarge Screen"])
    assert not ok2 and "blank-cards" in why2

    ok3, why3 = focus_extras_run.enlarge_magnification_guard(
        unseen,
        {"decisions": [{"date": "2026-12-05", "cards": "blank", "why": "test cards"}]},
        ["Enlarge Screen"],
    )
    assert ok3 and "blank-cards" in why3


def test_pick_magnifier_focus_option():
    assert focus_extras_run.pick_magnifier_focus_option(["Continuous AF", "Manual Focus", "DMF"]) == "Manual Focus"
    assert focus_extras_run.pick_magnifier_focus_option(["Single-shot AF", "Continuous AF"]) == "Single-shot AF"
    assert focus_extras_run.pick_magnifier_focus_option(["Continuous AF"]) is None


def test_emitted_allowances_are_valid_evidence():
    for labels in (
        [focus_extras_run.memreg_run.MEMORY_ROW],
        [focus_extras_run.MAGNIFIER_ROW, focus_extras_run.memreg_run.MEMORY_ROW],
        [focus_extras_run.ENLARGE_ROW],
    ):
        text = safety.allowance(labels, today="2026-12-05")
        assert notes.EVIDENCE.search(text)
        assert "remotely, 2026-12-05" in text


def test_focus_area_keys_resolved_from_definition_or_a1ii_fallback():
    doc = {
        "settings": [
            {"key": "global:0x1234", "row": ["Focus Area"]},
            {"key": "global:0x5678", "name": "Focus Area"},
            {"key": "set:0x9999", "name": "Focus Area"},
        ]
    }
    assert focus_extras_run._focus_area_keys(doc, "ILCE-7M5") == {"global:0x1234", "global:0x5678"}
    assert focus_extras_run._focus_area_keys({"settings": []}, "ILCE-7M5") == set()
    assert focus_extras_run._focus_area_keys({"settings": []}, "ILCE-1M2") == {
        "global:0x0188",
        "global:0x0b8a",
        "global:0x02b1",
    }

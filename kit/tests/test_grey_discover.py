"""Tests for kit/tools/grey_discover.py."""
from __future__ import annotations

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))

import grey_discover  # noqa: E402


def test_build_discovery_plan_separates_automated_and_manual_only_safety():
    harvest_report = {
        "findings": [
            {
                "mode": "Still",
                "path": ["Drive Mode"],
                "already_mapped": False,
                "grey_states": 1,
                "white_states": 2,
                "common_candidate_count": 1,
                "notices": [],
                "candidates": [
                    {
                        "key": "global:0x0010",
                        "name": "Shutter Type",
                        "in_all_pairs": True,
                        "pair_hits": 2,
                        "pair_total": 2,
                        "grey_values": ["2"],
                        "white_values": ["0", "1"],
                    }
                ],
            },
            {
                "mode": "Still",
                "path": ["Audio signals"],
                "already_mapped": False,
                "grey_states": 2,
                "white_states": 1,
                "common_candidate_count": 1,
                "notices": ["This function is currently disabled as follows: Audio Signal Volume Off"],
                "candidates": [
                    {
                        "key": "global:0x0020",
                        "name": "Audio Signal Volume",
                        "in_all_pairs": True,
                        "pair_hits": 2,
                        "pair_total": 2,
                        "grey_values": ["0"],
                        "white_values": ["2"],
                    }
                ],
            },
            {
                "mode": "Still",
                "path": ["USB Cnct Mode (PORT1)"],
                "already_mapped": False,
                "grey_states": 1,
                "white_states": 1,
                "common_candidate_count": 1,
                "notices": [],
                "candidates": [
                    {
                        "key": "global:0x0030",
                        "name": "USB Connection Mode",
                        "in_all_pairs": True,
                        "pair_hits": 1,
                        "pair_total": 1,
                        "grey_values": ["1"],
                        "white_values": ["0"],
                    }
                ],
            },
            {
                "mode": "Still",
                "path": ["Already Mapped"],
                "already_mapped": True,
                "grey_states": 1,
                "white_states": 1,
                "common_candidate_count": 1,
                "notices": [],
                "candidates": [],
            },
        ]
    }
    defn = {
        "settings": [
            {"key": "global:0x0010", "name": "Shutter Type", "row": ["Shutter Type"]},
            {"key": "global:0x0020", "name": "Audio Signal Volume", "row": ["Audio Signal Volume"]},
            {"key": "global:0x0030", "name": "USB Connection Mode", "row": ["USB Connection Mode"]},
        ]
    }
    plan = grey_discover.build_discovery_plan(harvest_report, defn=defn)
    assert plan["total_unmapped"] == 3
    assert [s["path"] for s in plan["automated"]] == [["Drive Mode"]]
    assert sorted(s["path"] for s in plan["manual_only"]) == [["Audio signals"], ["USB Cnct Mode (PORT1)"]]


def test_propose_rules_enforces_playbook_phase3():
    # Clean strict subset -> rule
    rule = grey_discover.propose_rules(
        ["Shutter Speed"],
        "global:0x0001",
        [0, 1, 2],
        [
            {"blocker_value": 0, "drawn": "white"},
            {"blocker_value": 1, "drawn": "white"},
            {"blocker_value": 2, "drawn": "grey"},
        ],
    )
    assert rule["status"] == "rule"
    assert rule["inactive_if"] == {"setting": "global:0x0001", "values": [2]}
    assert rule["white_values"] == [0, 1]

    # Always white -> always_white
    always = grey_discover.propose_rules(
        ["Row"],
        "global:0x0001",
        [0, 1],
        [{"blocker_value": 0, "drawn": "white"}, {"blocker_value": 1, "drawn": "white"}],
    )
    assert always["status"] == "always_white"

    # Missing value -> incomplete
    inc = grey_discover.propose_rules(
        ["Row"],
        "global:0x0001",
        [0, 1, 2],
        [{"blocker_value": 0, "drawn": "grey"}, {"blocker_value": 1, "drawn": "white"}],
    )
    assert inc["status"] == "incomplete"
    assert inc["missing_values"] == [2]

    # Contradiction -> contradiction
    con = grey_discover.propose_rules(
        ["Row"],
        "global:0x0001",
        [0, 1],
        [
            {"blocker_value": 0, "drawn": "grey"},
            {"blocker_value": 0, "drawn": "white"},
            {"blocker_value": 1, "drawn": "white"},
        ],
    )
    assert con["status"] == "contradiction"
    assert con["conflicting_values"] == [0]


def test_cli_plan_and_propose(tmp_path):
    harvest_p = tmp_path / "harvest.json"
    plan_p = tmp_path / "plan.json"
    harvest_p.write_text(
        json.dumps({
            "findings": [
                {
                    "mode": "Still",
                    "path": ["Test Row"],
                    "already_mapped": False,
                    "grey_states": 1,
                    "white_states": 1,
                    "common_candidate_count": 1,
                    "notices": [],
                    "candidates": [{"key": "global:0x0010", "name": "Drive Mode", "in_all_pairs": True, "pair_hits": 1, "pair_total": 1}],
                }
            ]
        }),
        encoding="utf-8",
    )
    rc = grey_discover.main(["--runs-dir", str(tmp_path), "--harvest", str(harvest_p), "--plan", "-o", str(plan_p)])
    assert rc == 0
    assert json.loads(plan_p.read_text(encoding="utf-8"))["total_unmapped"] == 1

    obs_p = tmp_path / "obs.json"
    obs_p.write_text(
        json.dumps({
            "target": ["Test Row"],
            "blocker_key": "global:0x0010",
            "all_blocker_values": [0, 1],
            "observations": [{"blocker_value": 0, "drawn": "grey"}, {"blocker_value": 1, "drawn": "white"}],
        }),
        encoding="utf-8",
    )
    assert grey_discover.main(["--propose", str(obs_p)]) == 0

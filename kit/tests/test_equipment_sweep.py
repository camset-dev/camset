"""Tests for kit/tools/equipment_sweep.py."""
from __future__ import annotations

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))

import equipment_sweep  # noqa: E402


def test_find_gated_rows_groups_equipment_remote_and_reasons():
    cov = {
        "rows": [
            {
                "mode": "Still",
                "tab": "Exposure/Color",
                "group": "Flash",
                "path": ["Flash Mode"],
                "status": "needs equipment",
                "equipment": "external flash",
                "reason": "Connect an external flash.",
            },
            {
                "mode": "Still",
                "tab": "Setup",
                "group": "External Output",
                "path": ["HDMI Output Settings", "4K Output Select"],
                "status": "greyed in state",
                "blocker": {"equipment": "HDMI"},
            },
            {
                "mode": "Still",
                "tab": "Network",
                "group": "PC Remote",
                "path": ["PC Remote Function"],
                "status": "greyed in state",
                "blocker": {"remote": "a remote session open"},
            },
            {
                "mode": "Still",
                "tab": "Shooting",
                "group": "Image Quality",
                "path": ["File Format"],
                "status": "proved",
            },
        ]
    }
    grouped = equipment_sweep.find_gated_rows(cov)
    assert sorted(grouped) == ["HDMI", "external flash", "remote session"]
    assert grouped["HDMI"][0]["path"] == ["HDMI Output Settings", "4K Output Select"]
    assert grouped["remote session"][0]["path"] == ["PC Remote Function"]


def test_classify_unlocked_separates_unlocked_still_gated_and_unchanged():
    before = [
        {"mode": "Still", "path": ["Flash Mode"], "status": "needs equipment"},
        {"mode": "Still", "path": ["Wireless Flash"], "status": "needs equipment"},
        {"mode": "Still", "path": ["HDMI Info. Display"], "status": "needs equipment"},
    ]
    looks = [
        {"mode": "Still", "path": ["Flash Mode"], "result": "looked", "options": ["Fill-flash", "Slow Sync"]},
        {"mode": "Still", "path": ["Wireless Flash"], "result": "greyed", "blocker": {"equipment": "flash"}},
    ]
    got = equipment_sweep.classify_unlocked(before, looks)
    assert [x["path_str"] for x in got["unlocked"]] == ["Flash Mode"]
    assert got["unlocked"][0]["options"] == ["Fill-flash", "Slow Sync"]
    assert [x["path_str"] for x in got["still_gated"]] == ["Wireless Flash"]
    assert [x["path_str"] for x in got["unchanged"]] == ["HDMI Info. Display"]


def test_merge_additive_values_preserves_existing_and_flags_conflicts():
    res = equipment_sweep.merge_additive_values(
        [[0, "Auto"], [2, "4K 60p"]],
        [[2, "4K 60p"], [3, "1080p"], [0, "Manual"]],
    )
    assert res["merged"] == [[0, "Auto"], [2, "4K 60p"], [3, "1080p"]]
    assert res["added"] == [[3, "1080p"]]
    assert res["conflicts"] == [{"value": 0, "existing": "Auto", "observed": "Manual"}]


def test_cli_with_coverage_file_and_probe(tmp_path, capsys):
    cov_path = tmp_path / "cov.json"
    out_path = tmp_path / "sweep.json"
    cov_path.write_text(
        json.dumps({
            "camera": "ILCE-0X0_fw1.00",
            "rows": [
                {
                    "mode": "Still",
                    "tab": "Setup",
                    "group": "External Output",
                    "path": ["HDMI Resolution"],
                    "status": "needs equipment",
                    "equipment": "HDMI",
                }
            ],
        }),
        encoding="utf-8",
    )
    rc = equipment_sweep.main(["--coverage", str(cov_path), "--list", "--probe", "-o", str(out_path)])
    assert rc == 0
    written = json.loads(out_path.read_text(encoding="utf-8"))
    assert written["camera"] == "ILCE-0X0_fw1.00"
    assert written["total_rows"] == 1
    out = capsys.readouterr().out
    assert "HDMI Resolution" in out
    assert "prove_run.py" in out

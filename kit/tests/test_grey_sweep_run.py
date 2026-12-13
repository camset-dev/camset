# SPDX-License-Identifier: MIT
"""Offline unit tests for `kit/provers/grey_sweep_run.py`."""
from __future__ import annotations

import json
import sys
from pathlib import Path

import pytest

_KIT_DIR = Path(__file__).resolve().parents[1]
if str(_KIT_DIR) not in sys.path:
    sys.path.insert(0, str(_KIT_DIR))
if str(_KIT_DIR / "provers") not in sys.path:
    sys.path.insert(1, str(_KIT_DIR / "provers"))

from camkit import definitions, paths  # noqa: E402
from provers import grey_sweep_run as gs  # noqa: E402
from runner import EXIT_UNRESTORED  # noqa: E402


def _write_scan_and_map(run_root: Path, mode: str = "Stills", eyes: str = "hdmi") -> None:
    scan = run_root / ("kit2_page_scan_osd" if eyes == "osd" else "kit2_page_scan")
    scan.mkdir(parents=True, exist_ok=True)
    (scan / "scan_rekeyed.json").write_text("[]\n", encoding="utf-8")
    (scan / "model.json").write_text(
        json.dumps([
            {"key": "p1", "rows": [
                {"label": "Exposure Ctrl Type"},
                {"label": "Auto/Manual Swt. Set."},
                {"label": "HDMI Info. Display"},
                {"label": "Aspect Marker Level"},
                {"label": "Touch Operation"},
                {"label": "Framing Stabilizer"},
                {"label": "SteadyShot Adjust."},
                {"label": "Audio Signal Volume"},
                {"label": "Focal Length"},
                {"label": "Flash Mode"},
                {"label": "ISO AUTO Min. SS"},
                {"label": "Shoot Mode"},
                {"label": "Long Exposure NR"},
            ]},
        ]),
        encoding="utf-8",
    )
    (scan / "scan_mode.json").write_text(
        json.dumps({"mode": mode, "eyes": eyes, "lap": "whole", "lap_written": "2026-12-05 10:00:00",
                    "lap_of": "s1", "model_of": "s1"}),
        encoding="utf-8",
    )


def _write_test_def(data_dir: Path, camera: str) -> dict:
    doc = {
        "definition_format": 2,
        "model": camera.split("_fw")[0],
        "camera": {"live_mode": {"key": "global:0x13bf", "modes": {"0": "Stills", "1": "Movie"}}},
        "settings": [
            {"key": "global:0x02ac", "id": 0x02AC, "name": "Exposure Ctrl Type", "row": ["Exposure Ctrl Type"], "values": [[0, "P/A/S/M Mode"], [1, "Flexible Exp. Mode"]]},
            {"key": "global:0x0334", "id": 0x0334, "name": "Av Auto/Manual Switch", "row": ["Auto/Manual Swt. Set.", "Av Auto/Manual Switch"], "values": [[0, "Auto"], [1, "Manual"]], "inactive_when": {"record": 0x02AC, "values": [0]}},
            {"key": "global:0x0336", "id": 0x0336, "name": "Tv Auto/Manual Switch", "row": ["Auto/Manual Swt. Set.", "Tv Auto/Manual Switch"], "values": [[0, "Auto"], [1, "Manual"]]},
            {"key": "global:0x0498", "id": 0x0498, "name": "HDMI Info. Display", "row": ["HDMI Info. Display"], "values": [[0, "Off"], [1, "On"]]},
            {"key": "global:0x1476", "id": 0x1476, "name": "Aspect Marker Level", "row": ["Aspect Marker Level"], "values": [[0, "Off"], [1, "On"]]},
            {"key": "global:0x046c", "id": 0x046C, "name": "Touch Operation", "row": ["Touch Operation"], "values": [[0, "Off"], [1, "On"]]},
            {"key": "global:0x116a", "id": 0x116A, "name": "Framing Stabilizer", "row": ["Framing Stabilizer"], "values": [[0, "Off"], [1, "On"]]},
            {"key": "global:0x02f7", "id": 0x02F7, "name": "SteadyShot Adjust.", "row": ["SteadyShot Adjust."], "values": [[0, "Auto"], [1, "Manual"]]},
            {"key": "global:0x02f8", "id": 0x02F8, "name": "Audio Signal Volume", "row": ["Audio Signal Volume"], "values": [[0, "0"], [1, "7"]]},
            {"key": "global:0x02f9", "id": 0x02F9, "name": "Focal Length", "row": ["Focal Length"], "values": [[0, "8mm"], [1, "50mm"]]},
            {"key": "global:0x0353", "id": 0x0353, "name": "Flash Mode", "row": ["Flash Mode"], "values": [[0, "Off"], [1, "Fill"]]},
            {"key": "global:0x0339", "id": 0x0339, "name": "ISO AUTO Min. SS", "row": ["ISO AUTO Min. SS"], "values": [[0, "Std"]]},
        ],
    }
    def_path = data_dir / f"{camera}.json"
    def_path.parent.mkdir(parents=True, exist_ok=True)
    def_path.write_text(json.dumps(doc), encoding="utf-8")
    return doc


def test_build_sweep_jobs_merges_harvest_and_known_families_with_safety_and_osd_gating(tmp_path, monkeypatch):
    cam = "TEST-CAM_fw1.00"
    run_root = tmp_path / "runs" / cam
    _write_scan_and_map(run_root, mode="Stills", eyes="hdmi")
    _write_scan_and_map(run_root, mode="Stills", eyes="osd")
    _write_test_def(tmp_path / "defs", cam)
    monkeypatch.setattr(definitions, "DIR", tmp_path / "defs")

    harvest_doc = {
        "runs_root": str(run_root),
        "observations_total": 10,
        "distinct_targets": 5,
        "harvested_targets": 2,
        "findings": [],
        "grey_only_leads": [],
        "cross_mode_leads": [
            {"path": ["Long Exposure NR"], "grey_modes": ["Stills"], "white_modes": ["Movie"], "already_mapped": False, "notices": []},
        ],
        "sweep_plan": [
            {"mode": "Stills", "blocker": ["Exposure Ctrl Type"], "blocker_key": "global:0x02ac", "options": ["P/A/S/M Mode", "Flexible Exp. Mode"], "targets": [["Auto/Manual Swt. Set.", "Av Auto/Manual Switch"], ["Auto/Manual Swt. Set.", "Tv Auto/Manual Switch"]], "requires_osd": False, "sources": ["contrast_notice"], "notices": []},
            {"mode": "Stills", "blocker": ["HDMI Info. Display"], "blocker_key": "global:0x0498", "options": ["Off", "On"], "targets": [["Aspect Marker Level"]], "requires_osd": True, "sources": ["contrast_notice"], "notices": []},
            {"mode": "Stills", "blocker": ["SteadyShot Adjust."], "blocker_key": "global:0x02f7", "options": ["Auto", "Manual"], "targets": [["Focal Length"]], "requires_osd": False, "sources": ["contrast_diff"], "notices": []},
            {"mode": "Stills", "blocker": ["Audio Signal Volume"], "blocker_key": "global:0x02f8", "options": ["0", "7"], "targets": [["Focal Length"]], "requires_osd": False, "sources": ["contrast_diff"], "notices": []},
            {"mode": "Stills", "blocker": ["Shoot Mode"], "blocker_key": "global:0x13bf", "options": ["P", "M"], "targets": [["ISO AUTO Min. SS"]], "requires_osd": False, "sources": ["contrast_notice"], "notices": []},
        ],
        "skipped_unsafe": [],
    }
    (run_root / "grey_harvest.json").write_text(json.dumps(harvest_doc), encoding="utf-8")

    # Under HDMI eyes: OSD blocker (HDMI Info. Display) and unsafe blockers must skip; Av (already mapped) must be dropped while Tv remains
    plan_hdmi = gs.build_sweep_jobs(cam, run_root, in_mode_name="Stills", eyes="hdmi")
    by_b = {tuple(j["blocker"]): j for j in plan_hdmi["scheduled"]}
    skipped_b = {tuple(s["blocker"]): s["reason"] for s in plan_hdmi["skipped"]}

    assert ("Exposure Ctrl Type",) in by_b
    assert by_b[("Exposure Ctrl Type",)]["targets"] == [["Auto/Manual Swt. Set.", "Tv Auto/Manual Switch"]]
    # Touch Operation -> Framing Stabilizer comes from KNOWN_SWEEP_FAMILIES restricted to scan rows
    assert ("Touch Operation",) in by_b
    assert ("SteadyShot Adjust.",) in by_b
    assert ("HDMI Info. Display",) not in by_b and "requires --eyes osd" in skipped_b[("HDMI Info. Display",)]
    assert "never-open" in skipped_b[("Audio Signal Volume",)]
    assert "never swept" in skipped_b[("Shoot Mode",)]
    assert plan_hdmi["cross_mode_rows"] == [["Long Exposure NR"]]

    # Under OSD eyes: HDMI Info. Display is now scheduled; already-completed Touch Operation skips unless force=True
    done_dir = run_root / "kit2_grey_sweep_stills_touch_operation"
    done_dir.mkdir(parents=True)
    (done_dir / "sweep_summary.json").write_text('{"rows": {}}\n', encoding="utf-8")
    plan_osd = gs.build_sweep_jobs(cam, run_root, in_mode_name="Stills", eyes="osd")
    osd_b = {tuple(j["blocker"]): j for j in plan_osd["scheduled"]}
    osd_skip = {tuple(s["blocker"]): s["reason"] for s in plan_osd["skipped"]}
    assert ("HDMI Info. Display",) in osd_b
    assert "already swept" in osd_skip[("Touch Operation",)]

    plan_force = gs.build_sweep_jobs(cam, run_root, in_mode_name="Stills", eyes="osd", force=True, limit=1)
    assert len(plan_force["scheduled"]) == 1


def test_cli_list_stop_file_and_subprocess_aggregation(tmp_path, monkeypatch, capsys):
    cam = "TEST-CAM_fw1.00"
    run_root = tmp_path / "runs" / cam
    _write_scan_and_map(run_root, mode="Stills", eyes="osd")
    _write_test_def(tmp_path / "defs", cam)
    monkeypatch.setattr(definitions, "DIR", tmp_path / "defs")
    monkeypatch.setattr(paths, "run_root", lambda c=None: run_root)

    (run_root / "grey_harvest.json").write_text(
        json.dumps({
            "sweep_plan": [
                {"mode": "Stills", "blocker": ["Touch Operation"], "options": ["Off", "On"], "targets": [["Framing Stabilizer"]], "requires_osd": False, "sources": ["contrast_notice"]},
            ],
            "cross_mode_leads": [
                {"path": ["Long Exposure NR"], "grey_modes": ["Stills"], "white_modes": ["Movie"], "already_mapped": False},
            ],
        }),
        encoding="utf-8",
    )

    # --list never calls subprocess
    called = []
    monkeypatch.setattr(gs.subprocess, "run", lambda *a, **k: called.append(a) or type("P", (), {"returncode": 0})())
    rc_list = gs.main(["--in", "Stills", "--eyes", "osd", "--no-known-families", "--list"])
    assert rc_list == 0 and called == []
    assert "Touch Operation" in capsys.readouterr().out

    # STOP file aborts before running subprocess
    stop_dir = run_root / gs.RUN
    stop_dir.mkdir(parents=True, exist_ok=True)
    (stop_dir / "STOP").write_text("stop\n", encoding="utf-8")
    assert gs.main(["--in", "Stills", "--eyes", "osd", "--no-known-families"]) == 1
    assert called == []
    (stop_dir / "STOP").unlink()

    # Execution runs cross-mode check then sweep, writes aggregated draft_grey_rules.json
    def fake_run(cmd, cwd=None, env=None, check=False):
        called.append((cmd, env))
        if "--sweep" in cmd:
            sub_dir = run_root / cmd[cmd.index("--run") + 1]
            sub_dir.mkdir(parents=True, exist_ok=True)
            (sub_dir / "draft_grey_rules.json").write_text(
                json.dumps({
                    "GREY_RULES": {"global:0x116a": {"inactive_when": {"record": 0x046C, "name": "Touch Operation", "values": [0], "unlock": 1, "unlock_label": "On"}}},
                    "evidence": {"GREY_RULES": {"global:0x116a": {"looks": [{"run": sub_dir.name, "line": 1, "mode": "Stills", "drawn": "grey", "blocker": 0, "kit_set": ["mode", "blocker"]}]}}},
                    "unmatched_targets": {},
                    "problems": {},
                }),
                encoding="utf-8",
            )
        else:
            cm_dir = run_root / cmd[cmd.index("--run") + 1]
            cm_dir.mkdir(parents=True, exist_ok=True)
            (cm_dir / "greyrows.jsonl").write_text(
                json.dumps({"path": ["Long Exposure NR"], "mode": "Stills", "outcome": "help only", "help": {"text": "This function is disabled in this shoot mode."}}) + "\n",
                encoding="utf-8",
            )
        return type("P", (), {"returncode": 0})()

    monkeypatch.setattr(gs.subprocess, "run", fake_run)
    rc_run = gs.main(["--in", "Stills", "--eyes", "osd", "--hdmi", "in", "--no-known-families"])
    assert rc_run == 0 and len(called) == 2
    assert called[0][1]["CAMSET_EYES"] == "osd"
    assert "--sweep" not in called[0][0] and "--row" in called[0][0]
    assert "--sweep" in called[1][0] and "--hdmi" in called[1][0]

    agg = json.loads((stop_dir / "draft_grey_rules.json").read_text(encoding="utf-8"))
    assert "global:0x116a" in agg["GREY_RULES"]
    assert len(agg["cross_mode_shoot_mode_looks"]) == 1

    # EXIT_UNRESTORED must propagate cleanly
    monkeypatch.setattr(gs.subprocess, "run", lambda *a, **k: type("P", (), {"returncode": EXIT_UNRESTORED})())
    assert gs.main(["--in", "Stills", "--eyes", "osd", "--no-known-families"]) == EXIT_UNRESTORED


def test_global_mapped_target_in_other_row_menu_is_excluded_in_sq(tmp_path, monkeypatch):
    cam = "TEST-CAM_fw1.00"
    run_root = tmp_path / "runs" / cam
    scan = run_root / "kit2_page_scan_osd"
    scan.mkdir(parents=True, exist_ok=True)
    (scan / "scan_rekeyed.json").write_text("[]\n", encoding="utf-8")
    (scan / "model.json").write_text(
        json.dumps([
            {"key": "p1", "rows": [
                {"label": "Exposure Ctrl Type"},
                {"label": "Auto/Manual Swt. Set."},
            ]},
        ]),
        encoding="utf-8",
    )
    (scan / "scan_mode.json").write_text(
        json.dumps({"mode": "S&Q", "eyes": "osd", "lap": "whole", "lap_written": "2026-12-05 10:00:00",
                    "lap_of": "s1", "model_of": "s1"}),
        encoding="utf-8",
    )
    pass1 = run_root / "kit2_pass1"
    pass1.mkdir(parents=True, exist_ok=True)
    (pass1 / "map_all.json").write_text(
        json.dumps({
            "rows": [
                {"path": ["Auto/Manual Swt. Set.", "Av Auto/Manual Switch"], "kind": "dialog", "options": [{"label": "Auto"}, {"label": "Manual"}]},
                {"path": ["Auto/Manual Swt. Set.", "Tv Auto/Manual Switch"], "kind": "dialog", "options": [{"label": "Auto"}, {"label": "Manual"}]},
            ]
        }),
        encoding="utf-8",
    )
    doc = {
        "definition_format": 2,
        "model": "TEST-CAM",
        "camera": {"live_mode": {"key": "global:0x13bf", "modes": {"0": "Stills", "1": "Movie", "2": "S&Q"}}},
        "menus": [{"name": "Movie", "mode": "Movie"}],
        "settings": [
            {"key": "global:0x02ac", "id": 0x02AC, "name": "Exposure Ctrl Type", "row": ["Exposure Ctrl Type"],
             "values": [[0, "P/A/S/M Mode"], [1, "Flexible Exp. Mode"]]},
            {"key": "global:0x0334", "id": 0x0334, "name": "Av Auto/Manual Switch",
             "row": ["Auto/Manual Swt. Set.", "Av Auto/Manual Switch"], "row_menus": ["Movie"],
             "values": [[0, "Auto"], [1, "Manual"]], "inactive_when": {"record": 0x02AC, "values": [0]}},
            {"key": "global:0x0336", "id": 0x0336, "name": "Tv Auto/Manual Switch",
             "row": ["Auto/Manual Swt. Set.", "Tv Auto/Manual Switch"], "row_menus": ["Movie"],
             "values": [[0, "Auto"], [1, "Manual"]]},
        ],
    }
    def_dir = tmp_path / "defs"
    def_dir.mkdir(parents=True, exist_ok=True)
    (def_dir / f"{cam}.json").write_text(json.dumps(doc), encoding="utf-8")
    monkeypatch.setattr(definitions, "DIR", def_dir)

    harvest_doc = {
        "cross_mode_leads": [],
        "sweep_plan": [
            {
                "mode": "Any",
                "blocker": ["Exposure Ctrl Type"],
                "blocker_key": "global:0x02ac",
                "options": ["P/A/S/M Mode", "Flexible Exp. Mode"],
                "targets": [
                    ["Auto/Manual Swt. Set.", "Av Auto/Manual Switch"],
                    ["Auto/Manual Swt. Set.", "Tv Auto/Manual Switch"],
                ],
                "requires_osd": False,
                "sources": ["contrast_notice"],
            }
        ],
        "skipped_unsafe": [],
    }
    (run_root / "grey_harvest.json").write_text(json.dumps(harvest_doc), encoding="utf-8")

    plan_sq = gs.build_sweep_jobs(cam, run_root, in_mode_name="S&Q", eyes="osd", use_known_families=False)
    by_b = {tuple(j["blocker"]): j for j in plan_sq["scheduled"]}
    assert ("Exposure Ctrl Type",) in by_b
    assert by_b[("Exposure Ctrl Type",)]["targets"] == [["Auto/Manual Swt. Set.", "Tv Auto/Manual Switch"]]


def test_build_sweep_jobs_allows_steadyshot_adjust_when_explicitly_permitted(tmp_path, monkeypatch):
    cam = "TEST-CAM_fw1.00"
    run_root = tmp_path / "runs" / cam
    _write_scan_and_map(run_root, mode="Stills", eyes="osd")
    _write_test_def(tmp_path / "defs", cam)
    monkeypatch.setattr(definitions, "DIR", tmp_path / "defs")

    (run_root / "grey_harvest.json").write_text(
        json.dumps({
            "cross_mode_leads": [],
            "sweep_plan": [
                {"mode": "Stills", "blocker": ["Audio Signal Volume"], "blocker_key": "global:0x02f8",
                 "options": ["0", "7"], "targets": [["Focal Length"]], "requires_osd": False, "sources": ["contrast"]},
            ],
            "skipped_unsafe": [],
        }),
        encoding="utf-8",
    )

    plan_default = gs.build_sweep_jobs(cam, run_root, in_mode_name="Stills", eyes="osd")
    skipped = {tuple(s["blocker"]): s["reason"] for s in plan_default["skipped"]}
    assert ("SteadyShot Adjust.",) in {tuple(j["blocker"]) for j in plan_default["scheduled"]}
    assert "never-open" in skipped[("Audio Signal Volume",)]

    plan_allowed = gs.build_sweep_jobs(
        cam, run_root, in_mode_name="Stills", eyes="osd", allow=("Audio Signal Volume",)
    )
    by_b = {tuple(j["blocker"]): j for j in plan_allowed["scheduled"]}
    assert ("Audio Signal Volume",) in by_b
    assert by_b[("Audio Signal Volume",)]["targets"] == [["Focal Length"]]


def test_build_sweep_jobs_new_families_option_sweeps_tables_slow_states_and_shoot_modes(tmp_path, monkeypatch):
    cam = "GAP-CAM_fw1.00"
    run_root = tmp_path / "runs" / cam
    scan_dir = run_root / "kit2_page_scan"
    scan_dir.mkdir(parents=True)
    (scan_dir / "scan_rekeyed.json").write_text("[]\n", encoding="utf-8")
    (scan_dir / "model.json").write_text(
        json.dumps([
            {
                "rows": [
                    {"label": "Focus Mode"},
                    {"label": "Priority Set in AF-S"},
                    {"label": "Picture Profile"},
                    {"label": "Image Quality Settings"},
                    {"label": "Color Space"},
                    {"label": "ISO"},
                    {"label": "S&Q Settings"},
                    {"label": "Zoom Range"},
                ]
            }
        ]),
        encoding="utf-8",
    )
    (scan_dir / "scan_mode.json").write_text(json.dumps({"mode": "Stills", "eyes": "osd"}), encoding="utf-8")
    (run_root / "kit2_pass1").mkdir(parents=True)
    (run_root / "kit2_pass1" / "map_all.json").write_text(json.dumps({"rows": []}), encoding="utf-8")
    (run_root / "kit2_tables").mkdir(parents=True)
    (run_root / "kit2_tables" / "tables.json").write_text(
        json.dumps({
            "Image Quality Settings": {
                "path": ["Image Quality Settings"],
                "screen": "table",
                "commit": "ok",
                "cells": [
                    {
                        "pos": [464, 120],
                        "row_label": "o File Format",
                        "col_label": "SLOT 1",
                        "opens": "list",
                        "options": [{"label": "o JPEG"}, {"label": "RAW"}],
                    }
                ],
            }
        }),
        encoding="utf-8",
    )
    (run_root / "grey_harvest.json").write_text(
        json.dumps({"cross_mode_leads": [], "sweep_plan": [], "skipped_unsafe": []}),
        encoding="utf-8",
    )

    def_dir = tmp_path / "defs"
    def_dir.mkdir(parents=True)
    (def_dir / f"{cam}.json").write_text(
        json.dumps({
            "camera": {"live_mode": {"key": "global:0x13bf", "modes": {"0": "Stills", "2": "S&Q"}}},
            "settings": [
                {"key": "global:0x0377", "name": "Focus Mode", "row": ["Focus Mode"],
                 "values": [[0, "Single-shot AF"], [2, "Continuous AF"]]},
                {"key": "global:0x0380", "name": "Priority Set in AF-S", "row": ["Priority Set in AF-S"], "values": [[0, "AF"]]},
                {"key": "global:0x0527[0]", "name": "Gamma", "row": ["Picture Profile", "PP1", "Gamma"],
                 "values": [[0, "Movie"], [11, "HLG"]]},
                {"key": "global:0x05ed[0]", "name": "Knee Mode", "row": ["Picture Profile", "PP1", "Knee", "Mode"],
                 "values": [[0, "Auto"], [1, "Manual"]]},
                {"key": "global:0x062f[0]", "name": "Knee Auto Set", "row": ["Picture Profile", "PP1", "Knee", "Auto Set", "Max Point"], "values": [[0, "100%"]]},
                {"key": "global:0x0737[0]", "name": "Color Mode", "row": ["Picture Profile", "PP1", "Color Mode"], "values": [[0, "Movie"], [10, "BT.2020"]]},
                {"key": "global:0x028a", "name": "Color Space", "row": ["Color Space"], "values": [[0, "sRGB"]]},
                {"key": "global:0x0200", "name": "ISO", "row": ["ISO"], "values": [[0, "AUTO"]]},
                {"key": "global:0x0248", "name": "S&Q Frame Rate", "row": ["S&Q Settings", "Frame Rate Settings", "Frame Rate"],
                 "values": [[0, "60fps"], [15, "1fps"], [1, "30fps"]]},
                {"key": "global:0x02fb", "name": "Zoom Range", "row": ["Zoom Range"], "values": [[0, "Optical"]]},
            ],
        }),
        encoding="utf-8",
    )
    monkeypatch.setattr(definitions, "DIR", def_dir)

    plan_stills = gs.build_sweep_jobs(
        cam, run_root, in_mode_name="Stills", eyes="osd", shoot_modes=["P", "Auto"]
    )
    by_b = {tuple(j["blocker"]): j for j in plan_stills["scheduled"]}
    assert ("Focus Mode",) in by_b
    assert ("Image Quality Settings", "File Format") in by_b
    assert ("Picture Profile", "PP1", "Gamma") in by_b
    assert ("Picture Profile", "PP1", "Knee", "Mode") in by_b
    opt_b = {tuple(j["blocker"]): j for j in plan_stills["option_scheduled"]}
    assert ("Picture Profile", "PP1", "Gamma") in opt_b
    assert [m["to"] for m in plan_stills["shoot_modes"]] == ["P"]  # Auto skipped without allow
    assert ["ISO"] in plan_stills["shoot_mode_rows"]

    sq_scan = run_root / "kit2_page_scan_sq_osd"
    sq_scan.mkdir(parents=True)
    (sq_scan / "scan_rekeyed.json").write_text("[]\n", encoding="utf-8")
    (sq_scan / "model.json").write_text(json.dumps([{"rows": [{"label": "S&Q Settings"}, {"label": "Zoom Range"}]}]), encoding="utf-8")
    (sq_scan / "scan_mode.json").write_text(json.dumps({"mode": "S&Q", "eyes": "osd"}), encoding="utf-8")
    plan_sq = gs.build_sweep_jobs(cam, run_root, in_mode_name="S&Q", eyes="osd")
    sq_by_b = {tuple(j["blocker"]): j for j in plan_sq["scheduled"]}
    assert ("S&Q Settings", "Frame Rate Settings", "Frame Rate") in sq_by_b
    assert "1fps" not in sq_by_b[("S&Q Settings", "Frame Rate Settings", "Frame Rate")]["options"]

    # main refuses --shoot-modes Auto without explicit --allow 'Intelligent Auto'
    with pytest.raises(SystemExit, match="Intelligent Auto"):
        gs.main(["--in", "Stills", "--shoot-modes", "P,Auto", "--list"])

    # cross_mode_rows already logged in <run>_<mode>_cross_mode/greyrows.jsonl are skipped unless --force
    harvest_file = run_root / "grey_harvest.json"
    harvest_file.write_text(
        json.dumps({"sweep_plan": [], "cross_mode_leads": [{"path": ["ISO"], "grey_modes": ["Stills"], "already_mapped": False}]}),
        encoding="utf-8",
    )
    p1 = gs.build_sweep_jobs(cam, run_root, in_mode_name="Stills", eyes="osd", run_name="kit2_gs_cm")
    assert p1["cross_mode_rows"] == [["ISO"]]
    cm_dir = run_root / "kit2_gs_cm_stills_cross_mode"
    cm_dir.mkdir(parents=True)
    (cm_dir / "greyrows.jsonl").write_text(json.dumps({"path": ["ISO"], "outcome": "not drawn grey"}) + "\n", encoding="utf-8")
    p2 = gs.build_sweep_jobs(cam, run_root, in_mode_name="Stills", eyes="osd", run_name="kit2_gs_cm")
    assert p2["cross_mode_rows"] == []
    p3 = gs.build_sweep_jobs(cam, run_root, in_mode_name="Stills", eyes="osd", run_name="kit2_gs_cm", force=True)
    assert p3["cross_mode_rows"] == [["ISO"]]


def test_grey_sweep_exit_5_skips_mode_switch_restore_and_respects_stop(tmp_path, monkeypatch):
    from exit_status import EXIT_RESTORE_BY_HAND

    cam = "TEST-CAM_fw1.00"
    run_root = tmp_path / "runs" / cam
    run_root.mkdir(parents=True)
    monkeypatch.setenv("CAMSET_RUNS", str(tmp_path / "runs"))
    monkeypatch.setenv("CAMSET_CAMERA", cam)
    plan = {
        "camera": cam,
        "mode": "Stills",
        "scan": "kit2_page_scan_osd",
        "eyes": "osd",
        "hdmi": "",
        "cross_mode_rows": [],
        "scheduled": [],
        "option_scheduled": [],
        "shoot_modes": [{"to": "P", "label": "Program Auto", "sub_run": "kit2_gs_p"}],
        "shoot_mode_rows": [["ISO"]],
        "skipped": [],
    }
    monkeypatch.setattr(gs, "build_sweep_jobs", lambda *a, **kw: plan)
    calls = []

    def fake_sub(cmd, **kw):
        calls.append(cmd)
        if any("greyrow_run.py" in str(arg) for arg in cmd):
            return type("P", (), {"returncode": EXIT_RESTORE_BY_HAND})()
        return type("P", (), {"returncode": 0})()

    monkeypatch.setattr(gs.subprocess, "run", fake_sub)
    rc = gs.main(["--in", "Stills", "--eyes", "osd"])
    assert rc == EXIT_RESTORE_BY_HAND
    assert not any("--restore" in c for c in calls)

    monkeypatch.setattr(gs.Run, "stop_requested", lambda self: True)
    rc2 = gs.main(["--in", "Stills", "--eyes", "osd"])
    assert rc2 == 1


def test_aggregate_draft_rules_merges_entries_and_deduplicates_looks(tmp_path):
    run_root = tmp_path / "runs"
    (run_root / "kit2_gs_a").mkdir(parents=True)
    (run_root / "kit2_gs_b").mkdir(parents=True)

    rule_a = {"all": [{"record": 0x0248, "name": "S&Q Frame Rate", "values": [2], "unlock": 4, "unlock_label": "60fps"}]}
    rule_b = {"all": [{"record": 0x049c, "name": "HDMI Info", "values": [0], "unlock": 1, "unlock_label": "Off"}]}
    look_1 = {"run": "r1", "line": 1, "mode": "S&Q", "drawn": "grey", "kit_set": ["blocker"], "blocker": 2}
    look_2 = {"run": "r2", "line": 3, "mode": "Movie", "drawn": "white", "kit_set": ["mode"]}

    (run_root / "kit2_gs_a" / "draft_grey_rules.json").write_text(json.dumps({
        "GREY_RULES": {
            "global:0x02ff": {"name": "Zoom Range", "grey_in": ["S&Q"], "inactive_rules": [rule_a]},
        },
        "evidence": {"GREY_RULES": {"global:0x02ff": {"looks": [look_1]}}},
    }), encoding="utf-8")
    (run_root / "kit2_gs_b" / "draft_grey_rules.json").write_text(json.dumps({
        "GREY_RULES": {
            "global:0x02ff": {"name": "Zoom Range", "grey_in": ["S&Q", "Time-lapse"], "inactive_rules": [rule_a, rule_b]},
        },
        "evidence": {"GREY_RULES": {"global:0x02ff": {"looks": [look_1, look_2]}}},
    }), encoding="utf-8")

    agg = gs.aggregate_draft_rules(run_root, "kit2_gs", "Stills")
    fix = agg["GREY_RULES"]["global:0x02ff"]
    assert fix["grey_in"] == ["S&Q", "Time-lapse"]
    assert fix["inactive_rules"] == [rule_a, rule_b]
    assert agg["evidence"]["GREY_RULES"]["global:0x02ff"]["looks"] == [look_1, look_2]

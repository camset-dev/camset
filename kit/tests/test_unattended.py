"""Offline unit tests for `kit/tools/unattended.py` (CI-safe, no real camera)."""
from __future__ import annotations

import json
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import ROOT, camset, definitions  # noqa: E402
from tools import chain, unattended  # noqa: E402


def _write_ready_scan(run_root: Path, name: str = "kit2_page_scan", mode: str = "Stills", eyes: str = "osd") -> Path:
    scan_dir = run_root / name
    scan_dir.mkdir(parents=True, exist_ok=True)
    (scan_dir / "scan_rekeyed.json").write_text("[]\n", encoding="utf-8")
    (scan_dir / "model.json").write_text("[]\n", encoding="utf-8")
    (scan_dir / "scan_mode.json").write_text(
        json.dumps(
            {
                "mode": mode,
                "eyes": eyes,
                "lap": "whole",
                "lap_written": "2026-12-05 10:00:00",
                "lap_of": "scan-1",
                "model_of": "scan-1",
            },
            indent=1,
        )
        + "\n",
        encoding="utf-8",
    )
    return scan_dir


def test_stage_selection_order_filter_skip_from_and_invalid():
    assert unattended.select_stages() == list(unattended.STAGES)
    assert unattended.select_stages(stages=["report", "disp", "crawl"]) == ["crawl", "disp", "report"]
    assert unattended.select_stages(start_from="filter", skip=["shootmode", "report"]) == [
        "filter",
        "focus_last_left",
        "focus_magnifier",
        "enlarge_screen",
        "afreg",
        "framepos",
        "boxsize",
        "memreg",
        "memreg_shutter",
        "memreg_aperture",
        "memreg_box_defaults",
        "memreg_finder_rate",
        "memreg_wb_custom",
        "memreg_afreg",
        "customshoot",
        "mymenu",
        "pp_reset",
        "unlock_prove",
        "grey_harvest",
        "grey_sweep",
        "grey_sweep_modes",
    ]
    with pytest.raises(ValueError, match="--stages: unknown stage"):
        unattended.select_stages(stages=["bogus"])
    with pytest.raises(ValueError, match="--skip: unknown stage"):
        unattended.select_stages(skip=["bogus"])
    with pytest.raises(ValueError, match="--from: unknown stage"):
        unattended.select_stages(start_from="bogus")


def test_page_scan_auto_skipped_when_ready_and_forced_with_rescan(tmp_path):
    run_root = tmp_path / "runs" / "TEST-CAM_fw9.99"
    _write_ready_scan(run_root, name="kit2_page_scan", mode="Stills", eyes="osd")

    plan_default = unattended.build_plan("TEST-CAM_fw9.99", run_root, in_mode="Stills")
    assert "page_scan" not in [s["stage"] for s in plan_default["selected"]]
    skipped = {s["stage"]: s["reason"] for s in plan_default["skipped"]}
    assert "ready Stills page scan already exists" in skipped["page_scan"]
    assert plan_default["scan"] == "kit2_page_scan"

    plan_rescan = unattended.build_plan("TEST-CAM_fw9.99", run_root, in_mode="Stills", rescan=True)
    assert [s["stage"] for s in plan_rescan["selected"]][:3] == ["preflight", "calibrate", "page_scan"]
    assert plan_rescan["selected"][1]["steps"][0]["run"] == [
        "kit/tools/settle_probe.py",
        "calibrate",
        "--write",
    ]
    assert plan_rescan["selected"][2]["steps"][0]["run"] == [
        "kit/page_scan.py",
        "--mode",
        "Stills",
        "--run",
        "kit2_page_scan",
    ]
    assert plan_rescan["selected"][2]["steps"][1]["run"] == ["kit/page_model.py", "--vlm", "kit2_page_scan"]


def test_allow_is_never_auto_granted(tmp_path, monkeypatch):
    camera = "ILCE-1M2_fw4.00"
    run_root = tmp_path / "runs" / camera
    _write_ready_scan(run_root)
    (run_root / "kit2_memtwins").mkdir(parents=True)
    (run_root / "kit2_memtwins" / "set_twins.json").write_text("{}\n", encoding="utf-8")

    sample = ROOT / "editor" / "definitions" / "ILCE-1M2_fw4.00.DAT"
    cs = camset.read(sample)
    filled_dat = run_root / "kit2_start" / "dat" / "00001_before.DAT"
    filled_dat.parent.mkdir(parents=True)
    filled_dat.write_bytes(camset.with_values(cs, {(1, 0x023C): b"\x04"}))

    monkeypatch.setattr(definitions, "DIR", ROOT / "editor" / "definitions")
    plan = unattended.build_plan(camera, run_root, allow=None, dat_file=filled_dat)
    assert plan["filled_slot"] == "1"
    scheduled = {s["stage"] for s in plan["selected"]}
    skipped = {s["stage"]: s["reason"] for s in plan["skipped"]}
    gated = {
        "focus_magnifier",
        "enlarge_screen",
        "afreg",
        "framepos",
        "boxsize",
        "memreg",
        "memreg_shutter",
        "memreg_box_defaults",
        "memreg_finder_rate",
        "memreg_wb_custom",
        "memreg_afreg",
        "customshoot",
        "mymenu",
        "pp_reset",
    }
    assert not (scheduled & (gated | {"memreg_aperture"}))
    for st in sorted(gated):
        assert "requires explicit --allow" in skipped[st]
    assert "requires explicit --include-aperture" in skipped["memreg_aperture"]


def test_filled_slot_detection_gates_memreg_and_never_schedules_empty_slot(tmp_path, monkeypatch):
    camera = "ILCE-1M2_fw4.00"
    run_root = tmp_path / "runs" / camera
    _write_ready_scan(run_root)
    (run_root / "kit2_pass1").mkdir(parents=True)
    (run_root / "kit2_pass1" / "map_all.json").write_text('{"rows": []}\n', encoding="utf-8")
    ev_dir = tmp_path / "private_ev"
    (ev_dir / camera).mkdir(parents=True)
    (ev_dir / camera / f"menu_tree_{camera}.json").write_text("{}\n", encoding="utf-8")
    monkeypatch.setattr(definitions, "EVIDENCE_DIR", ev_dir)

    sample = ROOT / "editor" / "definitions" / "ILCE-1M2_fw4.00.DAT"
    cs = camset.read(sample)
    dat_dir = run_root / "kit2_start" / "dat"
    dat_dir.mkdir(parents=True)
    empty_dat = dat_dir / "00001_empty.DAT"
    empty_dat.write_bytes(sample.read_bytes())

    plan_empty = unattended.build_plan(
        camera,
        run_root,
        allow=[unattended.MEMORY_ROW],
        dat_file=empty_dat,
    )
    assert plan_empty["filled_slot"] is None
    skipped_empty = {s["stage"]: s["reason"] for s in plan_empty["skipped"]}
    for st in ("framepos", "memreg", "memreg_shutter", "memreg_box_defaults", "memreg_finder_rate", "memreg_wb_custom"):
        assert "never fills empty slots" in skipped_empty[st]

    filled_dat = dat_dir / "00002_filled.DAT"
    filled_dat.write_bytes(camset.with_values(cs, {(1, 0x023C): b"\x04"}))
    plan_filled = unattended.build_plan(
        camera,
        run_root,
        allow=[unattended.MEMORY_ROW],
        dat_file=filled_dat,
    )
    assert plan_filled["filled_slot"] == "1"
    by_stage = {s["stage"]: s["steps"] for s in plan_filled["selected"]}
    assert by_stage["memreg"][0]["run"] == [
        "kit/tools/set_twins.py",
        "--evidenced",
        "",
        "--scan",
        "kit2_page_scan",
    ]
    assert "--slot" in by_stage["memreg"][1]["run"] and "1" in by_stage["memreg"][1]["run"]
    assert "--shutter" in by_stage["memreg_shutter"][0]["run"]
    assert "--slot" in by_stage["memreg_shutter"][0]["run"] and "1" in by_stage["memreg_shutter"][0]["run"]
    assert [s["run"][1] for s in by_stage["framepos"]] == ["--scan", "--edges"]
    assert "--box-defaults" in by_stage["memreg_box_defaults"][0]["run"]
    assert "--finder-rate" in by_stage["memreg_finder_rate"][0]["run"]
    assert "--wb-custom" in by_stage["memreg_wb_custom"][0]["run"]
    for st in ("memreg_box_defaults", "memreg_finder_rate", "memreg_wb_custom"):
        cmd = by_stage[st][0]["run"]
        assert cmd[cmd.index("--slot") + 1] == "1"


def test_custom_sub_and_shootmode_gating(tmp_path):
    run_root = tmp_path / "runs" / "TEST-CAM_fw9.99"
    _write_ready_scan(run_root)

    plan_plain = unattended.build_plan("TEST-CAM_fw9.99", run_root, stages=["disp", "shootmode"])
    by_stage_plain = {s["stage"]: s["steps"] for s in plan_plain["selected"]}
    assert "--custom-sub" not in by_stage_plain["disp"][0]["run"]
    assert "shootmode" in {s["stage"] for s in plan_plain["skipped"]}

    plan_enabled = unattended.build_plan(
        "TEST-CAM_fw9.99",
        run_root,
        stages=["disp", "shootmode"],
        custom_sub=True,
        shootmode_start="runs/TEST-CAM_fw9.99/kit2_pass2/dat/start_dial.DAT",
    )
    by_stage = {s["stage"]: s["steps"] for s in plan_enabled["selected"]}
    assert "--custom-sub" in by_stage["disp"][0]["run"]
    assert by_stage["shootmode"][0]["run"] == [
        "kit/provers/shootmode_run.py",
        "--start",
        "kit2_pass2/dat/start_dial.DAT",
        "--scan",
        "kit2_page_scan",
    ]


def test_generated_toml_passes_chain_load_and_marks_refused(tmp_path, monkeypatch):
    run_root = tmp_path / "runs" / "TEST-CAM_fw9.99"
    _write_ready_scan(run_root)
    plan = unattended.build_plan(
        "TEST-CAM_fw9.99",
        run_root,
        stages=["disp", "filter", "customshoot"],
        allow=[unattended.CUSTOMSHOOT_ROW],
        custom_sub=True,
        end_file="runs/TEST-CAM_fw9.99/kit2_start/dat/00001_before.DAT",
        step_limit=900,
        logs=True,
        continue_on_error=True,
    )
    toml_text = unattended.render_chain_toml(plan)
    validated = unattended.validate_chain_toml(toml_text)
    assert validated["end"] == "kit2_start/dat/00001_before.DAT"

    toml_path = tmp_path / "chain.toml"
    toml_path.write_text(toml_text, encoding="utf-8")
    loaded = chain.load(toml_path)
    assert chain.marks_refused(loaded.get("step", [])) == ""
    monkeypatch.setattr(chain, "RUN_ROOT", run_root)
    assert chain.at(loaded["end"]) == run_root / "kit2_start" / "dat" / "00001_before.DAT"
    for step in loaded["step"]:
        for field in ("log", "stop", "upload"):
            if field in step:
                assert not str(step[field]).startswith("runs/")
                assert chain.at(step[field]) == run_root / step[field]


def test_cli_plan_json_write_chain_dry_and_status_file(tmp_path, capsys):
    cam = "TEST-CAM_fw9.99"
    run_root = Path(unattended.paths.run_root(cam))
    _write_ready_scan(run_root)

    status_plan = tmp_path / "status_plan.json"
    rc = unattended.main(["--camera", cam, "--plan", "--json", "--status-file", str(status_plan)])
    assert rc == 0
    out_json = json.loads(capsys.readouterr().out)
    assert out_json["camera"] == cam
    assert [s["stage"] for s in out_json["selected"]] == [
        "preflight",
        "calibrate",
        "crawl",
        "axis_walk",
        "table_walk",
        "pass2",
        "prove_tables",
        "disp",
        "filter",
        "focus_last_left",
        "grey_harvest",
        "report",
    ]
    assert json.loads(status_plan.read_text(encoding="utf-8"))["mode"] == "plan"

    # Without `crawl` and with no `kit2_pass1/map_all.json`, `pass2` and `axis_walk` skip cleanly (`grey_sweep`
    # always requires a camera definition; `grey_harvest` still runs offline because proving stages are scheduled).
    plan_no_crawl = unattended.build_plan(cam, run_root, skip=["crawl"])
    assert [s["stage"] for s in plan_no_crawl["selected"]] == [
        "preflight",
        "calibrate",
        "disp",
        "filter",
        "focus_last_left",
        "grey_harvest",
        "report",
    ]
    no_crawl_skipped = {x["stage"]: x["reason"] for x in plan_no_crawl["skipped"]}
    assert "no kit2_pass1/map_all.json" in no_crawl_skipped["pass2"]
    assert "no kit2_pass1/map_all.json" in no_crawl_skipped["axis_walk"]
    assert "requires camera definition" in no_crawl_skipped["grey_sweep"]

    chain_out = tmp_path / "out" / "unattended.toml"
    status_write = tmp_path / "status_write.json"
    rc = unattended.main(
        [
            "--camera",
            cam,
            "--allow",
            unattended.CUSTOMSHOOT_ROW,
            "--write-chain",
            str(chain_out),
            "--status-file",
            str(status_write),
        ]
    )
    assert rc == 0 and chain_out.is_file()
    capsys.readouterr()
    st_write = json.loads(status_write.read_text(encoding="utf-8"))
    assert st_write["mode"] == "write_chain" and st_write["chain_path"] == str(chain_out)

    status_dry = tmp_path / "status_dry.json"
    rc = unattended.main(["--camera", cam, "--dry", "--write-chain", str(chain_out), "--status-file", str(status_dry)])
    assert rc == 0
    st_dry = json.loads(status_dry.read_text(encoding="utf-8"))
    assert st_dry["mode"] == "dry" and st_dry["returncode"] == 0


def test_execute_delegates_to_chain_and_writes_status_file(tmp_path, monkeypatch):
    cam = "TEST-CAM_fw9.99"
    run_root = Path(unattended.paths.run_root(cam))
    _write_ready_scan(run_root)

    calls = []

    def fake_run(argv, **kwargs):
        calls.append((argv, kwargs))
        return type("Proc", (), {"returncode": 7})()

    monkeypatch.setattr(unattended.subprocess, "run", fake_run)
    status_exec = tmp_path / "status_exec.json"
    rc = unattended.main(
        [
            "--camera",
            cam,
            "--stages",
            "disp",
            "--custom-sub",
            "--status-file",
            str(status_exec),
        ]
    )
    assert rc == 7
    assert len(calls) == 1
    argv, kwargs = calls[0]
    assert argv[1:3] == ["-u", str(ROOT / "kit" / "tools" / "chain.py")]
    assert Path(argv[3]).is_file()
    assert kwargs["env"][unattended.paths.ENV] == cam
    st = json.loads(status_exec.read_text(encoding="utf-8"))
    assert st["mode"] == "execute" and st["returncode"] == 7 and st["planned_stages"] == ["disp"]


def test_mode_slots_loaded_from_camera_json_for_custom_section_layout(tmp_path):
    cam = "ILCE-1M2_fw4.00"
    run_root = tmp_path / "runs" / cam
    run_root.mkdir(parents=True)
    cam_json = tmp_path / f"camera_{cam}.json"
    cam_json.write_text(
        json.dumps(
            {
                "model": "ILCE-1M2",
                "memory_sets": {"modes": {"Stills": [1, 2], "Movie": [3, 4]}},
                "not_by_file": {
                    "filled_mark": {"record": "0x023c", "values": [3, 4]},
                    "memory_sections": [1, 2, 3, 4],
                },
            },
            indent=1,
        )
        + "\n",
        encoding="utf-8",
    )

    slots = unattended.mode_slots_for(model="ILCE-1M2", camera_files=[cam_json])
    assert slots["Movie"] == ((3, "Movie 1"), (4, "Movie 2"))

    sample = ROOT / "editor" / "definitions" / "ILCE-1M2_fw4.00.DAT"
    cs = camset.read(sample)
    dat_path = run_root / "kit2_start" / "dat" / "00001_custom.DAT"
    dat_path.parent.mkdir(parents=True)
    dat_path.write_bytes(camset.with_values(cs, {(3, 0x023C): b"\x04"}))

    slot, src = unattended.detect_filled_slot(run_root, "Movie", dat_file=dat_path, camera_files=[cam_json])
    assert slot == "Movie 1" and src == dat_path

    assert unattended.mode_slots_for(camera="UNKNOWN_fw1.00") == dict(unattended.DEFAULT_MODE_SLOTS)


def test_focus_extras_and_slot_forwarding(tmp_path):
    cam = "ILCE-1M2_fw4.00"
    run_root = tmp_path / "runs" / cam
    _write_ready_scan(run_root)

    plan_no_slot = unattended.build_plan(
        cam,
        run_root,
        stages=["focus_last_left", "focus_magnifier", "enlarge_screen"],
        allow=[unattended.FOCUS_MAGNIFIER_ROW, unattended.ENLARGE_SCREEN_ROW],
    )
    by_stage = {s["stage"]: s["steps"] for s in plan_no_slot["selected"]}
    assert "--slot" not in by_stage["focus_last_left"][0]["run"]
    assert "--slot" not in by_stage["focus_magnifier"][0]["run"]
    assert by_stage["focus_magnifier"][0]["run"].count("--allow") == 1
    assert unattended.FOCUS_MAGNIFIER_ROW in by_stage["focus_magnifier"][0]["run"]
    assert by_stage["enlarge_screen"][0]["run"].count("--allow") == 1
    assert unattended.ENLARGE_SCREEN_ROW in by_stage["enlarge_screen"][0]["run"]

    sample = ROOT / "editor" / "definitions" / "ILCE-1M2_fw4.00.DAT"
    cs = camset.read(sample)
    filled_dat = run_root / "kit2_start" / "dat" / "00001_before.DAT"
    filled_dat.parent.mkdir(parents=True)
    filled_dat.write_bytes(camset.with_values(cs, {(1, 0x023C): b"\x04"}))

    plan_with_slot = unattended.build_plan(
        cam,
        run_root,
        stages=["focus_last_left", "focus_magnifier"],
        allow=[unattended.FOCUS_MAGNIFIER_ROW],
        dat_file=filled_dat,
    )
    by_slot = {s["stage"]: s["steps"] for s in plan_with_slot["selected"]}
    for st in ("focus_last_left", "focus_magnifier"):
        cmd = by_slot[st][0]["run"]
        assert cmd[cmd.index("--slot") + 1] == "1"


def test_afreg_discover_vs_missing_and_mymenu_pp_reset_gating(tmp_path):
    new_cam = "NEW-CAM_fw1.00"
    new_root = tmp_path / "runs" / new_cam
    _write_ready_scan(new_root)

    plan_new = unattended.build_plan(
        new_cam,
        new_root,
        stages=["afreg", "mymenu", "pp_reset"],
        allow=[unattended.AFREG_ALLOW, unattended.MYMENU_ALLOW, unattended.PP_RESET_ALLOW],
        limit=5,
    )
    new_sel = {s["stage"]: s["steps"] for s in plan_new["selected"]}
    new_skip = {s["stage"]: s["reason"] for s in plan_new["skipped"]}
    assert "--discover" in new_sel["afreg"][0]["run"]
    assert "--areas" not in new_sel["afreg"][0]["run"]
    assert new_sel["afreg"][0]["run"].count("--allow") == 1
    assert unattended.AFREG_ALLOW in new_sel["afreg"][0]["run"]
    assert "requires camera definition" in new_skip["mymenu"]
    assert new_sel["pp_reset"][0]["run"] == [
        "kit/provers/pp_reset_run.py",
        "--in",
        "Stills",
        "--scan",
        "kit2_page_scan",
        "--allow",
        "Picture Profile Reset",
        "--run",
        "kit2_pp_reset_stills",
    ]

    known_cam = "ILCE-1M2_fw4.00"
    known_root = tmp_path / "runs" / known_cam
    _write_ready_scan(known_root)
    plan_known = unattended.build_plan(
        known_cam,
        known_root,
        stages=["afreg", "mymenu", "pp_reset"],
        allow=[unattended.AFREG_ALLOW, unattended.MYMENU_ALLOW, unattended.PP_RESET_ALLOW],
        limit=5,
    )
    known_sel = {s["stage"]: s["steps"] for s in plan_known["selected"]}
    assert "--areas" in known_sel["afreg"][0]["run"] and "missing" in known_sel["afreg"][0]["run"]
    assert known_sel["mymenu"][0]["run"].count("--allow") == 1
    assert unattended.MYMENU_ALLOW in known_sel["mymenu"][0]["run"]
    assert "--limit" in known_sel["mymenu"][0]["run"] and "5" in known_sel["mymenu"][0]["run"]

    _write_ready_scan(known_root, name="kit2_page_scan_sq", mode="S&Q", eyes="osd")
    plan_sq = unattended.build_plan(
        known_cam,
        known_root,
        in_mode="S&Q",
        stages=["pp_reset"],
        allow=[unattended.PP_RESET_ALLOW],
    )
    sq_skip = {s["stage"]: s["reason"] for s in plan_sq["skipped"]}
    assert "Stills or Movie mode only" in sq_skip["pp_reset"]


def test_boxsize_requires_three_allows_and_memreg_afreg_requires_two_allows(tmp_path, monkeypatch):
    cam = "ILCE-1M2_fw4.00"
    run_root = tmp_path / "runs" / cam
    _write_ready_scan(run_root)
    (run_root / "kit2_pass1").mkdir(parents=True)
    (run_root / "kit2_pass1" / "map_all.json").write_text('{"rows": []}\n', encoding="utf-8")

    sample = ROOT / "editor" / "definitions" / "ILCE-1M2_fw4.00.DAT"
    cs = camset.read(sample)
    filled_dat = run_root / "kit2_start" / "dat" / "00001_before.DAT"
    filled_dat.parent.mkdir(parents=True)
    filled_dat.write_bytes(camset.with_values(cs, {(1, 0x023C): b"\x04"}))

    all_box_allows = [
        unattended.MEMORY_ROW,
        unattended.FOCUS_AREA_SET_ALLOW,
        unattended.CUSTOM_BOX_RESET_ALLOW,
        unattended.AFREG_ALLOW,
    ]
    plan_partial = unattended.build_plan(
        cam,
        run_root,
        stages=["boxsize", "memreg_afreg"],
        allow=[unattended.MEMORY_ROW, unattended.FOCUS_AREA_SET_ALLOW],
        dat_file=filled_dat,
    )
    skip_partial = {s["stage"]: s["reason"] for s in plan_partial["skipped"]}
    assert unattended.CUSTOM_BOX_RESET_ALLOW in skip_partial["boxsize"]
    assert unattended.AFREG_ALLOW in skip_partial["memreg_afreg"]

    plan_full = unattended.build_plan(
        cam,
        run_root,
        stages=["boxsize", "memreg_afreg"],
        allow=all_box_allows,
        dat_file=filled_dat,
    )
    sel_full = {s["stage"]: s["steps"] for s in plan_full["selected"]}
    assert len(sel_full["boxsize"]) == 2
    assert "--probe" in sel_full["boxsize"][0]["run"]
    assert "--tracking" in sel_full["boxsize"][1]["run"]
    assert "--afreg-memory" in sel_full["memreg_afreg"][0]["run"]
    assert sel_full["memreg_afreg"][0]["run"].count("--allow") == 2

    # Slot 2 filled while slot 1 is empty must skip slot-1-hardcoded `framepos` and `boxsize`.
    slot2_dat = run_root / "kit2_start" / "dat" / "00002_slot2.DAT"
    slot2_dat.write_bytes(camset.with_values(cs, {(2, 0x023C): b"\x04"}))
    plan_slot2 = unattended.build_plan(
        cam,
        run_root,
        stages=["framepos", "boxsize"],
        allow=all_box_allows,
        dat_file=slot2_dat,
    )
    assert plan_slot2["filled_slot"] == "2"
    skip_slot2 = {s["stage"]: s["reason"] for s in plan_slot2["skipped"]}
    assert "slot 1" in skip_slot2["framepos"] and "never fills empty slots" in skip_slot2["framepos"]
    assert "slot 1" in skip_slot2["boxsize"] and "never fills empty slots" in skip_slot2["boxsize"]

    # Missing FRAME_TRAVEL['Custom'] in hand tables must skip `boxsize`.
    from writer import hand_tables

    monkeypatch.setattr(hand_tables, "load", lambda *_a, **_kw: hand_tables.empty())
    plan_no_table = unattended.build_plan(
        cam,
        run_root,
        stages=["boxsize"],
        allow=all_box_allows,
        dat_file=filled_dat,
    )
    skip_no_table = {s["stage"]: s["reason"] for s in plan_no_table["skipped"]}
    assert "FRAME_TRAVEL 'Custom'" in skip_no_table["boxsize"]


def test_full_allow_toml_validates_and_marks_refused(tmp_path):
    cam = "ILCE-1M2_fw4.00"
    run_root = tmp_path / "runs" / cam
    _write_ready_scan(run_root)
    (run_root / "kit2_pass1").mkdir(parents=True)
    (run_root / "kit2_pass1" / "map_all.json").write_text('{"rows": []}\n', encoding="utf-8")
    (run_root / "kit2_memtwins").mkdir(parents=True)
    (run_root / "kit2_memtwins" / "set_twins.json").write_text("{}\n", encoding="utf-8")

    sample = ROOT / "editor" / "definitions" / "ILCE-1M2_fw4.00.DAT"
    cs = camset.read(sample)
    filled_dat = run_root / "kit2_start" / "dat" / "00001_before.DAT"
    filled_dat.parent.mkdir(parents=True)
    filled_dat.write_bytes(camset.with_values(cs, {(1, 0x023C): b"\x04"}))

    all_allows = [
        unattended.MEMORY_ROW,
        unattended.CUSTOMSHOOT_ROW,
        unattended.FOCUS_MAGNIFIER_ROW,
        unattended.ENLARGE_SCREEN_ROW,
        unattended.AFREG_ALLOW,
        unattended.FOCUS_AREA_SET_ALLOW,
        unattended.CUSTOM_BOX_RESET_ALLOW,
        unattended.MYMENU_ALLOW,
        unattended.PP_RESET_ALLOW,
    ]
    plan = unattended.build_plan(
        cam,
        run_root,
        allow=all_allows,
        custom_sub=True,
        logs=True,
        dat_file=filled_dat,
        include_aperture=True,
    )
    selected_stages = [s["stage"] for s in plan["selected"]]
    assert selected_stages[0] == "preflight"
    assert selected_stages.index("axis_walk") < selected_stages.index("pass2")
    for expected in (
        "preflight",
        "calibrate",
        "crawl",
        "axis_walk",
        "pass2",
        "disp",
        "filter",
        "focus_last_left",
        "focus_magnifier",
        "enlarge_screen",
        "afreg",
        "framepos",
        "boxsize",
        "memreg",
        "memreg_shutter",
        "memreg_aperture",
        "memreg_box_defaults",
        "memreg_finder_rate",
        "memreg_wb_custom",
        "memreg_afreg",
        "customshoot",
        "mymenu",
        "pp_reset",
        "grey_harvest",
        "grey_sweep",
        "report",
    ):
        assert expected in selected_stages
    assert selected_stages.index("grey_harvest") < selected_stages.index("grey_sweep") < selected_stages.index("report")

    toml_text = unattended.render_chain_toml(plan)
    unattended.validate_chain_toml(toml_text)
    toml_path = tmp_path / "full.toml"
    toml_path.write_text(toml_text, encoding="utf-8")
    loaded = chain.load(toml_path)
    assert chain.marks_refused(loaded.get("step", [])) == ""
    for step in loaded["step"]:
        for field in ("log", "stop", "upload"):
            if field in step:
                assert not str(step[field]).startswith("runs/")


def test_grey_harvest_and_grey_sweep_stages_flags_and_gating(tmp_path, monkeypatch):
    cam = "NEW-CAM_fw1.00"
    run_root = tmp_path / "runs" / cam
    _write_ready_scan(run_root)

    # Without any crawl/proof/map/def, both grey stages skip cleanly
    plan_empty = unattended.build_plan(cam, run_root, stages=["grey_harvest", "grey_sweep", "report"])
    assert plan_empty["selected"] == []
    skipped = {s["stage"]: s["reason"] for s in plan_empty["skipped"]}
    assert "no crawl or proof runs yet" in skipped["grey_harvest"]
    assert "requires camera definition" in skipped["grey_sweep"]

    # Even with map_all.json present, grey_sweep still skips until a camera definition exists
    (run_root / "kit2_pass1").mkdir(parents=True)
    (run_root / "kit2_pass1" / "map_all.json").write_text('{"rows": []}\n', encoding="utf-8")
    plan_map_only = unattended.build_plan(cam, run_root, stages=["grey_harvest", "grey_sweep"])
    skipped_map_only = {s["stage"]: s["reason"] for s in plan_map_only["skipped"]}
    assert "requires camera definition" in skipped_map_only["grey_sweep"]

    # With a camera definition present, no --allow is needed and --eyes osd / --limit forward cleanly
    def_dir = tmp_path / "defs"
    def_dir.mkdir(parents=True)
    (def_dir / f"{cam}.json").write_text(json.dumps({"settings": []}), encoding="utf-8")
    monkeypatch.setattr(definitions, "DIR", def_dir)
    plan_osd = unattended.build_plan(
        cam,
        run_root,
        stages=["grey_harvest", "grey_sweep", "report"],
        eyes="osd",
        limit=4,
    )
    by_stage = {s["stage"]: s["steps"] for s in plan_osd["selected"]}
    assert by_stage["grey_harvest"][0]["run"] == ["kit/tools/grey_harvest.py", "--write"]
    assert by_stage["grey_sweep"][0]["run"] == [
        "kit/provers/grey_sweep_run.py",
        "--scan",
        "kit2_page_scan",
        "--in",
        "Stills",
        "--run",
        "kit2_grey_sweep",
        "--eyes",
        "osd",
        "--limit",
        "4",
    ]
    assert by_stage["grey_sweep"][0]["stop"] == "kit2_grey_sweep/STOP"

    toml_text = unattended.render_chain_toml(plan_osd)
    unattended.validate_chain_toml(toml_text)
    toml_path = tmp_path / "grey.toml"
    toml_path.write_text(toml_text, encoding="utf-8")
    assert chain.marks_refused(chain.load(toml_path).get("step", [])) == ""


def test_grey_sweep_forwards_safe_allows_and_omits_intelligent_auto(tmp_path, monkeypatch):
    cam = "TEST-CAM_fw9.99"
    run_root = tmp_path / "runs" / cam
    _write_ready_scan(run_root)
    (run_root / "kit2_pass1").mkdir(parents=True)
    (run_root / "kit2_pass1" / "map_all.json").write_text('{"rows": []}\n', encoding="utf-8")
    def_dir = tmp_path / "defs"
    def_dir.mkdir(parents=True)
    (def_dir / f"{cam}.json").write_text(json.dumps({"settings": []}), encoding="utf-8")
    monkeypatch.setattr(definitions, "DIR", def_dir)

    plan = unattended.build_plan(
        cam,
        run_root,
        stages=["grey_sweep"],
        allow=["Audio Signal Volume", "Intelligent Auto"],
        eyes="osd",
    )
    cmd = plan["selected"][0]["steps"][0]["run"]
    assert cmd == [
        "kit/provers/grey_sweep_run.py",
        "--scan",
        "kit2_page_scan",
        "--in",
        "Stills",
        "--run",
        "kit2_grey_sweep",
        "--eyes",
        "osd",
        "--allow",
        "Audio Signal Volume",
    ]


def test_table_walk_prove_tables_and_unlock_prove_gating(tmp_path, monkeypatch):
    cam = "UNLOCK-CAM_fw1.00"
    run_root = tmp_path / "runs" / cam
    _write_ready_scan(run_root)
    (run_root / "kit2_pass1").mkdir(parents=True)
    (run_root / "kit2_pass1" / "map_all.json").write_text('{"rows": []}\n', encoding="utf-8")
    (run_root / "kit2_tables").mkdir(parents=True)
    (run_root / "kit2_tables" / "tables.json").write_text(
        json.dumps({
            "Image Quality Settings": {
                "path": ["Image Quality Settings"],
                "screen": "table",
                "commit": "ok",
                "cells": [
                    {"pos": [464, 120], "row_label": "o File Format", "col_label": "SLOT 1", "opens": "list",
                     "wrapped": True, "options": [{"label": "o JPEG"}, {"label": "RAW"}]},
                    {"pos": [464, 176], "row_label": "RAW File Type", "col_label": "SLOT 1", "opens": "notice",
                     "options": []},
                ],
            }
        }),
        encoding="utf-8",
    )
    from types import SimpleNamespace
    from camkit import first_open
    monkeypatch.setattr(
        first_open,
        "seen_record",
        lambda *_a, **_kw: SimpleNamespace(seen=lambda p: list(p) == ["Image Quality Settings"]),
    )

    def_dir = tmp_path / "defs"
    def_dir.mkdir(parents=True)
    (def_dir / f"{cam}.json").write_text(
        json.dumps({
            "settings": [
                {"key": "global:0x0737[0]", "name": "Color Mode",
                 "row": ["Picture Profile", "PP1", "Color Mode"], "values": [[0, "Movie"], [9, "S-Gamut3"]]},
                {"key": "global:0x01d6", "name": "Image Quality Settings / o File Format / SLOT 1",
                 "row": ["Image Quality Settings"], "values": [[1, "RAW"], [3, "JPEG"]]},
            ]
        }),
        encoding="utf-8",
    )
    monkeypatch.setattr(definitions, "DIR", def_dir)

    plan = unattended.build_plan(
        cam,
        run_root,
        stages=["table_walk", "prove_tables", "unlock_prove"],
        eyes="osd",
    )
    skipped = {s["stage"]: s["reason"] for s in plan["skipped"]}
    assert "already exists" in skipped["table_walk"]
    by_stage = {s["stage"]: s["steps"] for s in plan["selected"]}
    assert by_stage["prove_tables"][0]["run"] == [
        "kit/prove_run.py", "--tables", "--scan", "kit2_page_scan", "--eyes", "osd"
    ]
    plan_full = unattended.build_plan(cam, run_root, stages=["prove_tables"], eyes="osd", profile="full")
    assert plan_full["selected"][0]["steps"][0]["run"] == [
        "kit/prove_run.py", "--tables", "--full", "--scan", "kit2_page_scan", "--eyes", "osd"
    ]
    unlock_cmds = [st["run"] for st in by_stage["unlock_prove"]]
    assert any("--pp" in c and "PP1" in c for c in unlock_cmds)
    assert any("--cell" in c and "464,176" in c for c in unlock_cmds)
    assert any("--tables-file" in c and "kit2_tables_heif" in c for c in unlock_cmds)

    # Skipped in Movie mode
    _write_ready_scan(run_root, name="kit2_page_scan_movie_osd", mode="Movie", eyes="osd")
    plan_movie = unattended.build_plan(
        cam,
        run_root,
        in_mode="Movie",
        stages=["table_walk", "prove_tables", "unlock_prove", "grey_sweep_modes"],
    )
    assert plan_movie["selected"] == []
    movie_skips = {sk["stage"]: sk["reason"] for sk in plan_movie["skipped"]}
    for st in ("table_walk", "prove_tables", "unlock_prove", "grey_sweep_modes"):
        assert "Stills mode only" in movie_skips[st]


def test_grey_sweep_modes_all_modes_and_audit(tmp_path, monkeypatch, capsys):
    cam = "SM-CAM_fw1.00"
    run_root = tmp_path / "runs" / cam
    _write_ready_scan(run_root, name="kit2_page_scan", mode="Stills", eyes="osd")
    _write_ready_scan(run_root, name="kit2_page_scan_movie_osd", mode="Movie", eyes="osd")
    _write_ready_scan(run_root, name="kit2_page_scan_sq_osd", mode="S&Q", eyes="osd")
    for p, _m in (("kit2_page_scan", "Stills"), ("kit2_page_scan_movie_osd", "Movie"), ("kit2_page_scan_sq_osd", "S&Q")):
        (run_root / p / "model.json").write_text(
            json.dumps([{"rows": [{"label": "ISO"}, {"label": "Focus Mode"}, {"label": "Focus Area"}]}]),
            encoding="utf-8",
        )
    (run_root / "kit2_pass1").mkdir(parents=True)
    (run_root / "kit2_pass1" / "map_all.json").write_text(
        json.dumps({"rows": [{"path": ["Focus Mode"], "kind": "list", "options": [{"label": "Single-shot AF"}, {"label": "Continuous AF"}]}]}),
        encoding="utf-8",
    )
    def_dir = tmp_path / "defs"
    def_dir.mkdir(parents=True)
    (def_dir / f"{cam}.json").write_text(
        json.dumps({
            "camera": {"live_mode": {"key": "global:0x1000", "modes": {"0": "Stills", "1": "Movie", "2": "S&Q"}}},
            "settings": [
                {"key": "global:0x0200", "name": "ISO", "row": ["ISO"], "values": [[0, "AUTO"], [1, "100"]]},
                {"key": "global:0x0201", "name": "Focus Mode", "row": ["Focus Mode"], "values": [[0, "Single-shot AF"], [2, "Continuous AF"]]},
                {"key": "global:0x0202", "name": "Focus Area", "row": ["Focus Area"], "values": [[0, "Wide"]]},
            ],
        }),
        encoding="utf-8",
    )
    monkeypatch.setattr(definitions, "DIR", def_dir)

    plan_no_auto = unattended.build_plan(cam, run_root, stages=["grey_sweep_modes"], eyes="osd")
    cmd_no_auto = plan_no_auto["selected"][0]["steps"][0]["run"]
    assert "P,A,S,M" in cmd_no_auto and "Auto" not in cmd_no_auto and "--allow" not in cmd_no_auto

    plan_with_auto = unattended.build_plan(
        cam, run_root, stages=["grey_sweep_modes"], allow=[unattended.AUTO_ALLOW], eyes="osd"
    )
    cmd_with_auto = plan_with_auto["selected"][0]["steps"][0]["run"]
    assert "P,A,S,M,Auto" in cmd_with_auto and unattended.AUTO_ALLOW in cmd_with_auto

    multi = unattended.build_multi_mode_plan(cam, run_root, stages=["grey_sweep"], eyes="osd")
    assert multi["modes"] == ["Stills", "Movie", "S&Q"]
    runs_argv = [s["run"] for s in multi["steps"]]
    assert ["kit/provers/mode_switch.py", "--to", "Movie", "--keep", "--in", "Stills", "--scan", "kit2_page_scan", "--run", "kit2_unattended_ms_movie"] in runs_argv
    assert ["kit/provers/mode_switch.py", "--to", "S&Q Motion", "--keep", "--in", "Stills", "--scan", "kit2_page_scan", "--run", "kit2_unattended_ms_sq"] in runs_argv
    unattended.validate_chain_toml(unattended.render_chain_toml(multi))

    monkeypatch.setattr(unattended.paths, "run_root", lambda c=None: tmp_path / "runs" / (c or cam))
    rc = unattended.main(["--camera", cam, "--audit", "--json", "--eyes", "osd"])
    assert rc == 0
    audit = json.loads(capsys.readouterr().out)
    assert audit["camera"] == cam
    assert audit["summary"]["unattended_ready"] > 0
    assert any(x["source"] == "grey_sweep_modes" for x in audit["unattended_ready"])


def test_audit_routes_allow_refused_to_by_hand(tmp_path, monkeypatch):
    cam = "SM-CAM_fw1.00"
    run_root = tmp_path / "runs" / cam
    _write_ready_scan(run_root, name="kit2_page_scan", mode="Stills", eyes="osd")
    def_dir = tmp_path / "defs"
    def_dir.mkdir(parents=True)
    (def_dir / f"{cam}.json").write_text(json.dumps({"settings": []}), encoding="utf-8")
    monkeypatch.setattr(definitions, "DIR", def_dir)
    monkeypatch.setattr(unattended.ledger, "load_sources", lambda *_a, **_kw: type("Src", (), {"definition": True})())
    monkeypatch.setattr(unattended.ledger, "build", lambda *_a, **_kw: object())
    monkeypatch.setattr(unattended.ledger, "todo", lambda *_a, **_kw: [
        {"entry": {"mode": "Stills", "tab": "Setup", "group": "Area/Date", "path": ["Language"], "status": "not yet tried"}, "needs": "remote-look", "next": "", "yield": -1, "left": 0, "inferred": 0},
    ])
    audit = unattended.audit_camera(cam, run_root, scan="kit2_page_scan", eyes="osd")
    assert [x["path"] for x in audit["needs_allow"]] == []
    assert any(x.get("path") == ["Language"] for x in audit["by_hand_or_hardware"])


def test_proof_has_completed_and_pending_table_jobs_side_runs(tmp_path, monkeypatch):
    cam = "SM-CAM_fw1.00"
    run_root = tmp_path / "runs" / cam
    tables_dir = run_root / "kit2_tables"
    tables_dir.mkdir(parents=True)
    (tables_dir / "tables.json").write_text(
        json.dumps({
            "Image Quality Settings": {
                "path": ["Image Quality Settings"],
                "screen": "table",
                "commit": "ok",
                "cells": [
                    {
                        "pos": [460, 176],
                        "row_label": "RAW File Type",
                        "col_label": "SLOT 1",
                        "opens": "list",
                        "options": [{"label": "RAW Compressed"}, {"label": "Lossless Comp RAW"}],
                    },
                    {
                        "pos": [460, 228],
                        "row_label": "JPEG Quality",
                        "col_label": "SLOT 1",
                        "opens": "list",
                        "options": [{"label": "X.FINE Extra fine"}, {"label": "FINE Fine"}],
                    },
                ],
            }
        }),
        encoding="utf-8",
    )

    # _proof_has_completed handles table proof runs without attempts.jsonl
    side_run = run_root / "kit2_pass2_raw_file_type"
    side_run.mkdir()
    (side_run / "proofs.jsonl").write_text(
        "\n".join([
            json.dumps({
                "path": ["Image Quality Settings"],
                "kind": "table",
                "option": "RAW File Type / SLOT 1",
                "label": "RAW Compressed",
                "applied": True,
            }),
            json.dumps({
                "path": ["Image Quality Settings"],
                "kind": "table",
                "option": "RAW File Type / SLOT 1",
                "label": "Lossless Comp RAW",
                "applied": True,
            }),
        ]) + "\n",
        encoding="utf-8",
    )
    (side_run / unattended.runs.PROOF_RUN).write_text('{"by": "kit/prove_run.py"}\n', encoding="utf-8")
    assert unattended._proof_has_completed(side_run, ["Image Quality Settings"]) is True

    # Main kit2_pass2 proved JPEG Quality with swapped badge order ('Extra fine X.FINE')
    main_run = run_root / "kit2_pass2"
    main_run.mkdir()
    (main_run / "proofs.jsonl").write_text(
        "\n".join([
            json.dumps({"path": ["Image Quality Settings"], "kind": "table", "option": "JPEG Quality / SLOT 1", "label": "Extra fine X.FINE"}),
            json.dumps({"path": ["Image Quality Settings"], "kind": "table", "option": "JPEG Quality / SLOT 1", "label": "FINE Fine"}),
        ]) + "\n",
        encoding="utf-8",
    )
    monkeypatch.setattr(unattended.paths, "camera", lambda: (cam,))
    assert unattended._pending_table_jobs_count(run_root) == 0


def test_unattended_v05_flags_fresh_all_modes_and_decorated_mode_switch(tmp_path):
    cam = "FRESH-CAM_fw1.00"
    run_root = tmp_path / "runs" / cam
    run_root.mkdir(parents=True)

    # Fresh camera with --all-modes schedules preflight once, page_scan+crawl+... across Stills, Movie, S&Q,
    # and decorates mode_switch steps cleanly with logs + go_on_after_error.
    multi = unattended.build_multi_mode_plan(
        cam,
        run_root,
        profile="full",
        link="usb",
        allow_audio=True,
        headphones=True,
        high_temp=True,
        allow_battery=True,
        skip_settled=True,
        never_enter_grey=True,
        logs=True,
        continue_on_error=True,
    )
    assert multi["modes"] == ["Stills", "Movie", "S&Q"]
    assert multi["env"]["CAMSET_USB"] == "1"
    pf_steps = [s for s in multi["steps"] if "preflight.py" in s["run"][0]]
    assert len(pf_steps) == 1
    assert "--high-temp" in pf_steps[0]["run"] and "--headphones" in pf_steps[0]["run"] and "--allow-battery" in pf_steps[0]["run"]
    cal_steps = [s for s in multi["steps"] if "settle_probe.py" in s["run"][0]]
    assert len(cal_steps) == 1 and cal_steps[0]["run"] == ["kit/tools/settle_probe.py", "calibrate", "--write"]
    ms_steps = [s for s in multi["steps"] if "mode_switch.py" in s["run"][0]]
    assert len(ms_steps) == 4 and all("log" in s and s.get("go_on_after_error") is True for s in ms_steps)

    # unlock_prove sits before grey_harvest in optimal order
    assert unattended.STAGES.index("unlock_prove") < unattended.STAGES.index("grey_harvest")

    # --skip-preflight and --link lan behave cleanly
    _write_ready_scan(run_root)
    (run_root / "kit2_pass1").mkdir(parents=True)
    (run_root / "kit2_pass1" / "map_all.json").write_text('{"rows": []}\n', encoding="utf-8")
    plan_lan = unattended.build_plan(
        cam,
        run_root,
        stages=["preflight", "pass2"],
        skip_preflight=True,
        link="lan",
        skip_settled=True,
        never_enter_grey=True,
    )
    assert plan_lan["env"]["CAMSET_USB"] == "0"
    assert [s["stage"] for s in plan_lan["selected"]] == ["pass2"]
    pass2_cmd = plan_lan["selected"][0]["steps"][0]["run"]
    assert "--skip-settled" in pass2_cmd and "--never-enter-grey" in pass2_cmd


def test_unattended_audio_and_link_audit(tmp_path, monkeypatch):
    """allow_audio and link propagate across pending_unlock_prove_jobs, build_plan(grey_sweep), and audit_camera."""
    cam = "SM-CAM_fw1.00"
    run_root = tmp_path / "runs" / cam
    _write_ready_scan(run_root, name="kit2_page_scan", mode="Stills", eyes="osd")
    (run_root / "kit2_pass1").mkdir(parents=True, exist_ok=True)
    (run_root / "kit2_pass1" / "map_all.json").write_text(
        json.dumps({"rows": [{"path": ["Anti-flicker Set.", "Var. Shutter Set."], "kind": "list"}]}),
        encoding="utf-8",
    )
    def_dir = tmp_path / "defs"
    def_dir.mkdir(parents=True)
    (def_dir / f"{cam}.json").write_text(json.dumps({"settings": []}), encoding="utf-8")
    monkeypatch.setattr(definitions, "DIR", def_dir)
    monkeypatch.setattr(
        unattended.first_open,
        "seen_record",
        lambda *_a, **_kw: type("Seen", (), {"seen": lambda *_s: True})(),
    )

    jobs = unattended.pending_unlock_prove_jobs(cam, run_root, allow_audio=True)
    assert len(jobs) == 1 and "--allow-audio" in jobs[0]["steps"][0]["run"]

    plan = unattended.build_plan(
        cam,
        run_root,
        stages=["grey_sweep"],
        skip_preflight=True,
        allow_audio=True,
    )
    gs_step = next(s for s in plan["selected"] if s["stage"] == "grey_sweep")["steps"][0]["run"]
    assert "--allow-audio" in gs_step

    monkeypatch.setattr(unattended.ledger, "load_sources", lambda *_a, **_kw: type("Src", (), {"definition": True})())
    monkeypatch.setattr(unattended.ledger, "build", lambda *_a, **_kw: object())
    monkeypatch.setattr(unattended.ledger, "todo", lambda *_a, **_kw: [
        {"entry": {"mode": "Stills", "tab": "Network", "group": "USB", "path": ["USB Connection Mode"], "status": "not yet tried"}, "needs": "remote-look", "next": "", "yield": -1, "left": 0, "inferred": 0},
        {"entry": {"mode": "Stills", "tab": "Network", "group": "USB", "path": ["USB Streaming"], "status": "not yet tried"}, "needs": "remote-look", "next": "", "yield": -1, "left": 0, "inferred": 0},
        {"entry": {"mode": "Stills", "tab": "Setup", "group": "Sound", "path": ["Audio Signals"], "status": "not yet tried"}, "needs": "remote-look", "next": "", "yield": -1, "left": 0, "inferred": 0},
        {"entry": {"mode": "Stills", "tab": "Network", "group": "LAN", "path": ["Wired LAN Connect"], "status": "not yet tried"}, "needs": "remote-look", "next": "", "yield": -1, "left": 0, "inferred": 0},
        {"entry": {"mode": "Stills", "tab": "Setup", "group": "Area/Date", "path": ["Language"], "status": "not yet tried"}, "needs": "remote-look", "next": "", "yield": -1, "left": 0, "inferred": 0},
        {"entry": {"mode": "Stills", "tab": "Setup", "group": "Accessibility", "path": ["Screen Reader"], "status": "not yet tried"}, "needs": "remote-look", "next": "", "yield": -1, "left": 0, "inferred": 0},
    ])

    audit = unattended.audit_camera(cam, run_root, scan="kit2_page_scan", eyes="osd", link="lan", allow_audio=True)
    ready_paths = {tuple(x["path"]) for x in audit["unattended_ready"] if "path" in x}
    hand_paths = {tuple(x["path"]) for x in audit["by_hand_or_hardware"] if "path" in x}
    allow_paths = {tuple(x["path"]) for x in audit["needs_allow"] if "path" in x}
    assert {("USB Connection Mode",), ("USB Streaming",), ("Audio Signals",)} <= ready_paths
    assert ("Screen Reader",) in allow_paths and ("Screen Reader",) not in ready_paths
    assert {("Wired LAN Connect",), ("Language",)} <= hand_paths
    assert not ({("USB Connection Mode",), ("USB Streaming",), ("Audio Signals",)} & (hand_paths | allow_paths))


def test_unattended_body_agnostic_mode_switch_map_own_preflight_order_and_single_slot_raw(tmp_path, monkeypatch):
    # 1. Body whose full definition lacks Mode Dial Control Set (e.g., ILCE-7M4) skips Movie/S&Q mode_switch.
    cam_no_dial = "ILCE-7M4_fw6.02"
    run_no_dial = tmp_path / "runs" / cam_no_dial
    _write_ready_scan(run_no_dial, name="kit2_page_scan", mode="Stills", eyes="osd")
    _write_ready_scan(run_no_dial, name="kit2_page_scan_movie_osd", mode="Movie", eyes="osd")
    multi_no_dial = unattended.build_multi_mode_plan(cam_no_dial, run_no_dial, stages=["page_scan", "crawl"], eyes="osd")
    assert multi_no_dial["modes"] == ["Stills"]
    assert not any("mode_switch.py" in s["run"][0] for s in multi_no_dial["steps"])
    assert any(sk["stage"] == "mode_switch" and "Mode Dial Control Set" in sk["reason"] for sk in multi_no_dial["skipped"])

    # 2. Fresh --all-modes: preflight runs BEFORE mode_switch when Stills has no steps; Movie crawl passes --own and
    #    Movie axis_walk/pass2 receive --map kit2_crawl_movie/map.json; pass2 honors --full.
    cam_fresh = "NEW-DIAL-CAM_fw1.00"
    run_fresh = tmp_path / "runs" / cam_fresh
    _write_ready_scan(run_fresh, name="kit2_page_scan", mode="Stills", eyes="osd")
    _write_ready_scan(run_fresh, name="kit2_page_scan_movie_osd", mode="Movie", eyes="osd")
    (run_fresh / "kit2_pass1").mkdir(parents=True)
    (run_fresh / "kit2_pass1" / "map_all.json").write_text(
        json.dumps({"rows": [{"path": ["Mode Dial Control Set"], "kind": "table"}]}),
        encoding="utf-8",
    )
    multi_fresh = unattended.build_multi_mode_plan(
        cam_fresh, run_fresh, stages=["preflight", "calibrate", "crawl", "axis_walk", "pass2"], profile="full", eyes="osd",
        allow_battery=True, high_temp=True,
    )
    assert "preflight.py" in multi_fresh["steps"][0]["run"][0]
    assert "settle_probe.py" in multi_fresh["steps"][1]["run"][0]
    mv_crawl = next(s["run"] for s in multi_fresh["steps"] if "crawl_map.py" in s["run"][0] and "movie" in " ".join(s["run"]))
    mv_prove = next(s["run"] for s in multi_fresh["steps"] if "prove_run.py" in s["run"][0] and "--map" in s["run"])
    assert "--own" in mv_crawl
    assert "kit2_crawl_movie/map.json" in mv_prove and "--full" in mv_prove

    # When Stills has no ready steps and Movie starts first, preflight and calibrate both hoist BEFORE mode_switch.
    cam_mv = "MV-FIRST_fw1.00"
    run_mv = tmp_path / "runs" / cam_mv
    _write_ready_scan(run_mv, name="kit2_page_scan_movie_osd", mode="Movie", eyes="osd")
    multi_mv = unattended.build_multi_mode_plan(
        cam_mv, run_mv, stages=["preflight", "calibrate", "crawl"], eyes="osd",
        allow_battery=True, high_temp=True,
    )
    assert multi_mv["modes"] == ["Movie"]
    assert "preflight.py" in multi_mv["steps"][0]["run"][0]
    assert "settle_probe.py" in multi_mv["steps"][1]["run"][0]
    assert "mode_switch.py" in multi_mv["steps"][2]["run"][0]

    # 3. Single-slot Image Quality RAW File Type unlock uses walked cell name without hardcoding '/ SLOT 1'.
    (run_fresh / "kit2_tables").mkdir(parents=True, exist_ok=True)
    (run_fresh / "kit2_tables" / "tables.json").write_text(json.dumps({
        "Image Quality Settings": {
            "path": ["Image Quality Settings"],
            "commit": "ok",
            "cells": [{"pos": [464, 176], "row_label": "RAW File Type", "col_label": "", "opens": "notice"}],
        }
    }), encoding="utf-8")
    monkeypatch.setattr(
        unattended.first_open,
        "seen_record",
        lambda *_a, **_kw: type("Seen", (), {"seen": lambda *_s: True})(),
    )
    unlocks = unattended.pending_unlock_prove_jobs(cam_fresh, run_fresh)
    raw_job = next(j for j in unlocks if j["id"] == "iq_raw_file_type")
    prove_argv = next(st["run"] for st in raw_job["steps"] if "prove_run.py" in st["run"][0])
    assert "Image Quality Settings / RAW File Type" in prove_argv and not any("SLOT 1" in x for x in prove_argv)


def test_detect_filled_slots_and_multi_slot_shutter_and_aperture_gating(tmp_path):
    camera = "ILCE-1M2_fw4.00"
    run_root = tmp_path / "runs" / camera
    _write_ready_scan(run_root)
    (run_root / "kit2_pass1").mkdir(parents=True)
    (run_root / "kit2_pass1" / "map_all.json").write_text('{"rows": []}\n', encoding="utf-8")

    sample = ROOT / "editor" / "definitions" / "ILCE-1M2_fw4.00.DAT"
    cs = camset.read(sample)
    dat_dir = run_root / "kit2_start" / "dat"
    dat_dir.mkdir(parents=True)
    multi_dat = dat_dir / "00001_multi.DAT"
    multi_dat.write_bytes(camset.with_values(cs, {(1, 0x023C): b"\x04", (2, 0x023C): b"\x04", (3, 0x023C): b"\x04"}))
    empty_dat = dat_dir / "00002_empty.DAT"
    empty_dat.write_bytes(sample.read_bytes())

    slots, src = unattended.detect_filled_slots(run_root, "Stills", dat_file=multi_dat)
    assert slots == ["1", "2", "3"] and src == multi_dat

    # memreg_shutter passes --slots 1,2,3 when multiple slots are filled; memreg_aperture stays gated off by default
    plan_default = unattended.build_plan(
        camera, run_root, allow=[unattended.MEMORY_ROW], dat_file=multi_dat,
        stages=["memreg_shutter", "memreg_aperture"], skip_preflight=True,
    )
    assert plan_default["filled_slots"] == ["1", "2", "3"]
    by_sel = {s["stage"]: s["steps"] for s in plan_default["selected"]}
    by_skip = {s["stage"]: s["reason"] for s in plan_default["skipped"]}
    sh_cmd = by_sel["memreg_shutter"][0]["run"]
    assert sh_cmd[sh_cmd.index("--slots") + 1] == "1,2,3" and "--slot" not in sh_cmd
    assert "requires explicit --include-aperture" in by_skip["memreg_aperture"]

    # memreg_aperture still requires --allow 'Camera Set. Memory' even when --include-aperture is passed
    plan_no_allow = unattended.build_plan(
        camera, run_root, allow=None, dat_file=multi_dat,
        stages=["memreg_aperture"], skip_preflight=True, include_aperture=True,
    )
    assert "requires explicit --allow" in dict((s["stage"], s["reason"]) for s in plan_no_allow["skipped"])["memreg_aperture"]

    # Empty slots never schedule memreg_aperture
    plan_empty = unattended.build_plan(
        camera, run_root, allow=[unattended.MEMORY_ROW], dat_file=empty_dat,
        stages=["memreg_aperture"], skip_preflight=True, include_aperture=True,
    )
    assert "never fills empty slots" in dict((s["stage"], s["reason"]) for s in plan_empty["skipped"])["memreg_aperture"]

    # Explicit --include-aperture + --allow schedules memreg_aperture across all filled slots (forwarded in all-modes too)
    plan_multi = unattended.build_multi_mode_plan(
        camera, run_root, allow=[unattended.MEMORY_ROW], dat_file=multi_dat,
        stages=["memreg_shutter", "memreg_aperture"], skip_preflight=True, include_aperture=True,
    )
    ap_step = next(s["steps"][0]["run"] for s in plan_multi["selected"] if s["stage"] == "memreg_aperture")
    assert "--aperture" in ap_step and ap_step[ap_step.index("--slots") + 1] == "1,2,3"
    assert plan_multi["filled_slots"] == ["1", "2", "3"]


def test_unattended_auto_schedules_per_profile_calibrate(tmp_path, monkeypatch):
    """calibrate runs automatically before page_scan per profile (hdmi, osd_lan, osd_usb), auto-skips once that
    profile is calibrated in private/config.json, and obeys --recalibrate / --skip-calibrate."""
    import camkit

    cam = "CAL-CAM_fw1.00"
    run_root = tmp_path / "runs" / cam
    _write_ready_scan(run_root, name="kit2_page_scan", mode="Stills", eyes="osd")

    cfg = tmp_path / "config.json"
    cfg.write_text(
        json.dumps({
            "camera_ip": "192.0.2.10",
            "eyes": "osd",
            "timing": {
                "osd_lan": {"quiet": 0.75, "late": 6.0, "step_retry_pause": 0.5, "press_hold_ms": 60},
            },
        }),
        encoding="utf-8",
    )
    monkeypatch.setattr(camkit, "CONFIG", cfg)

    # Active profile osd_lan is calibrated -> auto-skips calibrate
    plan_lan = unattended.build_plan(cam, run_root, eyes="osd", link="lan")
    assert plan_lan["timing_profile"] == "osd_lan" and plan_lan["timing_calibrated"] is True
    assert "calibrate" not in [s["stage"] for s in plan_lan["selected"]]
    assert "already calibrated for 'osd_lan'" in dict((s["stage"], s["reason"]) for s in plan_lan["skipped"])["calibrate"]

    # --recalibrate forces calibrate even when osd_lan is present
    plan_recal = unattended.build_plan(cam, run_root, eyes="osd", link="lan", recalibrate=True)
    assert [s["stage"] for s in plan_recal["selected"]][:2] == ["preflight", "calibrate"]

    # Switching to osd_usb triggers calibration again because osd_lan does not calibrate osd_usb
    plan_usb = unattended.build_plan(cam, run_root, eyes="osd", link="usb")
    assert plan_usb["timing_profile"] == "osd_usb" and plan_usb["timing_calibrated"] is False
    assert [s["stage"] for s in plan_usb["selected"]][:2] == ["preflight", "calibrate"]

    # Switching to hdmi also schedules calibration until hdmi_usb is calibrated
    plan_hdmi = unattended.build_plan(cam, run_root, eyes="hdmi", link="usb")
    assert plan_hdmi["timing_profile"] == "hdmi_usb" and plan_hdmi["timing_calibrated"] is False
    assert [s["stage"] for s in plan_hdmi["selected"]][:2] == ["preflight", "calibrate"]

    # Stale _endpoint forces re-calibration when camera IP changes
    cfg.write_text(
        json.dumps({
            "camera_ip": "192.0.2.10",
            "eyes": "osd",
            "timing": {
                "osd_lan": {
                    "quiet": 0.75,
                    "late": 6.0,
                    "step_retry_pause": 0.5,
                    "press_hold_ms": 60,
                    "_endpoint": "osd|lan:192.0.2.99",
                },
            },
        }),
        encoding="utf-8",
    )
    plan_stale = unattended.build_plan(cam, run_root, eyes="osd", link="lan")
    assert plan_stale["timing_profile"] == "osd_lan" and plan_stale["timing_calibrated"] is False
    cal_steps = [s["steps"] for s in plan_stale["selected"] if s["stage"] == "calibrate"]
    assert cal_steps and "setup changed" in cal_steps[0][0]["title"]

    # --skip-calibrate skips it explicitly
    plan_skip = unattended.build_plan(cam, run_root, eyes="hdmi", skip_calibrate=True)
    assert "calibrate" not in [s["stage"] for s in plan_skip["selected"]]
    assert dict((s["stage"], s["reason"]) for s in plan_skip["skipped"])["calibrate"] == "skipped via --skip-calibrate"


def test_chain_run_step_creates_missing_log_and_stop_parents_and_all_modes_logs(tmp_path, monkeypatch):
    """chain.run_step creates missing parent dirs for step log & STOP files on timeout so p.wait() always runs,
    and unattended.main --all-modes --logs --write-chain schedules nested step logs cleanly."""
    import io

    cam = "LOG-CAM_fw1.00"
    run_root = tmp_path / "runs" / cam
    _write_ready_scan(run_root, name="kit2_page_scan_stills", mode="Stills", eyes="osd")
    _write_ready_scan(run_root, name="kit2_page_scan_movie", mode="Movie", eyes="osd")
    monkeypatch.setattr(chain, "ROOT", tmp_path)
    monkeypatch.setenv("CAMSET_RUNS", str(tmp_path / "runs"))
    chain_toml = tmp_path / "nested" / "chain.toml"
    rc = unattended.main([
        "--camera", cam,
        "--all-modes",
        "--stages", "crawl",
        "--skip-preflight",
        "--skip-calibrate",
        "--logs",
        "--write-chain", str(chain_toml),
    ])
    assert rc == 0 and chain_toml.is_file()
    toml_text = chain_toml.read_text(encoding="utf-8")
    assert ".log" in toml_text

    # Early timeout before STOP parent dir exists still creates STOP and reaps child before returning
    log_file = tmp_path / "deep" / "logs" / "step.log"
    stop_file = tmp_path / "missing_run_dir" / "STOP"
    child_code = (
        "import pathlib, sys, time; stop = pathlib.Path(sys.argv[1]); "
        "deadline = time.monotonic() + 5.0\n"
        "while time.monotonic() < deadline and not stop.exists(): time.sleep(0.02)\n"
        "print('saw_stop=' + str(stop.exists()))\n"
    )
    step = {
        "run": [sys.executable, "-c", child_code, str(stop_file)],
        "log": str(log_file),
        "stop": str(stop_file),
        "limit": 0.05,
    }
    res = chain.run_step(step, dict(), io.StringIO())
    assert res == 0
    assert log_file.is_file() and "saw_stop=True" in log_file.read_text(encoding="utf-8")
    assert not stop_file.exists(), "chain.run_step cleans up STOP after child exits"


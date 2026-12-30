# SPDX-License-Identifier: MIT
"""Regression tests for Wave 1 mapping-kit findings (Stages 3–4: bootstrap, safety, contributor pipeline, schemas)."""
from __future__ import annotations

import json
import os
import sys
from pathlib import Path
from types import SimpleNamespace

import pytest

KIT = Path(__file__).resolve().parents[1]
ROOT = KIT.parent
for p in (str(KIT), str(KIT / "provers"), str(KIT / "tools")):
    if p not in sys.path:
        sys.path.insert(0, p)

from camkit import camset, definitions, first_open, not_by_file  # noqa: E402
from writer import hand_evidence  # noqa: E402


def test_settle_probe_writes_timing_before_session_exit_restore(tmp_path, monkeypatch):
    """Finding 16: calibrate writes timing_recommendation.json + config before prover_session.__exit__ restores."""
    import runner
    import settle_probe

    run_dir = tmp_path / "run"
    run_dir.mkdir(parents=True)
    fake_run = SimpleNamespace(
        dir=run_dir,
        stop_requested=lambda: False,
        log=lambda *_a, **_kw: None,
    )
    events = []

    class FakeSession:
        def __enter__(self):
            cam = SimpleNamespace(press=lambda k: None, read=lambda: SimpleNamespace(kind="menu"))
            return SimpleNamespace(cam=cam, link=object(), start=run_dir / "before.DAT", close=lambda: None)

        def __exit__(self, exc_type, exc, tb):
            if exc_type is not None:
                return False
            # Assert recommendation and config were ALREADY persisted before restore runs in __exit__
            assert (run_dir / "timing_recommendation.json").is_file()
            assert "write_timing" in events
            events.append("exit_restore")
            return False

    monkeypatch.setattr(settle_probe, "Run", lambda name: fake_run)
    monkeypatch.setattr(settle_probe, "eyes_from_config", lambda r: SimpleNamespace(name="hdmi"))
    monkeypatch.setattr(runner, "prover_session", lambda *a, **kw: FakeSession())
    from camkit import live
    monkeypatch.setattr(live, "menu_from_shooting", lambda c: None)
    monkeypatch.setattr(settle_probe, "connection_of", lambda r: "usb")
    monkeypatch.setattr(
        settle_probe,
        "probe_presses",
        lambda *a, **kw: [
            {"key": "down", "kind_before": "menu", "first": 0.11, "last": 0.14, "changes_at": [0.11, 0.14], "changes": 2, "still_identical": True}
            for _ in range(4)
        ],
    )
    monkeypatch.setattr(
        settle_probe,
        "write_timing_config",
        lambda prof, timing: (events.append("write_timing"), tmp_path / "config.json")[1],
    )

    rc = settle_probe.main(["calibrate", "--write"])
    assert rc == 0
    assert events == ["write_timing", "exit_restore"]


def test_camset_volatile_and_not_by_file_fw_scoping_and_reload(tmp_path, monkeypatch):
    """Finding 17: volatile and not_by_file resolve by (model, firmware), reload dynamically, and keep monkeypatches."""
    for fw, vrid, srid, mark, secs, lut in (
        ("1.00", 0x0010, "0x0200", 3, [1], ["global:0x1000"]),
        ("2.00", 0x0020, "0x0300", 4, [2], ["global:0x2000"]),
    ):
        d = tmp_path / "data" / f"TEST-FW_fw{fw}"
        d.mkdir(parents=True)
        (d / f"camera_TEST-FW_fw{fw}.json").write_text(
            json.dumps({
                "model": "TEST-FW",
                "section_counts": [10, 5, 5],
                "tab_colors": {},
                "volatile_records": [vrid],
                "not_by_file": {
                    "slot_records": [srid],
                    "filled_mark": {"record": srid, "values": [mark]},
                    "memory_sections": secs,
                    "user_lut": lut,
                },
            }),
            encoding="utf-8",
        )

    monkeypatch.setattr(camset, "ROOT", tmp_path)

    assert camset.volatile("TEST-FW", "1.00") == {(0, 0x0010)}
    assert camset.volatile("TEST-FW", "2.00") == {(0, 0x0020)}
    assert camset.volatile("TEST-FW_fw1.00") == {(0, 0x0010)}
    assert camset.volatile(SimpleNamespace(model="TEST-FW", firmware="2.00")) == {(0, 0x0020)}

    assert not_by_file.slot_records("TEST-FW", firmware="1.00") == (0x0200,)
    assert not_by_file.slot_records("TEST-FW_fw2.00") == (0x0300,)
    assert not_by_file.filled_mark("TEST-FW", firmware="1.00") == (0x0200, (3,))
    assert not_by_file.memory_sections("TEST-FW", firmware="2.00") == (2,)
    assert not_by_file.user_lut("TEST-FW", firmware="1.00") == ("global:0x1000",)

    # Live monkeypatch on module dicts still overrides disk firmware cache
    with monkeypatch.context() as m:
        m.setitem(not_by_file.USER_LUT, "TEST-FW", ("global:0x9999",))
        assert not_by_file.user_lut("TEST-FW", firmware="1.00") == ("global:0x9999",)

    # Adding a new firmware file on disk refreshes without restart
    d3 = tmp_path / "data" / "TEST-FW_fw3.00"
    d3.mkdir(parents=True)
    p3 = d3 / "camera_TEST-FW_fw3.00.json"
    p3.write_text(
        json.dumps({
            "model": "TEST-FW",
            "section_counts": [10, 5, 5],
            "tab_colors": {},
            "volatile_records": [0x0030],
            "not_by_file": {"slot_records": ["0x0400"]},
        }),
        encoding="utf-8",
    )
    os.utime(p3, None)
    assert camset.volatile("TEST-FW", "3.00") == {(0, 0x0030)}
    assert not_by_file.slot_records("TEST-FW", firmware="3.00") == (0x0400,)


def test_identify_known_tiers_and_init_camera_file(tmp_path, monkeypatch):
    """Finding 18: identify.known reports all 3 tiers; init_camera_file writes schema-valid camera json."""
    import identify

    defs = tmp_path / "defs"
    defs.mkdir()
    for fname, sig, prov, tier in (
        ("TEST-CAM_fw1.00.json", "sig-v", None, "camera_proved"),
        ("TEST-CAM_fw2.00.json", "sig-m", {"evidence_tier": "mixed"}, "mixed"),
        ("TEST-CAM_fw3.00.json", "sig-d", {"evidence_tier": "unverified"}, "unverified"),
    ):
        (defs / fname).write_text(
            json.dumps({
                "model": "TEST-CAM",
                "tabs": [],
                **({"provenance": prov} if prov else {}),
                "layouts": [{"signature": sig, "model": "TEST-CAM", "firmware": fname.split("_fw")[1][:-5]}],
                "settings": [{"key": "global:0x0001", "proved": {"values": [0], **({"evidence_tier": "unverified"} if tier == "unverified" else {})}}],
            }),
            encoding="utf-8",
        )
    monkeypatch.setattr(definitions, "DIR", defs)

    v_lines = identify.known("sig-v", "TEST-CAM")
    m_lines = identify.known("sig-m", "TEST-CAM")
    d_lines = identify.known("sig-d", "TEST-CAM")
    assert any("camera-verified" in ln for ln in v_lines)
    assert any("Partly verified" in ln for ln in m_lines)
    assert any("Draft (unverified" in ln for ln in d_lines)

    sample = ROOT / "editor" / "definitions" / "ILCE-1M2_fw4.00.DAT"
    cs = camset.read(sample)
    written = identify.init_camera_file("NEW-CAM_fw1.00", cs, [0x0010, 0x0020], root=tmp_path)
    doc = json.loads(written.read_text(encoding="utf-8"))
    assert hand_evidence.schema_problems(doc, "camera") == []
    assert doc["volatile_records"] == [0x0010, 0x0020]
    with pytest.raises(SystemExit, match="--force"):
        identify.init_camera_file("NEW-CAM_fw1.00", cs, [0x0010], root=tmp_path)


def test_preflight_autocamera_probe_and_grey_sweep_rerun(tmp_path, monkeypatch):
    """Finding 19: preflight probes NoCamera via props(); grey_sweep_run re-runs undecoded cache when settings exist."""
    import grey_sweep_run
    import preflight
    from camkit import paths

    used_runs = []

    class FakeLink:
        connection = "usb"

        def __init__(self, run):
            self.run = run

        def __enter__(self):
            return self

        def __exit__(self, *a):
            return False

        def props(self):
            return [
                {"name": "ModelName", "text": "ILCE-9M"},
                {"name": "SoftwareVersion", "text": "1.00"},
            ]

        def use_run(self, r):
            used_runs.append(r.root.name)

        def power_thermal_status(self):
            return {
                "battery_level": 80,
                "power_source": "external",
                "usb_power_supply": True,
                "auto_power_off_temp": "High",
                "overheating": False,
                "thermal_warning": False,
            }

    monkeypatch.setattr(paths, "run_root", lambda cam=None: (_ for _ in ()).throw(paths.NoCamera("none")) if cam is None else tmp_path / "runs" / cam)
    rc = preflight.main(
        ["--high-temp", "--yes"],
        link_class=FakeLink,
        isatty_fn=lambda: False,
    )
    assert rc == 0
    assert used_runs == ["ILCE-9M_fw1.00"]

    # grey_sweep_run must NOT skip a previously undecoded summary once definition settings exist
    run_root = tmp_path / "runs" / "SWEEP-CAM_fw1.00"
    scan_dir = run_root / "kit2_page_scan"
    scan_dir.mkdir(parents=True)
    (scan_dir / "scan_rekeyed.json").write_text("[]\n", encoding="utf-8")
    (scan_dir / "scan_mode.json").write_text(
        json.dumps({"mode": "Stills", "eyes": "hdmi", "lap": "whole"}), encoding="utf-8"
    )
    (scan_dir / "model.json").write_text(
        json.dumps([{"key": "p1", "rows": [{"label": "Focus Mode"}, {"label": "Tracking"}]}]),
        encoding="utf-8",
    )
    (run_root / "kit2_pass1").mkdir(parents=True)
    (run_root / "kit2_pass1" / "map_all.json").write_text(
        json.dumps({"rows": [{"path": ["Focus Mode"], "kind": "list", "options": [{"label": "AF-S"}, {"label": "AF-C"}]}]}),
        encoding="utf-8",
    )
    (run_root / "grey_harvest.json").write_text(
        json.dumps({
            "findings": [],
            "grey_only_leads": [],
            "cross_mode_leads": [],
            "sweep_plan": [{
                "mode": "Stills",
                "blocker": ["Focus Mode"],
                "blocker_key": "global:0x0100",
                "options": ["AF-S", "AF-C"],
                "targets": [["Tracking"]],
                "requires_osd": False,
                "sources": ["contrast_notice"],
                "notices": [],
            }],
            "skipped_unsafe": [],
        }),
        encoding="utf-8",
    )
    sub_name = grey_sweep_run._sub_run_name("kit2_grey_sweep", "Stills", ["Focus Mode"])
    sub_dir = run_root / sub_name
    sub_dir.mkdir(parents=True)
    (sub_dir / "sweep_summary.json").write_text(
        json.dumps({"decoded_rules": 0, "undecoded_blockers": [["Focus Mode"]]}),
        encoding="utf-8",
    )

    def_dir = tmp_path / "defs"
    def_dir.mkdir(exist_ok=True)
    (def_dir / "SWEEP-CAM_fw1.00.json").write_text(
        json.dumps({
            "settings": [
                {"key": "global:0x0100", "name": "Focus Mode", "row": ["Focus Mode"], "values": [[0, "AF-S"], [1, "AF-C"]]},
            ]
        }),
        encoding="utf-8",
    )
    monkeypatch.setattr(definitions, "DIR", def_dir)
    plan = grey_sweep_run.build_sweep_jobs("SWEEP-CAM_fw1.00", run_root, eyes="hdmi", force=False)
    assert len(plan["scheduled"]) == 1 and plan["skipped"] == []


def test_first_open_guards_in_table_walk_disp_run_and_filter_run(tmp_path, monkeypatch):
    """Finding 26a: table_walk, disp_run, and filter_run refuse/skip unseen rows without blank-cards statement."""
    import contextlib
    import disp_run
    import filter_run
    import table_walk

    monkeypatch.setattr(first_open, "seen_record", lambda *_a, **_kw: first_open.Seen())
    run = SimpleNamespace(root=tmp_path / "UNSEEN-CAM_fw1.00", dir=tmp_path / "UNSEEN-CAM_fw1.00" / "r")
    run.dir.mkdir(parents=True)
    start = tmp_path / "start.DAT"
    start.write_bytes(b"start")

    # 1. filter_run refuses before open_row
    called = []
    monkeypatch.setattr(filter_run, "cards_statement_refused", lambda _prog: "no blank cards statement")
    monkeypatch.setattr(filter_run, "open_row", lambda *a, **k: called.append("filter_open"))
    with pytest.raises(filter_run.Failed, match="not seen open"):
        filter_run.prove_item(SimpleNamespace(hdmi=None), None, run, [], {}, 0, start, None, lambda m: None)
    assert called == []

    # 2. disp_run refuses in run_disp before goto_disp_sub
    monkeypatch.setattr(disp_run, "Run", lambda name: run)
    monkeypatch.setattr(disp_run, "scan_arg", lambda *a, **kw: "fake")
    monkeypatch.setattr(disp_run, "load_scan", lambda *a, **kw: ([], {}))
    monkeypatch.setattr(disp_run, "find_disp_slots", lambda m: [{"slot": 0, "label": "DISP (Screen Disp) Set"}])
    monkeypatch.setattr(disp_run, "eyes_from_config", lambda r: SimpleNamespace(close=lambda: None))
    monkeypatch.setattr(
        disp_run,
        "prover_session",
        lambda *a, **kw: contextlib.nullcontext(SimpleNamespace(cam=None, link=None, start=start, restored=True)),
    )
    monkeypatch.setattr(disp_run.camset, "read", lambda p: None)
    monkeypatch.setattr(disp_run, "cards_statement_refused", lambda _prog: "no blank cards statement")
    monkeypatch.setattr(disp_run, "goto_disp_sub", lambda *a, **kw: called.append("disp_open"))
    monkeypatch.setattr(disp_run, "ensure_menu", lambda *a, **kw: None)
    rc = disp_run.run_disp(SimpleNamespace(run="r", scan=None, in_mode="Stills", slots=None, screens=["Monitor"], no_toggle=True, no_boxes=True, no_custom_sub=True, do_toggles=False, do_boxes=False, do_custom_sub=False))
    assert rc == 0 and called == []

    # 3. table_walk skips unseen table without calling right_on_row or walk_table
    monkeypatch.setattr(table_walk, "load_scan", lambda s: ([{"screen": "top"}], {}))
    monkeypatch.setattr(table_walk, "eyes_from_config", lambda r: None)
    monkeypatch.setattr(table_walk, "Run", lambda name: run)
    monkeypatch.setattr(table_walk, "read_json", lambda p: {})
    monkeypatch.setattr(table_walk, "menu_from_shooting", lambda c: None)
    monkeypatch.setattr(table_walk, "same_position", lambda a, b: True)
    monkeypatch.setattr(table_walk, "cards_statement_refused", lambda _prog: "no blank cards statement")
    monkeypatch.setattr(table_walk, "go_to", lambda *a, **k: called.append("table_goto"))
    monkeypatch.setattr(table_walk, "walk_table", lambda *a, **k: called.append("walk_table"))
    monkeypatch.setattr(
        table_walk,
        "prover_session",
        lambda *a, **kw: contextlib.nullcontext(SimpleNamespace(cam=SimpleNamespace(read=lambda: SimpleNamespace(kind="menu")), link=None, start=start, close=lambda: None)),
    )
    monkeypatch.setattr(sys, "argv", ["table_walk.py", "--rows", "Image Quality Settings"])
    table_walk.main()
    assert called == []


def test_coverage_ledger_draft_tier_separates_unverified_from_proved(tmp_path, monkeypatch):
    """Finding 20: Draft unverified settings stay unproved in coverage, grey_harvest, grey_sweep_run, and unattended."""
    from camkit import coverage as cov
    from camkit.coverage import ledger as cov_ledger, sources as cov_sources
    import grey_harvest
    import grey_sweep_run
    import unattended

    cam = "DRAFT-CAM_fw1.00"
    defn_path = tmp_path / f"{cam}.json"
    sample = ROOT / "editor" / "definitions" / "ILCE-1M2_fw4.00.DAT"
    data_dir = tmp_path / "data" / cam
    data_dir.mkdir(parents=True)
    (data_dir / f"camera_{cam}.json").write_text(
        json.dumps({"model": "DRAFT-CAM", "section_counts": [10, 5], "tab_colors": {"Shooting": [214, 69, 80]}}),
        encoding="utf-8",
    )
    (data_dir / f"hand_tables_{cam}.json").write_text(json.dumps({"camera": cam}), encoding="utf-8")

    proved_s = {
        "key": "global:0x0100",
        "area": "global",
        "id": 0x0100,
        "name": "Drive Mode",
        "tab": "Shooting",
        "group": "Drive Mode",
        "row": ["Drive Mode"],
        "row_at": [0],
        "values": [[0, "Single"], [1, "Cont."]],
        "proved": {"values": [0, 1]},
        "in_sets": True,
        "scalar": True,
        "size": 1,
        "count": 1,
        "modes": "",
    }
    draft_s = {
        "key": "global:0x0200",
        "area": "global",
        "id": 0x0200,
        "name": "RAW File Type",
        "tab": "Shooting",
        "group": "Image Quality/Rec",
        "row": ["Image Quality Settings", "RAW File Type"],
        "row_at": [1, 0],
        "values": [[0, "Compressed"], [1, "Lossless"]],
        "proved": {"values": [0, 1], "evidence_tier": "unverified"},
        "inactive_when": {"record": 0x0100, "name": "Drive Mode", "values": [1], "unlock": 0, "unlock_label": "Single"},
        "in_sets": True,
        "scalar": True,
        "size": 1,
        "count": 1,
        "modes": "",
    }
    pp_draft = {
        "key": "global:0x0300",
        "area": "global",
        "id": 0x0300,
        "name": "Color Mode",
        "tab": "Exposure/Color",
        "group": "Color/Tone",
        "row": ["Picture Profile", "PP1", "Color Mode"],
        "row_at": [2, 0, 0],
        "values": [[0, "BT.2020"], [1, "709"]],
        "proved": {"values": [0, 1], "evidence_tier": "unverified"},
        "in_sets": True,
        "scalar": True,
        "size": 1,
        "count": 1,
        "modes": "",
    }
    defn_doc = {
        "definition_format": 2,
        "model": "DRAFT-CAM",
        "provenance": {"evidence_tier": "mixed"},
        "tabs": ["Shooting", "Exposure/Color"],
        "layouts": [{"signature": "0" * 16, "model": "DRAFT-CAM", "firmware": "1.00"}],
        "camera": {"sample": sample.name, "menus": [{"name": "Still", "modes": ["Stills"]}]},
        "settings": [proved_s, draft_s, pp_draft],
        "menu": [
            {"tab": "Shooting", "group": "Drive Mode", "label": "Drive Mode", "order": 1},
            {"tab": "Shooting", "group": "Image Quality/Rec", "label": "Image Quality Settings", "order": 2},
            {"tab": "Exposure/Color", "group": "Color/Tone", "label": "Picture Profile", "order": 3},
        ],
    }
    defn_path.write_text(json.dumps(defn_doc), encoding="utf-8")

    # Coverage ledger separates unverified Draft settings from proved settings
    assert cov_sources.setting_state(proved_s, "mixed") == "proved"
    assert cov_sources.setting_state(draft_s, "mixed") is None
    assert cov_ledger.proof_values(draft_s["proved"], doc_tier="mixed") == (set(), set(), set(), set())
    src = cov.load_sources(cam, public=True, definition=defn_path, data_dir=data_dir, records={"global:0x0100": (1, 1), "global:0x0200": (1, 1), "global:0x0300": (1, 1)}, allowed=[])
    led = cov.build(cam, src=src, public=True)
    rec_status = {r["key"]: r["status"] for r in led.records}
    row_status = {tuple(r["path"]): r["status"] for r in led.rows}
    assert rec_status["global:0x0100"] == "proved"
    assert rec_status["global:0x0200"] == "named, not proved"
    assert row_status[("Drive Mode",)] == "proved"
    assert row_status[("Image Quality Settings", "RAW File Type")] != "proved"

    # grey_harvest does NOT treat unverified inactive_when as already mapped
    assert not grey_harvest._already_mapped_blockers([draft_s], doc_tier="mixed")
    assert grey_harvest._already_mapped_blockers([proved_s, {**draft_s, "proved": {"values": [0, 1]}}], doc_tier="mixed")

    # grey_sweep_run does NOT skip target because of unverified inactive_when
    run_root = tmp_path / "runs" / cam
    (run_root / "kit2_page_scan").mkdir(parents=True)
    (run_root / "kit2_page_scan" / "scan_rekeyed.json").write_text("[]\n", encoding="utf-8")
    (run_root / "kit2_page_scan" / "scan_mode.json").write_text(json.dumps({"mode": "Stills", "eyes": "hdmi", "lap": "whole"}), encoding="utf-8")
    (run_root / "kit2_page_scan" / "model.json").write_text(json.dumps([{"key": "p1", "rows": [{"label": "Drive Mode"}, {"label": "Image Quality Settings"}]}]), encoding="utf-8")
    (run_root / "kit2_pass1").mkdir(parents=True)
    (run_root / "kit2_pass1" / "map_all.json").write_text(json.dumps({"rows": [{"path": ["Drive Mode"], "kind": "list", "options": [{"label": "Single"}, {"label": "Cont."}]}]}), encoding="utf-8")
    (run_root / "grey_harvest.json").write_text(
        json.dumps({
            "findings": [],
            "grey_only_leads": [],
            "cross_mode_leads": [],
            "sweep_plan": [{
                "mode": "Stills",
                "blocker": ["Drive Mode"],
                "blocker_key": "global:0x0100",
                "options": ["Single", "Cont."],
                "targets": [["Image Quality Settings", "RAW File Type"]],
                "requires_osd": False,
                "sources": ["contrast_notice"],
                "notices": [],
            }],
            "skipped_unsafe": [],
        }),
        encoding="utf-8",
    )
    defs_dir = tmp_path / "defs"
    defs_dir.mkdir()
    (defs_dir / f"{cam}.json").write_text(json.dumps(defn_doc), encoding="utf-8")
    monkeypatch.setattr(definitions, "DIR", defs_dir)
    plan = grey_sweep_run.build_sweep_jobs(cam, run_root, eyes="hdmi", force=False)
    assert len(plan["scheduled"]) == 1

    # unattended.pending_unlock_prove_jobs treats Draft PP1 Color Mode and Draft RAW File Type as unproved
    (run_root / "kit2_tables").mkdir(parents=True)
    (run_root / "kit2_tables" / "tables.json").write_text(
        json.dumps({
            "Image Quality Settings": {
                "commit": "ok",
                "cells": [{"row_label": "RAW File Type", "col_label": "", "pos": [100, 100], "opens": "list", "options": [{"label": "Lossless"}]}],
            }
        }),
        encoding="utf-8",
    )
    monkeypatch.setattr(unattended, "_load_public_def", lambda _c: defn_doc)
    monkeypatch.setattr(first_open, "seen_record", lambda _c: SimpleNamespace(seen=lambda _p: True))
    jobs = unattended.pending_unlock_prove_jobs(cam, run_root, in_mode="Stills")
    assert {j["id"] for j in jobs} >= {"pp_hlg_color_mode", "iq_raw_file_type"}


def test_definition_update_overlay_out_and_unbacked_grey_rules(tmp_path, monkeypatch):
    """Finding 21 & 23: --overlay-out writes public overlay without HAND_EVIDENCE; unbacked grey_in refuses cleanly."""
    from writer import generic

    cam = "OV-CAM_fw4.00"
    data_dir = tmp_path / "data"
    (data_dir / cam).mkdir(parents=True)
    ev_dir = tmp_path / "evidence"
    ev_dir.mkdir()
    defs_dir = tmp_path / "definitions"
    defs_dir.mkdir()
    sample = ROOT / "editor" / "definitions" / "ILCE-1M2_fw4.00.DAT"
    b = camset.block_of("ILCE-1M2_fw4.00")
    cs_sample = camset.read(sample)
    rid = next(iter(cs_sample.sections[0]))
    rkey = f"global:0x{rid:04x}"
    cam_bytes = b.sealed(b.with_text(sample.read_bytes(), "model", b"OV-CAM"))
    run = tmp_path / "runs" / cam / "kit2_pass2"
    (run / "dat").mkdir(parents=True)
    (run / "dat" / "00001_s.DAT").write_bytes(cam_bytes)
    (run / "report.json").write_text(
        json.dumps([{
            "row": "Shooting > Drive Mode",
            "records": {rkey: {"verdict": "proved", "proved": {"Single": 0, "Cont.": 1}}},
        }]),
        encoding="utf-8",
    )
    (data_dir / cam / f"camera_{cam}.json").write_text(
        json.dumps({
            "model": "OV-CAM",
            "section_counts": [len(cs_sample.sections[0]), len(cs_sample.sections[1])],
            "tab_colors": {"Shooting": [214, 69, 80]},
            "live_mode": {"key": "global:0x0001", "modes": {"0": "Stills", "1": "Movie"}},
            "personal_records": {"zero": [], "defaults": {}},
        }),
        encoding="utf-8",
    )
    ht_path = data_dir / cam / f"hand_tables_{cam}.json"
    ht_path.write_text(
        json.dumps({
            "$schema": "../../schemas/hand-tables.schema.json",
            "camera": cam,
            "HAND_PROOFS": {rkey: {"note": "Drive Mode note."}},
            "GREY_RULES": {},
        }),
        encoding="utf-8",
    )
    monkeypatch.setattr(definitions, "DATA", data_dir)
    monkeypatch.setattr(definitions, "DIR", defs_dir)
    monkeypatch.setattr(definitions, "EVIDENCE_DIR", ev_dir)

    overlay_out = tmp_path / "out" / f"{cam}_overlay.json"
    target = defs_dir / f"{cam}.json"
    # Even with HAND_PROOFS present and private hand evidence absent, --overlay-out succeeds without writing target
    doc = generic.generic_main(target, run, write=False, overlay_out=overlay_out)
    assert overlay_out.is_file()
    assert not target.exists()
    ov_pub = json.loads(overlay_out.read_text(encoding="utf-8"))
    assert definitions.evidence_in_public(ov_pub) == []
    assert any(s["key"] == rkey and s.get("proved") for s in doc["settings"])

    # Unbacked GREY_RULES grey_in without looks is refused even when HAND_EVIDENCE is absent
    ht_path.write_text(
        json.dumps({
            "$schema": "../../schemas/hand-tables.schema.json",
            "camera": cam,
            "GREY_RULES": {rkey: {"name": "Drive Mode", "grey_in": ["Movie"]}},
        }),
        encoding="utf-8",
    )
    with pytest.raises(SystemExit, match="does not prove"):
        generic.generic_main(target, run, write=True)


def test_generic_writer_promotes_unverified_draft_setting_cleanly(tmp_path, monkeypatch):
    """Finding 22: incremental generic() promotes Draft setting cleanly without stale firmware labels/tiers."""
    from writer import generic

    cam = "INC-CAM_fw4.00"
    data_dir = tmp_path / "data"
    (data_dir / cam).mkdir(parents=True)
    ev_dir = tmp_path / "evidence"
    ev_dir.mkdir()
    defs_dir = tmp_path / "definitions"
    defs_dir.mkdir()
    sample = ROOT / "editor" / "definitions" / "ILCE-1M2_fw4.00.DAT"
    b = camset.block_of("ILCE-1M2_fw4.00")
    cs_sample = camset.read(sample)
    first_rid = next(iter(cs_sample.sections[0]))
    second_rid = next(r for r in cs_sample.sections[0] if r != first_rid)
    k1 = f"global:0x{first_rid:04x}"
    k2 = f"global:0x{second_rid:04x}"
    run = tmp_path / "runs" / cam / "kit2_pass2"
    (run / "dat").mkdir(parents=True)
    (run / "dat" / "00001_s.DAT").write_bytes(b.sealed(b.with_text(sample.read_bytes(), "model", b"INC-CAM")))
    (run / "report.json").write_text(
        json.dumps([{
            "row": "Shooting > First Setting",
            "records": {k1: {"verdict": "proved", "proved": {"Cam Label": 0}, "readers": {}}},
        }]),
        encoding="utf-8",
    )
    (data_dir / cam / f"camera_{cam}.json").write_text(
        json.dumps({"model": "INC-CAM", "section_counts": [len(cs_sample.sections[0]), len(cs_sample.sections[1])], "tab_colors": {"Shooting": [214, 69, 80]}}),
        encoding="utf-8",
    )
    monkeypatch.setattr(definitions, "DATA", data_dir)
    monkeypatch.setattr(definitions, "DIR", defs_dir)
    monkeypatch.setattr(definitions, "EVIDENCE_DIR", ev_dir)

    target = defs_dir / f"{cam}.json"
    draft_doc = {
        "$schema": "../../schemas/definition.schema.json",
        "definition_format": 2,
        "model": "INC-CAM",
        "provenance": {"evidence_tier": "unverified", "bundle_sha256": "a" * 64, "bundle_sri": "sha256-test"},
        "tabs": ["Shooting"],
        "layouts": [{"signature": cs_sample.signature(), "model": "INC-CAM", "firmware": "4.00"}],
        "camera": {"model": "INC-CAM"},
        "settings": [
            {
                "key": k1,
                "area": "global",
                "id": first_rid,
                "name": "First Setting",
                "tab": "Shooting",
                "group": "G",
                "order": 1,
                "values": [[99, "Stale Firmware Label"]],
                "proved": {"values": [99]},
                "in_sets": True,
                "scalar": True,
                "size": 1,
                "count": 1,
                "modes": "",
            },
            {
                "key": k2,
                "area": "global",
                "id": second_rid,
                "name": "Still Draft",
                "tab": "Shooting",
                "group": "G",
                "order": 2,
                "values": [[5, "Draft Opt"]],
                "range": [0, 10],
                "proved": {"values": [5]},
                "in_sets": True,
                "scalar": True,
                "size": 1,
                "count": 1,
                "modes": "",
            },
        ],
    }
    target.write_text(json.dumps(draft_doc), encoding="utf-8")
    out_doc = generic.plain(target, run, write=False, force=False, accept_stale=False, tables=generic.no_tables(), evidence={})
    by_k = {s["key"]: s for s in out_doc["settings"]}
    assert by_k[k1]["values"] == [[0, "Cam Label"]]
    assert "evidence_tier" not in by_k[k1]["proved"]
    assert by_k[k2]["proved"]["evidence_tier"] == "unverified"
    assert by_k[k2]["range"] == [0, 10]
    assert out_doc["provenance"]["evidence_tier"] == "mixed"
    assert "bundle_sha256" not in out_doc["provenance"] and "bundle_sri" not in out_doc["provenance"]

    # Now prove k2 too and verify provenance disappears cleanly when all settings are camera-proved
    (run / "report.json").write_text(
        json.dumps([
            {"row": "Shooting > First Setting", "records": {k1: {"verdict": "proved", "proved": {"Cam Label": 0}}}},
            {"row": "Shooting > Still Draft", "records": {k2: {"verdict": "proved", "proved": {"Cam Two": 2}}}},
        ]),
        encoding="utf-8",
    )
    out_full = generic.plain(target, run, write=False, force=False, accept_stale=False, tables=generic.no_tables(), evidence={})
    assert "provenance" not in out_full


def test_layer_definition_preserves_private_evidence_and_metadata(tmp_path, monkeypatch):
    """Findings 21 & 23 & 25: layer_definition --write preserves private evidence, merges metadata, and blocks unbacked grey rules."""
    import layer_definition as L
    from writer import hand_tables

    cam = "ILCE-TEST_fw1.00"
    cam_path = tmp_path / f"camera_{cam}.json"
    cam_path.write_text(
        json.dumps({
            "model": "ILCE-TEST",
            "section_counts": [100, 50],
            "tab_colors": {"Shooting": [214, 69, 80]},
            "live_mode": {"key": "global:0x13bf", "modes": {"0": "Stills", "1": "Movie"}},
        }),
        encoding="utf-8",
    )
    monkeypatch.setattr(definitions, "camera_file", lambda _k: cam_path)
    monkeypatch.setattr(definitions, "SHIPPED", tmp_path / "shipped_none")
    monkeypatch.setattr(hand_tables, "load", lambda _k, evidence=True: hand_tables.Tables(**hand_tables.empty(), HAND_EVIDENCE=None))

    def mk_setting(key, name, vals, proved, **extra):
        return {
            "key": key,
            "area": "global",
            "id": int(key.split("0x")[1], 16),
            "name": name,
            "tab": "Shooting",
            "group": "G",
            "order": extra.pop("order", 1),
            "values": vals,
            "proved": proved,
            "in_sets": True,
            "scalar": True,
            "size": 1,
            "count": 1,
            "modes": "",
            **extra,
        }

    base = {
        "$schema": "../../schemas/definition.schema.json",
        "definition_format": 2,
        "model": "ILCE-TEST",
        "provenance": {"evidence_tier": "mixed", "bundle_sha256": "b" * 64, "bundle_sri": "sha256-old"},
        "tabs": ["Shooting"],
        "layouts": [{"signature": "0123456789abcdef", "model": "ILCE-TEST", "firmware": "1.00"}],
        "settings": [
            mk_setting("global:0x0010", "KeepEv", [[0, "Off"], [1, "On"]], {"values": [0, 1]}),
            mk_setting(
                "global:0x0012",
                "MetaMerge",
                [[0, "Held"], [1, "Low"], [2, "Auto"]],
                {"values": [0, 1]},
                not_offered=[{"value": 0, "label": "Held", "why": "Held", "held": True}],
                unproved_reason={"kind": "state", "why": "State value."},
                order=2,
            ),
            mk_setting(
                "global:0x0014",
                "StillDraft",
                [[0, "A"]],
                {"values": [0], "evidence_tier": "unverified"},
                inactive_when={"record": 0x0010, "name": "KeepEv", "values": [1], "unlock": 0, "unlock_label": "Off"},
                order=3,
            ),
            mk_setting(
                "global:0x0016",
                "DanglingDraft",
                [[0, "A"]],
                {"values": [0], "evidence_tier": "unverified"},
                inactive_when={"record": 0x9999, "name": "Missing", "values": [1], "unlock": 0, "unlock_label": "Off"},
                order=4,
            ),
        ],
    }
    overlay = {
        **base,
        "provenance": {"evidence_tier": "camera_proved"},
        "settings": [
            mk_setting(
                "global:0x0012",
                "MetaMerge",
                [[0, "Held"], [1, "Low"], [2, "Auto"], [3, "Off"]],
                {"values": [1, 2]},
                range=[0, 10],
                step=1,
                shown_as={"divide": 10, "decimals": 1},
                not_offered=[{"value": 3, "label": "Off", "why": "Menu skips Off"}],
                order=2,
            ),
        ],
    }
    pub, stats = L.layer(base, overlay)
    assert "bundle_sha256" not in pub["provenance"] and "bundle_sri" not in pub["provenance"]
    by = {s["key"]: s for s in pub["settings"]}
    assert by["global:0x0012"]["range"] == [0, 10] and by["global:0x0012"]["step"] == 1
    assert by["global:0x0012"]["shown_as"] == {"divide": 10, "decimals": 1}
    assert by["global:0x0012"]["unproved_reason"] == {"kind": "state", "why": "State value."}
    assert [m["value"] for m in by["global:0x0012"]["not_offered"]] == [0, 3]
    # Valid base inactive_when on unverified Draft target is preserved; dangling rule is pruned
    assert by["global:0x0014"]["inactive_when"]["record"] == 0x0010
    assert "inactive_when" not in by["global:0x0016"]

    # layer_definition --write preserves fitting private evidence in <out>.evidence.json
    base_p = tmp_path / f"{cam}.json"
    ov_p = tmp_path / "ov.json"
    base_p.write_text(json.dumps(base), encoding="utf-8")
    ov_p.write_text(json.dumps(overlay), encoding="utf-8")
    ev_p = definitions.evidence_path(base_p)
    ev_p.write_text(
        json.dumps({
            "evidence_format": 1,
            "settings": {
                "global:0x0010": {
                    "source": "Menu",
                    "proved": {"run": "kit2_pass2", "date": "2026-12-01", "menu": ["Shooting > KeepEv"], "values": [0, 1]},
                }
            },
        }),
        encoding="utf-8",
    )
    assert L.main(["--base", str(base_p), "--overlay", str(ov_p), "--out", str(base_p), "--write"]) == 0
    ev_after = json.loads(ev_p.read_text(encoding="utf-8"))
    assert ev_after["settings"]["global:0x0010"]["source"] == "Menu"
    assert ev_after["settings"]["global:0x0010"]["proved"]["run"] == "kit2_pass2"

    # Unbacked GREY_RULES grey_in lacking looks raises ValueError
    tbl = hand_tables.empty()
    tbl["GREY_RULES"] = {"global:0x0010": {"name": "KeepEv", "grey_in": ["Movie"]}}
    monkeypatch.setattr(hand_tables, "load", lambda _k, evidence=True: hand_tables.Tables(**tbl, HAND_EVIDENCE=None))
    monkeypatch.setattr(L.hand_evidence, "read_doc", lambda _c: (None, None))
    with pytest.raises(ValueError, match="does not prove"):
        L.layer(base, overlay)


def test_tightened_schemas_hand_tables_read_and_public_checks(tmp_path, monkeypatch):
    """Findings 24, 25, 26b: schemas reject bad inactive_when/text/decimals, read() enforces schema, FILE_NAME ignores case, status_md marks mixed."""
    import build_docs
    import check_public
    from writer import hand_tables

    def_sample = json.loads((ROOT / "editor" / "definitions" / "ILCE-1M2_fw4.00.json").read_text(encoding="utf-8"))
    base_setting = dict(def_sample["settings"][0])
    # Reject empty except
    bad_except = {**base_setting, "inactive_when": {"record": 1, "name": "B", "except": [], "unlock": 0, "unlock_label": "Off"}}
    assert hand_evidence.schema_problems({**def_sample, "settings": [bad_except]}, "definition")
    # Reject missing unlock
    bad_unlock = {**base_setting, "inactive_when": {"record": 1, "name": "B", "values": [1], "unlock_label": "Off"}}
    assert hand_evidence.schema_problems({**def_sample, "settings": [bad_unlock]}, "definition")
    # Reject negative text.min_len and decimals > 9
    bad_text = {**base_setting, "text": {"min_len": -1, "max_len": 4, "charset": "AB"}}
    assert hand_evidence.schema_problems({**def_sample, "settings": [bad_text]}, "definition")
    bad_dec = {**base_setting, "shown_as": {"divide": 10, "decimals": 10}}
    assert hand_evidence.schema_problems({**def_sample, "settings": [bad_dec]}, "definition")

    # hand_tables.read enforces hand-tables.schema.json (e.g., record > 65535)
    ht_file = tmp_path / "hand_tables_ILCE-0X0_fw1.00.json"
    ht_file.write_text(
        json.dumps({
            "camera": "ILCE-0X0_fw1.00",
            "GREY_RULES": {
                "global:0x0010": {
                    "name": "Target",
                    "inactive_when": {"record": 70000, "name": "B", "values": [1], "unlock": 0, "unlock_label": "Off"},
                }
            },
        }),
        encoding="utf-8",
    )
    with pytest.raises(hand_tables.Refused, match="JSON Schema"):
        hand_tables.read(ht_file, "ILCE-0X0_fw1.00")

    # FILE_NAME matches case-insensitively
    assert definitions.file_names({"note": "0001.dat and Pic.PNG"}) == ["0001.dat", "Pic.PNG"]

    # check_public.blob_problems flags broken grey_rules.reference_problems and invalid row_icons
    bad_ref_doc = {
        **def_sample,
        "settings": [
            {
                **base_setting,
                "row": ["A"],
                "row_icons": ["bad_word_123"],
                "inactive_when": {"record": 999999, "name": "Missing", "values": [1], "unlock": 0, "unlock_label": "Off"},
            }
        ],
    }
    blob_errs = check_public.blob_problems("editor/definitions/TEST_fw1.00.json", json.dumps(bad_ref_doc))
    assert any("row_icons" in e for e in blob_errs), blob_errs
    assert any("999999" in e or "no setting" in e or "missing" in e for e in blob_errs), blob_errs

    # build_docs.status_md differentiates Partly verified vs Draft
    m5r = definitions.load_public("ILCE-7RM5_fw4.00")
    fx3 = definitions.load_public("ILME-FX3_fw7.02")
    assert "> **Partly verified definition:**" in build_docs.status_md(m5r)
    assert "> **Draft definition:**" in build_docs.status_md(fx3)

"""Tests for kit/tools/prune_runs.py."""
import json
import os
import subprocess
import sys
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))

import prune_runs  # noqa: E402
from camkit import definitions  # noqa: E402


def _png(path: Path) -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    Image.new("RGB", (4, 4), (10, 20, 30)).save(path)
    return path


def _jsonl(path: Path, rows: list[dict]) -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("".join(json.dumps(r) + "\n" for r in rows), encoding="utf-8")
    return path


def test_prune_runs_keeps_evidence_and_prunes_transit_pngs(tmp_path):
    """Dry-run and --apply keep every viewer, log, evidence, and sibling frame while pruning transit PNGs only."""
    cam = "ILCE-1M2_fw4.00"
    def_path = definitions.path(cam)
    run_root = tmp_path / "runs" / cam
    priv = tmp_path / "private"
    data = tmp_path / "data" / cam
    data.mkdir(parents=True)

    run_a = run_root / "kit2_pass2"
    side = run_root / "kit2_side"
    walk = run_root / "kit2_pass1"
    other = run_root / "explore_misc"
    viewer = run_root / "_viewer"

    # Keep: proof frames (both shots/ and upright/ siblings + cross-run side frame), logs, change events, private ref.
    k_chosen = _png(run_a / "shots" / "0001_chosen.png")
    k_upright = _png(run_a / "upright" / "0001_chosen.png")
    k_row = _png(run_a / "shots" / "0002_row.png")
    k_side = _png(side / "shots" / "0099_side.png")
    k_walk = _png(walk / "shots" / "0010_opt.png")
    k_reread = _png(run_a / "shots" / "0003_reread.png")
    k_fail = _png(run_a / "shots" / "0004_fail.png")
    k_grey = _png(run_a / "shots" / "0005_grey.png")
    k_drive_chg = _png(run_a / "shots" / "0006_drive_chg.png")
    k_ev_chg = _png(run_a / "shots" / "0007_ev_chg.png")
    k_priv = _png(other / "shots" / "0008_priv.png")
    k_viewer = _png(viewer / "preview.png")
    k_dat = run_a / "dat" / "00001_before.DAT"
    k_dat.parent.mkdir(parents=True)
    k_dat.write_bytes(b"SONY1")

    # Prune: transit steps without changes, menu/key logs, and stray unreferenced PNGs.
    p_drive_move = _png(run_a / "shots" / "9001_drive_transit.png")
    p_ev_poll = _png(run_a / "shots" / "9002_ev_transit.png")
    p_menu = _png(run_a / "shots" / "9003_menu_log.png")
    p_stray = _png(other / "shots" / "9004_stray.png")
    p_live = _png(run_a / "_live.png")

    _jsonl(
        run_a / "proofs.jsonl",
        [
            {
                "path": ["Drive Mode"],
                "label": "Single Shooting",
                "chosen_frame": "0001_chosen.png",
                "row_frame": "0002_row.png",
                "changes": [{"key": "global:0x02b5", "before": 0, "after": 1}],
            },
            {
                "path": ["Drive Mode"],
                "label": "Continuous",
                "chosen_frame": "kit2_side/0099_side.png",
                "row_frame": "0002_row.png",
                "changes": [{"key": "global:0x02b5", "before": 1, "after": 2}],
            },
        ],
    )
    (walk / "map_all.json").write_text(
        json.dumps([{"path": ["Drive Mode"], "options": [{"label": "Single", "frame": "0010_opt.png"}]}]),
        encoding="utf-8",
    )
    _jsonl(run_a / "readings.jsonl", [{"frame": "0003_reread.png", "vlm": "Single"}])
    _jsonl(run_a / "failures.jsonl", [{"chosen_frame": "0004_fail.png", "reason": "mismatch"}])
    _jsonl(run_a / "grey_observations.jsonl", [{"frame": "0005_grey.png", "row": "X"}])
    _jsonl(
        run_a / "drive.jsonl",
        [
            {"kind": "move", "frame": "9001_drive_transit.png"},
            {"kind": "step", "frame": "0006_drive_chg.png", "changes": [{"key": "global:0x02b5", "before": 0, "after": 1}]},
        ],
    )
    _jsonl(
        run_a / "events.jsonl",
        [
            {"kind": "poll", "frame": "9002_ev_transit.png"},
            {"kind": "change", "frame": "0007_ev_chg.png", "changes": [{"key": "global:0x02b5", "before": 0, "after": 1}]},
        ],
    )
    _jsonl(run_a / "menu_log.jsonl", [{"frame": "9003_menu_log.png", "row": "Y"}])
    _jsonl(priv / "evidence" / cam / "looks.jsonl", [{"frame": "0008_priv.png"}])

    tests_dir = tmp_path / "tests"
    tests_dir.mkdir(parents=True)
    (tests_dir / "test_fixture.py").write_text('FRAME = "9005_test_kept.png"\n', encoding="utf-8")
    k_test = _png(run_a / "shots" / "9005_test_kept.png")

    dry = prune_runs.prune_camera(
        cam, run_root, apply=False, private_root=priv, data_root=data, def_path=def_path, tests_root=tests_dir,
    )
    assert dry["kept_count"] == 12
    assert dry["prune_count"] == 5
    assert not dry["applied"]
    for fp in (p_drive_move, p_ev_poll, p_menu, p_stray, p_live):
        assert fp.exists()

    applied = prune_runs.prune_camera(
        cam, run_root, apply=True, private_root=priv, data_root=data, def_path=def_path, tests_root=tests_dir,
    )
    assert applied["kept_count"] == 12
    assert applied["prune_count"] == 5
    assert applied["applied"]
    for fp in (k_chosen, k_upright, k_row, k_side, k_walk, k_reread, k_fail, k_grey, k_drive_chg, k_ev_chg, k_priv, k_test, k_viewer, k_dat):
        assert fp.exists(), f"should keep {fp}"
    for fp in (p_drive_move, p_ev_poll, p_menu, p_stray, p_live):
        assert not fp.exists(), f"should prune {fp}"

    again = prune_runs.prune_camera(
        cam, run_root, apply=True, private_root=priv, data_root=data, def_path=def_path, tests_root=tests_dir,
    )
    assert again["kept_count"] == 12 and again["prune_count"] == 0


def test_cli_preserves_multiple_camera_flags_across_camkit_import(tmp_path):
    """Repeatable `--camera` flags on CLI must survive camkit's import-time argv stripping."""
    script = definitions.ROOT / "kit" / "tools" / "prune_runs.py"
    r = subprocess.run(
        [sys.executable, "-X", "utf8", str(script), "--camera", "ILCE-7M5_fw2.00", "--camera", "ILCE-1M2_fw4.00"],
        cwd=tmp_path,
        env={**os.environ, "PYTHONUTF8": "1", "CAMSET_RUNS": str(tmp_path / "empty_runs")},
        capture_output=True,
        text=True,
        encoding="utf-8",
        timeout=30,
    )
    assert r.returncode != 0
    assert "missing runs folder:" in r.stderr and "ILCE-7M5_fw2.00" in r.stderr


"""Tests for passive grey-observation harvesting (`grey_obs` and `kit/tools/grey_harvest.py`)."""
from __future__ import annotations

import json
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import ROOT, camset, grey_obs  # noqa: E402
from tools import grey_harvest as gh  # noqa: E402

SAMPLE_DAT = ROOT / "editor" / "definitions" / "ILCE-1M2_fw4.00.DAT"


def _make_dat(base_cs: camset.Camset, overrides: dict[tuple[int, int], bytes]) -> bytes:
    return camset.with_values(base_cs, overrides)


def _pick_test_records(base_cs: camset.Camset) -> tuple[int, int, int, int]:
    """Return `(blocker_id, decoy_id, vol_id, extra_vol_id)` present in section 0 of `base_cs`."""
    vol_keys = camset.volatile(base_cs.model)
    vol_id = next(
        r.id for r in base_cs.sections[0].values()
        if (0, r.id) in vol_keys and r.size == 1 and r.count == 1
    )
    non_vol = [
        r.id for r in base_cs.sections[0].values()
        if (0, r.id) not in vol_keys and r.id != 0x13BF and r.size == 1 and r.count == 1
    ]
    assert len(non_vol) >= 3
    return non_vol[0], non_vol[1], vol_id, non_vol[2]


def test_grey_obs_caching_withheld_and_crawl_recursion(tmp_path):
    run_dir = tmp_path / "kit2_test_run"
    dat_dir = run_dir / "dat"
    dat_dir.mkdir(parents=True)
    dat_file = dat_dir / "00001_before.DAT"
    dat_file.write_bytes(b"hello-camset-dat")

    d1 = grey_obs.file_sha256(dat_file)
    d2 = grey_obs.file_sha256(dat_file)
    assert d1 is not None and d1 == d2

    entry = grey_obs.record(
        run_dir,
        source="prove",
        path=["Shooting", "Example"],
        drawn="grey",
        dat_path=dat_file,
        notice="not available as follows Secret Blocker",
        option="Off",
        withheld=True,
    )
    assert entry is not None
    assert entry["notice"] is None
    assert entry["option"] is None
    assert entry["dat"] == "dat/00001_before.DAT"
    assert entry["dat_sha256"] == d1

    count = grey_obs.record_crawl_tree(
        run_dir,
        {
            "label": "Parent",
            "outcome": "submenu crawled",
            "submenu": [
                {"label": "Child White", "outcome": "walked"},
                {"label": "Child Grey", "outcome": "notice", "notice": {"text": "This function is currently disabled."}},
                {"label": "Child Skipped", "outcome": "skipped: left unopened"},
                {"label": "(withheld)", "outcome": "walked"},
            ],
        },
        dat_path=dat_file,
        withheld=False,
    )
    assert count == 3
    lines = [json.loads(line) for line in (run_dir / grey_obs.OBS_FILE).read_text(encoding="utf-8").splitlines() if line.strip()]
    assert len(lines) == 4
    assert [l["path"][-1] for l in lines[1:]] == ["Parent", "Child White", "Child Grey"]
    assert [l["drawn"] for l in lines[1:]] == ["white", "white", "grey"]


def test_grey_harvest_filters_volatile_and_isolates_blocker(tmp_path):
    if not SAMPLE_DAT.exists():
        pytest.skip("sample ILCE-1M2_fw4.00.DAT not present")
    base_cs = camset.read(SAMPLE_DAT)
    blocker_id, decoy_id, vol_id, extra_vol_id = _pick_test_records(base_cs)
    blocker_key = f"global:0x{blocker_id:04x}"
    decoy_key = f"global:0x{decoy_id:04x}"
    vol_key = f"global:0x{vol_id:04x}"
    extra_vol_key = f"global:0x{extra_vol_id:04x}"
    target_id = 0x0999
    if target_id in (blocker_id, decoy_id, vol_id, extra_vol_id):
        target_id = 0x0998

    runs_root = tmp_path / "runs" / "ILCE-1M2_fw4.00"
    r1 = runs_root / "kit2_obs_1"
    r2 = runs_root / "kit2_retro_2"
    (r1 / "dat").mkdir(parents=True)
    (r2 / "dat").mkdir(parents=True)

    # Snapshot G1: blocker=1, decoy=0, volatile=10, extra_vol=1 (grey)
    # Snapshot G2: blocker=1, decoy=1, volatile=20, extra_vol=1 (grey)
    # Snapshot W1: blocker=0, decoy=0, volatile=30, extra_vol=0 (white)
    # Snapshot W2: blocker=0, decoy=2, volatile=40, extra_vol=0 (white)
    # Only blocker_id varies cleanly without being filtered as volatile!
    g1 = r1 / "dat" / "00001_g1.DAT"
    g2 = r1 / "dat" / "00002_g2.DAT"
    w1 = r2 / "dat" / "00001_before.DAT"
    w2 = r2 / "dat" / "00002_w2.DAT"
    g1.write_bytes(_make_dat(base_cs, {(0, blocker_id): b"\x01", (0, decoy_id): b"\x00", (0, vol_id): b"\x0a", (0, extra_vol_id): b"\x01"}))
    g2.write_bytes(_make_dat(base_cs, {(0, blocker_id): b"\x01", (0, decoy_id): b"\x01", (0, vol_id): b"\x14", (0, extra_vol_id): b"\x01"}))
    w1.write_bytes(_make_dat(base_cs, {(0, blocker_id): b"\x00", (0, decoy_id): b"\x00", (0, vol_id): b"\x1e", (0, extra_vol_id): b"\x00"}))
    w2.write_bytes(_make_dat(base_cs, {(0, blocker_id): b"\x00", (0, decoy_id): b"\x02", (0, vol_id): b"\x28", (0, extra_vol_id): b"\x00"}))

    grey_obs.record(r1, source="crawl", path=["Test Menu", "Target Setting"], drawn="grey", dat_path=g1, mode="Stills",
                    notice="not available as follows Test")
    grey_obs.record(r1, source="prove", path=["Test Menu", "Target Setting"], drawn="grey", dat_path=g2, mode="Stills",
                    notice="not available as follows Test", option="On")
    grey_obs.record(r1, source="prove", path=["Test Menu", "Target Setting"], drawn="white", dat_path=w1, mode="Stills")

    # Retrospective logs in r2: one valid greyrows baseline observation (white), one sweep observation (must be skipped),
    # and one proofs.jsonl info notice (must be ignored)
    (r2 / "greyrows.jsonl").write_text(
        "\n".join([
            json.dumps({"mode": "Stills", "start": "00001_before.DAT", "kind": "look", "path": ["Test Menu", "Target Setting"], "outcome": "not drawn grey"}),
            json.dumps({"mode": "Stills", "start": "00001_before.DAT", "kind": "look", "path": ["Test Menu", "Target Setting"], "outcome": "drawn grey", "kit_set": {"x": 1}}),
        ]) + "\n",
        encoding="utf-8",
    )
    (r2 / "proofs.jsonl").write_text(
        "\n".join([
            json.dumps({"path": ["Test Menu", "Target Setting"], "kind": "list", "label": "Off", "applied": True, "dat": "00002_w2.DAT", "base": "00001_before.DAT", "attempt": "a1"}),
            json.dumps({"path": ["Test Menu", "Target Setting"], "kind": "list", "label": "Wide", "applied": False, "notice": {"text": "the menu closed after OK"}, "dat": "00002_w2.DAT", "base": "00001_before.DAT", "attempt": "a1"}),
        ]) + "\n",
        encoding="utf-8",
    )

    rec_mode = base_cs.get(0, 0x13BF)
    mode_val = str(rec_mode.raw[0]) if rec_mode and rec_mode.raw else "0"
    synth_def = {
        "camera": {
            "volatile_records": [extra_vol_key],
            "live_mode": {"key": "global:0x13bf", "modes": {mode_val: "Stills"}},
        },
        "settings": [
            {"key": f"global:0x{target_id:04x}", "id": target_id, "name": "Target Setting", "row": ["Test Menu", "Target Setting"]},
            {"key": blocker_key, "id": blocker_id, "name": "True Blocker"},
            {"key": decoy_key, "id": decoy_id, "name": "Decoy Setting"},
        ],
    }

    report = gh.harvest(runs_root, definition=synth_def)
    assert report["harvested_targets"] == 1
    f = report["findings"][0]
    assert f["path"] == ["Test Menu", "Target Setting"]
    assert f["grey_states"] == 2
    assert f["white_states"] == 2

    cand_keys = [c["key"] for c in f["candidates"]]
    assert vol_key not in cand_keys
    assert extra_vol_key not in cand_keys
    assert blocker_key in cand_keys
    top = f["candidates"][0]
    assert top["key"] == blocker_key
    assert top["in_all_pairs"] is True
    assert top["pair_hits"] == top["pair_total"] == 4

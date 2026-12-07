"""Offline unit tests for kit/provers/flashreg_run.py (no camera, VLM, or network access)."""
import sys
from pathlib import Path
from types import SimpleNamespace

import numpy as np
import pytest

KIT = Path(__file__).resolve().parents[1]
for p in (KIT, KIT / "provers"):
    if str(p) not in sys.path:
        sys.path.insert(0, str(p))

import flashreg_run  # noqa: E402
from camkit import ocr, screen  # noqa: E402


ORANGE = (170, 51, 0)
RUN_SHOTS = KIT.parent / "runs" / "ILCE-7M5_fw2.00" / "kit2_flashreg_prove" / "shots"


def _box_image(box, kind="fields") -> np.ndarray:
    img = np.zeros((480, 640, 3), np.uint8)
    x0, y0, x1, y1 = box
    img[y0:y1, x0:x1] = ORANGE
    if kind == "checklist":
        # Minimal horizontal rule so features are predictable when wrapped in a fake screen reader
        img[60, :] = 120
    return img


def test_norm_value_handles_iso_shutter_arrows_and_quotes():
    assert flashreg_run.norm_value("ISO AUTO (100 - 12800)") == "ISO AUTO"
    assert flashreg_run.norm_value("ISO50") == "ISO 50"
    assert flashreg_run.norm_value("50") == "50"
    assert flashreg_run.norm_value("SO 64") == "ISO 64"
    assert flashreg_run.norm_value("^ ISO 100 ˅") == "ISO 100"
    assert flashreg_run.norm_value("1 / 16000") == "1/16000"
    assert flashreg_run.norm_value("30”") == '30"'
    assert flashreg_run.norm_value('1 " 3') == '1"3'
    assert flashreg_run.norm_value("Follow No Flash") == "Follow no flash"
    assert flashreg_run.norm_value("sync speed") == "Sync Speed"


def test_shutter_seconds_and_iso_number():
    assert flashreg_run.shutter_seconds("Sync Speed") is None
    assert flashreg_run.shutter_seconds("1/16000") == pytest.approx(1 / 16000)
    assert flashreg_run.shutter_seconds('0"8') == pytest.approx(0.8)
    assert flashreg_run.shutter_seconds('0.8"') == pytest.approx(0.8)
    assert flashreg_run.shutter_seconds('30"') == pytest.approx(30.0)
    assert flashreg_run.iso_number("ISO AUTO") is None
    assert flashreg_run.iso_number("Follow no flash") is None
    assert flashreg_run.iso_number("ISO 204800") == 204800


def test_pick_base_target_chooses_non_pushing_extremes():
    ss_vals = ["Sync Speed", "1/16000", "1/8000", "1/60", '0.8"', '30"']
    assert flashreg_run.pick_base_target(ss_vals, "max", "ss") == "1/16000"
    assert flashreg_run.pick_base_target(ss_vals, "min", "ss") == '30"'
    iso_vals = ["Follow no flash", "ISO AUTO", "ISO 50", "ISO 100", "ISO 204800"]
    assert flashreg_run.pick_base_target(iso_vals, "max", "iso") == "ISO 204800"
    assert flashreg_run.pick_base_target(iso_vals, "min", "iso") == "ISO 50"


def test_sample_indices_puts_held_last():
    vals = [f"v{i}" for i in range(10)]
    order = flashreg_run.sample_indices(vals, held_idx=3, sample=0)
    assert order == [0, 1, 2, 4, 5, 6, 7, 8, 9, 3]
    sampled = flashreg_run.sample_indices(vals, held_idx=3, sample=4)
    assert sampled[-1] == 3
    assert 3 not in sampled[:-1]
    assert 0 in sampled and 9 in sampled


def test_active_box_and_ok_detection_on_synthetic_and_saved_frames(monkeypatch):
    cam_ss0 = SimpleNamespace(frame=SimpleNamespace(image=_box_image(flashreg_run.SS_BOXES[0]), path=Path("a.png")))
    cam_ss0.read = lambda: SimpleNamespace(kind="fields")
    assert flashreg_run.active_ss_box(cam_ss0) == 0

    cam_ss1 = SimpleNamespace(frame=SimpleNamespace(image=_box_image(flashreg_run.SS_BOXES[1]), path=Path("b.png")))
    cam_ss1.read = lambda: SimpleNamespace(kind="fields")
    assert flashreg_run.active_ss_box(cam_ss1) == 1

    cam_iso0 = SimpleNamespace(frame=SimpleNamespace(image=_box_image(flashreg_run.ISO_BOXES[0]), path=Path("c.png")))
    cam_iso0.read = lambda: SimpleNamespace(kind="dialog")
    assert flashreg_run.active_iso_box(cam_iso0) == 0
    # Overlap guard: iso box highlight on a dialog must NEVER report ok_lit
    cam_iso1 = SimpleNamespace(frame=SimpleNamespace(image=_box_image(flashreg_run.ISO_BOXES[1]), path=Path("d.png")))
    cam_iso1.read = lambda: SimpleNamespace(kind="dialog")
    assert not flashreg_run.ok_lit(cam_iso1)

    monkeypatch.setattr(flashreg_run, "lines", lambda c: [ocr.Line("OK", 1.0, 490, 360, 50, 35)])
    cam_ok = SimpleNamespace(frame=SimpleNamespace(image=_box_image(flashreg_run.OK_BOX), path=Path("e.png")))
    cam_ok.read = lambda: SimpleNamespace(kind="checklist")
    assert flashreg_run.ok_lit(cam_ok)

    if RUN_SHOTS.exists():
        from camkit.frames import load
        for fn, kind, exp_ss, exp_iso, exp_ok in [
            ("00006_enter.png", "fields", 0, None, False),
            ("00022_right.png", "fields", 1, None, False),
            ("00055_down.png", "dialog", None, 0, False),
            ("00072_down.png", "dialog", None, 1, False),
            ("00010_down.png", "checklist", None, None, True),
        ]:
            p = RUN_SHOTS / fn
            if p.exists():
                fr = load(p)
                s = screen.read(fr)
                c = SimpleNamespace(frame=fr)
                c.read = lambda s=s: s
                assert s.kind == kind
                assert flashreg_run.active_ss_box(c) == exp_ss
                assert flashreg_run.active_iso_box(c) == exp_iso
                monkeypatch.undo()
                assert flashreg_run.ok_lit(c) is exp_ok
                monkeypatch.setattr(flashreg_run, "lines", lambda c: [ocr.Line("OK", 1.0, 490, 360, 50, 35)])


def test_build_proof_line_with_and_without_moved_other():
    got = {
        "shown": "ISO 100",
        "vlm": "ISO 100",
        "chosen_frame": "00100_down.png",
        "row_frame": "00101_enter.png",
        "dat": Path("00102_flashreg.DAT"),
    }
    ch = [
        SimpleNamespace(key="global:0x116d", before=0, after=5),
        SimpleNamespace(key="global:0x116f", before=0, after=5),
    ]
    line = flashreg_run.build_proof_line(
        ["Reg. Flash Shooting Set", "ISO", "ISO AUTO Minimum"],
        3,
        "ISO 100",
        got,
        Path("00090_base.DAT"),
        ch,
        attempt="kit2_pass2-abc123",
        final=False,
        partner_keys={"global:0x116f"},
        partner_name="ISO AUTO Maximum",
    )
    assert line["kind"] == "list"
    assert line["boxes"] is True
    assert line["attempt"] == "kit2_pass2-abc123"
    assert line["moved_other"] == {
        "box": "ISO AUTO Maximum",
        "changes": [{"key": "global:0x116f", "before": 0, "after": 5}],
    }


def test_parse_args_rejects_bad_parts():
    _, parts = flashreg_run.parse_args(["--scan", "kit2_page_scan_hdmi", "--parts", "iso,ss-min"])
    assert parts == ["iso", "ss-min"]
    with pytest.raises(SystemExit):
        flashreg_run.parse_args(["--scan", "kit2_page_scan_hdmi", "--parts", "bogus"])


def test_walk_linear_and_step_to_target_linear_and_wrapped():
    # Non-wrapping list starting at middle ("ISO 100")
    vals = ["ISO AUTO", "ISO 50", "ISO 64", "ISO 80", "ISO 100"]
    state = {"idx": 4}

    def step(k):
        if k == "up" and state["idx"] > 0:
            state["idx"] -= 1
        elif k == "down" and state["idx"] < len(vals) - 1:
            state["idx"] += 1

    walked, held, wrapped = flashreg_run.walk_linear(lambda: vals[state["idx"]], step, lambda: None, "ISO")
    assert walked == vals
    assert held == "ISO 100"
    assert wrapped is False

    got = flashreg_run.step_to_target(lambda: vals[state["idx"]], step, lambda: None, vals, 1, "ISO", wrapped=False)
    assert got == "ISO 50" and state["idx"] == 1

    # Wrapping list
    w_state = {"idx": 2}
    def w_step(k):
        w_state["idx"] = (w_state["idx"] + (1 if k == "down" else -1)) % len(vals)

    w_walked, w_held, w_wrapped = flashreg_run.walk_linear(lambda: vals[w_state["idx"]], w_step, lambda: None, "SS")
    assert w_walked == ["ISO 64", "ISO 80", "ISO 100", "ISO AUTO", "ISO 50"]
    assert w_held == "ISO 64"
    assert w_wrapped is True
    got_w = flashreg_run.step_to_target(lambda: vals[w_state["idx"]], w_step, lambda: None, w_walked, 4, "SS", wrapped=True)
    assert got_w == "ISO 50"


def test_prove_part_emits_lines_and_finishes_attempt(monkeypatch, tmp_path):
    run = SimpleNamespace(dir=tmp_path)  # matches camkit.runs.Run (has .dir, no .name)
    start_dat = tmp_path / "00001_before.DAT"
    start_dat.write_bytes(b"start")

    vals = ["ISO AUTO", "ISO 50", "ISO 64"]
    monkeypatch.setattr(flashreg_run, "_setup_nonpushing_base",
                        lambda *a, **k: (start_dat, vals, "ISO AUTO", False))
    monkeypatch.setattr(flashreg_run, "look_part", lambda *a, **k: (vals, "ISO AUTO", False))
    monkeypatch.setattr(flashreg_run.camset, "read", lambda p: p.name)
    monkeypatch.setattr(
        flashreg_run.camset, "diff",
        lambda base, cur: [] if cur == start_dat.name
        else [SimpleNamespace(key="global:0x114f", before=0, after=2 if "1." in cur else 3)],
    )

    def fake_choose(cam, link, hdmi, cycle, model, part, v, idx, tag, wrapped=False):
        d = start_dat if idx == 0 else tmp_path / f"{idx}.DAT"
        d.write_bytes(b"dat")
        return {
            "path": ["Reg. Flash Shooting Set", "ISO"],
            "shown": v[idx],
            "read_by": None,
            "vlm": v[idx],
            "chosen_frame": f"{idx}_c.png",
            "row_frame": f"{idx}_r.png",
            "dat": d,
        }

    monkeypatch.setattr(flashreg_run, "choose_part_value", fake_choose)
    out_path = tmp_path / "proofs.jsonl"
    with out_path.open("w", encoding="utf-8") as out:
        flashreg_run.prove_part(None, None, None, None, None, run, "iso", start_dat, out)

    import json
    rows = [json.loads(l) for l in out_path.read_text(encoding="utf-8").splitlines() if l.strip()]
    attempts = [json.loads(l) for l in (tmp_path / "attempts.jsonl").read_text(encoding="utf-8").splitlines() if l.strip()]
    assert [r["label"] for r in rows] == ["ISO 50", "ISO 64", "ISO AUTO"]
    assert rows[-1].get("final") is True and rows[-1]["changes"] == []
    assert len(attempts) == 1 and attempts[0]["complete"] is True
    assert attempts[0]["attempt"].startswith(f"{tmp_path.name}-")


def test_flashreg_run_defaults_to_sample_8_and_supports_full():
    args_default, _ = flashreg_run.parse_args(["--allow", "Reg. Flash Shooting Set"])
    assert args_default.sample == 8 and args_default.full is False

    args_full, _ = flashreg_run.parse_args(["--allow", "Reg. Flash Shooting Set", "--full"])
    assert args_full.full is True



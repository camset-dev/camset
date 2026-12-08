"""Cycle the shooting screen's DISP mode with the physical Display key (Decision 21) and record the ring."""
import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import camset, models, screen  # noqa: E402
from camkit.frames import eyes_from_config  # noqa: E402
from camkit.runs import Run  # noqa: E402
from prove_run import Failed, held_value, to_shooting  # noqa: E402
from proving import prereq  # noqa: E402
from proving.base import wait_lock  # noqa: E402
from runner import (add_allow_argument, add_scan_argument, allowed_or_exit, definition, load_scan,  # noqa: E402
                    prover_session, recorded_mode, scan_dir, write_json)

RUN = "kit2_dispmode"
DEFAULT_RECORD = "global:0x04e5"
VERIFIED_DISPLAY_BODIES = frozenset({"ILCE-1M2_fw4.00", "ILCE-7M5_fw2.00"})


def analyze_disp_cycle(steps: list[dict], record: str = DEFAULT_RECORD) -> dict:
    """Summarize DISP mode cycling observations and check clean wrap back to step 0."""
    if not steps:
        return {
            "record": record,
            "start_value": None,
            "values_in_order": [],
            "distinct_values": [],
            "wrapped": False,
            "wrap_step": None,
            "restored_start": False,
            "steps": [],
        }
    start_val = steps[0].get("value")
    values = [s.get("value") for s in steps]
    wrap_step = next((s.get("step", i) for i, s in enumerate(steps[1:], 1) if s.get("value") == start_val), None)
    distinct = list(dict.fromkeys(values))
    return {
        "record": record,
        "start_value": start_val,
        "values_in_order": values,
        "distinct_values": distinct,
        "wrapped": wrap_step is not None,
        "wrap_step": wrap_step,
        "restored_start": (steps[-1].get("value") == start_val) if len(steps) > 1 else True,
        "steps": list(steps),
    }


def _read_rec(path: Path, key: str):
    return held_value(camset.read(path), key)


def _resolve_disp_record(doc: dict | None, model: str | None) -> str | None:
    """Resolve current monitor DISP mode key from `doc`, falling back to DEFAULT_RECORD on ILCE-1M2 only."""
    for s in (doc or {}).get("settings") or ():
        key = s.get("key") or ""
        if not key.startswith("global:") or "[" in key:
            continue
        name = (s.get("name") or "").lower()
        note = (s.get("note") or "").lower()
        if "disp" in name and ("monitor" in name or "monitor" in note) and "screen disp" not in name:
            return key
    for s in (doc or {}).get("settings") or ():
        key = s.get("key") or ""
        if not key.startswith("global:") or "[" in key:
            continue
        name = (s.get("name") or "").lower()
        if "display mode" in name and "finder" not in name and "set" not in name:
            return key
    return DEFAULT_RECORD if (model is None or str(model).startswith("ILCE-1M2")) else None


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description="Step through shooting-screen DISP modes via guarded Display presses.")
    ap.add_argument("--max-steps", type=int, default=12, help="maximum DISP presses before stopping (default 12)")
    ap.add_argument("--record", default=None, help="record key tracking DISP mode (auto-detected when omitted)")
    ap.add_argument("--confirm-display-key", action="store_true",
                    help="confirm Display key safely cycles DISP on shooting for an unverified body (Decision 21)")
    ap.add_argument("--context", default=None)
    ap.add_argument("--run", default=RUN)
    add_scan_argument(ap)
    prereq.add_set_argument(ap)
    add_allow_argument(ap)
    a = ap.parse_args(argv)
    sets = prereq.parse_sets(a.set, a.allow)
    if a.allow:
        allowed_or_exit(a.allow)
    context = prereq.format_context(sets, a.context)
    cycle, model = load_scan(a.scan) if sets else (None, None)
    set_mode = (recorded_mode(scan_dir(a.scan)) or "Stills") if sets else "Stills"
    run = Run(a.run)
    body = models.current(run.root)
    if body not in VERIFIED_DISPLAY_BODIES and not a.confirm_display_key:
        sys.exit(
            f"dispmode_run: {body or 'this camera'} is not in VERIFIED_DISPLAY_BODIES "
            f"({sorted(VERIFIED_DISPLAY_BODIES)}); confirm with --confirm-display-key that the Display key cycles DISP "
            "on the shooting screen (docs/decisions/0021)"
        )
    doc = definition(run)
    model_name = (doc.get("model") or (body.split("_fw")[0] if body else None))
    record = a.record or _resolve_disp_record(doc, model_name)
    hdmi = eyes_from_config(run)
    steps: list[dict] = []
    with prover_session(run, hdmi, may_open=set(a.allow)) as s:
        base = prereq.apply_sets(s.cam, s.link, hdmi, cycle, model, s.start, sets, mode=set_mode) if sets else s.start
        to_shooting(s.link, hdmi, "shooting screen before DISP cycle")
        v0 = _read_rec(base, record) if record else None
        if record is not None and v0 is None:
            raise Failed(f"dispmode {record}: record absent from {base.name}; pass --record or omit to auto-discover")
        steps.append({"step": 0, "value": v0, "dat": base.name})
        for step_idx in range(1, a.max_steps + 1):
            to_shooting(s.link, hdmi, f"shooting screen before DISP step {step_idx}")
            frame = hdmi.grab(f"disp-{step_idx}")
            sc = screen.read(frame)
            s.link.press("display", allow=frozenset({"display"}), screen=sc, on_shooting=frozenset({"display"}))
            time.sleep(0.5)
            to_shooting(s.link, hdmi, f"shooting screen after DISP step {step_idx}")
            dl = s.link.download(f"disp-{step_idx}")
            wait_lock(time.monotonic(), hdmi, clock=time)
            if record is None:
                chs = [c for c in camset.diff(camset.read(base), camset.read(dl))
                       if c.section == 0 and isinstance(c.after, int)]
                if len(chs) != 1:
                    raise Failed(f"dispmode auto-discover: step 1 changed {len(chs)} global scalar records "
                                 f"({[c.key for c in chs]}); re-run with --record global:0x...")
                record = chs[0].key
                v0 = chs[0].before
                steps[0]["value"] = v0
                val = chs[0].after
            else:
                val = _read_rec(dl, record)
            steps.append({"step": step_idx, "value": val, "dat": dl.name, "frame": frame.path.name})
            if val is not None and v0 is not None and val == v0:
                break
    summary = analyze_disp_cycle(steps, record=record or DEFAULT_RECORD)
    summary.update({"t": round(time.time(), 3), "context": context})
    write_json(run.dir / "dispmode.json", summary, indent=1)
    print(f"dispmode {record}: values={summary['values_in_order']}, wrapped={summary['wrapped']}", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

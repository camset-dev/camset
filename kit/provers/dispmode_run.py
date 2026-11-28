"""Cycle the shooting screen's DISP mode with the physical Display key (Decision 21) and record the ring."""
import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import camset, screen  # noqa: E402
from camkit.frames import eyes_from_config  # noqa: E402
from camkit.runs import Run  # noqa: E402
from prove_run import held_value, to_shooting  # noqa: E402
from proving import prereq  # noqa: E402
from proving.base import wait_lock  # noqa: E402
from runner import (add_allow_argument, add_scan_argument, allowed_or_exit, load_scan,  # noqa: E402
                    prover_session, recorded_mode, scan_dir, write_json)

RUN = "kit2_dispmode"
DEFAULT_RECORD = "global:0x04e5"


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


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description="Step through shooting-screen DISP modes via guarded Display presses.")
    ap.add_argument("--max-steps", type=int, default=12, help="maximum DISP presses before stopping (default 12)")
    ap.add_argument("--record", default=DEFAULT_RECORD, help=f"record key tracking DISP mode (default {DEFAULT_RECORD})")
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
    hdmi = eyes_from_config(run)
    steps: list[dict] = []
    with prover_session(run, hdmi, may_open=set(a.allow)) as s:
        base = prereq.apply_sets(s.cam, s.link, hdmi, cycle, model, s.start, sets, mode=set_mode) if sets else s.start
        to_shooting(s.link, hdmi, "shooting screen before DISP cycle")
        v0 = _read_rec(base, a.record)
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
            val = _read_rec(dl, a.record)
            steps.append({"step": step_idx, "value": val, "dat": dl.name, "frame": frame.path.name})
            if val == v0:
                break
    summary = analyze_disp_cycle(steps, record=a.record)
    summary.update({"t": round(time.time(), 3), "context": context})
    write_json(run.dir / "dispmode.json", summary, indent=1)
    print(f"dispmode {a.record}: values={summary['values_in_order']}, wrapped={summary['wrapped']}", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

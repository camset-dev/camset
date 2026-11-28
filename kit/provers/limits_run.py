"""Probe coupled low/high box constraints (for example ISO AUTO Min/Max or Frame Rate pairs)."""
import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.path.insert(1, str(Path(__file__).resolve().parent))
from camkit import camset, safety  # noqa: E402
from camkit.frames import eyes_from_config  # noqa: E402
from camkit.runs import Run  # noqa: E402
import boxes_run  # noqa: E402
from proving import prereq  # noqa: E402
from runner import (add_allow_argument, add_scan_argument, allowed_or_exit, load_scan,  # noqa: E402
                    prover_session, recorded_mode, scan_dir, write_json)

RUN = "kit2_limits"


def judge_limit_pair(low_vals: list[str], high_vals: list[str], low_probe: dict, high_probe: dict) -> dict:
    """Judge whether low/high boxes push each other when one crosses the other."""
    high_before = low_probe.get("high_before")
    high_after = low_probe.get("high_after")
    low_before = high_probe.get("low_before")
    low_after = high_probe.get("low_after")
    low_pushes_high = high_before is not None and high_after is not None and str(high_after) != str(high_before)
    high_pushes_low = low_before is not None and low_after is not None and str(low_after) != str(low_before)
    records = sorted(set(low_probe.get("records_changed") or ()) | set(high_probe.get("records_changed") or ()))
    return {
        "enforced": bool(low_pushes_high or high_pushes_low),
        "low_pushes_high": low_pushes_high,
        "high_pushes_low": high_pushes_low,
        "low_values": list(low_vals),
        "high_values": list(high_vals),
        "records": records,
        "low_probe": low_probe,
        "high_probe": high_probe,
    }


def _read_other_after(cam, link, cycle, model, path, box_idx: int) -> str:
    boxes_run.open_row(cam, cycle, model, path)
    boxes_run.to_box(cam, box_idx)
    val = boxes_run.read_box(cam, box_idx, row=path[-1])
    boxes_run.close_screen(cam, link)
    return val


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description="Test whether a coupled pair of low/high boxes pushes each other's limits.")
    ap.add_argument("--row", required=True, help="the row's path, ' > ' between submenus")
    ap.add_argument("--boxes", required=True, help="low box name, high box name (comma-separated)")
    ap.add_argument("--layout", choices=sorted(boxes_run.LAYOUTS), default="framerate")
    ap.add_argument("--rights", type=int, default=1)
    ap.add_argument("--context", default=None)
    ap.add_argument("--run", default=RUN)
    add_scan_argument(ap)
    prereq.add_set_argument(ap)
    add_allow_argument(ap)
    a = ap.parse_args(argv)
    path = [x.strip() for x in a.row.split(" > ") if x.strip()]
    names = [x.strip() for x in a.boxes.split(",")]
    if len(names) != 2 or not all(path):
        ap.error("--row and two comma-separated --boxes are required")
    for part in path:
        if safety.identity_row(part):
            sys.exit(f"--row {a.row!r}: {safety.identity_row(part)}")
    why = safety.path_refused(path, allowed=a.allow)
    if why:
        sys.exit(f"--row {a.row!r}: never-open ({why}); --allow with its label is the owner's word for it")
    sets = prereq.parse_sets(a.set, a.allow)
    if a.allow:
        allowed_or_exit(a.allow)
    context = prereq.format_context(sets, a.context)
    boxes_run.BOXES, boxes_run.RIGHTS = boxes_run.LAYOUTS[a.layout], a.rights
    cycle, model = load_scan(a.scan)
    set_mode = (recorded_mode(scan_dir(a.scan)) or "Stills") if sets else "Stills"
    run = Run(a.run)
    hdmi = eyes_from_config(run)
    with prover_session(run, hdmi, may_open=set(a.allow)) as s:
        base = prereq.apply_sets(s.cam, s.link, hdmi, cycle, model, s.start, sets, mode=set_mode) if sets else s.start
        base_cs = camset.read(base)
        low_vals, low_held = boxes_run.look(s.cam, s.link, cycle, model, path, 0)
        high_vals, high_held = boxes_run.look(s.cam, s.link, cycle, model, path, 1)
        mid_low = min(max(0, len(low_vals) // 3), len(low_vals) - 1)
        mid_high = min(max(0, (2 * len(high_vals)) // 3), len(high_vals) - 1)
        if len(low_vals) >= 2 and len(high_vals) >= 2:
            boxes_run.choose(s.cam, s.link, hdmi, cycle, model, path, 1, high_vals, mid_high, names)
            high_before = _read_other_after(s.cam, s.link, cycle, model, path, 1)
            low_dat = boxes_run.choose(s.cam, s.link, hdmi, cycle, model, path, 0, low_vals, len(low_vals) - 1, names)["dat"]
            high_after = _read_other_after(s.cam, s.link, cycle, model, path, 1)
            low_probe = {
                "set_low": low_vals[-1],
                "high_before": high_before,
                "high_after": high_after,
                "records_changed": sorted(c.key for c in camset.diff(base_cs, camset.read(low_dat))),
            }
            boxes_run.choose(s.cam, s.link, hdmi, cycle, model, path, 0, low_vals, mid_low, names)
            low_before = _read_other_after(s.cam, s.link, cycle, model, path, 0)
            high_dat = boxes_run.choose(s.cam, s.link, hdmi, cycle, model, path, 1, high_vals, 0, names)["dat"]
            low_after = _read_other_after(s.cam, s.link, cycle, model, path, 0)
            high_probe = {
                "set_high": high_vals[0],
                "low_before": low_before,
                "low_after": low_after,
                "records_changed": sorted(c.key for c in camset.diff(base_cs, camset.read(high_dat))),
            }
        else:
            low_probe = {"set_low": low_held, "high_before": high_held, "high_after": high_held, "records_changed": []}
            high_probe = {"set_high": high_held, "low_before": low_held, "low_after": low_held, "records_changed": []}
    result = judge_limit_pair(low_vals, high_vals, low_probe, high_probe)
    result.update({"t": round(time.time(), 3), "row": path, "boxes": names, "context": context})
    write_json(run.dir / "limits.json", result, indent=1)
    print(f"limits {' > '.join(path)} ({names[0]} / {names[1]}): enforced={result['enforced']} "
          f"(low->high={result['low_pushes_high']}, high->low={result['high_pushes_low']})", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

# SPDX-License-Identifier: MIT
"""Check camera power, thermal setting, headphones, and link health before an unattended run."""
from __future__ import annotations

import argparse
import json
import os
import sys
import tempfile
from pathlib import Path
from typing import Any

_KIT_DIR = Path(__file__).resolve().parents[1]
if str(_KIT_DIR) not in sys.path:
    sys.path.insert(0, str(_KIT_DIR))

from camkit import frames, paths, statements  # noqa: E402
from camkit.link import Link, LinkError  # noqa: E402
from camkit.runs import Run  # noqa: E402
from runner import statements_scope_or_exit  # noqa: E402


def _ask_yes(prompt: str, input_fn=input) -> bool:
    try:
        ans = input_fn(prompt)
    except EOFError:
        return False
    return ans.strip().lower() in ("y", "yes")


def _check_cards_statement() -> str:
    """Return '' when the active camera has a current blank-cards statement, else an error message."""
    try:
        scope, _path = statements_scope_or_exit("preflight.py")
    except SystemExit as e:
        return str(e)
    return statements.cards_refused(scope)


def evaluate_preflight(
    status: dict[str, Any],
    *,
    transport: str = "",
    eyes: str = "",
    timing_calibrated: bool | None = None,
    high_temp: bool = False,
    keep_standard_temp: bool = False,
    allow_battery: bool = False,
    allow_audio: bool = False,
    headphones: bool = False,
    require_cards: bool = False,
    yes: bool = False,
    interactive: bool = False,
    input_fn=input,
    cards_checker=None,
) -> dict[str, Any]:
    """Evaluate camera readiness for an unattended session and return a structured report."""
    blockers: list[str] = []
    warnings: list[str] = []
    notes: list[str] = []

    heat = status.get("overheating")
    if heat == "Overheating":
        blockers.append("camera reports Overheating; let the body cool before starting an unattended run")
    elif heat == "PreOverheating":
        warnings.append("camera reports PreOverheating; ensure ventilation and avoid long Movie runs")

    ext = status.get("external_power")
    chg = status.get("charging")
    pct = status.get("battery_pct")
    if ext is False:
        if allow_battery:
            warnings.append("running on battery only (--allow-battery); long unattended runs drain quickly")
        elif interactive and not yes and _ask_yes(
            f"Camera is on battery ({pct if pct is not None else '?'}%) without external power. "
            "Plug in mains/USB-PD power, or type 'yes' to run on battery anyway [y/N]: ",
            input_fn=input_fn,
        ):
            warnings.append("owner confirmed running on battery without external power")
        else:
            blockers.append(
                "camera is running on battery without external/charging power; plug in charging/mains power "
                "or pass --allow-battery"
            )
    elif ext is True:
        notes.append("external power / USB charging active" if chg else "external power active (DC coupler / USB supply)")
    else:
        if pct is not None and pct < 20 and not allow_battery:
            blockers.append(f"battery is low ({pct}%) and external power is unconfirmed")
        else:
            warnings.append("external power status not reported by camera; confirm mains/USB charger is connected")

    temp = status.get("auto_power_off_temp")
    if temp == "High":
        if high_temp or yes:
            notes.append("Auto Power OFF Temp. is High (higher temperature threshold confirmed)")
        elif interactive and _ask_yes(
            "Camera Auto Power OFF Temp. is set to High (higher body temperature allowed in Movie/long runs). "
            "Confirm higher temperature usage? [y/N]: ",
            input_fn=input_fn,
        ):
            notes.append("owner confirmed High Auto Power OFF Temp. usage")
        else:
            blockers.append(
                "Auto Power OFF Temp. is High; confirm higher temperature usage with --high-temp (or --yes)"
            )
    elif temp == "Standard":
        if keep_standard_temp or yes:
            warnings.append("Auto Power OFF Temp. is Standard (--keep-standard-temp); camera may shut off earlier when warm")
        elif high_temp:
            warnings.append(
                "owner passed --high-temp, though camera currently reports Auto Power OFF Temp. = Standard "
                "(recommended for Movie runs: change to High in Setup > Power Setting Option)"
            )
        elif interactive and _ask_yes(
            "Camera Auto Power OFF Temp. is Standard (Movie/unattended runs can hit thermal shutoff early). "
            "Type 'yes' after changing it to High (or to continue on Standard) [y/N]: ",
            input_fn=input_fn,
        ):
            notes.append("owner confirmed temperature setting at Standard")
        else:
            blockers.append(
                "Auto Power OFF Temp. is Standard; set it to High on the camera for long/Movie runs and pass "
                "--high-temp, or pass --keep-standard-temp"
            )

    if allow_audio or headphones:
        if headphones:
            notes.append("audio tests enabled: headphones confirmed")
        elif interactive and _ask_yes(
            "Audio settings will be tested remotely. Confirm headphones are plugged in so the camera makes "
            "no unexpected sounds [y/N]: ",
            input_fn=input_fn,
        ):
            notes.append("audio tests enabled: owner confirmed headphones are plugged in")
        else:
            blockers.append("audio tests requested (--allow-audio); plug in headphones and pass --headphones")

    if require_cards:
        err = (cards_checker or _check_cards_statement)()
        if err:
            blockers.append(f"cards check failed: {err}")
        else:
            notes.append("blank-cards owner statement present")

    active_eyes = eyes or os.environ.get("CAMSET_EYES") or frames.eyes_default()
    timing_profile = frames.timing_profile_name(active_eyes, transport)
    timing_error = False
    stale_reason = None
    if timing_calibrated is None:
        try:
            timing_calibrated = frames.timing_calibrated(active_eyes, transport)
            stale_reason = frames.timing_stale_reason(active_eyes, transport)
        except ValueError as e:
            blockers.append(f"invalid timing config: {e}")
            timing_calibrated = False
            timing_error = True
    if timing_calibrated:
        notes.append(f"PC timing calibrated ({timing_profile})")
    elif not timing_error:
        if stale_reason:
            warnings.append(
                f"PC timing for {timing_profile!r} is stale ({stale_reason}); "
                "re-run kit/tools/settle_probe.py calibrate --write (unattended.py schedules it automatically)"
            )
        else:
            warnings.append(
                f"PC timing for {timing_profile!r} is not yet calibrated in private/config.json "
                "(run kit/tools/settle_probe.py calibrate --write before page_scan; unattended.py schedules it automatically)"
            )

    return {
        "ready": not blockers,
        "transport": transport or "unknown",
        "timing_profile": timing_profile,
        "timing_calibrated": bool(timing_calibrated),
        "power_thermal": status,
        "blockers": blockers,
        "warnings": warnings,
        "notes": notes,
    }


def format_summary(report: dict[str, Any]) -> str:
    """Format a plain-English readiness summary for terminal output."""
    st = report["power_thermal"]
    pct = f"{st['battery_pct']}%" if st.get("battery_pct") is not None else "unknown"
    ext = st.get("external_power")
    pwr = "charging/external" if ext is True else ("battery-only" if ext is False else "unconfirmed")
    lines = [
        f"Preflight ({report['transport']}): power={pwr}, battery={pct}, "
        f"auto_off_temp={st.get('auto_power_off_temp') or 'unknown'}, overheating={st.get('overheating') or 'unknown'}",
    ]
    for n in report["notes"]:
        lines.append(f"  OK: {n}")
    for w in report["warnings"]:
        lines.append(f"  WARN: {w}")
    for b in report["blockers"]:
        lines.append(f"  BLOCKED: {b}")
    lines.append("Result: READY" if report["ready"] else "Result: NOT READY (resolve blockers above)")
    return "\n".join(lines)


def build_parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(description="Verify camera charging, temperature setting, and headphones before unattended runs.")
    ap.add_argument("--camera", default=None, help="camera key (<model>_fw<fw>)")
    ap.add_argument("--run", default="kit2_preflight", help="run folder name under runs/<camera>/")
    ap.add_argument("--high-temp", action="store_true", help="confirm High Auto Power OFF Temp. usage for long/Movie runs")
    ap.add_argument("--keep-standard-temp", action="store_true", help="allow running while Auto Power OFF Temp. is Standard")
    ap.add_argument("--allow-battery", action="store_true", help="allow running on battery without external power")
    ap.add_argument("--allow-audio", action="store_true", help="require headphones confirmation for remote audio tests")
    ap.add_argument("--headphones", action="store_true", help="confirm headphones are plugged into the camera")
    ap.add_argument("--require-cards", action="store_true", help="also require a current blank-cards owner statement")
    ap.add_argument("--yes", action="store_true",
                    help="non-interactive confirmation for Auto Power OFF Temp. only; never bypasses low-battery or headphones")
    ap.add_argument("--json", action="store_true", help="print JSON readiness report")
    return ap


def main(argv: list[str] | None = None, *, link_class=Link, input_fn=input, isatty_fn=None) -> int:
    ap = build_parser()
    a = ap.parse_args(argv)
    run = None
    try:
        run_root = paths.run_root(a.camera)
        run = Run(a.run, root=run_root)
    except paths.NoCamera:
        if a.camera is not None:
            raise
    tty = (sys.stdin.isatty() and sys.stdout.isatty()) if isatty_fn is None else bool(isatty_fn())
    try:
        if run is not None:
            with link_class(run) as link:
                status = link.power_thermal_status()
                transport = getattr(link, "connection", "") or ("usb" if "--usb" in getattr(link, "args", ()) else "network")
        else:
            with tempfile.TemporaryDirectory(prefix="camset-preflight-") as tmp:
                first = Run(a.run, root=Path(tmp))
                with link_class(first) as link:
                    cam = None
                    if hasattr(link, "props"):
                        props = {p["name"]: p for p in link.props()}
                        model = str(props.get("ModelName", {}).get("text") or "")
                        fw = str(props.get("SoftwareVersion", {}).get("text") or "")
                        candidate = paths.key(model, fw)
                        if paths.KEY.match(candidate):
                            cam = candidate
                    if cam:
                        real_run = Run(a.run, root=paths.run_root(cam))
                        ev_src = first.dir / "events.jsonl"
                        if ev_src.exists():
                            with open(real_run.dir / "events.jsonl", "a", encoding="utf-8", newline="\n") as f:
                                f.write(ev_src.read_text(encoding="utf-8"))
                        if hasattr(link, "use_run"):
                            link.use_run(real_run)
                    status = link.power_thermal_status()
                    transport = getattr(link, "connection", "") or (
                        "usb" if "--usb" in getattr(link, "args", ()) else "network"
                    )
    except LinkError as e:
        print(f"preflight: could not reach camera: {e}", flush=True)
        return 1
    report = evaluate_preflight(
        status,
        transport=transport,
        high_temp=a.high_temp,
        keep_standard_temp=a.keep_standard_temp,
        allow_battery=a.allow_battery,
        allow_audio=a.allow_audio,
        headphones=a.headphones,
        require_cards=a.require_cards,
        yes=a.yes,
        interactive=tty,
        input_fn=input_fn,
    )
    if a.json:
        print(json.dumps(report, indent=2), flush=True)
    else:
        print(format_summary(report), flush=True)
    return 0 if report["ready"] else 1


if __name__ == "__main__":
    raise SystemExit(main())

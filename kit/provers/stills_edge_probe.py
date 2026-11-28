# SPDX-License-Identifier: MIT
"""Stills edge-case probe: test Enlarge Menu Scrn = On overwrite behavior against occupied Custom Button 2."""
from __future__ import annotations

import argparse
import re
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.path.insert(1, str(Path(__file__).resolve().parent))

from camkit import camset, live, safety  # noqa: E402
from camkit.frames import eyes_from_config  # noqa: E402
from camkit.runs import MAIN_RUN, Run, mark_proof_run  # noqa: E402
import filter_run  # noqa: E402
from mode_switch import find, open_menu  # noqa: E402
from prove_run import Failed, after_download, bar_text, held_value, info_notice_ok, to_shooting  # noqa: E402
from runner import (LATEST_SCAN, add_allow_argument, add_in_argument,  # noqa: E402
                    add_scan_argument, allowed_or_exit, changes_of, in_mode, load_scan,
                    prover_session, write_json)

RUN = "kit2_stills_edge"
SNAPSHOT_KEYS = (
    "global:0x1465",
    "global:0x0410",
    "global:0x042a",
    "global:0x047a",
    *(f"set{i}:0x023c" for i in range(1, 12)),
)
AFTER_KEYS = ("global:0x1465", "global:0x0410", "global:0x042a", "global:0x047a")


def _snapshot(cs, keys: tuple[str, ...] = SNAPSHOT_KEYS) -> dict[str, object]:
    return {key: held_value(cs, key) for key in keys}


def _letters(label: str) -> str:
    return re.sub(r"[^a-z]", "", safety.plain(label))


def _open_enlarge_menu_scrn(cam, cycle, model) -> None:
    open_menu(cam)
    find(cam, cycle, model, "Enlarge Screen")
    lit = live.lit_text(cam.frame.image, cam.frame.path) or ""
    lit_letters = _letters(lit)
    if "screenreader" in lit_letters or "enlargescreen" not in lit_letters:
        raise Failed(f"unexpected lit row {lit!r} before Right ({cam.frame.path.name})")
    cam.press("right")
    sub_kind = cam.read().kind
    row0 = bar_text(cam)
    if sub_kind not in ("menu", "submenu") or "enlargemenu" not in _letters(row0):
        raise Failed(f"expected Enlarge Menu Scrn row 0, got {sub_kind} {row0!r} ({cam.frame.path.name})")
    cam.press("right")
    kind = cam.read().kind
    full_text = live.text_of(cam)
    if kind not in ("list", "sidelist", "unknown") or (
        kind == "unknown"
        and ("enlargemenu" not in _letters(full_text) or "off" not in safety.plain(full_text))
    ):
        raise Failed(f"expected Enlarge Menu Scrn chooser, got {kind} ({cam.frame.path.name})")


def _choose_on(cam) -> tuple[str, str, str, str]:
    lit = ""
    for _ in range(4):
        lit = (bar_text(cam) if cam.read().kind in ("list", "sidelist")
               else live.lit_text(cam.frame.image, cam.frame.path)) or ""
        plain = safety.plain(lit)
        if re.search(r"\bon\b", plain) and "off" not in plain:
            break
        cam.press("down")
    else:
        raise Failed(f"Enlarge Menu Scrn: 'On' did not appear ({lit!r}, {cam.frame.path.name})")
    selected_label = lit.strip()
    live.press(cam, "enter", answer="Enlarge Screen > Enlarge Menu Scrn")
    kind = cam.read().kind
    frame = cam.frame.path.name
    text = live.text_of(cam)
    if kind == "notice":
        cam.press("menu")
    elif kind in ("table", "unknown") and re.search(r"\bOK\b", text):
        info_notice_ok(cam, "Enlarge Menu Scrn", kinds=("table", "unknown"), words=False)
    elif kind in ("buttons", "dialog"):
        cam.press("menu")
    return selected_label, kind, frame, text


def run_probe(scan_name: str, in_mode_name: str, run: Run, say) -> dict[str, object]:
    cycle, model = load_scan(in_mode(scan_name, in_mode_name))
    hdmi = eyes_from_config(run)
    report: dict[str, object] = {}
    with prover_session(
        run, hdmi, may_open={"Accessibility", "Enlarge Screen"}, end_why="stills edge probe finished"
    ) as s:
        start_cs = camset.read(s.start)
        baseline = _snapshot(start_cs)
        _open_enlarge_menu_scrn(s.cam, cycle, model)
        selected_label, post_kind, post_frame, post_text = _choose_on(s.cam)
        to_shooting(s.link, s.cam.hdmi, "shooting screen before after_enlarge download")
        after_path = filter_run.download(s.link, "after_enlarge", say)
        done = time.monotonic()
        after_cs = camset.read(after_path)
        changes = changes_of(camset.diff(start_cs, after_cs))
        report = {
            "run": run.dir.name,
            "start_file": s.start.name,
            "after_file": after_path.name,
            "selected_label": selected_label,
            "baseline": baseline,
            "after_values": _snapshot(after_cs, AFTER_KEYS),
            "post_enter": {
                "kind": post_kind,
                "frame": post_frame,
                "text": post_text,
                "prompted_dialog": post_kind in ("buttons", "dialog"),
            },
            "changes": changes,
            "custom_button2_overwritten": any(
                c["key"] == "global:0x0410" and c["after"] == 2547 for c in changes
            ),
            "assigned_2547_keys": [c["key"] for c in changes if c["after"] == 2547],
        }
        write_json(run.dir / "edge_report.json", report, indent=2)
        after_download(s.cam, done)
    return report


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="Probe Enlarge Screen = On custom-key overwrite behavior.")
    add_scan_argument(ap, default=LATEST_SCAN, mode="Stills")
    add_in_argument(ap)
    ap.add_argument("--run", default=RUN)
    add_allow_argument(ap)
    a = ap.parse_args(argv)
    allowed_or_exit(a.allow)
    if safety.plain("Enlarge Screen") not in {safety.plain(x) for x in a.allow}:
        sys.exit('--allow "Enlarge Screen" is required to run stills_edge_probe')
    run = Run(a.run)
    if mark_proof_run(run.dir, f"kit/provers/stills_edge_probe.py --run {run.dir.name}"):
        print(f"{run.dir.name} marked as a proof run alongside {MAIN_RUN}", flush=True)
    run_probe(a.scan, a.in_mode, run, lambda m: print(m, flush=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

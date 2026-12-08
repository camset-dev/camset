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

from camkit import camset, live, not_by_file, safety  # noqa: E402
from camkit.frames import eyes_from_config  # noqa: E402
from camkit.runs import MAIN_RUN, Run, mark_proof_run  # noqa: E402
import filter_run  # noqa: E402
from mode_switch import find, open_menu  # noqa: E402
from prove_run import Failed, after_download, bar_text, held_value, info_notice_ok, to_shooting  # noqa: E402
from runner import (LATEST_SCAN, add_allow_argument, add_in_argument,  # noqa: E402
                    add_scan_argument, allowed_or_exit, changes_of, definition, in_mode, load_scan,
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


def _probe_config(doc: dict | None, model: str | None) -> dict[str, object]:
    """Resolve Enlarge Screen / Custom Button keys and Enlarge function code for `model` from `doc`."""
    settings = (doc or {}).get("settings") or ()
    is_a1ii = model is None or str(model).startswith("ILCE-1M2")
    enlarge_key = next(
        (s["key"] for s in settings if s.get("key", "").startswith("global:") and (
            s.get("row") == ["Enlarge Screen", "Enlarge Menu Scrn"] or s.get("name") == "Enlarge Menu Scrn"
        )),
        "global:0x1465" if is_a1ii else None,
    )
    c2_setting = next(
        (s for s in settings if s.get("key", "").startswith("global:")
         and "custom button 2" in str(s.get("name") or "").lower()
         and any("custom key" in str(x).lower() for x in (s.get("row") or ()))),
        None,
    )
    c2_key = c2_setting["key"] if c2_setting else ("global:0x0410" if is_a1ii else None)
    enlarge_code = next(
        (v for v, lab in ((c2_setting or {}).get("values") or ()) if "enlargescreen" in safety.plain(str(lab))),
        2547 if is_a1ii else None,
    )
    if is_a1ii and not c2_setting and not enlarge_key:
        after_keys = AFTER_KEYS
        snap_keys = SNAPSHOT_KEYS
    else:
        custom_keys = [
            s["key"] for s in settings
            if s.get("key", "").startswith("global:")
            and "[" not in s["key"]
            and "custom button" in str(s.get("name") or "").lower()
            and any("custom key" in str(x).lower() for x in (s.get("row") or ()))
        ]
        after_keys = tuple(dict.fromkeys([k for k in (enlarge_key, c2_key, *custom_keys[:4]) if k]))
        if is_a1ii and not after_keys:
            after_keys = AFTER_KEYS
        filled_rid, _ = not_by_file.filled_mark(model or "")
        secs = not_by_file.memory_sections(model or "")
        mem_keys = (
            tuple(f"set{i}:0x{filled_rid:04x}" for i in secs)
            if (filled_rid is not None and secs)
            else (tuple(f"set{i}:0x023c" for i in range(1, 12)) if is_a1ii else ())
        )
        snap_keys = after_keys + mem_keys
    return {
        "enlarge_key": enlarge_key,
        "c2_key": c2_key,
        "enlarge_code": enlarge_code,
        "after_keys": after_keys,
        "snapshot_keys": snap_keys,
    }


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
    doc = definition(run)
    model_name = doc.get("model") or (run.root.name.split("_fw")[0] if "_fw" in run.root.name else None)
    cfg = _probe_config(doc, model_name)
    report: dict[str, object] = {}
    with prover_session(
        run, hdmi, may_open={"Accessibility", "Enlarge Screen"}, end_why="stills edge probe finished"
    ) as s:
        start_cs = camset.read(s.start)
        baseline = _snapshot(start_cs, cfg["snapshot_keys"])
        _open_enlarge_menu_scrn(s.cam, cycle, model)
        selected_label, post_kind, post_frame, post_text = _choose_on(s.cam)
        to_shooting(s.link, s.cam.hdmi, "shooting screen before after_enlarge download")
        after_path = filter_run.download(s.link, "after_enlarge", say)
        done = time.monotonic()
        after_cs = camset.read(after_path)
        changes = changes_of(camset.diff(start_cs, after_cs))
        c2_key, code = cfg["c2_key"], cfg["enlarge_code"]
        c2_overwritten = (
            any(c["key"] == c2_key and c["after"] == code for c in changes)
            if (c2_key and code is not None)
            else False
        )
        assigned_keys = [c["key"] for c in changes if code is not None and c["after"] == code]
        report = {
            "run": run.dir.name,
            "start_file": s.start.name,
            "after_file": after_path.name,
            "selected_label": selected_label,
            "baseline": baseline,
            "after_values": _snapshot(after_cs, cfg["after_keys"]),
            "post_enter": {
                "kind": post_kind,
                "frame": post_frame,
                "text": post_text,
                "prompted_dialog": post_kind in ("buttons", "dialog"),
            },
            "changes": changes,
            "custom_button2_overwritten": c2_overwritten,
            "assigned_2547_keys": assigned_keys,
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

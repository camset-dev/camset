"""Prove Reg. Flash Shooting Set's inner settings: Shutter Speed Range and ISO.

    .venv/bin/python -u kit/provers/flashreg_run.py --scan kit2_page_scan_hdmi --look
    .venv/bin/python -u kit/provers/flashreg_run.py --scan kit2_page_scan_hdmi [--parts iso,iso-min,iso-max,ss-min,ss-max]

Reg. Flash Shooting Set opens a 2-row checklist (Shutter Speed Range, ISO) over OK:
  - Right on row 0 (or row 1 after Down) moves from the tick box onto the label/value cell; Enter opens its sub-screen.
  - Shutter Speed Range is a `fields` screen with Minimum Speed (`SS_BOXES[0]`) and Maximum Speed (`SS_BOXES[1]`),
    Left/Right between boxes and Up/Down through each box's values; Enter returns to the checklist.
  - ISO is a `dialog` with a left carousel (`ISO AUTO`, `ISO 50`, ...) and, while on `ISO AUTO`, two bottom boxes
    (`ISO AUTO Minimum`, `ISO AUTO Maximum`) reached by pressing Right once or twice; Enter returns to the checklist.
  - Down onto OK on the checklist and Enter commits all changes to the camera menu and records the setting in CAMSET.

Because Minimum/Maximum pairs push each other when crossed, `ss-min` first sets `Maximum Speed` to its fastest numeric
speed before proving `Minimum Speed`, `ss-max` sets `Minimum Speed` to its slowest numeric speed, `iso-min` sets
`ISO AUTO Maximum` to its highest numeric ISO, and `iso-max` sets `ISO AUTO Minimum` to its lowest numeric ISO. Each
part proves all other options against that committed base, then returns to the base's held value last (`final: true`,
0 changes) inside its own tracked `attempt` (`attempts.jsonl`). Unexpected partner moves are recorded in `moved_other`
and restored through the menu before continuing.

With `--look`, every selected part is walked read-only and exited via MENU without committing OK (`0` diffs checked).
"""
import argparse
import functools
import json
import re
import sys
import time
import uuid
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import camset, match, ocr, safety, screen  # noqa: E402
from camkit.frames import eyes_from_config  # noqa: E402
from camkit.link import StopRequested  # noqa: E402
from camkit.runs import Run  # noqa: E402
from crawl_run import go_to  # noqa: E402
from prove_run import Failed, option_key, to_shooting, vlm_option  # noqa: E402
from proving.base import finish_attempt, wait_lock  # noqa: E402
from proving.screens import ask_box_value, frame_lines, later, settled  # noqa: E402
from runner import (EXIT_INCOMPLETE, EXIT_REFUSED, add_allow_argument, add_scan_argument, allowed_or_exit,  # noqa: E402
                    changes_of, close_screen, load_scan, menu_from_shooting, proofs_file, prover_session, scan_position)

ROW = "Reg. Flash Shooting Set"
DEFAULT_RUN = "kit2_pass2"
PARTS = ("iso", "iso-min", "iso-max", "ss-min", "ss-max")

# Checklist layout (640x480 HDMI/OSD frame, measured on ILCE-7M5_fw2.00 kit2_flashreg_prove shots)
TITLE_BOX = (0, 0, 640, 56)
TICK_BOXES = [(18, 73, 70, 120), (18, 125, 70, 172)]
ROW_BARS = [(75, 73, 450, 120), (75, 125, 450, 172)]
OK_BOX = (415, 352, 618, 408)

# Sub-screen 0: Shutter Speed Range (`fields`)
SS_BOXES = [(74, 240, 314, 302), (326, 240, 568, 302)]
SS_NAMES = ("Minimum Speed", "Maximum Speed")

# Sub-screen 1: ISO (`dialog` carousel + bottom boxes under ISO AUTO)
ISO_TITLE_BOX = (115, 0, 320, 56)
ISO_OPT_TITLE = (115, 62, 540, 115)
ISO_HEADER_BOX = (150, 285, 580, 335)
ISO_BOXES = [(134, 353, 370, 398), (385, 353, 621, 398)]
ISO_BOX_NAMES = ("ISO AUTO Minimum", "ISO AUTO Maximum")

LOOKALIKE = str.maketrans("рРоОкКсС", "pPoOkKcC")
ARROW_SIGNS = "^˄˅∧∨⌃⌄↑↓▲▼△▽"
ARROW_LETTERS = "vVAΛ"
FRESH = 3
MAX_WALK = 95


def orange_mean(cam, box: tuple[int, int, int, int]) -> float:
    x0, y0, x1, y1 = box
    return float(screen._orange(cam.frame.image)[y0:y1, x0:x1].mean())


def lines(cam):
    return frame_lines(cam)


def _crop_text(cam, box: tuple[int, int, int, int]) -> str:
    f = getattr(cam, "frame", None)
    path = getattr(f, "path", None)
    if not (path and Path(path).exists()):
        return ""
    img = getattr(f, "image", None)
    if img is None:
        from PIL import Image
        import numpy as np
        img = np.asarray(Image.open(path).convert("RGB"))
    return ocr.read_crop(img, box).translate(LOOKALIKE)


def norm_value(raw: str) -> str:
    """Normalize OCR/VLM readings for shutter speed, ISO, and Flash Shooting specials."""
    t = str(raw or "").translate(LOOKALIKE)
    t = t.replace("“", '"').replace("”", '"').replace("″", '"').replace("''", '"').replace("’", "'")
    t = re.sub(r"\s+", " ", t).strip()
    t = re.sub(rf"^[{re.escape(ARROW_SIGNS)}]+\s*", "", t)
    t = re.sub(rf"\s*[{re.escape(ARROW_SIGNS)}]+$", "", t).strip()
    if not t:
        return ""
    if re.match(r"^ISO\s*AUTO\b", t, re.I):
        return "ISO AUTO"
    m = re.match(r"^(?:[Il1]?SO|5O|S0)\s*(\d+)$", t, re.I)
    if m:
        return f"ISO {m.group(1)}"
    m = re.match(r"^ISO(\d+)$", t, re.I)
    if m:
        return f"ISO {m.group(1)}"
    t = re.sub(r"\b(\d+)\s*/\s*(\d+)\b", r"\1/\2", t)
    t = re.sub(r'(\d+)\s*"\s*(\d+)\b', r'\1"\2', t)
    t = re.sub(r'(\d+)\s+"$', r'\1"', t)
    if re.fullmatch(r"follow\s*no\s*flash", t, re.I):
        return "Follow no flash"
    if re.fullmatch(r"sync\s*speed", t, re.I):
        return "Sync Speed"
    if re.fullmatch(r"x\s*sync", t, re.I):
        return "Xsync"
    return t


def compact_key(label: str) -> str:
    return re.sub(r"[^a-z0-9\"/]+", "", norm_value(label).lower())


def iso_number(label: str) -> int | None:
    m = re.fullmatch(r"ISO\s+(\d+)", norm_value(label), re.I)
    return int(m.group(1)) if m else None


def shutter_seconds(label: str) -> float | None:
    """Numeric exposure duration in seconds for a shutter speed label, or None for Sync Speed / Xsync."""
    v = norm_value(label)
    if not v or "sync" in v.lower():
        return None
    if m := re.fullmatch(r"(\d+)/(\d+)", v):
        den = int(m.group(2))
        return int(m.group(1)) / den if den else None
    if m := re.fullmatch(r'(\d+)"(\d+)', v):
        return int(m.group(1)) + int(m.group(2)) / 10.0
    if m := re.fullmatch(r'(\d+(?:\.\d+)?)"', v):
        return float(m.group(1))
    return None


def pick_base_target(vals: list[str], mode: str, kind: str) -> str | None:
    """Choose the non-pushing extreme option (`max` or `min`) from discovered `vals`."""
    if kind == "ss":
        cands = [(shutter_seconds(v), v) for v in vals]
        nums = [(s, v) for s, v in cands if s is not None and s > 0]
        if not nums:
            return None
        # Shortest time = fastest speed; longest time = slowest speed
        return min(nums, key=lambda x: x[0])[1] if mode == "max" else max(nums, key=lambda x: x[0])[1]
    if kind == "iso":
        nums = [(iso_number(v), v) for v in vals]
        nums = [(n, v) for n, v in nums if n is not None]
        if not nums:
            return None
        return max(nums, key=lambda x: x[0])[1] if mode == "max" else min(nums, key=lambda x: x[0])[1]
    return None


def sample_indices(vals: list[str], held_idx: int, sample: int) -> list[int]:
    """Order indices to prove: all other targets (sampled if `sample > 0`) followed by `held_idx` last."""
    n = len(vals)
    others = [i for i in range(n) if i != held_idx]
    if sample <= 0 or sample >= len(others):
        return others + [held_idx]
    keep = {0, n - 1, max(0, held_idx - 1), min(n - 1, held_idx + 1)}
    step = max(1, (n - 1) // max(1, sample - 1))
    for i in range(0, n, step):
        if len(keep) >= sample + 1:
            break
        keep.add(i)
    keep.discard(held_idx)
    return sorted(keep) + [held_idx]


def ocr_box_text(cam, box: tuple[int, int, int, int]) -> str:
    """Read box text using full-frame OCR and crop fallback, normalized via norm_value."""
    return norm_value(ocr.text_in(lines(cam), box)) or norm_value(_crop_text(cam, box))


def read_box_text(cam, box: tuple[int, int, int, int], b: int | None = None, vals=None, row: str = "") -> str:
    """Read a highlighted box using OCR (and crop fallback), retrying fresh frames if arrow glyphs adhere,
    and asking the second reader (`box_reading`) before failing if OCR returns nothing."""
    raw = ""
    for k in range(FRESH + 1):
        t = ocr_box_text(cam, box)
        raw = t
        if vals and t in vals:
            return t
        if vals:
            marks = ARROW_SIGNS + ARROW_LETTERS
            cuts = [t[a:len(t) - z] for a in (0, 1) for z in (0, 1)
                    if (a or z) and (not a or t[:1] in marks) and (not z or t[-1:] in marks) and len(t) > a + z]
            hits = [c for c in dict.fromkeys(cuts) if c in vals]
            if len(hits) == 1:
                return hits[0]
        if t and not (t[0] in ARROW_SIGNS or t[-1] in ARROW_SIGNS):
            return t
        if k < FRESH and hasattr(cam, "refresh"):
            cam.refresh("reread")
        else:
            break
    if not raw:
        if b is not None:
            v = box_reading(cam, b)
            if v:
                return v
        return ""
    if b is not None and (raw[0] in ARROW_SIGNS or raw[-1] in ARROW_SIGNS):
        cleaned = norm_value(raw.strip(ARROW_SIGNS))
        second = box_reading(cam, b)
        if cleaned and second and match.same(cleaned, second):
            return cleaned
    if vals:
        raise Failed(f"{row}: read {raw!r}, not one of its values")
    return raw


def box_reading(cam, b: int) -> str:
    """Second reader's reading of lit box `b` (0=left, 1=right) via screens.ask_box_value."""
    try:
        ans = ask_box_value(cam.frame.path.read_bytes(), "left" if b == 0 else "right", timeout=25)
    except Exception:
        return ""
    val = ans.get("value") if isinstance(ans, dict) else None
    return norm_value(val) if isinstance(val, str) and val.strip() else ""


def active_ss_box(cam) -> int | None:
    if cam.read().kind != "fields":
        return None
    means = [orange_mean(cam, b) for b in SS_BOXES]
    best = max(range(2), key=lambda i: means[i])
    return best if means[best] > 0.30 else None


def active_iso_box(cam) -> int | None:
    if cam.read().kind != "dialog":
        return None
    means = [orange_mean(cam, b) for b in ISO_BOXES]
    best = max(range(2), key=lambda i: means[i])
    return best if means[best] > 0.30 else None


def ok_lit(cam) -> bool:
    if cam.read().kind != "checklist":
        return False
    return orange_mean(cam, OK_BOX) > 0.45 and "ok" in option_key(ocr.text_in(lines(cam), OK_BOX))


def open_flashreg(cam, cycle, model) -> None:
    menu_from_shooting(cam)
    j = scan_position(cam, cycle)
    if j is None or go_to(cam, cycle, model, j, ROW) is None:
        raise Failed(f"could not reach {ROW!r} by the scan")
    cam.press("right")
    title = ocr.text_in(lines(cam), TITLE_BOX)
    if cam.read().kind != "checklist" or option_key(ROW) not in option_key(title):
        raise Failed(f"Right on {ROW!r} opened {cam.read().kind} ({title!r}), not checklist")


def open_subscreen(cam, cycle, model, sub_idx: int) -> None:
    """Open Shutter Speed Range (0) or ISO (1) inside Reg. Flash Shooting Set."""
    open_flashreg(cam, cycle, model)
    s = cam.read()
    cur = s.row if s.row is not None else 0
    for _ in range(3):
        if cur == sub_idx:
            break
        cam.press("down" if sub_idx > cur else "up")
        s = cam.read()
        if s.kind != "checklist":
            raise Failed(f"stepping checklist row left checklist ({s.kind})")
        cur = s.row if s.row is not None else cur
    if orange_mean(cam, ROW_BARS[sub_idx]) < 0.40:
        cam.press("right")
    if orange_mean(cam, ROW_BARS[sub_idx]) < 0.40:
        raise Failed(f"row {sub_idx} value bar did not highlight ({cam.frame.path.name})")
    cam.press("enter")
    s = cam.read()
    if sub_idx == 0:
        title = ocr.text_in(lines(cam), TITLE_BOX)
        if s.kind != "fields" or "shutterspeedrange" not in option_key(title):
            raise Failed(f"Enter on Shutter Speed Range opened {s.kind} ({title!r})")
    else:
        title = ocr.text_in(lines(cam), ISO_TITLE_BOX)
        if s.kind != "dialog" or "iso" not in option_key(title):
            raise Failed(f"Enter on ISO opened {s.kind} ({title!r})")


def to_ss_box(cam, b: int) -> None:
    for _ in range(4):
        cur = active_ss_box(cam)
        if cur == b:
            return
        if cur is None:
            raise Failed(f"no Shutter Speed Range box active ({cam.frame.path.name})")
        cam.press("right" if b > cur else "left")
    if active_ss_box(cam) != b:
        raise Failed(f"Shutter Speed Range box {b} never became active ({cam.frame.path.name})")


def read_iso_carousel(cam) -> str:
    return norm_value(ocr.text_in(lines(cam), ISO_OPT_TITLE))


def to_iso_carousel(cam) -> None:
    for _ in range(4):
        if active_iso_box(cam) is None:
            return
        cam.press("left")
    if active_iso_box(cam) is not None:
        raise Failed(f"could not leave ISO AUTO boxes back to ISO carousel ({cam.frame.path.name})")


def ensure_iso_auto(cam) -> None:
    to_iso_carousel(cam)
    for _ in range(45):
        if read_iso_carousel(cam) == "ISO AUTO":
            return
        cam.press("up", seen_enough=True)
        if cam.read().kind != "dialog":
            raise Failed(f"stepping to ISO AUTO left ISO dialog ({cam.read().kind})")
    if read_iso_carousel(cam) != "ISO AUTO":
        raise Failed(f"could not reach ISO AUTO in ISO carousel ({cam.frame.path.name})")


def to_iso_box(cam, b: int) -> None:
    ensure_iso_auto(cam)
    for _ in range(4):
        cur = active_iso_box(cam)
        if cur == b:
            hdr = ocr.text_in(lines(cam), ISO_HEADER_BOX)
            if option_key(ISO_BOX_NAMES[b]) not in option_key(hdr):
                raise Failed(f"expected header {ISO_BOX_NAMES[b]!r}, read {hdr!r} ({cam.frame.path.name})")
            return
        cam.press("right" if (cur is None or b > cur) else "left")
    raise Failed(f"{ISO_BOX_NAMES[b]} never became active ({cam.frame.path.name})")


def commit_flashreg(cam, link, hdmi, tag: str) -> tuple[str, Path]:
    """Commit the open sub-screen (enter -> checklist), highlight OK, enter -> menu, return to shooting & download."""
    full = ocr.text_in(lines(cam), (0, 0, 640, 480))
    if safety.confirmation(full):
        raise Failed(f"sub-screen reads like confirmation ({safety.confirmation(full)}): no Enter")
    cam.press("enter")
    s = cam.read()
    title = ocr.text_in(lines(cam), TITLE_BOX)
    if s.kind != "checklist" or option_key(ROW) not in option_key(title):
        raise Failed(f"Enter in sub-screen did not return to {ROW!r} checklist ({s.kind}, {title!r})")
    for _ in range(5):
        if ok_lit(cam):
            break
        cam.press("down")
    if not ok_lit(cam):
        raise Failed(f"could not reach OK on {ROW!r} ({cam.frame.path.name})")
    full_ok = ocr.text_in(lines(cam), (0, 0, 640, 480))
    if safety.confirmation(full_ok):
        raise Failed(f"checklist reads like confirmation ({safety.confirmation(full_ok)}): no OK")
    cam.press("enter")
    row_frame = cam.frame.path.name
    to_shooting(link, hdmi, f"download after {tag}")
    dat = link.download(tag)
    wait_lock(time.monotonic(), hdmi, clock=time)
    return row_frame, dat


def walk_linear(read_fn, step_fn, kind_check_fn, label: str, max_walk: int = MAX_WALK) -> tuple[list[str], str, bool]:
    """Walk Up to top (or wrap), then Down to collect full option list and held value."""
    held = read_fn()
    if not held:
        raise Failed(f"{label}: could not read initial value")
    wrapped = False
    cur = held
    for _ in range(max_walk):
        before = cur
        step_fn("up")
        kind_check_fn()
        cur = read_fn()
        if not cur:
            raise Failed(f"{label}: empty reading while stepping up")
        if cur == before:
            break
        if cur == held:
            wrapped = True
            break
    vals = [cur]
    for _ in range(max_walk):
        step_fn("down")
        kind_check_fn()
        v = read_fn()
        if not v:
            raise Failed(f"{label}: empty reading while stepping down")
        if v == vals[-1]:
            break
        if v == vals[0]:
            wrapped = True
            break
        vals.append(v)
    if held not in vals:
        raise Failed(f"{label}: held {held!r} missing from walked values {vals[:6]}..{vals[-3:]}")
    return vals, held, wrapped


def look_part(cam, link, cycle, model, part: str) -> tuple[list[str], str, bool]:
    """Walk `part` read-only and close via MENU without committing OK."""
    if part in ("ss-min", "ss-max"):
        b = 0 if part == "ss-min" else 1
        open_subscreen(cam, cycle, model, 0)
        to_ss_box(cam, b)
        vals, held, wrapped = walk_linear(
            lambda: read_box_text(cam, SS_BOXES[b], b=b, row=f"{ROW} > {SS_NAMES[b]}"),
            lambda k: cam.press(k, seen_enough=True),
            lambda: _require_kind(cam, "fields", f"Shutter Speed Range ({part})"),
            f"Shutter Speed Range > {SS_NAMES[b]}",
        )
    elif part == "iso":
        open_subscreen(cam, cycle, model, 1)
        to_iso_carousel(cam)
        vals, held, wrapped = walk_linear(
            lambda: read_iso_carousel(cam),
            lambda k: cam.press(k, seen_enough=True),
            lambda: _require_kind(cam, "dialog", "ISO carousel"),
            f"{ROW} > ISO",
        )
    elif part in ("iso-min", "iso-max"):
        b = 0 if part == "iso-min" else 1
        open_subscreen(cam, cycle, model, 1)
        to_iso_box(cam, b)
        vals, held, wrapped = walk_linear(
            lambda: read_box_text(cam, ISO_BOXES[b], b=b, row=f"{ROW} > {ISO_BOX_NAMES[b]}"),
            lambda k: cam.press(k, seen_enough=True),
            lambda: _require_kind(cam, "dialog", f"ISO ({part})"),
            f"{ROW} > ISO > {ISO_BOX_NAMES[b]}",
        )
    else:
        raise ValueError(f"unknown part {part!r}")
    close_screen(cam, link)
    return vals, held, wrapped


def _require_kind(cam, want: str, where: str) -> None:
    got = cam.read().kind
    if got != want:
        raise Failed(f"{where}: screen changed unexpectedly to {got!r} ({cam.frame.path.name})")


def step_to_target(read_fn, step_fn, kind_check_fn, vals: list[str], target_idx: int, label: str, wrapped: bool = False) -> str:
    """Step via multi-press delta bursts toward `vals[target_idx]` and verify landing (minimal intermediate reads)."""
    target = vals[target_idx]
    n = len(vals)
    for _ in range(8):
        cur = read_fn()
        if cur == target:
            return cur
        if cur not in vals:
            raise Failed(f"{label}: read {cur!r}, not among {len(vals)} known values")
        ci = vals.index(cur)
        if wrapped:
            d_down = (target_idx - ci) % n
            d_up = (ci - target_idx) % n
            key, count = ("down", d_down) if d_down <= d_up else ("up", d_up)
        else:
            key = "down" if target_idx > ci else "up"
            count = abs(target_idx - ci)
        for _ in range(count):
            step_fn(key)
            kind_check_fn()
        nxt = read_fn()
        if nxt == target:
            return nxt
        if nxt == cur:
            raise Failed(f"{label}: {count}x {key} from {cur!r} did not advance toward {target!r}")
    cur = read_fn()
    if cur != target:
        raise Failed(f"{label}: target {target!r} never reached (stuck on {cur!r}, {n} options)")
    return cur


def _open_part_box(cam, cycle, model, part: str) -> tuple:
    """Open FlashReg to the active widget for `part`; returns (read_fn, ocr_fn, step_fn, kind_fn, vlm_fn, proof_path)."""
    if part in ("ss-min", "ss-max"):
        b = 0 if part == "ss-min" else 1
        open_subscreen(cam, cycle, model, 0)
        to_ss_box(cam, b)
        return (
            lambda: read_box_text(cam, SS_BOXES[b], b=b, row=f"{ROW} > {SS_NAMES[b]}"),
            lambda: ocr_box_text(cam, SS_BOXES[b]),
            lambda k: cam.press(k, seen_enough=True),
            lambda: _require_kind(cam, "fields", part),
            functools.partial(box_reading, b=b),
            [ROW, "Shutter Speed Range", SS_NAMES[b]],
        )
    if part == "iso":
        open_subscreen(cam, cycle, model, 1)
        to_iso_carousel(cam)
        return (
            lambda: read_iso_carousel(cam),
            lambda: read_iso_carousel(cam),
            lambda k: cam.press(k, seen_enough=True),
            lambda: _require_kind(cam, "dialog", "iso"),
            vlm_option,
            [ROW, "ISO"],
        )
    if part in ("iso-min", "iso-max"):
        b = 0 if part == "iso-min" else 1
        open_subscreen(cam, cycle, model, 1)
        to_iso_box(cam, b)
        return (
            lambda: read_box_text(cam, ISO_BOXES[b], b=b, row=f"{ROW} > {ISO_BOX_NAMES[b]}"),
            lambda: ocr_box_text(cam, ISO_BOXES[b]),
            lambda k: cam.press(k, seen_enough=True),
            lambda: _require_kind(cam, "dialog", part),
            functools.partial(box_reading, b=b),
            [ROW, "ISO", ISO_BOX_NAMES[b]],
        )
    raise ValueError(f"unknown part {part!r}")


def choose_part_value(cam, link, hdmi, cycle, model, part: str, vals: list[str], target_idx: int, tag: str,
                      wrapped: bool = False) -> dict:
    """Open `part`, step to `vals[target_idx]`, capture chosen frame + async VLM, commit OK, and download."""
    read_fn, ocr_fn, step_fn, kind_fn, vlm_fn, path = _open_part_box(cam, cycle, model, part)
    read_val = step_to_target(read_fn, step_fn, kind_fn, vals, target_idx, " > ".join(path), wrapped=wrapped)
    ocr_shown = ocr_fn()
    chosen_frame = cam.frame.path.name
    seen_vlm = later(vlm_fn, cam)
    row_frame, dat = commit_flashreg(cam, link, hdmi, tag)
    return {
        "path": path,
        "shown": ocr_shown,
        "read_by": "reader" if not ocr_shown and read_val else None,
        "vlm": seen_vlm,
        "chosen_frame": chosen_frame,
        "row_frame": row_frame,
        "dat": dat,
    }


def _partner_part(part: str) -> str | None:
    return {"ss-min": "ss-max", "ss-max": "ss-min", "iso-min": "iso-max", "iso-max": "iso-min"}.get(part)


def _setup_nonpushing_base(cam, link, hdmi, cycle, model, part: str, start_dat: Path) -> tuple[Path, list[str], str, bool]:
    """Establish a coupling-safe base download for `part`, returning (base_dat, part_vals, part_held, wrapped)."""
    partner = _partner_part(part)
    base_dat = start_dat
    if partner is not None:
        p_vals, p_held, p_wrapped = look_part(cam, link, cycle, model, partner)
        want_mode, kind = ("max", "ss") if part == "ss-min" else \
                          ("min", "ss") if part == "ss-max" else \
                          ("max", "iso") if part == "iso-min" else ("min", "iso")
        base_label = pick_base_target(p_vals, want_mode, kind)
        if base_label and base_label != p_held:
            t_idx = p_vals.index(base_label)
            print(f"{part}: setting partner {partner} {p_held!r} -> {base_label!r} for non-pushing base", flush=True)
            res = choose_part_value(cam, link, hdmi, cycle, model, partner, p_vals, t_idx, f"flashreg-base-{part}",
                                    wrapped=p_wrapped)
            base_dat = res["dat"]
        elif part in ("iso-min", "iso-max"):
            # Ensure ISO AUTO is active in case start was fixed ISO
            iso_vals, iso_held, _ = look_part(cam, link, cycle, model, "iso")
            if iso_held != "ISO AUTO":
                res = choose_part_value(cam, link, hdmi, cycle, model, "iso", iso_vals, iso_vals.index("ISO AUTO"),
                                        f"flashreg-base-{part}-auto")
                base_dat = res["dat"]
    vals, held, wrapped = look_part(cam, link, cycle, model, part)
    return base_dat, vals, held, wrapped


def build_proof_line(path: list[str], index: int, label: str, got: dict, base_dat: Path, ch: list,
                     attempt: str, final: bool = False, partner_keys: set | None = None,
                     partner_name: str | None = None) -> dict:
    """Construct a schema-conformant proof record with optional `moved_other` separation."""
    vlm_text = settled(got["vlm"]) if not isinstance(got["vlm"], str) else got["vlm"]
    if isinstance(vlm_text, str):
        vlm_text = norm_value(vlm_text) or vlm_text
    changes = changes_of(ch)
    line = {
        "path": path,
        "kind": "list",
        "index": index,
        "label": label,
        "shown": got["shown"],
        "vlm": vlm_text,
        "chosen_frame": got["chosen_frame"],
        "row_frame": got["row_frame"],
        "dat": got["dat"].name,
        "base": base_dat.name,
        "applied": True,
        "boxes": True,
        "attempt": attempt,
        "changes": changes,
    }
    if final:
        line["final"] = True
    if got.get("read_by"):
        line["read_by"] = got["read_by"]
    if partner_keys and partner_name:
        moved = [c for c in changes if c["key"] in partner_keys]
        if moved:
            line["moved_other"] = {"box": partner_name, "changes": moved}
    return line


def prove_part(cam, link, hdmi, cycle, model, run, part: str, start_dat: Path, out, sample: int = 0) -> None:
    """Prove every option (or sampled options) of `part` cleanly inside its own tracked attempt."""
    base_dat, vals, held, wrapped = _setup_nonpushing_base(cam, link, hdmi, cycle, model, part, start_dat)
    base_cs = camset.read(base_dat)
    held_idx = vals.index(held)
    order = sample_indices(vals, held_idx, sample)
    attempt = f"{run.dir.name}-{uuid.uuid4().hex[:16]}"
    own_keys: set[str] = set()
    partner_keys: set[str] = set()
    partner = _partner_part(part)
    partner_name = {"ss-min": SS_NAMES[1], "ss-max": SS_NAMES[0],
                    "iso-min": ISO_BOX_NAMES[1], "iso-max": ISO_BOX_NAMES[0]}.get(part)
    path_for_name = _part_path(part)
    row_name = " > ".join(path_for_name)
    print(f"{row_name}: {len(vals)} options (held {held!r}, wrapped={wrapped}); proving {len(order)} steps against {base_dat.name}",
          flush=True)

    partner_vals = partner_held = None
    partner_wrapped = False
    if partner is not None:
        partner_vals, partner_held, partner_wrapped = look_part(cam, link, cycle, model, partner)

    for step_n, idx in enumerate(order):
        label = vals[idx]
        is_final = (idx == held_idx)
        tag = f"flashreg-{part}-{idx}"
        got = choose_part_value(cam, link, hdmi, cycle, model, part, vals, idx, tag, wrapped=wrapped)
        ch = camset.diff(base_cs, camset.read(got["dat"]))
        ch_keys = {c.key for c in ch}
        print(f"  [{step_n + 1}/{len(order)}] {label!r:18s} -> {[(c.key, c.before, c.after) for c in ch]}", flush=True)
        if is_final and ch:
            raise Failed(f"{row_name}: back on {held!r}, {len(ch)} records still differ from {base_dat.name}: "
                         f"{[(c.key, c.before, c.after) for c in ch]}")
        if not own_keys and len(ch_keys) == 1:
            own_keys |= ch_keys
        if partner_name and own_keys and (ch_keys - own_keys):
            partner_keys |= (ch_keys - own_keys)
        line = build_proof_line(path_for_name, idx, label, got, base_dat, ch, attempt,
                                final=is_final, partner_keys=partner_keys, partner_name=partner_name)
        out.write(json.dumps(line) + "\n")
        out.flush()
        if partner_keys & ch_keys and partner is not None and not is_final:
            p_idx = partner_vals.index(partner_held)
            print(f"    restoring partner {partner_name} -> {partner_held!r}", flush=True)
            choose_part_value(cam, link, hdmi, cycle, model, partner, partner_vals, p_idx,
                              f"flashreg-putback-{part}-{idx}", wrapped=partner_wrapped)

    finish_attempt(run, attempt, row_name)
    print(f"finished {row_name} (attempt {attempt})", flush=True)


def _part_path(part: str) -> list[str]:
    if part == "iso":
        return [ROW, "ISO"]
    if part in ("ss-min", "ss-max"):
        return [ROW, "Shutter Speed Range", SS_NAMES[0 if part == "ss-min" else 1]]
    if part in ("iso-min", "iso-max"):
        return [ROW, "ISO", ISO_BOX_NAMES[0 if part == "iso-min" else 1]]
    raise ValueError(f"unknown part {part!r}")


def parse_args(argv=None):
    ap = argparse.ArgumentParser(description="Prove Reg. Flash Shooting Set sub-settings (Shutter Speed Range & ISO).")
    add_scan_argument(ap)
    add_allow_argument(ap)
    ap.add_argument("--context", default=None, help="state context string attached to proofs")
    ap.add_argument("--run", default=DEFAULT_RUN, help=f"run folder under runs/<model>_fw<fw>/ (default: {DEFAULT_RUN})")
    ap.add_argument("--parts", default=",".join(PARTS),
                    help=f"comma-separated parts to run from {PARTS} (default: all)")
    ap.add_argument("--sample", type=int, default=8,
                    help="N > 0 = sample N options per part (default: 8); pass --full or 0 to prove every option")
    ap.add_argument("--full", action="store_true",
                    help="prove every option in full instead of sampling")
    ap.add_argument("--look", action="store_true", help="walk selected parts read-only and print option lists, no OK pressed")
    a = ap.parse_args(argv)
    parts = [p.strip() for p in a.parts.split(",") if p.strip()]
    bad = [p for p in parts if p not in PARTS]
    if not parts or bad:
        ap.error(f"unknown --parts {bad}; choose from {PARTS}")
    if any(safety.never_open(p) for p in [ROW]) and not safety.named(ROW, a.allow):
        sys.exit(f"{ROW} is never-open on this body: pass --allow {ROW!r}")
    return a, parts


def main(argv=None) -> int:
    a, parts = parse_args(argv)
    allowance = allowed_or_exit(a.allow) if a.allow else ""
    extra = {"allowance": allowance} if allowance else None
    cycle, model = load_scan(a.scan)
    run = Run(a.run)
    hdmi = eyes_from_config(run)
    stopped = []

    if a.look:
        with prover_session(run, hdmi, **({"may_open": set(a.allow)} if a.allow else {})) as s:
            try:
                for p in parts:
                    vals, held, wrapped = look_part(s.cam, s.link, cycle, model, p)
                    print(f"LOOK {p} ({' > '.join(_part_path(p))}): {len(vals)} options, held={held!r}, wrapped={wrapped}",
                          flush=True)
                    print(f"   {vals}", flush=True)
            except Exception as e:
                stopped.append(e)
                raise
    else:
        with proofs_file(run, a.context, *([extra] if extra else ())) as out, \
                prover_session(run, hdmi, **({"may_open": set(a.allow)} if a.allow else {})) as s:
            sample_n = 0 if a.full else a.sample
            try:
                for p in parts:
                    prove_part(s.cam, s.link, hdmi, cycle, model, run, p, s.start, out, sample=sample_n)
            except Exception as e:
                stopped.append(e)
                raise

    if stopped:
        e = stopped[0]
        if isinstance(e, StopRequested):
            return 0
        return EXIT_REFUSED if isinstance(e, safety.Refused) else EXIT_INCOMPLETE
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

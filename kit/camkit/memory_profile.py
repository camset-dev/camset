"""Per-camera memory slot profiles: schema geometry, slot names, and private seen-lit evidence."""
from dataclasses import dataclass
import json
from pathlib import Path
import re
import statistics

from . import definitions, paths

DEFAULT_MEMORY_ROW = "Camera Set. Memory"
DEFAULT_TABS = ("1", "2", "3", "M1", "M2", "M3", "M4")
DEFAULT_BODY_TABS = ("1", "2", "3")
DEFAULT_TITLE_PATTERN = r"(?:\bmr\s*|\b)memory\b"
DEFAULT_FRAMEPOS_PATTERN = r"(?:\bmr\s*|\b)memory\b[\s\S]*\bm[1-4]\b"
DEFAULT_NOT_STILLS_PATTERN = r"movie|s\s*&\s*q|time-?\s?lapse"

DEFAULT_SLOTS: dict[str, tuple[str, str, int]] = {
    "1": ("Stills", "1", 1),
    "2": ("Stills", "2", 2),
    "3": ("Stills", "3", 3),
    "Movie 1": ("Movie", "1", 4),
    "Movie 2": ("Movie", "2", 5),
    "Movie 3": ("Movie", "3", 6),
    "S&Q 1": ("S&Q", "1", 7),
    "S&Q 2": ("S&Q", "2", 8),
    "S&Q 3": ("S&Q", "3", 9),
    "Time-lapse 1": ("Time-lapse", "1", 10),
    "Time-lapse 2": ("Time-lapse", "2", 11),
    "Time-lapse 3": ("Time-lapse", "3", 12),
}


@dataclass(frozen=True)
class SlotScreen:
    """Tab geometry and OCR patterns for a body's Camera Set. Memory slot screen."""

    tabs: tuple[str, ...] = DEFAULT_TABS
    body_tabs: tuple[str, ...] = DEFAULT_BODY_TABS
    tab_x: float = 248.0
    tab_step: float = 60.0
    tab_strip: int = 80
    tab_band: tuple[int, int] = (4, 52)
    tab_width: tuple[int, int] = (40, 60)
    tab_height: tuple[int, int] = (28, 60)
    tab_slack: float = 15.0
    title_pattern: str = DEFAULT_TITLE_PATTERN
    not_stills_pattern: str = DEFAULT_NOT_STILLS_PATTERN

    def title_re(self) -> re.Pattern:
        return re.compile(self.title_pattern, re.I)

    def framepos_title_re(self) -> re.Pattern:
        if self.title_pattern == DEFAULT_TITLE_PATTERN:
            return re.compile(DEFAULT_FRAMEPOS_PATTERN, re.I)
        return re.compile(rf"(?:{self.title_pattern})[\s\S]*\bm[1-4]\b", re.I)

    def not_stills_re(self) -> re.Pattern:
        return re.compile(self.not_stills_pattern, re.I)


@dataclass(frozen=True)
class MemoryProfile:
    """Memory slot layout and screen geometry resolved for a single camera."""

    camera: str
    model: str
    memory_row: str
    slots: dict[str, tuple[str, str, int]]
    screen: SlotScreen


def _two_ints(raw, default: tuple[int, int]) -> tuple[int, int]:
    if isinstance(raw, (list, tuple)) and len(raw) == 2:
        return (int(raw[0]), int(raw[1]))
    return default


def _camera_key_and_model(doc: dict | None, camera: str | None) -> tuple[str, str]:
    if camera:
        mod = camera.split("_fw", 1)[0] if "_fw" in camera else camera
        return camera, mod
    if not isinstance(doc, dict):
        return "", ""
    lay = (doc.get("layouts") or [{}])[0] if isinstance(doc.get("layouts"), list) else {}
    lay = lay if isinstance(lay, dict) else {}
    cam_block = doc.get("camera") if isinstance(doc.get("camera"), dict) else doc
    mod = str(lay.get("model") or cam_block.get("model") or doc.get("model") or "").strip()
    fw = str(lay.get("firmware") or doc.get("firmware") or "").strip()
    if mod and fw and paths.KEY.fullmatch(f"{mod}_fw{fw}"):
        return f"{mod}_fw{fw}", mod
    return mod, mod


def _merged_camera_block(doc: dict | None, camera_key: str, camera_file: Path | None) -> dict:
    doc_cam = {}
    if isinstance(doc, dict):
        raw = doc.get("camera") if isinstance(doc.get("camera"), dict) else doc
        doc_cam = dict(raw) if isinstance(raw, dict) else {}
    file_path = Path(camera_file) if camera_file is not None else (
        definitions.camera_file(camera_key) if paths.KEY.fullmatch(camera_key or "") else None
    )
    if file_path is None or not file_path.is_file():
        return doc_cam
    try:
        file_cam = json.loads(file_path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return doc_cam
    merged = {**file_cam, **doc_cam}
    if isinstance(file_cam.get("memory_sets"), dict) or isinstance(doc_cam.get("memory_sets"), dict):
        merged["memory_sets"] = {
            **(file_cam.get("memory_sets") or {}),
            **(doc_cam.get("memory_sets") or {}),
        }
    if isinstance(file_cam.get("text"), dict) or isinstance(doc_cam.get("text"), dict):
        merged["text"] = {
            **(file_cam.get("text") or {}),
            **(doc_cam.get("text") or {}),
        }
    return merged


def slots_from_modes(
    modes: dict | None,
    body_tabs: tuple[str, ...] = DEFAULT_BODY_TABS,
    max_section: int | None = None,
) -> dict[str, tuple[str, str, int]]:
    """Build `{slot_name: (family, tab, section)}` from `camera.memory_sets.modes`."""
    if not isinstance(modes, dict) or not modes:
        if max_section is not None and max_section > 0:
            return {k: v for k, v in DEFAULT_SLOTS.items() if v[2] <= max_section}
        return dict(DEFAULT_SLOTS)
    out: dict[str, tuple[str, str, int]] = {}
    for family, sections in modes.items():
        if not isinstance(sections, list):
            continue
        fam = str(family)
        for idx, sec in enumerate(sections):
            tab = body_tabs[idx] if idx < len(body_tabs) else str(idx + 1)
            name = tab if fam == "Stills" else f"{fam} {tab}"
            out[name] = (fam, tab, int(sec))
    if out:
        return out
    if max_section is not None and max_section > 0:
        return {k: v for k, v in DEFAULT_SLOTS.items() if v[2] <= max_section}
    return dict(DEFAULT_SLOTS)


def slot_screen_from_dict(raw: dict | None, *, body_count: int | None = None) -> SlotScreen:
    """Build a `SlotScreen` from `camera.memory_sets.screen`, applying defaults for omitted fields."""
    if not isinstance(raw, dict):
        if body_count and body_count > 0:
            body = tuple(str(i + 1) for i in range(body_count))
            return SlotScreen(body_tabs=body)
        return SlotScreen()
    body_default = tuple(str(i + 1) for i in range(body_count)) if (body_count and body_count > 0) else DEFAULT_BODY_TABS
    body_tabs = tuple(str(x) for x in raw.get("body_tabs") or body_default)
    tabs = tuple(str(x) for x in raw.get("tabs") or DEFAULT_TABS)
    return SlotScreen(
        tabs=tabs,
        body_tabs=body_tabs,
        tab_x=float(raw["tab_x"]) if "tab_x" in raw else 248.0,
        tab_step=float(raw["tab_step"]) if "tab_step" in raw else 60.0,
        tab_strip=int(raw["tab_strip"]) if "tab_strip" in raw else 80,
        tab_band=_two_ints(raw.get("tab_band"), (4, 52)),
        tab_width=_two_ints(raw.get("tab_width"), (40, 60)),
        tab_height=_two_ints(raw.get("tab_height"), (28, 60)),
        tab_slack=float(raw["tab_slack"]) if "tab_slack" in raw else 15.0,
        title_pattern=str(raw.get("title_pattern") or DEFAULT_TITLE_PATTERN),
        not_stills_pattern=str(raw.get("not_stills_pattern") or DEFAULT_NOT_STILLS_PATTERN),
    )


def load_profile(
    doc: dict | None = None,
    *,
    camera: str | None = None,
    camera_file: Path | None = None,
) -> MemoryProfile:
    """Load the resolved `MemoryProfile` from a definition/camera dict and its `data/` camera file."""
    camera_key, model = _camera_key_and_model(doc, camera)
    cam_block = _merged_camera_block(doc, camera_key, camera_file)
    if not model and cam_block.get("model"):
        model = str(cam_block["model"])
    if not camera_key:
        camera_key = model
    mem_sets = cam_block.get("memory_sets") if isinstance(cam_block.get("memory_sets"), dict) else {}
    modes = mem_sets.get("modes") if isinstance(mem_sets.get("modes"), dict) else None
    sc = cam_block.get("section_counts") if isinstance(cam_block.get("section_counts"), list) else None
    max_section = (len(sc) - 1) if (sc and len(sc) > 1) else None
    body_count = max((len(v) for v in modes.values() if isinstance(v, list)), default=0) if modes else None
    screen_cfg = slot_screen_from_dict(mem_sets.get("screen"), body_count=body_count)
    slots = slots_from_modes(modes, body_tabs=screen_cfg.body_tabs, max_section=max_section)
    text_block = cam_block.get("text") if isinstance(cam_block.get("text"), dict) else {}
    memory_row = str(text_block.get("memory_register_menu") or DEFAULT_MEMORY_ROW)
    return MemoryProfile(
        camera=camera_key,
        model=model,
        memory_row=memory_row,
        slots=slots,
        screen=screen_cfg,
    )


def seen_lit_path(camera: str, evidence_dir: Path | None = None) -> Path:
    """Private evidence path holding seen-lit memory slot frames (`<camera>.memory_tabs.json`)."""
    base = Path(evidence_dir) if evidence_dir is not None else definitions.EVIDENCE_DIR
    return base / f"{camera}.memory_tabs.json"


def load_seen_lit(
    camera: str,
    *,
    fallback_a1ii: dict | None = None,
    evidence_dir: Path | None = None,
) -> dict[str, str]:
    """Load private per-camera `seen_lit` slot evidence (falling back to a1 II's built-in dict for ILCE-1M2 only)."""
    out: dict[str, str] = {}
    if fallback_a1ii and str(camera or "").startswith("ILCE-1M2"):
        out.update({str(k): str(v) for k, v in fallback_a1ii.items()})
    if not camera:
        return out
    p = seen_lit_path(camera, evidence_dir=evidence_dir)
    if p.is_file():
        try:
            doc = json.loads(p.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            doc = {}
        entries = doc.get("seen_lit") if isinstance(doc, dict) else None
        if isinstance(entries, dict):
            out.update({str(k): str(v) for k, v in entries.items()})
    return out


def save_seen_lit(
    camera: str,
    entries: dict[str, str],
    *,
    evidence_dir: Path | None = None,
) -> Path:
    """Merge and write private `seen_lit` slot evidence for `camera`."""
    p = seen_lit_path(camera, evidence_dir=evidence_dir)
    existing = load_seen_lit(camera, evidence_dir=evidence_dir)
    existing.update({str(k): str(v) for k, v in entries.items()})
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(json.dumps({"camera": camera, "seen_lit": existing}, indent=1) + "\n", encoding="utf-8")
    return p


def build_screen_draft(looks: list[dict], *, existing: SlotScreen | None = None) -> dict | None:
    """Build a schema-valid `memory_sets.screen` draft from `--look-tabs` measurements."""
    boxes = [
        [int(b[0]), int(b[1])]
        for item in looks or ()
        for b in [item.get("box")]
        if isinstance(b, (list, tuple)) and len(b) == 2
    ]
    if not boxes:
        return None
    centres = [(b[0] + b[1]) / 2.0 for b in boxes]
    if len(centres) >= 2:
        deltas = [centres[i + 1] - centres[i] for i in range(len(centres) - 1)]
        if any(d <= 0 for d in deltas):
            return None
        tab_step = round(float(statistics.median(deltas)), 1)
    else:
        tab_step = round(float(existing.tab_step if existing else 60.0), 1)
    if tab_step <= 0:
        return None

    tab_x = round(centres[0], 1)
    widths = [b[1] - b[0] + 1 for b in boxes]
    w_lo = max(1, min(widths) - 8)
    w_hi = max(widths) + 8
    rects = [
        [int(r[0]), int(r[1]), int(r[2]), int(r[3])]
        for item in looks or ()
        for r in [item.get("rect")]
        if isinstance(r, (list, tuple)) and len(r) == 4
    ]
    if rects:
        heights = [r[3] - r[1] + 1 for r in rects]
        h_lo = max(1, min(heights) - 8)
        h_hi = max(heights) + 8
        y0_min = min(r[1] for r in rects)
        y1_max = max(r[3] for r in rects)
        tab_band = [max(0, y0_min - 8), y1_max + 8]
        tab_strip = max(y1_max + 20, existing.tab_strip if existing else 80)
    else:
        h_lo, h_hi = existing.tab_height if existing else (28, 60)
        tab_band = list(existing.tab_band if existing else (4, 52))
        tab_strip = existing.tab_strip if existing else 80

    body_tabs = list(existing.body_tabs if existing else DEFAULT_BODY_TABS)
    if len(boxes) > len(body_tabs):
        body_tabs.extend(str(i + 1) for i in range(len(body_tabs), len(boxes)))
    tabs = list(existing.tabs if existing else DEFAULT_TABS)
    tab_slack = round(min(float(existing.tab_slack if existing else 15.0), max(1.0, tab_step * 0.35)), 1)

    draft = {
        "tabs": tabs,
        "body_tabs": body_tabs,
        "tab_x": tab_x,
        "tab_step": tab_step,
        "tab_strip": int(tab_strip),
        "tab_band": [int(tab_band[0]), int(tab_band[1])],
        "tab_width": [int(w_lo), int(w_hi)],
        "tab_height": [int(h_lo), int(h_hi)],
        "tab_slack": tab_slack,
    }
    if existing and existing.title_pattern != DEFAULT_TITLE_PATTERN:
        draft["title_pattern"] = existing.title_pattern
    if existing and existing.not_stills_pattern != DEFAULT_NOT_STILLS_PATTERN:
        draft["not_stills_pattern"] = existing.not_stills_pattern
    return draft


def build_not_by_file_draft(
    section: int,
    slot_records: list[str],
    slot_diffs: list[dict],
    *,
    doc: dict | None = None,
) -> dict:
    """Synthesize a schema-valid `camera_*.json` `not_by_file` block from discovery diffs."""
    recs = sorted({f"0x{int(r, 16):04x}" for r in slot_records}, key=lambda h: int(h, 16))
    cam_block = _merged_camera_block(doc, _camera_key_and_model(doc, None)[0], None) if doc is not None else {}
    existing_nbf = cam_block.get("not_by_file") if isinstance(cam_block.get("not_by_file"), dict) else {}
    mem_sets = cam_block.get("memory_sets") if isinstance(cam_block.get("memory_sets"), dict) else {}
    modes = mem_sets.get("modes") if isinstance(mem_sets.get("modes"), dict) else None
    sections = (
        sorted({int(sec) for secs in modes.values() if isinstance(secs, list) for sec in secs})
        if modes else list(existing_nbf.get("memory_sections") or [int(section)])
    )

    filled_rec = None
    filled_vals = None
    rec_set = set(recs)
    int_diffs = [
        d for d in (slot_diffs or ())
        if isinstance(d.get("after"), int) and not isinstance(d.get("after"), bool)
    ]
    preferred = [
        d for d in int_diffs
        if d.get("before") == 0 and d.get("after") in (3, 4)
    ]
    for candidate in (*preferred, *int_diffs):
        key = str(candidate.get("key") or "")
        if ":0x" not in key:
            continue
        rid = f"0x{int(key.split(':0x', 1)[1], 16):04x}"
        if rec_set and rid not in rec_set:
            continue
        after = int(candidate["after"])
        filled_rec = rid
        filled_vals = [3, 4] if after in (3, 4) else [after]
        break
    if filled_rec is None and isinstance(existing_nbf.get("filled_mark"), dict):
        fm = existing_nbf["filled_mark"]
        if fm.get("record") and isinstance(fm.get("values"), list) and fm["values"]:
            filled_rec = str(fm["record"])
            filled_vals = [int(v) for v in fm["values"]]

    base_recs = list(existing_nbf.get("slot_records") or recs)
    set_extra = {str(k): list(v) for k, v in (existing_nbf.get("set_extra") or {}).items()}
    if recs and set(recs) != set(base_recs):
        extras = [r for r in recs if r not in set(base_recs)]
        if extras:
            set_extra[str(section)] = sorted(set(set_extra.get(str(section), [])) | set(extras),
                                             key=lambda h: int(h, 16))

    out: dict = {
        "slot_records": base_recs,
        "memory_sections": sections,
        "set_extra": set_extra,
    }
    if filled_rec is not None and filled_vals:
        out["filled_mark"] = {"record": filled_rec, "values": filled_vals}
    if "user_lut" in existing_nbf:
        out["user_lut"] = existing_nbf["user_lut"]
    return out

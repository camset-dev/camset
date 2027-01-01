"""Deterministic emitter for declarative UI facts in definitions (`camera.ui` and per-setting UI keys).

Moves camera-specific name/pattern heuristics (physical button surfaces, Fn/My Dial slots,
Recall Custom hold companion links, WB 2D grids, AF coordinate pairs, Image Quality matrix,
codec groups, orientation groups, checklists, timecode/user bit, zebra custom, file previews,
touch pad zones, picker categories, short badges, number formats) out of `editor/` into the
definition pipeline (docs/decisions/0014, 0020).

Pure function of `doc` (and optional kit-only `not_by_file.filled_mark` from `data/` camera file):
strips any previously emitted keys first so repeated `from_data()` calls are byte-for-byte idempotent,
and never touches `proved`, `unproved_reason`, `row_menus`, or `row_places`.
"""
from __future__ import annotations

import json
import re

SETTING_UI_KEYS = (
    "display_name",
    "number_format",
    "short_labels",
    "display_labels",
    "per_body",
    "slot_labels",
    "expert_indices",
    "grid_2d",
    "bracket_grid",
    "coord_pair",
    "picker_categories",
    "ordered_scale",
    "empty_sentinel_values",
    "modes_label",
)

_RE_MY_DIAL_PREFIX = re.compile(r"^My Dial\s*(\d+):\s*(.+)$", re.I)
_RE_MY_DIAL_SLASH = re.compile(r"^My Dial[^/]*/\s*([^/]+?)\s*/\s*([1-3])$", re.I)
_RE_DIAL_PREFIX = re.compile(r"^Dial/Wheel(?:\s*\(([^)]+)\))?:\s*(.+)$", re.I)
_RE_FN_SLASH = re.compile(r"^([^/]+?)\s*/\s*(Still|Movie|Playback)?\s*(Upper|Lower)\s*/\s*([1-6])$", re.I)
_RE_FN_COLON = re.compile(r"^(.+?):\s*(Upper|Lower)\s*([1-6])$", re.I)
_RE_IQ_PAREN = re.compile(r"^(.+?)\s*\(([^)]+)\)$")
_RE_COORD = re.compile(r"^(.+?)\s+(position|pos\.?)\s+([XY])(?:\s+\(([^)]+)\))?$", re.I)
_RE_ORIENT_SUFFIX = (
    (" (vertical, grip down)", "vertical_down"),
    (" (vertical, down)", "vertical_down"),
    (" (vertical down)", "vertical_down"),
    (" (grip down)", "vertical_down"),
    (" (vertical, grip up)", "vertical_up"),
    (" (vertical, up)", "vertical_up"),
    (" (vertical up)", "vertical_up"),
    (" (grip up)", "vertical_up"),
    (" (horizontal)", "horizontal"),
    (" (vertical)", "vertical"),
    (" horizontal", "horizontal"),
    (" vertical", "vertical"),
)

_ZONE_META_4X2 = {
    "whole screen": (0b1111_1111, "Whole Screen", "whole"),
    "right 1/2": (0b1100_1100, "1/2", "right"),
    "right 1/4": (0b1000_1000, "1/4", "right"),
    "upper right": (0b0000_1100, "Upper", "right"),
    "lower right": (0b1100_0000, "Lower", "right"),
    "left 1/2": (0b0011_0011, "1/2", "left"),
    "left 1/4": (0b0001_0001, "1/4", "left"),
    "upper left": (0b0000_0011, "Upper", "left"),
    "lower left": (0b0011_0000, "Lower", "left"),
}

_MODE_TABLE_P_AT_2 = {
    0: "Intelligent Auto",
    1: "Intelligent Auto",
    2: "Program Auto",
    3: "Aperture Priority",
    4: "Shutter Priority",
    5: "Manual Exposure",
    6: "Flexible Exp. Mode",
    7: "Memory recall",
    8: "MR1",
    9: "MR2",
    10: "MR3",
    11: "MR M1",
    12: "MR M2",
    13: "MR M3",
    14: "Flexible Exp. Mode",
}

_MODE_TABLE_P_AT_1 = {
    0: "Intelligent Auto",
    1: "P",
    2: "A",
    3: "S",
    4: "M",
    5: "MR1",
    6: "MR2",
    7: "MR3",
    8: "SCN",
}

_HOLD_COMPANION_PROSE = {
    "ISO": ("ISO AUTO range saved per Custom Hold", "Used when a Custom Hold's ISO is set to AUTO."),
    "Metering Mode": ("Spot Metering size saved per Custom Hold", "Used when a Custom Hold's Metering Mode is set to Spot."),
    "Drive Mode": ("Bracket settings saved per Custom Hold", "Used when a Custom Hold's Drive Mode is set to a Bracket mode."),
}

_HOLD_COMPANIONS = {
    "iso auto minimum": ("ISO", "ISO AUTO Min", "parent_values", ("auto", "iso auto")),
    "iso auto maximum": ("ISO", "ISO AUTO Max", "parent_values", ("auto", "iso auto")),
    "spot size": ("Metering Mode", "Spot size", "parent_values", ("spot",)),
    "cont. bracket setting": ("Drive Mode", "Cont. Bracket", "parent_values", ("cont. bracket",)),
    "drive mode bracket multi": ("Drive Mode", "Cont. Bracket", "parent_values", ("cont. bracket",)),
    "single bracket setting": ("Drive Mode", "Single Bracket", "parent_values", ("single bracket",)),
    "drive mode bracket single": ("Drive Mode", "Single Bracket", "parent_values", ("single bracket",)),
    "wb bracket setting": ("Drive Mode", "WB Bracket", "parent_values", ("wb bracket",)),
    "drive mode bracket white balance": ("Drive Mode", "WB Bracket", "parent_values", ("wb bracket",)),
    "dro bracket setting": ("Drive Mode", "DRO Bracket", "parent_values", ("dro bracket",)),
    "drive mode bracket dro": ("Drive Mode", "DRO Bracket", "parent_values", ("dro bracket",)),
    "bracket order": ("Drive Mode", "Bracket Order", "parent_values", ("bracket",)),
    "drive mode bracket order": ("Drive Mode", "Bracket Order", "parent_values", ("bracket",)),
    "continuous speed (remembered)": ("Drive Mode", "Cont. Speed", "parent_values", ("cont. shooting", "speed prior")),
    "exposure step": ("Exposure Comp.", "Exposure step", "expert_always", ()),
}

_POS_LABELS = {
    "allowed", "allowed (ticked)", "allow", "do not restrict", "not limited",
    "mode not limited", "ticked", "checked", "included in disp cycle", "valid",
    "registered", "on", "enable", "enabled",
}
_NEG_LABELS = {
    "excluded", "restrict", "not allow", "limited", "mode limited",
    "not ticked", "unchecked", "not included", "invalid", "not registered",
    "off", "disable", "disabled",
}

_CHECKLIST_HEADINGS = {
    "Drive Mode Limit",
    "Different Set for Still/Mv",
    "Recog Trgt Select Set",
    "Recog. Part Sel. Settings",
    "Target Function Settings",
    "Silent Mode Settings",
}


def _strip_old(doc: dict) -> None:
    for s in doc.get("settings") or []:
        for k in SETTING_UI_KEYS:
            s.pop(k, None)
    cam = doc.get("camera")
    if isinstance(cam, dict):
        cam.pop("ui", None)


def _norm(s: str) -> str:
    return re.sub(r"[^a-z0-9]", "", (s or "").lower())


def _is_expert_only(s: dict) -> bool:
    return bool(s.get("expert"))


def _short_mode_code(label: str) -> str | None:
    clean = label.split(": ", 1)[1].strip() if ": " in label else label.strip()
    if not clean or clean in ("—", "-"):
        return clean if clean == "-" else None
    low = clean.lower()
    exact = {
        "p": "P", "program auto": "P", "mode program": "P",
        "a": "A", "aperture priority": "A", "aperture prio.": "A", "mode iris": "A",
        "s": "S", "shutter priority": "S", "mode shutter": "S",
        "m": "M", "manual exposure": "M", "manual exp.": "M", "mode manual": "M",
        "flexible exp. mode": "Flex", "flexible exp.": "Flex", "flex": "Flex",
        "intelligent auto": "AUTO", "superior auto": "AUTO", "auto": "AUTO", "auto mode": "AUTO", "ia": "AUTO", "ia+": "AUTO",
        "mr1": "MR1", "cam.set1": "MR1",
        "mr2": "MR2", "cam.set2": "MR2",
        "mr3": "MR3", "cam.set3": "MR3",
        "mr m1": "MR M1", "cam.set m1": "MR M1",
        "mr m2": "MR M2", "cam.set m2": "MR M2",
        "mr m3": "MR M3", "cam.set m3": "MR M3",
        "mr m4": "MR M4", "cam.set m4": "MR M4",
        "memory recall": "MR", "recall camera setting": "MR", "mr": "MR",
    }
    if low in exact:
        return exact[low]
    if low == "scene selection" or low.startswith("scn"):
        return "SCN"
    if "program" in low:
        return "P"
    if "aperture" in low:
        return "A"
    if "shutter" in low:
        return "S"
    if "manual" in low:
        return "M"
    if "flexible" in low:
        return "Flex"
    if "auto" in low:
        return "AUTO"
    if "scene" in low:
        return "SCN"
    if "s&q" in low or "slow" in low:
        return "S&Q"
    if "time-lapse" in low or "interval" in low:
        return "T-L"
    if "movie" in low:
        return "Movie"
    return clean if len(clean) <= 6 else None


def _short_focus_area_badge(raw: str) -> str | None:
    t = raw.strip()
    low = t.lower()
    for pfx in ("tracking: ", "tracking af "):
        if low.startswith(pfx):
            r = low[len(pfx):].strip()
            mapped = {
                "wide": "Trk Wide",
                "zone": "Trk Zone",
                "center": "Trk Center",
                "center fix": "Trk Center",
                "expand spot": "Trk Expand",
                "expanded flexible spot": "Trk Expand",
                "spot xs": "Trk Spot XS",
                "spot: xs": "Trk Spot XS",
                "flexible spot xs": "Trk Spot XS",
                "spot s": "Trk Spot S",
                "spot: s": "Trk Spot S",
                "flexible spot s": "Trk Spot S",
                "spot m": "Trk Spot M",
                "spot: m": "Trk Spot M",
                "flexible spot m": "Trk Spot M",
                "spot l": "Trk Spot L",
                "spot: l": "Trk Spot L",
                "flexible spot l": "Trk Spot L",
                "spot xl": "Trk Spot XL",
                "spot: xl": "Trk Spot XL",
                "flexible spot xl": "Trk Spot XL",
                "custom 1": "Trk Custom 1",
                "custom 2": "Trk Custom 2",
                "custom 3": "Trk Custom 3",
            }.get(r)
            return mapped if mapped and mapped != t else None
    mapped = {
        "expanded flexible spot": "Expand Spot",
        "flexible spot xs": "Spot XS",
        "spot: xs": "Spot XS",
        "flexible spot s": "Spot S",
        "spot: s": "Spot S",
        "flexible spot m": "Spot M",
        "spot: m": "Spot M",
        "flexible spot l": "Spot L",
        "spot: l": "Spot L",
        "flexible spot xl": "Spot XL",
        "spot: xl": "Spot XL",
    }.get(low)
    return mapped if mapped and mapped != t else None


def _short_raw_file_type_badge(raw: str) -> str | None:
    t = raw.strip()
    mapped = {
        "Lossless Comp (L)": "Lossless L",
        "Lossless Comp (M)": "Lossless M",
        "Lossless Comp (S)": "Lossless S",
        "Lossless Comp": "Lossless",
        "Compressed(HQ)": "Comp. HQ",
        "Compressed (HQ)": "Comp. HQ",
        "Type Lossless Quality Priority": "Lossless Qual.",
        "Type Lossless Cont. Shoot Priority": "Lossless Cont.",
    }.get(t)
    return mapped if mapped and mapped != t else None


def _short_wb_badge(raw: str) -> str | None:
    t = raw.strip()
    mapped = {
        "Fluor.: Warm White": "Fluor. Warm",
        "Fluorescent Minus 1 Warm White": "Fluor. Warm",
        "Fluor.: Cool White": "Fluor. Cool",
        "Fluorescent 0 White": "Fluor. Cool",
        "Fluor.: Day White": "Fluor. Day W",
        "Fluorescent Plus 1 Day White": "Fluor. Day W",
        "Fluor.: Daylight": "Fluor. Day",
        "Fluorescent Plus 2 Day Light": "Fluor. Day",
        "Color Temp Color Filter": "C.Temp/Filter",
        "C.Temp./Filter": "C.Temp/Filter",
        "Custom White Balance Set": "Custom Set",
        "Custom White Balance": "Custom WB",
        "Underwater Auto": "Underwater",
    }.get(t)
    return mapped if mapped and mapped != t else None


def _short_drive_badge(raw: str) -> str | None:
    t = raw.strip()
    low = t.lower()
    if low in ("single shooting", "1 image shooting"):
        return "Single"
    if "spd priority" in low or "speed prior" in low:
        return "Spd Cont."
    if "focus bracket" in low:
        return "Focus BRK"
    if "lpf bracket" in low:
        return "LPF BRK"
    if low == "remote commander":
        return "Remote"
    if low == "drive mode motion shot":
        return "Motion Shot"
    if low.startswith("cont. bracket"):
        return "Cont. BRK"
    if low.startswith("single bracket") or low == "bracket single":
        return "Single BRK"
    if "white balance bracket" in low or "wb bracket" in low:
        return "WB BRK Hi" if low.endswith(": hi") else ("WB BRK Lo" if low.endswith(": lo") else "WB BRK")
    if "dro bracket" in low or "dro adv bracket" in low:
        return "DRO BRK Hi" if low.endswith(": hi") else ("DRO BRK Lo" if low.endswith(": lo") else "DRO BRK")
    if low.startswith("continuous shooting") or low.startswith("cont. shooting"):
        return _extract_speed_badge(t, "Cont.")
    if low.startswith("single burst") or "burst shooting" in low:
        return _extract_speed_badge(t, "Burst", fallback="Single Burst")
    if "self-timer(cont" in low or "cont. self timer" in low:
        secs, imgs = _parse_timer_spec(t)
        if secs and imgs:
            return f"Timer {secs}s ×{imgs}"
        if secs:
            return f"Cont. {secs}s"
        return "Cont. Timer"
    if "self-timer" in low or low == "self timer":
        secs, _ = _parse_timer_spec(t)
        return f"Timer {secs}s" if secs else "Self-timer"
    return None


def _extract_speed_badge(raw: str, prefix: str, fallback: str | None = None) -> str:
    low = raw.strip().lower()
    for suf, lbl in (("hi+", "Hi+"), (" hi", "Hi"), (" mid", "Mid"), (" lo", "Lo"), (" low", "Lo")):
        if low.endswith(suf) or f": {suf.strip()}" in low:
            return f"{prefix} {lbl}"
    return fallback if fallback is not None else prefix


def _parse_timer_spec(raw: str) -> tuple[str | None, str | None]:
    secs = imgs = None
    tokens = [tok for tok in re.split(r"[\s:]+", raw) if tok]
    for i, tok in enumerate(tokens):
        tl = tok.lower()
        if secs is None and (tl.startswith("sec") or tl == "s") and i > 0 and tokens[i - 1].isdigit():
            secs = tokens[i - 1]
        elif imgs is None and (tl.startswith("img") or tl.startswith("image")) and i > 0 and tokens[i - 1].isdigit():
            imgs = tokens[i - 1]
    return secs, imgs


def _parse_bracket_spec(raw: str) -> str | None:
    low = raw.lower()
    sign = "+" if ("plus" in low or raw.rstrip().endswith("+")) else ("-" if ("minus" in low or raw.rstrip().endswith("-")) else "")
    ev = imgs = None
    tokens = [tok for tok in re.split(r"[\s:]+", raw) if tok]
    for i, tok in enumerate(tokens):
        tl = tok.lower()
        if ev is None:
            if tl.endswith("ev") and tl[:-2] and all(c.isdigit() or c == "." for c in tl[:-2]):
                ev = f"{tl[:-2]}EV"
                continue
            if tl == "ev" and i > 0 and all(c.isdigit() or c == "." for c in tokens[i - 1]):
                ev = f"{tokens[i - 1]}EV"
                continue
        if imgs is None and (tl.startswith("img") or tl.startswith("image")) and i > 0 and tokens[i - 1].isdigit():
            imgs = tokens[i - 1]
    if ev and imgs:
        return f"{ev} ×{imgs}{sign}"
    return ev


def _wb_axis(name: str) -> str | None:
    low = (name or "").lower()
    if not any(p in low for p in ("wb fine-tune", "white balance adjustment", "white balance:")):
        return None
    if "A-B" in name:
        return "A-B"
    if "G-M" in name:
        return "G-M"
    return None


def _is_kelvin_setting(s: dict) -> bool:
    vals = s.get("values") or []
    if len(vals) < 10:
        return False
    low = (s.get("name") or "").lower()
    if "kelvin" not in low and "color temp" not in low and "c.temp" not in low:
        return False
    def _is_k(lbl: str) -> bool:
        t = str(lbl).strip().upper()
        return t.endswith("K") and t[:-1].strip().isdigit()
    return _is_k(vals[0][1]) and _is_k(vals[-1][1])


def _is_ordered_scale(s: dict) -> bool:
    vals = s.get("values") or []
    if len(vals) < 6:
        return False
    nums = 0
    for _, lbl in vals:
        t = str(lbl).strip().lower()
        if re.match(r"^[+-]?\d+(?:\.\d+)?(?:\s*(?:ev|k|fps|p|s|sec|%|mm|db|hz|iso))?$", t):
            nums += 1
    return nums * 2 >= len(vals)


def _checkbox_pair(s: dict) -> tuple[int, int] | None:
    vals = s.get("values") or []
    if not s.get("scalar", True) or len(vals) != 2:
        return None
    (v0, l0), (v1, l1) = vals[0], vals[1]
    a, b = str(l0).strip().lower(), str(l1).strip().lower()
    if "timeout" in a or "timeout" in b or (a, b) in (("yes", "no"), ("no", "yes"), ("set once", "never set"), ("never set", "set once")):
        return None
    if a in _POS_LABELS and b in _NEG_LABELS:
        return (int(v0), int(v1))
    if b in _POS_LABELS and a in _NEG_LABELS:
        return (int(v1), int(v0))
    sa = str(l0).count("★")
    sb = str(l1).count("★")
    if 1 <= sa <= 5 and "off" not in a and (b == "★off" or b in _NEG_LABELS):
        return (int(v0), int(v1))
    if 1 <= sb <= 5 and "off" not in b and (a == "★off" or a in _NEG_LABELS):
        return (int(v1), int(v0))
    if a == "★off" and b in _NEG_LABELS:
        return (int(v0), int(v1))
    if b == "★off" and a in _NEG_LABELS:
        return (int(v1), int(v0))
    return None


def _rating_star_tag(s: dict) -> str | None:
    nm = s.get("name") or ""
    low = nm.lower()
    vals = s.get("values") or []
    if "★off" in low or low.endswith("rating off") or low.endswith("off selecting"):
        return "★OFF"
    if any(str(l).strip().lower() == "★off" for _, l in vals) and not any(
        "off" not in str(l).lower() and 1 <= str(l).count("★") <= 5 for _, l in vals
    ):
        return "★OFF"
    n = nm.count("★")
    if not (1 <= n <= 5):
        for d in (5, 4, 3, 2, 1):
            if f"rating {d}" in low:
                n = d
                break
    if not (1 <= n <= 5):
        for _, l in vals:
            t = str(l).strip()
            if "off" not in t.lower() and 1 <= t.count("★") <= 5:
                n = t.count("★")
                break
    return "★" * n if 1 <= n <= 5 else None


def _short_control_label(name: str) -> str:
    tail = name.split(": ", 1)[1].strip() if ": " in name else name.strip()
    for suf in (" Button", " Btn"):
        if tail.endswith(suf):
            tail = tail[: -len(suf)].strip()
            break
    if tail.startswith("Custom Button "):
        return "C" + tail[len("Custom Button "):]
    return tail


def _classify_surface(name: str) -> str:
    tail = name.split(": ", 1)[1] if ": " in name else name
    low = tail.lower()
    if "dial" in low or "wheel" in low:
        return "dials"
    if any(w in low for w in ("focus hold", "lens", "ring")):
        return "lens"
    words = [w for w in re.split(r"[^a-z0-9]+", low) if w]
    if any(w in low for w in ("multi-slc", "joystick", "d-pad")) or any(
        w in ("center", "up", "down", "left", "right") for w in words
    ):
        return "dpad"
    if "custom button 5" in low or low == "c5":
        return "front"
    if (
        "custom button 1" in low
        or "custom button 2" in low
        or " c1" in low
        or " c2" in low
        or low.startswith(("c1", "c2"))
        or any(w in low for w in ("product showcase", "background defocus", "movie", "rec ", "shutter", "top"))
    ):
        return "top"
    return "rear"


def _resolve_panel_surfaces(controls: list[dict], by_key: dict[str, dict]) -> None:
    def _tail(c: dict) -> str:
        nm = (by_key[c["key"]].get("name") or "")
        return (nm.split(": ", 1)[1] if ": " in nm else nm).strip().lower()

    if any("custom button 6" in _tail(c) for c in controls):
        for c in controls:
            t = _tail(c)
            if any(x in t for x in ("custom button 5", "custom button 6", "custom button 7")):
                c["surface"] = "top"
        return
    ael = next((i for i, c in enumerate(controls) if "ael" in _tail(c) or "af-on" in _tail(c)), None)
    c34 = next(
        (i for i, c in enumerate(controls) if any(x in _tail(c) for x in ("custom button 3", "custom button 4", "fn "))),
        None,
    )
    if ael is not None and c34 is not None and ael < c34:
        for i, c in enumerate(controls):
            t = _tail(c)
            if "movie" in t or "custom button 1" in t:
                c["surface"] = "rear" if i < c34 else "top"


def _resolve_tab(tabs: list[str], needle: str, fallback: str) -> str:
    for t in tabs:
        if needle in t.lower():
            return t
    return fallback


def _categorize_option(label: str, tabs: list[str], label_to_tab: dict[str, str]) -> str:
    q = (label or "").strip().lower()
    if not q or q in ("not set", "off", "follow custom (still)", "follow custom (movie)"):
        return "Other"
    if q in label_to_tab:
        return label_to_tab[q]
    if any(k in q for k in ("wi-fi", "wifi", "bluetooth", "network", "smartphone", "remote", "usb", "stream", "lan", "cloud")):
        return _resolve_tab(tabs, "net", "Network")
    if any(k in q for k in ("playback", "protect", "rating", "delete", "ftp", "voice", "iptc", "crop", "clip flag", "send to", "enlarge", "slide")):
        return _resolve_tab(tabs, "play", "Playback")
    if any(k in q for k in ("focus", "af", "mf", "peaking", "tracking", "subject", "eye", "dmf", "spot", "zone")):
        return _resolve_tab(tabs, "focus", "Focus")
    if any(
        k in q for k in (
            "iso", "expos", "exp.", "meter", "flash", "white bal", "wb", "color", "colour", "creative",
            "picture prof", "zebra", "ael", "fel", "aperture", "shutter", "dro", "gamma", "lut",
            "flicker", "anti-flick", "step", "ev", "awb", "iris",
        )
    ):
        return _resolve_tab(tabs, "expos", "Exposure/Color")
    if any(
        k in q for k in (
            "disp", "monitor", "finder", "bright", "touch", "dial", "wheel", "menu", "power",
            "lock", "beep", "volume", "grid", "level", "custom", "fn", "live view", "panel", "deactivate",
        )
    ):
        return _resolve_tab(tabs, "setup", "Setup")
    if any(
        k in q for k in (
            "drive", "bracket", "interval", "zoom", "steadyshot", "silent", "shoot", "rec", "movie",
            "s&q", "aspect", "media", "folder", "memory", "pre-capture", "speed boost", "cnt sht",
            "pixel shift", "selftimer", "self-timer", "audio", "mic", "timecode", "marker", "raw",
            "jpeg", "heif", "file format", "aps-c", "recall", "release", "framing", "auto framing",
        )
    ):
        return _resolve_tab(tabs, "shoot", "Shooting")
    return "Other"


_EXACT_DISPLAY_NAMES = {
    "Exposure mode stored in the memory (P/A/S/M), the value the camera recalls": "Memory Recall Exposure Mode (P/A/S/M)",
    "Exposure mode last registered to a memory slot (P/A/S/M)": "Last Registered Exposure Mode (P/A/S/M)",
    "Finder Frame Rate (memory sets)": "Finder Frame Rate (Memory Recall)",
}

_AF_AREA_RANK = {
    "wide": 0,
    "zone": 1,
    "center": 2,
    "center fix": 2,
    "spot: xs": 3,
    "flexible spot xs": 3,
    "spot xs": 3,
    "spot: s": 4,
    "flexible spot s": 4,
    "spot s": 4,
    "spot: m": 5,
    "flexible spot m": 5,
    "spot m": 5,
    "spot: l": 6,
    "flexible spot l": 6,
    "spot l": 6,
    "spot: xl": 7,
    "flexible spot xl": 7,
    "spot xl": 7,
    "flexible spot": 7,
    "expand spot": 8,
    "expand flexible spot": 8,
    "expanded flexible spot": 8,
    "custom 1": 9,
    "custom 2": 10,
    "custom 3": 11,
    "custom": 12,
}


def _humanize_setting_name(name: str) -> str:
    if name in _EXACT_DISPLAY_NAMES:
        return _EXACT_DISPLAY_NAMES[name]
    if name.startswith("IS Valid Copy Target Image "):
        tail = name[len("IS Valid Copy Target Image "):]
        if " " in tail:
            kind, rest = tail.split(" ", 1)
            s = f"Copy: Target Img ({kind}) {rest}"
        else:
            s = f"Copy: Target Img ({tail})"
    elif name.startswith("Focus Area remembered ("):
        rest = name[len("Focus Area remembered ("):]
        s = f"Focus Area ({rest[0].upper()}{rest[1:]}" if rest else name
    elif name.startswith("Custom area remembered ("):
        rest = name[len("Custom area remembered ("):]
        s = f"Registered AF Area ({rest[0].upper()}{rest[1:]}" if rest else name
    elif name.endswith(" (one slot)"):
        s = name[: -len(" (one slot)")] + " (Single / Simult.)"
    elif name.endswith(" (one slot, copy)"):
        s = name[: -len(" (one slot, copy)")] + " (Single / Simult.)"
    else:
        s = name
    if s.endswith(" (box)"):
        return s[: -len(" (box)")]
    if " (vertical, orientation 1)" in s:
        s = s.replace(" (vertical, orientation 1)", " (vertical, grip up)")
    if " (vertical, orientation 2)" in s:
        s = s.replace(" (vertical, orientation 2)", " (vertical, grip down)")
    if s.endswith(", copy)"):
        s = s[: -len(", copy)")] + ")"
    if s.endswith(" (copy)"):
        s = s[: -len(" (copy)")]
    s = (
        s.replace("; grid index)", ")")
        .replace(", grid index)", ")")
        .replace(", grid index, ", ", ")
        .replace(" (grid index)", "")
    )
    return s


def _attach_display_names(settings: list[dict]) -> None:
    for s in settings:
        nm = s.get("name") or ""
        if not nm:
            continue
        disp = _humanize_setting_name(nm)
        if disp and disp != nm:
            s["display_name"] = disp


def _attach_number_formats(settings: list[dict]) -> None:
    for s in settings:
        row0 = (s.get("row") or [None])[0]
        nm = s.get("name") or ""
        low = nm.lower()
        axis = _wb_axis(nm)
        if axis is not None and s.get("range"):
            lo, hi = s["range"]
            neg_ch, pos_ch = ("B", "A") if axis == "A-B" else ("M", "G")
            nf: dict = {"kind": "directional", "negative": neg_ch, "positive": pos_ch, "zero": "0"}
            if abs(hi) >= 1000:
                nf["divide"] = 1000
                nf["decimals"] = 1
            s["number_format"] = nf
        elif (
            s.get("range")
            and not s.get("shown_as")
            and (s.get("unit") or "") in ("", "sec", "s")
            and row0 in ("Interval Shoot Func.", "BULB Timer Settings")
            and any(w in low for w in ("start time", "shooting interval", "exposure time"))
        ):
            s["number_format"] = {"kind": "mm_ss"}
        elif row0 == "User Bit Preset" and s.get("range") == [0, 255]:
            s["number_format"] = {"kind": "hex_byte"}
        elif "aperture" in low and not s.get("shown_as") and s.get("range") and s["range"][1] >= 100:
            s["number_format"] = {"kind": "f_number", "divide": 100, "decimals": 1}


def _attach_display_labels(settings: list[dict]) -> None:
    for s in settings:
        row0 = (s.get("row") or [None])[0]
        nm = (s.get("name") or "").lower()
        if not (row0 in ("Shoot Mode", "S&Q Shoot Mode", "Exposure Mode") or nm.startswith("exposure mode") or nm.startswith("shoot mode")):
            continue
        vals = s.get("values") or []
        if not vals:
            continue
        present = {int(c) for c, _ in vals}
        has_p_at_2 = any(int(c) == 2 and (str(l) == "P" or "Program" in str(l)) for c, l in vals)
        has_p_at_1 = any(int(c) == 1 and (str(l) == "P" or "Program" in str(l)) for c, l in vals)
        has_mem_at_6 = any(int(c) == 6 and "memory recall" in str(l).lower() for c, l in vals)
        table = _MODE_TABLE_P_AT_2 if has_p_at_2 else (_MODE_TABLE_P_AT_1 if (has_p_at_1 and not has_mem_at_6) else None)
        if not table:
            continue
        extra = [[int(c), lbl] for c, lbl in sorted(table.items()) if c not in present]
        if extra:
            s["display_labels"] = extra


def _attach_short_labels(settings: list[dict]) -> None:
    for s in settings:
        row = s.get("row") or []
        row0 = row[0] if row else None
        nm = (s.get("name") or "").lower()
        vals = s.get("values") or []
        if not vals:
            continue
        if row0 in ("Shoot Mode", "S&Q Shoot Mode", "Exposure Mode") or nm.startswith("exposure mode") or nm.startswith("shoot mode"):
            shorts = []
            seen: set[int] = set()
            for code, lbl in list(vals) + list(s.get("display_labels") or []):
                ic = int(code)
                if ic in seen:
                    continue
                sc = _short_mode_code(str(lbl))
                if sc:
                    shorts.append([ic, sc])
                    seen.add(ic)
            if shorts:
                s["short_labels"] = shorts
            continue
        shorts = []
        if row0 == "Focus Area" or nm.startswith("focus area"):
            for code, lbl in vals:
                sc = _short_focus_area_badge(str(lbl))
                if sc:
                    shorts.append([int(code), sc])
        elif "raw file type" in nm:
            for code, lbl in vals:
                sc = _short_raw_file_type_badge(str(lbl))
                if sc:
                    shorts.append([int(code), sc])
        elif row == ["White Balance"] or nm.startswith("white balance"):
            for code, lbl in vals:
                sc = _short_wb_badge(str(lbl))
                if sc:
                    shorts.append([int(code), sc])
        elif nm == "drive mode" or (row == ["Drive Mode"] and not s.get("under_option")):
            for code, lbl in vals:
                sc = _short_drive_badge(str(lbl))
                if sc:
                    shorts.append([int(code), sc])
        elif s.get("group") == "Drive Mode":
            if "cont. shooting speed" in nm or "continuous speed" in nm or "continuous shooting speed" in nm or nm in ("drive mode / continuous shooting", "drive mode cont. shooting", "drive mode cont. shooting limited"):
                for code, lbl in vals:
                    sc = _extract_speed_badge(str(lbl), "Cont.")
                    if sc != "Cont.":
                        shorts.append([int(code), sc])
            elif "single burst" in nm:
                for code, lbl in vals:
                    sc = _extract_speed_badge(str(lbl), "Burst", fallback="Single Burst")
                    shorts.append([int(code), sc])
            elif "continuous self-timer" in nm or "cont. self timer" in nm or "self-timer(cont" in nm:
                for code, lbl in vals:
                    secs, imgs = _parse_timer_spec(str(lbl))
                    if secs and imgs:
                        shorts.append([int(code), f"Timer {secs}s ×{imgs}"])
                    elif secs:
                        shorts.append([int(code), f"Cont. {secs}s"])
            elif "self-timer delay" in nm or "self-timer(single" in nm or "drive mode self timer" in nm:
                for code, lbl in vals:
                    secs, _ = _parse_timer_spec(str(lbl))
                    if secs:
                        shorts.append([int(code), f"Timer {secs}s"])
            elif "white balance bracket" in nm or "wb bracket" in nm:
                for code, lbl in vals:
                    vl = str(lbl).strip().lower()
                    if vl.endswith("hi"):
                        shorts.append([int(code), "WB BRK Hi"])
                    elif vl.endswith("lo"):
                        shorts.append([int(code), "WB BRK Lo"])
            elif "dro bracket" in nm or "dro adv bracket" in nm:
                for code, lbl in vals:
                    vl = str(lbl).strip().lower()
                    if vl.endswith("hi"):
                        shorts.append([int(code), "DRO BRK Hi"])
                    elif vl.endswith("lo"):
                        shorts.append([int(code), "DRO BRK Lo"])
            elif "cont. bracket" in nm or "bracket multi" in nm:
                for code, lbl in vals:
                    spec = _parse_bracket_spec(str(lbl))
                    if spec:
                        shorts.append([int(code), f"BRK C {spec}"])
            elif "single bracket" in nm or "bracket single" in nm:
                for code, lbl in vals:
                    spec = _parse_bracket_spec(str(lbl))
                    if spec:
                        shorts.append([int(code), f"BRK S {spec}"])
        if shorts:
            s["short_labels"] = shorts


def _attach_per_body(settings: list[dict]) -> None:
    for s in settings:
        if _is_expert_only(s):
            continue
        row = s.get("row") or []
        nm_low = (s.get("name") or "").lower()
        if (
            (row and row[0] == "Exposure Std. Adjust")
            or row in (["File/Folder Settings", "Set File Name"], ["File Settings", "Title Name Settings"])
            or nm_low in ("file name (prefix)", "title name")
        ):
            s["per_body"] = True


def _attach_slot_labels(settings: list[dict]) -> None:
    for s in settings:
        if s.get("count") == 4 and (s.get("name") or "").startswith("Recall Custom hold"):
            s["slot_labels"] = ["Hold 1", "Hold 2", "Hold 3", "Hold 4"]
            s["expert_indices"] = [3]


def _attach_grid_2d(settings: list[dict]) -> None:
    by_opt_ab: dict[tuple[str, str, str], dict] = {}
    by_opt_gm: dict[tuple[str, str, str], dict] = {}
    ab_any_by_opt: dict[str, dict] = {}
    kelvin_by_opt: dict[str, str] = {}
    for s in settings:
        opt = s.get("under_option") or ""
        if _is_kelvin_setting(s) and opt and opt not in kelvin_by_opt:
            kelvin_by_opt[opt] = s["key"]
        axis = _wb_axis(s.get("name") or "")
        if axis == "A-B":
            by_opt_ab[(opt, s["area"], s.get("name") or "")] = s
            if opt and (opt not in ab_any_by_opt or (ab_any_by_opt[opt].get("copy_of") and not s.get("copy_of"))):
                ab_any_by_opt[opt] = s
        elif axis == "G-M":
            by_opt_gm[(opt, s["area"], s.get("name") or "")] = s

    gm_by_opt_area: dict[tuple[str, str], list[dict]] = {}
    gm_global_by_opt: dict[str, str] = {}
    for (opt, area, _), g in by_opt_gm.items():
        gm_by_opt_area.setdefault((opt, area), []).append(g)
        if area == "global" and g.get("in_sets") and opt:
            gm_global_by_opt.setdefault(opt, g["key"])

    used_gm: set[str] = set()
    for (opt, area, nm), ab in sorted(by_opt_ab.items()):
        gm_exact = nm.replace("A-B", "G-M", 1)
        gm = by_opt_gm.get((opt, area, gm_exact))
        if gm is None:
            cands = gm_by_opt_area.get((opt, area)) or []
            gm = cands[0] if cands else None
        if gm is None:
            continue
        used_gm.add(gm["key"])
        ab_g: dict = {"axis": "x", "with": gm["key"], "grid_divisions": 14}
        gm_g: dict = {"axis": "y", "with": ab["key"], "grid_divisions": 14}
        if ab.get("range"):
            ab_g["bounds"] = list(ab["range"])
            if ab["range"] == [-14000, 14000]:
                ab_g["pad_bounds"] = [-7000, 7000]
        if gm.get("range"):
            gm_g["bounds"] = list(gm["range"])
            if gm["range"] == [-14000, 14000]:
                gm_g["pad_bounds"] = [-7000, 7000]
        if opt in kelvin_by_opt:
            ab_g["kelvin_key"] = kelvin_by_opt[opt]
            gm_g["kelvin_key"] = kelvin_by_opt[opt]
        if gm["area"] == "set" and opt in gm_global_by_opt:
            gm_g["sync_global_key"] = gm_global_by_opt[opt]
        ab["grid_2d"] = ab_g
        gm["grid_2d"] = gm_g

    for (opt, _area, _nm), gm in sorted(by_opt_gm.items()):
        if gm["key"] in used_gm or opt not in ab_any_by_opt:
            continue
        gm_g = {"axis": "y", "with": ab_any_by_opt[opt]["key"], "grid_divisions": 14}
        if gm.get("range"):
            gm_g["bounds"] = list(gm["range"])
            if gm["range"] == [-14000, 14000]:
                gm_g["pad_bounds"] = [-7000, 7000]
        if opt in kelvin_by_opt:
            gm_g["kelvin_key"] = kelvin_by_opt[opt]
        gm_g["live_only_note"] = (
            "For Custom WB 1–3, Live settings in a settings file store only the G–M shift "
            "(the A–B shift stays with the custom WB reading on the camera body; Memory slots store both axes). "
            "Base Kelvin (K) is captured optically via [Custom Setup] — choose C.Temp./Filter to dial a K value."
        )
        gm["grid_2d"] = gm_g


def _parse_bracket_label(label: str) -> tuple[str, str] | None:
    trimmed = str(label or "").strip()
    body = trimmed.rsplit(": ", 1)[1].strip() if ": " in trimmed else trimmed
    if body.endswith(")") and " (" in body:
        body = body.rsplit(" (", 1)[0].strip()
    up = body.upper()
    ev_idx = up.find("EV")
    if ev_idx < 0:
        return None
    ev_raw = body[:ev_idx].strip()
    if not ev_raw or not all(ch.isdigit() or ch == "." for ch in ev_raw):
        return None
    ev_step = f"{ev_raw} EV"
    rest = body[ev_idx + 2:].strip()
    if not rest:
        return None
    m = re.match(r"^(\d+)(.*)$", rest)
    if not m:
        return None
    count_digits, after_cnt = m.group(1), m.group(2).strip().lower()
    if count_digits == "2":
        if after_cnt.endswith("+") or "plus" in after_cnt:
            col = "2+"
        elif after_cnt.endswith(("-", "−")) or "minus" in after_cnt:
            col = "2−"
        else:
            return None
    else:
        col = count_digits
    return (ev_step, col)


def _parse_scale_number(raw: str) -> bool:
    t = str(raw or "").strip()
    if not t:
        return False
    main = t.split("(", 1)[0].strip()
    if main.startswith("ISO "):
        s = main[4:].strip()
    elif len(main) >= 2 and main[0] in ("F", "f") and main[1].isdigit():
        s = main[1:]
    else:
        s = main
    core = s.strip()
    for suf in (" seconds", " second", " EV", "EV", " fps", "fps", " mm", "mm", " dB", "dB", " Hz", "Hz", " K", "K", " s", "s", "%", '"'):
        if core.endswith(suf):
            core = core[: -len(suf)].strip()
            break
    core = core.lstrip("+-−").strip()
    if not core:
        return False
    if "/" in core:
        num, den = core.split("/", 1)
        try:
            nf, df = float(num.strip()), float(den.strip())
        except ValueError:
            return False
        return nf == nf and df == df and abs(nf) != float("inf") and abs(df) != float("inf") and df != 0.0
    try:
        x = float(core)
    except ValueError:
        return False
    return x == x and abs(x) != float("inf")


def _is_scale_endpoint(raw: str) -> bool:
    return str(raw or "").strip().upper() in ("AUTO", "OFF", "BULB", "STD", "STANDARD", "—")


def _attach_scale_and_sentinels(settings: list[dict]) -> None:
    for s in settings:
        vals = s.get("values") or []
        if len(vals) >= 10 and not s.get("option_tree"):
            numeric = 0
            endpoints = 0
            for _, lbl in vals:
                if _parse_scale_number(str(lbl)):
                    numeric += 1
                elif _is_scale_endpoint(str(lbl)):
                    endpoints += 1
            if numeric >= 6 and (numeric + endpoints) * 4 >= len(vals) * 3:
                s["ordered_scale"] = True
        no = s.get("not_offered") or []
        emp = sorted({int(n["value"]) for n in no if n.get("held") and n.get("label") == "(empty)"})
        if emp:
            s["empty_sentinel_values"] = emp


def _attach_modes_labels(settings: list[dict]) -> None:
    for s in settings:
        raw = str(s.get("modes") or "").strip()
        if not raw:
            continue
        parts = []
        for p in raw.split(","):
            t = p.strip()
            if not t:
                continue
            if t in ("still image", "still images", "stills"):
                parts.append("Stills")
            elif t in ("movie", "movies"):
                parts.append("Movie")
            else:
                parts.append(t)
        if parts:
            s["modes_label"] = ", ".join(parts)


def _build_diagnostics() -> dict:
    return {
        "login_hover": "The user name and password set on the camera (Access Authen. Settings)",
        "switch_usb_hover": "Set the link to USB (camera in PC Remote) and read the camera",
        "net_service_weak_detail": (
            "Signal or latency is degraded and the camera's remote control port did not answer. "
            "Move closer to the router/camera, turn Remote Shooting On, and leave it on the shooting screen."
        ),
        "net_service_down_detail": (
            "The camera is on Wi-Fi/LAN, but its remote control port refused or timed out. "
            "Turn Remote Shooting On, leave the camera on the shooting screen, and verify Local Network permission."
        ),
        "causes": {
            "download_refused_memory_recall": (
                "The camera refused to give its settings file because it is in Memory Recall "
                "(mode dial 1, 2, or 3, or M1–M4). Switch to P, A, S, M, or Auto on the shooting screen and try again."
            ),
            "upload_refused_memory_recall": (
                "The camera refused the file because it is in Memory Recall "
                "(mode dial 1, 2, or 3, or M1–M4), so nothing was written. "
                "Switch to P, A, S, M, or Auto on the shooting screen and try again."
            ),
            "download_refused": (
                "The camera refused to give its settings file. Switch to P, A, S, M, or Auto "
                "(not mode dial on 1, 2, or 3, or M1–M4 Memory Recall), leave it on the shooting screen "
                "(not in a menu or playback) with an unlocked memory card in, and try again."
            ),
            "upload_refused": (
                "The camera refused the file, so nothing was written to it. Switch to P, A, S, M, or Auto "
                "(not mode dial on 1, 2, or 3, or M1–M4 Memory Recall), leave it on the shooting screen "
                "(not in a menu or playback) with an unlocked memory card in, and try again."
            ),
        },
    }


def _attach_bracket_grids(settings: list[dict]) -> None:
    col_order = ["3", "5", "7", "9", "2+", "2−"]
    for s in settings:
        vals = s.get("values") or []
        if not s.get("scalar", True) or len(vals) < 12:
            continue
        ev_steps: list[str] = []
        cols_seen: list[str] = []
        cells: dict[tuple[str, str], tuple[int, str]] = {}
        parsed_count = 0
        for code, lbl in vals:
            lbl_s = str(lbl)
            parsed = _parse_bracket_label(lbl_s)
            if not parsed:
                continue
            ev, col = parsed
            parsed_count += 1
            if ev not in ev_steps:
                ev_steps.append(ev)
            if col not in cols_seen:
                cols_seen.append(col)
            is_legacy = bool(re.search(r"\((?:HW|old)\)\s*$", lbl_s, re.I))
            prev = cells.get((ev, col))
            if prev is None or (not is_legacy and bool(re.search(r"\((?:HW|old)\)", prev[1], re.I))):
                cells[(ev, col)] = (int(code), lbl_s)
        if parsed_count < 12 or len(ev_steps) < 2 or len(cols_seen) < 2:
            continue
        ev_steps.sort(key=lambda a: float(a[:-3]) if a.endswith(" EV") else 99.0)
        ordered_cols = [c for c in col_order if c in cols_seen] + [c for c in cols_seen if c not in col_order]
        s["bracket_grid"] = {
            "rows": ev_steps,
            "cols": ordered_cols,
            "cells": [{"row": ev, "col": col, "value": val} for (ev, col), (val, _) in cells.items()],
        }


def _attach_coord_pairs(settings: list[dict]) -> None:
    by_norm_name: dict[tuple[str, str], dict] = {}
    for s in settings:
        by_norm_name[(s["area"], (s.get("name") or "").lower())] = s
    fa_primary = next(
        (s["key"] for s in settings if not _is_expert_only(s) and not s.get("copy_of") and (s.get("row") or []) == ["Focus Area"]),
        None,
    )

    def _finish_cp(s: dict, cp: dict) -> dict:
        rng = s.get("range")
        if s.get("frame") or not rng or (rng[0] >= 0 and rng[1] <= 639):
            cp["canvas"] = [640, 480]
        if fa_primary and s.get("frame"):
            cp["focus_area_key"] = fa_primary
        return cp

    for s in settings:
        if "coord_pair" in s:
            continue
        fr = s.get("frame")
        if isinstance(fr, dict) and fr.get("axis") in ("x", "y") and fr.get("with"):
            cp: dict = {"axis": fr["axis"], "with": fr["with"]}
            nm = s.get("name") or ""
            pos = nm.find("Position X")
            if pos < 0:
                pos = nm.find("position X")
            if pos > 0 and "custom" in nm[:pos].lower():
                prefix = nm[:pos].strip()
                w = by_norm_name.get((s["area"], f"{prefix} osd width".lower()))
                h = by_norm_name.get((s["area"], f"{prefix} osd height".lower()))
                if w:
                    cp["width_key"] = w["key"]
                if h:
                    cp["height_key"] = h["key"]
            s["coord_pair"] = _finish_cp(s, cp)
            continue
        nm = s.get("name") or ""
        m = _RE_COORD.match(nm)
        if not m:
            continue
        axis_ch = m.group(3).upper()
        partner_ch = "Y" if axis_ch == "X" else "X"
        partner_nm = nm[: m.start(3)] + partner_ch + nm[m.end(3):]
        partner = by_norm_name.get((s["area"], partner_nm.lower()))
        if not partner:
            continue
        cp = {"axis": axis_ch.lower(), "with": partner["key"]}
        if axis_ch == "X" and "custom" in m.group(1).lower():
            prefix = m.group(1).strip()
            w = by_norm_name.get((s["area"], f"{prefix} osd width".lower()))
            h = by_norm_name.get((s["area"], f"{prefix} osd height".lower()))
            if w:
                cp["width_key"] = w["key"]
            if h:
                cp["height_key"] = h["key"]
        s["coord_pair"] = _finish_cp(s, cp)


def _attach_picker_categories(doc: dict) -> None:
    tabs = list(doc.get("tabs") or [])
    settings = doc.get("settings") or []
    label_to_tab: dict[str, str] = {}
    for s in settings:
        tab = s.get("row_tab") or s.get("tab") or ""
        for k in [s.get("name") or ""]:
            if k:
                label_to_tab.setdefault(k.lower(), tab)
        row = s.get("row") or []
        if row:
            label_to_tab.setdefault(row[-1].lower(), tab)
            label_to_tab.setdefault(row[0].lower(), tab)

    def _is_ctrl(s: dict) -> bool:
        row0 = (s.get("row") or [None])[0]
        grp = (s.get("group") or "").lower()
        nm = (s.get("name") or "").lower()
        return (
            row0 in ("Custom Key/Dial Set.", "Custom Key Setting", "Fn Menu Settings", "My Dial Settings", "Add Item")
            or grp == "my menu"
            or any(x in grp for x in ("custom key", "fn menu", "my dial", "dial customize"))
            or any(x in nm for x in ("custom key", "fn menu", "my dial", "c button"))
        )

    for s in settings:
        vals = s.get("values") or []
        if s.get("option_tree") or _is_ordered_scale(s):
            continue
        if not (len(vals) >= 22 and _is_ctrl(s)):
            continue
        buckets: dict[str, list[int]] = {}
        for code, lbl in vals:
            cat = _categorize_option(str(lbl), tabs, label_to_tab)
            buckets.setdefault(cat, []).append(int(code))
        if len(buckets) <= 1:
            continue
        ordered = sorted(
            buckets.items(),
            key=lambda kv: (2, 0) if kv[0] == "Other" else ((0, tabs.index(kv[0])) if kv[0] in tabs else (1, 0)),
        )
        s["picker_categories"] = [[cat, codes] for cat, codes in ordered]


def _build_shoot_mode_dial(doc: dict, settings: list[dict]) -> dict | None:
    dial_s = next(
        (s for s in settings if s.get("area") == "global" and (s.get("name") or "").lower() == "shooting mode dial"),
        None,
    )
    out: dict = {}
    if dial_s:
        out["override_key"] = dial_s["key"]
        for code, lbl in dial_s.get("values") or []:
            if str(lbl).strip().lower() == "set with menu":
                out["menu_override_value"] = int(code)
                out["menu_override_label"] = str(lbl)
                break
        mode_keys = [
            s["key"]
            for s in settings
            if s.get("area") == "global"
            and (
                (s.get("row") or [None])[0] == "Shoot Mode"
                or s.get("name") == "Exposure mode (P/A/S/M)"
                or (s.get("name") or "").startswith("Shoot Mode Dial")
            )
            and not (s.get("row_menus") and all(m in ("Movie", "S&Q") for m in s["row_menus"]))
        ]
        if mode_keys:
            out["shoot_mode_keys"] = mode_keys
    mr_keys: dict[str, str] = {}
    badge_prefixes: dict[str, str] = {}
    for s_set in (doc.get("camera") or {}).get("main_tiles") or []:
        sname = s_set.get("name") or ""
        if not sname:
            continue
        for t in s_set.get("tiles") or []:
            if t.get("role") == "shoot_mode":
                if t.get("caption") == "S&Q Shoot Mode":
                    badge_prefixes[sname] = "S&Q "
                cand = next(
                    (
                        s for s in settings
                        if not s.get("in_sets")
                        and any(str(l).startswith("MR") and str(l) != "MR" for _, l in (s.get("short_labels") or []))
                        and (
                            ("movie" in (s.get("name") or "").lower()) if sname == "Movie"
                            else (("s&q" in (s.get("name") or "").lower() or "s q" in (s.get("name") or "").lower()) if sname in ("S&Q", "Time-lapse")
                                  else ("movie" not in (s.get("name") or "").lower() and "s&q" not in (s.get("name") or "").lower() and "s q" not in (s.get("name") or "").lower()))
                        )
                    ),
                    None,
                )
                if cand is None:
                    cand = next(
                        (s for s in settings if not s.get("in_sets") and any(str(l).startswith("MR") and str(l) != "MR" for _, l in (s.get("short_labels") or []))),
                        None,
                    )
                if cand:
                    mr_keys[sname] = cand["key"]
                break
    if mr_keys:
        out["mr_keys"] = mr_keys
    if badge_prefixes:
        out["badge_prefixes"] = badge_prefixes
    return out or None


def _build_memory_filled(doc: dict, settings: list[dict]) -> dict | None:
    try:
        from camkit import definitions
        cam_p = definitions.camera_file(definitions.key(doc))
        if cam_p.exists():
            raw = json.loads(cam_p.read_text(encoding="utf-8"))
            fm = (raw.get("not_by_file") or {}).get("filled_mark")
            if isinstance(fm, dict) and fm.get("record") and fm.get("values"):
                rec = fm["record"].lower()
                # Match set: or global: key
                for prefix in ("set:", "global:"):
                    if any(s["key"] == f"{prefix}{rec}" for s in settings):
                        return {"key": f"{prefix}{rec}", "filled_values": [int(v) for v in fm["values"]]}
    except (ImportError, KeyError, IndexError, TypeError, ValueError, OSError):
        pass
    for s in settings:
        if (s.get("name") or "").lower() == "memory slot filled":
            filled = [int(c) for c, l in (s.get("values") or []) if "empty" not in str(l).lower() and "not" not in str(l).lower()]
            return {"key": s["key"], "filled_values": filled or [1, 2]}
    return None


def _build_memories_hud(doc: dict, settings: list[dict]) -> dict | None:
    exp = (doc.get("camera") or {}).get("exposure") or {}
    out: dict = {}
    if exp.get("memory_mode_key"):
        out["mode_key"] = exp["memory_mode_key"]
    elif exp.get("mode_key"):
        out["mode_key"] = exp["mode_key"]
    ap = exp.get("aperture") or {}
    if ap.get("memory_key"):
        out["aperture_key"] = ap["memory_key"]
    else:
        ap_fb = next((s["key"] for s in settings if s.get("in_sets") and (s.get("name") or "") == "Aperture (F-number)"), None)
        if ap_fb:
            out["aperture_key"] = ap_fb
    sh = exp.get("shutter") or {}
    if sh.get("memory_numerator_key"):
        out["shutter_num_key"] = sh["memory_numerator_key"]
    if sh.get("memory_denominator_key"):
        out["shutter_den_key"] = sh["memory_denominator_key"]
    if sh.get("memory_key"):
        out["shutter_key"] = sh["memory_key"]
    if (
        out.get("shutter_num_key")
        or out.get("shutter_den_key")
        or out.get("shutter_key")
        or sh
    ):
        out["shutter_caption"] = "Shutter"
    if out.get("aperture_key") or ap:
        out["aperture_caption"] = "Aperture"
    iso = exp.get("iso") or {}
    if iso.get("memory_key"):
        out["iso_key"] = iso["memory_key"]
    elif iso.get("key"):
        out["iso_key"] = iso["key"]
    if out.get("iso_key") or iso:
        out["iso_caption"] = "ISO"
    if exp.get("comp_key"):
        out["comp_key"] = exp["comp_key"]
        out["comp_caption"] = "EV"

    def _find_set(*row_labels: str) -> str | None:
        for rl in row_labels:
            for s in settings:
                if s.get("area") == "set" and not _is_expert_only(s) and (s.get("row") or [None])[0] == rl:
                    return s["key"]
        return None

    for field, rls in (
        ("wb_key", ("White Balance",)),
        ("focus_area_key", ("Focus Area",)),
        ("af_mode_key", ("Focus Mode",)),
        ("drive_key", ("Drive Mode",)),
        ("metering_key", ("Metering Mode",)),
        ("creative_look_key", ("Creative Look",)),
        ("picture_profile_key", ("Picture Profile",)),
        ("file_format_key", ("File Format", "Image Quality Settings")),
    ):
        hit = _find_set(*rls)
        if hit:
            out[field] = hit

    cam = doc.get("camera") or {}

    def _menu_for_mode(mode_name: str) -> str | None:
        low = mode_name.lower()
        for m in cam.get("menus") or []:
            m_modes = [str(x).lower() for x in (m.get("modes") or [])]
            if (
                str(m.get("mode") or "").lower() == low
                or low in m_modes
                or str(m.get("name") or "").lower() == low
            ):
                return m.get("name")
        return None

    def _tile_keys_in_mode(mode_name: str, *tile_captions: str) -> list[str]:
        low_m = mode_name.lower()
        for ts in cam.get("main_tiles") or []:
            if str(ts.get("name") or "").lower() != low_m:
                continue
            for tc in tile_captions:
                for t in ts.get("tiles") or []:
                    if str(t.get("caption") or "").lower() == tc.lower():
                        return [
                            k
                            for k in (t.get("memory_keys") or t.get("keys") or [])
                            if any(
                                x["key"] == k and (x.get("in_sets") or x.get("area") == "set")
                                for x in settings
                            )
                        ]
        return []

    def _mode_path_rank(mode_name: str, s: dict) -> int:
        low_m = mode_name.lower()
        text = " ".join([*(s.get("row") or []), s.get("group") or "", s.get("name") or ""]).lower()
        if low_m == "s&q":
            if "s&q" in text:
                return 0
            if "movie settings" in text or "time-lapse" in text or "stills" in text:
                return 2
            return 1
        if "time-lapse" in low_m or "interval" in low_m:
            if "time-lapse" in text or "interval" in text:
                return 0
            if "movie settings" in text or "s&q" in text or "stills" in text:
                return 2
            return 1
        if low_m == "movie":
            if "s&q" in text or "time-lapse" in text or "stills" in text:
                return 2
            if "movie" in text:
                return 0
            return 1
        if "s&q" in text or "time-lapse" in text or "movie" in text:
            return 2
        if "stills" in text:
            return 0
        return 1

    def _resolve_hud_item(
        cap: str,
        tile_caps: list[str],
        row_names: list[str],
        *,
        mode_name: str = "Stills",
        mode_menu: str | None = None,
        explicit_keys: list[str] | None = None,
    ) -> dict | None:
        ks: list[str] = list(explicit_keys or [])
        if not ks:
            for rn in row_names:
                candidates: list[tuple[tuple[int, int, int, int], str]] = []
                for s in settings:
                    if _is_expert_only(s) or s.get("copy_of"):
                        continue
                    if not s.get("in_sets") and s.get("area") != "set":
                        continue
                    s_menus = s.get("menus") or []
                    if mode_menu and s_menus and mode_menu not in s_menus:
                        continue
                    row = s.get("row") or []
                    nm = s.get("name") or ""
                    if len(row) == 1 and row[0] == rn:
                        match_rank = 0
                    elif row and row[-1] == rn:
                        match_rank = 1
                    elif nm == rn:
                        match_rank = 2
                    elif row and row[0] == rn:
                        match_rank = 3
                    else:
                        continue
                    path_rank = _mode_path_rank(mode_name, s)
                    menu_rank = 0 if (mode_menu and mode_menu in s_menus) else 1
                    under_rank = 1 if s.get("under_option") else 0
                    candidates.append(((path_rank, menu_rank, under_rank, match_rank), s["key"]))
                if candidates:
                    candidates.sort(key=lambda pair: pair[0])
                    best_key = candidates[0][1]
                    if best_key not in ks:
                        ks.append(best_key)
                    break
        if not tile_caps and not ks:
            return None
        item: dict = {"caption": cap}
        if tile_caps:
            item["tile_captions"] = tile_caps
        if ks:
            item["keys"] = ks[:3]
        return item

    stills_specs = [
        ("Drive Mode", ["Drive Mode"], ["Drive Mode"]),
        ("Focus Mode", ["Focus Mode"], ["Focus Mode"]),
        ("Focus Area", ["Focus Area"], ["Focus Area"]),
        ("WB", ["White Balance"], ["White Balance"]),
        ("Metering", [], ["Metering Mode"]),
        ("Look", [], ["Creative Look"]),
        ("DRO", [], ["D-Range Optimizer"]),
        ("Profile", [], ["Picture Profile"]),
        ("Format", ["Image Quality Settings", "Slot 1", "File Format"], ["File Format (one slot)", "File Format (Stills)", "File Format"]),
        ("Aspect", ["Aspect Ratio"], ["Aspect Ratio"]),
    ]
    movie_specs = [
        ("Rec Rate", ["Rec Frame Rate"], ["Rec Frame Rate"]),
        ("Format", ["File Format", "Slot 1"], ["File Format", "Movie File Format"]),
        ("Rec Set", ["Record Setting"], ["Record Setting"]),
        ("Focus Mode", ["Focus Mode"], ["Focus Mode"]),
        ("Focus Area", ["Focus Area"], ["Focus Area"]),
        ("WB", ["White Balance"], ["White Balance"]),
        ("Profile", [], ["Picture Profile", "Select LUT", "Log Shooting"]),
        ("Look", [], ["Creative Look"]),
        ("SteadyShot", [], ["SteadyShot"]),
        ("Metering", [], ["Metering Mode"]),
    ]
    sq_specs = [
        ("Rec Rate", [], ["Rec Frame Rate"]),
        ("S&Q FPS", [], ["S&Q Frame Rate", "Frame Rate"]),
        ("Format", ["File Format", "Slot 1"], ["File Format", "Movie File Format"]),
        ("Rec Set", ["S&Q Record Setting", "Record Setting"], ["S&Q Record Setting", "Record Setting"]),
        ("Focus Mode", ["Focus Mode"], ["Focus Mode"]),
        ("Focus Area", ["Focus Area"], ["Focus Area"]),
        ("WB", ["White Balance"], ["White Balance"]),
        ("Profile", [], ["Picture Profile", "Select LUT", "Log Shooting"]),
        ("Look", [], ["Creative Look"]),
        ("SteadyShot", [], ["SteadyShot"]),
        ("Metering", [], ["Metering Mode"]),
    ]
    timelapse_specs = [
        ("Rec Rate", [], ["Rec Frame Rate"]),
        ("Interval", [], ["Movie Interval Rec Interval Time", "Interval Time"]),
        ("Format", ["File Format", "Slot 1"], ["File Format", "Movie File Format"]),
        ("Rec Set", ["Record Setting"], ["Record Setting"]),
        ("Focus Mode", ["Focus Mode"], ["Focus Mode"]),
        ("Focus Area", ["Focus Area"], ["Focus Area"]),
        ("WB", ["White Balance"], ["White Balance"]),
        ("Profile", [], ["Picture Profile", "Select LUT", "Log Shooting"]),
        ("Look", [], ["Creative Look"]),
        ("SteadyShot", [], ["SteadyShot"]),
        ("Metering", [], ["Metering Mode"]),
    ]

    def _build_for(specs: list[tuple[str, list[str], list[str]]], mode_name: str) -> list[dict]:
        mm = _menu_for_mode(mode_name)
        low_m = mode_name.lower()
        fr_pair = (
            _tile_keys_in_mode(mode_name, "S&Q Frame Rate Settings")
            if low_m == "s&q"
            else _tile_keys_in_mode(mode_name, "Frame Rate Settings")
            if ("time-lapse" in low_m or "interval" in low_m)
            else []
        )
        items_out: list[dict] = []
        for c, t, r in specs:
            exp_ks: list[str] | None = None
            if fr_pair and c == "Rec Rate":
                exp_ks = [fr_pair[0]]
            elif len(fr_pair) >= 2 and c in ("S&Q FPS", "Interval"):
                exp_ks = [fr_pair[1]]
            res = _resolve_hud_item(
                c,
                t,
                r,
                mode_name=mode_name,
                mode_menu=mm,
                explicit_keys=exp_ks,
            )
            if res:
                items_out.append(res)
        return items_out

    si = _build_for(stills_specs, "Stills")
    vi = _build_for(movie_specs, "Movie")
    if si:
        out["stills_items"] = si
    if vi:
        out["video_items"] = vi

    mode_names: list[str] = []
    for m in ((cam.get("memory_sets") or {}).get("modes") or {}):
        if m not in mode_names:
            mode_names.append(m)
    for ts in cam.get("main_tiles") or []:
        m = ts.get("name")
        if m and m not in mode_names:
            mode_names.append(m)
    by_mode: dict[str, list[dict]] = {}
    for m in mode_names:
        low = m.lower()
        if low in ("stills", "still"):
            items = _build_for(stills_specs, m)
        elif low == "s&q":
            items = _build_for(sq_specs, m)
        elif "time-lapse" in low or "interval" in low:
            items = _build_for(timelapse_specs, m)
        else:
            items = _build_for(movie_specs, m)
        if items:
            by_mode[m] = items
    if by_mode:
        out["by_mode"] = by_mode
    return out or None


def _parse_nominal_fps(rate_label: str) -> float | None:
    core = str(rate_label or "").split("  [", 1)[0].strip().lower().replace("24 00p", "24.00p")
    if not core or core in ("-", "—"):
        return None
    if core.endswith("fps"):
        num_str = core[:-3].strip()
    elif core.endswith("p"):
        num_str = core[:-1].strip()
    else:
        return None
    try:
        raw = float(num_str)
    except ValueError:
        return None
    if raw <= 0:
        return None
    if abs(raw - 23.98) < 0.05:
        return 24.0
    if abs(raw - 29.97) < 0.05:
        return 30.0
    if abs(raw - 59.94) < 0.05:
        return 60.0
    if abs(raw - 119.88) < 0.1:
        return 120.0
    return raw


def _parse_interval_seconds(label: str) -> float | None:
    core = str(label or "").split("  [", 1)[0].strip().lower()
    if not core.endswith("s"):
        return None
    try:
        secs = float(core[:-1].strip())
    except ValueError:
        return None
    return secs if secs > 0 else None


def _rate_bucket(rate_label: str) -> tuple[str | None, str | None]:
    low = str(rate_label or "").split("  [", 1)[0].strip().lower().replace("24 00p", "24.00p")
    if low == "24.00p":
        return ("24.00p", "24p")
    return {
        "60p": ("60p", None), "59.94p": ("60p", None),
        "50p": ("50p", "60p"),
        "30p": ("30p", None), "29.97p": ("30p", None),
        "25p": ("25p", "30p"),
        "24p": ("24p", None), "23.98p": ("24p", None),
        "120p": ("120p", None), "119.88p": ("120p", None),
        "100p": ("100p", "120p"),
    }.get(low, (None, None))


def _record_setting_rates(name: str) -> list[str]:
    low = (name or "").lower()
    m = re.search(r"\(([^)]+)\)", low)
    span = m.group(1) if m else low
    rates: list[str] = []
    for part in span.replace("24 00p", "24.00p").split():
        for sub in part.split("/"):
            tok = sub.strip()
            if tok.endswith("p") and tok[:-1].replace(".", "", 1).isdigit():
                rates.append(tok)
    return rates


def _build_drive_mode(settings: list[dict], cam: dict | None = None) -> dict | None:
    by_key = {s["key"]: s for s in settings}
    drive_s = None
    for ts in (cam or {}).get("main_tiles") or []:
        for t in ts.get("tiles") or []:
            if t.get("role") == "drive_mode" or t.get("caption") == "Drive Mode":
                for k in t.get("keys") or []:
                    cand = by_key.get(k)
                    if cand and not _is_expert_only(cand) and len(cand.get("values") or []) >= 3:
                        drive_s = cand
                        break
            if drive_s:
                break
        if drive_s:
            break
    if not drive_s:
        drive_s = next(
            (s for s in settings if not _is_expert_only(s) and (s.get("row") or [None])[0] == "Drive Mode" and len(s.get("values") or []) >= 3),
            None,
        )
    if not drive_s:
        return None
    out: dict = {"key": drive_s["key"]}
    vals = drive_s.get("values") or []
    cont_vals = [int(c) for c, l in vals if ("cont. shooting" in str(l).lower() or "continuous shooting" in str(l).lower()) and "spd priority" not in str(l).lower() and "speed prior" not in str(l).lower()]
    speed_prio_vals = [int(c) for c, l in vals if "spd priority" in str(l).lower() or "speed prior" in str(l).lower()]
    burst_vals = [int(c) for c, l in vals if "single burst" in str(l).lower() or "burst shooting" in str(l).lower()]
    cont_timer_vals = [int(c) for c, l in vals if "self-timer(cont" in str(l).lower() or "cont. self timer" in str(l).lower()]
    single_timer_vals = [int(c) for c, l in vals if ("self-timer" in str(l).lower() or str(l).strip().lower() == "self timer") and int(c) not in cont_timer_vals]
    wb_brk_vals = [int(c) for c, l in vals if "white balance bracket" in str(l).lower() or "wb bracket" in str(l).lower()]
    dro_brk_vals = [int(c) for c, l in vals if "dro bracket" in str(l).lower() or "dro adv bracket" in str(l).lower()]
    for field, vlist in (
        ("speed_prio_values", speed_prio_vals),
        ("single_burst_values", burst_vals),
        ("cont_timer_values", cont_timer_vals),
        ("single_timer_values", single_timer_vals),
        ("wb_bracket_values", wb_brk_vals),
        ("dro_bracket_values", dro_brk_vals),
    ):
        if vlist:
            out[field] = vlist
    for lbl_field, present, lbl_val in (
        ("cont_label", cont_vals, "Continuous Shooting"),
        ("single_burst_label", burst_vals, "Single Burst Shooting"),
        ("cont_timer_label", cont_timer_vals, "Self-timer (Cont.)"),
        ("single_timer_label", single_timer_vals, "Self-timer (Single)"),
        ("wb_bracket_label", wb_brk_vals, "White Balance Bracket"),
        ("dro_bracket_label", dro_brk_vals, "DRO Bracket"),
    ):
        if present:
            out[lbl_field] = lbl_val
    cont_speed_s = next(
        (
            s for s in settings
            if not _is_expert_only(s)
            and ("cont. shooting speed" in (s.get("name") or "").lower() or "continuous speed" in (s.get("name") or "").lower())
            and (s.get("row") or [None])[0] == "Drive Mode"
        ),
        None,
    )
    if cont_speed_s and cont_vals:
        out["cont_speed_key"] = cont_speed_s["key"]
        out["cont_values"] = cont_vals
    elif cont_vals:
        out["cont_values"] = cont_vals

    def _find_dm(*names: str) -> str | None:
        want = {n.lower() for n in names}
        hit = next(
            (s for s in settings if s.get("group") == "Drive Mode" and (s.get("name") or "").lower() in want),
            None,
        )
        return hit["key"] if hit else None

    for field, cands in (
        ("burst_key", ("Drive Mode Single Burst Shooting",)),
        ("cont_timer_key", ("Drive memory - continuous self-timer variant", "Drive Mode / Self-timer(Cont.)", "Drive Mode Cont. Self Timer")),
        ("single_timer_key", ("Drive memory - self-timer delay", "Drive Mode / Self-timer(Single)", "Drive Mode Self Timer")),
        ("wb_bracket_key", ("Drive memory - white balance bracket step", "Drive Mode / White Balance Bracket", "Drive Mode White Balance Bracket")),
        ("dro_bracket_key", ("Drive memory - DRO bracket step", "Drive Mode / DRO Bracket", "Drive Mode DRO ADV Bracket")),
    ):
        hit = _find_dm(*cands)
        if hit:
            out[field] = hit
    if not out.get("cont_speed_key"):
        hit = _find_dm(
            "Drive memory - continuous shooting speed",
            "Drive Mode / Continuous Shooting",
            "Drive Mode Cont. Shooting",
            "Drive Mode Cont. Shooting Limited",
        )
        if hit:
            out["cont_speed_key"] = hit
    esh: dict[str, str] = {}
    for spd, cands in (
        ("Hi+", ("Hi+(E-Shutter)", "Hi+ (E-Shutter)", "Hi+")),
        ("Hi", ("Hi(E-Shutter)", "Hi (E-Shutter)", "Hi")),
        ("Mid", ("Mid(E-Shutter)", "Mid (E-Shutter)", "Mid")),
        ("Lo", ("Lo(E-Shutter)", "Lo (E-Shutter)", "Lo")),
    ):
        hit = _find_dm(*cands)
        if hit:
            esh[spd] = hit
    if esh:
        out["eshutter_speed_keys"] = esh
        out["eshutter_suffix"] = "E-Shutter"
    brackets: list[dict] = []
    order_s = next(
        (s for s in settings if not _is_expert_only(s) and (s.get("row") or [None])[0] == "Drive Mode" and "bracket order" in (s.get("name") or "").lower()),
        None,
    )
    bracket_labels = {
        "cont": ("Cont. Bracket", "Cont. BRK"),
        "single": ("Single Bracket", "Single BRK"),
        "wb": ("White Balance Bracket", "WB BRK"),
        "dro": ("DRO Bracket", "DRO BRK"),
    }
    for bkind, needles, sub_kw in (
        ("cont", ("cont. bracket",), ("cont. bracket", "bracket multi")),
        ("single", ("single bracket",), ("single bracket", "bracket single")),
        ("wb", ("wb bracket", "white balance bracket"), ("wb bracket", "bracket white balance")),
        ("dro", ("dro bracket", "dro adv bracket"), ("dro bracket", "bracket dro")),
    ):
        dvals = [int(c) for c, l in vals if any(nd in str(l).lower() for nd in needles)]
        if not dvals:
            continue
        sub_s = next(
            (
                s for s in settings
                if not _is_expert_only(s)
                and (s.get("row") or [None])[0] in ("Drive Mode", "Bracket Settings")
                and any(kw in (s.get("name") or "").lower() for kw in sub_kw)
            ),
            None,
        )
        b_lbl, b_short = bracket_labels[bkind]
        b_entry: dict = {"kind": bkind, "label": b_lbl, "short_label": b_short, "drive_values": dvals}
        if sub_s:
            b_entry["sub_key"] = sub_s["key"]
        if order_s:
            b_entry["order_key"] = order_s["key"]
        brackets.append(b_entry)
    if brackets:
        out["brackets"] = brackets
    return out


def _build_orientation_groups(settings: list[dict]) -> list[dict]:
    groups: list[dict] = []
    switch_s = next(
        (
            s
            for s in settings
            if (s.get("row") or [None])[0] == "Switch V/H AF Area"
            or (s.get("name") or "").lower().startswith("switch v/h af area")
        ),
        None,
    )
    sw_key = switch_s["key"] if switch_s else None
    sw_on = [int(c) for c, l in (switch_s.get("values") or []) if "off" not in str(l).lower()] if switch_s else []
    sw_off = [int(c) for c, l in (switch_s.get("values") or []) if str(l).strip().lower() == "off"] if switch_s else []
    sw_area = [
        int(c) for c, l in (switch_s.get("values") or [])
        if str(l).strip().lower() != "off" and "point only" not in str(l).lower()
    ] if switch_s else []

    for row_label in ("Focus Area", "AF Area Registration"):
        buckets: dict[str, dict[str, list[str]]] = {}
        for s in settings:
            if (s.get("row") or [None])[0] != row_label:
                continue
            low = (s.get("name") or "").lower()
            ori = None
            base = s.get("name") or ""
            for suf, tag in _RE_ORIENT_SUFFIX:
                if low.endswith(suf):
                    ori = tag
                    base = base[: -len(suf)].strip()
                    break
            if ori is None:
                continue
            buckets.setdefault(base, {}).setdefault(ori, []).append(s["key"])
        if row_label == "Focus Area" and "Focus Area" not in buckets:
            cands = sorted(
                (
                    s for s in settings
                    if (s.get("row") or [None])[0] == "Focus Area"
                    and not _is_expert_only(s)
                    and not s.get("copy_of")
                    and len(s.get("copies") or []) == 2
                    and len(s.get("values") or []) >= 14
                    and (s.get("name") or "").startswith("Focus Area")
                ),
                key=lambda x: x["id"],
            )
            for i in range(len(cands) - 2):
                w0, w1, w2 = cands[i], cands[i + 1], cands[i + 2]
                if (w1["id"] - w0["id"]) == (w2["id"] - w1["id"]) and len(w0["values"]) == len(w1["values"]) == len(w2["values"]):
                    buckets["Focus Area"] = {
                        "horizontal": [w0["key"]],
                        "vertical_down": [w1["key"]],
                        "vertical_up": [w2["key"]],
                    }
                    break
        if row_label == "AF Area Registration" and not buckets:
            cands = sorted(
                (
                    s for s in settings
                    if not (s.get("row") or [])
                    and (s.get("name") or "").startswith("AF Area Registration")
                    and len(s.get("values") or []) >= 3
                ),
                key=lambda x: x["id"],
            )
            i = 0
            while i + 2 < len(cands):
                s0, s1, s2 = cands[i], cands[i + 1], cands[i + 2]
                nv = len(s0["values"])
                if (s1["id"] - s0["id"]) == (s2["id"] - s1["id"]) and nv == len(s1["values"]) == len(s2["values"]):
                    first_lbl = str(s0["values"][0][1]) if s0["values"] else ""
                    if first_lbl.startswith("Tracking"):
                        lbl = "Registered AF area: Tracking start area"
                    elif nv <= 10:
                        lbl = "Registered AF area: Kind"
                    else:
                        lbl = "Registered AF area: Area"
                    if lbl not in buckets:
                        buckets[lbl] = {
                            "horizontal": [s0["key"]],
                            "vertical_down": [s1["key"]],
                            "vertical_up": [s2["key"]],
                        }
                    i += 3
                else:
                    i += 1
        items = list(buckets.items())
        if row_label == "AF Area Registration":
            _rank = {
                "Registered AF area: Kind": 0,
                "Registered AF area: Area": 1,
                "Registered AF area: Spot Size": 2,
                "Registered AF area: Custom Area": 3,
                "Registered AF area: Zone Position": 4,
                "Registered AF area: Tracking start area": 5,
            }
            items.sort(key=lambda kv: _rank.get(kv[0], 6))
        for base, orient_map in items:
            if len(orient_map) < 2:
                continue
            short_lbl = base
            if short_lbl.startswith("Registered AF area: "):
                short_lbl = short_lbl[len("Registered AF area: "):]
            if short_lbl.endswith(" start area"):
                short_lbl = short_lbl[: -len(" start area")]
            g: dict = {
                "label": base,
                "owner_row": row_label,
                "heading": "Registered AF area by camera orientation" if row_label == "AF Area Registration" else "Focus Area by camera orientation",
                "entries": [{"orientation": ori, "keys": ks} for ori, ks in sorted(orient_map.items())],
            }
            if short_lbl and short_lbl != base:
                g["short_label"] = short_lbl
            if row_label == "AF Area Registration":
                g["default_open"] = True
            if row_label == "Focus Area" and base == "Focus Area":
                g["sync_vertical_when_off"] = True
            if sw_key:
                g["switch_key"] = sw_key
                if sw_on:
                    g["vertical_on_values"] = sw_on
                if sw_off:
                    g["off_values"] = sw_off
                if sw_area:
                    g["area_switch_values"] = sw_area
            groups.append(g)
    return groups


def _build_af_registration(settings: list[dict]) -> dict | None:
    master_keys = [
        s["key"] for s in settings
        if (s.get("row") or [None])[0] == "AF Area Registration"
        and (s.get("name") or "").lower() == "af area registration"
    ]
    stored_keys: list[str] = []
    for s in settings:
        row0 = (s.get("row") or [None])[0]
        nm = s.get("name") or ""
        low = nm.lower()
        is_stored = (
            (row0 == "AF Area Registration" and low != "af area registration")
            or (
                row0 == "Focus Area"
                and (
                    "(af area reg." in low
                    or low.startswith("registered af area")
                    or low.startswith("af area registration")
                )
            )
            or (not (s.get("row") or []) and nm.startswith("AF Area Registration"))
        )
        if is_stored and s["key"] not in stored_keys:
            stored_keys.append(s["key"])
    if not master_keys and not stored_keys:
        return None
    out: dict = {}
    if master_keys:
        out["master_keys"] = master_keys
    if stored_keys:
        out["stored_data_keys"] = stored_keys
    return out


def _build_screen_hidden_keys(settings: list[dict]) -> list[str]:
    out: list[str] = []
    for s in settings:
        low = (s.get("name") or "").lower()
        if (
            "contrast-detect" in low
            or "contrast detect" in low
            or "contrast af" in low
            or ((s.get("screen") or s.get("pane")) and "contrast" in low)
        ):
            out.append(s["key"])
    return out


def _build_also_kept_groups(settings: list[dict]) -> list[dict]:
    titles = (
        "Custom 1–3 AF box sizes",
        "AF frame positions — Horizontal",
        "AF frame positions — Vertical",
        "Registered AF area positions",
    )
    buckets: list[list[str]] = [[], [], [], []]
    for s in settings:
        if not s.get("in_sets"):
            continue
        low = (s.get("name") or "").lower()
        tab = s.get("row_tab") or s.get("tab") or ""
        if tab != "Focus" and not (s.get("screen") or s.get("pane")):
            continue
        if "af area reg" in low:
            bi = 3
        elif "custom 1" in low or "custom 2" in low or "custom 3" in low or "frame size" in low:
            bi = 0
        elif "vertical" in low:
            bi = 2
        else:
            bi = 1
        buckets[bi].append(s["key"])
    return [{"title": titles[i], "keys": ks} for i, ks in enumerate(buckets) if ks]


def _build_wb_ctemp(settings: list[dict]) -> dict | None:
    owners = [
        s for s in settings
        if (s.get("row") or []) == ["White Balance"] and not s.get("under_option")
    ]
    owner_keys = [s["key"] for s in owners]
    opt_vals = sorted({
        int(c)
        for s in owners
        for c, l in (s.get("values") or [])
        if str(l).strip() in ("C.Temp./Filter", "Color Temp Color Filter")
    })
    kelvin_keys = [s["key"] for s in settings if _is_kelvin_setting(s)]
    if not owner_keys and not kelvin_keys:
        return None
    out: dict = {}
    if owner_keys:
        out["owner_keys"] = owner_keys
    if opt_vals:
        out["option_values"] = opt_vals
    if kelvin_keys:
        out["kelvin_keys"] = kelvin_keys
    return out


def _build_no_record_notes() -> dict:
    return {
        "version_row": "Version",
        "version_note": (
            "Read from this file's header / active definition; the camera's own Version menu "
            "also lists lens and accessory firmware versions."
        ),
        "video_system_note": (
            "Switching between NTSC and PAL restarts the camera and prompts on the body "
            "because memory card formatting may differ."
        ),
        "ftp_rows": ["Server Setting", "Select on Cam & Send"],
        "ftp_groups": ["ftp"],
        "ftp_note": (
            "FTP server profiles are stored in an encrypted FTP settings file or internal "
            "camera memory, separate from camera settings files."
        ),
    }


def _parse_iq_name(s: dict) -> tuple[str, str, bool] | None:
    row = s.get("row") or []
    in_iq = bool(row) and row[0] == "Image Quality Settings"
    nm = (s.get("name") or "").strip()
    if in_iq:
        m = _RE_IQ_PAREN.match(nm)
        if m:
            prefix = m.group(1).strip()
            raw_tag = m.group(2).strip().lower()
            is_copy = False
            if raw_tag.endswith(", copy"):
                raw_tag = raw_tag[:-6].strip()
                is_copy = True
            col = {
                "one slot": "standard_key",
                "stills": "standard_key",
                "single / simult.": "standard_key",
                "slot 1": "slot1_key",
                "slot 1 stills": "slot1_key",
                "slot 2": "slot2_key",
                "slot 2 stills": "slot2_key",
            }.get(raw_tag)
            if col:
                return (prefix, col, is_copy)
    if not (in_iq or len(row) == 1):
        return None
    low = nm.lower()
    if low == "file format":
        vals = s.get("values") or []
        if any("XAVC" in str(l) for _, l in vals):
            return None
        if any(any(w in str(l).upper() for w in ("RAW", "JPEG", "HEIF")) for _, l in vals):
            return ("File Format", "standard_key", False)
        return None
    canon = {
        "raw file type": "RAW File Type",
        "jpeg quality": "JPEG Quality",
        "heif quality": "HEIF Quality",
        "jpeg/heif quality": "JPEG/HEIF Quality",
        "jpeg image size": "JPEG Image Size",
        "heif image size": "HEIF Image Size",
        "jpeg/heif image size": "JPEG/HEIF Image Size",
    }.get(low)
    return (canon, "standard_key", False) if canon else None


def _build_image_quality(settings: list[dict]) -> dict | None:
    out: dict = {}
    rm_still = next(
        (s for s in settings if not _is_expert_only(s) and any(str(l) == "Sort Recording" for _, l in (s.get("values") or []))),
        None,
    )
    if rm_still is None:
        rm_still = next(
            (s for s in settings if not _is_expert_only(s) and (s.get("name") or "").startswith("Recording Media") and "Movie" not in (s.get("name") or "") and not (s.get("name") or "").endswith("#1")),
            None,
        )
    rm_movie = next(
        (s for s in settings if not _is_expert_only(s) and (s.get("row") or [None])[0] == "Rec. Media Settings" and ("Movie" in (s.get("name") or "") or (s.get("name") or "").endswith("#1"))),
        None,
    )
    rm_s1_lbl: str | None = None
    rm_s2_lbl: str | None = None
    rm_sim_lbl: str | None = None
    if rm_still:
        out["rec_media_still_key"] = rm_still["key"]
        for c, l in rm_still.get("values") or []:
            ls = str(l).strip()
            if ls == "Sort Recording":
                out["sort_value"] = int(c)
            elif ls == "Slot 1":
                out["slot1_value"] = int(c)
                rm_s1_lbl = ls
            elif ls == "Slot 2":
                out["slot2_value"] = int(c)
                rm_s2_lbl = ls
            elif ls == "Simult. Recording":
                out["simult_value"] = int(c)
                rm_sim_lbl = ls
    if rm_movie:
        out["rec_media_movie_key"] = rm_movie["key"]
    rm_keys = [s["key"] for s in settings if not _is_expert_only(s) and (s.get("row") or [None])[0] == "Rec. Media Settings"]
    if rm_keys:
        out["rec_media_keys"] = rm_keys
    auto_sw = next((s for s in settings if not _is_expert_only(s) and (s.get("row") or [None])[0] == "Rec. Media Settings" and "auto switch" in (s.get("name") or "").lower()), None)
    if auto_sw:
        out["auto_switch_key"] = auto_sw["key"]

    jh = next((s for s in settings if not _is_expert_only(s) and (s.get("name") or "").lower().startswith("jpeg/heif switch")), None)
    if jh:
        out["jh_switch_key"] = jh["key"]
        heif_vals = [int(c) for c, l in (jh.get("values") or []) if str(l).strip().upper().startswith("HEIF")]
        if heif_vals:
            out["jh_heif_values"] = heif_vals

    has_iq_heading = any(not _is_expert_only(s) and (s.get("row") or [None])[0] == "Image Quality Settings" for s in settings)
    if has_iq_heading:
        out["heading"] = "Image Quality Settings"
    if rm_keys:
        out["rec_media_heading"] = "Rec. Media Settings"

    by_key = {s["key"]: s for s in settings}
    rows_map: dict[str, dict] = {}
    for s in settings:
        if _is_expert_only(s):
            continue
        parsed = _parse_iq_name(s)
        if not parsed:
            continue
        label, col_field, is_copy = parsed
        if is_copy:
            continue
        entry = rows_map.setdefault(label, {"label": label})
        entry.setdefault(col_field, s["key"])
        ll = label.lower()
        if "raw" in ll and "jpeg" not in ll and "heif" not in ll:
            entry["gate"] = "raw"
        elif ll.startswith("jpeg ") and "heif" not in ll:
            entry["gate"] = "jpeg"
        elif ll.startswith("heif ") and "jpeg" not in ll:
            entry["gate"] = "heif"
        elif ("jpeg" in ll or "heif" in ll) and "raw" not in ll:
            entry["gate"] = "jh"
        else:
            entry["gate"] = "always"
    for entry in rows_map.values():
        if entry["label"].lower() == "file format":
            ref_s = by_key.get(entry.get("standard_key") or entry.get("slot1_key") or entry.get("slot2_key") or "")
            if ref_s and ref_s.get("values"):
                raw_vs = [int(c) for c, l in ref_s["values"] if "RAW" in str(l).upper()]
                jh_vs = [int(c) for c, l in ref_s["values"] if "JPEG" in str(l).upper() or "HEIF" in str(l).upper()]
                if raw_vs:
                    entry["raw_values"] = raw_vs
                if jh_vs:
                    entry["jh_values"] = jh_vs
            slot_key = entry.get("slot1_key") or entry.get("slot2_key") or ""
            slot_s = by_key.get(slot_key) if slot_key else None
            if slot_s and slot_s.get("values"):
                s_raw_vs = [int(c) for c, l in slot_s["values"] if "RAW" in str(l).upper()]
                s_jh_vs = [int(c) for c, l in slot_s["values"] if "JPEG" in str(l).upper() or "HEIF" in str(l).upper()]
                if s_raw_vs:
                    entry["slot_raw_values"] = s_raw_vs
                if s_jh_vs:
                    entry["slot_jh_values"] = s_jh_vs
    if rows_map:
        rows_out = list(rows_map.values())
        out["rows"] = rows_out
        has_dual = any(r.get("standard_key") for r in rows_out) and any(
            r.get("slot1_key") or r.get("slot2_key") for r in rows_out
        )
        if has_dual:
            out["standard_label"] = "Single / Simult."
            out["slot1_label"] = rm_s1_lbl or "Slot 1"
            out["slot2_label"] = rm_s2_lbl or "Slot 2"
        else:
            if rm_s1_lbl:
                out["slot1_label"] = rm_s1_lbl
            if rm_s2_lbl:
                out["slot2_label"] = rm_s2_lbl
        if rm_s1_lbl == "Slot 1" and rm_s2_lbl == "Slot 2" and ("simult_value" in out or has_dual):
            out["simult_label"] = "Slot 1 & 2"
        elif rm_s1_lbl and rm_s2_lbl and ("simult_value" in out or has_dual):
            out["simult_label"] = f"{rm_s1_lbl} & {rm_s2_lbl}"
        elif rm_sim_lbl:
            out["simult_label"] = rm_sim_lbl
        has_sep_jh = any(r.get("gate") == "jpeg" for r in rows_out) and any(
            r.get("gate") == "heif" for r in rows_out
        )
        if jh or has_sep_jh:
            out["jpeg_label"] = "JPEG"
            out["heif_label"] = "HEIF"
    else:
        if rm_s1_lbl:
            out["slot1_label"] = rm_s1_lbl
        if rm_s2_lbl:
            out["slot2_label"] = rm_s2_lbl
        if rm_s1_lbl == "Slot 1" and rm_s2_lbl == "Slot 2" and "simult_value" in out:
            out["simult_label"] = "Slot 1 & 2"
        elif rm_s1_lbl and rm_s2_lbl and "simult_value" in out:
            out["simult_label"] = f"{rm_s1_lbl} & {rm_s2_lbl}"
        elif rm_sim_lbl:
            out["simult_label"] = rm_sim_lbl
        if jh:
            out["jpeg_label"] = "JPEG"
            out["heif_label"] = "HEIF"
    return out or None


def _build_codec_groups(settings: list[dict]) -> list[dict]:
    groups: list[dict] = []
    movie_fmt_s = next(
        (
            s for s in settings
            if not _is_expert_only(s)
            and (s.get("row") or []) == ["File Format"]
            and len(s.get("values") or []) >= 2
            and not any(
                any(w in str(l).upper() for w in ("RAW", "JPEG", "HEIF"))
                for _, l in (s.get("values") or [])
            )
        ),
        None,
    )
    by_key = {s["key"]: s for s in settings}
    for heading_lbl, kind, tile_set in (
        ("Movie Settings", "movie", "Movie"),
        ("S&Q Settings", "sq", "S&Q"),
        ("Time-lapse Settings", "timelapse", "Time-lapse"),
    ):
        scoped = [s for s in settings if not _is_expert_only(s) and heading_lbl in (s.get("row") or [])]
        if not scoped:
            continue
        fmt_s = next((s for s in scoped if "file format" in (s.get("name") or "").lower()), None) or movie_fmt_s
        cg: dict = {"heading": [heading_lbl], "kind": kind, "tile_set": tile_set}
        if fmt_s:
            cg["file_format_key"] = fmt_s["key"]
        formats: list[dict] = []
        if fmt_s and fmt_s.get("values"):
            rs_cands_by_label: dict[str, list[dict]] = {}
            for code, lbl in fmt_s["values"]:
                lbl_s = str(lbl)
                fmt_entry: dict = {"label": lbl_s, "match_values": [int(code)]}
                norm_lbl = _norm(lbl_s)
                rs_cands: list[dict] = []
                for s in scoped:
                    if s["key"] == fmt_s["key"]:
                        continue
                    nm = (s.get("name") or "").lower()
                    if norm_lbl and norm_lbl not in _norm(nm):
                        continue
                    if "frame rate" in nm:
                        if "capture" in nm:
                            fmt_entry.setdefault("capture_fps_key", s["key"])
                        elif "playback" in nm:
                            fmt_entry.setdefault("playback_fps_key", s["key"])
                        else:
                            fmt_entry.setdefault("fps_key", s["key"])
                    elif "record setting" in nm:
                        rs_cands.append(s)
                        fmt_entry.setdefault("record_setting_key", s["key"])
                rs_cands_by_label[lbl_s] = rs_cands
                fps_s = by_key.get(fmt_entry.get("fps_key") or fmt_entry.get("playback_fps_key") or "")
                if fps_s and fps_s.get("values"):
                    buckets_map: dict[str, str] = {}
                    fps_num_map: dict[str, float] = {}
                    for fcode, flbl in fps_s["values"]:
                        prim, _fb = _rate_bucket(str(flbl))
                        if prim:
                            buckets_map[str(int(fcode))] = prim
                        nfps = _parse_nominal_fps(str(flbl))
                        if nfps is not None:
                            fps_num_map[str(int(fcode))] = nfps
                    if buckets_map:
                        fmt_entry["rate_buckets_by_value"] = buckets_map
                    if fps_num_map:
                        fmt_entry["fps_by_value"] = fps_num_map
                    if len(rs_cands) >= 2:
                        rs_by_rate: list[dict] = []
                        for rs in rs_cands:
                            r_rates = set(_record_setting_rates(rs.get("name") or ""))
                            if not r_rates:
                                continue
                            fvals = [
                                int(fc) for fc, fl in fps_s["values"]
                                if any(cand and cand in r_rates for cand in _rate_bucket(str(fl)))
                            ]
                            if fvals:
                                rs_by_rate.append({"fps_values": sorted(set(fvals)), "key": rs["key"]})
                        if rs_by_rate:
                            fmt_entry["record_setting_by_rate"] = rs_by_rate
                formats.append(fmt_entry)
            if kind == "movie" and any("fps_key" in f for f in formats):
                missing_fmts = [f for f in formats if "fps_key" not in f]
                norm_codec_labels = [_norm(str(lbl)) for _, lbl in fmt_s["values"] if _norm(str(lbl))]
                bare_fps_cands = [
                    s for s in scoped
                    if s["key"] != fmt_s["key"]
                    and "frame rate" in (s.get("name") or "").lower()
                    and "active format" not in (s.get("name") or "").lower()
                    and "derived" not in (s.get("note") or "").lower()
                    and not any(cl in _norm(s.get("name") or "") for cl in norm_codec_labels)
                ]
                if len(missing_fmts) == 1 and len(bare_fps_cands) == 1:
                    mf = missing_fmts[0]
                    bf = bare_fps_cands[0]
                    mf["fps_key"] = bf["key"]
                    if bf.get("values"):
                        buckets_map = {}
                        for fcode, flbl in bf["values"]:
                            prim, _fb = _rate_bucket(str(flbl))
                            if prim:
                                buckets_map[str(int(fcode))] = prim
                        if buckets_map:
                            mf["rate_buckets_by_value"] = buckets_map
                        fps_num_map = {
                            str(int(fc)): nfps
                            for fc, fl in bf["values"]
                            if (nfps := _parse_nominal_fps(str(fl))) is not None
                        }
                        if fps_num_map:
                            mf["fps_by_value"] = fps_num_map
                        rs_cands = rs_cands_by_label.get(mf["label"]) or []
                        if len(rs_cands) >= 2:
                            rs_by_rate = []
                            for rs in rs_cands:
                                r_rates = set(_record_setting_rates(rs.get("name") or ""))
                                if not r_rates:
                                    continue
                                fvals = [
                                    int(fc) for fc, fl in bf["values"]
                                    if any(cand and cand in r_rates for cand in _rate_bucket(str(fl)))
                                ]
                                if fvals:
                                    rs_by_rate.append({"fps_values": sorted(set(fvals)), "key": rs["key"]})
                            if rs_by_rate:
                                mf["record_setting_by_rate"] = rs_by_rate
        else:
            # Flat codec group fallback
            fmt_entry = {"label": heading_lbl}
            for s in scoped:
                nm = (s.get("name") or "").lower()
                if "frame rate" in nm and "fps_key" not in fmt_entry:
                    fmt_entry["fps_key"] = s["key"]
                elif "record setting" in nm and "record_setting_key" not in fmt_entry:
                    fmt_entry["record_setting_key"] = s["key"]
            if len(fmt_entry) > 1:
                formats.append(fmt_entry)
        if formats:
            cg["formats"] = formats
        if kind == "sq":
            used_rec_fps = {f.get("fps_key") for f in formats} | {f.get("playback_fps_key") for f in formats}
            cap_s = next(
                (
                    s for s in scoped
                    if s["key"] != (fmt_s["key"] if fmt_s else "")
                    and s["key"] not in used_rec_fps
                    and ((s.get("row") or [""])[-1] == "Frame Rate" or (s.get("name") or "").lower().startswith(("s&q frame rate", "frame rate")))
                ),
                None,
            )
            if cap_s:
                cg["capture_fps_key"] = cap_s["key"]
                cf_map = {
                    str(int(fc)): nfps
                    for fc, fl in cap_s.get("values") or []
                    if (nfps := _parse_nominal_fps(str(fl))) is not None
                }
                if cf_map:
                    cg["capture_fps_by_value"] = cf_map
        elif kind == "timelapse":
            iv_s = next(
                (
                    s for s in scoped
                    if s["key"] != (fmt_s["key"] if fmt_s else "")
                    and ((s.get("row") or [""])[-1] == "Interval Time" or "interval time" in (s.get("name") or "").lower())
                ),
                None,
            )
            if iv_s:
                cg["interval_key"] = iv_s["key"]
                iv_map = {
                    str(int(fc)): secs
                    for fc, fl in iv_s.get("values") or []
                    if (secs := _parse_interval_seconds(str(fl))) is not None
                }
                if iv_map:
                    cg["interval_sec_by_value"] = iv_map
        groups.append(cg)
    return groups


def _build_custom_holds(settings: list[dict]) -> dict | None:
    hold_re = re.compile(r"Recall Custom hold\s*(\d+)", re.I)
    slots_seen: dict[int, str] = {}
    rows_map: dict[str, dict] = {}
    subs_raw: list[tuple[str, str, str, tuple[str, ...], int, dict]] = []
    extra_keys: list[str] = []

    for s in settings:
        row = s.get("row") or []
        grp = s.get("group") or ""
        if "Reg. Custom Shoot Set" not in row and "Recall Custom hold" not in grp:
            continue
        nm = (s.get("name") or "").strip()
        m_slot = hold_re.search(grp) or next((hold_re.search(r) for r in row if hold_re.search(r)), None)
        slot_num = int(m_slot.group(1)) if m_slot else 1
        if m_slot and slot_num > 3:
            extra_keys.append(s["key"])
            continue
        if m_slot and not _is_expert_only(s) and 1 <= slot_num <= 3:
            slots_seen[slot_num] = f"Hold {slot_num}"

        stripped = nm
        for pfx in ("Recall Custom hold:", "Recall custom hold:"):
            if stripped.startswith(pfx):
                stripped = stripped[len(pfx):].strip()
                break
        low = stripped.lower()
        if low in _HOLD_COMPANIONS:
            parent_canon, sub_label, trig_kind, trig_words = _HOLD_COMPANIONS[low]
            subs_raw.append((parent_canon, sub_label, trig_kind, trig_words, slot_num, s))
            continue
        if nm.endswith(": registered"):
            canon = nm[: -len(": registered")].strip()
            r = rows_map.setdefault(canon, {"canon": canon, "label": canon, "cells": {}, "subs": []})
            if s.get("count", 1) > 1 and s.get("index") is None:
                for idx in range(min(int(s["count"]), 3)):
                    slots_seen.setdefault(idx + 1, f"Hold {idx + 1}")
                    r["cells"].setdefault(idx + 1, {"slot": idx + 1, "reg_key": s["key"], "reg_elem": idx})
            else:
                r["cells"].setdefault(slot_num, {"slot": slot_num, "reg_key": s["key"]})
        elif stripped.endswith(" registered") and nm != stripped:
            canon = stripped[: -len(" registered")].strip()
            r = rows_map.setdefault(canon, {"canon": canon, "label": canon, "cells": {}, "subs": []})
            if s.get("count", 1) > 1 and s.get("index") is None:
                for idx in range(min(int(s["count"]), 3)):
                    slots_seen.setdefault(idx + 1, f"Hold {idx + 1}")
                    r["cells"].setdefault(idx + 1, {"slot": idx + 1, "reg_key": s["key"], "reg_elem": idx})
            else:
                r["cells"].setdefault(slot_num, {"slot": slot_num, "reg_key": s["key"]})
        elif m_slot and not _is_expert_only(s):
            canon = stripped
            if canon.lower() == f"recall custom hold {slot_num}".lower():
                extra_keys.append(s["key"])
                continue
            r = rows_map.setdefault(canon, {"canon": canon, "label": canon, "cells": {}, "subs": []})
            cell = r["cells"].setdefault(slot_num, {"slot": slot_num, "reg_key": s["key"]})
            cell["val_key"] = s["key"]
        else:
            extra_keys.append(s["key"])

    if not rows_map:
        return None
    by_key = {s["key"]: s for s in settings}
    for parent_canon, sub_label, trig_kind, trig_words, slot_num, s in subs_raw:
        parent = rows_map.get(parent_canon)
        if not parent:
            extra_keys.append(s["key"])
            continue
        trig_vals: list[int] = []
        if trig_kind == "parent_values" and trig_words:
            # Find parent value setting to resolve matching integer codes
            p_val_s = None
            for cell in parent["cells"].values():
                vk = cell.get("val_key")
                if vk and vk in by_key and by_key[vk].get("values"):
                    p_val_s = by_key[vk]
                    break
            if p_val_s:
                for code, lbl in p_val_s.get("values") or []:
                    ll = str(lbl).strip().lower()
                    if any(ll == tw or ll.startswith(tw + ":") or ll.startswith(tw + " ") or tw in ll for tw in trig_words):
                        trig_vals.append(int(code))
        sub_entry = next((x for x in parent["subs"] if x["label"] == sub_label), None)
        if sub_entry is None:
            sub_entry = {"label": sub_label, "trigger_kind": trig_kind if (trig_kind != "parent_values" or trig_vals) else "always", "slots": []}
            if trig_vals:
                sub_entry["trigger_values"] = sorted(set(trig_vals))
            parent["subs"].append(sub_entry)
        if s.get("count", 1) > 1:
            for idx in range(min(int(s["count"]), 3)):
                sub_entry["slots"].append({"slot": idx + 1, "key": s["key"], "elem": idx})
        else:
            sub_entry["slots"].append({"slot": slot_num, "key": s["key"]})

    rows_out = []
    for canon, r in rows_map.items():
        cells = []
        for k in sorted(r["cells"]):
            cell = dict(r["cells"][k])
            reg_s = by_key.get(cell["reg_key"])
            if reg_s:
                pair = _checkbox_pair(reg_s)
                if pair:
                    cell["on_value"], cell["off_value"] = pair[0], pair[1]
            cells.append(cell)
        entry: dict = {"canon": canon, "label": r["label"], "cells": cells}
        if r["subs"]:
            entry["subs"] = r["subs"]
            ch, cs = _HOLD_COMPANION_PROSE.get(
                canon,
                ("Exposure step saved per Custom Hold", "Stored with each Custom Hold registration."),
            )
            entry["companion_heading"] = ch
            entry["companion_subtitle"] = cs
        rows_out.append(entry)
    out: dict = {
        "heading": ["Reg. Custom Shoot Set"],
        "max_visible_slot": 3,
        "working_copy_label": "Registration working copy",
        "slots": [{"index": i, "label": slots_seen[i]} for i in sorted(slots_seen)],
        "rows": rows_out,
    }
    if extra_keys:
        out["extra_keys"] = extra_keys
    return out


def _clean_checklist_label(heading: str, raw_name: str) -> str:
    trimmed = raw_name.strip()
    stripped = trimmed
    for pfx in (heading, "Separate Movie", "Auto Recog. Target"):
        if stripped.startswith(pfx):
            stripped = stripped[len(pfx):]
            break
    else:
        if heading in stripped:
            stripped = stripped.rsplit(heading, 1)[1]
    stripped = re.sub(r"\s+\[-?\d+\]\s*$", "", stripped).lstrip(":").strip()
    return stripped or trimmed


def _disp_scope_and_key(raw_name: str) -> tuple[str, str, str | None]:
    low = raw_name.lower()
    if any(t in low for t in ("still shoot", "still disp", "custom1 still", "custom2 still", "custom3 still")) or low.endswith(" still"):
        scope = "Still"
    elif any(t in low for t in ("movie shoot", "movie disp")) or low.endswith(" movie"):
        scope = "Movie"
    else:
        scope = ""
    custom_slot = next((cs for cs, toks in (
        ("custom1", ("custom 1", "custom1", "customize1")),
        ("custom2", ("custom 2", "custom2", "customize2")),
        ("custom3", ("custom 3", "custom3", "customize3")),
    ) if any(tk in low for tk in toks)), None)
    sub_part = None
    if custom_slot:
        if "histogram" in low or "histgram" in low:
            sub_part = "Histogram"
        elif "level" in low:
            sub_part = "Level"
    if custom_slot:
        canon = custom_slot
    elif "all info" in low:
        canon = "all"
    elif "no disp" in low or "no info" in low:
        canon = "none"
    elif "histogram" in low and "level" in low:
        canon = "hist_level"
    elif "histogram" in low or "histgram" in low:
        canon = "hist"
    elif "level" in low:
        canon = "level"
    elif "viewfinder" in low:
        canon = "vf"
    elif "monitor off" in low:
        canon = "moff"
    else:
        canon = low
    return (scope, canon, sub_part)


def _clean_disp_label(raw_name: str, scope: str, multi_scope: bool) -> str:
    s = raw_name.strip()
    for pref in ("Monitor:", "Finder:", "Valid DISP Mode"):
        if s.startswith(pref):
            s = s[len(pref):].strip()
    for mid in ("Still Shoot Monitor", "Still Shoot Finder", "Movie Shoot Monitor", "Movie Shoot Finder", "Shoot Monitor", "Shoot Finder", "Still", "Movie"):
        if s.startswith(mid):
            s = s[len(mid):].strip()
    pretty = {
        "all info": "Display All Info.",
        "no info": "No Disp. Info.",
        "for viewfinder": "For viewfinder",
        "monitor off": "Monitor Off",
        "histogram level": "Histogram & Level",
        "histogram&level": "Histogram & Level",
        "customize1": "Custom 1",
        "custom1": "Custom 1",
        "customize2": "Custom 2",
        "custom2": "Custom 2",
        "customize3": "Custom 3",
        "custom3": "Custom 3",
    }.get(s.lower(), s.lstrip(":").strip())
    return f"{scope}: {pretty}" if (multi_scope and scope) else pretty


def _timeout_pair(s: dict) -> tuple[int, int] | None:
    vals = s.get("values") or []
    if not s.get("scalar", True) or len(vals) != 2:
        return None
    (v0, l0), (v1, l1) = vals[0], vals[1]
    a, b = str(l0).strip().lower(), str(l1).strip().lower()
    if "timeout" in b and "timeout" not in a:
        return (int(v0), int(v1))
    if "timeout" in a and "timeout" not in b:
        return (int(v1), int(v0))
    return None


def _filter_enable_pair(s: dict) -> tuple[int, int] | None:
    pair = _checkbox_pair(s)
    if pair:
        return pair
    vals = s.get("values") or []
    if s.get("scalar", True) and len(vals) == 2 and str(vals[0][1]).strip().lower() == "not ticked" and _rating_star_tag(s) is None:
        return (int(vals[1][0]), int(vals[0][0]))
    return None


def _classify_filter_group(s: dict) -> str | None:
    low = (s.get("name") or "").lower()
    row = s.get("row") or []
    tail = row[-1].lower() if row else ""
    if "date" in low:
        return "Date"
    if "folder" in low:
        return "Folder"
    if "still images/movies" in low or "contents type" in low or "content type" in low or "still images/movies" in tail:
        return "Still Images/Movies"
    if "still image file format" in low or "still format" in low or ("file format" in low and "still" in low):
        return "Still Image File Format"
    if "movie file format" in low or "movie format" in low or ("file format" in low and "movie" in low):
        return "Movie File Format"
    if "rating" in low or tail == "rating":
        return "Rating"
    if "protect" in low or tail == "protect":
        return "Protect"
    if "shot mark" in low or "shotmark" in low or tail == "shot mark":
        return "Shot Mark"
    if "ftp transfer" in low or "ftp" in tail:
        return "FTP Transfer Status"
    if "smartphone" in low or "smf transfer" in low or "smartphone" in tail:
        return "Smartphone Trans State"
    if "voice memo" in low or tail == "voice memo":
        return "Voice Memo"
    return None


def _parse_dial_slot(name: str) -> tuple[str, bool]:
    tail = name.split(": ", 1)[1].strip() if ": " in name else name.strip()
    is_other = "other modes" in tail.lower()
    base = tail
    for pat in (
        " (M mode, movie)", " (M mode, Movie)",
        " (other modes, movie)", " (other modes, Movie)",
        " (M mode)", " (other modes)",
        " (movie)", " (Movie)",
    ):
        base = base.replace(pat, "")
    return (base.strip(), is_other)


def _pfz_role(name: str) -> str | None:
    t = (name.rsplit(": ", 1)[1] if ": " in name else name).strip().lower()
    if t in ("slot registered", "preset focus zoom enable"):
        return "registered"
    if t.endswith("lens name"):
        return "lens_name"
    if t.endswith("lens serial number") or t.endswith("lens serial"):
        return "serial"
    if t in ("focal length (mm)", "preset zoom focal length"):
        return "focal_mm"
    if t.endswith("focal length x 10") or t.endswith("focal length numerator"):
        return "focal_num"
    if t.endswith("focal length divisor") or t.endswith("focal length denominator"):
        return "focal_den"
    if t.endswith("focus position") and "normalized" not in t:
        return "focus_pos"
    if t.endswith("normalized focus position") or t.endswith("focus normalized position"):
        return "norm_focus"
    if t.endswith("normalized zoom position") or t.endswith("zoom normalized position"):
        return "norm_zoom"
    return None


def _build_dedup_twins(settings: list[dict]) -> list[dict]:
    buckets: dict[tuple[str, str, str], list[str]] = {}
    for s in settings:
        if s.get("area") == "global" and not _is_expert_only(s) and s.get("group") == "White Balance" and (s.get("name") or "").startswith("WB fine-tune"):
            key = (s.get("tab") or "", s.get("group") or "", s.get("name") or "")
            buckets.setdefault(key, []).append(s["key"])
    return [{"primary_key": ks[0], "duplicate_keys": ks[1:]} for ks in buckets.values() if len(ks) > 1]


def _build_panels(settings: list[dict]) -> list[dict]:
    panels: list[dict] = []
    by_key = {s["key"]: s for s in settings}

    # Custom Key/Dial Set. (non-Dial Customize) & Custom Key Setting (Playback), grouped by (row[0], row_icon)
    ck_groups: dict[tuple[str, str], list[dict]] = {}
    dial_groups: dict[tuple[str, str], list[dict]] = {}
    for s in settings:
        if _is_expert_only(s):
            continue
        row = s.get("row") or []
        if not row:
            continue
        row0 = row[0]
        eff_grp = s.get("row_group") or s.get("group") or ""
        icons = s.get("row_icons") or []
        icon = icons[0] if icons and icons[0] else ""
        if row0 == "Custom Key/Dial Set." and eff_grp == "Dial Customize":
            dial_groups.setdefault((row0, icon), []).append(s)
        elif row0 in ("Custom Key/Dial Set.", "Custom Key Setting"):
            ck_groups.setdefault((row0, icon), []).append(s)
    for (row0, icon), grp_settings in ck_groups.items():
        if len(grp_settings) < 3:
            continue
        ctrls = []
        for s in grp_settings:
            sh = _short_control_label(s.get("name") or "")
            cross_sh = re.sub(r",\s*movie\)", ")", sh, flags=re.I)
            c_ent: dict = {
                "key": s["key"],
                "surface": _classify_surface(s.get("name") or ""),
                "short_label": sh,
            }
            if cross_sh != sh:
                c_ent["cross_short_label"] = cross_sh
            ctrls.append(c_ent)
        _resolve_panel_surfaces(ctrls, by_key)
        p: dict = {"kind": "custom_keys", "heading": [row0], "controls": ctrls}
        if icon:
            p["display_label"] = icon
        panels.append(p)

    # Fn Menu Settings
    fn_groups_map: dict[str, dict] = {}
    for s in settings:
        if _is_expert_only(s):
            continue
        nm = (s.get("name") or "").strip()
        m = _RE_FN_SLASH.match(nm)
        if m:
            grp_lbl = (m.group(2) or "Shooting").strip()
            is_lower = m.group(3).lower() == "lower"
            idx = int(m.group(4)) - 1
        else:
            m2 = _RE_FN_COLON.match(nm)
            if not m2 or "fn menu" not in nm.lower():
                continue
            grp_lbl = m2.group(1).strip()
            is_lower = m2.group(2).lower() == "lower"
            idx = int(m2.group(3)) - 1
        short_lbl = grp_lbl
        if "(" in grp_lbl and grp_lbl.endswith(")"):
            inner = grp_lbl.rsplit("(", 1)[1][:-1].strip()
            if inner:
                short_lbl = inner
        g = fn_groups_map.setdefault(grp_lbl, {"label": grp_lbl, "short_label": short_lbl, "upper": [None] * 6, "lower": [None] * 6})
        arr = g["lower"] if is_lower else g["upper"]
        if 0 <= idx < 6:
            arr[idx] = s["key"]
    if fn_groups_map:
        panels.append({"kind": "fn_menu", "heading": ["Fn Menu Settings"], "fn_groups": list(fn_groups_map.values())})

    # My Dial Settings (both "My Dial N: Dial" and "My Dial Settings / Dial / N")
    md_map: dict[str, list[dict]] = {}
    for s in settings:
        if _is_expert_only(s):
            continue
        nm = (s.get("name") or "").strip()
        m = _RE_MY_DIAL_PREFIX.match(nm)
        if m:
            md_map.setdefault(f"My Dial {m.group(1)}", []).append({"slot_label": m.group(2).strip(), "key": s["key"]})
            continue
        m2 = _RE_MY_DIAL_SLASH.match(nm)
        if m2:
            md_map.setdefault(f"My Dial {m2.group(2)}", []).append({"slot_label": m2.group(1).strip(), "key": s["key"]})
    if md_map:
        panels.append({
            "kind": "my_dial",
            "heading": ["My Dial Settings"],
            "my_dial_sets": [{"label": k, "slots": v} for k, v in sorted(md_map.items())],
        })

    # Dial Customize (grouped by mode icon when under Custom Key/Dial Set., plus fallback flat Dial Customize)
    if dial_groups:
        for (row0, icon), grp_settings in dial_groups.items():
            sep_s = next((s for s in grp_settings if len(s.get("values") or []) == 2 and "separate m mode" in (s.get("name") or "").lower()), None)
            ctrls = []
            dial_rows: dict[str, dict] = {}
            for s in grp_settings:
                if sep_s and s["key"] == sep_s["key"]:
                    continue
                nm = s.get("name") or ""
                if "dial" not in nm.lower() and "wheel" not in nm.lower():
                    continue
                sh = _short_control_label(nm)
                cross_sh = re.sub(r",\s*movie\)", ")", sh, flags=re.I)
                c_ent: dict = {
                    "key": s["key"],
                    "surface": "dials",
                    "short_label": sh,
                }
                if cross_sh != sh:
                    c_ent["cross_short_label"] = cross_sh
                ctrls.append(c_ent)
                base_lbl, is_other = _parse_dial_slot(nm)
                ent = dial_rows.setdefault(base_lbl, {"label": base_lbl, "key": s["key"]})
                if is_other:
                    ent.setdefault("other_key", s["key"])
                else:
                    ent["m_key"] = s["key"]
                    ent["key"] = s["key"]
            if len(ctrls) >= 2:
                p = {
                    "kind": "dial_wheel",
                    "heading": [row0],
                    "controls": ctrls,
                    "slots": list(dial_rows.values()),
                    "keys": [c["key"] for c in ctrls] + ([sep_s["key"]] if sep_s else []),
                }
                if icon:
                    p["display_label"] = icon
                if sep_s:
                    p["separate_key"] = sep_s["key"]
                    spair = _checkbox_pair(sep_s)
                    if spair is None:
                        svals = sep_s.get("values") or []
                        on_c = next((int(v) for v, l in svals if str(l).strip().lower().startswith("on")), None)
                        off_c = next((int(v) for v, l in svals if str(l).strip().lower().startswith("off")), None)
                        if on_c is not None and off_c is not None:
                            spair = (on_c, off_c)
                    if spair:
                        p["separate_on_value"], p["separate_off_value"] = spair[0], spair[1]
                fc_vals = sorted({
                    int(c)
                    for s in grp_settings
                    for c, l in (s.get("values") or [])
                    if str(l).strip().lower() == "follow custom"
                })
                if fc_vals:
                    p["follow_custom_values"] = fc_vals
                panels.append(p)
    else:
        dial_keys = [s["key"] for s in settings if not _is_expert_only(s) and (s.get("row") or [None])[0] in ("Dial Customize", "Av/Tv Rotate")]
        if dial_keys:
            panels.append({"kind": "dial_wheel", "heading": ["Dial Customize"], "keys": dial_keys})

    # Preset Focus/Zoom (with role-tagged slots and primary key first)
    pfz_settings = [s for s in settings if (s.get("row") or [None])[0] == "Preset Focus/Zoom"]
    if pfz_settings:
        pfz_slots = []
        primary_key = None
        for s in pfz_settings:
            role = _pfz_role(s.get("name") or "")
            if role:
                pfz_slots.append({"label": s.get("name") or "", "key": s["key"], "tag": role})
                if primary_key is None and role in ("registered", "lens_name"):
                    primary_key = s["key"]
        keys = [s["key"] for s in pfz_settings]
        if primary_key and primary_key in keys:
            keys.remove(primary_key)
            keys.insert(0, primary_key)
        p = {"kind": "preset_focus_zoom", "heading": ["Preset Focus/Zoom"], "keys": keys}
        if pfz_slots:
            p["slots"] = pfz_slots
        panels.append(p)

    # Focus Area Limit
    fal_raw: list[tuple[bool, int, str, dict]] = []
    for s in settings:
        if not _is_expert_only(s) and (s.get("row") or [None])[0] == "Focus Area Limit":
            pair = _checkbox_pair(s)
            if not pair:
                continue
            raw_lbl = _clean_checklist_label("Focus Area Limit", s.get("name") or "")
            is_tracking = False
            item_lbl = raw_lbl
            if raw_lbl.startswith("Tracking:"):
                is_tracking = True
                item_lbl = raw_lbl[len("Tracking:"):].strip()
            elif raw_lbl.startswith("Tracking "):
                is_tracking = True
                item_lbl = raw_lbl[len("Tracking "):].strip()
            if not item_lbl:
                item_lbl = s.get("name") or raw_lbl
            low_lbl = item_lbl.strip().lower()
            rank = _AF_AREA_RANK.get(low_lbl, 99)
            slot = {
                "label": item_lbl,
                "key": s["key"],
                "on_value": pair[0],
                "off_value": pair[1],
                "group": "tracking" if is_tracking else "standard",
            }
            fal_raw.append((is_tracking, rank, low_lbl, slot))
    if fal_raw:
        fal_raw.sort(key=lambda t: (t[0], t[1], t[2]))
        panels.append({"kind": "focus_area_limit", "heading": ["Focus Area Limit"], "slots": [t[3] for t in fal_raw]})

    # DISP (Screen Disp) Set — per Monitor/Finder screen
    disp_buckets: dict[tuple[str, str], list[dict]] = {}
    for s in settings:
        row = s.get("row") or []
        if _is_expert_only(s) or not row or row[0] not in ("DISP (Screen Disp) Set", "DISP (Screen Display)"):
            continue
        screen = row[1] if len(row) >= 2 and row[1] in ("Monitor", "Finder") else (
            "Finder" if "finder" in (s.get("name") or "").lower() else "Monitor"
        )
        disp_buckets.setdefault((row[0], screen), []).append(s)
    for (row0, screen), dlist in disp_buckets.items():
        selectors: list[str] = []
        raw_entries: list[tuple[dict, str, str, int, int]] = []
        timeouts: list[tuple[str, str, str, int, int]] = []
        sub_toggles: list[tuple[str, str, str, str, int, int]] = []
        for s in dlist:
            nm = s.get("name") or ""
            if s.get("scalar", True) and len(s.get("values") or []) >= 4 and "disp mode" in nm.lower():
                selectors.append(s["key"])
                continue
            scope, canon, sub_part = _disp_scope_and_key(nm)
            tp = _timeout_pair(s)
            if tp:
                timeouts.append((scope, canon, s["key"], tp[0], tp[1]))
                continue
            cp = _checkbox_pair(s)
            if cp:
                if sub_part:
                    sub_toggles.append((scope, canon, sub_part, s["key"], cp[0], cp[1]))
                else:
                    raw_entries.append((s, scope, canon, cp[0], cp[1]))
        if len(raw_entries) < 3:
            continue
        multi_scope = len({sc for _, sc, _, _, _ in raw_entries}) > 1
        dslots: list[dict] = []
        for s, scope, canon, on_v, off_v in raw_entries:
            ent: dict = {
                "label": _clean_disp_label(s.get("name") or "", scope, multi_scope),
                "key": s["key"],
                "on_value": on_v,
                "off_value": off_v,
            }
            if scope:
                ent["tag"] = scope
            to_i = next((i for i, (sc, k, *_) in enumerate(timeouts) if sc == scope and k == canon), None)
            if to_i is None:
                to_i = next((i for i, (_, k, *_) in enumerate(timeouts) if k == canon), None)
            if to_i is not None:
                _, _, tk, to_on, to_off = timeouts.pop(to_i)
                ent["timeout_key"], ent["timeout_on"], ent["timeout_off"] = tk, to_on, to_off
            st_list = []
            rem_subs = []
            for st in sub_toggles:
                if st[1] == canon and (st[0] == scope or not multi_scope):
                    st_list.append({"label": st[2], "key": st[3], "on_value": st[4], "off_value": st[5]})
                else:
                    rem_subs.append(st)
            sub_toggles = rem_subs
            if st_list:
                ent["sub_toggles"] = st_list
            dslots.append(ent)
        p = {"kind": "disp_cycle", "heading": [row0, screen], "slots": dslots}
        if selectors:
            p["keys"] = selectors
        panels.append(p)

    # Rating Set (Custom Key) & Target Img (Rating) (excluding Copy)
    star_buckets: dict[tuple[str, ...], list[dict]] = {}
    for s in settings:
        row = s.get("row") or []
        if _is_expert_only(s) or not row or row[0] == "Copy":
            continue
        if row[0] in ("Rating Set (Custom Key)", "Rating Set(Custom Key)") or row[-1] == "Target Img (Rating)":
            pair = _checkbox_pair(s)
            tag = _rating_star_tag(s)
            if pair and tag:
                star_buckets.setdefault(tuple(row), []).append({"label": s.get("name") or "", "key": s["key"], "on_value": pair[0], "off_value": pair[1], "tag": tag})
    for h_tup, sslots in star_buckets.items():
        if len(sslots) >= 4:
            panels.append({"kind": "star_rating", "heading": list(h_tup), "slots": sslots})

    # Copy form
    copy_slots = []
    saw_summary = False
    for s in settings:
        if not _is_expert_only(s) and (s.get("row") or [None])[0] == "Copy":
            nm = s.get("name") or ""
            pair = _checkbox_pair(s)
            tag = _rating_star_tag(s)
            if pair and tag:
                copy_slots.append({"label": nm, "key": s["key"], "role": "star", "on_value": pair[0], "off_value": pair[1], "tag": tag})
            else:
                lbl = nm[5:].strip() if nm.startswith("Copy:") else nm
                ent = {"label": lbl or nm, "key": s["key"], "role": "selector"}
                if "target group" in nm.lower() or not saw_summary:
                    ent["group"] = "summary"
                    saw_summary = True
                copy_slots.append(ent)
    if copy_slots:
        cp_panel: dict = {"kind": "copy_form", "heading": ["Copy"], "slots": copy_slots}
        first_star = next((sl for sl in copy_slots if sl.get("role") == "star"), None)
        if first_star:
            s_nm = first_star.get("label") or ""
            s_trim = s_nm.split(": ", 1)[1].strip() if ": " in s_nm else s_nm.strip()
            s_cap = s_trim.rstrip("★ \t").removesuffix("OFF").strip()
            if s_cap:
                cp_panel["caption"] = s_cap
        gate_slot = next((sl for sl in copy_slots if sl.get("role") == "selector" and "target img" in (sl.get("label") or "").lower()), None)
        if gate_slot and gate_slot["key"] in by_key:
            gvs = [int(c) for c, l in (by_key[gate_slot["key"]].get("values") or []) if "rating" in str(l).lower()]
            if gvs:
                cp_panel["gate_key"] = gate_slot["key"]
                cp_panel["gate_values"] = gvs
        panels.append(cp_panel)

    # Playback Filter Condition
    pfc_slots = []
    for s in settings:
        if not _is_expert_only(s) and (s.get("row") or [None])[0] == "Playback Filter Condition":
            nm = s.get("name") or ""
            low = nm.lower()
            if low.endswith((" never set", " not set")) or low.startswith("rating set(custom key)") or ("is valid rating" in low and "selecting" in low):
                pfc_slots.append({"label": nm, "key": s["key"], "role": "internal"})
                continue
            grp = _classify_filter_group(s)
            if not grp:
                continue
            if not s.get("scalar", True) and s.get("index") is None and grp in ("Date", "Folder"):
                pfc_slots.append({"label": nm, "key": s["key"], "group": grp, "role": "card_array"})
                continue
            if s.get("scalar", True) and len(s.get("values") or []) == 1:
                pfc_slots.append({"label": nm, "key": s["key"], "role": "internal"})
                continue
            entry = {"label": nm, "key": s["key"], "group": grp}
            tag = _rating_star_tag(s)
            ep = _filter_enable_pair(s)
            cp = _checkbox_pair(s)
            looks_box = "(box)" in low or low.startswith("is valid playback filter") or (len(s.get("values") or []) == 2 and str(s["values"][0][1]).strip().lower() == "not ticked")
            if grp == "Rating" and not looks_box and cp and tag:
                entry["role"] = "star"
                entry["on_value"], entry["off_value"], entry["tag"] = cp[0], cp[1], tag
            elif looks_box and ep:
                entry["role"] = "enable"
                entry["on_value"], entry["off_value"] = ep[0], ep[1]
            else:
                entry["role"] = "value"
            pfc_slots.append(entry)
    if pfc_slots:
        panels.append({"kind": "playback_filter", "heading": ["Playback Filter Condition"], "slots": pfc_slots})

    # Checklists (including Recognition Target > Auto)
    for heading_lbl in sorted(_CHECKLIST_HEADINGS):
        cslots = []
        for s in settings:
            if not _is_expert_only(s) and heading_lbl in (s.get("row") or []):
                pair = _checkbox_pair(s)
                if pair:
                    cslots.append({"label": _clean_checklist_label(heading_lbl, s.get("name") or ""), "key": s["key"], "on_value": pair[0], "off_value": pair[1]})
        if len(cslots) >= 2:
            h_low = heading_lbl.lower()
            if "different" in h_low or "separate" in h_low:
                sw, cap = "separate", "Checked settings keep separate values between Still and Movie/S&Q"
            elif "limit" in h_low or any(any(w in str(l).lower() for w in ("allow", "restrict", "limit")) for s in settings if heading_lbl in (s.get("row") or []) for _, l in (s.get("values") or [])):
                sw, cap = "allowed", None
            else:
                sw, cap = "enabled", None
            p = {"kind": "checklist", "heading": [heading_lbl], "summary_word": sw, "slots": cslots}
            if cap:
                p["caption"] = cap
            panels.append(p)
    auto_recog = [
        s for s in settings
        if not _is_expert_only(s) and (s.get("row") or [])[:2] == ["Recognition Target", "Auto"] and _checkbox_pair(s)
    ]
    if len(auto_recog) >= 3:
        panels.append({
            "kind": "checklist",
            "heading": ["Recognition Target", "Auto"],
            "summary_word": "enabled",
            "caption": "Subjects active when Recognition Target is set to Auto",
            "leading_only": True,
            "slots": [
                {"label": _clean_checklist_label("Auto", s.get("name") or ""), "key": s["key"], "on_value": _checkbox_pair(s)[0], "off_value": _checkbox_pair(s)[1]}
                for s in auto_recog
            ],
        })

    # Time Code Preset
    tc_rows = [s for s in settings if not _is_expert_only(s) and (s.get("row") or [None])[0] == "Time Code Preset"]
    if len(tc_rows) == 4:
        tc_rows_ord = []
        for kw in ("hour", "minute", "second", "frame"):
            hit = next((s for s in tc_rows if kw in (s.get("name") or "").lower()), None)
            if hit:
                tc_rows_ord.append(hit["key"])
        if len(tc_rows_ord) != 4:
            tc_rows_ord = [s["key"] for s in sorted(tc_rows, key=lambda x: x["id"])]
        tc_fmt = next(
            (s for s in settings if not _is_expert_only(s) and (s.get("row") or []) == ["Time Code Format"] and any(str(l).strip().lower() == "df" for _, l in (s.get("values") or []))),
            None,
        )
        p = {"kind": "timecode", "heading": ["Time Code Preset"], "keys": tc_rows_ord}
        if tc_fmt:
            p["format_key"] = tc_fmt["key"]
            p["df_values"] = [int(c) for c, l in tc_fmt["values"] if str(l).strip().lower() == "df"]
        panels.append(p)

    # User Bit Preset
    ub_rows = [s for s in settings if not _is_expert_only(s) and (s.get("row") or [None])[0] == "User Bit Preset"]
    if len(ub_rows) == 4:
        ub_ord = []
        for n in ("byte 1", "byte 2", "byte 3", "byte 4"):
            hit = next((s for s in ub_rows if (s.get("name") or "").lower().endswith(n)), None)
            if hit:
                ub_ord.append(hit["key"])
        if len(ub_ord) != 4:
            ub_ord = [s["key"] for s in sorted(ub_rows, key=lambda x: x["id"])]
        panels.append({"kind": "user_bit", "heading": ["User Bit Preset"], "keys": ub_ord})

    # Interval Shoot Func. & BULB Timer Settings
    for h_lbl, skind in (("Interval Shoot Func.", "interval"), ("BULB Timer Settings", "bulb")):
        iv_settings = [s for s in settings if not _is_expert_only(s) and (s.get("row") or [None])[0] == h_lbl]
        if not iv_settings:
            continue
        iv_slots = []
        for s in iv_settings:
            leaf = (s.get("row") or [""])[-1]
            low = (s.get("name") or "").lower()
            has_rng = bool(s.get("range"))
            if leaf in ("Interval Shooting", "BULB Timer") or (len(s.get("values") or []) == 2 and (("interval" in low and "mode" in low) or low == "interval shooting" or "bulb timer" in low)):
                role = "toggle"
            elif (leaf == "Shooting Start Time" or "start time" in low) and has_rng:
                role = "start_time"
            elif (leaf == "Shooting Interval" or "shooting interval" in low) and has_rng:
                role = "interval"
            elif (leaf == "Number of Shots" or "number of shots" in low) and has_rng:
                role = "shots"
            elif (leaf == "Exposure Time" or "exposure time" in low) and has_rng:
                role = "exposure_time"
            else:
                role = "other"
            iv_slot: dict = {"label": leaf or s.get("name") or "", "key": s["key"], "role": role}
            if role == "toggle":
                tpair = _checkbox_pair(s)
                if tpair is None and len(s.get("values") or []) == 2:
                    (v0, l0), (v1, l1) = s["values"][0], s["values"][1]
                    a_l, b_l = str(l0).strip().lower(), str(l1).strip().lower()
                    if a_l == "off" and b_l != "off":
                        tpair = (int(v1), int(v0))
                    elif b_l == "off" and a_l != "off":
                        tpair = (int(v0), int(v1))
                if tpair:
                    iv_slot["on_value"], iv_slot["off_value"] = tpair[0], tpair[1]
            iv_slots.append(iv_slot)
        panels.append({
            "kind": "interval_bulb",
            "heading": [h_lbl],
            "sub_kind": skind,
            "keys": [s["key"] for s in iv_settings],
            "slots": iv_slots,
        })

    # Reg. Flash Shooting Set
    rf_settings = [s for s in settings if not _is_expert_only(s) and (s.get("row") or [None])[0] == "Reg. Flash Shooting Set"]
    rf_slots: list[dict] = []
    rf_seen: set[str] = set()
    for s in rf_settings:
        low = (s.get("name") or "").lower()
        leaf = (s.get("row") or [""])[-1].lower()
        vals = s.get("values") or []
        cp = _checkbox_pair(s)
        if len(vals) == 2 and ("ss range" in low or "shutter speed range" in low or leaf == "shutter speed range") and "ss_toggle" not in rf_seen:
            tpair = cp
            if tpair is None:
                (v0, l0), (v1, l1) = vals[0], vals[1]
                a_l, b_l = str(l0).strip().lower(), str(l1).strip().lower()
                if a_l == "off" and b_l != "off":
                    tpair = (int(v1), int(v0))
                elif b_l == "off" and a_l != "off":
                    tpair = (int(v0), int(v1))
            ent: dict = {"label": "Shutter Speed Range", "key": s["key"], "role": "ss_toggle"}
            if tpair:
                ent["on_value"], ent["off_value"] = tpair[0], tpair[1]
            rf_slots.append(ent)
            rf_seen.add("ss_toggle")
        elif len(vals) == 2 and (low.endswith("iso") or leaf == "iso") and cp and "iso_toggle" not in rf_seen:
            rf_slots.append({"label": "ISO", "key": s["key"], "role": "iso_toggle", "on_value": cp[0], "off_value": cp[1]})
            rf_seen.add("iso_toggle")
        elif len(vals) != 2 and ("shutter speed min" in low or ("ss range" in low and "min" in low) or leaf == "minimum speed") and "ss_min" not in rf_seen:
            rf_slots.append({"label": s.get("row")[-1] if s.get("row") else (s.get("name") or ""), "key": s["key"], "role": "ss_min"})
            rf_seen.add("ss_min")
        elif len(vals) != 2 and ("shutter speed max" in low or ("ss range" in low and "max" in low) or leaf == "maximum speed") and "ss_max" not in rf_seen:
            rf_slots.append({"label": s.get("row")[-1] if s.get("row") else (s.get("name") or ""), "key": s["key"], "role": "ss_max"})
            rf_seen.add("ss_max")
        elif not cp and len(vals) >= 10 and ("iso auto min" in low or "iso auto min" in leaf) and "iso_min" not in rf_seen:
            rf_slots.append({"label": s.get("row")[-1] if s.get("row") else (s.get("name") or ""), "key": s["key"], "role": "iso_min"})
            rf_seen.add("iso_min")
        elif not cp and len(vals) >= 10 and ("iso auto max" in low or "iso auto max" in leaf) and "iso_max" not in rf_seen:
            rf_slots.append({"label": s.get("row")[-1] if s.get("row") else (s.get("name") or ""), "key": s["key"], "role": "iso_max"})
            rf_seen.add("iso_max")
        elif not cp and len(vals) >= 10 and ("iso" in low or leaf == "iso") and "flash_iso" not in rf_seen:
            ent = {"label": s.get("row")[-1] if s.get("row") else (s.get("name") or ""), "key": s["key"], "role": "flash_iso"}
            auto_code = next((int(c) for c, l in vals if "AUTO" in str(l).upper()), None)
            if auto_code is not None:
                ent["on_value"] = auto_code
            rf_slots.append(ent)
            rf_seen.add("flash_iso")
    if len(rf_slots) >= 3:
        panels.append({"kind": "reg_flash", "heading": ["Reg. Flash Shooting Set"], "keys": [s["key"] for s in rf_settings], "slots": rf_slots})

    # Zebra Level > Custom 1 / Custom 2
    for slot_lbl in ("Custom 1", "Custom 2"):
        zs = [s for s in settings if not _is_expert_only(s) and (s.get("row") or [])[:2] == ["Zebra Level", slot_lbl]]
        if not zs:
            continue
        p = {
            "kind": "zebra_custom",
            "heading": ["Zebra Level", slot_lbl],
            "option_label": slot_lbl,
            "defaults": [70, 5, 100],
            "ire_max": 109,
        }
        for s in zs:
            low = (s.get("name") or "").lower()
            if low.endswith("type") and len(s.get("values") or []) == 2:
                p.setdefault("mode_key", s["key"])
                lvs = [int(c) for c, l in s["values"] if "lower" in str(l).lower()]
                if lvs:
                    p["lower_values"] = lvs
            elif low.endswith("standard"):
                p.setdefault("std_key", s["key"])
            elif low.endswith("range"):
                p.setdefault("range_key", s["key"])
            elif low.endswith("lower limit"):
                p.setdefault("lower_key", s["key"])
        if "mode_key" in p:
            panels.append(p)

    # Brightness (Monitor / Viewfinder)
    for h_lbl in ("Monitor Brightness", "Viewfinder Bright."):
        bs = [s for s in settings if not _is_expert_only(s) and (s.get("row") or [None])[0] == h_lbl]
        setup_s = next((s for s in bs if 2 <= len(s.get("values") or []) <= 6 and any("manual" in str(l).lower() for _, l in s["values"])), None)
        manual_s = next(
            (
                s for s in bs
                if s["key"] != (setup_s["key"] if setup_s else "")
                and (
                    s.get("range")
                    or (s.get("row") or [""])[-1].strip().lower() == "manual brightness"
                    or any(str(l).strip().lower() in ("±0", "0", "+1", "+2", "-1", "plus 1", "minus 1") for _, l in (s.get("values") or []))
                )
            ),
            None,
        )
        if setup_s and manual_s:
            auto_vals = [int(c) for c, l in setup_s["values"] if "manual" not in str(l).lower()]
            p = {
                "kind": "brightness",
                "heading": [h_lbl],
                "setup_key": setup_s["key"],
                "manual_key": manual_s["key"],
            }
            if auto_vals:
                p["auto_values"] = auto_vals
            panels.append(p)

    # File/Folder Settings & File Settings preview
    for h_lbl, is_movie in (("File/Folder Settings", False), ("File Settings", True)):
        fs = [s for s in settings if not _is_expert_only(s) and (s.get("row") or [None])[0] == h_lbl]
        if not fs:
            continue
        prev: dict = {
            "kind": "movie" if is_movie else "still",
            "default_folder": "100MSDCF" if not is_movie else "PRIVATE/M4ROOT/CLIP",
            "date_folder": "100YMMDD" if not is_movie else "YYYYMMDD",
            "default_prefix": "DSC" if not is_movie else "C",
            "sample_stem": "DSC00001" if not is_movie else "C0001",
            "sample_ext": ".MP4" if is_movie else ".ARW",
        }
        fmt_s = None
        for s in fs:
            low = (s.get("name") or "").lower()
            leaf = (s.get("row") or [""])[-1].lower()
            if ("file name (prefix)" in low or leaf == "set file name") and "prefix_key" not in prev:
                prev["prefix_key"] = s["key"]
            elif ("folder name" in low or leaf == "folder name") and "folder_form_key" not in prev:
                prev["folder_form_key"] = s["key"]
                dvs = [int(c) for c, l in (s.get("values") or []) if "date" in str(l).lower()]
                if dvs:
                    prev["date_folder_values"] = dvs
            elif ("file number" in low or leaf == "file number") and "number_key" not in prev:
                prev["number_key"] = s["key"]
                rvs = [int(c) for c, l in (s.get("values") or []) if str(l).strip().lower() == "reset"]
                if rvs:
                    prev["reset_values"] = rvs
            elif ("file name format" in low or leaf == "file name format") and "format_key" not in prev:
                prev["format_key"] = s["key"]
                fmt_s = s
            elif ("title name" in low or leaf == "title name settings") and "title_key" not in prev:
                prev["title_key"] = s["key"]
            elif ("camera id" in low or leaf == "camera id") and "cam_id_key" not in prev:
                prev["cam_id_key"] = s["key"]
            elif ("reel" in low or leaf == "reel number") and "reel_key" not in prev:
                prev["reel_key"] = s["key"]
            elif ("camera position" in low or leaf == "camera position") and "cam_pos_key" not in prev:
                prev["cam_pos_key"] = s["key"]
        if not is_movie:
            prev["still_template"] = "DCIM/{folder}/{prefix}00001{ext}"
        else:
            mf_templates = [
                ("cam id", "{cam_id}{reel:03}{cam_pos}0001_YYMMDD_0000{ext}"),
                ("date + title", "YYYYMMDD_{title}0001{ext}"),
                ("title + date", "{title}_YYYYMMDD_0001{ext}"),
                ("title", "{title}0001{ext}"),
                ("", "{default_prefix}0001{ext}"),
            ]
            mfs = []
            for tok, tpl in mf_templates:
                ent: dict = {"template": tpl}
                if tok:
                    ent["match_token"] = tok
                    if fmt_s and fmt_s.get("values"):
                        mvs = [int(c) for c, l in fmt_s["values"] if tok in str(l).lower()]
                        if mvs:
                            ent["match_values"] = mvs
                mfs.append(ent)
            prev["movie_formats"] = mfs
        panels.append({"kind": "file_preview", "heading": [h_lbl], "preview": prev, "keys": [s["key"] for s in fs]})

    # Touch Pad Operation Area 9-zone picker
    for s in settings:
        vals = s.get("values") or []
        if len(vals) == 9 and all(str(l).strip().lower() in _ZONE_META_4X2 for _, l in vals):
            panels.append({
                "kind": "touch_pad_zones",
                "heading": list(s.get("row") or [s.get("name") or "Operation Area"]),
                "keys": [s["key"]],
                "zones": [
                    {
                        "value": int(c),
                        "mask": _ZONE_META_4X2[str(l).strip().lower()][0],
                        "short_label": _ZONE_META_4X2[str(l).strip().lower()][1],
                        "group": _ZONE_META_4X2[str(l).strip().lower()][2],
                    }
                    for c, l in vals
                ],
            })

    return panels


def _binary_on_off_pair(s: dict) -> tuple[int, int] | None:
    cp = _checkbox_pair(s)
    if cp is not None:
        return cp
    vals = s.get("values") or []
    if len(vals) == 2:
        (v0, l0), (v1, l1) = vals[0], vals[1]
        a_l, b_l = str(l0).strip().lower(), str(l1).strip().lower()
        off_words = ("off", "disable", "disabled")
        if a_l in off_words and b_l not in off_words:
            return (int(v1), int(v0))
        if b_l in off_words and a_l not in off_words:
            return (int(v0), int(v1))
    return None


def _norm_heading_word(text: str) -> str:
    return re.sub(r"[^a-z0-9]+", "", text.lower())


def _build_submenu_panels(
    settings: list[dict],
    cam: dict,
    ui: dict,
    existing_panels: list[dict],
) -> list[dict]:
    claimed_d0: set[str] = set()
    ch = ui.get("custom_holds") or {}
    if len(ch.get("heading") or []) == 1:
        claimed_d0.add(ch["heading"][0])
    iq = ui.get("image_quality") or {}
    if iq.get("heading"):
        claimed_d0.add(iq["heading"])
    if iq.get("rec_media_heading"):
        claimed_d0.add(iq["rec_media_heading"])
    for cg in ui.get("codec_groups") or []:
        if len(cg.get("heading") or []) == 1:
            claimed_d0.add(cg["heading"][0])
    for p in existing_panels:
        if len(p.get("heading") or []) == 1 and p.get("kind") not in ("touch_pad_zones", "bracket_2d"):
            claimed_d0.add(p["heading"][0])

    excluded_tops: set[str] = set(ui.get("memory_menu_rows") or []) | {
        "Camera Set. Memory",
        "Add Item",
        "AF Area Registration",
    }
    for fam in cam.get("families") or []:
        ow = fam.get("owner_row") or []
        if len(ow) == 1:
            excluded_tops.add(ow[0])

    internal_keys = set(ui.get("internal_mode_keys") or [])
    menu_names = [m["name"] for m in (cam.get("menus") or []) if m.get("name")] or [None]

    top_order: list[str] = []
    by_top: dict[str, list[tuple[dict, list[str], str | None]]] = {}
    top_menu_names: dict[tuple[str, str | None], set[str]] = {}

    for s in settings:
        if (
            s.get("area") != "global"
            or _is_expert_only(s)
            or s.get("not_on_camera")
            or s.get("copy_of")
            or s["key"] in internal_keys
        ):
            continue
        rm = s.get("row_menus")
        rps = s.get("row_places") or {}
        seen_top_for_s: set[str] = set()
        for m in menu_names:
            if m and (not rm or m not in rm):
                continue
            rp = rps.get(m) if m else None
            r = list((rp.get("row") if isinstance(rp, dict) and rp.get("row") else s.get("row")) or [])
            uopt = rp.get("under_option") if isinstance(rp, dict) and "under_option" in rp else s.get("under_option")
            if not r:
                continue
            top = r[0]
            if top in claimed_d0 or top in excluded_tops:
                continue
            if len(r) == 1 and uopt:
                continue
            if len(r) == 2 and uopt and uopt == r[1]:
                continue
            if len(r) == 1 and not uopt:
                top_menu_names.setdefault((top, m), set()).add(s.get("name") or s["key"])
            if top not in seen_top_for_s:
                seen_top_for_s.add(top)
                if top not in by_top:
                    top_order.append(top)
                    by_top[top] = []
                by_top[top].append((s, r, uopt))

    out: list[dict] = []
    for top in top_order:
        entries = by_top[top]
        has_deeper = any(len(r) >= 2 for _, r, _ in entries)
        has_screen = any(s.get("screen") for s, _, _ in entries)
        has_multi_top = (not has_screen) and any(
            len(top_menu_names.get((top, m), ())) >= 2 for m in menu_names
        )
        if not has_deeper and not has_multi_top:
            continue

        norm_top = _norm_heading_word(top)
        mode_s = next(
            (
                s for s, r, uopt in entries
                if len(r) == 1 and not uopt and _norm_heading_word(s.get("name") or "") == norm_top
            ),
            None,
        )

        slots: list[dict] = []
        panel_keys: list[str] = []
        for s, r, uopt in entries:
            panel_keys.append(s["key"])
            # Sub-choices attached via under_option to a child row (e.g. Bracket Type's companions)
            # render under their owner setting rather than as standalone top-level slots.
            if len(r) >= 2 and uopt:
                continue
            role = "item"
            grp_lbl: str | None = None
            if mode_s is not None and s["key"] == mode_s["key"]:
                lbl = top
                role = "master"
            elif len(r) >= 2:
                lbl = r[-1]
                if len(r) >= 3:
                    grp_lbl = " › ".join(r[1:-1])
            else:
                nm = (s.get("name") or "").strip()
                low_nm = nm.lower()
                if low_nm.startswith(top.lower() + ":"):
                    lbl = nm[len(top) + 1:].strip()
                elif top == "ISO Range Limit" and ("(lower)" in low_nm or " min" in low_nm):
                    lbl = "Minimum"
                    role = "min"
                elif top == "ISO Range Limit" and ("(upper)" in low_nm or " max" in low_nm):
                    lbl = "Maximum"
                    role = "max"
                else:
                    lbl = nm or top

            slot: dict = {"label": lbl, "key": s["key"], "role": role}
            if grp_lbl:
                slot["group"] = grp_lbl

            if role == "master":
                tpair = _binary_on_off_pair(s)
                if tpair is not None:
                    slot["on_value"], slot["off_value"] = tpair[0], tpair[1]
            elif mode_s is None and not slots and len(entries) >= 2 and not grp_lbl:
                tpair = _binary_on_off_pair(s)
                if tpair is not None:
                    top_w0 = re.split(r"[\s/.-]+", top.strip().lower())[0]
                    lbl_w0 = re.split(r"[\s/.-]+", lbl.strip().lower())[0]
                    if (top_w0 and top_w0 == lbl_w0) or top.strip().lower().startswith(lbl.strip().lower()):
                        slot["role"] = "toggle"
                        slot["on_value"], slot["off_value"] = tpair[0], tpair[1]

            slots.append(slot)

        if not slots:
            continue

        p: dict = {
            "kind": "submenu",
            "heading": [top],
            "keys": panel_keys,
            "slots": slots,
        }
        if mode_s is not None:
            p["mode_key"] = mode_s["key"]

        roles = {sl.get("role") for sl in slots}
        if {"min", "max"} <= roles:
            p["sub_kind"] = "range_pair"
        elif len(slots) >= 2:
            slot_settings = [next((s for s, _, _ in entries if s["key"] == sl["key"]), None) for sl in slots]
            if all(
                st is not None
                and len(st.get("values") or []) >= 2
                and sum(1 for _, l in st["values"] if str(l).strip().lower().endswith(" fps")) >= len(st["values"]) * 0.8
                for st in slot_settings
            ):
                p["sub_kind"] = "fps_list"

        out.append(p)

    return out


def _build_parent_gates(settings: list[dict], orientation_groups: list[dict], custom_holds: dict | None) -> list[dict]:
    grouped: dict[tuple[str, tuple[int, ...], str | None], list[str]] = {}
    seen_pairs: set[tuple[str, str]] = set()
    by_key = {s["key"]: s for s in settings}

    def _add(child_key: str, parent_key: str, enabled_values: list[int], note: str | None = None) -> None:
        ev = tuple(sorted(set(enabled_values)))
        if child_key == parent_key or not ev or (child_key, parent_key) in seen_pairs:
            return
        seen_pairs.add((child_key, parent_key))
        grouped.setdefault((parent_key, ev, note), []).append(child_key)

    def _on_values(s: dict) -> list[int]:
        return [
            int(c) for c, l in (s.get("values") or [])
            if str(l).strip().lower() not in ("off", "not ticked", "unchecked", "no", "not registered", "invalid", "disable", "disabled")
        ]

    # 1. Reg. Flash Shooting Set sub-rows gated on top-level toggle
    rf_toggles = [s for s in settings if not _is_expert_only(s) and (s.get("row") or []) == ["Reg. Flash Shooting Set"] and s.get("values")]
    for s in settings:
        row = s.get("row") or []
        if _is_expert_only(s) or len(row) < 2 or row[0] != "Reg. Flash Shooting Set":
            continue
        sub = row[1].lower()
        tog = next((p for p in rf_toggles if sub in (p.get("name") or "").lower()), None)
        if tog:
            _add(s["key"], tog["key"], _on_values(tog), f"Gated on {row[1]}")

    # 2. Custom hold value rows gated on their registered toggle
    if custom_holds:
        for r in custom_holds.get("rows") or []:
            for cell in r.get("cells") or []:
                vk = cell.get("val_key")
                rk = cell.get("reg_key")
                if vk and rk and vk != rk and rk in by_key:
                    on_v = _on_values(by_key[rk])
                    if on_v:
                        _add(vk, rk, on_v, "Override toggle must be enabled")

    # 3. Vertical orientation AF rows gated on orientation switch
    for og in orientation_groups:
        sw_k = og.get("switch_key")
        on_v = og.get("vertical_on_values") or []
        if not sw_k or not on_v:
            continue
        for ent in og.get("entries") or []:
            if ent.get("orientation") in ("vertical", "vertical_down", "vertical_up"):
                for ck in ent.get("keys") or []:
                    _add(ck, sw_k, on_v, "Vertical orientation switch must be enabled")

    # 4. Creative Look sub-parameters gated on Picture Profile == Off
    pp_parents = [
        s for s in settings
        if not _is_expert_only(s) and (s.get("row") or []) == ["Picture Profile"] and not s.get("under_option") and s.get("values")
    ]
    cl_children = [
        s for s in settings
        if s.get("area") == "global" and not _is_expert_only(s) and (s.get("row") or [None])[0] == "Creative Look" and s.get("under_option")
    ]
    for pp in pp_parents:
        off_vals = [int(c) for c, l in pp["values"] if str(l).strip().lower() in ("off", "—", "")]
        if off_vals:
            for ch in cl_children:
                _add(ch["key"], pp["key"], off_vals, "Picture Profile must be Off")

    # 5. Interval Shoot Func. & BULB Timer Settings children gated on master toggle
    for h_lbl, t_lbl in (
        ("Interval Shoot Func.", "Interval Shooting"),
        ("BULB Timer Settings", "BULB Timer"),
    ):
        tog = next(
            (s for s in settings if not _is_expert_only(s) and (s.get("row") or []) == [h_lbl, t_lbl] and s.get("values")),
            None,
        )
        if tog:
            on_v = _on_values(tog)
            if on_v:
                for ch in settings:
                    row = ch.get("row") or []
                    if ch.get("area") == "global" and not _is_expert_only(ch) and len(row) >= 2 and row[0] == h_lbl and row[1] != t_lbl:
                        _add(ch["key"], tog["key"], on_v, f"{t_lbl} must be On")

    gates: list[dict] = []
    for (pk, ev, note), cks in grouped.items():
        g: dict = {"parent_key": pk, "enabled_values": list(ev), "child_keys": sorted(set(cks))}
        if note:
            g["note"] = note
        gates.append(g)
    return gates


def _tab_icon_kind(name: str) -> str:
    low = (name or "").lower()
    if "shoot" in low or "camera" in low:
        return "camera"
    if "exposure" in low or "color" in low:
        return "exposure"
    if "focus" in low or "af" in low:
        return "focus"
    if "play" in low:
        return "playback"
    if "net" in low:
        return "network"
    if "setup" in low:
        return "setup"
    if "memor" in low:
        return "memories"
    if low.startswith("my"):
        return "star"
    return "records"


def attach_ui_facts(doc: dict) -> dict:
    """Strip previously emitted UI keys and deterministically attach `camera.ui` and per-setting UI metadata."""
    _strip_old(doc)
    settings = doc.get("settings") or []
    _attach_display_names(settings)
    _attach_number_formats(settings)
    _attach_display_labels(settings)
    _attach_short_labels(settings)
    _attach_per_body(settings)
    _attach_slot_labels(settings)
    _attach_grid_2d(settings)
    _attach_bracket_grids(settings)
    _attach_coord_pairs(settings)
    _attach_picker_categories(doc)
    _attach_scale_and_sentinels(settings)
    _attach_modes_labels(settings)

    cam = doc.get("camera")
    if isinstance(cam, dict):
        ui: dict = {}
        tab_icons: dict[str, str] = {}
        for t in doc.get("tabs") or []:
            if t:
                tab_icons[t] = _tab_icon_kind(t)
        mm_name = ((cam.get("text") or {}).get("my_menu_name") or "").strip()
        if mm_name:
            tab_icons.setdefault(mm_name, _tab_icon_kind(mm_name))
        if tab_icons:
            ui["tab_icons"] = tab_icons
        movie_menus = []
        for m in cam.get("menus") or []:
            mname = m.get("name") or ""
            mmodes = m.get("modes") or []
            if not mname:
                continue
            if mname.lower() in ("movie", "s&q", "time-lapse") or (mmodes and all(md in ("Movie", "S&Q", "Time-lapse") for md in mmodes)):
                movie_menus.append(mname)
        if movie_menus:
            ui["movie_menus"] = movie_menus
        if any((m.get("label") or "") == "NTSC/PAL Selector" for m in (doc.get("menu") or [])) or any(
            (s.get("row") or [None])[0] == "NTSC/PAL Selector" for s in settings
        ):
            ui["video_system_row"] = "NTSC/PAL Selector"
        af_reg = _build_af_registration(settings)
        if af_reg:
            ui["af_registration"] = af_reg
        scr_hidden = _build_screen_hidden_keys(settings)
        if scr_hidden:
            ui["screen_hidden_keys"] = scr_hidden
        akg = _build_also_kept_groups(settings)
        if akg:
            ui["also_kept_groups"] = akg
        wbc = _build_wb_ctemp(settings)
        if wbc:
            ui["wb_ctemp"] = wbc
        ui["no_record_notes"] = _build_no_record_notes()
        ui["diagnostics"] = _build_diagnostics()
        if any(s.get("screen") or s.get("pane") for s in settings):
            ui["also_kept_label"] = "Saved AF box & tracking positions"
        mem_reg = ((cam.get("text") or {}).get("memory_register_menu") or "").strip()
        mem_rows = []
        if mem_reg:
            mem_rows.append(mem_reg)
        if "Recall Camera Setting" not in mem_rows and (
            any((m.get("label") or "") == "Recall Camera Setting" for m in (doc.get("menu") or []))
            or any((s.get("row") or [None])[0] == "Recall Camera Setting" for s in settings)
        ):
            mem_rows.append("Recall Camera Setting")
        if mem_rows:
            ui["memory_menu_rows"] = mem_rows
        if mem_reg:
            hit_s = next((s for s in settings if (s.get("row") or [None])[0] == mem_reg), None)
            if hit_s:
                tab_n = hit_s.get("row_tab") or hit_s.get("tab") or ""
                grp_n = hit_s.get("row_group") or hit_s.get("group") or ""
                parts = [p for p in ("MENU", tab_n, grp_n, mem_reg) if p]
                ui["memory_register_path"] = " → ".join(parts)
            else:
                hit_m = next((m for m in (doc.get("menu") or []) if m.get("label") == mem_reg), None)
                if hit_m:
                    parts = [p for p in ("MENU", hit_m.get("tab") or "", hit_m.get("group") or "", mem_reg) if p]
                    ui["memory_register_path"] = " → ".join(parts)
        if cam.get("file"):
            ui["card_folders"] = [
                "SONY/SETTING/*/CAMSET",
                "PRIVATE/SONY/SETTING/*/CAMSET",
                "PRIVATE/SONY/CAMSET",
            ]
        if cam.get("memory_sets"):
            ui["card_presets_note"] = "card M1–M4 presets live as separate settings files on the memory card"
            sec_counts = cam.get("section_counts") or []
            if len(sec_counts) >= 2:
                cp: dict = {
                    "relative_dir": "..",
                    "file_prefix": "CAMPR",
                    "digits": 2,
                    "file_ext": ".DAT",
                    "video_system_tags": {"0": "N", "1": "P"},
                    "slots_per_mode": 4,
                    "slot_prefix": "M",
                    "name_prefix": "Card M",
                    "standalone_name": "Card Preset",
                    "write_blocked_reason": (
                        "Card M1–M4 presets live on the memory card rather than inside the camera body: "
                        "save this preset file to your SD or CFexpress card to recall it on the camera."
                    ),
                }
                sample_name = (cam.get("sample") or "").strip()
                if sample_name:
                    from camkit import ROOT as _ROOT
                    from camkit import camset as _camset
                    sample_p = _ROOT / "editor" / "definitions" / sample_name
                    if sample_p.is_file():
                        try:
                            mem_sig = _camset.read(sample_p).section_signature(1)
                            if mem_sig:
                                cp["memory_signature"] = mem_sig
                        except Exception:
                            pass
                ui["card_presets"] = cp
        if any(s.get("per_body") for s in settings):
            ui["per_body_label"] = "Include file name prefix & meter calibration"
            ui["per_body_hover"] = (
                "When off (recommended for B-cam cloning), Copy ALL settings preserves per-body "
                "file/title prefixes and meter calibration on the destination file."
            )
        smd = _build_shoot_mode_dial(doc, settings)
        if smd:
            ui["shoot_mode_dial"] = smd
        mf = _build_memory_filled(doc, settings)
        if mf:
            ui["memory_filled"] = mf
            ui["unregistered_write_warning"] = (
                "This camera ignores slot-registration flags in settings files, so edits to {slots} "
                "will not activate until saved once on the camera body."
            )
        mh = _build_memories_hud(doc, settings)
        if mh:
            ui["memories_hud"] = mh
        dm = _build_drive_mode(settings, cam)
        if dm:
            ui["drive_mode"] = dm
        og = _build_orientation_groups(settings)
        if og:
            ui["orientation_groups"] = og
        iq = _build_image_quality(settings)
        if iq:
            ui["image_quality"] = iq
        cg = _build_codec_groups(settings)
        if cg:
            ui["codec_groups"] = cg
        ch = _build_custom_holds(settings)
        if ch:
            ui["custom_holds"] = ch
        pg = _build_parent_gates(settings, og, ch)
        if pg:
            ui["parent_gates"] = pg
        dt = _build_dedup_twins(settings)
        if dt:
            ui["dedup_twins"] = dt
        panels = _build_panels(settings)
        panels.extend(_build_submenu_panels(settings, cam, ui, panels))
        if panels:
            ui["panels"] = panels
        if ui:
            cam["ui"] = ui
    return doc

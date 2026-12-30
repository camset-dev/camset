#!/usr/bin/env python3
"""Compile the shared photographer help catalog (data/help_catalog.json) into per-camera help files.

    .venv/bin/python kit/tools/build_help.py --write     # regenerate all 16 data/<model>_fw<fw>/help_*.json files
    .venv/bin/python kit/tools/build_help.py --check     # verify generated files match data/help_catalog.json
    .venv/bin/python kit/tools/build_help.py --stats     # print coverage and Tier 2 guide counts per camera

The catalog is authored strictly from public definition metadata and general photography/videography
knowledge (never from private/help/ or Sony's Help Guide; docs/decisions/0013, docs/decisions/0014).
Each per-camera output keeps only entries matching that camera's settings and option values[].
"""
from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import ROOT, definitions, help_files  # noqa: E402

CATALOG_PATH = ROOT / "data" / "help_catalog.json"
DEFS_DIR = ROOT / "editor" / "definitions"

_RE_PP = re.compile(r"^Picture Profile > PP\d+ > (.+)$")
_RE_PP_NAME = re.compile(r"^PP\d+ (.+)$")
_RE_RCH_GRP = re.compile(r"^Recall Custom hold (\d+)$")
_RE_RCH_ROW = re.compile(r"^Reg\. Custom Shoot Set > Recall Custom hold (\d+)(?: > (.+))?$")
_RE_REC_SET = re.compile(r"^Record Setting \((.+)\)$")
_RE_REC_FPS = re.compile(r"^Rec Frame Rate \((.+)\)$")
_RE_SLOT_SUFFIX = re.compile(r"\s+\((?:Slot [12]|one slot)(?:, copy)?\)$")
_RE_CUSTOM_KEY = re.compile(r"^Custom Key \(([^)]+)\):\s*(.+)$")
_RE_DIAL_KEY = re.compile(r"^(?:My Dial (\d+)|Dial/Wheel(?: \(([^)]+)\))?):\s*(.+)$")
_RE_MM_ITEM = re.compile(r"^My Menu\s*(?:page\s*\d+\s*)?(?:item|slot)?\s*\d+", re.I)
_RE_FOCUS_LIMIT = re.compile(r"^Focus Area Limit[:\s]+(.+)$")
_RE_DISP_SET = re.compile(r"^DISP \(([^)]+)\) Set:\s*(.+)$")
_RE_VALID_DISP = re.compile(r"^Valid DISP Mode (?:(?:Still|Movie)\s+)?Shoot\s+(Monitor|Finder)\s+(.+)$")
_RE_DISP_MODE = re.compile(r"^DISP Mode Shoot\s+(Monitor|Finder)(?:\s+(.+))?$")
_RE_ZEBRA_CUST = re.compile(r"^Zebra Level Custom (\d)\s+(.+)$")
_RE_TRK_SHIFT = re.compile(r"^Tracking Shift Range \(([^)]+)\)$")
_RE_TRK_PERS = re.compile(r"^Tracking Persistence Lvl \(([^)]+)\)$")
_RE_RECOG_SENS = re.compile(r"^Recognition Sensitivity \(([^)]+)\)$")
_RE_RECOG_PART = re.compile(r"^(.+?)\s+Recog\.\s*Part:\s*(.+)$")
_RE_RECOG_PART_PAREN = re.compile(r"^Recognition Part \(([^)]+)\)$")
_RE_AUTO_TARGET = re.compile(r"^Auto Recog\.\s*Target:\s*(.+)$")
_RE_AF_POS = re.compile(r"^AF point position ([XY]) \(([^)]+)\)$")
_RE_REG_AF = re.compile(r"^Registered AF area:\s*([^(]+?)\s*\(([^)]+)\)$")
_RE_DRIVE_BRK = re.compile(r"^Drive Mode Bracket\s+(.+)$")
_RE_DRIVE_LIMIT = re.compile(r"^Drive Mode Limit\s+(.+)$")
_RE_SEP_MOVIE = re.compile(r"^Separate Movie\s+(.+)$")
_RE_SEP_FLASH = re.compile(r"^Separate Flash Shooting\s+(.+)$")
_RE_PB_FILTER = re.compile(r"^(?:IS (?:Valid )?)?Playback Filter\s+(.+)$")
_RE_RATING_SEL = re.compile(r"^IS Valid Rating\s+(.+?)\s+Selecting$")
_RE_FILE_FMT_SLOT = re.compile(r"^File Format \((Slot [12] Stills|Movie)\)$")
_RE_PRESET_LENS = re.compile(r"^Preset\s+(?:Normalized\s+)?(?:Lens|Focus|Zoom)\s+.+$")
_RE_CUSTOM_BOX = re.compile(r"^Autofocus Area Custom (\d) (.+)$")
_RE_AF_CD = re.compile(r"^(?:Autofocus Area Contrast Detect AF|Contrast-detect AF)\b.*")
_RE_PPLUT_BASIC = re.compile(r"^PPLUT\d+:\s*Basic Look$")
_RE_FN_MENU = re.compile(r"^Fn Menu(?:\s*\(([^)]+)\)|\s+Settings\s*/\s*([^/]+))", re.I)
_RE_RATING_CUST = re.compile(r"^Rating Set\(Custom Key\):\s*(.+)$")
_RE_REG_FLASH = re.compile(r"^Reg\.\s*Flash Shooting Set:\s*(.+)$")
_RE_BRK_TYPE = re.compile(r"^Bracket Type(?::\s*(.+))?$")
_RE_RCH_BRK = re.compile(r"^Recall Custom hold:\s*(.+)$")
_RE_TRK_SUBJ_SHIFT = re.compile(r"^Subject Recognition\s+(.+?)\s+Tracking Subject Shift Range$")
_RE_REC_MEDIA_NUM = re.compile(r"^Recording Media(?:#\d+|\s*\(([^)]+)\))$")
_RE_ZOOM_SPEED = re.compile(r"^Zoom Speed \((Stby|Rec)\)$")


_PP_GUIDES: dict[str, str] = {
    "Black Gamma": (
        "Raise Range and positive Level to open crushed shadows in harsh contrast without lifting peak highlights, "
        "or go negative to anchor deeper blacks for punchier straight-out-of-camera footage. Leave at 0 when shooting S-Log3 so grading tools control shadow roll-off cleanly."
    ),
    "Black Level": (
        "Lowering Black Level slightly deepens shadow contrast for moody interiors, while raising it preserves dark wardrobe or hair detail on bright stages. "
        "Keep it at 0 for standardized Log or HLG workflows so your LUT's shadow point lands where expected."
    ),
    "Knee": (
        "Switching to Manual lets you pull the highlight shoulder down before skies or window frames clip abruptly into flat white. "
        "Auto works well for unpredictable run-and-gun light; skip manual Knee tweaks when shooting S-Log3 or HLG, whose curves already manage highlights."
    ),
    "Saturation": (
        "Dial slightly negative (-2 to -4) if neon signs, red jerseys, or saturated LEDs clip color channels before luminance peaks. "
        "Positive values add ready-to-share vibrancy for broadcast or web clips, while grading workflows usually leave Saturation at 0 for predictable LUT matching."
    ),
    "Color Phase": (
        "Small negative steps nudge skin slightly cooler/magenta while positive steps tilt warmer/greenish to match mixed tungsten or fluorescent fixtures. "
        "Treat this as a subtle camera-matching trim rather than a creative grade, and reset to 0 between shoots."
    ),
    "Color Depth": (
        "Positive values deepen a single color channel's luminance (making skies or reds appear richer without raising overall saturation) while negative values lighten it. "
        "Keep all six channels at 0 for neutral color charts unless deliberately balancing specific hues in-camera."
    ),
    "Detail": (
        "Lower Detail toward -5 or -7 for organic, film-like edges free of digital halos, then apply mild sharpening selectively in post. "
        "Keep near 0 only when delivering ungraded video straight from the card to web or broadcast."
    ),
    "Color Mode": (
        "Match Color Mode to Gamma: pair S-Log3 with S-Gamut3.Cine for easy LUT and film-like grading, or BT.2020 with HLG. "
        "S-Cinetone gives flattering skin tones straight out of camera with little or no post work."
    ),
    "Gamma": (
        "S-Log3 offers wide highlight and shadow latitude for 10-bit color grading (avoid on 8-bit codecs where shadows band). "
        "HLG suits quick HDR delivery; Cine2, Cine4, or S-Cinetone deliver pleasing contrast with minimal grading."
    ),
}


def load_catalog(path: Path = CATALOG_PATH) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def _apply_override(entry: dict, model: str, fw: str) -> dict:
    out = {k: entry[k] for k in ("help", "guide", "affects") if entry.get(k)}
    by_model = entry.get("by_model") or {}
    for k in (model, f"{model}_fw{fw}"):
        ov = by_model.get(k)
        if isinstance(ov, dict):
            for f in ("help", "guide", "affects"):
                if ov.get(f):
                    out[f] = ov[f]
    if entry.get("option_help"):
        out["option_help_map"] = entry["option_help"]
    return out


def _clean_row_str(row: list[str] | None) -> str:
    return " > ".join(str(x).strip() for x in (row or []) if str(x).strip())


def _lookup_concept(concepts: dict, *keys: str) -> tuple[str, dict] | None:
    for k in keys:
        if k and k in concepts:
            return k, concepts[k]
    return None


def _normalized_candidates(s: dict) -> list[str]:
    grp = (s.get("group") or "").strip()
    tab = (s.get("tab") or "").strip()
    name = (s.get("name") or "").strip()
    row_list = s.get("row") or []
    row = _clean_row_str(row_list)
    base_name = _RE_SLOT_SUFFIX.sub("", name).strip()

    keys: list[str] = []
    if grp and row and name:
        keys.append(f"{grp} > {row} :: {name}")
    if grp and row:
        keys.append(f"{grp} > {row}")
    if grp and row and base_name != name:
        keys.append(f"{grp} > {row} :: {base_name}")
    if row and name:
        keys.append(f"{row} :: {name}")
    if row:
        keys.append(row)
    if tab and grp and name:
        keys.append(f"{tab} > {grp} :: {name}")
    if grp and name:
        keys.append(f"{grp} :: {name}")
    if grp and base_name != name:
        keys.append(f"{grp} :: {base_name}")

    # Recall Custom hold 1..3 normalized path (group or row)
    m_rch_row = _RE_RCH_ROW.match(row)
    if m_rch_row:
        sub = m_rch_row.group(2)
        if sub:
            keys.append(f"Recall Custom hold # > {sub}")
        if name.endswith(": registered"):
            keys.append("Recall Custom hold # :: :registered")
    m_rch_grp = _RE_RCH_GRP.match(grp)
    if m_rch_grp:
        if name.endswith(": registered"):
            keys.append("Recall Custom hold # :: :registered")
        keys.append(f"Recall Custom hold # :: {name}")

    # Picture Profile PP1..PP11 normalized path
    m_pp = _RE_PP.match(row)
    if m_pp:
        keys.append(f"Picture Profile > PP# > {m_pp.group(1)}")
    m_pp_n = _RE_PP_NAME.match(name)
    if m_pp_n:
        keys.append(f"Picture Profile > PP# > {m_pp_n.group(1)}")

    # Silent Mode Settings > Target Function Settings
    if row.startswith("Silent Mode Settings > Target Function Settings > ") or grp.endswith("Target Function Settings"):
        leaf = row.split(" > ")[-1] if " > " in row else name
        keys.append(f"Target Function Settings > {leaf}")

    if name:
        keys.append(name)
    if base_name != name:
        keys.append(base_name)
    return keys


def _synthesize_entry(s: dict, concepts: dict) -> dict | None:
    grp = (s.get("group") or "").strip()
    name = (s.get("name") or "").strip()
    row = _clean_row_str(s.get("row"))

    # Recall Custom hold registered flag & overridden value
    if name.endswith(": registered") and (
        "Recall Custom hold" in grp or "Recall Custom hold" in row
    ):
        param = name.removesuffix(": registered").strip()
        return {
            "help": f"Controls whether {param} is recalled when holding the custom button assigned to this Recall Custom hold slot.",
            "affects": "Presets & Memories",
            "guide": (
                f"When ticked, holding the assigned Recall Custom hold button temporarily overrides {param} "
                "with the value saved in this slot, then reverts when released. Leave unticked to keep "
                "your live setting unchanged during the hold."
            ),
        }

    m_rch_grp = _RE_RCH_GRP.match(grp)
    m_rch_row = _RE_RCH_ROW.match(row)
    if (m_rch_grp or m_rch_row) and not name.endswith(": registered"):
        slot_num = m_rch_grp.group(1) if m_rch_grp else m_rch_row.group(1)
        param = (m_rch_row.group(2) if m_rch_row and m_rch_row.group(2) else name).strip()
        if param and param.lower() != f"recall custom hold {slot_num}".lower():
            return {
                "help": f"Sets the {param} value applied temporarily while holding the Recall Custom hold {slot_num} button.",
                "affects": "Presets & Memories",
                "guide": (
                    f"Only takes effect while the {param} checkbox is ticked in Recall Custom hold {slot_num} "
                    "and the assigned custom button is held down. Ideal for instant action overrides "
                    "(such as jumping shutter speed or AF area for passing wildlife)."
                ),
            }

    # Silent Mode Target Function Settings checkboxes
    if "Target Function Settings" in grp or row.startswith("Silent Mode Settings > Target Function Settings > "):
        leaf = row.split(" > ")[-1] if " > " in row else name
        return {
            "help": f"Controls whether Silent Mode switches {leaf} off (or silences it) when Silent Mode is enabled.",
            "guide": (
                f"Turn this on when you want activating Silent Mode to automatically suppress {leaf} for discreet venues, weddings, or wildlife blinds. "
                "Leave it off if you still need that function active (for example, keeping shutter-closed dust protection or AF illuminator behavior independent)."
            ),
            "affects": "Controls & Dials",
        }

    # Record Setting (<codec / fps>)
    m_rs = _RE_REC_SET.match(name)
    if m_rs:
        spec = m_rs.group(1)
        base = _lookup_concept(concepts, "Record Setting")
        out = {
            "help": f"Sets bitrate, color sampling, and bit depth for {spec} recording.",
            "affects": "Movie & S&Q",
            "guide": (
                base[1]["guide"] if base and base[1].get("guide") else
                "Choose 10-bit 4:2:2 whenever color grading S-Log3, pulling green-screen keys, or pushing skies hard — it resists banding far better than 8-bit 4:2:0. "
                "Higher bitrates demand faster V60/V90 SD or CFexpress Type A cards, while lower 4:2:0 bitrates save space for long ungraded captures."
            ),
        }
        return out

    # Rec Frame Rate (<codec>)
    m_rf = _RE_REC_FPS.match(name)
    if m_rf:
        spec = m_rf.group(1)
        base = _lookup_concept(concepts, "Rec Frame Rate")
        out = {
            "help": f"Sets the recording frame rate (fps) used for {spec}.",
            "affects": "Movie & S&Q",
            "guide": (
                base[1]["guide"] if base and base[1].get("guide") else
                "Use 24p (or 25p in PAL regions) with a ~1/50 s shutter for classic cinematic motion cadence, or 30p for crisp web delivery. "
                "Shoot 60p or 120p for smooth 2x-5x slow motion on a 24p/30p timeline — higher rates add heat and need brighter light."
            ),
        }
        return out

    # PPLUT1..4: Basic Look
    if _RE_PPLUT_BASIC.match(name):
        return {
            "help": "Selects the base color profile used when applying this User LUT slot in Picture Profile.",
            "guide": (
                "Match this base look to the color space your .cube LUT expects (typically S-Log3 / S-Gamut3.Cine for Sony camera LUTs). "
                "Choosing a mismatched base look will double-apply contrast or skew skin tones both on the monitor and in baked-in recordings."
            ),
            "affects": "Movie & S&Q",
        }

    # Picture Profile PP1..PP11 parameters
    m_pp = _RE_PP.match(row) or _RE_PP_NAME.match(name)
    if m_pp:
        leaf = m_pp.group(1)
        base = _lookup_concept(concepts, f"Picture Profile > PP# > {leaf}", leaf)
        pp_guide = (base[1].get("guide") if base else None)
        if not pp_guide:
            for key_prefix, txt in _PP_GUIDES.items():
                if leaf == key_prefix or leaf.startswith(f"{key_prefix} ") or leaf.startswith(f"{key_prefix}:") or leaf.startswith(f"{key_prefix}("):
                    pp_guide = txt
                    break
        if not pp_guide:
            pp_guide = (
                f"Fine-tuning {leaf} alters the baked-in video look and applies only while this Picture Profile bank is selected. "
                "Avoid changing individual sub-curves in S-Log3 unless matching a second camera angle, and keep a clean unmodified bank as your grading baseline."
            )
        return {
            "help": base[1]["help"] if base else f"Adjusts the {leaf} parameter of this Picture Profile bank.",
            "guide": pp_guide,
            "affects": (base[1].get("affects", "Movie & S&Q") if base else "Movie & S&Q"),
        }

    # Fn Menu slots
    m_fn = _RE_FN_MENU.match(name)
    if m_fn:
        ctx = (m_fn.group(1) or m_fn.group(2) or "shooting").strip()
        affects = "Movie & S&Q" if "Movie" in ctx else ("Playback" if "Playback" in ctx else "Controls & Dials")
        return {
            "help": f"Assigns the camera function placed in this {ctx} Fn quick-menu tile.",
            "guide": (
                "Reserve the 12 Fn tiles for adjustments you change mid-shoot without diving into the full menu (such as Focus Area, Metering Mode, White Balance, or SteadyShot). "
                "Keep rarely touched setup items out of Fn so your muscle memory stays fast under pressure."
            ),
            "affects": affects,
        }

    # Custom Key assignments
    m_ck = _RE_CUSTOM_KEY.match(name)
    if m_ck:
        ctx, btn = m_ck.group(1), m_ck.group(2)
        return {
            "help": f"Assigns the function triggered by {btn} in {ctx} mode.",
            "guide": (
                f"Put time-critical toggles you hit without leaving the viewfinder on easy-to-reach buttons like {btn} — for example AF-On, Subject Recog. switches, or Recall Custom hold. "
                "Keeping Still and Movie buttons tailored to each mode avoids fumbling when switching quickly between photos and video."
            ),
            "affects": "Playback" if "Playback" in ctx else ("Movie & S&Q" if "Movie" in ctx else "Controls & Dials"),
        }

    # Dial/Wheel and My Dial assignments
    m_dk = _RE_DIAL_KEY.match(name)
    if m_dk:
        dial_ctx = f"My Dial {m_dk.group(1)}" if m_dk.group(1) else (m_dk.group(2) or "shooting")
        ctrl = m_dk.group(3)
        return {
            "help": f"Assigns the parameter controlled by {ctrl} in {dial_ctx}.",
            "guide": (
                f"Place the exposure variable you adjust most often in {dial_ctx} on {ctrl} so your thumb and index finger never leave the grip. "
                "My Dial sets work best as temporary overrides (for example exposing directly with ISO + shutter speed during burst action) toggled by a custom key."
            ),
            "affects": "Controls & Dials",
        }

    # Drive Mode Bracket & Limit sub-settings
    m_db = _RE_DRIVE_BRK.match(name)
    if m_db:
        kind = m_db.group(1)
        return {
            "help": f"Sets the {kind} bracket step or sequence option when using bracketed Drive Mode.",
            "guide": (
                f"Wider {kind} brackets capture bigger dynamic-range swings (such as harsh backlit architecture), while narrower 3-frame steps blend cleanly and finish faster handheld. "
                "Pair with a sturdy tripod or Electronic Shutter to keep frame alignment tight across the sequence."
            ),
            "affects": "Exposure",
        }
    m_bt = _RE_BRK_TYPE.match(name)
    if m_bt:
        sub = m_bt.group(1)
        return {
            "help": f"Selects the {sub} value used when Bracket Type is active." if sub else "Selects which exposure, focus, white-balance, or DRO bracket pattern Drive Mode executes.",
            "guide": (
                "Cont. Bracket fires the full exposure sequence with one held press (best for handheld HDR bursts), while Single Bracket waits for each shutter press (helpful with manual flash recharge). "
                "Use WB or DRO brackets only when delivering straight-out-of-camera JPEGs — RAW shooters can adjust both flexibly in post."
            ),
            "affects": "Exposure",
        }
    m_rch_b = _RE_RCH_BRK.match(name)
    if m_rch_b:
        param = m_rch_b.group(1)
        return {
            "help": f"Stores the {param} applied temporarily while holding a Recall Custom hold button.",
            "guide": (
                f"Only takes effect while {param} is enabled in this Recall Custom hold slot and its assigned button is held down, reverting automatically on release. "
                "Useful for keeping a quick bracket or drive override one button press away without leaving your primary shooting setup."
            ),
            "affects": "Presets & Memories",
        }
    m_dl = _RE_DRIVE_LIMIT.match(name)
    if m_dl:
        return {
            "help": f"Controls whether {m_dl.group(1)} is offered when cycling through Drive Mode choices.",
            "guide": (
                f"Uncheck {m_dl.group(1)} if you never use it so spinning the Drive dial or menu skips straight between the bursts, single shot, and timer modes you actually need. "
                "You can re-enable any hidden drive mode at any time without affecting saved memories."
            ),
            "affects": "Exposure",
        }

    # Separate Still/Movie & Flash Shooting independence toggles
    m_sm = _RE_SEP_MOVIE.match(name)
    if m_sm:
        return {
            "help": f"Controls whether {m_sm.group(1)} is stored separately between Still and Movie shooting modes.",
            "guide": (
                f"Keep {m_sm.group(1)} separated if you shoot hybrid stills and video (for example locking a 1/50 s shutter, custom WB, or softer Creative Look for video while keeping fast action settings for stills). "
                "Link them instead when you want matching looks or quick exposure continuity across both modes."
            ),
            "affects": "Movie & S&Q",
        }
    m_sf = _RE_SEP_FLASH.match(name)
    if m_sf:
        return {
            "help": f"Controls whether {m_sf.group(1)} is kept separate when shooting with flash.",
            "guide": (
                f"Separating {m_sf.group(1)} lets ambient and flash setups coexist cleanly without manually resetting exposure or white balance whenever you attach a strobe. "
                "Leave linked if you want one consistent parameter shared whether flash is active or off."
            ),
            "affects": "Flash",
        }
    m_rf_set = _RE_REG_FLASH.match(name)
    if m_rf_set:
        param = m_rf_set.group(1)
        return {
            "help": f"Stores the {param} value recalled when activating Registered Flash Shooting.",
            "guide": (
                f"When you trigger the Registered Flash Shooting custom key, the camera temporarily applies this {param} alongside your strobe setup, then reverts when released. "
                "Useful at events to flip instantaneously between ambient candid exposures and balanced fill-flash shots."
            ),
            "affects": "Flash",
        }

    # Playback filter flags & Rating Set
    m_pf = _RE_PB_FILTER.match(name)
    if m_pf:
        crit = re.sub(r"\s*\(box\)$", "", m_pf.group(1)).removeprefix("Condition:").strip()
        return {
            "help": f"Controls the {crit} filter criteria used when filtering images in Playback.",
            "guide": (
                f"Enable {crit} filtering to cut quickly through thousands of burst frames on the rear monitor during client reviews or sports culling. "
                "Remember to turn Playback Filter back off afterward so you do not think unshown photos are missing from the card."
            ),
            "affects": "Playback",
        }
    m_rsel = _RE_RATING_SEL.match(name)
    if m_rsel:
        return {
            "help": f"Controls whether rating {m_rsel.group(1)} is included in Playback rating filtering.",
            "guide": (
                f"Include {m_rsel.group(1)} when filtering down to selects (for instance showing only 4- and 5-star keepers for an editor or client). "
                "Combine with Rating Set(Custom Key) so you can tag keepers swiftly in the field."
            ),
            "affects": "Playback",
        }
    m_rc = _RE_RATING_CUST.match(name)
    if m_rc:
        stars = m_rc.group(1)
        return {
            "help": f"Controls whether {stars} is included when stepping ratings with a Rating custom key.",
            "guide": (
                f"Trim out star levels you never assign (many pros keep only 1★ for selects and 5★ for finals, skipping {stars} if unused). "
                "Fewer enabled levels mean faster single-thumb tagging during tight turnarounds, and ratings travel into Lightroom/Capture One."
            ),
            "affects": "Playback",
        }
    m_ff = _RE_FILE_FMT_SLOT.match(name)
    if m_ff:
        kind = m_ff.group(1)
        base_key = "Movie File Format" if kind == "Movie" else "File Format (Stills)"
        base = _lookup_concept(concepts, base_key)
        if base:
            return {
                "help": base[1]["help"],
                **({"guide": base[1]["guide"]} if base[1].get("guide") else {}),
                "affects": base[1].get("affects", "Movie & S&Q" if kind == "Movie" else "RAW & JPEG/HEIF"),
            }
    m_dm = _RE_DISP_MODE.match(name)
    if m_dm:
        screen, opt = m_dm.group(1), m_dm.group(2)
        return {
            "help": (
                f"Configures the {opt} overlay on the {screen} while shooting."
                if opt
                else f"Selects the active information overlay mode shown on the {screen} while shooting."
            ),
            "guide": (
                f"Keep a clean view on the {screen} for uncluttered framing, plus one info-rich overlay with level and histogram so you can switch with a single DISP press. "
                "Histogram or level overlays catch tilted horizons and clipped highlights before you fire."
            ),
            "affects": "Viewfinder only" if screen == "Finder" else "Monitor only",
        }
    m_rpp = _RE_RECOG_PART_PAREN.match(name)
    if m_rpp:
        return {
            "help": f"Selects which body parts (Eye, Head, Body) AI subject recognition tracks for {m_rpp.group(1)}.",
            "guide": (
                f"Prioritize Eye for sharp close-up portraits and wildlife; add Head/Body when {m_rpp.group(1)} subjects frequently turn away or wear helmets/masks so AF holds cleanly. "
                "Restricting to Eye only can briefly lose lock when a subject faces sideways."
            ),
            "affects": "Autofocus",
        }

    # Stored lens focus/zoom preset data
    if _RE_PRESET_LENS.match(name) or name.startswith("Preset Focus/Zoom:"):
        return {
            "help": "Stores the saved lens focus or zoom position metadata for Preset Focus/Zoom recall.",
            "guide": (
                "Preset Focus/Zoom lets you jump a power-zoom or compatible lens back to an exact pre-focused distance (such as a bird perch, stage mark, or goal line) with one button press. "
                "Because lens calibration is tied to the saved lens identity, re-save presets whenever switching lenses or recalibrating your focus mark."
            ),
            "affects": "Autofocus",
        }

    # Focus Area Limit checkboxes
    m_fl = _RE_FOCUS_LIMIT.match(name)
    if m_fl:
        area = m_fl.group(1)
        return {
            "help": f"Controls whether {area} appears when cycling through Focus Area choices.",
            "guide": (
                f"Turn off {area} if you never select it so flipping between your go-to AF zones (for example Spot M, Zone, Tracking, and Wide) takes fewer dial clicks. "
                "Hidden areas stay available in Recall Custom hold slots and can be re-enabled anytime."
            ),
            "affects": "Autofocus",
        }

    # DISP (Screen Disp) Set checkboxes & Valid DISP Mode Shoot flags
    m_ds = _RE_DISP_SET.match(name)
    if m_ds:
        return {
            "help": f"Controls whether the {m_ds.group(2)} display style appears when cycling DISP in {m_ds.group(1)}.",
            "guide": (
                f"Enable only the 2-3 layouts you genuinely use in {m_ds.group(1)} so pressing DISP toggles fast between clean framing, level, and histogram. "
                "Keeping fewer active screens cuts down eye fatigue and prevents getting lost in redundant overlays."
            ),
            "affects": "Viewfinder only" if "Finder" in m_ds.group(1) else ("Monitor only" if "Monitor" in m_ds.group(1) else "Viewfinder & Monitor"),
        }
    m_vd = _RE_VALID_DISP.match(name)
    if m_vd:
        screen, mode_lbl = m_vd.group(1), m_vd.group(2)
        return {
            "help": f"Controls whether the {mode_lbl} display overlay appears when cycling DISP on the {screen}.",
            "guide": (
                f"Limit the {screen} rotation to the exact layouts you shoot with — many photographers keep just one clean composition view plus Histogram or Level. "
                "Configuring Finder and Monitor separately lets you keep the EVF minimalist while displaying full status readouts on the rear LCD."
            ),
            "affects": "Viewfinder only" if screen == "Finder" else "Monitor only",
        }

    # Zebra Level Custom 1/2 parameters
    m_zc = _RE_ZEBRA_CUST.match(name)
    if m_zc:
        slot, field = m_zc.group(1), m_zc.group(2)
        return {
            "help": f"Sets the {field.lower()} for the Zebra Custom {slot} highlight threshold.",
            "guide": (
                f"Use Custom {slot} to tailor exposure warnings to your gamma curve: for skin tones in S-Log3 try around 52-55% +/- 5, or set 94-100+ with Lower Limit to guard clipping highlights. "
                "Zebras are strictly a preview aid and never appear in saved photos or video."
            ),
            "affects": "Viewfinder & Monitor",
        }

    # Subject-specific tracking/recognition parameters
    m_tss = _RE_TRK_SUBJ_SHIFT.match(name)
    if m_tss:
        subj = m_tss.group(1)
        return {
            "help": f"Controls how broadly AF tracking jumps to nearby {subj} targets.",
            "guide": (
                f"Narrow values lock onto the specific {subj} you framed amid crowds or flocks; wider values recover faster when your target dashes off-frame or another enters closer. "
                "Use narrow for team sports/portraits and wider for solitary fast-moving wildlife against clean backgrounds."
            ),
            "affects": "Autofocus",
        }
    m_ts = _RE_TRK_SHIFT.match(name)
    if m_ts:
        return {
            "help": f"Controls how broadly AF tracking shifts to nearby {m_ts.group(1)} targets.",
            "guide": (
                f"Choose narrower range (1-2) to stick with one chosen {m_ts.group(1)} inside a busy group, or wider (4-5) when shooting isolated erratic action where catching the next subject matters most. "
                "Works alongside Persistence Level to fine-tune sticky tracking behavior."
            ),
            "affects": "Autofocus",
        }
    m_tp = _RE_TRK_PERS.match(name)
    if m_tp:
        return {
            "help": f"Controls how persistently AF holds onto a recognized {m_tp.group(1)} when briefly blocked.",
            "guide": (
                f"Set higher persistence (4-5) when branches, players, or referees cross in front of your {m_tp.group(1)} so focus does not snap to foreground clutter. "
                "Lower persistence (1-2) helps when you intentionally pan between different subjects rapidly."
            ),
            "affects": "Autofocus",
        }
    m_rsens = _RE_RECOG_SENS.match(name)
    if m_rsens:
        return {
            "help": f"Sets AI detection sensitivity for {m_rsens.group(1)} subjects.",
            "guide": (
                f"Raise sensitivity if the camera misses small, distant, or backlit {m_rsens.group(1)} subjects; lower it if the frame grabs false positives like statues, posters, or reflections. "
                "Combine with Tracking Persistence to keep locked focus steady once acquired."
            ),
            "affects": "Autofocus",
        }

    # Recognition Part & Auto Target checkboxes
    m_rp = _RE_RECOG_PART.match(name)
    if m_rp:
        return {
            "help": f"Controls whether {m_rp.group(2)} is enabled for {m_rp.group(1)} subject recognition.",
            "guide": (
                f"Leaving Eye/Head/Body enabled lets AF fall back smoothly when your {m_rp.group(1)} subject turns away from the lens. "
                "Turn off parts you do not want targeted (for instance keeping only Eye on tight portraits) to stop focus shifting onto shoulders or helmets."
            ),
            "affects": "Autofocus",
        }
    m_at = _RE_AUTO_TARGET.match(name)
    if m_at:
        return {
            "help": f"Controls whether {m_at.group(1)} is included when Recognition Target is set to Auto.",
            "guide": (
                f"Leave {m_at.group(1)} checked if you encounter it spontaneously on mixed shoots; uncheck it to keep Auto Recognition from distracting onto unwanted subjects in the background. "
                "Trimming Auto down to the 2-3 subjects you shoot regularly speeds lock-on and cuts accidental switches."
            ),
            "affects": "Autofocus",
        }

    # AF point position X/Y & Registered AF area
    m_afp = _RE_AF_POS.match(name)
    if m_afp:
        return {
            "help": f"Stores the {m_afp.group(1)} coordinate of the active AF frame for {m_afp.group(2)} orientation.",
            "guide": (
                "When Switch V/H AF Area is enabled, the camera remembers separate focus coordinates for horizontal and vertical framing so you never drag the AF point back across the frame after rotating. "
                "Keep these stored positions matched to your rule-of-thirds eye placement for faster event shooting."
            ),
            "affects": "Autofocus",
        }
    m_raf = _RE_REG_AF.match(name)
    if m_raf:
        return {
            "help": f"Stores the registered AF area {m_raf.group(1).strip()} for {m_raf.group(2)} orientation.",
            "guide": (
                "Bind Reg. AF Area to a custom button to snap instantly back to a favorite zone (such as upper-center portrait eye placement or a bird perch) from anywhere in the frame. "
                "Vertical and horizontal presets store independently so rotating the body keeps the focus box right where you expect."
            ),
            "affects": "Autofocus",
        }

    # Custom AF box geometry
    m_cb = _RE_CUSTOM_BOX.match(name)
    if m_cb:
        return {
            "help": f"Stores the {m_cb.group(2).lower()} for Custom AF frame {m_cb.group(1)}.",
            "guide": (
                f"Custom AF frame {m_cb.group(1)} lets you shape a tall narrow strip or wide flat band (great for hurdles, cyclists, or horizon wildlife) that standard Square zones cannot match. "
                "Sizing the box tightly around the subject's travel path prevents AF from grabbing background trees or crowds."
            ),
            "affects": "Autofocus",
        }

    # Contrast Detect AF internal copies
    if _RE_AF_CD.match(name):
        return {
            "help": "Selects the autofocus area stored for this orientation or shooting mode.",
            "guide": (
                "Wide works best with AI Subject Recognition on unpredictable action, whereas Spot M or Zone gives precise manual placement for static portraits, macro, or foliage. "
                "Separate orientation settings keep your chosen AF box consistent when rotating between landscape and portrait framing."
            ),
            "affects": "Autofocus",
        }

    # My Menu item slots
    if _RE_MM_ITEM.match(name) or grp.startswith("My Menu"):
        return {
            "help": "Stores a shortcut entry placed in the My Menu tab for quick access.",
            "guide": (
                "Group your 6-12 most-used maintenance and mode toggles on My Menu page 1 (like Format, Airplane Mode, SteadyShot, Silent Mode, or Save/Load Settings) so they sit one button press away. "
                "Avoid cluttering My Menu with items already accessible via Fn or custom buttons."
            ),
            "affects": "Controls & Dials",
        }

    # Remaining specific unmatched rows across the 16 definitions
    if _RE_REC_MEDIA_NUM.match(name):
        has_sort = any(isinstance(p, list) and len(p) == 2 and p[1] == "Sort Recording" for p in (s.get("values") or []))
        if has_sort:
            return {
                "help": "Controls how dual card slots are used: Slot 1/2 only, Simultaneous Backup, or Sort (RAW vs JPEG/HEIF).",
                "guide": (
                    "Simult. Recording protects paid and once-in-a-lifetime shoots against instant card failure. "
                    "Sort Recording separates RAW and JPEG/HEIF cleanly for fast post sorting, though neither copy is backed up if one card fails. "
                    "Pairing identical high-speed cards avoids slowing bursts down to the slower slot."
                ),
                "affects": "Cards & Files",
                "option_help_map": {
                    "Slot 1": "Records all files to memory card Slot 1 only (enable Auto Switch Media to overflow onto Slot 2 when full).",
                    "Slot 2": "Records all files to memory card Slot 2 only (enable Auto Switch Media to overflow onto Slot 1 when full).",
                    "Simult. Recording": "Writes every shot to both card slots at once for instant backup against card failure.",
                    "Sort Recording": "Separates file types across the two cards (for example RAW to Slot 1 and JPEG/HEIF to Slot 2), unlocking separate Slot 1 and Slot 2 columns in Image Quality Settings.",
                },
            }
        return {
            "help": "Selects which memory card slot stores movies (Slot 1, Slot 2, or simultaneous backup to both).",
            "guide": (
                "Use Simultaneous recording on paid shoots for instant backup, keeping matching speed-rated cards in both slots (the slower card caps max bitrate). "
                "Splitting stills to Slot 1 and movies to Slot 2 keeps photo bursts from filling video capacity and speeds post-shoot ingest."
            ),
            "affects": "Movie & S&Q",
            "option_help_map": {
                "Slot 1": "Records movies to memory card Slot 1 only.",
                "Slot 2": "Records movies to memory card Slot 2 only.",
                "Simult. Recording": "Writes every movie to both card slots at once for instant backup.",
            },
        }
    if name == "Time Shift Trigger Setting":
        return {
            "help": "Chooses whether half-pressing the shutter, pressing an AF-On button, or either starts Pre-Capture buffering.",
            "guide": (
                "Set Both Valid if you use back-button AF so buffering starts automatically while you track a bird or athlete before the decisive moment. "
                "Restrict to Shutter Half Press if resting your thumb on AF-On warms the body or drains the battery too quickly during long waits."
            ),
            "affects": "Autofocus",
        }
    if name == "High Resolution Shutter Speed Setting":
        return {
            "help": "Sets the fractional shutter speed used by Var. Shutter to eliminate banding from LED walls and flickering lights.",
            "guide": (
                "Enable Var. Shutter when shooting concerts, gyms, or LED displays that produce rolling dark bars at standard shutter stops, then dial in micro-steps until live view shows clean frames. "
                "Remember to switch Var. Shutter off afterward so you return to normal full/third-stop shutter control."
            ),
            "affects": "Exposure",
        }
    if name == "Flash Effect dur Sht.":
        return {
            "help": "Controls whether the live-view monitor shows flash-adjusted preview brightness or ambient exposure during studio shooting.",
            "guide": (
                "With studio strobes and fast shutter/small aperture, turn Setting Effect off so the viewfinder stays bright enough to compose and focus rather than going dark. "
                "Keep preview active when shooting ambient light or TTL fill flash where WYSIWYG brightness helps judge exposure directly."
            ),
            "affects": "Viewfinder & Monitor",
        }
    if name == "Aspect Marker Level (Playback)":
        return {
            "help": "Sets the opacity or shade of aspect-ratio crop guides overlaid during Playback review.",
            "guide": (
                "Use a semi-transparent level when reviewing framing for vertical 9:16 social crops or 2.39:1 cinema frames so you can verify headroom without hiding off-frame distractions. "
                "Match it to your shooting-screen Aspect Marker so composition checks stay consistent from capture to review."
            ),
            "affects": "Playback",
        }
    if name == "MENU Long Press to Switch":
        return {
            "help": "Controls whether holding the MENU button toggles the Screen Reader accessibility readout on or off.",
            "guide": (
                "Turn this on only if you rely on Screen Reader so you can silence or restore speech instantly without navigating menus. "
                "Keep it off if you occasionally hold MENU inadvertently, preventing accidental audio feedback in quiet venues."
            ),
            "affects": "Controls & Dials",
        }
    if name == "Voice Memo" and grp == "Playback Target":
        return {
            "help": "Filters Playback to show only photos that have an attached voice memo.",
            "guide": (
                "Turn on during fast editorial or sports turnarounds to jump straight to frames you tagged with player names, captions, or client notes. "
                "Disable the filter once finished so unannotated images appear in Playback again."
            ),
            "affects": "Playback",
        }
    if name == "Bulb Exposure Time":
        return {
            "help": "Sets the timed shutter duration used automatically by the built-in BULB timer.",
            "guide": (
                "Set exact multi-minute durations for night landscapes, light trails, or ND-filter waterfalls without needing an external intervalometer cable. "
                "Pair with a tripod, SteadyShot Off, and a short 2 s self-timer or remote trigger to keep the first moment sharp."
            ),
            "affects": "Exposure",
        }
    if name == "Curtain when Pwr OFF":
        return {
            "help": "Controls whether the mechanical shutter closes over the sensor when powering off to block dust during lens swaps.",
            "guide": (
                "Turn On if you swap lenses often in dusty outdoor environments, as the closed curtain shields the sensor surface. "
                "Be cautious not to brush the delicate shutter blades while mounting lenses, and leave Off if you prefer zero risk of mechanical curtain wear."
            ),
            "affects": "Controls & Dials",
        }
    if name == "REC Lamp":
        return {
            "help": "Turns the camera's front and/or rear tally lights on or off while video recording is active.",
            "guide": (
                "Leave tally lamps On for interviews, solo vlogging, or multi-cam crews so talent and operators immediately confirm recording is rolling. "
                "Switch them Off in reflective glass, concerts, wildlife hides, or dark theaters where red LEDs distract or bounce off windows."
            ),
            "affects": "Movie & S&Q",
        }
    if name in ("Recording/Streaming", "HDMI") and row.startswith("Framing Settings"):
        return {
            "help": f"Controls whether Auto Framing cropped output is sent to {name}.",
            "guide": (
                f"Turn on for {name} if you want the camera to automatically follow and re-frame a presenter for solo broadcasts or livestreams. "
                "Leave off when sending a wide locked master shot to an external recorder or switcher so you keep full resolution for manual reframing in post."
            ),
            "affects": "Movie & S&Q",
        }
    if name == "Brightness Setup":
        is_evf = "Viewfinder" in row or "Finder" in grp
        return {
            "help": f"Adjusts the {'EVF' if is_evf else 'LCD monitor'} backlight brightness for clear previewing.",
            "guide": (
                "Excessive screen brightness makes shadows look brighter than they are and tricks you into underexposing — calibrate by eye in shade and rely on Histogram or Zebras for exposure. "
                "Bump higher (or Sunny Weather mode) outdoors in midday sun, then dial back indoors to save battery and prevent eye strain."
            ),
            "affects": "Viewfinder only" if is_evf else "Monitor only",
        }
    m_zs = _RE_ZOOM_SPEED.match(name)
    if m_zs:
        state_lbl = "standby" if m_zs.group(1) == "Stby" else "active movie recording"
        return {
            "help": f"Sets the power-zoom lever travel speed during {state_lbl}.",
            "guide": (
                "Use faster speeds during standby to reframe briskly between takes, and slower speeds (1-3) while actively filming for smooth, cinematic push-ins free of jerky starts. "
                "Applies only to compatible power-zoom (PZ) lenses."
            ),
            "affects": "Movie & S&Q",
        }
    if name == "Product SC Set":
        return {
            "help": "Switches Product Showcase AF on or off so focus jumps quickly from your face to any object held near the lens.",
            "guide": (
                "Ideal for tabletop reviews, tutorials, and vlogs where you present gear close to camera without holding up your hand behind items. "
                "Turn it off for normal portraits or interviews so gestures in front of the lens do not pull focus off the speaker's eyes."
            ),
            "affects": "Autofocus",
        }

    return None


def _resolve_option_help(s: dict, entry: dict | None, global_opts: dict) -> list[list]:
    vals = s.get("values") or []
    if not vals:
        return []
    per_concept = (entry or {}).get("option_help_map") or {}
    out: list[list] = []
    for pair in vals:
        if not (isinstance(pair, list) and len(pair) == 2):
            continue
        code, label = pair[0], str(pair[1])
        txt = per_concept.get(label)
        if not txt and label in global_opts:
            # Only apply generic shared option labels where they are unambiguous.
            txt = global_opts[label]
        if txt:
            out.append([code, txt])
    return out


def _affects_compatible(primary: str | None, fallback: str | None) -> bool:
    return not primary or not fallback or primary == fallback


def _merge_missing(target: dict, fallback: dict | None) -> None:
    if not fallback:
        return
    if not target.get("affects") and fallback.get("affects"):
        target["affects"] = fallback["affects"]
    if _affects_compatible(target.get("affects"), fallback.get("affects")):
        if not target.get("guide") and fallback.get("guide"):
            target["guide"] = fallback["guide"]
        if not target.get("option_help_map") and fallback.get("option_help_map"):
            target["option_help_map"] = fallback["option_help_map"]


def resolve_setting(s: dict, model: str, fw: str, catalog: dict) -> dict:
    concepts = catalog.get("concepts") or {}
    global_opts = catalog.get("options") or {}

    resolved: dict | None = None
    for cand in _normalized_candidates(s):
        hit = concepts.get(cand)
        if not hit:
            continue
        applied = _apply_override(hit, model, fw)
        if resolved is None:
            resolved = dict(applied)
        else:
            _merge_missing(resolved, applied)
            if resolved.get("guide") and resolved.get("affects") and resolved.get("option_help_map"):
                break

    synth = _synthesize_entry(s, concepts)
    if resolved is None:
        resolved = synth
    else:
        _merge_missing(resolved, synth)

    if resolved is None:
        return {}

    out: dict = {}
    for f in ("help", "guide", "affects"):
        val = resolved.get(f)
        if isinstance(val, str) and val.strip():
            out[f] = val.strip()

    if out.get("guide") and out.get("help") and out["guide"] == out["help"]:
        out.pop("guide")

    opt_help = _resolve_option_help(s, resolved, global_opts)
    if opt_help:
        out["option_help"] = opt_help
    return out


def build_table_for_definition(doc: dict, catalog: dict) -> dict:
    model = doc["model"]
    fw = doc["layouts"][0]["firmware"]
    table: dict = {}
    for s in doc["settings"]:
        entry = resolve_setting(s, model, fw, catalog)
        if entry:
            table[s["key"]] = entry
    return dict(sorted(table.items()))


def _norm_label(s: str) -> str:
    return re.sub(r"[^a-z0-9]", "", (s or "").lower())


def _pick_no_record_key(tab: str, group: str, label: str) -> str | None:
    n_lbl = _norm_label(label)
    n_grp = _norm_label(group)
    n_tab = _norm_label(tab)
    if n_lbl == "version":
        return "version"
    if "ntscpalselector" in n_lbl:
        return "ntscpalselector"
    if "ftp" in n_grp or "ftp" in n_lbl or "serversetting" in n_lbl:
        return "ftp"
    if any(w in n_lbl for w in ("copyright", "iptc", "photographer")):
        return "metadata"
    if n_tab == "shooting" and "zoom" in n_lbl:
        return "livezoom"
    if "focusmagnifier" in n_lbl or "focusmagnif" in n_lbl:
        return "focusmagnifier"
    if n_lbl in ("varshutterset", "variableshutterset"):
        return "varshutterset"
    if "format" in n_lbl:
        return "format"
    if "initialize" in n_lbl or ("reset" in n_lbl and "filenumber" not in n_lbl and "seriescounter" not in n_lbl):
        return "reset"
    if any(w in n_grp for w in ("wifi", "wiredlan", "networkstreaming")) or any(w in n_lbl for w in ("ipaddress", "ssid")):
        return "network"
    if any(w in n_lbl for w in ("serialnumber", "deviceaddress", "certif")):
        return "hwinfo"
    if any(w in n_lbl for w in ("sensorclean", "pixelmapping")):
        return "sensormaint"
    if "areadate" in n_grp or any(w in n_lbl for w in ("datetime", "language")):
        return "bodyclock"
    if n_lbl == "forcedfilenumberreset":
        return "forcedfilenumberreset"
    if n_lbl == "seriescounterreset":
        return "seriescounterreset"
    if n_lbl in ("createnewfolder", "selectrecfolder"):
        return "folderaction"
    if "userlut" in n_lbl:
        return "userlut"
    return None


def _guide_entry_clean(raw: dict) -> dict:
    return {k: raw[k].strip() for k in ("help", "guide", "affects") if isinstance(raw.get(k), str) and raw[k].strip()}


def build_menu_guides_for_definition(doc: dict, catalog: dict) -> dict:
    cat_sub = catalog.get("submenus") or {}
    cat_nr = catalog.get("no_record") or {}
    headings: set[str] = set()
    claimed: set[tuple[str, str, str]] = set()
    for s in doc.get("settings") or []:
        if s.get("group"):
            headings.add(s["group"])
        row = s.get("row") or []
        if row:
            for r in row[:-1]:
                headings.add(r)
            claimed.add((s.get("row_tab") or s.get("tab") or "", s.get("row_group") or s.get("group") or "", _norm_label(row[0])))
        for rp in (s.get("row_places") or {}).values():
            rr = rp.get("row") or []
            for r in rr[:-1]:
                headings.add(r)
            if rr:
                claimed.add((rp.get("row_tab") or s.get("row_tab") or s.get("tab") or "", rp.get("row_group") or s.get("row_group") or s.get("group") or "", _norm_label(rr[0])))
    for m in doc.get("menu") or []:
        path = m.get("path") or []
        for r in path[:-1]:
            headings.add(r)
        if m.get("label"):
            headings.add(m["label"])
    for pg in (doc.get("camera") or {}).get("main_tiles") or []:
        for tile in pg.get("tiles") or []:
            if tile.get("caption"):
                headings.add(tile["caption"])
    for panel in ((doc.get("camera") or {}).get("ui") or {}).get("panels") or []:
        for h in panel.get("heading") or []:
            headings.add(h)
        if panel.get("display_label"):
            headings.add(panel["display_label"])

    submenus = {
        h: _guide_entry_clean(cat_sub[h])
        for h in sorted(headings)
        if h in cat_sub and _guide_entry_clean(cat_sub[h]).get("help")
    }
    no_record: dict[str, dict] = {}
    for m in doc.get("menu") or []:
        tab, grp, lbl = m.get("tab") or "", m.get("group") or "", m.get("label") or ""
        nl = _norm_label(lbl)
        if not nl or (tab, grp, nl) in claimed:
            continue
        k = _pick_no_record_key(tab, grp, lbl)
        if k and k in cat_nr:
            no_record[nl] = _guide_entry_clean(cat_nr[k])
    out = {}
    if submenus:
        out["submenus"] = dict(sorted(submenus.items()))
    if no_record:
        out["no_record"] = dict(sorted(no_record.items()))
    return out


def render_help_file(doc: dict, table: dict, source: str, menu_guides: dict | None = None) -> str:
    path = help_files.own_path(doc)
    rel = Path("../" * (len(path.relative_to(ROOT).parts) - 1)) / "schemas" / "help-file.schema.json"
    out = {
        "$schema": rel.as_posix(),
        "model": doc["model"],
        "firmware": doc["layouts"][0]["firmware"],
        "source": source,
        "settings": dict(sorted(table.items())),
    }
    if menu_guides:
        for k in ("submenus", "no_record"):
            if menu_guides.get(k):
                out[k] = dict(sorted(menu_guides[k].items()))
    return json.dumps(out, indent=1, ensure_ascii=False) + "\n"


def _definition_docs() -> list[tuple[Path, dict]]:
    return [(p, definitions.load_public(p)) for p in sorted(DEFS_DIR.glob("*.json"))]


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--write", action="store_true", help="Write all per-camera help files under data/")
    ap.add_argument("--sync-definitions", action="store_true", help="Also merge generated help tables into editor/definitions/*.json")
    ap.add_argument("--check", action="store_true", help="Fail if any per-camera help file differs from catalog output")
    ap.add_argument("--stats", action="store_true", help="Print per-camera coverage stats")
    args = ap.parse_args(argv)

    if not args.write and not args.sync_definitions and not args.check and not args.stats:
        args.check = True

    catalog = load_catalog()
    source = catalog["source"]
    stale: list[str] = []

    for def_path, doc in _definition_docs():
        key = f"{doc['model']}_fw{doc['layouts'][0]['firmware']}"
        out_path = help_files.own_path(doc)
        table = build_table_for_definition(doc, catalog)
        menu_guides = build_menu_guides_for_definition(doc, catalog)
        rendered = render_help_file(doc, table, source, menu_guides)

        if args.write:
            out_path.parent.mkdir(parents=True, exist_ok=True)
            out_path.write_text(rendered, encoding="utf-8", newline="\n")
        elif args.check:
            cur = out_path.read_text(encoding="utf-8") if out_path.exists() else None
            if cur != rendered:
                stale.append(out_path.relative_to(ROOT).as_posix())

        if args.sync_definitions:
            help_files.taken(doc)
            help_files.take_menu_guides(doc)
            help_files.put(doc, table)
            help_files.put_menu_guides(doc, menu_guides)
            def_path.write_text(definitions.public_text(doc), encoding="utf-8", newline="\n")

        if args.stats:
            total = len(doc["settings"])
            non_exp = [s for s in doc["settings"] if not s.get("expert")]
            n_help = sum(1 for s in doc["settings"] if (table.get(s["key"]) or {}).get("help"))
            n_ne_help = sum(1 for s in non_exp if (table.get(s["key"]) or {}).get("help"))
            n_guide = sum(1 for s in doc["settings"] if (table.get(s["key"]) or {}).get("guide"))
            n_ne_guide = sum(1 for s in non_exp if (table.get(s["key"]) or {}).get("guide"))
            n_aff = sum(1 for s in doc["settings"] if (table.get(s["key"]) or {}).get("affects"))
            n_opt = sum(len((table.get(s["key"]) or {}).get("option_help") or []) for s in doc["settings"])
            pct = (100.0 * n_ne_help / len(non_exp)) if non_exp else 100.0
            gpct = (100.0 * n_ne_guide / len(non_exp)) if non_exp else 100.0
            print(
                f"{key:22s}: total={total:4d} help={n_help:4d} "
                f"non-exp={n_ne_help:4d}/{len(non_exp):4d} ({pct:5.1f}%) "
                f"ne_guide={n_ne_guide:4d}/{len(non_exp):4d} ({gpct:5.1f}%) "
                f"guide={n_guide:4d} affects={n_aff:4d} opt_help={n_opt:4d}"
            )

    if args.check and stale:
        print("Stale or missing generated help files (run kit/tools/build_help.py --write):", file=sys.stderr)
        for rel in stale:
            print(f"  {rel}", file=sys.stderr)
        return 1
    if args.check:
        print(f"All {len(_definition_docs())} help files match data/help_catalog.json.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

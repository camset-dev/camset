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
_RE_AF_CD = re.compile(r"^Autofocus Area Contrast Detect AF\b.*")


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
        }
        if base and base[1].get("guide"):
            out["guide"] = base[1]["guide"]
        return out

    # Rec Frame Rate (<codec>)
    m_rf = _RE_REC_FPS.match(name)
    if m_rf:
        spec = m_rf.group(1)
        base = _lookup_concept(concepts, "Rec Frame Rate")
        out = {
            "help": f"Sets the recording frame rate (fps) used for {spec}.",
            "affects": "Movie & S&Q",
        }
        if base and base[1].get("guide"):
            out["guide"] = base[1]["guide"]
        return out

    # Picture Profile PP1..PP11 parameters
    m_pp = _RE_PP.match(row) or _RE_PP_NAME.match(name)
    if m_pp:
        leaf = m_pp.group(1)
        base = _lookup_concept(concepts, f"Picture Profile > PP# > {leaf}", leaf)
        if base:
            return {
                "help": base[1]["help"],
                **({"guide": base[1]["guide"]} if base[1].get("guide") else {}),
                "affects": base[1].get("affects", "Movie & S&Q"),
            }
        return {
            "help": f"Adjusts the {leaf} parameter of this Picture Profile bank.",
            "affects": "Movie & S&Q",
        }

    # Custom Key assignments
    m_ck = _RE_CUSTOM_KEY.match(name)
    if m_ck:
        ctx, btn = m_ck.group(1), m_ck.group(2)
        return {
            "help": f"Assigns the function triggered by {btn} in {ctx} mode.",
            "affects": "Controls & Dials",
        }

    # Dial/Wheel and My Dial assignments
    m_dk = _RE_DIAL_KEY.match(name)
    if m_dk:
        dial_ctx = f"My Dial {m_dk.group(1)}" if m_dk.group(1) else (m_dk.group(2) or "shooting")
        ctrl = m_dk.group(3)
        return {
            "help": f"Assigns the parameter controlled by {ctrl} in {dial_ctx}.",
            "affects": "Controls & Dials",
        }

    # Drive Mode Bracket & Limit sub-settings
    m_db = _RE_DRIVE_BRK.match(name)
    if m_db:
        kind = m_db.group(1)
        return {
            "help": f"Sets the {kind} bracket step or sequence option when using bracketed Drive Mode.",
            "affects": "Exposure",
        }
    m_dl = _RE_DRIVE_LIMIT.match(name)
    if m_dl:
        return {
            "help": f"Controls whether {m_dl.group(1)} is offered when cycling through Drive Mode choices.",
            "affects": "Exposure",
        }

    # Separate Still/Movie & Flash Shooting independence toggles
    m_sm = _RE_SEP_MOVIE.match(name)
    if m_sm:
        return {
            "help": f"Controls whether {m_sm.group(1)} is stored separately between Still and Movie shooting modes.",
            "affects": "Movie & S&Q",
        }
    m_sf = _RE_SEP_FLASH.match(name)
    if m_sf:
        return {
            "help": f"Controls whether {m_sf.group(1)} is kept separate when shooting with flash.",
            "affects": "Flash",
        }

    # Playback filter flags
    m_pf = _RE_PB_FILTER.match(name)
    if m_pf:
        return {
            "help": f"Controls the {m_pf.group(1)} filter criteria used when filtering images in Playback.",
            "affects": "Playback",
        }
    m_rsel = _RE_RATING_SEL.match(name)
    if m_rsel:
        return {
            "help": f"Controls whether rating {m_rsel.group(1)} is included in Playback rating filtering.",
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
            "affects": "Viewfinder only" if screen == "Finder" else "Monitor only",
        }
    m_rpp = _RE_RECOG_PART_PAREN.match(name)
    if m_rpp:
        return {
            "help": f"Selects which body parts (Eye, Head, Body) AI subject recognition tracks for {m_rpp.group(1)}.",
            "affects": "Autofocus",
        }

    # Stored lens focus/zoom preset data
    if _RE_PRESET_LENS.match(name):
        return {
            "help": "Stores the saved lens focus or zoom position for Preset Focus/Zoom recall.",
            "affects": "Autofocus",
        }

    # Focus Area Limit checkboxes
    m_fl = _RE_FOCUS_LIMIT.match(name)
    if m_fl:
        area = m_fl.group(1)
        return {
            "help": f"Controls whether {area} appears when cycling through Focus Area choices.",
            "affects": "Autofocus",
        }

    # DISP (Screen Disp) Set checkboxes & Valid DISP Mode Shoot flags
    m_ds = _RE_DISP_SET.match(name)
    if m_ds:
        return {
            "help": f"Controls whether the {m_ds.group(2)} display style appears when cycling DISP in {m_ds.group(1)}.",
            "affects": "Viewfinder & Monitor",
        }
    m_vd = _RE_VALID_DISP.match(name)
    if m_vd:
        screen, mode_lbl = m_vd.group(1), m_vd.group(2)
        return {
            "help": f"Controls whether the {mode_lbl} display overlay appears when cycling DISP on the {screen}.",
            "affects": "Viewfinder only" if screen == "Finder" else "Monitor only",
        }

    # Zebra Level Custom 1/2 parameters
    m_zc = _RE_ZEBRA_CUST.match(name)
    if m_zc:
        slot, field = m_zc.group(1), m_zc.group(2)
        return {
            "help": f"Sets the {field.lower()} for the Zebra Custom {slot} highlight threshold.",
            "affects": "Viewfinder & Monitor",
        }

    # Subject-specific tracking/recognition parameters
    m_ts = _RE_TRK_SHIFT.match(name)
    if m_ts:
        return {
            "help": f"Controls how broadly AF tracking shifts to nearby {m_ts.group(1)} targets.",
            "affects": "Autofocus",
        }
    m_tp = _RE_TRK_PERS.match(name)
    if m_tp:
        return {
            "help": f"Controls how persistently AF holds onto a recognized {m_tp.group(1)} when briefly blocked.",
            "affects": "Autofocus",
        }
    m_rsens = _RE_RECOG_SENS.match(name)
    if m_rsens:
        return {
            "help": f"Sets AI detection sensitivity for {m_rsens.group(1)} subjects.",
            "affects": "Autofocus",
        }

    # Recognition Part & Auto Target checkboxes
    m_rp = _RE_RECOG_PART.match(name)
    if m_rp:
        return {
            "help": f"Controls whether {m_rp.group(2)} is enabled for {m_rp.group(1)} subject recognition.",
            "affects": "Autofocus",
        }
    m_at = _RE_AUTO_TARGET.match(name)
    if m_at:
        return {
            "help": f"Controls whether {m_at.group(1)} is included when Recognition Target is set to Auto.",
            "affects": "Autofocus",
        }

    # AF point position X/Y & Registered AF area
    m_afp = _RE_AF_POS.match(name)
    if m_afp:
        return {
            "help": f"Stores the {m_afp.group(1)} coordinate of the active AF frame for {m_afp.group(2)} orientation.",
            "affects": "Autofocus",
        }
    m_raf = _RE_REG_AF.match(name)
    if m_raf:
        return {
            "help": f"Stores the registered AF area {m_raf.group(1).strip()} for {m_raf.group(2)} orientation.",
            "affects": "Autofocus",
        }

    # Custom AF box geometry
    m_cb = _RE_CUSTOM_BOX.match(name)
    if m_cb:
        return {
            "help": f"Stores the {m_cb.group(2).lower()} for Custom AF frame {m_cb.group(1)}.",
            "affects": "Autofocus",
        }

    # Contrast Detect AF internal copies
    if _RE_AF_CD.match(name):
        return {
            "help": "Selects the autofocus area stored for this orientation or shooting mode.",
            "affects": "Autofocus",
        }

    # My Menu item slots
    if _RE_MM_ITEM.match(name) or grp.startswith("My Menu"):
        return {
            "help": "Stores a shortcut entry placed in the My Menu tab for quick access.",
            "affects": "Controls & Dials",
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


def resolve_setting(s: dict, model: str, fw: str, catalog: dict) -> dict:
    concepts = catalog.get("concepts") or {}
    global_opts = catalog.get("options") or {}

    resolved: dict | None = None
    for cand in _normalized_candidates(s):
        hit = concepts.get(cand)
        if hit:
            resolved = _apply_override(hit, model, fw)
            break

    if resolved is None:
        resolved = _synthesize_entry(s, concepts)

    if resolved is None:
        return {}

    out: dict = {}
    for f in ("help", "guide", "affects"):
        val = resolved.get(f)
        if isinstance(val, str) and val.strip():
            out[f] = val.strip()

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


def render_help_file(doc: dict, table: dict, source: str) -> str:
    path = help_files.own_path(doc)
    rel = Path("../" * (len(path.relative_to(ROOT).parts) - 1)) / "schemas" / "help-file.schema.json"
    out = {
        "$schema": rel.as_posix(),
        "model": doc["model"],
        "firmware": doc["layouts"][0]["firmware"],
        "source": source,
        "settings": dict(sorted(table.items())),
    }
    return json.dumps(out, indent=1, ensure_ascii=False) + "\n"


def _definition_docs() -> list[tuple[Path, dict]]:
    return [(p, definitions.load_public(p)) for p in sorted(DEFS_DIR.glob("*.json"))]


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--write", action="store_true", help="Write all per-camera help files under data/")
    ap.add_argument("--check", action="store_true", help="Fail if any per-camera help file differs from catalog output")
    ap.add_argument("--stats", action="store_true", help="Print per-camera coverage stats")
    args = ap.parse_args(argv)

    if not args.write and not args.check and not args.stats:
        args.check = True

    catalog = load_catalog()
    source = catalog["source"]
    stale: list[str] = []

    for _p, doc in _definition_docs():
        key = f"{doc['model']}_fw{doc['layouts'][0]['firmware']}"
        out_path = help_files.own_path(doc)
        table = build_table_for_definition(doc, catalog)
        rendered = render_help_file(doc, table, source)

        if args.write:
            out_path.parent.mkdir(parents=True, exist_ok=True)
            out_path.write_text(rendered, encoding="utf-8", newline="\n")
        elif args.check:
            cur = out_path.read_text(encoding="utf-8") if out_path.exists() else None
            if cur != rendered:
                stale.append(out_path.relative_to(ROOT).as_posix())

        if args.stats:
            total = len(doc["settings"])
            non_exp = [s for s in doc["settings"] if not s.get("expert")]
            n_help = sum(1 for s in doc["settings"] if (table.get(s["key"]) or {}).get("help"))
            n_ne_help = sum(1 for s in non_exp if (table.get(s["key"]) or {}).get("help"))
            n_guide = sum(1 for s in doc["settings"] if (table.get(s["key"]) or {}).get("guide"))
            n_aff = sum(1 for s in doc["settings"] if (table.get(s["key"]) or {}).get("affects"))
            n_opt = sum(len((table.get(s["key"]) or {}).get("option_help") or []) for s in doc["settings"])
            pct = (100.0 * n_ne_help / len(non_exp)) if non_exp else 100.0
            print(
                f"{key:22s}: total={total:4d} help={n_help:4d} "
                f"non-exp={n_ne_help:4d}/{len(non_exp):4d} ({pct:5.1f}%) "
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

"""Tests for the shared photographer help catalog (data/help_catalog.json) and kit/tools/build_help.py."""
from __future__ import annotations

import json
import sys
from pathlib import Path

import jsonschema

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))

import build_help  # noqa: E402
from camkit import ROOT, definitions, help_files  # noqa: E402


def test_help_catalog_matches_schema_and_generated_files_are_current():
    schema = json.loads((ROOT / "schemas" / "help-catalog.schema.json").read_text(encoding="utf-8"))
    catalog = build_help.load_catalog()
    jsonschema.validate(instance=catalog, schema=schema)
    assert build_help.main(["--check"]) == 0


def test_all_16_cameras_have_high_coverage_and_font_safe_text():
    catalog = build_help.load_catalog()
    defs = sorted((ROOT / "editor" / "definitions").glob("*.json"))
    assert len(defs) >= 16
    for p in defs:
        doc = definitions.load_public(p)
        table = build_help.build_table_for_definition(doc, catalog)
        non_exp = [s for s in doc["settings"] if not s.get("expert")]
        covered = sum(1 for s in non_exp if (table.get(s["key"]) or {}).get("help"))
        assert covered == len(non_exp), f"{p.name}: {covered}/{len(non_exp)}"
        n_guides = sum(1 for t in table.values() if t.get("guide"))
        assert n_guides >= min(400, len(non_exp)), f"{p.name}: expected rich Tier 2 guides, got {n_guides}"
        ne_guides = sum(1 for s in non_exp if (table.get(s["key"]) or {}).get("guide"))
        assert ne_guides == len(non_exp), f"{p.name}: non-exp guide {ne_guides}/{len(non_exp)}"
        # Keep text free of decorative unbundled symbols (such as U+2726) that fail Web tofuCheck.
        for key, entry in table.items():
            if entry.get("guide"):
                g_txt = entry["guide"].strip()
                h_txt = (entry.get("help") or "").strip()
                assert g_txt != h_txt, (p.name, key, "guide equals help")
                assert len(g_txt) >= 50, (p.name, key, f"guide too short: {g_txt!r}")
            for fld in ("help", "guide", "affects"):
                txt = entry.get(fld) or ""
                assert "\u2726" not in txt, (p.name, key, fld)
                assert all(ord(ch) < 128 or ch in "\u2013\u2014\u00b7\u2192\u00d7\u00b1\u00b0\u2026\u2605" for ch in txt), (
                    p.name, key, fld, txt,
                )


def test_all_16_definitions_have_no_mapping_words_in_help_fields():
    from test_definitions import MAPPING_TEXT
    defs = sorted((ROOT / "editor" / "definitions").glob("*.json"))
    assert len(defs) >= 16
    bad = []
    for p in defs:
        doc = definitions.load_public(p)
        for s in doc["settings"]:
            if s.get("expert"):
                continue
            for fld in ("help", "guide", "affects"):
                txt = s.get(fld)
                if isinstance(txt, str) and any(pat.search(txt) for pat in MAPPING_TEXT):
                    bad.append((p.name, s["key"], fld, txt))
            for v, txt in s.get("option_help") or []:
                if isinstance(txt, str) and any(pat.search(txt) for pat in MAPPING_TEXT):
                    bad.append((p.name, s["key"], f"option_help[{v}]", txt))
    assert not bad, "mapping words in definition help fields:\n" + "\n".join(
        f"  {fn} {k} {fld}: {t!r}" for fn, k, fld, t in bad[:20]
    )


def test_disambiguation_and_model_overrides():
    catalog = build_help.load_catalog()

    a1m2 = definitions.load_public(ROOT / "editor" / "definitions" / "ILCE-1M2_fw4.00.json")
    a7m5 = definitions.load_public(ROOT / "editor" / "definitions" / "ILCE-7M5_fw2.00.json")
    a9m3 = definitions.load_public(ROOT / "editor" / "definitions" / "ILCE-9M3_fw4.00.json")

    t1 = build_help.build_table_for_definition(a1m2, catalog)
    t7 = build_help.build_table_for_definition(a7m5, catalog)
    t9 = build_help.build_table_for_definition(a9m3, catalog)

    evf_bs = next(s for s in a1m2["settings"] if s.get("name") == "Brightness Setup" and "Viewfinder" in " ".join(s.get("row") or []))
    mon_bs = next(s for s in a7m5["settings"] if s.get("name") == "Brightness Setup" and "Monitor" in " ".join(s.get("row") or []))
    assert "EVF" in t1[evf_bs["key"]]["help"] or "viewfinder" in t1[evf_bs["key"]]["help"].lower()
    assert "LCD" in t7[mon_bs["key"]]["help"] or "monitor" in t7[mon_bs["key"]]["help"].lower()
    assert t1[evf_bs["key"]]["affects"] == "Viewfinder only"
    assert t7[mon_bs["key"]]["affects"] == "Monitor only"

    sh9 = next(s for s in a9m3["settings"] if s.get("name") == "Shutter Type")
    assert "global" in t9[sh9["key"]]["help"].lower() or "global" in t9[sh9["key"]]["guide"].lower()

    # Every definition's committed help file matches its own merged definition fields across all 16 cameras.
    for p in sorted((ROOT / "editor" / "definitions").glob("*.json")):
        doc = definitions.load_public(p)
        own = help_files.read(help_files.own_path(doc), doc)
        for s in doc["settings"]:
            mine = own.get(s["key"]) or {}
            assert s.get("help", "") == mine.get("help", ""), (p.name, s["key"], "help")
            assert s.get("guide", "") == mine.get("guide", ""), (p.name, s["key"], "guide")
            assert s.get("affects", "") == mine.get("affects", ""), (p.name, s["key"], "affects")

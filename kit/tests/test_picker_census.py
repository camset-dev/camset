"""Tests for kit/tools/picker_census.py."""
from __future__ import annotations

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))

import picker_census  # noqa: E402


def _sample_definition() -> dict:
    return {
        "model": "ILCE-0X0",
        "layouts": [{"signature": "0011223344556677", "model": "ILCE-0X0", "firmware": "1.00"}],
        "settings": [
            {
                "key": "global:0x0401",
                "name": "Custom Key (Still): Button A",
                "row": ["Custom Key/Dial Set."],
                "values": [[1, "Focus Area"], [2, "ISO"], [3, "White Balance"], [4, "Send to Smartphone"]],
                "not_offered": [{"value": 4, "label": "Send to Smartphone", "why": "Not offered in stills key picker."}],
            },
            {
                "key": "global:0x0402",
                "name": "Custom Key (Still): Button B",
                "row": ["Custom Key/Dial Set."],
                "values": [[1, "Focus Area"], [2, "ISO"], [5, "Preset Focus 1"]],
            },
            {
                "key": "global:0x0410[0]",
                "name": "Fn Menu (Playback): Lower 1",
                "row": ["Fn Menu Settings"],
                "values": [[10, "Send to Smartphone"], [11, "Protect"], [12, "Rating"]],
            },
        ],
    }


def test_master_vocabulary_merges_picker_family():
    defn = _sample_definition()
    vocab = picker_census.master_vocabulary(defn, "global:0x0401")
    assert vocab == {
        1: "Focus Area",
        2: "ISO",
        3: "White Balance",
        4: "Send to Smartphone",
        5: "Preset Focus 1",
    }
    assert picker_census.master_vocabulary(defn, "Custom Key (Still)") == vocab


def test_census_diff_separates_not_offered_and_newly_missing():
    master = {1: "Focus Area", 2: "ISO", 3: "White Balance", 4: "Send to Smartphone"}
    res = picker_census.census_diff(
        master,
        ["• S Focus Area", "ISO", "Unknown Tool"],
        existing_not_offered={4},
    )
    assert res["offered"] == [1, 2]
    assert res["already_not_offered"] == [4]
    assert res["newly_missing"] == [{"code": 3, "label": "White Balance"}]
    assert res["unmatched_walked"] == ["Unknown Tool"]


def test_census_tables_handles_keyset_and_fnmenu_layouts(tmp_path, capsys):
    defn = _sample_definition()
    tables = {
        "Custom Key/Dial Set.": {
            "path": ["Custom Key/Dial Set."],
            "screen": "keyset",
            "pages": [
                {
                    "tab": 0,
                    "items": [
                        {
                            "row": 0,
                            "key": "Button A",
                            "opens": "picker",
                            "wrapped": True,
                            "options": [{"label": "Focus Area"}, {"label": "ISO"}, {"label": "White Balance"}, {"label": "Preset Focus 1"}],
                        }
                    ],
                }
            ],
        },
        "Fn Menu Settings (playback)": {
            "path": ["Fn Menu Settings"],
            "screen": "fnmenu",
            "nth": 1,
            "cells": [
                {
                    "pos": [0, 0],
                    "row_label": "Lower",
                    "col_label": "1",
                    "opens": "picker",
                    "wrapped": True,
                    "options": [{"label": "Send to Smartphone"}, {"label": "Protect"}],
                }
            ],
        },
    }
    def_p = tmp_path / "defn.json"
    tab_p = tmp_path / "tables.json"
    out_p = tmp_path / "census.json"
    def_p.write_text(json.dumps(defn), encoding="utf-8")
    tab_p.write_text(json.dumps(tables), encoding="utf-8")

    rc = picker_census.main(["--definition", str(def_p), "--tables", str(tab_p), "-o", str(out_p)])
    assert rc == 0
    rep = json.loads(out_p.read_text(encoding="utf-8"))
    assert rep["total_slots"] == 2
    assert rep["families"]["Custom Key (Still)"]["newly_missing_in_every_slot"] == []
    assert rep["families"]["Fn Menu (Playback)"]["newly_missing_in_every_slot"] == [{"code": 12, "label": "Rating"}]
    assert "picker_census (ILCE-0X0_fw1.00): 2 wrapped picker slots" in capsys.readouterr().out

# SPDX-License-Identifier: MIT
"""Regression tests for Wave 3 resilience fixes across the kit, writers, layering, and definitions."""
from __future__ import annotations

import copy
import json
import sys
from pathlib import Path

import numpy as np

KIT = Path(__file__).resolve().parents[1]
ROOT = KIT.parent
for p in (str(KIT), str(KIT / "tools")):
    if p not in sys.path:
        sys.path.insert(0, p)

import check_public  # noqa: E402
import layer_definition  # noqa: E402
import unattended  # noqa: E402
from camkit import camset, definitions, screen  # noqa: E402
from camkit.safety import rows as safety_rows  # noqa: E402
from writer import copies, limits  # noqa: E402


def _same_row(a: dict, b: dict) -> bool:
    return (
        bool(a.get("row"))
        and (a.get("row") or []) == (b.get("row") or [])
        and (a.get("row_at") or []) == (b.get("row_at") or [])
        and a.get("row_mode") == b.get("row_mode")
        and a.get("under_option") == b.get("under_option")
    )


def _twin_of(a: dict, b: dict) -> bool:
    if a["key"] == b["key"] or a.get("copy_of") or b.get("copy_of") or a.get("name") != b.get("name"):
        return False
    if a.get("row") or b.get("row"):
        if not (a.get("row") and b.get("row") and _same_row(a, b)):
            return False
    elif a.get("values") != b.get("values") or a.get("range") != b.get("range"):
        return False
    return (
        a.get("tab") == b.get("tab")
        and a.get("group") == b.get("group")
        and (a.get("row_tab") or a.get("tab")) == (b.get("row_tab") or b.get("tab"))
        and (a.get("row_group") or a.get("group")) == (b.get("row_group") or b.get("group"))
    )


def test_shipped_definitions_have_no_leaked_help_sentences():
    for path, doc in definitions.every():
        assert check_public.help_sentence_problems(doc) == [], path.name

    sample_bad = {
        "settings": [
            {
                "key": "global:0x0001",
                "values": [[0, "Shoots 10 cont. shots 10 sec. after shutter button is pressed."]],
            }
        ]
    }
    probs = check_public.help_sentence_problems(sample_bad)
    assert probs and "global:0x0001" in probs[0]


def test_shipped_definitions_invariants_across_all_16_models():
    def_paths = sorted((ROOT / "editor" / "definitions").glob("*.json"))
    assert len(def_paths) >= 16

    for def_path in def_paths:
        cam = def_path.stem
        doc = json.loads(def_path.read_text(encoding="utf-8"))
        camera = doc["camera"]
        tier = (doc.get("provenance") or {}).get("evidence_tier")

        # Every body defines non-empty volatile_records and marks those global records unplaced/expert/non-scalar.
        vrec = set(camera.get("volatile_records") or ())
        assert vrec, f"{cam} missing volatile_records"
        for s in doc["settings"]:
            if s.get("area") == "global" and s.get("id") in vrec:
                assert not s.get("row"), f"{cam} {s['key']} volatile record must not be placed"
                assert s.get("expert") is True, f"{cam} {s['key']} volatile record must be expert"
                if tier in ("unverified", "mixed"):
                    assert s.get("scalar") is False, f"{cam} {s['key']} volatile record must be non-scalar"

        # Non-verified definitions have zero non-copy unverified twin_of collisions and no stale bundle hashes.
        # Camera-proved multi-record rows (e.g. Focus Area, JPEG/HEIF Switch, JPEG Quality) intentionally share a row/name.
        if tier in ("unverified", "mixed"):
            prov = doc.get("provenance") or {}
            assert "bundle_sha256" not in prov and "bundle_sri" not in prov, cam
            settings = doc["settings"]
            for i, a in enumerate(settings):
                a_unv = definitions.is_unverified_setting(a, tier)
                for b in settings[i + 1 :]:
                    if a_unv or definitions.is_unverified_setting(b, tier):
                        assert not _twin_of(a, b), f"{cam} twin_of collision: {a['key']} vs {b['key']}"

        # Every bundled .DAT resolves live_mode and satisfies multi-section mirror stride invariants.
        dat_path = def_path.with_suffix(".DAT")
        assert dat_path.is_file(), f"missing sample .DAT for {cam}"
        cs = camset.read(dat_path)

        lm = camera.get("live_mode") or {}
        if lm.get("key"):
            rid = int(lm["key"].split(":")[1], 16)
            rec = cs.get(0, rid)
            assert rec is not None, f"{cam} missing live_mode record"
            val = rec.value()
            assert str(val) in (lm.get("modes") or {}), f"{cam} unmapped live_mode {val!r}"

        if len(camera.get("section_counts") or ()) > 1:
            mirrors = camera.get("mirrors") or []
            assert mirrors, f"{cam} missing camera.mirrors"
            by_key = {s["key"]: s for s in doc["settings"]}
            for m in mirrors:
                r = cs.get(0, m["live_record"])
                assert r is not None, f"{cam} mirror missing live_record {m['live_record']}"
                raw = r.value()
                live_len = len(raw) if isinstance(raw, list) else len(r.raw)
                stride = m["element_bytes"]
                max_sec = max(m["sections"])
                span = max_sec - m["first_section"] + 1
                assert stride > 0 and live_len >= span * stride and live_len % stride == 0, (cam, m, live_len)
                is_partial_camera_only = bool(camera.get("partial")) or (
                    tier == "mixed"
                    and not any(definitions.is_unverified_setting(s, tier) for s in doc["settings"])
                )
                if not is_partial_camera_only:
                    assert any(s.get("id") == m["live_record"] for s in by_key.values())


def test_ilce_7m5_wave3_cleanups():
    p = ROOT / "editor" / "definitions" / "ILCE-7M5_fw2.00.json"
    doc = json.loads(p.read_text(encoding="utf-8"))
    assert "exposure" in doc["camera"]
    recall_seen = 0
    for s in doc["settings"]:
        assert "@" not in s.get("name", ""), f"leaked coord suffix in name: {s['key']} {s['name']!r}"
        assert "@" not in (s.get("group") or ""), f"leaked coord suffix in group: {s['key']} {s.get('group')!r}"
        if s.get("name", "").startswith("Recall Custom hold:"):
            assert s.get("modes") == "Stills", s["key"]
            recall_seen += 1
    assert recall_seen == 7


def test_draft_copies_keeps_apart_and_limits_preserved_without_hand_tables(tmp_path):
    doc = {
        "provenance": {"evidence_tier": "unverified"},
        "settings": [
            {
                "key": "global:0x0001",
                "area": "global",
                "id": 1,
                "name": "Master",
                "scalar": True,
                "values": [[0, "Off"], [1, "On"]],
                "copies": ["global:0x0002", "global:0x0003"],
                "at_most": {"setting": "global:0x0004"},
                "proved": {"evidence_tier": "unverified", "values": [0, 1]},
            },
            {
                "key": "global:0x0002",
                "area": "global",
                "id": 2,
                "name": "Copy Still",
                "scalar": True,
                "values": [[0, "Off"], [1, "On"]],
                "copy_of": "global:0x0001",
                "copy_for": ["Stills"],
                "proved": {"evidence_tier": "unverified", "values": [0, 1]},
            },
            {
                "key": "global:0x0003",
                "area": "global",
                "id": 3,
                "name": "Copy Movie",
                "scalar": True,
                "values": [[0, "Off"], [1, "On"]],
                "copy_of": "global:0x0001",
                "copy_for": ["Movie"],
                "proved": {"evidence_tier": "unverified", "values": [0, 1]},
            },
            {
                "key": "global:0x0004",
                "area": "global",
                "id": 4,
                "name": "Upper",
                "scalar": True,
                "values": [[0, "Off"], [1, "On"]],
                "at_least": {"setting": "global:0x0001"},
                "proved": {"evidence_tier": "unverified", "values": [0, 1]},
            },
            {
                "key": "global:0x0005",
                "area": "global",
                "id": 5,
                "name": "Switch",
                "scalar": True,
                "values": [[0, "Same"], [1, "Different"]],
                "keeps_apart": [{"setting": "global:0x0001", "apart": [1], "untick_sets": 0}],
                "proved": {"evidence_tier": "unverified", "values": [0, 1]},
            },
        ],
    }
    copies.with_copies(doc, {}, tmp_path)
    copies.with_keeps_apart(doc, {}, tmp_path)
    limits.with_limit_pairs(doc, {}, tmp_path)
    by = {s["key"]: s for s in doc["settings"]}
    assert by["global:0x0001"]["copies"] == ["global:0x0002", "global:0x0003"]
    assert by["global:0x0002"]["copy_of"] == "global:0x0001"
    assert by["global:0x0001"]["at_most"]["setting"] == "global:0x0004"
    assert by["global:0x0004"]["at_least"]["setting"] == "global:0x0001"
    assert by["global:0x0005"]["keeps_apart"][0]["setting"] == "global:0x0001"


def test_layer_definition_metadata_preservation_and_relational_integrity():
    real_base = json.loads((ROOT / "editor" / "definitions" / "ILCE-7RM5_fw4.00.json").read_text(encoding="utf-8"))
    base_s = {
        "key": "global:0x0010",
        "area": "global",
        "id": 0x10,
        "name": "Clean Setting Name",
        "source": "Menu",
        "tab": "Shooting",
        "group": "Image Quality",
        "order": 10,
        "in_sets": False,
        "scalar": True,
        "values": [[0, "Auto"], [1, "Fine"], [2, "Extra Fine"]],
        "proved": {"values": [0, 1, 2], "evidence_tier": "unverified"},
        "row": ["Clean Setting Name"],
        "row_at": [1],
    }
    ov_s = {
        "key": "global:0x0010",
        "area": "global",
        "id": 0x10,
        "name": "Focus > Clean Setting Name",
        "tab": "Focus",
        "group": "Unknown",
        "order": 10,
        "in_sets": False,
        "scalar": True,
        "values": [[0, "Auto"]],
        "proved": {"values": [0]},
    }
    base_doc = {
        "$schema": real_base["$schema"],
        "definition_format": real_base["definition_format"],
        "model": real_base["model"],
        "tabs": copy.deepcopy(real_base["tabs"]),
        "layouts": copy.deepcopy(real_base["layouts"]),
        "camera": copy.deepcopy(real_base["camera"]),
        "settings": [copy.deepcopy(base_s)],
        "menu": [],
    }
    ov_doc = copy.deepcopy(base_doc)
    ov_doc["settings"] = [copy.deepcopy(ov_s)]
    out_doc, _stats = layer_definition.layer(base_doc, ov_doc)
    out = out_doc["settings"][0]
    assert out["name"] == "Clean Setting Name"
    assert [c for c, _ in out["values"]] == [0, 1, 2]
    assert out["proved"]["values"] == [0]

    # A 2-option Draft promoted with only 1 value is held back as unverified (Decision 16 one_short)
    short_base = copy.deepcopy(base_doc)
    short_base["settings"][0]["values"] = [[0, "Auto"], [1, "Fine"]]
    short_base["settings"][0]["proved"] = {"values": [0, 1], "evidence_tier": "unverified"}
    short_doc, short_stats = layer_definition.layer(short_base, ov_doc)
    assert short_stats["skipped_one_short"] == ["global:0x0010"]
    assert short_doc["settings"][0]["proved"]["evidence_tier"] == "unverified"

    # Wide [0, 32767] overlay fallback without discrete values keeps base values and drops range
    ov_wide = copy.deepcopy(ov_s)
    ov_wide.pop("values", None)
    ov_wide["range"] = [0, 32767]
    ov_wide["proved"] = {"sampled": {"linear": None}}
    ov_doc["settings"] = [ov_wide]
    out_wide_doc, _ = layer_definition.layer(base_doc, ov_doc)
    out_wide = out_wide_doc["settings"][0]
    assert "range" not in out_wide and out_wide["values"] == [[0, "Auto"], [1, "Fine"], [2, "Extra Fine"]]

    doc = {
        "settings": [
            {
                "key": "global:0x0001",
                "row": ["Orphan Pane"],
                "pane": 1,
                "copies": ["global:0x9999"],
                "at_most": {"setting": "global:0x9999"},
                "keeps_apart": [{"setting": "global:0x9999", "apart": [1]}],
                "proved": {"evidence_tier": "unverified"},
            }
        ]
    }
    layer_definition._enforce_relational_integrity(doc, all_input_keys={"global:0x9999"})
    s = doc["settings"][0]
    assert "copies" not in s and "at_most" not in s and "pane" not in s and "keeps_apart" not in s


def test_playback_placeholder_safety_rows_and_unattended_public_def():
    frame = np.zeros((480, 640, 3), dtype=np.uint8)
    # Build neutral grey sprocket columns at left/right and a small centred white play icon.
    for row_band in range(10, 470, 24):
        frame[row_band : row_band + 12, 45:80] = 60
        frame[row_band : row_band + 12, 560:595] = 60
    frame[200:230, 300:330] = 220
    assert screen.is_playback_placeholder(frame)

    orange = frame.copy()
    orange[100:140, 120:200] = (230, 140, 20)
    assert not screen.is_playback_placeholder(orange)

    assert safety_rows.never_open("Sensor Cleaning") is not None
    loaded = unattended._load_public_def("ILCE-1M2_fw4.00")
    assert loaded and loaded.get("settings")


def test_camera_proved_multi_record_companions_allowed_on_mixed_tier_while_unverified_twins_caught():
    proved_a = {
        "key": "global:0x01cf", "name": "JPEG/HEIF Switch", "tab": "Shooting", "group": "Image Quality/Rec",
        "row": ["JPEG/HEIF Switch"], "row_at": [1], "proved": {"values": [0, 1, 2]},
    }
    proved_b = {
        "key": "global:0x01dd", "name": "JPEG/HEIF Switch", "tab": "Shooting", "group": "Image Quality/Rec",
        "row": ["JPEG/HEIF Switch"], "row_at": [1], "proved": {"values": [1, 2]},
    }
    unv_b = {**proved_b, "proved": {"values": [1, 2], "evidence_tier": "unverified"}}
    assert _twin_of(proved_a, proved_b)
    assert not definitions.is_unverified_setting(proved_a, "mixed")
    assert not definitions.is_unverified_setting(proved_b, "mixed")
    assert definitions.is_unverified_setting(unv_b, "mixed")


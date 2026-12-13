# SPDX-License-Identifier: MIT
"""Cross-body structural invariant tests and writer refresh idempotency checks."""
from __future__ import annotations

import copy
import json
import shutil
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "kit"))
sys.path.insert(0, str(ROOT / "kit" / "tools"))

from camkit import definitions, grey_rules, standards  # noqa: E402
import check_public as C  # noqa: E402
import layer_definition as L  # noqa: E402


def test_all_shipped_definitions_pass_structural_problems():
    """Every shipped definition satisfies cross-body structural, relational, mirror, and camera-sync invariants."""
    found = definitions.every(evidence=False)
    assert len(found) >= 16
    for path, doc in found:
        assert C.structural_problems(path, doc) == [], f"{path.name}: {C.structural_problems(path, doc)}"


def test_structural_problems_rejects_broken_invariants(tmp_path, monkeypatch):
    """check_public.structural_problems flags volatile proofs, broken relational links, bad mirrors, and camera drift."""
    key = "ILCE-7M5_fw2.00"
    src_def = ROOT / "editor" / "definitions" / f"{key}.json"
    src_dat = ROOT / "editor" / "definitions" / f"{key}.DAT"
    src_cam = ROOT / "data" / key / f"camera_{key}.json"

    def_dir = tmp_path / "editor" / "definitions"
    data_dir = tmp_path / "data" / key
    def_dir.mkdir(parents=True)
    data_dir.mkdir(parents=True)
    shutil.copy2(src_dat, def_dir / src_dat.name)
    cam_doc = json.loads(src_cam.read_text(encoding="utf-8-sig"))
    cam_doc["volatile_records"] = ["0x0053"]
    cam_doc["base_iso"] = {"low": 100, "high": 800}
    (data_dir / src_cam.name).write_text(json.dumps(cam_doc), encoding="utf-8")

    monkeypatch.setattr(C, "ROOT", tmp_path)
    def_path = def_dir / src_def.name
    base_doc = json.loads(src_def.read_text(encoding="utf-8"))
    # Adjust 0x0053 volatile conflict test cleanly on a copy.
    doc = copy.deepcopy(base_doc)
    by = {s["key"]: s for s in doc["settings"]}

    s_vol = next(s for s in doc["settings"] if s.get("area") == "global" and s.get("id") == 0x0053)
    s_vol["proved"] = {"values": [0]}
    assert any("volatile record marked camera-proved" in m for m in C.structural_problems(def_path, doc))

    doc = copy.deepcopy(base_doc)
    by = {s["key"]: s for s in doc["settings"]}
    s0 = by["global:0x0053"]
    copy_key = next(s["key"] for s in doc["settings"] if s.get("copy_of"))
    doc["settings"][0]["copy_of"] = doc["settings"][0]["key"]
    doc["settings"][1]["copy_of"] = "global:0xffff"
    doc["settings"][2]["copy_of"] = copy_key
    doc["settings"][2]["row_mode"] = "Movie"
    s0["copies"] = ["global:0xfffe", s0["key"]]
    s0["keeps_apart"] = [{"setting": "global:0xfffd"}]
    s0["at_most"] = {"setting": "global:0xfffc"}
    s0["at_least"] = {"setting": s0["key"]}
    probs = "\n".join(C.structural_problems(def_path, doc))
    for needle in (
        "copy_of points to itself",
        "copy_of references missing setting",
        "copy_of points to another copy",
        "copy_of setting carries row_mode",
        "copies references missing setting",
        "copies points to itself",
        "keeps_apart references missing setting",
        "at_most references missing setting",
        "at_least points to itself",
    ):
        assert needle in probs, f"missing {needle!r} in:\n{probs}"

    doc_m = copy.deepcopy(base_doc)
    doc_m["camera"]["mirrors"][0]["first_section"] = 0
    assert any("invalid first_section" in m for m in C.structural_problems(def_path, doc_m))

    doc_m2 = copy.deepcopy(base_doc)
    doc_m2["camera"]["mirrors"][0]["element_bytes"] = 9999
    assert any("incompatible with stride" in m for m in C.structural_problems(def_path, doc_m2))

    doc_sync = copy.deepcopy(base_doc)
    doc_sync["camera"]["base_iso"] = {"low": 100, "high": 999}
    doc_sync["camera"]["memory_sets"]["dial"] = [99]
    sync_probs = "\n".join(C.structural_problems(def_path, doc_sync))
    assert "camera.base_iso disagrees" in sync_probs
    assert "camera.memory_sets disagrees" in sync_probs


@pytest.mark.parametrize("key", [
    "ILCE-7M5_fw2.00",
    "ILCE-7RM5_fw4.00",
    "ILCE-6700_fw2.00",
    "ILME-FX3_fw7.02",
])
def test_layer_definition_refresh_hand_fixes_idempotent(key, tmp_path):
    """Refreshing public hand-table fixes preserves proved/setting counts, mirrors, schemas, and invariants."""
    src_path = ROOT / "editor" / "definitions" / f"{key}.json"
    src_dat = ROOT / "editor" / "definitions" / f"{key}.DAT"
    base_doc = json.loads(src_path.read_text(encoding="utf-8"))

    out_path = tmp_path / f"{key}.json"
    shutil.copy2(src_dat, tmp_path / src_dat.name)
    pub, stats = L.layer(copy.deepcopy(base_doc), copy.deepcopy(base_doc), refresh_only=True, quiet=True)
    out_path.write_text(json.dumps(pub), encoding="utf-8")

    assert stats["total"] == len(base_doc["settings"])
    assert (pub.get("camera") or {}).get("mirrors") == (base_doc.get("camera") or {}).get("mirrors")
    standards.validate_draft202012(pub, L.DEFINITION_SCHEMA, out_path.name)
    assert C.menu_problems(pub) == []
    assert grey_rules.reference_problems(pub) == []
    assert C.structural_problems(out_path, pub) == []

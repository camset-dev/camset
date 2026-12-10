"""Tests for kit/tools/layer_definition.py."""
import copy
import json
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "kit"))
sys.path.insert(0, str(ROOT / "kit" / "tools"))

from camkit import definitions  # noqa: E402
import layer_definition as L  # noqa: E402


def _setting(
    key: str,
    name: str,
    values: list,
    proved: dict | None = None,
    *,
    order: int = 1,
    **extra,
) -> dict:
    rid = int(key.split("0x")[1], 16)
    s = {
        "key": key,
        "area": "global",
        "id": rid,
        "name": name,
        "tab": "Shooting",
        "group": "Image Quality/Rec",
        "order": order,
        "values": values,
        "note": "",
        "in_sets": True,
        "scalar": True,
        "size": 1,
        "count": 1,
        "modes": "",
    }
    if proved is not None:
        s["proved"] = proved
    s.update(extra)
    return s


def _doc(
    settings: list[dict],
    *,
    model: str = "ILCE-TEST",
    firmware: str = "1.00",
    signature: str = "deadbeef01234567",
    provenance: dict | None = None,
) -> dict:
    doc = {
        "$schema": "../../schemas/definition.schema.json",
        "definition_format": definitions.FORMAT,
        "model": model,
        "tabs": ["Shooting"],
        "layouts": [{
            "signature": signature,
            "model": model,
            "firmware": firmware,
            "note": f"{model} fw {firmware}",
            "doc": f"docs/models/{model}_fw{firmware}.md",
        }],
        "camera": {
            "model": model,
            "sample": f"{model}_fw{firmware}.DAT",
            "section_counts": [100, 50],
            "tab_colors": {"Shooting": [214, 69, 80]},
        },
        "settings": settings,
        "menu": [],
    }
    if provenance is not None:
        doc["provenance"] = provenance
    return doc


def test_draft_base_promotes_proved_overlay_and_tags_remaining_unverified():
    base = _doc(
        [
            _setting("global:0x0001", "Draft Item A", [[0, "Off"], [1, "On"]], {"values": [0, 1]}),
            _setting(
                "global:0x0002",
                "Draft Item B",
                [[0, "No"], [1, "Yes"]],
                {"values": [0], "evidence_tier": "unverified"},
                order=2,
            ),
        ],
        provenance={"evidence_tier": "unverified", "source_schema_version": "1.2.0"},
    )
    overlay = _doc([
        _setting(
            "global:0x0002",
            "Camera Name B",
            [[0, "No"], [1, "Yes"]],
            {"values": [0, 1], "run": "kit2_pass2", "date": "2026-12-09"},
            order=2,
            row=["Camera Name B"],
            row_at=[0],
        ),
        _setting(
            "global:0x0003",
            "Draft Only Ignored",
            [[0, "X"]],
            {"values": [0], "evidence_tier": "unverified"},
            order=3,
        ),
    ])

    pub, stats = L.layer(base, overlay)
    by = {s["key"]: s for s in pub["settings"]}
    assert pub["provenance"]["evidence_tier"] == "mixed"
    assert pub["provenance"]["source_schema_version"] == "1.2.0"
    assert stats["promoted"] == 1 and stats["kept_base"] == 1 and stats["added"] == 0
    assert by["global:0x0001"]["proved"] == {"values": [0, 1], "evidence_tier": "unverified"}
    assert by["global:0x0002"]["name"] == "Camera Name B"
    assert by["global:0x0002"]["proved"] == {"values": [0, 1]}
    assert "global:0x0003" not in by
    assert definitions.evidence_in_public(pub) == []


def test_mixed_base_preserves_prior_proved_unions_overlap_and_prunes_not_offered():
    prior_tree = [
        {"label": "Wide", "value": 0},
        {"label": "Spot", "options": [[1, "M"], [2, "L"]]},
    ]
    base = _doc(
        [
            _setting(
                "global:0x0010",
                "First Mapper Setting",
                [[0, "A"], [1, "B"]],
                {"values": [0, 1]},
                copies=["global:0x0011"],
                option_tree=prior_tree,
                row=["First Mapper Setting"],
                row_at=[0],
            ),
            _setting(
                "global:0x0012",
                "Shared Base Name",
                [[0, "RAW"], [1, "JPEG"]],
                {"values": [0, 1]},
                not_offered=[
                    {"value": 0, "label": "RAW", "why": "Held"},
                    {"value": 2, "label": "HEIF", "why": "HEIF off"},
                    {"value": 3, "label": "TIFF", "why": "Not offered"},
                ],
                row=["Shared Base Name"],
                row_at=[1],
                order=2,
            ),
            _setting(
                "global:0x0013",
                "Still Draft",
                [[0, "Lo"], [1, "Hi"]],
                {"values": [0, 1], "evidence_tier": "unverified"},
                order=3,
            ),
        ],
        provenance={"evidence_tier": "mixed"},
    )
    overlay = _doc([
        _setting(
            "global:0x0012",
            "Overlay Different Name",
            [[0, "RAW"], [1, "JPG"], [2, "HEIF"]],
            {"values": [0, 1, 2], "shared": True, "menu": ["Shared > Row"]},
            row=["Other Row"],
            row_at=[9],
            option_tree=prior_tree,
            order=2,
        ),
        _setting(
            "global:0x0013",
            "Custom Key Proved",
            [[0, "Lo"], [1, "Hi"]],
            {"values": [0, 1], "names": {"0": "two readers", "1": "two readers"}},
            source="Menu",
            note_evidence="runs/kit2_pass2",
            row=["Custom Key Proved"],
            row_at=[2],
            order=3,
        ),
        _setting(
            "global:0x0014",
            "Newly Discovered",
            [[0, "Off"], [1, "On"]],
            {"values": [0, 1]},
            order=4,
        ),
    ])

    pub, stats = L.layer(base, overlay)
    by = {s["key"]: s for s in pub["settings"]}
    assert "provenance" not in pub
    assert stats["evidence_tier"] == "camera_proved"
    assert stats["kept_base"] == 1 and stats["merged"] == 1 and stats["promoted"] == 1 and stats["added"] == 1
    assert stats["added_values"] == 1
    assert stats["label_diffs"] == [{"key": "global:0x0012", "value": 1, "base": "JPEG", "overlay": "JPG"}]

    assert by["global:0x0010"]["copies"] == ["global:0x0011"]
    assert by["global:0x0010"]["option_tree"] == prior_tree

    merged = by["global:0x0012"]
    assert merged["name"] == "Shared Base Name"
    assert merged["row"] == ["Shared Base Name"]
    assert merged["values"] == [[0, "RAW"], [1, "JPEG"], [2, "HEIF"]]
    assert merged["proved"] == {"values": [0, 1, 2], "shared": True}
    assert merged["not_offered"] == [
        {"value": 0, "label": "RAW", "why": "Held"},
        {"value": 3, "label": "TIFF", "why": "Not offered"},
    ]
    assert merged["option_tree"] == prior_tree

    assert by["global:0x0014"]["proved"] == {"values": [0, 1]}
    assert definitions.evidence_in_public(pub) == []


def test_sampled_replaced_by_whole_values_when_overlay_walked_whole():
    base = _doc([
        _setting("global:0x0020", "Scale", [[0, "0"], [1, "1"]], {"sampled": {"linear": True}}),
    ])
    overlay = _doc([
        _setting("global:0x0020", "Scale", [[0, "0"], [1, "1"]], {"values": [0, 1]}),
    ])
    pub, _ = L.layer(base, overlay)
    assert pub["settings"][0]["proved"] == {"values": [0, 1]}


def test_incompatible_definitions_raise_and_write_nothing(tmp_path):
    base = _doc([_setting("global:0x0001", "A", [], {"values": []})], signature="0000000000000001")
    overlay = _doc([_setting("global:0x0001", "A", [], {"values": []})], signature="0000000000000002")
    with pytest.raises(ValueError, match="Incompatible definitions"):
        L.layer(base, overlay)


def test_cli_dry_run_vs_write_makes_no_evidence_file(tmp_path, monkeypatch, capsys):
    ev_dir = tmp_path / "evidence"
    monkeypatch.setattr(definitions, "EVIDENCE_DIR", ev_dir)

    base = _doc(
        [_setting("global:0x0001", "Draft", [[0, "Off"]], {"values": [0], "evidence_tier": "unverified"})],
        provenance={"evidence_tier": "unverified"},
    )
    overlay = _doc([
        _setting("global:0x0001", "Draft", [[0, "Off"], [1, "On"]], {"values": [0, 1], "run": "kit2_x"}),
    ])
    base_p = tmp_path / "base.json"
    ov_p = tmp_path / "ov.json"
    out_p = tmp_path / "out.json"
    base_p.write_text(json.dumps(base), encoding="utf-8")
    ov_p.write_text(json.dumps(overlay), encoding="utf-8")

    assert L.main(["--base", str(base_p), "--overlay", str(ov_p), "--out", str(out_p), "--json"]) == 0
    assert not out_p.exists()
    summary = json.loads(capsys.readouterr().out)
    assert summary["promoted"] == 1 and summary["evidence_tier"] == "camera_proved"

    assert L.main(["--base", str(base_p), "--overlay", str(ov_p), "--out", str(out_p), "--write"]) == 0
    assert out_p.is_file()
    written = json.loads(out_p.read_text(encoding="utf-8"))
    assert "provenance" not in written
    assert written["settings"][0]["proved"] == {"values": [0, 1]}
    assert definitions.evidence_in_public(written) == []
    assert not ev_dir.exists()


def test_real_ilce_7rm5_mixed_layering():
    base = json.loads((ROOT / "editor" / "definitions" / "ILCE-7RM5_fw4.00.json").read_text(encoding="utf-8"))
    unverified_s = next(
        s for s in base["settings"] if (s.get("proved") or {}).get("evidence_tier") == "unverified"
    )
    ov_s = copy.deepcopy(unverified_s)
    ov_s["proved"].pop("evidence_tier", None)
    overlay = {
        "$schema": base["$schema"],
        "definition_format": base["definition_format"],
        "model": base["model"],
        "tabs": copy.deepcopy(base["tabs"]),
        "layouts": copy.deepcopy(base["layouts"]),
        "camera": copy.deepcopy(base["camera"]),
        "settings": [ov_s],
        "menu": [],
    }

    unverified = sum(1 for s in base["settings"] if (s.get("proved") or {}).get("evidence_tier") == "unverified")
    pub, stats = L.layer(base, overlay)
    assert stats["promoted"] == 1
    assert stats["camera_proved"] == len(base["settings"]) - unverified + 1
    assert stats["unverified"] == unverified - 1
    assert pub["provenance"]["evidence_tier"] == "mixed"
    assert definitions.evidence_in_public(pub) == []

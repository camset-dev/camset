"""Tests for kit/tools/layer_definition.py."""
import copy
import json
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "kit"))
sys.path.insert(0, str(ROOT / "kit" / "tools"))

from camkit import definitions, menu_rows  # noqa: E402
import layer_definition as L  # noqa: E402
from writer import hand_tables  # noqa: E402


def _setting(
    key: str,
    name: str,
    values: list,
    proved: dict | None = None,
    *,
    order: int = 1,
    **extra,
) -> dict:
    area = key.split(":")[0] if ":" in key else "global"
    rid = int(key.split("0x")[1].split("@")[0].split("[")[0], 16)
    s = {
        "key": key,
        "area": area,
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
    tabs: list[str] | None = None,
) -> dict:
    tab_list = list(tabs) if tabs is not None else ["Shooting"]
    doc = {
        "$schema": "../../schemas/definition.schema.json",
        "definition_format": definitions.FORMAT,
        "model": model,
        "tabs": tab_list,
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
            "tab_colors": {t: [214, 69, 80] for t in tab_list},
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

    unverified_pool = [
        s for s in base["settings"]
        if (s.get("proved") or {}).get("evidence_tier") == "unverified" and s.get("values")
    ]
    unverified_s = unverified_pool[0]
    ov_promoted = copy.deepcopy(unverified_s)
    ov_promoted["proved"].pop("evidence_tier", None)

    mydial_base = next(
        s for s in unverified_pool
        if s["key"] != unverified_s["key"] and s.get("row") and L._is_clean_base_name(s.get("name", ""))
    )
    ov_mydial = copy.deepcopy(mydial_base)
    ov_mydial["name"] = "Menu Path / Synthetic Placeholder @444,148"
    ov_mydial["tab"] = ""
    ov_mydial["group"] = "Menu Path / Synthetic Placeholder @444,148"
    for f in ("row", "row_at", "under_option", "row_tab", "row_group", "row_mode", "row_menus", "row_places"):
        ov_mydial.pop(f, None)
    sample_vals = copy.deepcopy(mydial_base["values"][:2])
    ov_mydial["proved"] = {"values": [v for v, _ in sample_vals]}
    ov_mydial["values"] = sample_vals

    stub_base = next(
        s for s in unverified_pool if s["key"] not in (unverified_s["key"], mydial_base["key"])
    )
    ov_stub = copy.deepcopy(stub_base)
    ov_stub["values"] = []
    ov_stub["proved"] = {"sampled": {"linear": None}}

    overlay = {
        "$schema": base["$schema"],
        "definition_format": base["definition_format"],
        "model": base["model"],
        "tabs": copy.deepcopy(base["tabs"]),
        "layouts": copy.deepcopy(base["layouts"]),
        "camera": copy.deepcopy(base["camera"]),
        "settings": [ov_promoted, ov_mydial, ov_stub],
        "menu": [],
    }

    unverified_count = sum(1 for s in base["settings"] if (s.get("proved") or {}).get("evidence_tier") == "unverified")
    pub, stats = L.layer(base, overlay)
    by_pub = {s["key"]: s for s in pub["settings"]}

    assert stats["promoted"] == 2
    assert stats["camera_proved"] == len(base["settings"]) - unverified_count + 2
    assert stats["unverified"] == unverified_count - 2
    assert pub["provenance"]["evidence_tier"] == "mixed"
    assert definitions.evidence_in_public(pub) == []

    mydial_out = by_pub[mydial_base["key"]]
    assert mydial_out["name"] == mydial_base["name"]
    assert mydial_out["tab"] == mydial_base["tab"]
    assert mydial_out["group"] == mydial_base["group"]
    assert mydial_out["row"] == mydial_base["row"]
    assert mydial_out["proved"] == {"values": [v for v, _ in sample_vals]}

    assert stats["skipped_empty_sampled"] == [stub_base["key"]]
    stub_out = by_pub[stub_base["key"]]
    assert stub_out["proved"]["evidence_tier"] == "unverified"
    assert len(stub_out["values"]) == len(stub_base["values"])


def test_promote_preserves_placement_tab_group_and_clean_name_when_overlay_lacks_them():
    base = _doc(
        [
            _setting(
                "global:0x0473",
                "Touch Func. in Shooting",
                [[0, "Touch Focus"], [1, "Off"]],
                {"values": [0, 1], "evidence_tier": "unverified"},
                tab="Setup",
                group="Touch Operation",
                row=["Shooting Screen", "Touch Func. in Shooting"],
                row_at=[4, 0],
                row_menus=["Still", "Movie"],
            ),
            _setting(
                "global:0x04b7",
                "Drive Mode Cont. Shooting",
                [[0, "Continuous Shooting: Hi+"]],
                {"values": [0], "evidence_tier": "unverified"},
                tab="Shooting",
                group="Drive Mode",
                row=["Drive Mode"],
                row_at=[1],
                row_icons=["Still"],
                order=2,
            ),
            _setting(
                "global:0x0099",
                "Still Draft",
                [[0, "A"]],
                {"values": [0], "evidence_tier": "unverified"},
                order=3,
            ),
        ],
        provenance={"evidence_tier": "unverified"},
        tabs=["Shooting", "Setup"],
    )
    overlay = _doc(
        [
            _setting(
                "global:0x0473",
                "Touch Func. in Shooting",
                [[0, "Touch Focus"], [1, "Off"]],
                {"values": [0, 1]},
                tab="Touch Panel Settings",
                group="Touch Panel Settings > Shooting Screen",
            ),
            _setting(
                "global:0x04b7",
                "Drive Mode / Continuous Shooting",
                [[0, "Continuous Shooting: Hi+"]],
                {"values": [0]},
                tab="",
                group="Drive Mode / Continuous Shooting",
                order=2,
            ),
        ],
        tabs=["Shooting", "Setup"],
    )

    pub, stats = L.layer(base, overlay)
    by = {s["key"]: s for s in pub["settings"]}
    assert stats["promoted"] == 2
    assert stats["preserved_placement"] == 2
    assert len(stats["preserved_names"]) == 1 and stats["preserved_names"][0]["key"] == "global:0x04b7"

    touch = by["global:0x0473"]
    assert touch["tab"] == "Setup"
    assert touch["group"] == "Touch Operation"
    assert touch["row"] == ["Shooting Screen", "Touch Func. in Shooting"]
    assert touch["row_menus"] == ["Still", "Movie"]
    assert touch["proved"] == {"values": [0, 1]}

    cont = by["global:0x04b7"]
    assert cont["name"] == "Drive Mode Cont. Shooting"
    assert cont["tab"] == "Shooting"
    assert cont["group"] == "Drive Mode"
    assert cont["row"] == ["Drive Mode"]
    assert cont["row_icons"] == ["Still"]


def test_empty_sampled_picker_stub_not_promoted_but_range_field_is_promoted():
    base = _doc(
        [
            _setting(
                "global:0x0419",
                "Custom Key (Still): AF-ON Button",
                [[10, "Image Quality Settings"], [29, "Aspect Ratio"]],
                {"values": [10, 29], "evidence_tier": "unverified"},
            ),
            _setting(
                "set:0x0142@288",
                "Aperture (F-number)",
                [],
                {"values": [], "evidence_tier": "unverified"},
                range=[0, 32767],
                order=2,
            ),
        ],
        provenance={"evidence_tier": "unverified"},
    )
    overlay = _doc([
        _setting(
            "global:0x0419",
            "Custom Key (Still): AF-ON Button",
            [],
            {"sampled": {"linear": None}},
            tab="",
        ),
        _setting(
            "set:0x0142@288",
            "Aperture (F-number)",
            [],
            {"sampled": {"linear": None}},
            tab="Shooting",
            range=[0, 32767],
            order=2,
        ),
        _setting(
            "global:0x044e[9]",
            "Fn Menu Settings / Movie Lower / 4",
            [],
            {"sampled": {"linear": None}},
            tab="",
            order=3,
        ),
    ])

    pub, stats = L.layer(base, overlay)
    by = {s["key"]: s for s in pub["settings"]}
    assert stats["promoted"] == 1
    assert stats["added"] == 0
    assert stats["skipped_empty_sampled"] == ["global:0x0419", "global:0x044e[9]"]

    assert by["global:0x0419"]["proved"]["evidence_tier"] == "unverified"
    assert by["global:0x0419"]["values"] == [[10, "Image Quality Settings"], [29, "Aspect Ratio"]]
    assert by["set:0x0142@288"]["proved"] == {"sampled": {"linear": None}}
    assert "global:0x044e[9]" not in by


def test_hand_label_and_value_fixes_applied_to_base_and_overlay(tmp_path, monkeypatch):
    cam_path = tmp_path / "camera_ILCE-TEST_fw1.00.json"
    cam_path.write_text(
        json.dumps({"model": "ILCE-TEST", "section_counts": [100, 50], "tab_colors": {"Shooting": [214, 69, 80]}}),
        encoding="utf-8",
    )
    monkeypatch.setattr(definitions, "camera_file", lambda _k: cam_path)

    table_data = hand_tables.empty()
    table_data["LABEL_FIXES"] = {"ISO50": "ISO 50"}
    table_data["VALUE_FIXES"] = {("global:0x0012", 1): "JPEG Fine"}
    table_data["SETTING_OVERRIDES"] = {
        "global:0x032d": {"name": "ISO", "tab": "Shooting", "group": "Exposure"},
        "global:0x0099": {"name": "Draft ISO", "tab": "Shooting", "group": "Should Not Change"},
    }
    fake_tables = hand_tables.Tables(**table_data, HAND_EVIDENCE=None)
    monkeypatch.setattr(hand_tables, "load", lambda _k, evidence=True: fake_tables)

    base = _doc(
        [
            _setting("global:0x032d", "ISO", [[2, "ISO50"], [3, "ISO 100"]], {"values": [2, 3]}),
            _setting(
                "global:0x0012",
                "File Format",
                [[0, "RAW"], [1, "JPEG"]],
                {"values": [0, 1]},
                order=2,
            ),
            _setting(
                "global:0x0099",
                "Draft ISO",
                [[2, "ISO50"]],
                {"values": [2], "evidence_tier": "unverified"},
                order=3,
            ),
        ],
        provenance={"evidence_tier": "mixed"},
    )
    overlay = _doc([
        _setting("global:0x0012", "File Format", [[1, "JPEG"], [2, "ISO50"]], {"values": [1, 2]}, order=2),
    ])

    pub, stats = L.layer(base, overlay)
    by = {s["key"]: s for s in pub["settings"]}
    assert stats["label_diffs"] == []
    assert stats["label_fixes_applied"] == 3
    assert by["global:0x032d"]["values"] == [[2, "ISO 50"], [3, "ISO 100"]]
    assert by["global:0x032d"]["group"] == "Exposure"
    assert by["global:0x0012"]["values"] == [[0, "RAW"], [1, "JPEG Fine"], [2, "ISO 50"]]
    assert by["global:0x0099"]["values"] == [[2, "ISO50"]]
    assert by["global:0x0099"]["group"] == "Image Quality/Rec"


def test_hand_grey_rules_applied_only_to_proved_targets_and_blockers(tmp_path, monkeypatch):
    cam_path = tmp_path / "camera_ILCE-TEST_fw1.00.json"
    cam_path.write_text(
        json.dumps({"model": "ILCE-TEST", "section_counts": [100, 50], "tab_colors": {"Shooting": [214, 69, 80]}}),
        encoding="utf-8",
    )
    monkeypatch.setattr(definitions, "camera_file", lambda _k: cam_path)

    table_data = hand_tables.empty()
    proved_rule = {"record": 0x0053, "name": "Picture Profile", "values": [1], "unlock": 0, "unlock_label": "Off"}
    unproved_rule = {"record": 0x048f, "name": "Rec. Media", "values": [1], "unlock": 0, "unlock_label": "On"}
    table_data["GREY_RULES"] = {
        "global:0x036a": {"name": "Creative Look", "inactive_when": proved_rule},
        "global:0x027f": {"name": "Long Exposure NR", "inactive_when": None},
        "global:0x0280": {"name": "BlockedByDraft", "inactive_when": unproved_rule},
        "global:0x0490": {"name": "Draft Target", "inactive_when": proved_rule},
    }
    fake_tables = hand_tables.Tables(**table_data, HAND_EVIDENCE=None)
    monkeypatch.setattr(hand_tables, "load", lambda _k, evidence=True: fake_tables)

    base = _doc(
        [
            _setting("global:0x0053", "Picture Profile", [[0, "Off"], [1, "PP1"]], {"values": [0, 1]}),
            _setting("global:0x036a", "Creative Look", [[0, "ST"]], {"values": [0]}, order=2),
            _setting(
                "global:0x027f",
                "Long Exposure NR",
                [[0, "On"], [1, "Off"]],
                {"values": [0, 1]},
                order=3,
                inactive_when=proved_rule,
            ),
            _setting("global:0x0280", "BlockedByDraft", [[0, "On"]], {"values": [0]}, order=4),
            _setting(
                "global:0x048f",
                "Rec. Media",
                [[0, "On"], [1, "Off"]],
                {"values": [0, 1], "evidence_tier": "unverified"},
                order=5,
            ),
            _setting(
                "global:0x0490",
                "Draft Target",
                [[0, "Auto"]],
                {"values": [0], "evidence_tier": "unverified"},
                order=6,
            ),
        ],
        provenance={"evidence_tier": "mixed"},
    )
    pub, stats = L.layer(base, base)
    by = {s["key"]: s for s in pub["settings"]}
    assert stats["grey_rules_applied"] == 2
    assert by["global:0x036a"]["inactive_when"] == proved_rule
    assert "inactive_when" not in by["global:0x027f"]
    assert "inactive_when" not in by["global:0x0280"]
    assert "inactive_when" not in by["global:0x0490"]
    skipped = {(e["key"], e["reason"]) for e in stats["skipped_unverified_grey_rules"]}
    assert skipped == {
        ("global:0x0280", "blocker missing or unverified"),
        ("global:0x0490", "target is unverified"),
    }


def test_cli_refresh_hand_fixes_without_overlay(tmp_path, monkeypatch, capsys):
    cam_path = tmp_path / "camera_ILCE-TEST_fw1.00.json"
    cam_path.write_text(
        json.dumps({"model": "ILCE-TEST", "section_counts": [100, 50], "tab_colors": {"Shooting": [214, 69, 80]}}),
        encoding="utf-8",
    )
    monkeypatch.setattr(definitions, "camera_file", lambda _k: cam_path)
    table_data = hand_tables.empty()
    rule = {"record": 0x0053, "name": "Picture Profile", "values": [1], "unlock": 0, "unlock_label": "Off"}
    table_data["GREY_RULES"] = {"global:0x036a": {"name": "Creative Look", "inactive_when": rule}}
    monkeypatch.setattr(hand_tables, "load", lambda _k, evidence=True: hand_tables.Tables(**table_data, HAND_EVIDENCE=None))

    base = _doc([
        _setting("global:0x0053", "Picture Profile", [[0, "Off"], [1, "PP1"]], {"values": [0, 1]}),
        _setting("global:0x036a", "Creative Look", [[0, "ST"]], {"values": [0]}, order=2),
    ])
    base_p = tmp_path / "base.json"
    base_p.write_text(json.dumps(base), encoding="utf-8")

    assert L.main(["--base", str(base_p), "--refresh-hand-fixes", "--write"]) == 0
    out = capsys.readouterr().out
    assert "grey_rules=1" in out
    written = json.loads(base_p.read_text(encoding="utf-8"))
    assert written["settings"][1]["inactive_when"] == rule


def test_layer_applies_all_setting_overrides_and_syncs_atomic_grey_rules_and_refresh_json(tmp_path, monkeypatch, capsys):
    cam_path = tmp_path / "camera_ILCE-TEST_fw1.00.json"
    cam_path.write_text(
        json.dumps({"model": "ILCE-TEST", "section_counts": [100, 50], "tab_colors": {"Shooting": [214, 69, 80]}}),
        encoding="utf-8",
    )
    monkeypatch.setattr(definitions, "camera_file", lambda _k: cam_path)

    table_data = hand_tables.empty()
    table_data["SETTING_OVERRIDES"] = {
        "global:0x0053": {
            "name": "Picture Profile Fixed",
            "tab": "Setup",
            "group": "Color",
            "range": [0, 10],
            "unit": "step",
            "modes": "still image",
            "note": "Public override note",
        }
    }
    proved_rule = {"record": 0x0053, "name": "Picture Profile Fixed", "values": [1], "unlock": 0, "unlock_label": "Off"}
    draft_rule = {"record": 0x048f, "name": "Rec. Media", "values": [1], "unlock": 0, "unlock_label": "On"}
    table_data["GREY_RULES"] = {
        "global:0x036a": {
            "name": "Creative Look",
            "grey_in": ["Movie"],
            "inactive_rules": [
                {"all": [proved_rule, draft_rule]},
            ],
        },
        "global:0x0280": {"name": "BlockedByDraft", "inactive_when": proved_rule},
    }
    monkeypatch.setattr(hand_tables, "load", lambda _k, evidence=True: hand_tables.Tables(**table_data, HAND_EVIDENCE=None))

    base = _doc(
        [
            _setting("global:0x0053", "Picture Profile", [[0, "Off"], [1, "PP1"]], {"values": [0, 1]}),
            _setting("global:0x036a", "Creative Look", [[0, "ST"]], {"values": [0]}, order=2, grey_in=["Movie"]),
            _setting("global:0x0280", "BlockedByDraft", [[0, "On"]], {"values": [0]}, order=3, grey_in=["S&Q"]),
            _setting("global:0x048f", "Rec. Media", [[0, "On"], [1, "Off"]], {"values": [0, 1], "evidence_tier": "unverified"}, order=4),
        ],
        provenance={"evidence_tier": "mixed"},
        tabs=["Shooting", "Setup"],
    )
    pub, stats = L.layer(base, base, refresh_only=True)
    by = {s["key"]: s for s in pub["settings"]}
    pp = by["global:0x0053"]
    assert pp["name"] == "Picture Profile Fixed"
    assert pp["tab"] == "Setup" and pp["group"] == "Color"
    assert pp["range"] == [0, 10] and pp["unit"] == "step" and pp["modes"] == "still image" and pp["note"] == "Public override note"
    assert stats["merged"] == 0 and stats["kept_base"] == 4
    # global:0x036a had mixed proved+draft blockers -> ALL fields of its GREY_RULES fix are skipped atomically, stale grey_in removed
    assert "inactive_rules" not in by["global:0x036a"] and "grey_in" not in by["global:0x036a"]
    # global:0x0280 had stale grey_in not in GREY_RULES -> stripped
    assert "grey_in" not in by["global:0x0280"]
    assert by["global:0x0280"]["inactive_when"] == proved_rule

    # Missing blocker record in GREY_RULES raises ValueError
    table_bad = hand_tables.empty()
    table_bad["GREY_RULES"] = {
        "global:0x0280": {"name": "GhostBlocker", "inactive_when": {"record": 0x9999, "name": "Ghost", "values": [1], "unlock": 0, "unlock_label": "Off"}},
    }
    monkeypatch.setattr(hand_tables, "load", lambda _k, evidence=True: hand_tables.Tables(**table_bad, HAND_EVIDENCE=None))
    with pytest.raises(ValueError, match="missing blocker record"):
        L.layer(base, base, refresh_only=True)

    # CLI --refresh-hand-fixes --json outputs clean JSON on stdout with merged == 0
    monkeypatch.setattr(hand_tables, "load", lambda _k, evidence=True: hand_tables.Tables(**table_data, HAND_EVIDENCE=None))
    monkeypatch.setattr(L.fromdata, "from_data", lambda d, rebuild=False: (print("noisy fromdata") or d))
    base_p = tmp_path / "base_json.json"
    base_p.write_text(json.dumps(base), encoding="utf-8")
    capsys.readouterr()
    assert L.main(["--base", str(base_p), "--refresh-hand-fixes", "--json"]) == 0
    captured = capsys.readouterr()
    parsed = json.loads(captured.out)
    assert parsed["merged"] == 0 and parsed["kept_base"] == parsed["total"]
    assert "noisy fromdata" in captured.err


def test_layer_adapts_option_tree_for_subset_values():
    """Subset overlay values prune absent codes from `option_tree`, collapse 1-item branches, and clear invalid trees."""
    full_vals = [
        [0, "Wide"], [1, "Zone"], [2, "Center Fix"],
        [3, "Spot: S"], [4, "Spot: M"], [5, "Spot: L"], [14, "Spot: XL"], [15, "Spot: XS"],
        [6, "Expand Spot"], [16, "Custom 1"], [17, "Custom 2"], [18, "Custom 3"],
        [7, "Tracking: Wide"], [8, "Tracking: Zone"], [9, "Tracking: Center Fix"],
        [10, "Tracking: Spot S"], [11, "Tracking: Spot M"], [12, "Tracking: Spot L"],
        [19, "Tracking: Spot XL"], [20, "Tracking: Spot XS"], [13, "Tracking: Expand Spot"],
        [21, "Tracking: Custom 1"], [22, "Tracking: Custom 2"], [23, "Tracking: Custom 3"],
    ]
    full_tree = [
        {"label": "Wide", "value": 0},
        {"label": "Zone", "value": 1},
        {"label": "Center Fix", "value": 2},
        {"label": "Spot", "options": [[3, "S"], [4, "M"], [5, "L"], [14, "XL"], [15, "XS"]]},
        {"label": "Expand Spot", "value": 6},
        {"label": "Custom", "options": [[16, "Custom 1"], [17, "Custom 2"], [18, "Custom 3"]]},
        {"label": "Tracking", "options": [
            [7, "Wide"], [8, "Zone"], [9, "Center Fix"],
            [10, "Spot S"], [11, "Spot M"], [12, "Spot L"], [19, "Spot XL"], [20, "Spot XS"],
            [13, "Expand Spot"], [21, "Custom 1"], [22, "Custom 2"], [23, "Custom 3"],
        ]},
    ]
    subset_vals = [[v, lab] for v, lab in full_vals if v not in (15, 20)]

    base = _doc(
        [
            _setting(
                "global:0x121e", "Focus Area (0x121e)", full_vals,
                {"values": [v for v, _ in full_vals], "evidence_tier": "unverified"},
                row=["Focus Area"], row_at=[1], screen=True, option_tree=full_tree,
            ),
            _setting(
                "global:0x1220", "Collapse Node",
                [[1, "A"], [2, "B"], [3, "C"], [4, "D"]] + [[i, f"N{i}"] for i in range(5, 22)],
                {"values": [1, 2, 3, 4, *range(5, 22)], "evidence_tier": "unverified"},
                order=2,
                option_tree=[{"label": "Pair", "options": [[1, "A"], [2, "B"]]}, {"label": "Two", "options": [[3, "C"], [4, "D"]]}]
                + [{"label": f"N{i}", "value": i} for i in range(5, 22)],
            ),
            _setting(
                "global:0x1222", "Invalid After Prune",
                [[1, "A"], [2, "B"]] + [[i, f"V{i}"] for i in range(3, 22)],
                {"values": [1, 2, *range(3, 22)], "evidence_tier": "unverified"},
                order=3, screen=True,
                option_tree=[{"label": "Only", "options": [[1, "A"], [2, "B"]]}] + [{"label": f"V{i}", "value": i} for i in range(3, 22)],
            ),
        ],
        provenance={"evidence_tier": "unverified"},
    )
    overlay = _doc(
        [
            _setting("global:0x121e", "Focus Area (0x121e)", subset_vals, {"values": [v for v, _ in subset_vals]}),
            _setting(
                "global:0x1220", "Collapse Node",
                [[1, "A"], [3, "C"], [4, "D"]] + [[i, f"N{i}"] for i in range(5, 22)],
                {"values": [1, 3, 4, *range(5, 22)]}, order=2,
            ),
            _setting(
                "global:0x1222", "Invalid After Prune",
                [[1, "A"]] + [[i, f"V{i}"] for i in range(3, 22)],
                {"values": [1, *range(3, 22)]}, order=3,
            ),
        ],
    )
    pub, _ = L.layer(base, overlay, apply_hand_fixes=False)
    by = {s["key"]: s for s in pub["settings"]}

    assert by["global:0x121e"].get("screen") is True
    tree = menu_rows.option_tree(by["global:0x121e"])
    assert tree is not None and len(tree) == 7
    spot_node = next(n for n in tree if n["label"] == "Spot")
    trk_node = next(n for n in tree if n["label"] == "Tracking")
    assert len(spot_node["options"]) == 4 and len(trk_node["options"]) == 11

    collapsed = menu_rows.option_tree(by["global:0x1220"])
    assert collapsed[:2] == [{"label": "Pair", "value": 1}, {"label": "Two", "options": [[3, "C"], [4, "D"]]}]

    assert "option_tree" not in by["global:0x1222"]
    assert "screen" not in by["global:0x1222"]


def test_layer_preserves_menu_code_row_at_and_screens():
    """layer() preserves `menu_code` and matching-row `row_at[0]`/`row_icons`, and keeps `Focus Area` screens intact."""
    fa_vals = [[0, "Wide"], [1, "Zone"], [2, "Spot: M"]]
    base = _doc(
        [
            _setting(
                "global:0x121e", "Focus Area (0x121e)", fa_vals,
                {"values": [0, 1, 2], "evidence_tier": "unverified"},
                tab="Focus", group="Focus Area", order=1,
                row=["Focus Area"], row_at=[14], row_icons=["Still"], screen=True, menu_code=0x0351,
            ),
            _setting(
                "global:0x1220", "Focus Area pane row", [[0, "A"], [1, "B"]],
                {"values": [0, 1], "evidence_tier": "unverified"},
                tab="Focus", group="Focus Area", order=2,
                row=["Focus Area", "Zone"], pane="Zone",
            ),
        ],
        tabs=["Shooting", "Focus"],
        provenance={"evidence_tier": "unverified"},
    )
    overlay = _doc(
        [
            _setting(
                "global:0x121e", "Focus Area (0x121e)", fa_vals,
                {"values": [0, 1, 2]},
                tab="Focus", group="Focus Area", order=1,
                row=["Focus Area"], row_at=[3],
            ),
        ],
        tabs=["Shooting", "Focus"],
    )
    pub, _ = L.layer(base, overlay, apply_hand_fixes=False)
    by = {s["key"]: s for s in pub["settings"]}
    fa = by["global:0x121e"]
    assert fa.get("screen") is True
    assert fa.get("menu_code") == 0x0351
    assert fa.get("row_at") == [14]
    assert fa.get("row_icons") == ["Still"]


def test_one_short_promotion_held_back_unless_unproved_state_reason(tmp_path, monkeypatch):
    cam_path = tmp_path / "camera_ILCE-TEST_fw1.00.json"
    cam_path.write_text(
        json.dumps({"model": "ILCE-TEST", "section_counts": [100, 50], "tab_colors": {"Shooting": [214, 69, 80]}}),
        encoding="utf-8",
    )
    monkeypatch.setattr(definitions, "camera_file", lambda _k: cam_path)

    base = _doc(
        [
            _setting(
                "global:0x048d", "Auto Power OFF Temp.", [[0, "Standard"], [1, "High"]],
                {"values": [0, 1], "evidence_tier": "unverified"},
                order=1,
            ),
            _setting(
                "global:0x048e", "Full Toggle", [[0, "Off"], [1, "On"]],
                {"values": [0, 1], "evidence_tier": "unverified"},
                order=2,
            ),
        ],
        provenance={"evidence_tier": "unverified"},
    )
    overlay = _doc([
        _setting("global:0x048d", "Auto Power OFF Temp.", [[0, "Standard"]], {"values": [0]}, order=1),
        _setting("global:0x048e", "Full Toggle", [[0, "Off"], [1, "On"]], {"values": [0, 1]}, order=2),
    ])

    empty_tbl = hand_tables.Tables(**hand_tables.empty(), HAND_EVIDENCE=None)
    monkeypatch.setattr(hand_tables, "load", lambda _k, evidence=True: empty_tbl)
    pub, stats = L.layer(base, overlay)
    by = {s["key"]: s for s in pub["settings"]}
    assert stats["skipped_one_short"] == ["global:0x048d"]
    assert stats["promoted"] == 1
    assert by["global:0x048d"]["proved"]["evidence_tier"] == "unverified"
    assert by["global:0x048e"]["proved"] == {"values": [0, 1]}

    reason_data = hand_tables.empty()
    reason_data["UNPROVED"] = {"global:0x048d": ("state", "Auto Power OFF Temp.", "High requires confirmation.")}
    monkeypatch.setattr(hand_tables, "load", lambda _k, evidence=True: hand_tables.Tables(**reason_data, HAND_EVIDENCE=None))
    pub2, stats2 = L.layer(base, overlay)
    by2 = {s["key"]: s for s in pub2["settings"]}
    assert stats2["skipped_one_short"] == []
    assert stats2["promoted"] == 2
    assert by2["global:0x048d"]["proved"] == {"values": [0]}
    assert by2["global:0x048d"]["unproved_reason"] == {"kind": "state", "why": "High requires confirmation."}


def test_firmware_base_grey_rules_preserved_across_mixed_transition(tmp_path, monkeypatch):
    cam_doc = {
        "model": "ILCE-TEST",
        "section_counts": [100, 50],
        "tab_colors": {"Shooting": [214, 69, 80]},
        "live_mode": {"key": "global:0x13bf", "modes": {"0": "Stills", "1": "Movie", "2": "S&Q"}},
        "menus": [
            {"name": "Still", "modes": ["Stills"]},
            {"name": "Movie", "modes": ["Movie"]},
            {"name": "S&Q", "modes": ["S&Q"]},
        ],
    }
    cam_path = tmp_path / "camera_ILCE-TEST_fw1.00.json"
    cam_path.write_text(json.dumps(cam_doc), encoding="utf-8")
    monkeypatch.setattr(definitions, "camera_file", lambda _k: cam_path)
    monkeypatch.setattr(hand_tables, "load", lambda _k, evidence=True: hand_tables.Tables(**hand_tables.empty(), HAND_EVIDENCE=None))

    blocker_rule = {"record": 0x0500, "name": "Draft Blocker", "values": [0], "unlock": 1, "unlock_label": "On"}
    opt_rule = [{"option_values": [1], "all": [blocker_rule]}]

    base = _doc(
        [
            _setting(
                "global:0x0500", "Draft Blocker", [[0, "Off"], [1, "On"]],
                {"values": [0, 1], "evidence_tier": "unverified"},
                order=1,
            ),
            _setting(
                "global:0x0501", "Promoted Target", [[0, "A"], [1, "B"]],
                {"values": [0, 1], "evidence_tier": "unverified"},
                order=2,
                row=["Promoted Target"], row_at=[0], row_menus=["Movie", "S&Q"],
                inactive_when=blocker_rule, grey_in=["S&Q"], option_inactive=opt_rule,
            ),
            _setting(
                "global:0x0502", "Still Unverified", [[0, "Off"], [1, "On"]],
                {"values": [0, 1], "evidence_tier": "unverified"},
                order=3,
                row=["Still Unverified"], row_at=[1], row_menus=["Movie", "S&Q"],
                inactive_when=blocker_rule, grey_in=["S&Q"],
            ),
            _setting(
                "global:0x0503", "Narrowed Menu Target", [[0, "Off"], [1, "On"]],
                {"values": [0, 1], "evidence_tier": "unverified"},
                order=4,
                grey_in=["S&Q"],
            ),
        ],
        provenance={"evidence_tier": "unverified"},
    )
    base["camera"]["live_mode"] = copy.deepcopy(cam_doc["live_mode"])
    base["camera"]["menus"] = copy.deepcopy(cam_doc["menus"])
    overlay = _doc([
        _setting("global:0x0501", "Promoted Target", [[0, "A"], [1, "B"]], {"values": [0, 1]}, order=2),
        _setting(
            "global:0x0503", "Narrowed Menu Target", [[0, "Off"], [1, "On"]], {"values": [0, 1]},
            order=4, row=["Narrowed Menu Target"], row_at=[2], row_menus=["Still"],
        ),
    ])
    pub, _ = L.layer(base, overlay)
    by = {s["key"]: s for s in pub["settings"]}

    assert pub["provenance"]["evidence_tier"] == "mixed"
    assert by["global:0x0501"]["inactive_when"] == blocker_rule
    assert by["global:0x0501"]["grey_in"] == ["S&Q"]
    assert by["global:0x0501"]["option_inactive"] == opt_rule
    assert by["global:0x0502"]["inactive_when"] == blocker_rule
    assert by["global:0x0502"]["grey_in"] == ["S&Q"]
    assert "grey_in" not in by["global:0x0503"]


def test_layer_and_from_data_preserve_base_menu_when_raw_ocr_menu_tree_exists(tmp_path, monkeypatch):
    from writer import fromdata

    cam = "ILCE-TEST_fw1.00"
    cam_path = tmp_path / f"camera_{cam}.json"
    cam_path.write_text(
        json.dumps({
            "model": "ILCE-TEST",
            "section_counts": [100, 50],
            "tab_colors": {"Shooting": [214, 69, 80]},
            "live_mode": {"key": "global:0x13bf", "modes": {"0": "Stills", "1": "Movie"}},
        }),
        encoding="utf-8",
    )
    tree_path = tmp_path / f"menu_tree_{cam}.json"
    tree_path.write_text(
        json.dumps({
            "model": "ILCE-TEST",
            "firmware": "1.00",
            "source": "raw ocr",
            "tabs": [{
                "tab": "Shooting",
                "pages": [{
                    "page": "1/1",
                    "group": "Image Quality/Rec",
                    "rows": [
                        {"label": "RAW+J Save lmage", "state": "walked", "why": "", "kind": "dialog"},
                        {"label": "FTP Transter", "state": "walked", "why": "", "kind": "dialog"},
                        {"label": "A Language", "state": "walked", "why": "", "kind": "dialog"},
                    ],
                }],
            }],
        }),
        encoding="utf-8",
    )
    monkeypatch.setattr(definitions, "camera_file", lambda _k: cam_path)
    monkeypatch.setattr(definitions, "menu_tree_file", lambda _k: tree_path)
    monkeypatch.setattr(definitions, "SHIPPED", tmp_path / "shipped_none")
    monkeypatch.setattr(
        hand_tables,
        "load",
        lambda _k, evidence=True: hand_tables.Tables(**hand_tables.empty(), HAND_EVIDENCE=None),
    )

    clean_menu = [
        {"tab": "Shooting", "group": "Image Quality/Rec", "label": "RAW+J Save Image", "order": 1},
        {"tab": "Shooting", "group": "Image Quality/Rec", "label": "File Format", "order": 2},
    ]
    base = _doc(
        [
            _setting(
                "global:0x0010",
                "RAW+J Save Image",
                [[0, "Off"], [1, "On"]],
                {"values": [0, 1], "evidence_tier": "unverified"},
                order=1,
                row=["RAW+J Save Image"],
                row_at=[0],
            ),
            _setting(
                "global:0x0011",
                "File Format",
                [[0, "JPEG"], [1, "RAW"]],
                {"values": [0, 1], "evidence_tier": "unverified"},
                order=2,
                row=["File Format"],
                row_at=[1],
            ),
        ],
        provenance={"evidence_tier": "unverified"},
    )
    base["menu"] = copy.deepcopy(clean_menu)
    overlay = _doc([
        _setting(
            "global:0x0010",
            "RAW+J Save Image",
            [[0, "Off"], [1, "On"]],
            {"values": [0, 1]},
            order=1,
            row=["RAW+J Save Image"],
            row_at=[0],
        ),
    ])

    base_p = tmp_path / f"{cam}.json"
    ov_p = tmp_path / "ov.json"
    base_p.write_text(json.dumps(base), encoding="utf-8")
    ov_p.write_text(json.dumps(overlay), encoding="utf-8")
    ev_p = definitions.evidence_path(base_p)
    ev_p.write_text(
        json.dumps({
            "$comment": "test private evidence",
            "evidence_format": definitions.EVIDENCE_FORMAT,
            "model": "ILCE-TEST",
            "firmware": "1.00",
            "layouts": {},
            "settings": {
                "global:0x0010": {
                    "proved": {
                        "values": [0, 1],
                        "menu": ["Shooting > Image Quality/Rec > RAW+J Save Image"],
                    }
                }
            },
        }),
        encoding="utf-8",
    )

    assert L.main(["--base", str(base_p), "--overlay", str(ov_p), "--write"]) == 0
    written_pub = json.loads(base_p.read_text(encoding="utf-8"))
    assert written_pub["menu"] == clean_menu

    whole = definitions.load(base_p)
    whole_by = {s["key"]: s for s in whole["settings"]}
    assert "menu" in whole_by["global:0x0010"]["proved"]
    assert fromdata.places_rebuilt(whole) is False
    assert fromdata.places_as_read(whole) == fromdata.DRAFT_MENU

    rebuilt = fromdata.from_data(copy.deepcopy(whole))
    assert rebuilt["menu"] == clean_menu
    rebuilt_by = {s["key"]: s for s in rebuilt["settings"]}
    for key, row, row_at, order in (
        ("global:0x0010", ["RAW+J Save Image"], [0], 1),
        ("global:0x0011", ["File Format"], [1], 2),
    ):
        assert rebuilt_by[key]["row"] == row
        assert rebuilt_by[key]["row_at"] == row_at
        assert rebuilt_by[key]["order"] == order
    dumped = json.dumps(rebuilt)
    for bad in ("lmage", "Transter", "A Language"):
        assert bad not in dumped


def test_layer_preserves_ilce1_split_mode_rows_names_and_skips_draft_vsv():
    base_path = definitions.ROOT / "editor" / "definitions" / "ILCE-1_fw4.00.json"
    base = json.loads(base_path.read_text(encoding="utf-8"))
    ov_settings = []
    for key, name, tab, group, rpath, vals in (
        ("global:0x0328", "Aspect Marker", "Shooting", "Marker Display", ["Aspect Marker"], [[0, "Off"], [1, "4:3"], [2, "16:9"]]),
        ("global:0x02fb", "SteadyShot", "Shooting", "Image Stabilization", ["SteadyShot"], [[0, "Off"], [1, "Active"], [2, "Standard"]]),
        ("global:0x03bb", "Initial Focus Mag.", "Focus", "Focus Assistant", ["Initial Focus Mag."], [[0, "x1.0"], [1, "x4.0"]]),
        ("global:0x02ae", "Exposure Mode", "Shooting", "Shooting Mode", ["Exposure Mode"], [[0, "Program Auto"], [1, "Manual Exposure"]]),
        ("global:0x0496", "4K Output Set.(HDMI Only)", "Setup", "External Output", ["HDMI Output Settings", "4K Output Set.(HDMI Only)"],
         [[0, "60p 10bit"], [1, "50p 10bit"], [2, "30p 10bit"], [3, "25p 10bit"], [4, "24p 10bit"]]),
    ):
        ov_settings.append({
            "key": key,
            "area": "global",
            "id": int(key.split(":")[1], 16),
            "name": name,
            "tab": tab,
            "group": group,
            "order": 1,
            "row": rpath,
            "row_at": [10],
            "row_menus": ["Still", "Movie", "S&Q"],
            "values": vals,
            "proved": {"values": [v for v, _ in vals]},
            "in_sets": key != "global:0x0496",
            "scalar": True,
            "size": 1,
            "count": 1,
            "modes": "",
        })
    # Pretend base still carries an unverified video_system_values on 0x0496 to ensure it is not promoted.
    for s in base["settings"]:
        if s["key"] == "global:0x0496":
            s["video_system_values"] = {"NTSC": [0, 2, 4], "PAL": [1, 3]}
    overlay = copy.deepcopy(base)
    overlay.pop("provenance", None)
    overlay["settings"] = ov_settings

    pub, _stats = L.layer(base, overlay, quiet=True)
    by = {s["key"]: s for s in pub["settings"]}

    assert by["global:0x1472"]["row_menus"] == ["Still"]
    assert by["global:0x0328"]["row_menus"] == ["Movie", "S&Q"]
    assert by["global:0x0328"]["row_places"] == {
        "Movie": {"row": ["Aspect Marker"], "row_at": [68]},
        "S&Q": {"row": ["Aspect Marker"], "row_at": [68]},
    }
    assert by["global:0x02f9"]["row_menus"] == ["Still"]
    assert by["global:0x02fb"]["row_menus"] == ["Movie", "S&Q"]
    assert by["global:0x03bb"]["name"] == "Initial Focus Mag. (Movie)"
    assert by["global:0x02ae"]["name"] == "Exposure Mode (Movie)"
    assert "video_system_values" not in by["global:0x0496"]

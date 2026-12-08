"""Unit tests for kit/provers/disp_run.py and checklist radio_parent_label."""
import sys
from pathlib import Path

KIT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(KIT))
sys.path.insert(1, str(KIT / "provers"))

import disp_run  # noqa: E402
from proving import checklists  # noqa: E402


def test_find_disp_slots_supports_dict_and_list_models():
    pages = [
        {"key": "p1", "page": "1/61", "breadcrumb": ["Shooting", "Image Quality"], "rows": [{"slot": 1, "label": "File Format"}]},
        {
            "key": "p48",
            "page": "48/61",
            "breadcrumb": ["Setup", "Operation Customize"],
            "rows": [
                {"slot": 4, "label": "Different Set for Still/Mv"},
                {"slot": 5, "label": "DISP (Screen Display)"},
                {"slot": 6, "label": "DISP (Screen Display)"},
            ],
        },
    ]
    from_list = disp_run.find_disp_slots(pages)
    assert len(from_list) == 2
    assert from_list[0]["slot"] == 0 and from_list[0]["row_slot"] == 5 and from_list[0]["down_on_page"] == 0
    assert from_list[1]["slot"] == 1 and from_list[1]["row_slot"] == 6 and from_list[1]["down_on_page"] == 1

    model_dict = {p["key"]: p for p in pages}
    assert disp_run.find_disp_slots(model_dict) == from_list

    # Variant spelling used by a1 II
    a1ii = [{"key": "p3", "page": "3/50", "breadcrumb": ["Setup"], "rows": [{"slot": 2, "label": "DISP (Screen Disp) Set"}]}]
    assert [s["label"] for s in disp_run.find_disp_slots(a1ii)] == ["DISP (Screen Disp) Set"]


def test_normalize_disp_label():
    assert disp_run.normalize_disp_label("  Display   All   Info . ") == "Display All Info."
    assert disp_run.normalize_disp_label("☑ Histogram") == "Histogram"
    assert disp_run.normalize_disp_label("Exposure : TimeOut") == "Exposure: TimeOut"
    assert disp_run.normalize_disp_label("[]  Custom 1 ") == "Custom 1"
    assert disp_run.normalize_disp_label("/ Custom 1") == "Custom 1"
    assert disp_run.normalize_disp_label("o Exposure: On") == "Exposure: On"


def test_radio_parent_label_and_build_radio_parents():
    labels = ["Display All Info.", "Histogram&Level", "Exposure: On", "Exposure: TimeOut", "", "Custom 2"]
    radio_idx = {2, 3}
    assert checklists.radio_parent_label(labels, 0, radio_idx) is None
    assert checklists.radio_parent_label(labels, 1, radio_idx) is None
    assert checklists.radio_parent_label(labels, 2, radio_idx) == "Histogram&Level"
    assert checklists.radio_parent_label(labels, 3, radio_idx) == "Histogram&Level"
    assert checklists.radio_parent_label(labels, 5, radio_idx) is None

    items = [
        {"index": 0, "kind": "checkbox", "label": "Display All Info."},
        {"index": 1, "kind": "checkbox", "label": " Histogram&Level"},
        {"index": 2, "kind": "radio", "label": "Exposure : On"},
        {"index": 3, "kind": "radio", "label": "Exposure: TimeOut"},
        {"index": 4, "kind": "sub_button", "label": None},
        {"index": 5, "kind": "checkbox", "label": "Custom 2"},
    ]
    parents = disp_run.build_radio_parents(items)
    assert parents == {2: "Histogram&Level", 3: "Histogram&Level"}
    assert 0 not in parents
    assert 4 not in parents
    assert 5 not in parents


def test_plan_sole_modes_orders_unticked_first_and_display_all_info_last():
    labels = {
        0: "Display All Info.",
        1: "No Disp. Info.",
        2: "Histogram",
        3: "Level",
        4: "For Viewfinder",
    }
    ticked = {0, 3}
    order = disp_run.plan_sole_modes([0, 1, 2, 3, 4], labels=labels, initial_ticked=ticked)
    # Unticked non-Display-All: 1, 2, 4; then ticked non-Display-All: 3; Display All Info. (0) very last
    assert order == [1, 2, 4, 3, 0]
    assert order[-1] == 0

    # Without initial_ticked, Display All Info. still goes last while preserving relative order
    assert disp_run.plan_sole_modes([0, 1, 2], labels=labels) == [1, 2, 0]
    # Without labels, preserves input order
    assert disp_run.plan_sole_modes([2, 0, 1]) == [2, 0, 1]


def test_dispmode_adr21_gate_and_non_a1ii_record_resolution(tmp_path, monkeypatch):
    from types import SimpleNamespace
    import pytest
    import dispmode_run

    monkeypatch.setattr(dispmode_run.models, "current", lambda root: "ILCE-7M4_fw6.02")
    monkeypatch.setattr(dispmode_run, "Run", lambda name: SimpleNamespace(root=tmp_path, dir=tmp_path / name))
    with pytest.raises(SystemExit, match="--confirm-display-key"):
        dispmode_run.main(["--run", "kit2_disp_t"])

    assert dispmode_run._resolve_disp_record({"settings": []}, "ILCE-7M4") is None
    assert dispmode_run._resolve_disp_record({"settings": []}, "ILCE-1M2") == "global:0x04e5"
    assert dispmode_run._resolve_disp_record(
        {"settings": [{"key": "global:0x0abc", "name": "Monitor Display Mode", "note": "monitor"}]},
        "ILCE-7M4",
    ) == "global:0x0abc"

"""Unit tests for duplicate-named row disambiguation in kit/proving/jobs.py."""
import json
import sys
from pathlib import Path

KIT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(KIT))

from proving import base as Pbase, jobs as Pjobs  # noqa: E402


def _setup_map(tmp_path, monkeypatch, rows):
    map_path = tmp_path / "map_all.json"
    map_path.write_text(json.dumps({"rows": rows}), encoding="utf-8")
    scope_path = tmp_path / "scope.json"
    scope_path.write_text(json.dumps({"include": [], "exclude": {}}), encoding="utf-8")
    monkeypatch.setattr(Pbase, "PASS1", tmp_path)
    monkeypatch.setattr(Pbase, "MAP", map_path)
    monkeypatch.setattr(Pjobs, "reviewed_scope", lambda: scope_path)
    monkeypatch.setattr(Pjobs, "scope_rows", lambda sc, rws: ({" > ".join(r["path"]) for r in rws}, set(), set()))
    monkeypatch.setattr(Pjobs, "safety", type("S", (), {"path_refused": staticmethod(lambda *a, **k: None)})())


def test_unique_rows_keep_plain_keys_and_same_location_dedups(tmp_path, monkeypatch):
    rows = [
        {"path": ["Color Space"], "kind": "list", "tab": "Exposure/Color", "group": "6", "page": "20/61", "slot": 1,
         "options": [{"index": 0, "label": "sRGB"}, {"index": 1, "label": "AdobeRGB"}]},
        {"path": ["Color Space"], "kind": "list", "tab": "Exposure/Color", "group": "6", "page": "20/61", "slot": 1,
         "options": [{"index": 0, "label": "sRGB"}, {"index": 1, "label": "AdobeRGB"}]},
    ]
    _setup_map(tmp_path, monkeypatch, rows)
    got = Pjobs.jobs()
    assert len(got) == 1
    assert Pjobs.job_key(got[0]) == "Color Space"
    assert "job_key" not in got[0]


def test_duplicate_rows_across_locations_get_deterministic_disambiguated_keys(tmp_path, monkeypatch):
    rows = [
        {"path": ["DISP (Screen Display)", "Monitor"], "kind": "checklist",
         "tab": "Setup", "group": "3", "page": "48/61", "slot": 5,
         "options": [{"index": 0, "label": "Display All Info."}, {"index": 1, "label": "Histogram"}]},
        {"path": ["DISP (Screen Display)", "Monitor"], "kind": "checklist",
         "tab": "Setup", "group": "3", "page": "48/61", "slot": 6,
         "options": [{"index": 0, "label": "Display All Info."}, {"index": 1, "label": "Level"}]},
        {"path": ["JPEG/HEIF Switch"], "kind": "list",
         "tab": "Shooting", "group": "1", "page": "2/61", "slot": 2,
         "options": [{"index": 0, "label": "JPEG"}, {"index": 1, "label": "HEIF"}]},
        {"path": ["JPEG/HEIF Switch"], "kind": "list",
         "tab": "Playback", "group": "4", "page": "41/61", "slot": 1,
         "options": [{"index": 0, "label": "Still/Mv"}, {"index": 1, "label": "HEIF"}]},
    ]
    _setup_map(tmp_path, monkeypatch, rows)
    got = Pjobs.jobs({"DISP (Screen Display) > Monitor", "DISP (Screen Display) > Monitor#1", "JPEG/HEIF Switch"})
    keys = [Pjobs.job_key(j) for j in got]
    assert keys == [
        "DISP (Screen Display) > Monitor",
        "DISP (Screen Display) > Monitor#1",
        "JPEG/HEIF Switch",
        "JPEG/HEIF Switch#1",
    ]
    assert got[0]["slot"] == 5 and got[1]["slot"] == 6 and got[1]["labels"] == ["Display All Info.", "Level"]
    assert got[2]["tab"] == "Shooting" and got[3]["tab"] == "Playback"
    assert got[3]["path"] == ["JPEG/HEIF Switch"]
    assert Pjobs.job_meta(got[0]) == {}
    assert Pjobs.job_meta(got[1]) == {
        "job_key": "DISP (Screen Display) > Monitor#1",
        "tab": "Setup",
        "group": "3",
        "page": "48/61",
        "slot": 6,
    }
    proof_rec = {"path": got[1]["path"], **Pjobs.job_meta(got[1]), "kind": "checklist", "index": 0}
    assert Pjobs.proof_key(proof_rec) == "DISP (Screen Display) > Monitor#1" == Pjobs.job_key(got[1])


def test_crawl_run_target_of_loc_selects_exact_duplicate_and_tab_fallback():
    import crawl_run

    model = {
        "p_shoot": {"breadcrumb": "Shooting > Image Quality", "rows": [{"label": "JPEG/HEIF Switch"}]},
        "p_play": {"breadcrumb": "Playback > Playback Option", "rows": [{"label": "JPEG/HEIF Switch"}]},
        "p_disp": {
            "breadcrumb": "Setup > Operation Customize",
            "rows": [
                {"label": "DISP (Screen Display)"},
                {"label": "Different Set"},
                {"label": "DISP (Screen Display)"},
            ],
        },
    }
    cycle = [
        {"kind": "menu", "page": "p_shoot", "row": 0, "screen": {}},
        {"kind": "menu", "page": "p_play", "row": 0, "screen": {}},
        {"kind": "menu", "page": "p_disp", "row": 0, "screen": {}},
        {"kind": "menu", "page": "p_disp", "row": 2, "screen": {}},
    ]
    idx_play, _, _ = crawl_run.target_of(cycle, model, "JPEG/HEIF Switch", loc=("Playback", None, None))
    assert idx_play == 1
    idx_disp2, _, _ = crawl_run.target_of(cycle, model, "DISP (Screen Display)", loc=("Setup", "p_disp", 2))
    assert idx_disp2 == 3

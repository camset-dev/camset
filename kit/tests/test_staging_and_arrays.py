"""Tests for trailing staging-slot auto-detection and whole-array non-scalar proof attribution."""
from __future__ import annotations

import collections
import copy
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from camkit import definitions  # noqa: E402
from provers import customshoot_run  # noqa: E402
from writer import fromdata, generic, hand_facts, listgaps, staging  # noqa: E402


def _make_array_doc() -> dict:
    return {
        "$schema": definitions.SCHEMA_REF,
        "definition_format": definitions.FORMAT,
        "model": "ILCE-0X0",
        "tabs": ["Shooting"],
        "layouts": [{"signature": "0123456789abcdef", "model": "ILCE-0X0", "firmware": "1.00"}],
        "settings": [
            {
                "key": f"global:0x0bd5[{i}]",
                "area": "global",
                "id": 0x0bd5,
                "index": i,
                "name": "Shoot Mode",
                "tab": "Shooting",
                "group": f"Recall Custom hold {i + 1}",
                "order": 40,
                "row": ["Reg. Custom Shoot Set", f"Recall Custom hold {i + 1}", "Shoot Mode"],
                "values": [[0, "Program Auto"], [1, "Aperture Priority"], [2, "Manual"]],
                "note": "Reg. Custom Shoot Set",
                "in_sets": False,
                "scalar": True,
                "size": 1,
                "count": 4,
                "modes": "",
                "proved": {"values": [0, 1, 2]},
            }
            for i in range(3)
        ] + [
            {
                "key": "global:0x14d4",
                "area": "global",
                "id": 0x14d4,
                "name": "Playback Filter Condition: Date",
                "tab": "Playback",
                "group": "Playback Option",
                "order": 100,
                "values": [],
                "note": "Date list.",
                "in_sets": False,
                "scalar": False,
                "size": 4,
                "count": 100,
                "modes": "",
            },
            {
                "key": "global:0x14d4[0]",
                "area": "global",
                "id": 0x14d4,
                "index": 0,
                "name": "Extra Dummy",
                "tab": "Playback",
                "group": "Playback Option",
                "order": 101,
                "values": [[0, "No"], [1, "Yes"]],
                "note": "",
                "in_sets": False,
                "scalar": True,
                "size": 1,
                "count": 4,
            },
        ],
        "menu": [],
        "camera": {},
    }


def test_detect_staging_slots_lockstep_ignores_non_lockstep_and_before_values():
    doc = _make_array_doc()
    # Clean out the Playback record index collision just for clarity
    doc["settings"] = [s for s in doc["settings"] if s["key"] != "global:0x14d4[0]"]
    proofs = [
        # Valid lockstep move where [3] copied slot [1] = 2 (before[3] = 0 MUST NOT leak)
        {
            "path": ["Reg. Custom Shoot Set", "Recall Custom hold 2"],
            "changes": [{"key": "global:0x0bd5", "before": [1, 2, 0, 0], "after": [1, 2, 0, 2]}],
            "allowance": "the owner allowed Reg. Custom Shoot Set remotely",
        },
        # Cut-short index (index 1) should be ignored when cut_short={1}
        {
            "path": ["Reg. Custom Shoot Set", "Recall Custom hold 3"],
            "changes": [{"key": "global:0x0bd5", "before": [1, 2, 0, 2], "after": [1, 2, 0, 99]}],
        },
        # Non-lockstep change (after[3] != after[0..2]): ignored
        {
            "path": ["Reg. Custom Shoot Set", "Recall Custom hold 1"],
            "changes": [{"key": "global:0x0bd5", "before": [1, 2, 0, 2], "after": [1, 2, 0, 77]}],
        },
    ]
    found = staging.detect_staging_slots(doc, proofs, cut_short={1})
    assert len(found) == 1
    assert found[0]["key"] == "global:0x0bd5[3]"
    assert found[0]["observed_values"] == [2]
    assert found[0]["allowances"] == {"the owner allowed Reg. Custom Shoot Set remotely"}


def test_apply_staging_slots_expert_lean_idempotent_and_no_one_short():
    doc = _make_array_doc()
    doc["settings"] = [s for s in doc["settings"] if s["key"] != "global:0x14d4[0]"]
    by_key = {s["key"]: s for s in doc["settings"]}
    proofs = [
        {
            "path": ["Reg. Custom Shoot Set", "Recall Custom hold 2"],
            "changes": [{"key": "global:0x0bd5", "before": [1, 2, 0, 0], "after": [1, 2, 0, 2]}],
        }
    ]
    proved = collections.defaultdict(set, {"global:0x0bd5[0]": {0, 1, 2}})
    menus = collections.defaultdict(set)
    came = collections.defaultdict(dict)
    derived = collections.defaultdict(dict)
    changed = []
    allowed = collections.defaultdict(set)

    touched = staging.apply_staging_slots(
        doc, by_key, proofs, proved, menus, came, derived, changed, allowed,
        default_run="kit2_pass2", default_date="2026-11-28",
    )
    assert touched == ["global:0x0bd5[3]"]
    s3 = by_key["global:0x0bd5[3]"]
    assert staging.is_staging_setting(s3)
    assert s3["name"] == "Shoot Mode (working copy)"
    assert "row" not in s3
    assert fromdata.expert(s3)
    assert proved["global:0x0bd5[3]"] == {2}
    assert derived["global:0x0bd5[3]"] == {0: "derived", 1: "derived", 2: "derived"}

    # Finalize proved + name_sources and check public lean proof and one_short
    s3["proved"] = {"run": "kit2_pass2", "date": "2026-11-28", "menu": sorted(menus["global:0x0bd5[3]"]), "values": [2]}
    over = collections.defaultdict(dict)
    readers = collections.defaultdict(dict)
    hand_facts.name_sources(doc, readers, over, derived)
    lean = definitions.lean_proof(s3["proved"])
    assert lean == {"values": [0, 1, 2], "shared": True}
    assert listgaps.one_short({"settings": [s3]}) == []

    # Idempotent rerun
    changed2 = []
    touched2 = staging.apply_staging_slots(
        doc, by_key, proofs, proved, menus, came, derived, changed2, allowed,
        default_run="kit2_pass2", default_date="2026-11-28",
    )
    assert touched2 == ["global:0x0bd5[3]"]
    assert changed2 == []


def test_credit_whole_array_for_non_scalar_empty_values_only():
    doc = _make_array_doc()
    doc["settings"] = [s for s in doc["settings"] if s["key"] != "global:0x14d4[0]"]
    by_key = {s["key"]: s for s in doc["settings"]}
    menus = collections.defaultdict(set)
    proved = collections.defaultdict(set)
    came = collections.defaultdict(dict)
    allowed = collections.defaultdict(set)

    # Global 0x14d4 is count=100, scalar=False, values=[] -> credited
    assert staging.credit_whole_array(
        "global:0x14d4[0]", {"runs": {"kit2_filter_arrays": "2026-11-25"}}, "Playback Filter Condition",
        by_key, menus, proved, came, allowed, default_run="kit2_pass2",
    )
    assert proved["global:0x14d4"] == set()
    assert menus["global:0x14d4"] == {"Playback Filter Condition"}
    assert came["global:0x14d4"] == {"kit2_filter_arrays": "2026-11-25"}

    # Scalar setting with values should NOT be credited via element mismatch
    assert not staging.credit_whole_array(
        "global:0x0bd5[3]", {}, "Reg. Custom Shoot Set", by_key, menus, proved, came, allowed,
    )
    # Unindexed key should return False
    assert not staging.credit_whole_array(
        "global:0x14d4", {}, "Playback Filter Condition", by_key, menus, proved, came, allowed,
    )


def test_customshoot_working_copy_keys_fallback(tmp_path, monkeypatch):
    def_dir = tmp_path / "defs"
    def_dir.mkdir()
    doc = {
        "$schema": definitions.SCHEMA_REF,
        "definition_format": definitions.FORMAT,
        "model": "ILCE-99",
        "tabs": [],
        "layouts": [{"signature": "0011223344556677", "model": "ILCE-99", "firmware": "1.00"}],
        "settings": [
            {
                "key": "global:0x1999[3]",
                "area": "global",
                "id": 0x1999,
                "index": 3,
                "name": "Shoot Mode (working copy)",
                "tab": "Shooting",
                "group": "Recall Custom hold (working copy)",
                "order": 1,
                "values": [],
                "note": "Working copy slot.",
                "in_sets": False,
                "expert": True,
                "scalar": True,
            },
        ],
        "menu": [],
        "camera": {},
    }
    p = def_dir / "ILCE-99_fw1.00.json"
    p.write_text(__import__("json").dumps(doc), encoding="utf-8")
    monkeypatch.setattr(definitions, "DIR", def_dir)

    class FakeRun:
        def __init__(self, rdir):
            self.dir = rdir

    run = FakeRun(tmp_path / "runs" / "ILCE-99_fw1.00" / "kit2_pass2")
    assert customshoot_run.working_copy_keys(run) == frozenset({"global:0x1999"})
    assert customshoot_run.working_copy_keys(FakeRun(tmp_path / "runs" / "ILCE-1M2_fw4.00" / "kit2_pass2")) == frozenset({"global:0x18cb"})
    assert customshoot_run.working_copy_keys(FakeRun(tmp_path / "runs" / "ILCE-7M5_fw2.00" / "kit2_pass2")) == frozenset()


def test_match_clean_strips_cursor_chevron():
    from camkit import match

    assert match.clean("› F4.5") == "F4.5"
    assert match.clean("> F4.5") == "F4.5"
    assert match.clean("▸ F4.5") == "F4.5"
    assert match.clean("▶ F4.5") == "F4.5"
    assert match.same("› F4.5", "F4.5")
    assert match.same("> F4.5", "F4.5")


def test_generic_pass_credits_whole_array_and_staging_slots_idempotently(tmp_path, monkeypatch):
    import json
    from camkit import camset

    doc = _make_array_doc()
    doc["settings"] = [s for s in doc["settings"] if s["key"] != "global:0x14d4[0]"]
    run_dir = tmp_path / "ILCE-0X0_fw1.00" / "kit2_pass2"
    (run_dir / "dat").mkdir(parents=True)
    dat_file = run_dir / "dat" / "00001_before.DAT"
    dat_file.write_bytes(b"")
    (run_dir / "proofs.jsonl").write_text(
        json.dumps({
            "path": ["Reg. Custom Shoot Set", "Recall Custom hold 2"],
            "kind": "checklist",
            "index": 0,
            "label": "Shoot Mode",
            "applied": True,
            "dat": "00001_before.DAT",
            "base": "00001_before.DAT",
            "changes": [{"key": "global:0x0bd5", "before": [0, 2, 1, 0], "after": [0, 2, 1, 2]}],
        }) + "\n",
        encoding="utf-8",
    )
    report = [
        {
            "row": "Playback Filter Condition",
            "options": 1,
            "records": {
                "global:0x14d4[0]": {
                    "verdict": "new",
                    "proved": {"Custom Date": [2026]},
                    "notes": [],
                    "runs": {"kit2_filter_arrays": "2026-11-25"},
                }
            },
        }
    ]

    monkeypatch.setattr(generic, "newest_download", lambda _r: dat_file)
    monkeypatch.setattr(camset, "read", lambda _p: type("FakeCs", (), {"get": lambda *_a: None})())

    ch1 = generic.generic(doc, report, run_dir, "2026-11-28")
    by_key = {s["key"]: s for s in doc["settings"]}
    assert by_key["global:0x14d4"]["proved"]["values"] == []
    assert by_key["global:0x14d4"]["proved"]["run"] == "kit2_filter_arrays"
    assert "global:0x0bd5[3]" in by_key
    assert by_key["global:0x0bd5[3]"]["name"] == "Shoot Mode (working copy)"
    assert definitions.lean_proof(by_key["global:0x0bd5[3]"]["proved"]) == {"values": [0, 1, 2], "shared": True}
    assert ch1

    # Rerunning on the updated doc keeps the staging setting and makes zero label/schema changes
    ch2 = generic.generic(copy.deepcopy(doc), report, run_dir, "2026-11-28")
    assert ch2 == []


def test_separate_set_checklist_box_passes_notice_and_saves_with_ok(monkeypatch):
    from types import SimpleNamespace

    sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "provers"))
    import separate_run  # noqa: E402
    import crawl_run  # noqa: E402
    from proving import checklists, nav  # noqa: E402

    events = []

    class FakeCam:
        def __init__(self):
            self.frame = SimpleNamespace(image=None, path=Path("00001_menu.png"))
            self.kind = "menu"
            self.focus = "rows"
            self.box_idx = 0
            self.state = True
            self.closed = False

        def read(self):
            return SimpleNamespace(kind=self.kind, focus=self.focus)

        def press(self, key):
            events.append(("press", key))
            if key == "right" and self.kind == "menu":
                self.kind = "notice"
            elif key == "down" and self.kind == "checklist" and self.focus == "rows":
                if self.box_idx < 1:
                    self.box_idx += 1
                else:
                    self.focus = "button"
            elif key == "enter" and self.kind == "checklist" and self.focus == "rows":
                self.state = not self.state
            elif key == "enter" and self.kind == "checklist" and self.focus == "button":
                events.append(("saved_ok", self.state))
                self.kind = "menu"

    cam = FakeCam()
    monkeypatch.setattr(separate_run, "menu_from_shooting", lambda c: events.append("menu"))
    monkeypatch.setattr(separate_run, "scan_position", lambda c, cy: 0)
    monkeypatch.setattr(crawl_run, "go_to", lambda c, cy, m, j, row: row)
    monkeypatch.setattr(nav, "enter_any", lambda c, p, j: events.append(("enter_any", list(p))))
    monkeypatch.setattr(separate_run, "lit_text", lambda img, path: "Different Set for Still/Mv")
    monkeypatch.setattr(separate_run, "INFO_OK", {"Different Set for Still/Mv": "you can set different settings"})

    def fake_pass_notice(c, row_name, phrase, lit):
        events.append(("pass_notice", row_name, phrase, lit))
        c.kind = "checklist"
        c.focus = "rows"
        return {"row": row_name, "frame": "00002_right.png"}

    monkeypatch.setattr(separate_run, "pass_named_notice", fake_pass_notice)
    monkeypatch.setattr(checklists, "check_box_label", lambda c: ["Aperture", "ISO"][c.box_idx])
    monkeypatch.setattr(checklists, "check_state", lambda c: c.state)
    monkeypatch.setattr(checklists, "focused_button", lambda c: "OK")
    monkeypatch.setattr(separate_run, "close_screen", lambda c, lk: events.append("close_screen"))

    separate_run._set_checklist_box(cam, None, None, None, ["Different Set for Still/Mv"], "ISO", False)
    assert ("pass_notice", "Different Set for Still/Mv", "you can set different settings", "Different Set for Still/Mv") in events
    assert ("saved_ok", False) in events
    assert events[-1] == "close_screen"


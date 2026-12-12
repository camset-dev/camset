# SPDX-License-Identifier: MIT
"""Offline unit tests for kit/provers/memreg_extras_run.py."""
from __future__ import annotations

import subprocess
import sys
from pathlib import Path
from types import SimpleNamespace

import pytest

KIT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(KIT))
sys.path.insert(1, str(KIT / "provers"))

import memreg_extras_run  # noqa: E402
from camkit import safety  # noqa: E402
from writer import notes  # noqa: E402


class _Rec:
    def __init__(self, section: int, rid: int, value: int):
        self.section = section
        self.id = rid
        self._value = value
        self.raw = int(value).to_bytes(4, "little", signed=True)
        self.key = f"set{section}:0x{rid:04x}" if section else f"global:0x{rid:04x}"

    def value(self):
        return self._value


class _FakeCamset:
    def __init__(self, records: dict[tuple[int, int], int]):
        self._records = records

    def get(self, section: int, rid: int):
        if (section, rid) not in self._records:
            return None
        return _Rec(section, rid, self._records[(section, rid)])


def test_help_exits_cleanly():
    res = subprocess.run(
        [sys.executable, str(KIT / "provers" / "memreg_extras_run.py"), "--help"],
        capture_output=True,
        text=True,
    )
    assert res.returncode == 0
    assert "--box-defaults" in res.stdout
    assert "--finder-rate" in res.stdout
    assert "--wb-custom" in res.stdout
    assert "--afreg-memory" in res.stdout
    assert "--afreg-zone-grid" in res.stdout


def test_refuses_without_memory_allow():
    with pytest.raises(SystemExit) as exc:
        memreg_extras_run.main(["--box-defaults"])
    assert "Camera Set. Memory" in str(exc.value)


def test_afreg_memory_refuses_without_fn_hold_allow():
    with pytest.raises(SystemExit) as exc:
        memreg_extras_run.main(["--afreg-memory", "--allow", "Camera Set. Memory"])
    assert "Fn hold on the shooting screen" in str(exc.value)


def test_afreg_zone_grid_refuses_missing_allows():
    with pytest.raises(SystemExit) as exc:
        memreg_extras_run.main(["--afreg-zone-grid"])
    assert "Camera Set. Memory" in str(exc.value)

    with pytest.raises(SystemExit) as exc:
        memreg_extras_run.main(["--afreg-zone-grid", "--allow", "Camera Set. Memory"])
    assert "Fn hold on the shooting screen" in str(exc.value)


def test_empty_slot_refused(monkeypatch):
    monkeypatch.setattr(memreg_extras_run.memreg_run, "FILLED_MARK", {"ILCE-TEST": (0x0238, 4)})
    monkeypatch.setattr(memreg_extras_run.memreg_run, "family_refused", lambda *a, **kw: "")
    monkeypatch.setattr(memreg_extras_run.memreg_run, "slot_filled", lambda *a, **kw: False)
    with pytest.raises(SystemExit) as exc:
        memreg_extras_run._assert_slot_ready(object(), "ILCE-TEST", "2", 2)
    assert "empty" in str(exc.value).lower()


def test_wb_custom_presets_and_custom_boxes():
    assert memreg_extras_run.wb_custom_presets(["Auto", "Custom 1", "Custom 2", "Custom 3", "C.Temp./Filter"]) == [
        (1, "Custom 1"),
        (2, "Custom 2"),
        (3, "Custom 3"),
    ]
    assert memreg_extras_run.custom_box_labels(["Wide", "Zone", "Custom 1", "Custom 2", "Custom 3"]) == [
        "Custom 1",
        "Custom 2",
        "Custom 3",
    ]


def test_diff_set_non_twins_and_mirror_line(monkeypatch):
    cs_a = _FakeCamset({(0, 0x0400): 10, (1, 0x0400): 10, (1, 0x1608): 182})
    cs_b = _FakeCamset({(0, 0x0400): 20, (1, 0x0400): 20, (1, 0x1608): 200})

    def _fake_diff(a, b, sections=None):
        return [
            SimpleNamespace(id=0x0400, key="set1:0x0400", before=10, after=20),
            SimpleNamespace(id=0x1608, key="set1:0x1608", before=182, after=200),
        ]

    monkeypatch.setattr(memreg_extras_run.camset, "diff", _fake_diff)
    non_twins = memreg_extras_run.diff_set_non_twins(cs_a, cs_b, 1)
    assert non_twins == [{"key": "set1:0x1608", "before": 182, "after": 200}]

    line = memreg_extras_run.build_mirror_line(
        setting_name="Finder Frame Rate",
        set_key="set1:0x00c8",
        before=0,
        after=1,
        slot="1",
        label="High",
        base_name="00001_base.DAT",
        dat_name="00003_mem.DAT",
        allowance='--allow "Camera Set. Memory"',
        index=1,
    )
    assert "live" not in line
    assert line["index"] == 1
    assert line["kind"] == "registration mirror"
    assert line["record"] == "set:0x00c8"

    live_cs = _FakeCamset({(0, 0x1030): 7000, (1, 0x1030): 7000, (1, 0x0C62): 0})
    hex_live = "0x1030"
    hex_set_only = "0x0c62"
    live_line = memreg_extras_run.build_mirror_line(
        setting_name="Custom 1 G-M",
        set_key=f"set1:{hex_live}",
        before=0,
        after=7000,
        slot="1",
        label="Custom 1 G-M -7000",
        base_name="wb-custom-1-base.DAT",
        dat_name="wb-custom-1-g-m--7000.DAT",
        allowance="--allow 'Camera Set. Memory'",
        live_key=f"global:{hex_live}" if live_cs.get(0, int(hex_live, 16)) is not None else None,
    )
    set_only_line = memreg_extras_run.build_mirror_line(
        setting_name="Custom 1 A-B",
        set_key=f"set1:{hex_set_only}",
        before=0,
        after=7000,
        slot="1",
        label="Custom 1 A-B -7000",
        base_name="wb-custom-1-base.DAT",
        dat_name="wb-custom-1-a-b--7000.DAT",
        allowance="--allow 'Camera Set. Memory'",
        live_key=f"global:{hex_set_only}" if live_cs.get(0, int(hex_set_only, 16)) is not None else None,
    )
    assert live_line["live"] == "global:0x1030"
    assert "live" not in set_only_line


def test_zone_label_and_allowance_evidence():
    zone_table = [[0, "Centre"], [1, "Up"], [7, "Upper left"]]
    assert memreg_extras_run.zone_label(0, zone_table) == "Centre"
    assert memreg_extras_run.zone_label(1, zone_table) == "Up"
    assert memreg_extras_run.zone_label(7, zone_table) == "Upper left"
    assert memreg_extras_run.zone_label(9, zone_table) == "Zone code 9"

    for labels in (
        ["Camera Set. Memory"],
        ["Camera Set. Memory", "Fn hold on the shooting screen"],
        ["Camera Set. Memory", "Fn hold on the shooting screen", "Focus Area's SET"],
    ):
        text = safety.allowance(labels, today="2026-12-05")
        assert notes.EVIDENCE.search(text)
        assert "remotely, 2026-12-05" in text


def test_zone_grid_mirror_lines_filters_to_expected_code(monkeypatch):
    cs_a = _FakeCamset({(0, 0x0F5F): None})
    cs_b = _FakeCamset({(0, 0x0F5F): None})

    def _fake_diff(a, b, sections=None):
        return [
            SimpleNamespace(id=0x0196, key="set1:0x0196", before=1, after=8),
            SimpleNamespace(id=0x0F5F, key="set1:0x0f5f", before=1, after=8),
            SimpleNamespace(id=0x0F61, key="set1:0x0f61", before=1, after=8),
            SimpleNamespace(id=0x0F63, key="set1:0x0f63", before=1, after=3),
            SimpleNamespace(id=0x019A, key="set1:0x019a", before=240, after=[10, 20]),
        ]

    def _fake_cs_a_get(section, rid):
        return _Rec(section, rid, 1) if (section, rid) == (0, 0x0196) else None

    monkeypatch.setattr(cs_a, "get", _fake_cs_a_get)
    monkeypatch.setattr(cs_b, "get", lambda section, rid: None)
    monkeypatch.setattr(memreg_extras_run.camset, "diff", _fake_diff)

    lines = memreg_extras_run.zone_grid_mirror_lines(
        cs_a,
        cs_b,
        1,
        8,
        "Upper right",
        "1",
        "prev.DAT",
        "cur.DAT",
        "the owner allowed Camera Set. Memory remotely, 2026-12-06",
    )
    assert [ln["record"] for ln in lines] == ["set:0x0f5f", "set:0x0f61"]
    assert all(ln["kind"] == "registration mirror" and ln["index"] == 8 and ln["label"] == "Upper right" for ln in lines)
    assert memreg_extras_run._zone_current_key({"set:0x0196": {"name": "Zone position (current)"}}, 1) == "set1:0x0196"


def test_row_options_reads_definition_path_returned_by_active(tmp_path, monkeypatch):
    import json
    from camkit import definitions

    def_path = tmp_path / "def.json"
    def_path.write_text(
        json.dumps({"settings": [{"name": "Color Space", "values": [[0, "sRGB"], [1, "AdobeRGB"]]}]}),
        encoding="utf-8",
    )
    monkeypatch.setattr(definitions, "active", lambda: def_path)
    monkeypatch.setattr(memreg_extras_run.unblock_run, "labels_of", lambda p: (_ for _ in ()).throw(SystemExit(1)))
    opts, kind = memreg_extras_run.resolve_row_labels(["Color Space"], run_root=tmp_path / "empty")
    assert opts == ["sRGB", "AdobeRGB"] and kind == "list"

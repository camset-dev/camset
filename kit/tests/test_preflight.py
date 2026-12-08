"""Offline unit tests for kit/tools/preflight.py."""
from __future__ import annotations

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from tools import preflight  # noqa: E402


def _status(
    *,
    external_power: bool | None = True,
    charging: bool | None = True,
    battery_pct: int | None = 80,
    auto_power_off_temp: str | None = "High",
    overheating: str | None = "NotOverheating",
    usb_power_supply: bool | None = True,
):
    return {
        "external_power": external_power,
        "charging": charging,
        "battery_pct": battery_pct,
        "auto_power_off_temp": auto_power_off_temp,
        "overheating": overheating,
        "usb_power_supply": usb_power_supply,
        "raw": {},
    }


def test_evaluate_preflight_blocks_overheating_battery_standard_temp_and_unconfirmed_audio():
    hot = preflight.evaluate_preflight(_status(overheating="Overheating"), high_temp=True)
    assert hot["ready"] is False and any("Overheating" in b for b in hot["blockers"])

    batt = preflight.evaluate_preflight(_status(external_power=False, charging=False), high_temp=True)
    assert batt["ready"] is False and any("battery" in b.lower() for b in batt["blockers"])

    batt_ok = preflight.evaluate_preflight(
        _status(external_power=False, charging=False), high_temp=True, allow_battery=True
    )
    assert batt_ok["ready"] is True and batt_ok["warnings"]

    std = preflight.evaluate_preflight(_status(auto_power_off_temp="Standard"))
    assert std["ready"] is False and any("Standard" in b for b in std["blockers"])

    std_kept = preflight.evaluate_preflight(_status(auto_power_off_temp="Standard"), keep_standard_temp=True)
    assert std_kept["ready"] is True and std_kept["warnings"]

    high_unconfirmed = preflight.evaluate_preflight(_status(auto_power_off_temp="High"))
    assert high_unconfirmed["ready"] is False and any("--high-temp" in b for b in high_unconfirmed["blockers"])

    audio_blocked = preflight.evaluate_preflight(_status(), high_temp=True, allow_audio=True)
    assert audio_blocked["ready"] is False and any("headphones" in b for b in audio_blocked["blockers"])

    audio_ok = preflight.evaluate_preflight(_status(), high_temp=True, allow_audio=True, headphones=True)
    assert audio_ok["ready"] is True and preflight.evaluate_preflight(
        _status(), high_temp=True, require_cards=True, cards_checker=lambda: "missing cards"
    )["ready"] is False


def test_preflight_interactive_prompts_and_main_json(tmp_path, monkeypatch, capsys):
    answers = iter(["yes", "y", "yes"])
    interactive = preflight.evaluate_preflight(
        _status(external_power=False, battery_pct=45, auto_power_off_temp="High"),
        allow_audio=True,
        interactive=True,
        input_fn=lambda _p: next(answers),
    )
    assert interactive["ready"] is True

    monkeypatch.setenv("CAMSET_RUNS", str(tmp_path / "runs"))
    monkeypatch.setenv("CAMSET_CAMERA", "TEST-CAM_fw9.99")
    (tmp_path / "runs" / "TEST-CAM_fw9.99").mkdir(parents=True)

    class FakeLink:
        connection = "usb"

        def __init__(self, run):
            self.run = run
            self.args = ["camlink", "--usb"]

        def __enter__(self):
            return self

        def __exit__(self, *a):
            return False

        def power_thermal_status(self):
            return _status(auto_power_off_temp="High")

    rc = preflight.main(
        ["--high-temp", "--headphones", "--allow-audio", "--json"],
        link_class=FakeLink,
        isatty_fn=lambda: False,
    )
    assert rc == 0
    payload = json.loads(capsys.readouterr().out)
    assert payload["ready"] is True and payload["transport"] == "usb"


def test_preflight_yes_never_bypasses_low_battery_or_headphones():
    low_batt = preflight.evaluate_preflight(
        _status(external_power=None, battery_pct=15, auto_power_off_temp="High"),
        yes=True,
    )
    assert low_batt["ready"] is False and any("battery is low" in b for b in low_batt["blockers"])

    no_phones = preflight.evaluate_preflight(
        _status(auto_power_off_temp="High"),
        allow_audio=True,
        yes=True,
    )
    assert no_phones["ready"] is False and any("headphones" in b for b in no_phones["blockers"])

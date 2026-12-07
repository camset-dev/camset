"""Tests for help_run.guide guide-screen dismissal and MENU fallback."""
import sys
from pathlib import Path
from types import SimpleNamespace

import pytest

KIT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(KIT))

from camkit import safety  # noqa: E402
import help_run  # noqa: E402


class _GuideCam:
    def __init__(self, *, refuse_enter: bool = False, after_refusal_kind: str = "guide",
                 screen_changed_on_c4: int = 0):
        self.refuse_enter = refuse_enter
        self.after_refusal_kind = after_refusal_kind
        self.screen_changed_on_c4 = screen_changed_on_c4
        self.kind = "menu"
        self.pressed = []
        self.frame = SimpleNamespace(image=None, path=Path("00001_menu.png"))

    def read(self):
        return SimpleNamespace(kind=self.kind)

    def press(self, key, **kw):
        self.pressed.append(key)
        if key == "c4":
            if self.screen_changed_on_c4 > 0:
                self.screen_changed_on_c4 -= 1
                self.frame = SimpleNamespace(image=None, path=Path("00001_c4-judged.png"))
                raise safety.ScreenChanged("c4: the screen changed since it was judged (now 'dialog')")
            self.kind = "guide"
            self.frame = SimpleNamespace(image=None, path=Path("00002_c4.png"))
        elif key == "enter":
            if self.refuse_enter:
                self.kind = self.after_refusal_kind
                raise safety.Refused("enter: the guide screen holds a question mark: it asks")
            self.kind = "menu"
        elif key == "menu":
            self.kind = "menu"

    def cancel_to_menu(self):
        self.pressed.append("cancel_to_menu")


def test_help_guide_closes_with_enter_when_not_refused(monkeypatch):
    """When enter on the guide screen is accepted, only enter (not menu) is sent."""
    monkeypatch.setattr(help_run.screen, "help_glyph", lambda image: "help_only")
    monkeypatch.setattr(help_run, "read_guide", lambda f: ("Pre-Capture Settings", "Help text"))
    cam = _GuideCam(refuse_enter=False)
    out = help_run.guide(cam, "Pre-Capture Settings")
    assert cam.pressed == ["c4", "down", "enter"]
    assert out["title"] == "Pre-Capture Settings" and out["text"] == "Help text"


def test_help_guide_falls_back_to_menu_on_guide_question_mark_refusal(monkeypatch):
    """When OCR reads '?'/'¿' in help prose and enter is refused on a guide screen, guide falls back to MENU."""
    monkeypatch.setattr(help_run.screen, "help_glyph", lambda image: "help_only")
    monkeypatch.setattr(help_run, "read_guide", lambda f: ("Pre-Capture Settings", "Starts shoot w/ settings in \"Pre-Capture"))
    cam = _GuideCam(refuse_enter=True, after_refusal_kind="guide")
    out = help_run.guide(cam, "Pre-Capture Settings")
    assert cam.pressed == ["c4", "down", "enter", "menu"]
    assert out["title"] == "Pre-Capture Settings"


def test_help_guide_reraises_refusal_when_no_longer_on_guide(monkeypatch):
    """When enter is refused and the screen is no longer 'guide' (e.g. 'notice'), refusal propagates without MENU."""
    monkeypatch.setattr(help_run.screen, "help_glyph", lambda image: "help_only")
    monkeypatch.setattr(help_run, "read_guide", lambda f: ("Pre-Capture Settings", "Help text"))
    cam = _GuideCam(refuse_enter=True, after_refusal_kind="notice")
    with pytest.raises(safety.Refused):
        help_run.guide(cam, "Pre-Capture Settings")
    assert cam.pressed == ["c4", "down", "enter"]


def test_help_guide_retries_c4_on_screen_changed_when_recheck_passes(monkeypatch):
    """guide retries C4 (up to 2 retries) on ScreenChanged when help_refused is '' and recheck() passes."""
    monkeypatch.setattr(help_run.screen, "help_glyph", lambda image: "help_only")
    monkeypatch.setattr(help_run, "help_refused", lambda kind, image: "")
    monkeypatch.setattr(help_run, "read_guide", lambda f: ("Drive Mode", "Help text"))
    cam = _GuideCam(screen_changed_on_c4=2)
    out = help_run.guide(cam, "Drive Mode", recheck=lambda: True)
    assert cam.pressed == ["c4", "c4", "c4", "down", "enter"]
    assert out["title"] == "Drive Mode"


def test_help_guide_reraises_screen_changed_when_help_refused_or_recheck_fails_or_exhausted(monkeypatch):
    """ScreenChanged propagates immediately if help_refused triggers, recheck returns False, or 3 attempts fail."""
    monkeypatch.setattr(help_run.screen, "help_glyph", lambda image: "help_only")
    monkeypatch.setattr(help_run, "read_guide", lambda f: ("Drive Mode", "Help text"))

    monkeypatch.setattr(help_run, "help_refused", lambda kind, image: "no help button")
    cam1 = _GuideCam(screen_changed_on_c4=2)
    with pytest.raises(safety.ScreenChanged):
        help_run.guide(cam1, "Drive Mode", recheck=lambda: True)
    assert cam1.pressed == ["c4"]

    monkeypatch.setattr(help_run, "help_refused", lambda kind, image: "")
    cam2 = _GuideCam(screen_changed_on_c4=2)
    with pytest.raises(safety.ScreenChanged):
        help_run.guide(cam2, "Drive Mode", recheck=lambda: False)
    assert cam2.pressed == ["c4"]

    cam3 = _GuideCam(screen_changed_on_c4=3)
    with pytest.raises(safety.ScreenChanged):
        help_run.guide(cam3, "Drive Mode", recheck=lambda: True)
    assert cam3.pressed == ["c4", "c4", "c4"]


def test_help_on_label_handles_scrolled_osd_rows_without_false_matches():
    """on_label matches horizontally scrolled long rows on OSD while still rejecting distinct short/adjacent rows."""
    assert help_run.on_label("e Priority in Multi Metering Off", "Face Priority in Mul...")
    assert help_run.on_label("ority in Multi Metering Off", "Face Priority in Mul...")
    assert not help_run.on_label("S Grid Line Type Rule of 3rds Grid", "Initial Focus Mag.")
    assert not help_run.on_label("Pixel Mapping", "Auto Pixel Mapping")
    assert not help_run.on_label("Focus Magnifier", "Initial Focus Mag.")

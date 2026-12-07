"""Unit tests for --chose-info-ok (runner.chose_info_ok_or_exit, proving.tables.chose_notice_matched)."""
import sys
from pathlib import Path
from types import SimpleNamespace

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import runner  # noqa: E402
from camkit import ocr  # noqa: E402
from proving import screens, tables  # noqa: E402

PRESET_PHRASE = (
    "Registers focus points and zoom positions by long-pressing the Custom Key in the shooting screen. "
    "Registered focus points and zoom positions can be recalled with the Custom Key."
)


def _line(text, y, x=40, w=560, h=36):
    return ocr.Line(text=text, conf=0.95, x=x, y=y, w=w, h=h)


def test_chose_info_ok_or_exit_validates_and_normalizes():
    got = runner.chose_info_ok_or_exit([PRESET_PHRASE])
    assert got == [runner.notice_words(PRESET_PHRASE)]
    for bad in (
        "",
        "short phrase",
        "Registers focus points? Cancel",
        "Format all cards before continuing.",
        "Focus points .* recalled",
    ):
        with pytest.raises(SystemExit):
            runner.chose_info_ok_or_exit([bad])


def test_chose_notice_matched_accepts_preset_focus_zoom_and_refuses_unsafe(monkeypatch, tmp_path):
    lines = [
        _line("Registers focus points and zoom", 74),
        _line("positions by long-pressing the Custom", 118),
        _line("Key in the shooting screen. Registered", 163),
        _line("focus points and zoom positions can", 211),
        _line("be recalled with the Custom Key.", 250),
        _line("OK", 349, x=280, w=80),
    ]
    cam = SimpleNamespace(
        frame=SimpleNamespace(path=tmp_path / "notice.png", image=None),
        read=lambda: SimpleNamespace(kind="notice"),
    )
    monkeypatch.setattr(screens, "info_screen", lambda c: c.read().kind == "notice")
    monkeypatch.setattr(tables, "info_screen", lambda c: c.read().kind == "notice")
    monkeypatch.setattr(tables, "notice_lit", lambda c: "OK")
    monkeypatch.setattr(ocr, "read", lambda paths: {paths[0]: current_lines})

    current_lines = lines
    monkeypatch.setattr(tables, "CHOSE_INFO_OK", runner.chose_info_ok_or_exit([PRESET_PHRASE]))
    assert tables.chose_notice_matched(cam) == runner.notice_words(PRESET_PHRASE)

    # Question mark is refused
    current_lines = lines[:-1] + [_line("Register this focus point?", 250), _line("OK", 349, x=280, w=80)]
    assert tables.chose_notice_matched(cam) is None

    # Second button (Cancel) is refused
    current_lines = lines + [_line("Cancel", 349, x=400, w=120)]
    assert tables.chose_notice_matched(cam) is None

    # Confirmation word is refused
    current_lines = [_line("Delete all registered focus points and reset everything.", 120), _line("OK", 349)]
    assert tables.chose_notice_matched(cam) is None

    # Mismatched phrase is refused
    current_lines = [_line("An unrelated notice about something else on the camera.", 120), _line("OK", 349)]
    assert tables.chose_notice_matched(cam) is None

    # Works cleanly through tables.info_notice_ok passing named=... when matched
    current_lines = lines
    pressed = []
    cam.press = lambda key, **kw: pressed.append((key, kw))
    monkeypatch.setattr(screens, "ocr", ocr)
    monkeypatch.setattr(screens, "notice_lit", lambda c: "OK")
    matched = tables.chose_notice_matched(cam)
    assert matched is not None
    res = tables.info_notice_ok(cam, "Custom Key/Dial Set. / AEL Button @0.key.0",
                                named="Custom Key/Dial Set. / AEL Button @0.key.0 (Preset Focus/Zoom 1)")
    assert res["left_by"] == "ok"
    assert pressed == [("enter", {"notice_ok": "Custom Key/Dial Set. / AEL Button @0.key.0 (Preset Focus/Zoom 1)"})]

"""OCR engine resilience: cold retry and RapidOCR fallback on stalled Apple Vision calls."""
import io
import json
import shutil
import subprocess
import sys
from pathlib import Path
from types import SimpleNamespace

import pytest
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "kit"))

from camkit import ocr, reading, safety  # noqa: E402


def _png_bytes(text_seed: int = 1) -> bytes:
    buf = io.BytesIO()
    Image.new("RGB", (64, 32), (text_seed, text_seed, text_seed)).save(buf, format="PNG")
    return buf.getvalue()


@pytest.fixture(autouse=True)
def _clean_ocr_cache():
    ocr._cache.clear()
    ocr._fallback_rapid.clear()
    yield
    ocr._cache.clear()
    ocr._fallback_rapid.clear()


def test_apple_cold_retry_succeeds_without_fallback(tmp_path, monkeypatch):
    p = tmp_path / "frame.png"
    p.write_bytes(_png_bytes(10))
    calls = []

    def fake_apple_run(chunk):
        calls.append(list(chunk))
        if len(calls) == 1:
            raise subprocess.TimeoutExpired(cmd="ocr", timeout=30)
        return json.dumps({"file": str(p), "lines": [{"text": "File Format", "conf": 0.99, "x": 10, "y": 10, "w": 80, "h": 20}]})

    monkeypatch.setattr(ocr, "engine", lambda: "apple")
    monkeypatch.setattr(ocr, "available", lambda: ["apple", "rapidocr"])
    monkeypatch.setattr(ocr, "_apple_run", fake_apple_run)
    monkeypatch.setattr(ocr, "_rapidocr", lambda _p: pytest.fail("should not fall back when cold retry succeeds"))

    got = ocr.read([p])
    assert len(calls) == 2
    assert [ln.text for ln in got[p]] == ["File Format"]
    assert not ocr.used_rapidocr_fallback(p)
    assert ocr._key(p, "apple") in ocr._cache
    assert ocr._key(p, "rapidocr") not in ocr._cache


def test_apple_double_timeout_falls_back_to_rapidocr_and_avoids_double_vote(tmp_path, monkeypatch):
    p = tmp_path / "frame.png"
    p.write_bytes(_png_bytes(20))
    apple_calls = []
    rapid_calls = []

    def stalled_apple(chunk):
        apple_calls.append(list(chunk))
        raise subprocess.TimeoutExpired(cmd="ocr", timeout=30)

    def fake_rapid(path):
        rapid_calls.append(path)
        return [{"text": "ISO", "conf": 0.95, "x": 120, "y": 100, "w": 40, "h": 18}]

    monkeypatch.setattr(ocr, "engine", lambda: "apple")
    monkeypatch.setattr(ocr, "second", lambda: "rapidocr")
    monkeypatch.setattr(ocr, "available", lambda: ["apple", "rapidocr"])
    monkeypatch.setattr(ocr, "_apple_run", stalled_apple)
    monkeypatch.setattr(ocr, "_rapidocr", fake_rapid)

    got = ocr.read([p])
    assert len(apple_calls) == 2
    assert rapid_calls == [p]
    assert [ln.text for ln in got[p]] == ["ISO"]
    assert ocr.used_rapidocr_fallback(p)
    # RapidOCR output is cached under rapidocr:, never poisoning apple:
    assert ocr._key(p, "apple") not in ocr._cache
    assert ocr._key(p, "rapidocr") in ocr._cache

    # reading._once must credit ocr:rapidocr and must not call read_ocr2 on RapidOCR again
    frame = SimpleNamespace(path=p, image=None)
    where = reading.Region("title", (100, 90, 200, 140), "option", lambda a: a.get("title"))
    monkeypatch.setattr(reading, "ask", lambda *a, **kw: reading.Asked({"title": "ISO"}, "reader1", "qwen", ""))
    monkeypatch.setattr(reading, "_reader_model", lambda *a: None)
    monkeypatch.setattr(reading, "_second", lambda s, f: None)
    r = reading._once(frame, where, "label", "guard", (), None, True, False)
    ocr_votes = [v for v in r.votes if v.eye.startswith("ocr")]
    assert [v.source for v in ocr_votes] == ["ocr:rapidocr"]
    assert r.raw["ocr"] == "ISO"
    assert r.raw["ocr2"] is None
    assert len(rapid_calls) == 1


def test_apple_double_timeout_reraises_when_rapidocr_unavailable(tmp_path, monkeypatch):
    p = tmp_path / "frame.png"
    p.write_bytes(_png_bytes(30))
    calls = []

    def stalled_apple(chunk):
        calls.append(list(chunk))
        raise subprocess.TimeoutExpired(cmd="ocr", timeout=30)

    monkeypatch.setattr(ocr, "engine", lambda: "apple")
    monkeypatch.setattr(ocr, "available", lambda: ["apple"])
    monkeypatch.setattr(ocr, "_apple_run", stalled_apple)

    with pytest.raises(subprocess.TimeoutExpired):
        ocr.read([p])
    assert len(calls) == 2
    assert not ocr.used_rapidocr_fallback(p)


def test_rapidocr_fallback_question_mark_still_refuses_enter(tmp_path, monkeypatch):
    p = tmp_path / "frame.png"
    p.write_bytes(_png_bytes(40))

    monkeypatch.setattr(ocr, "engine", lambda: "apple")
    monkeypatch.setattr(ocr, "available", lambda: ["apple", "rapidocr"])
    monkeypatch.setattr(ocr, "_apple_run", lambda chunk: (_ for _ in ()).throw(subprocess.TimeoutExpired(cmd="ocr", timeout=30)))
    monkeypatch.setattr(ocr, "_rapidocr", lambda path: [{"text": "Format?", "conf": 0.9, "x": 150, "y": 120, "w": 90, "h": 20}])

    text = ocr.text_in(ocr.read([p])[p], (0, 0, 640, 480))
    why = safety.enter_refused("list", text, "OK", body=text)
    assert "question mark" in why


QMARK = {"text": "? Reg. AF Area+AF On", "conf": 0.8, "x": 73, "y": 331, "w": 242, "h": 30}


def _stall_then(answers, p):
    """An Apple helper that stalls on its first two calls (the read's own try and retry), then gives `answers`."""
    calls = []

    def run(chunk):
        calls.append(list(chunk))
        if len(calls) <= 2:
            raise subprocess.TimeoutExpired(cmd="ocr", timeout=30)
        if answers is None:
            raise subprocess.TimeoutExpired(cmd="ocr", timeout=30)
        return json.dumps({"file": str(p), "lines": answers})
    return run, calls


def test_a_question_mark_the_fallback_reads_goes_to_apple_once_more_and_its_text_is_kept(tmp_path, monkeypatch):
    """RapidOCR reads the R V's circled 5 as "?", which the question-mark guard refuses: Apple Vision is asked once
    more, its reading kept, and the frame is no longer a fallback's (ILCE-7RM5, 2026-12-08)."""
    p = tmp_path / "keyset.png"
    p.write_bytes(_png_bytes(20))
    run, calls = _stall_then([dict(QMARK, text="5 Reg. AF Area+AF On", conf=1.0)], p)
    monkeypatch.setattr(ocr, "engine", lambda: "apple")
    monkeypatch.setattr(ocr, "available", lambda: ["apple", "rapidocr"])
    monkeypatch.setattr(ocr, "_apple_run", run)
    monkeypatch.setattr(ocr, "_rapidocr", lambda _p: [dict(QMARK)])
    got = ocr.read([p])
    assert len(calls) == 3
    assert [ln.text for ln in got[p]] == ["5 Reg. AF Area+AF On"]
    assert not safety.rows.question_mark(" ".join(ln.text for ln in got[p]))
    assert not ocr.used_rapidocr_fallback(p)


def test_a_question_mark_the_fallback_reads_stands_when_apple_stalls_again(tmp_path, monkeypatch):
    """Where Apple Vision stalls a third time, RapidOCR's "?" stands and the guard still refuses."""
    p = tmp_path / "keyset.png"
    p.write_bytes(_png_bytes(21))
    run, calls = _stall_then(None, p)
    monkeypatch.setattr(ocr, "engine", lambda: "apple")
    monkeypatch.setattr(ocr, "available", lambda: ["apple", "rapidocr"])
    monkeypatch.setattr(ocr, "_apple_run", run)
    monkeypatch.setattr(ocr, "_rapidocr", lambda _p: [dict(QMARK)])
    got = ocr.read([p])
    assert len(calls) == 3
    assert safety.rows.question_mark(" ".join(ln.text for ln in got[p]))
    assert ocr.used_rapidocr_fallback(p)


def test_a_fallback_reading_with_no_question_mark_asks_apple_nothing_more(tmp_path, monkeypatch):
    p = tmp_path / "menu.png"
    p.write_bytes(_png_bytes(22))
    run, calls = _stall_then(None, p)
    monkeypatch.setattr(ocr, "engine", lambda: "apple")
    monkeypatch.setattr(ocr, "available", lambda: ["apple", "rapidocr"])
    monkeypatch.setattr(ocr, "_apple_run", run)
    monkeypatch.setattr(ocr, "_rapidocr", lambda _p: [dict(QMARK, text="Reg. AF Area+AF On")])
    ocr.read([p])
    assert len(calls) == 2


def test_a_non_ascii_question_mark_triggers_apple_recheck(tmp_path, monkeypatch):
    p = tmp_path / "keyset_spanish.png"
    p.write_bytes(_png_bytes(23))
    run, calls = _stall_then([dict(QMARK, text="5 Reg. AF Area+AF On", conf=1.0)], p)
    monkeypatch.setattr(ocr, "engine", lambda: "apple")
    monkeypatch.setattr(ocr, "available", lambda: ["apple", "rapidocr"])
    monkeypatch.setattr(ocr, "_apple_run", run)
    monkeypatch.setattr(ocr, "_rapidocr", lambda _p: [dict(QMARK, text="¿ Reg. AF Area+AF On")])
    got = ocr.read([p])
    assert len(calls) == 3
    assert [ln.text for ln in got[p]] == ["5 Reg. AF Area+AF On"]
    assert not ocr.used_rapidocr_fallback(p)


def test_a_wedged_apple_recheck_stalls_only_once_per_batch(tmp_path, monkeypatch):
    p1 = tmp_path / "keyset1.png"
    p2 = tmp_path / "keyset2.png"
    p1.write_bytes(_png_bytes(24))
    p2.write_bytes(_png_bytes(25))
    run, calls = _stall_then(None, p1)
    monkeypatch.setattr(ocr, "engine", lambda: "apple")
    monkeypatch.setattr(ocr, "available", lambda: ["apple", "rapidocr"])
    monkeypatch.setattr(ocr, "_apple_run", run)
    monkeypatch.setattr(ocr, "_rapidocr", lambda _p: [dict(QMARK)])
    got = ocr.read([p1, p2])
    assert len(calls) == 3
    assert all(safety.rows.question_mark(" ".join(ln.text for ln in got[p])) for p in (p1, p2))
    assert all(ocr.used_rapidocr_fallback(p) for p in (p1, p2))


@pytest.mark.skipif(sys.platform != "darwin", reason="Apple Vision OCR is macOS-only")
def test_apple_vision_reads_generated_high_contrast_png_on_macos(tmp_path, monkeypatch):
    """Compile (if needed) and invoke the real Apple Vision Swift OCR binary against a generated Pillow PNG."""
    ocr_bin = ocr.OCR_BIN
    if not ocr_bin.is_file():
        swiftc = shutil.which("swiftc")
        if swiftc is None:
            pytest.skip("swiftc is not installed")
        ocr_bin = tmp_path / "ocr"
        subprocess.run([swiftc, "-O", str(ROOT / "kit" / "ocr" / "ocr.swift"), "-o", str(ocr_bin)], check=True)
    monkeypatch.setattr(ocr, "OCR_BIN", ocr_bin)

    img = Image.new("RGB", (480, 140), (20, 20, 20))
    draw = ImageDraw.Draw(img)
    font = ImageFont.load_default(size=42)
    draw.text((28, 42), "File Format", fill=(245, 245, 245), font=font)
    png = tmp_path / "apple_vision_sample.png"
    img.save(png, format="PNG")

    got = ocr.read([png], eng="apple")
    joined = " ".join(ln.text for ln in got[png])
    assert "File" in joined and "Format" in joined, joined


@pytest.mark.skipif(sys.platform != "darwin", reason="Apple Vision OCR is macOS-only")
def test_apple_and_rapidocr_dual_engine_availability_on_macos(tmp_path, monkeypatch):
    """When Apple Vision binary (`kit/ocr/build/ocr`) and RapidOCR are present on macOS, both engines report available."""
    import importlib.util

    ocr_bin = ocr.OCR_BIN
    if not ocr_bin.is_file():
        swiftc = shutil.which("swiftc")
        if swiftc is None:
            pytest.skip("swiftc is not installed")
        ocr_bin = tmp_path / "ocr"
        subprocess.run([swiftc, "-O", str(ROOT / "kit" / "ocr" / "ocr.swift"), "-o", str(ocr_bin)], check=True)
    monkeypatch.setattr(ocr, "OCR_BIN", ocr_bin)

    avail = ocr.available()
    assert "apple" in avail, avail
    if importlib.util.find_spec("rapidocr_onnxruntime") is None:
        pytest.skip("rapidocr_onnxruntime is not installed")
    assert "rapidocr" in avail, avail
    sec = ocr.second()
    assert sec in ("apple", "rapidocr") and sec != ocr.engine(), (ocr.engine(), sec)

    img = Image.new("RGB", (480, 140), (20, 20, 20))
    draw = ImageDraw.Draw(img)
    draw.text((28, 42), "File Format", fill=(245, 245, 245), font=ImageFont.load_default(size=42))
    png = tmp_path / "dual_ocr_sample.png"
    img.save(png, format="PNG")

    for eng in ("apple", "rapidocr"):
        joined = " ".join(ln.text for ln in ocr.read([png], eng=eng)[png])
        assert "File" in joined and "Format" in joined, (eng, joined)

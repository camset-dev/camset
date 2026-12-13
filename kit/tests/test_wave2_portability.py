# SPDX-License-Identifier: MIT
"""Regression tests for Wave 2 mapping-kit portability, OCR decoding, chain safety, and boundary guards."""
from __future__ import annotations

import importlib.util
import json
import os
import stat
import sys
import zipfile
from pathlib import Path
from types import SimpleNamespace

import numpy as np
import pytest

KIT = Path(__file__).resolve().parents[1]
ROOT = KIT.parent
for p in (str(KIT), str(KIT / "provers"), str(KIT / "tools")):
    if p not in sys.path:
        sys.path.insert(0, p)

import chain  # noqa: E402
import setup as kit_setup  # noqa: E402
from camkit import atomic, camset, frames, ocr, provenance, runs, safety, start  # noqa: E402


def _make_enclosed_badge_crop() -> np.ndarray:
    """Build a compact 32x32 bright enclosed square/oval badge with a dark interior hole (>= 10 px)."""
    crop = np.full((32, 32, 3), 15, dtype=np.uint8)
    crop[6:26, 6:26] = (235, 235, 235)
    crop[11:21, 11:21] = (15, 15, 15)
    return crop


def test_ocr_enclosed_badge_classification():
    """_is_enclosed_badge detects compact circled/squared badges with enclosed holes while rejecting open strokes."""
    from PIL import Image, ImageDraw, ImageFont

    closed = _make_enclosed_badge_crop()
    assert ocr._is_enclosed_badge(closed) is True
    assert ocr._is_enclosed_badge(255 - closed) is True

    open_shape = closed.copy()
    open_shape[14:18, 16:31] = (15, 15, 15)
    assert ocr._is_enclosed_badge(open_shape) is False
    assert ocr._is_enclosed_badge(255 - open_shape) is False
    assert ocr._is_enclosed_badge(np.zeros((60, 60, 3), dtype=np.uint8)) is False

    q_im = Image.new("RGB", (28, 30), (15, 15, 15))
    try:
        q_font = ImageFont.load_default(size=24)
    except TypeError:
        q_font = ImageFont.load_default()
    ImageDraw.Draw(q_im).text((5, 2), "?", fill=(235, 235, 235), font=q_font)
    assert ocr._is_enclosed_badge(np.asarray(q_im, dtype=np.uint8)) is False


def test_ocr_image_modes_and_wide_crop(tmp_path):
    """RapidOCR decodes RGBA/LA/P/1-bit images (compositing alpha over black) and recognizes wide label crops."""
    if os.environ.get("CI") != "true" and importlib.util.find_spec("rapidocr_onnxruntime") is None:
        pytest.skip("rapidocr_onnxruntime is not installed")
    from PIL import Image, ImageDraw, ImageFont

    try:
        font = ImageFont.load_default(size=40)
        wide_font = ImageFont.load_default(size=36)
    except TypeError:
        font = ImageFont.load_default()
        wide_font = font

    # White glyph on transparent alpha -> alpha-compositing over black keeps high contrast.
    rgba_white = Image.new("RGBA", (260, 90), (0, 0, 0, 0))
    ImageDraw.Draw(rgba_white).text((20, 20), "FOCUS", fill=(255, 255, 255, 255), font=font)
    p_rgba_white = tmp_path / "rgba_white.png"
    rgba_white.save(p_rgba_white)

    rgba_black = Image.new("RGBA", (260, 90), (255, 255, 255, 255))
    ImageDraw.Draw(rgba_black).text((20, 20), "FOCUS", fill=(0, 0, 0, 255), font=font)
    p_rgba_black = tmp_path / "rgba_black.png"
    rgba_black.save(p_rgba_black)

    la_img = Image.new("LA", (260, 90), (0, 0))
    ImageDraw.Draw(la_img).text((20, 20), "FOCUS", fill=(255, 255), font=font)
    p_la = tmp_path / "la.png"
    la_img.save(p_la)

    rgb_base = rgba_black.convert("RGB")
    p_pal = tmp_path / "palette.png"
    rgb_base.convert("P").save(p_pal)
    p_mono = tmp_path / "mono.png"
    rgb_base.convert("1").save(p_mono)

    for png in (p_rgba_white, p_rgba_black, p_la, p_pal, p_mono):
        joined = " ".join(ln["text"] for ln in ocr._rapidocr(png)).upper()
        assert "FOCUS" in joined, f"{png.name}: got {joined!r}"

    # Wide crop (aspect ~8.8) requires width_height_ratio=-1, min_height=0.
    wide = Image.new("RGB", (526, 60), (255, 255, 255))
    ImageDraw.Draw(wide).text((20, 8), "Multi", fill=(0, 0, 0), font=wide_font)
    p_wide = tmp_path / "wide_multi.png"
    wide.save(p_wide)
    wide_text = " ".join(ln["text"] for ln in ocr._rapidocr(p_wide)).upper()
    assert "MULTI" in wide_text, wide_text


def test_ocr_enclosed_badge_filter_preserves_question_marks(tmp_path, monkeypatch):
    """Leading '?' misreads are stripped only for enclosed badges on 640x480 menu-like screens, never genuine '?'."""
    from PIL import Image

    import camkit.screen as screen_mod

    arr = np.full((480, 640, 3), 15, dtype=np.uint8)
    # Row 1 (y=100..124, x=80..104): enclosed badge.
    arr[102:122, 82:102] = (235, 235, 235)
    arr[107:117, 87:97] = (15, 15, 15)
    # Row 2 (y=180..204, x=80..104): open stroke (not enclosed).
    arr[182:202, 82:102] = (235, 235, 235)
    arr[187:197, 87:103] = (15, 15, 15)

    menu_png = tmp_path / "menu_640x480.png"
    Image.fromarray(arr, mode="RGB").save(menu_png)
    small_png = tmp_path / "small_400x300.png"
    Image.fromarray(arr[:300, :400], mode="RGB").save(small_png)

    fake_found = [
        ([[80, 100], [200, 100], [200, 124], [80, 124]], "? Focus Mode", 0.92),
        ([[80, 180], [220, 180], [220, 204], [80, 204]], "? Reset Camera?", 0.95),
    ]
    monkeypatch.setattr(ocr, "_rapid", lambda _bgr: (fake_found, None))

    screen_kind = ["menu"]
    monkeypatch.setattr(screen_mod, "features", lambda _rgb: {})
    monkeypatch.setattr(screen_mod, "classify", lambda _f: screen_kind[0])

    menu_texts = [ln["text"] for ln in ocr._rapidocr(menu_png)]
    assert menu_texts == ["Focus Mode", "? Reset Camera?"]
    assert safety.rows.question_mark("? Reset Camera?") is True

    # On notice screens or non-640x480 frames, never strip leading '?'.
    screen_kind[0] = "notice"
    assert [ln["text"] for ln in ocr._rapidocr(menu_png)] == ["? Focus Mode", "? Reset Camera?"]
    screen_kind[0] = "menu"
    assert [ln["text"] for ln in ocr._rapidocr(small_png)] == ["? Focus Mode", "? Reset Camera?"]


def test_chain_crash_codes_and_unrestored_run_guard(tmp_path, monkeypatch):
    """was_killed_or_crashed and step_left_unrestored_run stop go_on_after_error on fatal exits or unrestored runs."""
    assert chain.was_killed_or_crashed(-9) is True
    assert chain.was_killed_or_crashed(-15) is True
    for normal in (0, 1, 2, 6):
        assert chain.was_killed_or_crashed(normal) is False

    with monkeypatch.context() as mp:
        mp.setattr(chain.os, "name", "nt")
        assert chain.was_killed_or_crashed(0xC000013A) is True
        assert chain.was_killed_or_crashed(-1073741510) is True
        assert chain.was_killed_or_crashed(0xC0000409) is True
        assert chain.was_killed_or_crashed(3) is False
        assert chain.was_killed_or_crashed(1) is False

    started = 1_700_000_000.0
    assert chain.step_left_unrestored_run(tmp_path / "missing", started) is None

    # 1. Open link without link_close
    r_open = tmp_path / "runs" / "open_only"
    r_open.mkdir(parents=True)
    (r_open / "events.jsonl").write_text(
        json.dumps({"t": started + 1.0, "kind": "link_open", "reply": {"ok": True}}) + "\n",
        encoding="utf-8",
    )
    why = chain.step_left_unrestored_run(tmp_path / "runs", started)
    assert why is not None and "without link_close" in why

    # 2. Clean handoff via run_moved -> run_continued + upload + restore_reconnected + download + link_close
    r_open.joinpath("events.jsonl").write_text(
        "\n".join([
            json.dumps({"t": started + 1.0, "kind": "link_open", "reply": {"ok": True}}),
            json.dumps({"t": started + 1.5, "kind": "run_moved"}),
        ]) + "\n",
        encoding="utf-8",
    )
    r_cont = tmp_path / "runs" / "continued"
    r_cont.mkdir(parents=True)
    (r_cont / "events.jsonl").write_text(
        "\n".join([
            json.dumps({"t": started + 2.0, "kind": "run_continued"}),
            json.dumps({"t": started + 2.1, "kind": "cmd", "cmd": "upload /tmp/a.DAT", "reply": {"ok": True}}),
            json.dumps({"t": started + 2.5, "kind": "restore_reconnected"}),
            json.dumps({"t": started + 2.6, "kind": "cmd", "cmd": "download /tmp/b.DAT", "reply": {"ok": True}}),
            json.dumps({"t": started + 3.0, "kind": "link_close"}),
        ]) + "\n",
        encoding="utf-8",
    )
    assert chain.step_left_unrestored_run(tmp_path / "runs", started) is None

    # 3. Uploaded without confirmed restore reconnection
    (r_cont / "events.jsonl").write_text(
        "\n".join([
            json.dumps({"t": started + 2.0, "kind": "link_open", "reply": {"ok": True}}),
            json.dumps({"t": started + 2.1, "kind": "cmd", "cmd": "upload /tmp/a.DAT", "reply": {"ok": True}}),
            json.dumps({"t": started + 3.0, "kind": "link_close"}),
        ]) + "\n",
        encoding="utf-8",
    )
    why_up = chain.step_left_unrestored_run(tmp_path / "runs", started)
    assert why_up is not None and "restore reconnection" in why_up

    # 4. RESTORE_BY_HAND present blocks continuation
    (tmp_path / "runs" / runs.RESTORE_BY_HAND).write_text("{}", encoding="utf-8")
    why_rbh = chain.step_left_unrestored_run(tmp_path / "runs", started)
    assert why_rbh is not None and runs.RESTORE_BY_HAND in why_rbh


def test_frames_dshow_v4l2_and_hdmi_source_context(tmp_path, monkeypatch):
    """dshow_devices handles (video, audio) + legacy encodings; v4l2_devices disambiguates; HdmiSource closes via with."""
    # DirectShow modern output + non-UTF-8 raw bytes
    raw_stderr = (
        b'nonutf:\x93\r\n'
        b'"Cam Link 4K" (video)\r\n'
        b'"USB3 Capture" (video, audio)\r\n'
        b'"Built-in Mic" (audio)\r\n'
    )
    monkeypatch.setattr(frames.subprocess, "run", lambda *a, **k: SimpleNamespace(stderr=raw_stderr))
    assert frames.dshow_devices() == ["Cam Link 4K", "USB3 Capture"]

    # DirectShow older section format falling back to @device when no friendly names exist
    legacy_stderr = (
        "[dshow] DirectShow video devices (some may be both video and audio devices)\n"
        '[dshow]  "@device_pnp_\\\\?\\usb#vid_0fd9"\n'
        "[dshow] DirectShow audio devices\n"
        '[dshow]  "Desktop Microphone"\n'
    )
    monkeypatch.setattr(frames.subprocess, "run", lambda *a, **k: SimpleNamespace(stderr=legacy_stderr))
    assert frames.dshow_devices() == [r"@device_pnp_\\?\usb#vid_0fd9"]

    # v4l2_devices with index!=0 filtering, missing /dev node skipping, and duplicate card disambiguation
    fake_sys = tmp_path / "sys_v4l2"
    fake_dev = tmp_path / "dev"
    fake_dev.mkdir()
    for name, idx, card, has_dev in (
        ("video0", "0", "Cam Link", True),
        ("video1", "1", "Cam Link", True),
        ("video2", "0", "Cam Link", True),
        ("video3", "0", "Ghost", False),
    ):
        d = fake_sys / name
        d.mkdir(parents=True)
        (d / "index").write_text(idx + "\n", encoding="utf-8")
        (d / "name").write_text(card + "\n", encoding="utf-8")
        if has_dev:
            (fake_dev / name).write_text("", encoding="utf-8")

    real_path = Path

    def fake_path(arg):
        s = str(arg)
        if s == "/sys/class/video4linux":
            return fake_sys
        if s.startswith("/dev/"):
            return fake_dev / s[len("/dev/"):]
        return real_path(arg)

    monkeypatch.setattr(frames, "Path", fake_path)
    got_v4l2 = frames.v4l2_devices()
    assert got_v4l2 == {
        "Cam Link": str(fake_dev / "video0"),
        f"Cam Link ({fake_dev / 'video2'})": str(fake_dev / "video2"),
    }

    # HdmiSource context manager cleans up child process on exit
    src = frames.HdmiSource.__new__(frames.HdmiSource)
    sentinel_proc = object()
    stopped = []
    src.proc = sentinel_proc
    src._running = True
    src._stop = stopped.append
    with src as entered:
        assert entered is src
    assert stopped == [sentinel_proc]
    assert src.proc is None
    assert src._running is False


def test_setup_zip_security_newest_built_and_temp_dir_ownership(tmp_path, monkeypatch):
    """setup.extract blocks empty/dot symlinks and zip-bomb streams; built picks newest mtime; tests_folder guards UID."""
    dest = tmp_path / "extract_dest"
    dest.mkdir()

    for bad_target in ("", "."):
        zpath = tmp_path / f"sym_{'empty' if not bad_target else 'dot'}.zip"
        with zipfile.ZipFile(zpath, "w") as zf:
            zi = zipfile.ZipInfo("app/badlink")
            zi.create_system = 3
            zi.external_attr = (stat.S_IFLNK | 0o777) << 16
            zf.writestr(zi, bad_target.encode("utf-8"))
        with zipfile.ZipFile(zpath, "r") as zf, pytest.raises(kit_setup.Refused):
            kit_setup.extract(zf, dest, dest)

    # Header entry limit AND streaming total-byte cap both refuse oversized archives without partial leftovers.
    entry_zip = tmp_path / "entry_over.zip"
    with zipfile.ZipFile(entry_zip, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        zf.writestr("big.bin", b"A" * 128)
    with monkeypatch.context() as mp:
        mp.setattr(kit_setup, "MAX_ENTRY_BYTES", 64)
        with zipfile.ZipFile(entry_zip, "r") as zf, pytest.raises(kit_setup.Refused, match="exceeds 64 bytes"):
            kit_setup.extract(zf, dest, dest)

    total_zip = tmp_path / "total_over.zip"
    with zipfile.ZipFile(total_zip, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        zf.writestr("a.bin", b"A" * 64)
        zf.writestr("b.bin", b"B" * 64)
    with monkeypatch.context() as mp:
        mp.setattr(kit_setup, "MAX_ENTRY_BYTES", 100)
        mp.setattr(kit_setup, "MAX_TOTAL_BYTES", 100)
        with zipfile.ZipFile(total_zip, "r") as zf, pytest.raises(kit_setup.Refused, match="decompressed size exceeds limit"):
            kit_setup.extract(zf, dest, dest)
    assert not (dest / "b.bin").exists()

    # built() selects newest binary on Windows when both root and Release/ copies exist.
    win_build = tmp_path / "build"
    (win_build / "Release").mkdir(parents=True)
    root_exe = win_build / "camlink.exe"
    rel_exe = win_build / "Release" / "camlink.exe"
    root_exe.write_bytes(b"old")
    rel_exe.write_bytes(b"new")
    os.utime(root_exe, (1_700_000_000, 1_700_000_000))
    os.utime(rel_exe, (1_700_000_100, 1_700_000_100))
    assert kit_setup.built(win_build, "camlink", "Windows") == rel_exe
    os.utime(root_exe, (1_700_000_200, 1_700_000_200))
    assert kit_setup.built(win_build, "camlink", "Windows") == root_exe

    # tests_folder() falls back if shared temp directory is owned by another UID.
    if os.name != "nt" and hasattr(os, "getuid"):
        tmp_root = tmp_path / "systmp"
        tmp_root.mkdir()
        base = tmp_root / kit_setup.TESTS_TMP
        base.mkdir()
        monkeypatch.setattr(kit_setup.tempfile, "gettempdir", lambda: str(tmp_root))
        real_lstat = os.lstat

        def fake_lstat(p):
            if Path(p) == base:
                return SimpleNamespace(st_uid=os.getuid() + 1, st_mode=stat.S_IFDIR | 0o755, st_file_attributes=0)
            return real_lstat(p)

        monkeypatch.setattr(kit_setup.os, "lstat", fake_lstat)
        monkeypatch.setattr(kit_setup, "note", lambda *_a, **_k: None)
        folder, is_fresh = kit_setup.tests_folder()
        try:
            assert is_fresh is True
            assert folder != base
        finally:
            if folder.exists():
                folder.rmdir()


def test_camset_block_validation_and_malformed_json_resilience(tmp_path, monkeypatch):
    """Reversed trailer_checksum ranges are rejected; volatile/block caches tolerate corrupt JSON; MAX_DAT_BYTES caps reads."""
    sample_doc = json.loads((ROOT / "editor" / "definitions" / "ILCE-1M2_fw4.00.json").read_text(encoding="utf-8"))
    for rev in (["0x80", "0x40"], ["end-8", "end-16"]):
        blk = json.loads(json.dumps(sample_doc["camera"]["file"]))
        blk["trailer_checksum"]["over"] = rev
        with pytest.raises(camset.BlockError):
            camset.Block.parse(blk)

    # Malformed and non-dict JSON files under ROOT must not crash dynamic cache loaders.
    cam_dir = tmp_path / "data" / "FAKE_fw1.00"
    def_dir = tmp_path / "editor" / "definitions"
    cam_dir.mkdir(parents=True)
    def_dir.mkdir(parents=True)
    (cam_dir / "camera_FAKE_fw1.00.json").write_text("{corrupt json", encoding="utf-8")
    (def_dir / "FAKE_fw1.00.json").write_text("[]", encoding="utf-8")

    monkeypatch.setattr(camset, "ROOT", tmp_path)
    monkeypatch.setattr(camset, "_VOLATILE_STAMP", None)
    monkeypatch.setattr(camset, "_VOLATILE_CACHE", None)
    monkeypatch.setattr(camset, "_CAMERA_BLOCKS_KEY", None)
    monkeypatch.setattr(camset, "_CAMERA_BLOCKS", None)
    monkeypatch.setattr(camset, "_BLOCKS_BY_KEY", None)
    monkeypatch.setattr(camset, "_BLOCKS", None)
    camset._refresh_volatile_cache()
    camset._ensure_blocks()
    assert camset.camera_blocks() == []

    big_dat = tmp_path / "oversized.DAT"
    big_dat.write_bytes(b"\x00" * 65)
    monkeypatch.setattr(camset, "MAX_DAT_BYTES", 64)
    with pytest.raises(ValueError, match="exceeds maximum CAMSET file limit"):
        camset.read(big_dat)


def test_atomic_provenance_and_start_portability(tmp_path, monkeypatch):
    """atomic_write_text retries transient PermissionError; provenance resolves Windows paths; start checks rapidocr/cmds."""
    calls = [0]
    real_replace = os.replace

    def flaky_replace(src, dst):
        calls[0] += 1
        if calls[0] <= 2:
            raise PermissionError("transient lock")
        real_replace(src, dst)

    monkeypatch.setattr(atomic.os, "replace", flaky_replace)
    monkeypatch.setattr(atomic.time, "sleep", lambda _s: None)
    out = tmp_path / "out.json"
    atomic.atomic_write_text(out, '{"ok": true}\n')
    assert calls[0] == 3
    assert out.read_text(encoding="utf-8") == '{"ok": true}\n'
    assert [p.name for p in tmp_path.iterdir()] == ["out.json"]

    assert provenance._found(r"kit\prove_run.py", ROOT).resolve() == (ROOT / "kit" / "prove_run.py").resolve()
    reloc = tmp_path / "runs" / "ILCE-1M2_fw4.00" / "before.DAT"
    reloc.parent.mkdir(parents=True)
    reloc.write_bytes(b"CAMSET")
    win_rel = r"C:\Users\user\camset\runs\ILCE-1M2_fw4.00\before.DAT"
    assert provenance._found(win_rel, tmp_path / "runs") == reloc
    assert provenance._found(win_rel, reloc.parent) == reloc

    for plat in ("win32", "linux"):
        monkeypatch.setattr(start.sys, "platform", plat)
        assert "rapidocr_onnxruntime" in start.requirements(ROOT)

    win_cmd = start.kit_command("kit/drive.py", "--dry", env={"FOO": "1"}, windows=True)
    assert ".venv\\Scripts\\python" in win_cmd
    assert "kit\\drive.py" in win_cmd
    assert 'set "FOO=1"' in win_cmd
    assert "$env:FOO='1'" in win_cmd

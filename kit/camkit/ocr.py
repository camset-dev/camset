"""OCR for frames: labels and values, never position.

Two engines, chosen by CAMSET_OCR or private/config.json "ocr":
- "apple" (the default on macOS): Apple Vision through kit/ocr/build/ocr. Batch several paths per
  call: each call pays ~0.3 s of start-up, each extra image ~0.1-0.2 s.
- "rapidocr" (the default on Windows and Linux): PaddleOCR's models on ONNX Runtime
  (`pip install rapidocr_onnxruntime`), ~0.2 s an image. Measured against Apple Vision on the
  a1 II's menu pages in docs/PORTING.md.
Both give lines in reading order with pixel boxes from the top left. Results are cached by file
content and engine, the CACHE_MAX used last (a night's run reads tens of thousands of frames, and
 the cache kept every one).
"""
import collections
import hashlib
import json
import os
import subprocess
import sys
import tempfile
import threading
from dataclasses import dataclass
from pathlib import Path

from . import KIT, built, config

OCR_BIN = built(KIT / "ocr" / "build", "ocr")
ENGINES = ("apple", "rapidocr")
APPLE_BATCH = 200          # frames per Apple Vision subprocess invocation
CACHE_MAX = 4096           # frames whose readings the process keeps (a few KB each)
_QMARKS = "?？¿؟"          # same set as camkit.safety.rows.QUESTION_MARKS (avoids a circular import)


class Recent(collections.OrderedDict):
    """A dict that keeps its `most` entries used last: reading one or setting it makes it the newest, and setting one
    past `most` drops the oldest."""

    def __init__(self, most: int):
        super().__init__()
        self.most = most

    def __getitem__(self, key):
        value = super().__getitem__(key)
        self.move_to_end(key)
        return value

    def __setitem__(self, key, value):
        super().__setitem__(key, value)
        self.move_to_end(key)
        while len(self) > self.most:
            self.popitem(last=False)


_cache: Recent = Recent(CACHE_MAX)
_fallback_rapid: Recent = Recent(CACHE_MAX)
_rapid = None
_CACHE_LOCK = threading.Lock()
_RAPID_LOCK = threading.Lock()


def _checked(eng: str) -> str:
    eng = str(eng).strip().lower()
    if eng not in ENGINES:
        raise ValueError(f"OCR engine {eng!r} (CAMSET_OCR or private/config.json \"ocr\"): the kit knows only "
                         "'apple' and 'rapidocr'")
    return eng


def engine() -> str:
    return _checked(os.environ.get("CAMSET_OCR") or config(required=False).get("ocr")
                    or ("apple" if sys.platform == "darwin" else "rapidocr"))


def available() -> list[str]:
    """The engines usable on this machine."""
    out = ["apple"] if sys.platform == "darwin" and OCR_BIN.exists() else []
    try:
        import importlib.util
        if importlib.util.find_spec("rapidocr_onnxruntime"):
            out.append("rapidocr")
    except ImportError:
        pass
    return out


def second() -> str | None:
    """An installed engine other than the configured one: another, independent vote on labels."""
    return next((e for e in available() if e != engine()), None)


@dataclass
class Line:
    text: str
    conf: float
    x: int
    y: int
    w: int
    h: int

    def inside(self, box) -> bool:
        x0, y0, x1, y1 = box
        cx, cy = self.x + self.w / 2, self.y + self.h / 2
        return x0 <= cx <= x1 and y0 <= cy <= y1


def _sha1(path: Path) -> str:
    return hashlib.sha1(Path(path).read_bytes()).hexdigest()


def _key(path: Path, eng: str) -> str:
    return eng + ":" + _sha1(path)


def used_rapidocr_fallback(path: Path) -> bool:
    """Whether `path`'s last OCR read fell back from a stalled Apple Vision call to RapidOCR."""
    with _CACHE_LOCK:
        if not _fallback_rapid:
            return False
    try:
        digest = _sha1(Path(path))
    except OSError:
        return False
    with _CACHE_LOCK:
        return bool(_fallback_rapid.get(digest))


def _apple_run(chunk: list[Path]) -> str:
    return subprocess.run(
        [str(OCR_BIN), *map(str, chunk)],
        capture_output=True,
        text=True,
        encoding="utf-8",
        timeout=max(30, 5 * len(chunk)),
        check=True,
    ).stdout


def _is_enclosed_badge(crop_rgb) -> bool:
    """True when `crop_rgb` contains a compact enclosed circular/square badge (hole inside filled contour),
    as Sony's circled key numbers ①..⑨ produce when RapidOCR misreads them as '?'. Genuine '?`/`？`/`¿`/`؟` glyphs
    are open curves with zero interior holes."""
    import cv2
    import numpy as np

    if crop_rgb is None or crop_rgb.ndim != 3:
        return False
    h, w = crop_rgb.shape[:2]
    if not (12 <= h <= 46 and 12 <= w <= 56):
        return False
    gray = cv2.cvtColor(crop_rgb, cv2.COLOR_RGB2GRAY)
    border = np.concatenate([gray[0, :], gray[-1, :], gray[:, 0], gray[:, -1]])
    pad_val = int(np.median(border)) if border.size else 0
    padded = cv2.copyMakeBorder(gray, 2, 2, 2, 2, cv2.BORDER_CONSTANT, value=pad_val)
    kernel = np.ones((3, 3), np.uint8)
    for flag in (cv2.THRESH_BINARY | cv2.THRESH_OTSU, cv2.THRESH_BINARY_INV | cv2.THRESH_OTSU):
        _, fg = cv2.threshold(padded, 0, 255, flag)
        if fg[0, 0] != 0:
            continue
        contours, _ = cv2.findContours(fg, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_SIMPLE)
        for cnt in contours:
            _, _, bw, bh = cv2.boundingRect(cnt)
            if not (15 <= bw <= 40 and 15 <= bh <= 40):
                continue
            aspect = bw / float(bh)
            if not (0.72 <= aspect <= 1.38):
                continue
            filled = np.zeros_like(fg)
            cv2.drawContours(filled, [cnt], -1, 255, -1)
            area = int(np.count_nonzero(filled))
            if area < 170 or (area / float(bw * bh)) < 0.60:
                continue
            interior = cv2.erode(filled, kernel, iterations=1)
            hole_px = int(np.count_nonzero((interior > 0) & (fg == 0)))
            if hole_px >= 10:
                return True
    return False


def _rapidocr(path: Path) -> list[dict]:
    """One image through RapidOCR, in the Apple helper's shape and reading order."""
    global _rapid
    import numpy as np
    from PIL import Image

    try:
        with Image.open(path) as im:
            if im.mode in ("RGBA", "LA") or (im.mode == "P" and "transparency" in im.info):
                rgba = im.convert("RGBA")
                bg = Image.new("RGBA", rgba.size, (0, 0, 0, 255))
                im = Image.alpha_composite(bg, rgba).convert("RGB")
            else:
                im = im.convert("RGB")
            rgb = np.asarray(im, dtype=np.uint8)
        if rgb.ndim != 3 or rgb.shape[0] <= 0 or rgb.shape[1] <= 0 or rgb.shape[2] < 3:
            raise ValueError(f"unexpected image shape {rgb.shape}")
        bgr = np.ascontiguousarray(rgb[:, :, :3][:, :, ::-1])
    except Exception as e:
        raise RuntimeError(f"RapidOCR could not decode {path}: {e}") from e

    try:
        with _RAPID_LOCK:
            if _rapid is None:
                from rapidocr_onnxruntime import RapidOCR
                _rapid = RapidOCR(width_height_ratio=-1, min_height=0)
            found, _ = _rapid(bgr)
    except Exception as e:
        raise RuntimeError(f"RapidOCR failed on {path}: {e}") from e

    lines = []
    for box, text, score in found or []:
        xs, ys = [int(round(p[0])) for p in box], [int(round(p[1])) for p in box]
        lines.append({"text": text.strip(), "conf": float(score), "x": min(xs), "y": min(ys),
                      "w": max(xs) - min(xs), "h": max(ys) - min(ys)})
    rows: list[list[dict]] = []            # the helper's order: lines within 8 px of each other share a row
    for ln in sorted(lines, key=lambda ln: ln["y"]):
        if rows and abs(rows[-1][0]["y"] - ln["y"]) <= 8:
            rows[-1].append(ln)
        else:
            rows.append([ln])
    ordered = [ln for row in rows for ln in sorted(row, key=lambda ln: ln["x"])]

    if rgb.shape[:2] == (480, 640) and any(
        ln["text"] and ln["text"][0] in _QMARKS
        and ln["y"] >= 50 and ln["y"] + ln["h"] <= 415 and 56 <= ln["x"] <= 395
        for ln in ordered
    ):
        from . import screen as _screen
        if _screen.classify(_screen.features(rgb[:, :, :3])) in (
            "menu", "keyset", "picker", "list", "sidelist", "table"
        ):
            cleaned = []
            for ln in ordered:
                txt = ln["text"]
                if (txt and txt[0] in _QMARKS
                        and ln["y"] >= 50 and ln["y"] + ln["h"] <= 415 and 56 <= ln["x"] <= 395):
                    y0 = max(0, ln["y"] - 2)
                    y1 = min(480, ln["y"] + ln["h"] + 2)
                    x0 = max(0, ln["x"] - 2)
                    if txt in tuple(_QMARKS):
                        x1 = min(640, ln["x"] + max(ln["w"], ln["h"]) + 4)
                        if _is_enclosed_badge(rgb[y0:y1, x0:x1, :3]):
                            continue
                    elif len(txt) >= 2 and txt[0] in _QMARKS and txt[1].isspace():
                        badge_w = min(ln["w"], ln["h"] + 6)
                        x1 = min(640, ln["x"] + badge_w + 4)
                        if _is_enclosed_badge(rgb[y0:y1, x0:x1, :3]):
                            rest = txt[1:].lstrip()
                            if not rest:
                                continue
                            shift = min(ln["w"], badge_w)
                            ln = {**ln, "text": rest, "x": ln["x"] + shift, "w": max(1, ln["w"] - shift)}
                cleaned.append(ln)
            return cleaned
    return ordered


def read(paths, eng: str | None = None) -> dict[Path, list[Line]]:
    paths = [Path(p) for p in paths]
    eng = engine() if eng is None else _checked(eng)
    keys = {p: _key(p, eng) for p in paths}
    with _CACHE_LOCK:
        have = {keys[p]: _cache[keys[p]] for p in paths if keys[p] in _cache}     # this call's, whatever the cache drops
    todo = [p for p in paths if keys[p] not in have]
    if todo and eng == "rapidocr":
        for p in todo:
            lines = _rapidocr(p)
            with _CACHE_LOCK:
                have[keys[p]] = _cache[keys[p]] = lines
    elif todo:
        for i in range(0, len(todo), APPLE_BATCH):
            chunk = todo[i:i + APPLE_BATCH]
            try:
                try:
                    out = _apple_run(chunk)
                except subprocess.TimeoutExpired:
                    out = _apple_run(chunk)
            except subprocess.TimeoutExpired:
                if "rapidocr" not in available():
                    raise
                print(
                    f"Apple Vision OCR stalled twice on {len(chunk)} frame(s); falling back to RapidOCR",
                    file=sys.stderr,
                    flush=True,
                )
                recheck_stalled = False
                for p in chunk:
                    rkey = _key(p, "rapidocr")
                    with _CACHE_LOCK:
                        cached = _cache.get(rkey)
                    lines = _rapidocr(p) if cached is None else cached
                    sha1 = _sha1(p)
                    with _CACHE_LOCK:
                        _cache[rkey] = lines
                        have[keys[p]] = lines
                        _fallback_rapid[sha1] = True
                    if (not recheck_stalled
                            and any(q in ln["text"] for ln in lines for q in _QMARKS)
                            and not _recheck_apple(p, keys[p], sha1, have)):
                        recheck_stalled = True
                continue
            found, failed = _apple_lines(out, chunk)
            with _CACHE_LOCK:
                for p, lines in found.items():
                    have[keys[p]] = _cache[keys[p]] = lines
                    _fallback_rapid.pop(_sha1(p), None)
            if failed:
                raise RuntimeError(failed)
    return {p: [Line(**ln) for ln in have[keys[p]]] for p in paths}


def _recheck_apple(p: Path, key: str, sha1: str, have: dict) -> bool:
    """RapidOCR reads a circled digit (the ILCE-7RM5's Custom Key rows, 2026-12-08) as "?", which the question-mark
    guard (camkit.safety.rows.question_mark) rightly refuses, stopping the run: such a frame goes to Apple Vision once
    more, the configured reader. Its text is kept where it answers, the frame no longer a fallback's; where it stalls
    again or fails, RapidOCR's "?" stands and the press stays refused. The guard itself is unchanged. Returns False when
    the helper stalled, failed or gave no reading (so a batch skips further single-frame retries)."""
    try:
        found, _ = _apple_lines(_apple_run([p]), [p])
    except (subprocess.TimeoutExpired, subprocess.CalledProcessError):
        return False
    if p not in found:
        return False
    print(f"RapidOCR read a '?' on {p.name}; Apple Vision answered on a further try, its text kept", file=sys.stderr,
          flush=True)
    with _CACHE_LOCK:
        have[key] = _cache[key] = found[p]
        _fallback_rapid.pop(sha1, None)
    return True


def _apple_lines(out: str, todo: list) -> tuple:
    """({path: its lines}, why the others have none, or "") from the Apple helper's output, one JSON line per image
    naming its "file": matched by that name, so a line the helper or a library prints in between, or an image it
    skips, never puts one frame's text on another. A line carrying "error" (an image the helper could not read, or
    Vision failed on) is a failed reading, never a frame without text, as is an image the output names nowhere; the
    helper's own words say why, also from an error line that names no file."""
    by_file, errors, unnamed = {}, {}, []
    for line in out.splitlines():
        try:
            got = json.loads(line)
        except ValueError:
            continue
        if not isinstance(got, dict):
            continue
        name = str(got["file"]) if "file" in got else None
        if got.get("error"):
            if name is None:
                unnamed.append(str(got["error"]))
            else:
                errors.setdefault(name, str(got["error"]))
        elif name is not None and isinstance(got.get("lines"), list):
            by_file.setdefault(name, got["lines"])
    found = {p: by_file[str(p)] for p in todo if str(p) in by_file}
    failed = [p for p in todo if str(p) not in by_file]
    if not failed:
        return found, ""
    each = [f"{p} ({errors.get(str(p), 'no reading')})" for p in failed[:3]]
    said = f"; the helper said: {'; '.join(dict.fromkeys(unnamed))}" if unnamed else ""
    return found, (f"the OCR helper could not read {', '.join(each)}{' ...' if len(failed) > 3 else ''}{said}")


def text_in(lines: list[Line], box) -> str:
    """Text whose centre lies in box (x0, y0, x1, y1), reading order, joined by spaces."""
    return " ".join(ln.text for ln in lines if ln.inside(box)).strip()


def read_crop(image, box, scale: int = 2) -> str:
    """Fallback OCR on a scaled crop of `box` (x0, y0, x1, y1) when full-frame OCR drops isolated text."""
    if image is None or engine() not in available():
        return ""
    x0, y0, x1, y1 = box
    sub = image[y0:y1, x0:x1]
    if sub.size == 0:
        return ""
    inner = sub[5:-5, 5:-5]
    if inner.size == 0:
        return ""
    ax = (0, 1) if inner.ndim >= 3 else None
    if int((inner.max(axis=ax).astype(int) - inner.min(axis=ax).astype(int)).max()) < 40:
        return ""
    from PIL import Image
    with tempfile.TemporaryDirectory() as d:
        crop_path = Path(d) / "crop.png"
        Image.fromarray(sub).resize((sub.shape[1] * scale, sub.shape[0] * scale)).save(crop_path)
        lines = read([crop_path])[crop_path]
    return " ".join(ln.text for ln in lines).strip()

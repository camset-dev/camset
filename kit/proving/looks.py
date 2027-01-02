"""Creative Look's panels: each look's eight parameters on their scales (the marker's place, checked against the
cell's number), and a custom slot's base look by the code in its title. A cell that does not read as the value chosen
is read by the vision reader before the row fails (look_checked; the owner)."""
import json
import os
import re
import tempfile
import time
from pathlib import Path

from camkit import camset, ocr, screen
from camkit.vlm import PROMPTS
from runner import changes_of

from .base import Failed
from .nav import after_download, move_to, to_row
from .options import icon_index
from .screens import ask_second, later, place, same_place, settled, vlm_option

LOOK_PARAMS = range(1, 9)          # the panel's cells after the look itself: Contrast ... Clarity


def scale_end(text: str) -> int | None:
    """A scale end's number. The camera draws each end as one digit, signed on a symmetric scale ("+9", "-9") and not
    on the others ("9", "0", "5", "1"), so the end is the last digit read: what OCR reads before it is the sign, a
    tick mark, or the plus itself read as a digit ("49" for "+9", Highlights which made the scale 9..49 and
    the walk press Down twenty times from 0)."""
    d = re.sub(r"\D", "", text or "")
    return int(d[-1]) if d else None


_SEEN: dict = {}       # run folder -> its scales_seen, for as long as the run's process lives


def scales_seen(run) -> dict | None:
    """The run's {(cell, tick count): every scale both ends of that cell's parameter were read as beside that many
    ticks} (look_cell gathers it, scale_from_ticks trusts it), kept for the run's process: prove_run.py makes one Run
    for all its jobs, so a look proved later can use what the earlier ones showed of the same parameter. A run resumed
    in a new process gathers it again. None for no run (a check off the camera): nothing is gathered, and the ticks
    never answer."""
    return None if run is None else _SEEN.setdefault(str(run.dir), {})


def scale_from_ticks(ticks: int | None, lo: int | None, hi: int | None, seen: set | None) -> tuple:
    """(low, high) of a scale whose end OCR missed, from its tick marks alone, or (lo, hi) as they came. The ticks
    answer only when all three hold:
    - their count alone leaves one scale on the a1 II's panel (this menu generation's: one tick a step, one digit an
      end, a scale below zero symmetric), so 19 ticks are -9..+9 and 10 are 0..9; 5 fit seven scales (0..4, 1..5 ...
      5..9, -2..+2) and never answer;
    - every end OCR read agrees with that scale (`hi` the top's number, `lo` the bottom's digit, its sign unread:
      scale_end). An end only vetoes, never chooses: a "5" read as "6" over five ticks would have made the scale 2..6;
    - this run has read both ends of this parameter beside that many ticks, as that scale and no other (`seen`, the
      scales look_cell kept for the cell and count): the body has shown it draws this scale so, and another parameter
      with as many ticks proves nothing of this one. Without that, the scale stays unread and the row stops, as before.
    Apple's OCR since macOS 27.2 misses an end on about half of the a1 II's look frames. The marker's
    value on a scale an end chose is no second reading of it: the cell's number comes from the same OCR, in the same
    typeface, and at the scale's end shows the very digit the end shows."""
    if not ticks or not seen:
        return lo, hi
    span = ticks - 1
    fits = [(a, a + span) for a in range(-9, 10 - span) if a >= 0 or a == -(a + span)]
    if len(fits) != 1:
        return lo, hi
    (a, b), = fits
    if hi not in (None, b) or lo not in (None, abs(a)) or seen != {(a, b)}:
        return lo, hi
    return a, b


def _scale_end_crop(f, box, scale: int = 3, pad: int = 20, y_max: int | None = None) -> str:
    """OCR a crop of frame `f` (optionally padded with a black border and upscaled), filtering lines above `y_max`."""
    from PIL import Image

    path = Path(tempfile.gettempdir()) / f"camkit_look_end_{os.getpid()}.png"
    try:
        arr = getattr(f, "image", None)
        im = Image.fromarray(arr) if arr is not None else Image.open(f.path)
        crop = im.crop(box)
        if pad:
            bg = Image.new("RGB", (crop.width + 2 * pad, crop.height + 2 * pad), (0, 0, 0))
            bg.paste(crop, (pad, pad))
            crop = bg
        if scale > 1:
            crop = crop.resize((crop.width * scale, crop.height * scale), Image.Resampling.BICUBIC)
        crop.save(path)
        lines = ocr.read([path])[path]
    except Exception:
        return ""
    finally:
        path.unlink(missing_ok=True)
    if y_max is not None:
        lines = [ln for ln in lines if ln.y / scale - pad + box[1] < y_max]
    return " ".join(ln.text for ln in lines).strip()


TILED = ((3, 2), (4, 1), (5, 2))        # a lone number's three readings: (how many times over, enlarged by)
SCALE_END_BOXES = ((612, 86, 638, 116), (612, 228, 638, 258))      # the scale's top and bottom numbers, without its ticks
CELL_ICON = 40                  # the px a cell's icon takes at its left, before an unsigned number


def lone_number(f, box) -> str:
    """The short number ("0", "4", "-9") alone in `box` of frame `f`, or "". Apple's OCR returns nothing for a lone
    digit (the RX1R III's "0" under Fade's, Sharpness' and Clarity's scales, most unsigned cells), but reads the same
    digit repeated: cut to its light ink, dark on white, it is laid side by side three, four and five times. Only when
    every reading is that one number over and over, as many times as it was laid, is it read."""
    import numpy as np
    from PIL import Image

    got = set()
    with tempfile.TemporaryDirectory() as d:
        pages = {}
        try:
            arr = getattr(f, "image", None)
            im = Image.fromarray(arr) if arr is not None else Image.open(f.path)
            light = np.asarray(im.convert("RGB").crop(box)).min(axis=2)          # orange has no blue: dark
            ys, xs = np.nonzero(light > 110)
            if not len(ys):
                return ""
            ink = Image.fromarray(255 - light[max(ys.min() - 3, 0):ys.max() + 4, max(xs.min() - 3, 0):xs.max() + 4])
            for times, scale in TILED:
                page = Image.new("L", (ink.width * times + 40, ink.height + 40), 255)
                for i in range(times):
                    page.paste(ink, (20 + i * ink.width, 20))
                path = Path(d) / f"lone_{times}.png"
                page.resize((page.width * scale, page.height * scale), Image.Resampling.BICUBIC).save(path)
                pages[path] = times
            lines = ocr.read(list(pages))
            for path, times in pages.items():
                t = re.sub(r"\s", "", "".join(ln.text for ln in lines[path])).replace("\u2212", "-")
                m = re.fullmatch(rf"([+\-]?\d)\1{{{times - 1}}}", t)
                got.add(m.group(1) if m else "")
        except Exception:
            return ""
    return got.pop() if len(got) == 1 else ""


def _reader_scale(f) -> tuple[str, str]:
    """Ask the vision reader for a look panel's vertical scale ends when OCR misses them. Returns ('', '') on fake frames."""
    try:
        data = f.path.read_bytes()
        if data[:4] != b"\x89PNG":
            return "", ""
        v = ask_second(data, PROMPTS["lookscale.v2"], timeout=30)
    except Exception:
        return "", ""
    if not isinstance(v, dict):
        return "", ""
    return str(v.get("top") or "").strip(), str(v.get("bottom") or "").strip()


def _apply_scale_rules(top: str, hi: int | None, lo: int | None, ticks: int | None,
                       seen: dict | None, here: tuple) -> tuple[int | None, int | None, str | None]:
    """Infer symmetry ('+9'/'-9' or matching ends) and validate against `ticks`."""
    both = hi is not None and lo is not None
    if hi is not None and (top.lstrip().startswith("+") or (lo == hi and hi > 0)):
        lo = -hi
    how = None if lo is None or hi is None else "ends"
    if how and ticks:
        if both and seen is not None:
            seen.setdefault(here, set()).add((lo, hi))
        if ticks != hi - lo + 1:
            return None, None, None
    return lo, hi, how


def look_cell(cam, known=None, seen=None) -> tuple:
    """(value in the active cell or None, the parameter's name, the scale's (low, high), the value the ▶ marker shows,
    how the scale was read: "ends", "ticks", or None when it is unread or `known` stands in for it). The scale's ends
    on the a1 II's panel are "+9"/"-9", "9"/"0", "5"/"1" (a tick mark reads as "-" before an end that is not
    negative), one digit each (scale_end). Where the screen counted the scale's ticks (screen._look_ticks), ends that
    give a scale of another number of steps leave it unread (a tick read as "+" would make 1..5's "5" a -5..+5), both
    ends read are kept in `seen` (scales_seen) under the lit cell and the ticks beside them, and an end OCR missed may
    come from the ticks (scale_from_ticks) or the vision reader (`lookscale.v2`). A frame with no cell lit names no
    parameter: it keeps nothing and takes no scale from the ticks (its ends alone may give one, still held to the ticks
    beside them)."""
    s, f = cam.read(), cam.frame
    lines = ocr.read([f.path])[f.path]
    c = screen.LOOK_CELLS
    txt = ocr.text_in(lines, (c[s.field], 350, c[s.field + 1], 404)).strip() if s.field is not None else ""
    m = re.search(r"([+\-±*]?)\s*(\d+)\s*$", txt)
    if m is None and s.field is not None:
        txt = (lone_number(f, (c[s.field] + CELL_ICON, 362, c[s.field + 1] - 3, 392))
               or _scale_end_crop(f, (c[s.field], 350, c[s.field + 1], 404), 3))
        m = re.search(r"([+\-±*]?)\s*(\d+)\s*$", txt)
    val = None if not m else int(m.group(2)) * (-1 if m.group(1) == "-" else 1)
    top, bot = (ocr.text_in(lines, b).strip() for b in ((586, 80, 640, 120), (586, 220, 640, 262)))
    hi, lo = scale_end(top), scale_end(bot)
    if hi is None:
        cropped = _scale_end_crop(f, (605, 80, 640, 120), 3)
        if scale_end(cropped) is None:
            # tick-bar anchor recovers lone "1"/"0" if isolated digit was skipped; strip leading sign from tick
            cropped = re.sub(r"^\D+", "", _scale_end_crop(f, (586, 84, 636, 118), 2))
        if scale_end(cropped) is not None:
            top, hi = cropped, scale_end(cropped)
    if lo is None:
        cropped = _scale_end_crop(f, (605, 224, 638, 258), 3)
        if scale_end(cropped) is None:
            cropped = _scale_end_crop(f, (586, 228, 636, 254), 2)
        if scale_end(cropped) is None:
            # keeping the [−] button below as context lets Apple OCR keep isolated "1" / "0"
            cropped = _scale_end_crop(f, (560, 220, 640, 340), scale=1, pad=0, y_max=262)
        if scale_end(cropped) is not None:
            bot, lo = cropped, scale_end(cropped)
    if hi is None and scale_end(alone := lone_number(f, SCALE_END_BOXES[0])) is not None:
        top, hi = alone, scale_end(alone)
    if lo is None and scale_end(alone := lone_number(f, SCALE_END_BOXES[1])) is not None:
        bot, lo = alone, scale_end(alone)
    here = (s.field, s.ticks)
    if s.field is None:
        seen = None                         # no cell lit: no parameter to keep evidence for, or to take it from
    lo, hi, how = _apply_scale_rules(top, hi, lo, s.ticks, seen, here)
    if not how:
        got = scale_from_ticks(s.ticks, lo, hi, seen.get(here) if seen is not None else None)
        if None not in got:
            (lo, hi), how = got, "ticks"
    if not how:
        vt, vb = _reader_scale(f)
        if hi is None and scale_end(vt) is not None:
            top, hi = re.sub(r"^-\s*", "", vt), scale_end(vt)
        if lo is None and scale_end(vb) is not None:
            bot, lo = vb, scale_end(vb)
        lo, hi, how = _apply_scale_rules(top, hi, lo, s.ticks, seen, here)
    if known and (lo is None or hi is None or (lo, hi) != tuple(known)):
        (lo, hi), how = known, None         # the scale this parameter showed first (its ends unread now)
    name = ocr.text_in(lines, (130, 285, 520, 335)).strip()
    mark = None
    if s.marker is not None and hi is not None and lo is not None:
        mark = round(lo + (240 - s.marker) / 140 * (hi - lo))
    return val, name, (lo, hi), mark, how


def look_value(cam, known=None, seen=None):
    """(the active cell's value, the parameter's name, the scale, how the scale was read: look_cell). The value is
    where the ▶ marker sits on the scale (geometry, not text), checked against the size of the number in the cell when
    OCR reads one; OCR loses the minus sign ("•9" for -9, Contrast), so the sign is the marker's. Without
    a marker, the cell's text."""
    for _ in range(2):
        val, name, rng, mark, how = look_cell(cam, known, seen)
        if val is not None and None not in rng and not rng[0] <= val <= rng[1]:
            val = None                       # an icon read as a digit ("49" for 9): off the scale, ignored
        if mark is not None and (val is None or abs(abs(val) - abs(mark)) <= 1):
            return mark, name, rng, how
        if mark is None and val is not None:
            return val, name, rng, how
        time.sleep(0.4)
        cam.refresh("reread")
    return None, name, rng, how


def reader_cell(cam) -> int | None:
    """The active cell's number as the vision reader reads it: the panel asked as a row of number boxes
    (PROMPTS["fields"], through screens.ask_second as every prover asks it), the orange box's value with its sign,
    "±0" as 0. None when the reader cannot be asked or does not say."""
    try:
        v = ask_second(cam.frame.path.read_bytes(), PROMPTS["fields"], timeout=60)
    except Exception:
        return None
    fields, active = (v.get("fields"), v.get("active")) if isinstance(v, dict) else (None, None)
    if not isinstance(fields, list) or isinstance(active, bool) or not isinstance(active, int) \
            or not 0 <= active < len(fields):
        return None
    m = re.search(r"([+\-\u2212±]?)\s*(\d+)", str(fields[active]))
    if not m:
        return None
    return -int(m.group(2)) if m.group(1) in ("-", "\u2212") else int(m.group(2))


def reader_on_scale(cam, scale) -> tuple:
    """(the vision reader's value of the active cell, or None, and what it read in words): None as well when the value
    is off the scale (lo, hi), which no cell can show, so a reading such as 12 on -9..+9 never sets a walk's press
    count."""
    seen = reader_cell(cam)
    if seen is None:
        return None, "nothing"
    lo, hi = scale
    if None not in (lo, hi) and not lo <= seen <= hi:
        return None, f"{seen}, off the scale {lo}..{hi}"
    return seen, str(seen)


def look_checked(cam, read, want, what: str, scale) -> tuple:
    """(the cell's value, how it was read) when OCR and the marker give `read` and the walk wants `want` on `scale`:
    read itself when they agree; else, before the row fails, the vision reader's reading of the active cell, which
    decides when it gives one on the scale (the owner: ask the reader before failing a row; it reads the
    short digits OCR drops), else read. The words name both readings for the failure and the log."""
    if read == want:
        return read, ""
    seen, words = reader_on_scale(cam, scale)
    said = f"OCR and the marker read {read}, the vision reader {words}"
    print(f"   {what}: {said} (wanted {want}, {cam.frame.path.name})", flush=True)
    return (read if seen is None else seen), said


def open_look_panel(cam, job, top, row_place, name: str, again: bool):
    """From the Creative Look row (or back to it, `again`): Right into the carousel, Down to the job's
    look, Right into its parameter panel."""
    path, L, labels = job["path"], job["look"], job["labels"]
    if again:
        to_row(cam, path, top, row_place)
        if not same_place(place(cam), row_place):
            raise Failed(f"{name}: back at the row, the page or cursor row is not the one proved before")
    cam.press("right")
    if cam.read().kind != "dialog":
        raise Failed(f"{name}: Right opened {cam.read().kind}, not the carousel")
    # a custom slot's icon shows the look it is based on, so once its base has changed it can look
    # like a preset ("1 VV2" vs "VV2"). The first opening committed the slot as the look in
    # use, and the carousel opens on the look in use: base-look jobs go straight in after that
    if not ((again and job["kind"] == "lookbase") or job.get("in_use")):
        cur = icon_index(cam, job)
        if cur is None:
            raise Failed(f"{name}: could not tell which look the carousel is on")
        move_to(cam, cur, L, len(labels), "dialog")
        if icon_index(cam, job) != L:
            raise Failed(f"{name}: the carousel is not on look {L}")
    cam.press("right")
    if cam.read().kind != "look":
        raise Failed(f"{name}: Right opened {cam.read().kind}, not the look's panel")


def look_to_cell(cam, p: int, name: str):
    for _ in range(12):
        f = cam.read().field
        if f == p:
            return
        cam.press("right" if f is None or f < p else "left")
    raise Failed(f"{name}: never reached cell {p}")


LOOK_CODES = ("ST", "PT", "NT", "VV", "VV2", "FL", "FL2", "FL3", "IN", "SH", "BW", "SE")   # base looks, Down order

_LOOK_LABEL_TO_CODE = (
    (re.compile(r"\b(?:VV2|V2|Vivid\s*2)\b", re.I), "VV2"),
    (re.compile(r"\b(?:FL2|Film\s*2)\b", re.I), "FL2"),
    (re.compile(r"\b(?:FL3|Film\s*3)\b", re.I), "FL3"),
    (re.compile(r"\b(?:ST|Standard)\b", re.I), "ST"),
    (re.compile(r"\b(?:PT|Portrait)\b", re.I), "PT"),
    (re.compile(r"\b(?:NT|Neutral)\b", re.I), "NT"),
    (re.compile(r"\b(?:VV|Vivid)\b", re.I), "VV"),
    (re.compile(r"\b(?:FL|Film)\b", re.I), "FL"),
    (re.compile(r"\b(?:IN|Instant)\b", re.I), "IN"),
    (re.compile(r"\b(?:SH|Soft\s*Highkey)\b", re.I), "SH"),
    (re.compile(r"\b(?:BW|Black\s*&\s*White)\b", re.I), "BW"),
    (re.compile(r"\b(?:SE|Sepia)\b", re.I), "SE"),
)


def custom_look_indices(labels: list[str] | None) -> list[int]:
    """Return 0-based menu indices of Creative Look Custom slots from mapped labels."""
    if not labels:
        return []
    customs = [i for i, lab in enumerate(labels) if re.search(r"\bcustom\b", str(lab or ""), re.I)]
    if customs:
        return customs
    return list(range(len(LOOK_CODES), len(labels))) if len(labels) > len(LOOK_CODES) else []


def base_look_codes(labels: list[str] | None) -> tuple[str, ...]:
    """Extract ordered built-in Creative Look codes (e.g. 10 without FL2/FL3, or 12 with) from mapped labels."""
    if not labels:
        return LOOK_CODES
    customs = set(custom_look_indices(labels))
    codes: list[str] = []
    for i, lab in enumerate(labels):
        if i in customs:
            continue
        text = str(lab or "").strip()
        if not text or text == "-":
            continue
        code = next((c for pat, c in _LOOK_LABEL_TO_CODE if pat.search(text)), None)
        if code and code not in codes:
            codes.append(code)
    return tuple(codes) if len(codes) >= 2 else LOOK_CODES


def look_title(cam) -> str | None:
    """The base look a custom slot's panel shows: the code in its orange title ("SE(Sepia)")."""
    t = ocr.text_in(ocr.read([cam.frame.path])[cam.frame.path], (0, 55, 640, 115)).replace(" ", "").upper()
    m = re.match(r"(VV2|FL2|FL3|ST|PT|NT|VV|FL|IN|SH|BW|SE)\b|(VV2|FL2|FL3|ST|PT|NT|VV|FL|IN|SH|BW|SE)\(", t)
    return (m.group(1) or m.group(2)) if m else None


def prove_look_base(cam, link, run, job, base_path: Path, out, top=None) -> Path:
    """A custom Creative Look slot's base look, its panel's first cell: Up/Down step through the
    built-in looks (round) and the title follows. Each other look, then the one it had, OK, download,
    diff (that last diff must be empty). Opening the panel commits the slot as the Creative Look, so
    the job downloads its own base first."""
    path, L = job["path"], job["look"]
    codes = tuple(job.get("base_codes") or LOOK_CODES)
    n = len(codes)
    slot_num = job.get("custom_slot") or (L - n + 1)
    name = f"Creative Look custom slot {slot_num}"
    row_place = place(cam)
    open_look_panel(cam, job, top, row_place, name, False)
    base_path = link.download(f"look{L}-base-base")
    after_download(cam, time.monotonic())
    base = camset.read(base_path)
    open_look_panel(cam, job, top, row_place, name, True)
    look_to_cell(cam, 0, name)
    held = look_title(cam)
    if held is None:
        raise Failed(f"{name}: cannot read the base look ({cam.frame.path.name})")
    if held not in codes:
        codes = tuple([*codes, held])
        n = len(codes)
    h = codes.index(held)
    order = [i for i in range(n) if i != h] + [h]
    print(f"{name}: base look {held}; proving {[codes[i] for i in order]}", flush=True)
    last, cur, first = base_path, h, True
    for t in order:
        if not first:
            open_look_panel(cam, job, top, row_place, name, True)
            look_to_cell(cam, 0, name)
            if look_title(cam) != codes[cur]:
                raise Failed(f"{name}: the panel shows {look_title(cam)}, the last OK chose {codes[cur]}")
        first = False
        move_to(cam, cur, t, n, "look")
        if look_title(cam) != codes[t]:
            raise Failed(f"{name}: the title reads {look_title(cam)}, not {codes[t]}")
        shown = ocr.text_in(ocr.read([cam.frame.path])[cam.frame.path], (0, 55, 640, 115)).strip()
        chosen, seen_vlm = cam.frame.path.name, later(vlm_option, cam)
        cam.press("enter")
        s = cam.read()
        if s.kind == "notice":
            raise Failed(f"{name}: after OK a notice came up ({cam.frame.path.name})")
        if s.kind != "shooting" and not same_place(place(cam), row_place):
            raise Failed(f"{name}: after OK the screen is {s.kind} ({cam.frame.path.name}), not the row")
        dat = link.download(f"look{L}-base-{codes[t]}")
        done = time.monotonic()
        changes = camset.diff(base, camset.read(dat))
        rec = {"path": path, "kind": "lookbase", "option": job["option"], "look": L, "index": t,
               "label": codes[t], "shown": shown, "chosen_frame": chosen, "vlm": settled(seen_vlm),
               "dat": dat.name, "base": base_path.name, "applied": True,
               "changes": changes_of(changes)}
        out.write(json.dumps(rec) + "\n")
        out.flush()
        brief = ", ".join(f"{ch.key} {ch.before!r}->{ch.after!r}" for ch in changes[:5]) or "no change"
        print(f"   {codes[t]:4s} {brief}", flush=True)
        last, cur = dat, t
        after_download(cam, done)
        if t == h and changes:
            raise Failed(f"{name}: back on {held}, {len(changes)} records still differ")
    to_row(cam, path, top, row_place)
    return last


def prove_look_row(cam, link, run, job, base_path: Path, out, top=None) -> Path:
    """One Creative Look's eight parameters: for each, the range its scale shows, then the lowest,
    middle and highest values (Up raises), OK, download, diff, and back to the value it had (that
    last diff must be empty). Opening a look's panel commits the look, so the job first downloads
    its own base. A cell with no arrows (BW Saturation) cannot move and is noted as fixed. The panel's
    Reset is never pressed (a guarded key). Each proof says how the scale was read ("range_from": "ends" or "ticks",
    look_cell)."""
    path, L, labels = job["path"], job["look"], job["labels"]
    name = f"Creative Look {labels[L]!r}"
    row_place = place(cam)
    scales = scales_seen(run)

    def open_panel(again: bool):
        open_look_panel(cam, job, top, row_place, name, again)

    def to_cell(p):
        look_to_cell(cam, p, name)

    open_panel(False)
    base_path = link.download(f"look{L}-base")            # the look is committed now
    after_download(cam, time.monotonic())
    base = camset.read(base_path)
    last = base_path
    for p in LOOK_PARAMS:
        open_panel(True)
        to_cell(p)
        g = cam.read().glyphs
        start, pname, (lo, hi), range_from = look_value(cam, seen=scales)
        unread = ""
        if start is None and None not in (lo, hi):
            start, words = reader_on_scale(cam, (lo, hi))     # OCR read no value: the vision reader before the row fails
            unread = f" (the vision reader: {words})" if start is None else ""
        if not (g.get("up") or g.get("down")):
            print(f"{name} {pname or p}: fixed at {start}", flush=True)
            out.write(json.dumps({"path": path, "kind": "look", "option": job["option"], "look": L, "field": p,
                                  "param": pname, "index": [L, p, "back"], "fixed": True, "value": start,
                                  "changes": [], "applied": True}) + "\n")
            out.flush()
            # MENU from the panel steps back to the carousel, a second MENU cancels that (the look
            # itself is committed already): BW's greyed Saturation
            for _ in range(3):
                if cam.read().kind not in ("look", "dialog"):
                    break
                cam.press("menu")
            continue
        if start is None or lo is None or hi is None:
            raise Failed(f"{name} cell {p}: value {start}, range {lo}..{hi} not readable{unread}")
        targets = sorted({lo, (lo + hi) // 2, hi} - {start})      # -9/0/+9, 0/4/9, 1/3/5
        order = targets + [start]
        print(f"{name} {pname}: {start} in {lo}..{hi} (read by its {range_from}); proving {order}", flush=True)
        cur, first = start, True
        for t in order:
            if not first:
                open_panel(True)
                to_cell(p)
                now = look_value(cam, (lo, hi), scales)[0]
                now, said = look_checked(cam, now, cur, f"{name} {pname}", (lo, hi))
                if now != cur:
                    raise Failed(f"{name} {pname}: the cell shows {now}, the last OK chose {cur}" + (f" ({said})" if said else ""))
            first = False
            key, steps = ("up", t - cur) if t >= cur else ("down", cur - t)
            for _ in range(steps):
                cam.press(key)
                if cam.read().kind != "look":
                    raise Failed(f"{name} {pname}: {key} left the panel ({cam.read().kind})")
            got = look_value(cam, (lo, hi), scales)[0]
            got, said = look_checked(cam, got, t, f"{name} {pname}", (lo, hi))
            if got != t:
                raise Failed(f"{name} {pname}: the cell shows {got}, not {t}" + (f" ({said})" if said else ""))
            chosen, seen_vlm = cam.frame.path.name, later(vlm_option, cam)
            cam.press("enter")
            s = cam.read()
            if s.kind == "notice":
                text_n = ocr.text_in(ocr.read([cam.frame.path])[cam.frame.path], (0, 0, 640, 480))
                raise Failed(f"{name} {pname}: after OK a notice came up ({text_n[:60]!r})")
            if s.kind != "shooting" and not same_place(place(cam), row_place):
                raise Failed(f"{name} {pname}: after OK the screen is {s.kind} ({cam.frame.path.name}), not the row")
            dat = link.download(f"look{L}-{p}-{t}")
            done = time.monotonic()
            changes = camset.diff(base, camset.read(dat))
            back = t == start
            rec = {"path": path, "kind": "look", "option": job["option"], "look": L, "field": p, "param": pname,
                   "index": [L, p, "back" if back else t], "label": f"{pname} {t:+d}" if lo < 0 else f"{pname} {t}",
                   "value": t, "range": [lo, hi], "range_from": range_from, "chosen_frame": chosen, "vlm": settled(seen_vlm), "dat": dat.name, "base": base_path.name,
                   "changes": changes_of(changes),
                   "sampled": True, "applied": True}
            out.write(json.dumps(rec) + "\n")
            out.flush()
            brief = ", ".join(f"{ch.key} {ch.before!r}->{ch.after!r}" for ch in changes[:4]) or "no change"
            print(f"   {pname} = {t:<4} {brief}", flush=True)
            last, cur = dat, t
            after_download(cam, done)
            if back and changes:
                raise Failed(f"{name} {pname}: back on {start}, {len(changes)} records still differ")
    to_row(cam, path, top, row_place)
    return last

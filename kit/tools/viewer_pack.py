"""Frame bundling (--pack) and JSON embedding helpers for kit/tools/proof_viewer.py."""
import collections
import hashlib
import json
import os
import shutil
import sys
from concurrent.futures import ThreadPoolExecutor, as_completed
from pathlib import Path

from camkit import ROOT, atomic

FRAMES = "frames"
RUN_ROOT = None


def _pv():
    return sys.modules.get("proof_viewer") or sys.modules.get("tools.proof_viewer")


def _attr(name: str, default=None):
    pv = _pv()
    return getattr(pv, name, default) if pv is not None else default


def frame_lists(data):
    """Every [[frame, caption]] list the page shows: each record's evidence, each menu row's pass 1 walk (a row two of
    the camera's menus share once), each guide a help text was read from, My Menu's pages read back and each mode's
    Main page."""
    every_node = _attr("every_node")
    for r in (data.get("records") or {}).values():
        for e in r.get("ev") or []:
            yield e["frames"]
    for g in data.get("guides") or []:
        yield g["frames"]
    for p in (data.get("my_menu") or {}).get("read") or []:
        yield p["frames"]
    for a in ((data.get("my_menu") or {}).get("added") or {}).values():
        yield a.get("frames") or []
    for m in (data.get("main") or {}).get("modes") or []:
        yield m["frames"]
    if every_node is not None:
        for x, _ in every_node(data):
            yield x.get("walk") or []


def linked_frames(data) -> set:
    """The frame paths the page links, as frame() wrote them."""
    return {shot[0] for shots in frame_lists(data) for shot in shots}


def relink(data, new: dict) -> int:
    """Point every frame link that new names at new[link], in place (a list several records share is mended
    once); the number of links changed."""
    n = 0
    for shots in frame_lists(data):
        for shot in shots:
            if shot[0] in new:
                shot[0], n = new[shot[0]], n + 1
    return n


def visual_aliases(data) -> dict[str, str]:
    """Map duplicate frame links sharing a `vg` visual group inside a record onto that group's first canonical link."""
    aliases: dict[str, str] = {}
    for r in (data.get("records") or {}).values():
        first_by_vg: dict[str, str] = {}
        for e in r.get("ev") or ():
            vgs = e.get("vg")
            frames = e.get("frames") or ()
            if not vgs or len(vgs) != len(frames):
                continue
            for (link, _), vg in zip(frames, vgs, strict=True):
                if not vg:
                    continue
                canon = first_by_vg.get(vg)
                if canon is None:
                    first_by_vg[vg] = link
                elif link != canon and link not in aliases:
                    aliases[link] = canon
    return aliases


def pack_plan(links, page_dir: Path, runs: Path = None, png: bool = False, aliases: dict[str, str] | None = None) -> dict:
    """{link: (the frame's file, its copy's link)}: the copy under frames/<run>/<its path in the run>, relative to
    the page, with a .jpg name unless png (a frame already in JPEG keeps its name). No frame of a --network or --owner
    run (local_only) is copied: its link stays into the runs, on this computer alone. Byte-identical files (SHA-256)
    and optional visual-group `aliases` reuse a single packed copy on disk."""
    frames_dir = _attr("FRAMES", FRAMES)
    local_only = _attr("local_only")
    plan, by_sha, runs = {}, {}, (runs or _attr("RUN_ROOT", RUN_ROOT)).resolve()
    alias_map = aliases or {}
    # Plan canonical/non-aliased links first so aliased duplicates can bind directly to them.
    ordered = sorted(links, key=lambda lk: (1 if lk in alias_map else 0, lk))
    for link in ordered:
        src = (Path(link) if Path(link).is_absolute() else (page_dir / link)).resolve()
        rel = src.relative_to(runs)
        if local_only is not None and rel.parts and local_only(runs / rel.parts[0]):
            continue
        canon = alias_map.get(link)
        if canon and canon in plan:
            plan[link] = plan[canon]
            continue
        if not png and src.suffix.lower() not in (".jpg", ".jpeg"):
            rel = rel.with_suffix(".jpg")
        dst = (Path(frames_dir) / rel).as_posix()
        if src.is_file():
            try:
                digest = hashlib.sha256(src.read_bytes()).hexdigest()
            except OSError:
                digest = None
            if digest is not None:
                if digest in by_sha:
                    plan[link] = (src, by_sha[digest])
                    continue
                by_sha[digest] = dst
        plan[link] = (src, dst)
    return plan


def pack_one(src: Path, dst: Path) -> str:
    """Copy one frame, converted to JPEG when dst is a .jpg and src is not; "skipped" when dst is there and as new
    as src, else "converted" or "copied". Written beside dst and then renamed, so a stopped pack leaves no half
    file that a later one would take for done."""
    if dst.exists() and dst.stat().st_mtime >= src.stat().st_mtime:
        return "skipped"
    dst.parent.mkdir(parents=True, exist_ok=True)
    part = atomic.unique_part_path(dst)
    try:
        if dst.suffix.lower() == ".jpg" and src.suffix.lower() not in (".jpg", ".jpeg"):
            from PIL import Image
            with Image.open(src) as im:
                im.convert("RGB").save(part, "JPEG", quality=85, optimize=True)
            atomic.atomic_replace(part, dst)
            return "converted"
        shutil.copy2(src, part)          # keeps the source's time, so the next pack skips it
        atomic.atomic_replace(part, dst)
        return "copied"
    except BaseException:
        atomic._remove_part(part)
        raise


def pack_frames(jobs: dict, workers: int | None = None, say=print):
    """Copy or convert every frame (jobs: {source: copy}) on threads, Pillow letting go of the GIL while it
    decodes and encodes; (a Counter of "converted", "copied" and "skipped", {source: error} for those that failed).
    Says how far it is every 1000 frames."""
    one = _attr("pack_one", pack_one)
    done, failed = collections.Counter(), {}
    pool = ThreadPoolExecutor(max_workers=workers or os.cpu_count() or 4)
    try:
        futures = {pool.submit(one, src, dst): src for src, dst in jobs.items()}
        for i, f in enumerate(as_completed(futures), 1):
            try:
                done[f.result()] += 1
            except Exception as e:          # one unreadable frame does not stop the other 16,000
                failed[futures[f]] = e
            if i % 1000 == 0:
                say(f"  {i} / {len(jobs)} frames")
    finally:
        pool.shutdown(cancel_futures=True)          # Ctrl-C stops at once, not after the queue
    return done, failed


def prune(frames_dir: Path, keep) -> int:
    """Remove the files under frames_dir that keep does not name, then the folders that leaves empty; the number
    of files removed. Only a folder named frames/, and nothing outside it."""
    frames_name = _attr("FRAMES", FRAMES)
    if frames_dir.name != frames_name:
        raise ValueError(f"{frames_dir} is not a {frames_name}/ folder")
    if not frames_dir.is_dir():
        return 0
    keep = {Path(os.path.normpath(p)) for p in keep}
    n = 0
    for d, _, files in os.walk(frames_dir, topdown=False):
        for f in files:
            if Path(os.path.normpath(Path(d) / f)) not in keep:
                (Path(d) / f).unlink()
                n += 1
        if Path(d) != frames_dir and not os.listdir(d):
            os.rmdir(d)
    return n


def size_text(n: int) -> str:
    return f"{n / 1e9:.2f} GB" if n >= 1e9 else f"{n / 1e6:.1f} MB"


def pack(data, page_dir: Path, runs: Path = None, png: bool = False, workers: int | None = None, say=print) -> str:
    """Copy every frame data links into page_dir/frames/, point the links at the copies (in place) and remove the
    copies no longer linked; the summary line. A frame that could not be copied keeps its link into the runs
    (runs: the camera's run root the links point into, by default the one the page reads)."""
    frames_name = _attr("FRAMES", FRAMES)
    root = _attr("ROOT", ROOT)
    links = _attr("linked_frames", linked_frames)(data)
    aliases = visual_aliases(data)
    plan_fn = _attr("pack_plan", pack_plan)
    plan = plan_fn(links, page_dir, runs, png, aliases=aliases) if plan_fn is pack_plan else plan_fn(links, page_dir, runs, png)
    local = len(links) - len(plan)          # frames of --network or --owner runs: never copied (pack_plan)
    jobs = {src: page_dir / new for src, new in plan.values()}
    done, failed = _attr("pack_frames", pack_frames)(jobs, workers, say)
    for src, e in list(failed.items())[:5]:
        say(f"  could not pack {src}: {e}")
    removed = _attr("prune", prune)(page_dir / frames_name, jobs.values())
    _attr("relink", relink)(data, {link: new for link, (src, new) in plan.items() if src not in failed})
    size = sum(p.stat().st_size for p in (page_dir / frames_name).rglob("*") if p.is_file())
    try:
        where = page_dir.relative_to(root).as_posix()
    except ValueError:
        where = str(page_dir)
    line = (f"packed {len(jobs) - len(failed)} frames: {done['converted']} converted to JPEG, {done['copied']} copied, "
            f"{done['skipped']} skipped (already there), {removed} removed (no longer linked); "
            f"{frames_name}/ holds {size_text(size)}")
    if local:
        line += (f"; {local} frames of --network or --owner runs were not copied: they stay on this computer and still "
                 "link into runs/")
    if failed:
        return line + f"; {len(failed)} could not be packed and still link into runs/, so {where}/ is not self-contained"
    if local:
        return line + f", so {where}/ is not self-contained"
    return line + f". {where}/ is now self-contained: copy or zip the folder"


def page_json(data) -> str:
    """The page's DATA as its script holds it: JSON with every <, > and & written as \\u003c, \\u003e, \\u0026 (the
    same strings to the script), so no text in it, a guide read off the screen or a note, can end the script or, with
    "<!--" and "<script", keep the page's own </script> from ending it."""
    return (json.dumps(data, ensure_ascii=False, separators=(",", ":"))
            .replace("<", "\\u003c").replace(">", "\\u003e").replace("&", "\\u0026"))

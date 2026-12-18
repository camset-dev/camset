"""Prune unreferenced transit `.png` screenshots from `runs/<model>_fw<fw>/`.

    .venv/bin/python kit/tools/prune_runs.py                  # dry-run active camera
    .venv/bin/python kit/tools/prune_runs.py --all            # dry-run all run cameras
    .venv/bin/python kit/tools/prune_runs.py --all --apply    # delete unreferenced transit PNGs

During menu crawls and proof runs, `kit/drive.py` and `kit/crawl_run.py` save every
transit frame (`menu_log.jsonl`, `keys_log.jsonl`, non-change `events.jsonl` / `drive.jsonl`
steps). Once mapping and report generation are done, those intermediate PNGs dominate disk
usage while every evidence frame needed by `kit/proof_report.py`, `kit/definition_update.py`,
`kit/tools/proof_viewer.py`, `kit/tools/label_audit.py`, `kit/tools/reread_proofs.py`,
and `kit/tools/reader_census.py` is named in structured logs, run outputs, or the viewer's
own linked frames.

Nothing is deleted unless `--apply` is given. `_viewer/`, `.DAT` settings files, `.json`/`.jsonl`
logs, symlinks, and every `.png` named in viewer links, structured logs (or change lines of
`events.jsonl`/`drive.jsonl`), `private/`, or `data/<camera>/` stay untouched.
"""
import argparse
import ast
import contextlib
import hashlib
import os
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
TOOLS_DIR = Path(__file__).resolve().parent
if str(TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(TOOLS_DIR))

_saved_argv = list(sys.argv[1:])
sys.argv[1:] = []
from camkit import ROOT, definitions, paths  # noqa: E402
sys.argv[1:] = _saved_argv

PNG_RE = re.compile(r"[A-Za-z0-9_./-]+\.png", re.IGNORECASE)
TRANSIT_LOGS = {"events.jsonl", "drive.jsonl", "menu_log.jsonl", "keys_log.jsonl", "log.jsonl", "setup.jsonl"}
CHANGE_LOGS = {"events.jsonl", "drive.jsonl"}
PRIVATE_SKIP_DIRS = {".git", "archive", "backups"}
CAM_NAME_RE = re.compile(r"[A-Za-z0-9-]+_fw\d+\.\d+")


def _is_transit_log(fn: str) -> bool:
    return (
        fn in TRANSIT_LOGS
        or fn in {"tables.json", "options.jsonl", "rows.jsonl"}
        or (fn.startswith("tables_") and fn.endswith(".json"))
    )


def _add_png_token(token: str, default_run: str, keep_in_run: set[tuple[str, str]], keep_anywhere: set[str]) -> None:
    mp = Path(token)
    if len(mp.parts) >= 2 and mp.parts[0] not in ("shots", "upright", "."):
        keep_in_run.add((mp.parts[0], mp.name))
        keep_anywhere.add(mp.name)
    else:
        keep_in_run.add((default_run, mp.name))


def _scan_private_and_data(
    cam: str,
    private_root: Path | None,
    data_root: Path | None,
    keep_anywhere: set[str],
    tests_root: Path | None = None,
) -> None:
    if private_root is not None and private_root.is_dir():
        for dp, dirnames, fns in os.walk(private_root):
            dirnames[:] = [d for d in dirnames if d not in PRIVATE_SKIP_DIRS and (not CAM_NAME_RE.fullmatch(d) or d == cam)]
            for fn in fns:
                if fn == "network.json" or not fn.endswith((".json", ".jsonl", ".md", ".txt")):
                    continue
                cams_in_name = CAM_NAME_RE.findall(fn)
                if cams_in_name and cam not in cams_in_name:
                    continue
                fp = Path(dp) / fn
                if fp.is_file():
                    for m in PNG_RE.findall(fp.read_text(encoding="utf-8", errors="ignore")):
                        keep_anywhere.add(Path(m).name)
    if data_root is not None and data_root.is_dir():
        for dp, _, fns in os.walk(data_root):
            for fn in fns:
                if fn.endswith((".json", ".jsonl", ".md", ".txt")):
                    fp = Path(dp) / fn
                    if fp.is_file():
                        for m in PNG_RE.findall(fp.read_text(encoding="utf-8", errors="ignore")):
                            keep_anywhere.add(Path(m).name)
    if tests_root is not None and tests_root.is_dir():
        for fp in tests_root.glob("*.py"):
            if fp.name == "test_prune_runs.py" or not fp.is_file():
                continue
            for m in PNG_RE.findall(fp.read_text(encoding="utf-8", errors="ignore")):
                keep_anywhere.add(Path(m).name)


def collect_kept_pngs(
    cam: str,
    run_root: Path,
    private_root: Path | None = None,
    data_root: Path | None = None,
    def_path: Path | None = None,
    tests_root: Path | None = None,
) -> tuple[set[tuple[str, str]], set[str]]:
    """Return `(keep_in_run, keep_anywhere)` identifying every `.png` that must stay in `run_root`."""
    import proof_viewer as pv

    keep_in_run: set[tuple[str, str]] = set()
    keep_anywhere: set[str] = set()
    resolved_root = run_root.resolve()
    viewer_out = run_root / "_viewer" / "index.html"

    old_run_root = pv.RUN_ROOT
    old_cam_env = os.environ.get("CAMSET_CAMERA")
    try:
        os.environ["CAMSET_CAMERA"] = cam
        pv.RUN_ROOT = run_root
        pv.DAMAGED.clear()
        doc = definitions.load(def_path or definitions.path(cam))
        data, _, _ = pv._build_local_data(doc, pv.newest_start(), viewer_out)
        for link in pv.linked_frames(data):
            p = (viewer_out.parent / link).resolve()
            try:
                rel = p.relative_to(resolved_root)
            except ValueError:
                keep_anywhere.add(p.name)
                continue
            if rel.parts:
                keep_in_run.add((rel.parts[0], p.name))
    finally:
        pv.RUN_ROOT = old_run_root
        pv.DAMAGED.clear()
        if old_cam_env is None:
            os.environ.pop("CAMSET_CAMERA", None)
        else:
            os.environ["CAMSET_CAMERA"] = old_cam_env

    for dp, dirnames, fns in os.walk(run_root):
        rel = Path(dp).relative_to(run_root)
        top = rel.parts[0] if rel.parts else ""
        if top == "_viewer":
            dirnames[:] = []
            continue
        if not rel.parts:
            dirnames[:] = [d for d in dirnames if d != "_viewer"]
        for fn in fns:
            if not fn.endswith((".json", ".jsonl")):
                continue
            fp = Path(dp) / fn
            if not fp.is_file():
                continue
            try:
                if _is_transit_log(fn):
                    if fn in CHANGE_LOGS:
                        with open(fp, encoding="utf-8", errors="ignore") as f:
                            for line in f:
                                if '"changes"' in line:
                                    for m in PNG_RE.findall(line):
                                        _add_png_token(m, top, keep_in_run, keep_anywhere)
                    continue
                txt = fp.read_text(encoding="utf-8", errors="ignore")
            except OSError:
                continue
            for m in PNG_RE.findall(txt):
                _add_png_token(m, top, keep_in_run, keep_anywhere)

    _scan_private_and_data(
        cam,
        ROOT / "private" if private_root is None else private_root,
        ROOT / "data" / cam if data_root is None else data_root,
        keep_anywhere,
        ROOT / "kit" / "tests" if tests_root is None else tests_root,
    )
    return keep_in_run, keep_anywhere


def _protected_runs(tests_root: Path | None) -> set[str]:
    """Read `READ_BY_THE_KIT` from `kit/tests/conftest.py` without importing pytest."""
    conftest = (tests_root if tests_root is not None else ROOT / "kit" / "tests") / "conftest.py"
    if not conftest.is_file():
        return set()
    try:
        tree = ast.parse(conftest.read_text(encoding="utf-8", errors="ignore"), filename=str(conftest))
    except SyntaxError:
        return set()
    for node in tree.body:
        if isinstance(node, ast.Assign) and any(isinstance(t, ast.Name) and t.id == "READ_BY_THE_KIT" for t in node.targets):
            try:
                val = ast.literal_eval(node.value)
            except (ValueError, TypeError):
                return set()
            if isinstance(val, (tuple, list, set)):
                return {str(x) for x in val}
    return set()


def plan_prune(
    cam: str,
    run_root: Path,
    private_root: Path | None = None,
    data_root: Path | None = None,
    def_path: Path | None = None,
    tests_root: Path | None = None,
) -> tuple[list[tuple[Path, int]], list[tuple[Path, int]]]:
    """Return `(kept, prune)` lists of `(path, size_bytes)` for regular `.png` files under `run_root`."""
    keep_in_run, keep_anywhere = collect_kept_pngs(
        cam,
        run_root,
        private_root=private_root,
        data_root=data_root,
        def_path=def_path,
        tests_root=tests_root,
    )
    protected = _protected_runs(tests_root)
    kept: list[tuple[Path, int]] = []
    prune: list[tuple[Path, int]] = []
    for dp, dirnames, fns in os.walk(run_root):
        rel = Path(dp).relative_to(run_root)
        top = rel.parts[0] if rel.parts else ""
        if top == "_viewer":
            dirnames[:] = []
            continue
        if not rel.parts:
            dirnames[:] = [d for d in dirnames if d != "_viewer"]
        for fn in fns:
            if not fn.lower().endswith(".png"):
                continue
            fp = Path(dp) / fn
            if fp.is_symlink() or not fp.is_file():
                continue
            sz = fp.stat().st_size
            if top in protected or (top, fn) in keep_in_run or fn in keep_anywhere:
                kept.append((fp, sz))
            else:
                prune.append((fp, sz))
    return kept, prune


def clean_stale_viewer_pack(run_root: Path, apply: bool = False) -> tuple[int, int]:
    """Remove packed `_viewer/frames` copies when `_viewer/index.html` and `proof_data.js` do not reference them."""
    viewer = run_root / "_viewer"
    frames_dir = viewer / "frames"
    index = viewer / "index.html"
    if not frames_dir.is_dir() or not index.is_file():
        return 0, 0
    for probe in (index, viewer / "proof_data.js"):
        if not probe.is_file():
            continue
        try:
            txt = probe.read_text(encoding="utf-8", errors="ignore")
        except OSError:
            return 0, 0
        if '"frames/' in txt or "'frames/" in txt:
            return 0, 0
    count = total_bytes = 0
    dirs: list[Path] = []
    for dp, _, fns in os.walk(frames_dir):
        dp_p = Path(dp)
        dirs.append(dp_p)
        for fn in fns:
            fp = dp_p / fn
            if fp.is_symlink() or not fp.is_file():
                continue
            try:
                total_bytes += fp.stat().st_size
                count += 1
                if apply:
                    fp.unlink()
            except OSError:
                continue
    if apply:
        for d in sorted(dirs, key=lambda p: len(p.parts), reverse=True):
            with contextlib.suppress(OSError):
                d.rmdir()
    return count, total_bytes


def dedup_identical_pngs(run_root: Path, apply: bool = False) -> tuple[int, int]:
    """Hardlink identical non-symlink `.png` files under `run_root` (excluding `_viewer`) by `(st_dev, st_size, sha256)`."""
    by_size: dict[tuple[int, int], list[tuple[Path, int]]] = {}
    for dp, dirnames, fns in os.walk(run_root):
        rel = Path(dp).relative_to(run_root)
        if not rel.parts:
            dirnames[:] = sorted(d for d in dirnames if d != "_viewer")
        elif rel.parts[0] == "_viewer":
            dirnames[:] = []
            continue
        for fn in sorted(fns):
            if not fn.lower().endswith(".png"):
                continue
            fp = Path(dp) / fn
            if fp.is_symlink() or not fp.is_file():
                continue
            try:
                st = fp.stat()
            except OSError:
                continue
            if st.st_size <= 0:
                continue
            by_size.setdefault((st.st_dev, st.st_size), []).append((fp, st.st_ino))

    dedup_count = dedup_bytes = 0
    for (_, st_size), items in sorted(by_size.items(), key=lambda kv: kv[0]):
        if len({ino for _, ino in items}) < 2:
            continue
        by_sha: dict[str, list[tuple[Path, int]]] = {}
        for fp, ino in sorted(items, key=lambda x: str(x[0])):
            try:
                digest = hashlib.sha256(fp.read_bytes()).hexdigest()
            except OSError:
                continue
            by_sha.setdefault(digest, []).append((fp, ino))
        for group in by_sha.values():
            canon, canon_ino = group[0]
            seen_inos = {canon_ino}
            for dup, dup_ino in group[1:]:
                if dup_ino in seen_inos:
                    continue
                seen_inos.add(dup_ino)
                dedup_count += 1
                dedup_bytes += st_size
                if apply:
                    tmp = dup.with_name(f".{dup.name}.dedup.{os.getpid()}")
                    try:
                        tmp.unlink(missing_ok=True)
                        os.link(canon, tmp)
                        os.replace(tmp, dup)
                    except OSError:
                        with contextlib.suppress(OSError):
                            tmp.unlink(missing_ok=True)
    return dedup_count, dedup_bytes


def prune_camera(
    cam: str,
    run_root: Path,
    apply: bool = False,
    private_root: Path | None = None,
    data_root: Path | None = None,
    def_path: Path | None = None,
    tests_root: Path | None = None,
) -> dict:
    """Inspect and optionally delete unreferenced transit `.png` files for `cam`."""
    kept, prune = plan_prune(
        cam,
        run_root,
        private_root=private_root,
        data_root=data_root,
        def_path=def_path,
        tests_root=tests_root,
    )
    if apply:
        for fp, _ in prune:
            fp.unlink(missing_ok=True)
    stale_viewer_count, stale_viewer_bytes = clean_stale_viewer_pack(run_root, apply=apply)
    dedup_count, dedup_bytes = dedup_identical_pngs(run_root, apply=apply)
    return {
        "camera": cam,
        "kept_count": len(kept),
        "kept_bytes": sum(sz for _, sz in kept),
        "prune_count": len(prune),
        "prune_bytes": sum(sz for _, sz in prune),
        "stale_viewer_count": stale_viewer_count,
        "stale_viewer_bytes": stale_viewer_bytes,
        "dedup_count": dedup_count,
        "dedup_bytes": dedup_bytes,
        "applied": apply,
    }


def _default_cameras(cams: list[str], all_cams: bool) -> list[str]:
    if cams:
        return [paths.checked(c, "--camera") for c in cams]
    runs_top = paths.runs_top()
    if all_cams:
        out = []
        if runs_top.is_dir():
            for p in sorted(runs_top.iterdir(), key=lambda x: x.name):
                if p.is_dir() and definitions.path(p.name).is_file() and any(
                    d.is_dir() and d.name.startswith("kit2_") for d in p.iterdir()
                ):
                    out.append(p.name)
        return out
    got = paths.camera()
    if got is None:
        raise SystemExit("no active camera set (pass --camera <model>_fw<fw> or --all)")
    return [got[0]]


def _fmt_gb(n: int) -> str:
    return f"{n / 1e9:.2f} GB"


def _parse_args(argv: list[str] | None = None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--camera", action="append", default=[], metavar="KEY",
                    help="Camera key (<model>_fw<fw>) to inspect/prune (repeatable)")
    ap.add_argument("--all", action="store_true", help="Inspect/prune all cameras with kit2_* runs")
    ap.add_argument("--apply", action="store_true", help="Delete prunable transit PNGs (default: dry-run)")
    return ap.parse_args(argv)


def main(argv: list[str] | None = None) -> None:
    a = _parse_args(argv)
    cams = _default_cameras(a.camera, a.all)
    if not cams:
        raise SystemExit("no cameras with kit2_* runs found")
    verb = "pruned" if a.apply else "would prune"
    dedup_verb = "hardlinked" if a.apply else "would hardlink"
    total_kept_n = total_kept_b = total_prune_n = total_prune_b = 0
    total_stale_n = total_stale_b = total_dedup_n = total_dedup_b = 0
    for cam in cams:
        run_root = paths.runs_top() / cam
        if not run_root.is_dir():
            raise SystemExit(f"missing runs folder: {run_root}")
        res = prune_camera(cam, run_root, apply=a.apply)
        total_kept_n += res["kept_count"]
        total_kept_b += res["kept_bytes"]
        total_prune_n += res["prune_count"]
        total_prune_b += res["prune_bytes"]
        total_stale_n += res["stale_viewer_count"]
        total_stale_b += res["stale_viewer_bytes"]
        total_dedup_n += res["dedup_count"]
        total_dedup_b += res["dedup_bytes"]
        print(
            f"{cam}: kept {res['kept_count']:,} PNGs ({_fmt_gb(res['kept_bytes'])}) | "
            f"{verb} {res['prune_count']:,} PNGs ({_fmt_gb(res['prune_bytes'])}) | "
            f"stale_viewer {res['stale_viewer_count']:,} ({_fmt_gb(res['stale_viewer_bytes'])}) | "
            f"{dedup_verb} {res['dedup_count']:,} dup PNGs ({_fmt_gb(res['dedup_bytes'])})"
        )
    if len(cams) > 1:
        print(
            f"Total: kept {total_kept_n:,} PNGs ({_fmt_gb(total_kept_b)}) | "
            f"{verb} {total_prune_n:,} PNGs ({_fmt_gb(total_prune_b)}) | "
            f"stale_viewer {total_stale_n:,} ({_fmt_gb(total_stale_b)}) | "
            f"{dedup_verb} {total_dedup_n:,} dup PNGs ({_fmt_gb(total_dedup_b)})"
        )


if __name__ == "__main__":
    main()

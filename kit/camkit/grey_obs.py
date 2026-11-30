"""Passive grey-observation harvesting for crawl, prove, and grey-row runs.

Records observed row/option availability (`"grey"` vs `"white"`) paired with the exact `.DAT`
snapshot holding the camera state at that observation into `<run_dir>/grey_observations.jsonl`.
"""
from __future__ import annotations

import hashlib
import time
from pathlib import Path
from typing import Any

from . import jsonl

OBS_FILE = "grey_observations.jsonl"
_SHA_CACHE: dict[tuple[str, int, int], str] = {}

_CRAWL_WHITE_OUTCOMES = frozenset({
    "walked",
    "submenu crawled",
    "walked (network row, looked at only)",
    "left for kit/table_walk.py",
    "network row: a list screen, left unwalked (looked at only)",
    "network row: a submenu screen, left unwalked (looked at only)",
    "network row: a slider screen, left unwalked (looked at only)",
})

_GREY_NOTICE_MARKERS = (
    "not available",
    "currently disabled",
    "invalid",
    "unavailable",
    "cannot be used",
    "cannot operate",
    "disabled",
)


def file_sha256(path: Path | None) -> str | None:
    """Return SHA-256 hex digest of `path`, cached by `(resolved_path, mtime_ns, size)`."""
    if path is None:
        return None
    try:
        p = Path(path)
        st = p.stat()
    except OSError:
        return None
    if not p.is_file():
        return None
    key = (str(p.resolve()), st.st_mtime_ns, st.st_size)
    cached = _SHA_CACHE.get(key)
    if cached is not None:
        return cached
    digest = hashlib.sha256(p.read_bytes()).hexdigest()
    _SHA_CACHE[key] = digest
    return digest


def _relative_dat(run_dir: Path, dat_path: Path | None) -> str | None:
    if dat_path is None:
        return None
    p = Path(dat_path)
    try:
        return p.resolve().relative_to(Path(run_dir).resolve()).as_posix()
    except (OSError, ValueError):
        return p.name


def notice_text(notice: Any, withheld: bool = False) -> str | None:
    """Extract plain notice text unless `withheld` is True."""
    if withheld or not notice:
        return None
    text = notice.get("text") or notice.get("said") or notice.get("why") if isinstance(notice, dict) else str(notice)
    text = str(text or "").strip()
    return text or None


def is_grey_notice(text: str | None) -> bool:
    """Return True if notice text indicates a greyed/refused setting rather than an info prompt."""
    if not text:
        return False
    low = text.lower()
    if low == "the menu closed after ok":
        return False
    return any(marker in low for marker in _GREY_NOTICE_MARKERS)


def record(
    run_dir: Path,
    *,
    source: str,
    path: list[str] | tuple[str, ...],
    drawn: str,
    dat_path: Path | None = None,
    mode: str | None = None,
    notice: Any = None,
    option: str | None = None,
    context: str | None = None,
    withheld: bool = False,
) -> dict[str, Any] | None:
    """Append one grey/white observation line to `<run_dir>/grey_observations.jsonl`."""
    if drawn not in ("grey", "white") or not path:
        return None
    rdir = Path(run_dir)
    clean_path = [str(p) for p in path if str(p)]
    if not clean_path or any(p == "(withheld)" for p in clean_path):
        return None
    entry = {
        "t": round(time.time(), 3),
        "source": source,
        "run": rdir.name,
        "mode": mode,
        "path": clean_path,
        "drawn": drawn,
        "dat": _relative_dat(rdir, dat_path),
        "dat_sha256": file_sha256(dat_path),
        "notice": notice_text(notice, withheld=withheld),
        "option": None if withheld else option,
        "context": None if withheld else context,
    }
    jsonl.append(rdir / OBS_FILE, entry)
    return entry


def record_crawl_tree(
    run_dir: Path,
    row: dict[str, Any],
    *,
    dat_path: Path | None,
    mode: str | None = None,
    withheld: bool = False,
    prefix: tuple[str, ...] = (),
) -> int:
    """Recursively harvest observations from a crawl summary node and its submenu children."""
    if not isinstance(row, dict):
        return 0
    label = row.get("label")
    if not isinstance(label, str) or not label or label == "(withheld)":
        return 0
    path = prefix + (label,)
    outcome = str(row.get("outcome") or "")
    nt = notice_text(row.get("notice"), withheld=withheld)
    count = 0

    if not outcome.startswith("skipped:"):
        if outcome in _CRAWL_WHITE_OUTCOMES or outcome.startswith("incomplete:"):
            if record(
                run_dir,
                source="crawl",
                path=path,
                drawn="white",
                dat_path=dat_path,
                mode=mode,
                notice=nt,
                withheld=withheld,
            ):
                count += 1
        elif nt and is_grey_notice(nt) and record(
            run_dir,
            source="crawl",
            path=path,
            drawn="grey",
            dat_path=dat_path,
            mode=mode,
            notice=nt,
            withheld=withheld,
        ):
            count += 1

    for sub in row.get("submenu") or ():
        count += record_crawl_tree(
            run_dir,
            sub,
            dat_path=dat_path,
            mode=mode,
            withheld=withheld,
            prefix=path,
        )
    return count

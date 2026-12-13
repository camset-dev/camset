"""Crash-safe atomic file writes with unique temp names and Windows transient-lock retries."""
from __future__ import annotations

import contextlib
import itertools
import os
import stat
import threading
import time
from pathlib import Path

_SEQ = itertools.count(1)
_SEQ_LOCK = threading.Lock()


def unique_part_path(path: Path) -> Path:
    """Return a unique sibling staging path alongside ``path`` for crash-safe replacement."""
    p = Path(path)
    with _SEQ_LOCK:
        seq = next(_SEQ)
    return p.with_name(f".{p.name}.part.{os.getpid()}.{threading.get_ident()}.{seq}")


def _remove_part(part: Path) -> None:
    """Best-effort cleanup of a temporary staging file on failure."""
    with contextlib.suppress(OSError):
        os.chmod(part, stat.S_IREAD | stat.S_IWRITE)
    with contextlib.suppress(OSError):
        part.unlink()


def atomic_replace(src: Path, dst: Path, *, attempts: int = 5, pause: float = 0.015) -> None:
    """Replace ``dst`` with ``src`` atomically, retrying transient Windows ``PermissionError`` locks."""
    src_p, dst_p = Path(src), Path(dst)
    for attempt in range(attempts):
        try:
            os.replace(src_p, dst_p)
            return
        except PermissionError:
            if attempt + 1 >= attempts:
                raise
            time.sleep(pause)


def atomic_write_bytes(path: Path, data: bytes, *, mode: int | None = None) -> Path:
    """Write ``data`` to a unique sibling temp file, fsync, and atomically replace ``path``."""
    target = Path(path)
    target.parent.mkdir(parents=True, exist_ok=True)
    part = unique_part_path(target)
    flags = os.O_WRONLY | os.O_CREAT | os.O_EXCL | getattr(os, "O_BINARY", 0)
    create_mode = 0o600 if mode is None else mode
    try:
        fd = os.open(part, flags, create_mode)
        with os.fdopen(fd, "wb") as f:
            f.write(data)
            f.flush()
            with contextlib.suppress(OSError):
                os.fsync(f.fileno())
        if mode is not None and os.name == "posix":
            os.chmod(part, mode)
        atomic_replace(part, target)
    except BaseException:
        _remove_part(part)
        raise
    return target


def atomic_write_text(
    path: Path,
    text: str,
    *,
    encoding: str = "utf-8",
    newline: str | None = "\n",
    mode: int | None = None,
) -> Path:
    """Write UTF-8 text atomically through a unique sibling temp file and replace ``path``."""
    if newline and newline != "\n":
        payload = text.replace("\r\n", "\n").replace("\n", newline)
    elif newline == "\n":
        payload = text.replace("\r\n", "\n")
    else:
        payload = text
    return atomic_write_bytes(path, payload.encode(encoding), mode=mode)

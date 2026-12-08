"""Shared CLI helpers for kit entrypoints."""
import argparse
from collections.abc import Iterable


def normalize_value_argv(ap: argparse.ArgumentParser, argv: list[str], value_flags: Iterable[str]) -> list[str]:
    """Attach negative or dash-prefixed option values (`-300,0,300`, `-.3,0`, `-3.0EV`, `-→0→+`) with '=' so
    Python 3.11/3.12 argparse never mistakes them for option flags, while leaving real flags and '--' untouched."""
    known = set(ap._option_string_actions)
    flags = set(value_flags)
    out: list[str] = []
    i = 0
    while i < len(argv):
        tok = argv[i]
        if tok == "--":
            out.extend(argv[i:])
            break
        if tok in flags and i + 1 < len(argv):
            nxt = argv[i + 1]
            if nxt.startswith("-") and nxt != "--" and nxt.split("=", 1)[0] not in known:
                out.append(f"{tok}={nxt}")
                i += 2
                continue
        out.append(tok)
        i += 1
    return out

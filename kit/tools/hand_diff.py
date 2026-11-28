"""Compare two camera downloads with setting names and value labels, offline or guided."""
import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import camset, definitions  # noqa: E402
from camkit.link import Link  # noqa: E402
from camkit.runs import Run  # noqa: E402
from runner import read_json, write_json  # noqa: E402

RUN = "kit2_hand_diff"


def _label_map(setting: dict) -> dict:
    return {val: str(lab) for val, lab in (setting.get("values") or [])}


def _lookup_setting(by_key: dict, key: str) -> dict | None:
    if key in by_key:
        return by_key[key]
    if key.startswith("set") and ":" in key:
        set_key = f"set:{key.split(':', 1)[1]}"
        return by_key.get(set_key)
    return None


def format_diff(before_cs, after_cs, defn: dict | None = None) -> list[dict]:
    """Return human-readable diff records enriched from `defn` when available."""
    by_key = {s["key"]: s for s in (defn or {}).get("settings") or ()} if defn else {}
    out = []
    for c in camset.diff(before_cs, after_cs):
        s = _lookup_setting(by_key, c.key)
        labels = _label_map(s) if s else {}
        out.append({
            "key": c.key,
            "name": s.get("name") if s else None,
            "before": c.before,
            "after": c.after,
            "before_label": labels.get(c.before) if not isinstance(c.before, list | dict) else None,
            "after_label": labels.get(c.after) if not isinstance(c.after, list | dict) else None,
        })
    return out


def _active_defn() -> dict | None:
    try:
        p = definitions.active()
        if p.exists():
            return read_json(p)
    except Exception:
        pass
    return None


def _print_rows(rows: list[dict]) -> None:
    if not rows:
        print("no record differences", flush=True)
        return
    for r in rows:
        name = f" ({r['name']})" if r.get("name") else ""
        b = f"{r['before']!r} ({r['before_label']})" if r.get("before_label") else repr(r["before"])
        a = f"{r['after']!r} ({r['after_label']})" if r.get("after_label") else repr(r["after"])
        print(f"  {r['key']}{name}: {b} -> {a}", flush=True)


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description="Format setting differences between two CAMSET downloads, or capture a "
                                             "guided by-hand before/after download pair (read-only link).")
    ap.add_argument("files", nargs="*", metavar="DAT", help="offline mode: two CAMSET files BEFORE AFTER")
    ap.add_argument("--live", action="store_true", help="guided download-only mode (never presses keys or uploads)")
    ap.add_argument("--run", default=RUN, help=f"run folder for --live downloads (default {RUN})")
    ap.add_argument("--note", default="", help="optional description saved to hand_diff.json")
    a = ap.parse_args(argv)
    defn = _active_defn()
    if a.live:
        if a.files:
            ap.error("pass either positional BEFORE AFTER files or --live, not both")
        run = Run(a.run)
        with Link(run) as link:
            before_path = link.download("hand-before")
            input("Make the change by hand on the camera, then press Enter to download AFTER... ")
            after_path = link.download("hand-after")
        rows = format_diff(camset.read(before_path), camset.read(after_path), defn)
        write_json(run.dir / "hand_diff.json", {
            "t": round(time.time(), 3),
            "note": a.note,
            "before": before_path.name,
            "after": after_path.name,
            "changes": rows,
        }, indent=1)
        _print_rows(rows)
        return 0
    if len(a.files) != 2:
        ap.error("pass exactly two CAMSET files BEFORE AFTER (or --live)")
    rows = format_diff(camset.read(Path(a.files[0])), camset.read(Path(a.files[1])), defn)
    _print_rows(rows)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

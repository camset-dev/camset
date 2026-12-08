"""CLI review of help-guide labels against camkit.safety guards."""
from .. import ROOT, jsonl
from .rows import never_open


def main() -> None:
    labels = set()
    for f in sorted((ROOT / "data").glob("*/help_guide_menu_*.jsonl"), key=lambda p: p.as_posix()):
        labels |= {r["item"] for r in jsonl.read(f) if r.get("item")}
    for t in sorted(labels):
        why = never_open(t)
        print(f"{'EXCLUDED' if why else 'walked  '}  {t}" + (f"   ({why})" if why else ""))


if __name__ == "__main__":
    main()

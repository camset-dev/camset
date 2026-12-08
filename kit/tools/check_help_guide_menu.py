"""Validate every line of every camera's Help Guide menu list (data/*/help_guide_menu_*.jsonl) against
schemas/help-guide-menu.schema.json.

Check with: .venv/bin/python kit/tools/check_help_guide_menu.py
Used by both .github/workflows/kit-ci.yml and the pre-commit hook (docs/decisions/0013).
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from camkit import ROOT  # noqa: E402


def main() -> int:
    import jsonschema

    schema = json.loads((ROOT / "schemas" / "help-guide-menu.schema.json").read_text(encoding="utf-8"))
    check = jsonschema.Draft202012Validator(schema)
    files = sorted((ROOT / "data").glob("*/help_guide_menu_*.jsonl"), key=lambda p: p.as_posix())
    problems: list[str] = []
    lines = 0
    for p in files:
        rel = p.relative_to(ROOT).as_posix()
        with p.open(encoding="utf-8") as fh:
            for n, raw in enumerate(fh, 1):
                if not raw.strip():
                    continue
                lines += 1
                try:
                    line = json.loads(raw)
                except ValueError as e:
                    problems.append(f"{rel}: line {n} is not JSON ({e})")
                    continue
                for e in check.iter_errors(line):
                    where = "/".join(str(x) for x in e.absolute_path) or "the line"
                    problems.append(f"{rel}: line {n}: {where}: {e.message}")
    for why in problems[:20]:
        print(why)
    if problems:
        sys.exit(f"{len(problems)} problems in {lines} Help Guide menu lines over {len(files)} files")
    print(f"ok: {lines} Help Guide menu lines over {len(files)} files")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

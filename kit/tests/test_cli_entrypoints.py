# SPDX-License-Identifier: MIT
"""Static and runtime checks over every kit CLI entrypoint and kit_command() usage hint."""
from __future__ import annotations

import ast
from concurrent.futures import ThreadPoolExecutor
from functools import cache
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
KIT = ROOT / "kit"


def _cli_entrypoints() -> list[Path]:
    """Return sorted kit script paths under kit/, kit/provers/, and kit/tools/ defining a __main__ entrypoint."""
    out: list[Path] = []
    for base in (KIT, KIT / "provers", KIT / "tools"):
        for py in sorted(base.glob("*.py")):
            txt = py.read_text(encoding="utf-8")
            if 'if __name__ == "__main__":' in txt or "if __name__ == '__main__':" in txt:
                out.append(py)
    return out


@cache
def _run_help(py: Path) -> tuple[str, int, str]:
    env = {**os.environ, "PYTHONUTF8": "1"}
    r = subprocess.run([sys.executable, str(py), "--help"], capture_output=True, text=True, timeout=25, cwd=ROOT, env=env)
    return py.relative_to(ROOT).as_posix(), r.returncode, r.stdout + "\n" + r.stderr


def test_all_kit_cli_entrypoints_serve_help():
    """Every kit CLI script imports cleanly and exits 0 on --help without missing modules or argparse errors."""
    entrypoints = _cli_entrypoints()
    assert len(entrypoints) >= 80
    with ThreadPoolExecutor(max_workers=8) as ex:
        results = list(ex.map(_run_help, entrypoints))

    failures = [(rel, rc, txt[:300]) for rel, rc, txt in results if rc != 0 or not txt.strip()]
    assert failures == [], f"CLI --help failures: {failures}"


def test_all_kit_command_hints_point_to_real_scripts_and_flags():
    """Every kit_command(script, *args) call across kit/ names an existing script and flags its --help documents."""
    entrypoints = _cli_entrypoints()
    with ThreadPoolExecutor(max_workers=8) as ex:
        helps = {rel: txt for rel, _rc, txt in ex.map(_run_help, entrypoints)}

    missing_scripts: list[str] = []
    missing_flags: list[str] = []
    for py in sorted(KIT.rglob("*.py")):
        rel = py.relative_to(ROOT).as_posix()
        if "/tests/" in f"/{rel}":
            continue
        tree = ast.parse(py.read_text(encoding="utf-8"), filename=str(py))
        for node in ast.walk(tree):
            if not isinstance(node, ast.Call):
                continue
            fn = node.func
            name = fn.id if isinstance(fn, ast.Name) else (fn.attr if isinstance(fn, ast.Attribute) else None)
            if name != "kit_command" or not node.args:
                continue
            first = node.args[0]
            if not (isinstance(first, ast.Constant) and isinstance(first.value, str)):
                continue
            script = first.value
            if not (ROOT / script).is_file():
                missing_scripts.append(f"{rel}:{node.lineno} -> {script}")
                continue
            help_text = helps.get(script, "")
            for arg in node.args[1:]:
                if isinstance(arg, ast.Constant) and isinstance(arg.value, str):
                    flag = arg.value
                    if (
                        flag.startswith("--")
                        and len(flag) > 2
                        and "<" not in flag
                        and "{" not in flag
                        and flag not in help_text
                    ):
                        missing_flags.append(f"{rel}:{node.lineno} -> {script} {flag}")

    assert missing_scripts == [], f"kit_command targets missing scripts: {missing_scripts}"
    assert missing_flags == [], f"kit_command targets flags not in --help: {missing_flags}"


def test_camkit_safety_module_entrypoint():
    """Verify `python -m camkit.safety` executes cleanly as a standalone policy printout."""
    env = {**os.environ, "PYTHONPATH": str(KIT), "PYTHONUTF8": "1"}
    r = subprocess.run(
        [sys.executable, "-m", "camkit.safety"],
        cwd=ROOT,
        env=env,
        capture_output=True,
        text=True,
        check=False,
    )
    assert r.returncode == 0, r.stderr
    assert r.stdout.strip(), "expected non-empty policy summary from python -m camkit.safety"

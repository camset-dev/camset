#!/usr/bin/env python3
"""Local CI-parity and release-readiness verifier for Camset.

Runs the same checks as .github/workflows/kit-ci.yml, editor-ci.yml, and docs.yml from one command:
  - ruff check over kit/ (matching .pre-commit-config.yaml / pyproject.toml)
  - full pytest suite over kit/tests (with pytest-xdist -n auto unless --serial)
  - kit/tools/check_public.py --all
  - kit/tools/build_docs.py --check
  - all 7 JSON Schemas + kit/tools/check_help_guide_menu.py
  - C++ self-tests (camera_net_test, guards_test, lut_file_test) with -Werror + ASan/UBSan
  - editor/web/js/*.js syntax checks (node --check)
  - cargo clippy --release --locked --all-targets -- -D warnings
  - cargo test --release --locked
  - editor/web/tests/live_contract.test.mjs live headless web contract test
  - optional cargo check with MSRV from editor/Cargo.toml (--msrv)
  - optional GitHub-only pre-push git hook installation (--install-pre-push)
  - zensical build --strict
"""
from __future__ import annotations

import argparse
import importlib.util
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
RUFF_PIN = "0.17.4"
CPP_TESTS = ("camera_net_test", "guards_test", "lut_file_test")
SCHEMA_CHECKS = (
    ("schemas/definition.schema.json", "editor/definitions/*.json"),
    ("schemas/camera.schema.json", "data/*/camera_*_fw*.json"),
    ("schemas/help-file.schema.json", "data/*/help_*_fw*.json"),
    ("schemas/settings-reset.schema.json", "data/*/settings_reset_*_fw*.json"),
    ("schemas/hand-tables.schema.json", "data/*/hand_tables_*_fw*.json"),
    ("schemas/coverage-seen.schema.json", "data/*/seen_*_fw*.json"),
    ("schemas/scope.schema.json", "data/scope_template.json"),
)


def default_python(root: Path = ROOT) -> str:
    """Return the kit's .venv interpreter when present, otherwise sys.executable."""
    exe = root / ".venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
    return str(exe) if exe.is_file() else sys.executable


def sibling_tool(python_exe: str, name: str) -> str:
    """Resolve a CLI helper installed alongside python_exe, falling back to PATH."""
    suffix = ".exe" if os.name == "nt" else ""
    cand = Path(python_exe).parent / f"{name}{suffix}"
    if cand.is_file():
        return str(cand)
    return shutil.which(name) or name


def has_xdist(python_exe: str) -> bool:
    """Return True if pytest-xdist (xdist) is importable in python_exe."""
    try:
        same = Path(python_exe).resolve() == Path(sys.executable).resolve()
    except OSError:
        same = False
    if same:
        return importlib.util.find_spec("xdist") is not None
    r = subprocess.run(
        [python_exe, "-c", "import importlib.util, sys; sys.exit(0 if importlib.util.find_spec('xdist') else 1)"],
        capture_output=True,
        check=False,
    )
    return r.returncode == 0


def _cargo_package_field(cargo_toml: Path, field: str) -> str | None:
    """Extract a string `field = "..."` from the [package] table of editor/Cargo.toml."""
    if not cargo_toml.is_file():
        return None
    in_pkg = False
    pat = re.compile(rf'^{re.escape(field)}\s*=\s*"([^"]+)"')
    for raw in cargo_toml.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if line.startswith("[") and line.endswith("]"):
            in_pkg = line == "[package]"
            continue
        if in_pkg:
            m = pat.match(line)
            if m:
                return m.group(1)
    return None


def cargo_package_version(cargo_toml: Path) -> str | None:
    """Extract [package] version from editor/Cargo.toml."""
    return _cargo_package_field(cargo_toml, "version")


def cargo_rust_version(cargo_toml: Path) -> str | None:
    """Extract [package] rust-version (MSRV) from editor/Cargo.toml."""
    return _cargo_package_field(cargo_toml, "rust-version")


def cargo_lock_version(cargo_lock: Path, package_name: str = "camset-editor") -> str | None:
    """Extract the locked version of `package_name` from editor/Cargo.lock."""
    if not cargo_lock.is_file():
        return None
    text = cargo_lock.read_text(encoding="utf-8")
    pattern = rf'\[\[package\]\]\s*\nname\s*=\s*"{re.escape(package_name)}"\s*\nversion\s*=\s*"([^"]+)"'
    m = re.search(pattern, text)
    return m.group(1) if m else None


def release_check(root: Path = ROOT) -> list[str]:
    """Check clean git state, matching Cargo versions, changelog section, docs/index.md, and tag availability."""
    problems: list[str] = []

    st = subprocess.run(["git", "status", "--porcelain"], cwd=root, capture_output=True, text=True, check=False)
    if st.returncode != 0:
        problems.append(f"git status failed: {st.stderr.strip() or st.returncode}")
    elif st.stdout.strip():
        problems.append("working tree is not clean (commit or stash changes before releasing)")

    toml_path = root / "editor" / "Cargo.toml"
    lock_path = root / "editor" / "Cargo.lock"
    ver = cargo_package_version(toml_path)
    if not ver:
        problems.append("could not read [package] version from editor/Cargo.toml")
        return problems
    if not re.fullmatch(r"\d+\.\d+\.\d+", ver):
        problems.append(f"editor/Cargo.toml version {ver!r} does not match MAJOR.MINOR.PATCH")

    lock_ver = cargo_lock_version(lock_path)
    if lock_ver != ver:
        problems.append(f"editor/Cargo.lock camset-editor version {lock_ver!r} != editor/Cargo.toml {ver!r}")

    changelog_path = root / "CHANGELOG.md"
    if not changelog_path.is_file():
        problems.append("CHANGELOG.md is missing")
    else:
        changelog = changelog_path.read_text(encoding="utf-8")
        if not re.search(rf"^##\s+{re.escape(ver)}(?:\s|\(|$)", changelog, re.M):
            problems.append(f"CHANGELOG.md has no '## {ver}' section")

    index_path = root / "docs" / "index.md"
    if not index_path.is_file():
        problems.append("docs/index.md is missing")
    else:
        index_text = index_path.read_text(encoding="utf-8")
        if ver not in index_text:
            problems.append(f"docs/index.md does not mention version {ver}")

    tag = subprocess.run(["git", "tag", "--list", f"v{ver}"], cwd=root, capture_output=True, text=True, check=False)
    if tag.returncode == 0 and f"v{ver}" in tag.stdout.splitlines():
        problems.append(f"git tag v{ver} already exists locally (bump version before tagging a new release)")

    return problems


def schema_commands(python_exe: str, root: Path = ROOT) -> list[list[str]]:
    """Build explicit check-jsonschema commands (globs expanded in Python) plus check_help_guide_menu.py."""
    checker = sibling_tool(python_exe, "check-jsonschema")
    cmds: list[list[str]] = []
    for schema_rel, pattern in SCHEMA_CHECKS:
        matched = sorted(p.relative_to(root).as_posix() for p in root.glob(pattern) if p.is_file())
        if matched:
            cmds.append([checker, "--schemafile", schema_rel, *matched])
    cmds.append([python_exe, "kit/tools/check_help_guide_menu.py"])
    return cmds


def cpp_commands(out_dir: Path) -> list[list[str]]:
    """Build C++ compile+run commands for POSIX (with ASan/UBSan) or Windows (clang++/cl when available)."""
    if os.name == "nt":
        out_dir.mkdir(parents=True, exist_ok=True)
        libs = ["iphlpapi", "ws2_32", "shell32", "advapi32"]
        clang = shutil.which("clang++")
        if clang:
            cmds: list[list[str]] = []
            for target in CPP_TESTS:
                exe = str(out_dir / f"{target}.exe")
                cmds.append([
                    clang, "-std=c++17", "-Wall", "-Wextra", "-Wshadow", "-Werror",
                    "-I", "kit/common", f"kit/common/{target}.cpp",
                    *[f"-l{lib}" for lib in libs], "-o", exe,
                ])
                cmds.append([exe])
            return cmds
        cl = shutil.which("cl")
        if cl:
            cmds = []
            for target in CPP_TESTS:
                exe = str(out_dir / f"{target}.exe")
                cmds.append([
                    cl, "/nologo", "/std:c++17", "/EHsc", "/W4", "/WX",
                    "/I", "kit/common", f"kit/common/{target}.cpp",
                    *[f"{lib}.lib" for lib in libs], f"/Fe:{exe}",
                ])
                cmds.append([exe])
            return cmds
        return []
    compiler = "clang++" if sys.platform == "darwin" else (shutil.which("c++") or "g++")
    cmds = []
    for target in CPP_TESTS:
        exe = str(out_dir / target)
        cmds.append([
            compiler, "-std=c++17", "-Wall", "-Wextra", "-Wshadow", "-Werror",
            "-fsanitize=address,undefined", "-fno-omit-frame-pointer",
            "-I", "kit/common", f"kit/common/{target}.cpp", "-o", exe,
        ])
        cmds.append([exe])
    return cmds


def js_commands(root: Path = ROOT) -> list[list[str]]:
    """Build node --check commands for editor/web/js/*.js in sorted order."""
    files = sorted(p.relative_to(root).as_posix() for p in (root / "editor" / "web" / "js").glob("*.js"))
    return [["node", "--check", rel] for rel in files]


PRE_PUSH_HOOK = """#!/bin/sh
set -eu

if [ "${CAMSET_SKIP_PRE_PUSH:-0}" = "1" ]; then
    exit 0
fi

remote_name="${1:-}"
remote_url="${2:-}"
case "$remote_name" in
    github) ;;
    *)
        case "$remote_url" in
            *://github.com/*|*github.com:*) ;;
            *) exit 0 ;;
        esac
        ;;
esac

has_push=0
while IFS=' ' read -r _local_ref local_sha _remote_ref _remote_sha; do
    [ -n "${local_sha:-}" ] || continue
    if [ -n "$(printf '%s' "$local_sha" | tr -d '0')" ]; then
        has_push=1
        break
    fi
done

if [ "$has_push" -eq 0 ]; then
    exit 0
fi

repo_root="$(git rev-parse --show-toplevel)"
if [ -x "$repo_root/.venv/bin/python" ]; then
    py="$repo_root/.venv/bin/python"
elif [ -x "$repo_root/.venv/Scripts/python.exe" ]; then
    py="$repo_root/.venv/Scripts/python.exe"
elif command -v python3 >/dev/null 2>&1 && python3 -c "import sys" >/dev/null 2>&1; then
    py="python3"
else
    py="python"
fi

echo "Running Camset CI-parity verification before push to GitHub ($remote_name)..."
exec "$py" "$repo_root/kit/tools/verify_ci.py"
"""


def install_pre_push_hook(root: Path = ROOT) -> Path:
    """Install a pre-push hook that runs verify_ci.py on pushes to GitHub while keeping Gitea pushes instant."""
    res = subprocess.run(
        ["git", "rev-parse", "--git-path", "hooks"],
        cwd=root,
        capture_output=True,
        text=True,
        check=True,
    )
    hooks_dir = Path(res.stdout.strip())
    if not hooks_dir.is_absolute():
        hooks_dir = (root / hooks_dir).resolve()
    hooks_dir.mkdir(parents=True, exist_ok=True)
    hook_path = hooks_dir / "pre-push"
    hook_path.write_text(PRE_PUSH_HOOK, encoding="utf-8", newline="\n")
    if os.name != "nt":
        hook_path.chmod(0o755)
    return hook_path


def build_steps(
    *,
    root: Path = ROOT,
    python_exe: str,
    kit_only: bool = False,
    editor_only: bool = False,
    no_docs: bool = False,
    serial: bool = False,
    msrv: bool = False,
    cpp_dir: Path | None = None,
) -> list[tuple[str, list[list[str]]]]:
    """Return ordered (step_name, commands) pairs matching kit-ci.yml, editor-ci.yml, and docs.yml."""
    steps: list[tuple[str, list[list[str]]]] = []
    out_dir = cpp_dir or Path(tempfile.gettempdir()) / "camset_verify_ci_cpp"

    if not editor_only:
        ruff_cmd = (
            ["uvx", f"ruff@{RUFF_PIN}", "check", "--force-exclude", "kit"]
            if shutil.which("uvx")
            else [python_exe, "-m", "ruff", "check", "--force-exclude", "kit"]
        )
        use_xdist = not serial and has_xdist(python_exe)
        pytest_cmd = [python_exe, "-m", "pytest", *(["-n", "auto"] if use_xdist else []), "-q", "kit/tests"]
        steps.append(("ruff", [ruff_cmd]))
        steps.append(("pytest", [pytest_cmd]))
        steps.append(("check_public", [[python_exe, "kit/tools/check_public.py", "--all"]]))
        steps.append(("build_docs", [[python_exe, "kit/tools/build_docs.py", "--check"]]))
        steps.append(("json_schemas", schema_commands(python_exe, root)))
        c_cmds = cpp_commands(out_dir)
        steps.append(("cpp_tests", c_cmds))

    if not kit_only:
        steps.append(("web_js", js_commands(root)))
        steps.append(("cargo_clippy", [[
            "cargo", "clippy", "--manifest-path", "editor/Cargo.toml",
            "--release", "--locked", "--all-targets", "--", "-D", "warnings",
        ]]))
        steps.append(("cargo_test", [[
            "cargo", "test", "--manifest-path", "editor/Cargo.toml", "--release", "--locked",
        ]]))
        steps.append(("web_live_contract", [
            ["cargo", "build", "--manifest-path", "editor/Cargo.toml", "--release", "--locked"],
            ["node", "--test", "editor/web/tests/live_contract.test.mjs"],
        ]))
        if msrv:
            msrv_ver = cargo_rust_version(root / "editor" / "Cargo.toml") or "1.88"
            steps.append(("cargo_msrv", [
                ["rustup", "toolchain", "install", msrv_ver, "--profile", "minimal", "--no-self-update"],
                ["cargo", f"+{msrv_ver}", "check", "--manifest-path", "editor/Cargo.toml", "--locked"],
            ]))

    if not editor_only and not no_docs:
        zensical = sibling_tool(python_exe, "zensical")
        steps.append(("docs_site", [[zensical, "build", "--strict"]]))

    return steps


def run_steps(steps: list[tuple[str, list[list[str]]]], root: Path = ROOT) -> int:
    """Execute each verification step in order, stopping immediately on the first failure."""
    env = {**os.environ, "PYTHONUTF8": "1"}
    total_start = time.monotonic()
    for name, cmds in steps:
        if not cmds:
            print(f"[skip] {name}: no native commands configured for this host ({os.name})")
            continue
        t0 = time.monotonic()
        print(f"==> {name} ({len(cmds)} command{'s' if len(cmds) != 1 else ''})", flush=True)
        for cmd in cmds:
            print(f"    $ {' '.join(cmd)}", flush=True)
            res = subprocess.run(cmd, cwd=root, env=env, check=False)
            if res.returncode != 0:
                dt = time.monotonic() - t0
                print(f"[FAIL] {name} exited {res.returncode} after {dt:.1f}s", file=sys.stderr)
                return res.returncode
        dt = time.monotonic() - t0
        print(f"[PASS] {name} ({dt:.1f}s)", flush=True)
    total_dt = time.monotonic() - total_start
    print(f"All CI-parity checks passed in {total_dt:.1f}s.")
    return 0


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    ap = argparse.ArgumentParser(description="Run Camset's local CI-parity and release readiness checks.")
    scope = ap.add_mutually_exclusive_group()
    scope.add_argument("--kit-only", action="store_true", help="Run kit, schema, C++, and docs checks only")
    scope.add_argument("--editor-only", action="store_true", help="Run editor JS, clippy, and Cargo release tests only")
    ap.add_argument("--no-docs", action="store_true", help="Skip strict Zensical docs build")
    ap.add_argument("--serial", action="store_true", help="Run pytest serially without -n auto")
    ap.add_argument("--msrv", action="store_true", help="Also verify editor MSRV from editor/Cargo.toml (rustup + cargo check)")
    ap.add_argument("--list", action="store_true", help="Print planned steps and commands without executing them")
    ap.add_argument("--python", default=None, help="Python interpreter for kit commands (default: .venv Python)")
    ap.add_argument("--install-pre-push", action="store_true",
                    help="Install git pre-push hook that runs verify_ci.py on GitHub pushes only")
    ap.add_argument("--release-check", action="store_true",
                    help="Also verify clean tree, Cargo/lock/CHANGELOG/docs version sync, and unused release tag")
    return ap.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    if args.install_pre_push:
        hook_path = install_pre_push_hook(ROOT)
        print(f"Installed pre-push hook at {hook_path}")
        return 0

    if args.release_check:
        problems = release_check(ROOT)
        if problems:
            print("Release readiness check failed:", file=sys.stderr)
            for p in problems:
                print(f"  - {p}", file=sys.stderr)
            return 1
        print("Release readiness check passed.")

    python_exe = args.python or default_python(ROOT)
    if args.list:
        steps = build_steps(
            root=ROOT,
            python_exe=python_exe,
            kit_only=args.kit_only,
            editor_only=args.editor_only,
            no_docs=args.no_docs,
            serial=args.serial,
            msrv=args.msrv,
        )
        for name, cmds in steps:
            print(f"{name}:")
            if not cmds:
                print("  (skipped on this host)")
            for cmd in cmds:
                print(f"  {' '.join(cmd)}")
        return 0

    with tempfile.TemporaryDirectory(prefix="camset_ci_cpp_") as tmp:
        steps = build_steps(
            root=ROOT,
            python_exe=python_exe,
            kit_only=args.kit_only,
            editor_only=args.editor_only,
            no_docs=args.no_docs,
            serial=args.serial,
            msrv=args.msrv,
            cpp_dir=Path(tmp),
        )
        return run_steps(steps, root=ROOT)


if __name__ == "__main__":
    raise SystemExit(main())

#!/usr/bin/env python3
"""Local CI-parity and release-readiness verifier for Camset.

Runs the same checks as .github/workflows/kit-ci.yml, editor-ci.yml, and docs.yml from one command:
  - ruff check over kit/ (matching .pre-commit-config.yaml / pyproject.toml)
  - full pytest suite over kit/tests (with pytest-xdist -n auto unless --serial)
  - kit/tools/check_public.py --all (plus --push-range for --commits + DCO)
  - kit/tools/build_docs.py --check
  - all 7 JSON Schemas + kit/tools/check_help_guide_menu.py
  - C++ self-tests (camera_net_test, guards_test, lut_file_test) with -Werror + ASan/UBSan
  - macOS Apple Vision OCR helper Swift compile check (ocr_swift on Darwin)
  - editor/web/js/*.js syntax checks (node --check)
  - cargo clippy --release --locked --all-targets -- -D warnings
  - cargo test --release --locked
  - cargo about generate third-party licenses check (when cargo-about is installed)
  - editor/web/tests/live_contract.test.mjs live headless web contract test
  - optional cargo check with MSRV from editor/Cargo.toml (--msrv) and audit (--audit)
  - optional GitHub-only pre-push git hook installation (--install-pre-push)
  - zensical build --strict + proof_viewer --public / --public --single build checks
"""
from __future__ import annotations

import argparse
from collections.abc import Iterable
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
RUFF_PIN = "0.17.8"
CPP_TESTS = ("camera_net_test", "guards_test", "lut_file_test")
SCHEMA_CHECKS = (
    ("schemas/definition.schema.json", "editor/definitions/*.json"),
    ("schemas/camera.schema.json", "data/*/camera_*_fw*.json"),
    ("schemas/help-file.schema.json", "data/*/help_*_fw*.json"),
    ("schemas/settings-reset.schema.json", "data/*/settings_reset_*_fw*.json"),
    ("schemas/hand-tables.schema.json", "data/*/hand_tables_*_fw*.json"),
    ("schemas/coverage-seen.schema.json", "data/*/seen_*_fw*.json"),
    ("schemas/scope.schema.json", "data/scope_template.json"),
    ("schemas/help-catalog.schema.json", "data/help_catalog.json"),
)

DOCS_ONLY_KNOWN_PATHS = (
    "docs",
    "AGENTS.md",
    "README.md",
    "CONTRIBUTING.md",
    ".github/PULL_REQUEST_TEMPLATE.md",
)
DOCS_TESTS_PATHS = (
    "docs",
    "AGENTS.md",
    "README.md",
    "CHANGELOG.md",
    "CONTRIBUTING.md",
    "mkdocs.yml",
    ".github/PULL_REQUEST_TEMPLATE.md",
)
DOCS_SITE_PATHS = (
    "docs",
    "mkdocs.yml",
    "README.md",
    "kit/tools/docs_macros.py",
    "kit/tools/build_docs.py",
    "kit/tools/model_appendix.py",
    "kit/tools/camset_ksy.py",
    "kit/camkit",
    "kit/tools/proof_viewer.py",
    "kit/tools/viewer_pack.py",
    "kit/tools/viewer_public.py",
    "kit/tools/proof_viewer.html",
    "kit/requirements.txt",
    ".github/workflows/docs.yml",
    "editor/definitions",
    "data",
    "schemas",
    "kit/tools/verify_ci.py",
    ".gitea/workflows/ci.yml",
)
KIT_FULL_PATHS = (
    "kit",
    "data",
    "schemas",
    "editor/definitions",
    "editor/Cargo.toml",
    "editor/web",
    "editor/tests/data",
    "editor/packaging",
    ".gitea",
    ".github/workflows",
    ".github/dependabot.yml",
    "LICENSE",
    "pyproject.toml",
    ".pre-commit-config.yaml",
    ".gitignore",
)
KIT_MATRIX_PATHS = (
    "kit",
    "data",
    "schemas",
    "editor/definitions",
    "editor/Cargo.toml",
    "editor/packaging",
    "pyproject.toml",
    ".gitignore",
    ".github/workflows/kit-ci.yml",
    ".gitea/workflows/ci.yml",
)
OCR_PATHS = (
    "kit/ocr",
    "kit/tools/verify_ci.py",
    ".github/workflows/kit-ci.yml",
    ".gitea/workflows/ci.yml",
)
EDITOR_PATHS = (
    "editor",
    "LICENSE",
    "CHANGELOG.md",
    "mkdocs.yml",
    "kit/probe/camset_probe.cpp",
    "kit/probe/CMakeLists.txt",
    "kit/common",
    "schemas/definition.schema.json",
    "data/ILCE-1M2_fw4.00/help_guide_menu_ILCE-1M2_fw4.00.jsonl",
    ".github/workflows/editor-ci.yml",
    ".github/workflows/editor-release.yml",
    ".gitea/workflows/ci.yml",
    ".gitea/workflows/release.yml",
    "kit/tools/verify_ci.py",
)
PACKAGING_PATHS = (
    "editor/packaging",
    "editor/Cargo.toml",
    "editor/Cargo.lock",
    "editor/build.rs",
    "editor/about.toml",
    "editor/about.hbs",
    "LICENSE",
    "kit/probe",
    "kit/common",
    "kit/tools/smoke_packages.py",
    "kit/tools/verify_ci.py",
    ".github/workflows/editor-ci.yml",
    ".github/workflows/editor-release.yml",
    ".gitea/workflows/ci.yml",
    ".gitea/workflows/release.yml",
)
FAST_DOC_PYTESTS = (
    "kit/tests/test_build_docs.py",
    "kit/tests/test_generated_rules.py",
    "kit/tests/test_check_public.py",
    "kit/tests/test_workflows.py",
    "kit/tests/test_gitea_workflow.py",
    "kit/tests/test_smoke_packages.py",
    "kit/tests/test_verify_ci.py",
)


def _norm_repo_path(path: str) -> str:
    return path.replace("\\", "/").lstrip("./")


def _matches_any(path: str, prefixes: tuple[str, ...]) -> bool:
    for prefix in prefixes:
        clean = prefix.rstrip("/")
        if path == clean or path.startswith(clean + "/"):
            return True
    return False


def classify_paths(paths: Iterable[str] | None) -> dict[str, bool]:
    """Classify changed repository paths into CI execution scopes (fail-closed on unknown paths or None)."""
    if paths is None:
        return {
            "kit_full": True,
            "kit_matrix": True,
            "ocr": True,
            "editor": True,
            "packaging": True,
            "docs_tests": True,
            "docs_site": True,
            "run_macos": True,
            "run_windows": True,
            "full_ci": True,
        }

    norm = [_norm_repo_path(p) for p in paths if p and p.strip()]
    kit_full = any(_matches_any(p, KIT_FULL_PATHS) for p in norm)
    kit_matrix = any(_matches_any(p, KIT_MATRIX_PATHS) for p in norm)
    ocr = any(_matches_any(p, OCR_PATHS) for p in norm)
    editor = any(_matches_any(p, EDITOR_PATHS) for p in norm)
    packaging = any(_matches_any(p, PACKAGING_PATHS) for p in norm)
    docs_tests = any(_matches_any(p, DOCS_TESTS_PATHS) for p in norm)
    docs_site = any(_matches_any(p, DOCS_SITE_PATHS) for p in norm)

    known_roots = DOCS_ONLY_KNOWN_PATHS + KIT_FULL_PATHS + EDITOR_PATHS
    if any(not _matches_any(p, known_roots) for p in norm):
        kit_full = True
        kit_matrix = True
        editor = True
        packaging = True

    run_macos = bool(kit_matrix or ocr or editor or packaging)
    run_windows = bool(kit_matrix or editor or packaging)
    full_ci = bool(kit_full and kit_matrix and editor and packaging)
    return {
        "kit_full": kit_full,
        "kit_matrix": kit_matrix,
        "ocr": ocr,
        "editor": editor,
        "packaging": packaging,
        "docs_tests": docs_tests,
        "docs_site": docs_site,
        "run_macos": run_macos,
        "run_windows": run_windows,
        "full_ci": full_ci,
    }


def _git_commit_exists(rev: str, root: Path) -> bool:
    if not rev or not rev.strip("0"):
        return False
    res = subprocess.run(
        ["git", "cat-file", "-e", f"{rev}^{{commit}}"],
        cwd=root,
        capture_output=True,
        check=False,
    )
    return res.returncode == 0


def changed_paths_for_range(
    git_range: str,
    root: Path = ROOT,
    *,
    include_worktree: bool = False,
) -> list[str] | None:
    """Return changed repo-relative paths for `base..head` / `base...head`, or None when range cannot be resolved."""
    if "..." in git_range:
        base, head = git_range.split("...", 1)
    elif ".." in git_range:
        base, head = git_range.split("..", 1)
    else:
        return None
    if not _git_commit_exists(base, root) or not _git_commit_exists(head, root):
        return None

    base_oid = subprocess.run(["git", "rev-parse", f"{base}^{{commit}}"], cwd=root, capture_output=True, text=True, check=False)
    head_oid = subprocess.run(["git", "rev-parse", f"{head}^{{commit}}"], cwd=root, capture_output=True, text=True, check=False)
    if base_oid.returncode != 0 or head_oid.returncode != 0:
        return None
    same = base_oid.stdout.strip() == head_oid.stdout.strip()
    if same and not include_worktree:
        return None

    paths: set[str] = set()
    if not same:
        diff = subprocess.run(
            ["git", "diff", "--name-only", git_range],
            cwd=root,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            check=False,
        )
        if diff.returncode != 0:
            return None
        paths.update(line.strip() for line in diff.stdout.splitlines() if line.strip())

    if include_worktree:
        wt = subprocess.run(
            ["git", "diff", "--name-only", "HEAD"],
            cwd=root,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            check=False,
        )
        if wt.returncode != 0:
            return None
        paths.update(line.strip() for line in wt.stdout.splitlines() if line.strip())
        untracked = subprocess.run(
            ["git", "ls-files", "--others", "--exclude-standard"],
            cwd=root,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            check=False,
        )
        if untracked.returncode != 0:
            return None
        paths.update(line.strip() for line in untracked.stdout.splitlines() if line.strip())
    return sorted(paths)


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
    if (root / "data" / "help_catalog.json").is_file() and (root / "kit" / "tools" / "build_help.py").is_file():
        cmds.append([python_exe, "kit/tools/build_help.py", "--check"])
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
        vswhere = Path(os.environ.get("PROGRAMFILES(X86)", r"C:\Program Files (x86)")) / "Microsoft Visual Studio" / "Installer" / "vswhere.exe"
        if vswhere.is_file():
            res = subprocess.run(
                [
                    str(vswhere),
                    "-latest",
                    "-products",
                    "*",
                    "-requires",
                    "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
                    "-property",
                    "installationPath",
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            vs_path = res.stdout.strip().splitlines()[0].strip() if res.returncode == 0 and res.stdout.strip() else ""
            vcvars = Path(vs_path) / "VC" / "Auxiliary" / "Build" / "vcvars64.bat" if vs_path else None
            if vcvars and vcvars.is_file():
                cmd_file = out_dir / "run_cpp_tests.cmd"
                lines = ["@echo off", f'call "{vcvars}" >nul || exit /b 1']
                for target in CPP_TESTS:
                    exe = str(out_dir / f"{target}.exe")
                    obj = str(out_dir / f"{target}.obj")
                    extra_libs = "iphlpapi.lib ws2_32.lib shell32.lib advapi32.lib"
                    lines.append(
                        f'cl /nologo /std:c++17 /EHsc /W4 /WX /D_CRT_SECURE_NO_WARNINGS /I kit\\common /Fe:"{exe}" /Fo:"{obj}" kit\\common\\{target}.cpp {extra_libs} || exit /b 1'
                    )
                    lines.append(f'"{exe}" || exit /b 1')
                cmd_file.write_text("\r\n".join(lines) + "\r\n", encoding="ascii")
                return [["cmd.exe", "/c", str(cmd_file)]]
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
is_github=0
case "$remote_name" in
    github) is_github=1 ;;
    *)
        case "$remote_url" in
            *://github.com/*|*github.com:*) is_github=1 ;;
        esac
        ;;
esac

has_push=0
push_range=""
cr=$(printf '\\r')
while IFS=" $cr" read -r _local_ref local_sha _remote_ref remote_sha; do
    [ -n "${local_sha:-}" ] || continue
    if [ -n "$(printf '%s' "$local_sha" | tr -d '0')" ]; then
        has_push=1
        if [ -z "$push_range" ]; then
            if [ -n "${remote_sha:-}" ] && [ -n "$(printf '%s' "$remote_sha" | tr -d '0')" ] \
                    && [ "$(git cat-file -t "$remote_sha" 2>/dev/null || true)" = "commit" ]; then
                push_range="$remote_sha..$local_sha"
            else
                base=$(git merge-base "$local_sha" "refs/remotes/$remote_name/main" 2>/dev/null \
                    || git merge-base "$local_sha" refs/remotes/github/main 2>/dev/null \
                    || git merge-base "$local_sha" main 2>/dev/null || true)
                if [ -n "$base" ] && [ "$base" != "$local_sha" ]; then
                    push_range="$base..$local_sha"
                elif [ "$base" != "$local_sha" ]; then
                    push_range="$local_sha"
                fi
            fi
        fi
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

if [ "$is_github" -eq 1 ]; then
    echo "Running Camset CI-parity verification before push to GitHub ($remote_name)..."
    if [ -n "$push_range" ]; then
        exec "$py" "$repo_root/kit/tools/verify_ci.py" --auto-scope --if-unverified --push-range "$push_range"
    fi
    exec "$py" "$repo_root/kit/tools/verify_ci.py" --all --if-unverified
fi

echo "Running fast public + DCO verification before push to $remote_name..."
if [ -n "$push_range" ]; then
    exec "$py" "$repo_root/kit/tools/verify_ci.py" --push-range "$push_range"
fi
exec "$py" "$repo_root/kit/tools/check_public.py" --all
"""


def _resolve_git_path(root: Path, *git_args: str) -> Path:
    res = subprocess.run(
        ["git", "rev-parse", *git_args],
        cwd=root,
        capture_output=True,
        text=True,
        check=True,
    )
    p = Path(res.stdout.strip())
    return p.resolve() if p.is_absolute() else (root / p).resolve()


def install_pre_push_hook(root: Path = ROOT, *, force: bool = False) -> Path:
    """Install a pre-push hook with fast public/DCO checks on Gitea and stamped full CI-parity checks on GitHub.

    Refuses to write outside the repository's own git directory (e.g. when core.hooksPath points to a shared
    global hooks folder), and refuses without `force=True` to overwrite a symlink or non-Camset pre-push hook.
    """
    git_dir = _resolve_git_path(root, "--git-dir")
    common_dir = _resolve_git_path(root, "--git-common-dir")
    hooks_dir = _resolve_git_path(root, "--git-path", "hooks")
    if not (hooks_dir.is_relative_to(git_dir) or hooks_dir.is_relative_to(common_dir)):
        raise RuntimeError(
            f"Refusing to write pre-push hook outside repository git directory "
            f"({hooks_dir} is outside {common_dir}; is core.hooksPath configured?)"
        )
    hooks_dir.mkdir(parents=True, exist_ok=True)
    hook_path = hooks_dir / "pre-push"
    if hook_path.is_symlink():
        if not force:
            raise RuntimeError(
                f"Refusing to overwrite symlinked pre-push hook at {hook_path} (pass --force to replace the symlink)"
            )
        hook_path.unlink()
    elif hook_path.exists() and not force:
        existing = hook_path.read_text(encoding="utf-8", errors="replace")
        if "kit/tools/verify_ci.py" not in existing:
            raise RuntimeError(
                f"Refusing to overwrite existing custom pre-push hook at {hook_path} (pass --force to replace it)"
            )
    hook_path.write_text(PRE_PUSH_HOOK, encoding="utf-8", newline="\n")
    if os.name != "nt":
        hook_path.chmod(0o755)
    return hook_path


def compute_workspace_digest(root: Path = ROOT) -> str | None:
    """Hash all tracked and non-ignored untracked file paths and contents so clean commits match pre-commit runs."""
    res = subprocess.run(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
        cwd=root,
        capture_output=True,
        check=False,
    )
    if res.returncode != 0:
        return None
    rels = sorted({p.decode("utf-8", "surrogateescape") for p in res.stdout.split(b"\0") if p})
    h = hashlib.sha256()
    for rel in rels:
        h.update(rel.encode("utf-8", "surrogateescape"))
        h.update(b"\0")
        p = root / rel
        if p.is_symlink():
            h.update(b"L")
            h.update(os.readlink(p).encode("utf-8", "surrogateescape"))
        elif p.is_file():
            h.update(b"F")
            with p.open("rb") as f:
                while chunk := f.read(65536):
                    h.update(chunk)
        else:
            h.update(b"MISSING")
        h.update(b"\0")
    return h.hexdigest()


def _stamp_path(root: Path = ROOT) -> Path | None:
    res = subprocess.run(
        ["git", "rev-parse", "--git-path", "camset_verify_ci_stamp.json"],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    if res.returncode != 0:
        return None
    p = Path(res.stdout.strip())
    return p if p.is_absolute() else (root / p).resolve()


def write_verify_stamp(root: Path = ROOT, *, steps: Iterable[str] | None = None) -> None:
    """Record a passing verify_ci.py stamp (full or scoped step subset) for the current workspace digest inside .git/."""
    digest = compute_workspace_digest(root)
    stamp = _stamp_path(root)
    if digest is None or stamp is None:
        return
    stamp.parent.mkdir(parents=True, exist_ok=True)
    payload = {
        "digest": digest,
        "timestamp": time.time(),
        "full": steps is None,
        "steps": sorted(set(steps)) if steps is not None else None,
    }
    stamp.write_text(json.dumps(payload), encoding="utf-8")


def has_fresh_verify_stamp(
    root: Path = ROOT,
    max_age_secs: int = 86_400,
    *,
    required_steps: Iterable[str] | None = None,
) -> tuple[bool, float]:
    """Return (True, age_secs) if the current workspace digest matches a recent passing verify_ci.py stamp."""
    stamp = _stamp_path(root)
    if stamp is None or not stamp.is_file():
        return (False, 0.0)
    try:
        data = json.loads(stamp.read_text(encoding="utf-8"))
        saved_digest = data.get("digest")
        ts = float(data.get("timestamp", 0.0))
        is_full = bool(data.get("full", True))
        saved_steps = data.get("steps")
    except (OSError, ValueError, TypeError):
        return (False, 0.0)
    age = time.time() - ts
    if not isinstance(saved_digest, str) or age < 0 or age >= max_age_secs:
        return (False, 0.0)
    if not is_full:
        if required_steps is None or not isinstance(saved_steps, list):
            return (False, 0.0)
        if not (set(required_steps) <= set(saved_steps)):
            return (False, 0.0)
    cur = compute_workspace_digest(root)
    if cur is None or cur != saved_digest:
        return (False, 0.0)
    return (True, age)


DCO_RE = re.compile(r"^Signed-off-by:\s+(.+?)\s+<([^@\s]+@[^>\s]+)>\s*$", re.M)


def push_range_check(push_range: str, python_exe: str, root: Path = ROOT) -> int:
    """Verify check_public --commits and author-matching DCO Signed-off-by headers across `push_range`."""
    res = subprocess.run(
        [python_exe, "kit/tools/check_public.py", "--commits", push_range],
        cwd=root,
        check=False,
    )
    if res.returncode != 0:
        return res.returncode

    log = subprocess.run(
        ["git", "log", "--no-merges", "--format=%H%x00%an%x00%ae%x00%cn%x00%ce%x00%s%x00%B%x1e", push_range],
        cwd=root,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        check=False,
    )
    if log.returncode != 0:
        print(log.stderr.strip() or f"git log failed for {push_range}", file=sys.stderr)
        return log.returncode or 1

    unsigned: list[str] = []
    mismatched: list[str] = []
    for rec in log.stdout.split("\x1e"):
        rec = rec.strip("\r\n")
        if not rec:
            continue
        parts = rec.split("\x00", 6)
        if len(parts) < 7:
            continue
        sha, author_name, author_email, committer_name, committer_email, subj, body = parts
        signoffs = DCO_RE.findall(body)
        if not signoffs:
            unsigned.append(f"{sha[:12]} {subj}")
            continue
        want_email = author_email.strip().lower()
        want_name = author_name.strip()
        gh_web_commit = committer_name.strip() == "GitHub" and committer_email.strip().lower() == "noreply@github.com"
        if gh_web_commit:
            ok = any(bool(name.strip()) and email.strip().lower() == want_email for name, email in signoffs)
        else:
            ok = any(name.strip() == want_name and email.strip().lower() == want_email for name, email in signoffs)
        if not ok:
            mismatched.append(f"{sha[:12]} {subj} (author: {want_name} <{author_email.strip()}>)")
    if unsigned:
        print("DCO sign-off missing (commit with git commit -s):", file=sys.stderr)
        for line in unsigned:
            print(f"  - {line}", file=sys.stderr)
        return 1
    if mismatched:
        print("DCO sign-off does not match commit author:", file=sys.stderr)
        for line in mismatched:
            print(f"  - {line}", file=sys.stderr)
        return 1
    return 0


def build_steps(
    *,
    root: Path = ROOT,
    python_exe: str,
    kit_only: bool = False,
    editor_only: bool = False,
    no_docs: bool = False,
    serial: bool = False,
    msrv: bool = False,
    audit: bool = False,
    require_about: bool = False,
    cpp_dir: Path | None = None,
    scope: dict[str, bool] | None = None,
) -> list[tuple[str, list[list[str]]]]:
    """Return ordered (step_name, commands) pairs matching kit-ci.yml, editor-ci.yml, and docs.yml."""
    if scope is not None:
        return build_scoped_steps(
            scope=scope,
            root=root,
            python_exe=python_exe,
            no_docs=no_docs,
            serial=serial,
            msrv=msrv,
            audit=audit,
            require_about=require_about,
            cpp_dir=cpp_dir,
        )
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
        if sys.platform == "darwin" and shutil.which("swiftc"):
            ocr_bin = out_dir / "ocr"
            steps.append(("ocr_swift", [
                ["swiftc", "-O", "kit/ocr/ocr.swift", "-o", str(ocr_bin)],
            ]))

    if not kit_only:
        steps.append(("web_js", js_commands(root)))
        steps.append(("cargo_clippy", [[
            "cargo", "clippy", "--manifest-path", "editor/Cargo.toml",
            "--release", "--locked", "--all-targets", "--", "-D", "warnings",
        ]]))
        steps.append(("cargo_test", [[
            "cargo", "test", "--manifest-path", "editor/Cargo.toml", "--release", "--locked",
        ]]))
        if require_about or shutil.which("cargo-about"):
            steps.append(("cargo_about", [[
                "cargo", "about", "generate",
                "--manifest-path", "editor/Cargo.toml",
                "--config", "editor/about.toml",
                "--locked",
                "-o", str(out_dir / "THIRD_PARTY_LICENSES.html"),
                "editor/about.hbs",
            ]]))
        steps.append(("web_live_contract", [
            ["cargo", "build", "--manifest-path", "editor/Cargo.toml", "--release", "--locked"],
            ["node", "--test", "editor/web/tests/live_contract.test.mjs"],
        ]))
        if msrv:
            msrv_ver = cargo_rust_version(root / "editor" / "Cargo.toml") or "1.95"
            steps.append(("cargo_msrv", [
                ["rustup", "toolchain", "install", msrv_ver, "--profile", "minimal", "--no-self-update"],
                ["cargo", f"+{msrv_ver}", "check", "--manifest-path", "editor/Cargo.toml", "--locked"],
            ]))

    if audit:
        if not kit_only:
            steps.append(("cargo_audit", [[
                "cargo", "audit", "--file", "editor/Cargo.lock",
            ]]))
        if not editor_only:
            pip_audit = sibling_tool(python_exe, "pip-audit")
            steps.append(("pip_audit", [
                [pip_audit, "--requirement", "kit/requirements.txt", "--strict", "--desc", "on", "--progress-spinner", "off"],
                [pip_audit, "--requirement", "kit/requirements-rapidocr.txt", "--no-deps", "--disable-pip",
                 "--strict", "--desc", "on", "--progress-spinner", "off"],
            ]))

    if not editor_only and not no_docs:
        zensical = sibling_tool(python_exe, "zensical")
        steps.append(("docs_site", [
            [zensical, "build", "--strict"],
            [python_exe, "kit/tools/proof_viewer.py", "--public", "--out", str(out_dir / "public_viewer")],
            [python_exe, "kit/tools/proof_viewer.py", "--public", "--single", "--out", str(out_dir / "camset-viewer.html")],
        ]))

    return steps


def build_scoped_steps(
    *,
    scope: dict[str, bool],
    root: Path = ROOT,
    python_exe: str,
    no_docs: bool = False,
    serial: bool = False,
    msrv: bool = False,
    audit: bool = False,
    require_about: bool = False,
    cpp_dir: Path | None = None,
) -> list[tuple[str, list[list[str]]]]:
    """Return ordered (step_name, commands) pairs for a classified change scope while keeping Tier-1 gates unconditional."""
    steps: list[tuple[str, list[list[str]]]] = []
    out_dir = cpp_dir or Path(tempfile.gettempdir()) / "camset_verify_ci_cpp"

    if scope.get("kit_full", True):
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
        steps.append(("cpp_tests", cpp_commands(out_dir)))
    else:
        steps.append(("check_public", [[python_exe, "kit/tools/check_public.py", "--all"]]))
        steps.append(("build_docs", [[python_exe, "kit/tools/build_docs.py", "--check"]]))
        if scope.get("docs_tests", False):
            steps.append(("docs_tests", [[python_exe, "-m", "pytest", "-q", *FAST_DOC_PYTESTS]]))

    if scope.get("ocr", False) and sys.platform == "darwin" and shutil.which("swiftc"):
        ocr_bin = out_dir / "ocr"
        steps.append(("ocr_swift", [
            ["swiftc", "-O", "kit/ocr/ocr.swift", "-o", str(ocr_bin)],
        ]))

    if scope.get("editor", True):
        steps.append(("web_js", js_commands(root)))
        steps.append(("cargo_clippy", [[
            "cargo", "clippy", "--manifest-path", "editor/Cargo.toml",
            "--release", "--locked", "--all-targets", "--", "-D", "warnings",
        ]]))
        steps.append(("cargo_test", [[
            "cargo", "test", "--manifest-path", "editor/Cargo.toml", "--release", "--locked",
        ]]))
        if require_about or shutil.which("cargo-about"):
            steps.append(("cargo_about", [[
                "cargo", "about", "generate",
                "--manifest-path", "editor/Cargo.toml",
                "--config", "editor/about.toml",
                "--locked",
                "-o", str(out_dir / "THIRD_PARTY_LICENSES.html"),
                "editor/about.hbs",
            ]]))
        steps.append(("web_live_contract", [
            ["cargo", "build", "--manifest-path", "editor/Cargo.toml", "--release", "--locked"],
            ["node", "--test", "editor/web/tests/live_contract.test.mjs"],
        ]))
        if msrv:
            msrv_ver = cargo_rust_version(root / "editor" / "Cargo.toml") or "1.95"
            steps.append(("cargo_msrv", [
                ["rustup", "toolchain", "install", msrv_ver, "--profile", "minimal", "--no-self-update"],
                ["cargo", f"+{msrv_ver}", "check", "--manifest-path", "editor/Cargo.toml", "--locked"],
            ]))

    if audit:
        if scope.get("editor", True):
            steps.append(("cargo_audit", [[
                "cargo", "audit", "--file", "editor/Cargo.lock",
            ]]))
        if scope.get("kit_full", True):
            pip_audit = sibling_tool(python_exe, "pip-audit")
            steps.append(("pip_audit", [
                [pip_audit, "--requirement", "kit/requirements.txt", "--strict", "--desc", "on", "--progress-spinner", "off"],
                [pip_audit, "--requirement", "kit/requirements-rapidocr.txt", "--no-deps", "--disable-pip",
                 "--strict", "--desc", "on", "--progress-spinner", "off"],
            ]))

    if scope.get("docs_site", False) and not no_docs:
        zensical = sibling_tool(python_exe, "zensical")
        steps.append(("docs_site", [
            [zensical, "build", "--strict"],
            [python_exe, "kit/tools/proof_viewer.py", "--public", "--out", str(out_dir / "public_viewer")],
            [python_exe, "kit/tools/proof_viewer.py", "--public", "--single", "--out", str(out_dir / "camset-viewer.html")],
        ]))

    return steps


def _rustup_bin_dir() -> str | None:
    """Return keg-only Homebrew rustup bin dir on macOS when cargo on PATH is not rustup's proxy."""
    cargo = shutil.which("cargo")
    resolved = Path(cargo).resolve() if cargo is not None else None
    if resolved is not None and resolved.name == "rustup":
        return None
    for cand in (Path("/opt/homebrew/opt/rustup/bin"), Path("/usr/local/opt/rustup/bin")):
        if (cand / "rustup").is_file() and (cand / "cargo").is_file():
            if resolved is not None and resolved == (cand / "cargo").resolve():
                return None
            return str(cand)
    return None


def run_steps(steps: list[tuple[str, list[list[str]]]], root: Path = ROOT) -> int:
    """Execute each verification step in order, stopping immediately on the first failure."""
    env = {**os.environ, "PYTHONUTF8": "1"}
    if sys.platform == "darwin" and not (root / "kit" / "ocr" / "ocr").is_file() and not (root / "runs").is_dir():
        env.setdefault("CAMSET_OCR", "rapidocr")
    total_start = time.monotonic()
    for name, cmds in steps:
        if not cmds:
            print(f"[skip] {name}: no native commands configured for this host ({os.name})")
            continue
        t0 = time.monotonic()
        print(f"==> {name} ({len(cmds)} command{'s' if len(cmds) != 1 else ''})", flush=True)
        step_env = {**env, "CAMSET_REQUIRE_BROWSER": "1"} if name == "web_live_contract" else env
        msrv_rb = _rustup_bin_dir() if name == "cargo_msrv" else None
        if msrv_rb is not None:
            step_env = {**step_env, "PATH": f"{msrv_rb}{os.pathsep}{step_env.get('PATH', '')}"}
        for cmd in cmds:
            exec_cmd = (
                [str(Path(msrv_rb) / cmd[0]), *cmd[1:]]
                if (msrv_rb and (Path(msrv_rb) / cmd[0]).is_file())
                else cmd
            )
            print(f"    $ {' '.join(cmd)}", flush=True)
            res = subprocess.run(exec_cmd, cwd=root, env=step_env, check=False)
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
    scope.add_argument("--auto-scope", action="store_true", help="Scope checks to paths changed in --push-range (plus worktree edits); fail-closed to full suite")
    scope.add_argument("--all", dest="full", action="store_true", help="Run the full kit + editor + docs suite even with --push-range")
    ap.add_argument("--classify-range", default=None, help="Print CI scope booleans for RANGE (base...head or base..head) and exit")
    ap.add_argument("--event", default="", help="CI event name for --classify-range (workflow_dispatch forces full CI)")
    ap.add_argument("--write-github-output", action="store_true", help="Append --classify-range key=value lines to $GITHUB_OUTPUT when set")
    ap.add_argument("--no-docs", action="store_true", help="Skip strict Zensical docs build")
    ap.add_argument("--serial", action="store_true", help="Run pytest serially without -n auto")
    ap.add_argument("--msrv", action="store_true", help="Also verify editor MSRV from editor/Cargo.toml (rustup + cargo check)")
    ap.add_argument("--audit", action="store_true", help="Also run cargo audit and pip-audit")
    ap.add_argument("--push-range", default=None, help="Verify check_public --commits and DCO Signed-off-by across RANGE")
    ap.add_argument("--list", action="store_true", help="Print planned steps and commands without executing them")
    ap.add_argument("--python", default=None, help="Python interpreter for kit commands (default: .venv Python)")
    ap.add_argument("--install-pre-push", action="store_true",
                    help="Install git pre-push hook (fast public/DCO gate on Gitea; stamped full CI-parity on GitHub)")
    ap.add_argument("--force", action="store_true",
                    help="With --install-pre-push, replace an existing non-Camset or symlinked .git/hooks/pre-push")
    ap.add_argument("--if-unverified", action="store_true",
                    help="Skip the full build/test suite when this exact workspace tree already passed verify_ci.py recently (still runs --push-range and check_public.py --all)")
    ap.add_argument("--release-check", action="store_true",
                    help="Also verify clean tree, Cargo/lock/CHANGELOG/docs version sync, and unused release tag")
    return ap.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    if args.install_pre_push:
        try:
            hook_path = install_pre_push_hook(ROOT, force=args.force)
        except RuntimeError as exc:
            print(f"error: {exc}", file=sys.stderr)
            return 1
        print(f"Installed pre-push hook at {hook_path}")
        return 0

    if args.classify_range is not None:
        paths = None if args.event == "workflow_dispatch" else changed_paths_for_range(args.classify_range, root=ROOT)
        classified = classify_paths(paths)
        lines = [f"{k}={'true' if v else 'false'}" for k, v in classified.items()]
        for line in lines:
            print(line)
        gh_out = os.environ.get("GITHUB_OUTPUT")
        if args.write_github_output and gh_out:
            with Path(gh_out).open("a", encoding="utf-8") as f:
                f.write("\n".join(lines) + "\n")
        return 0

    python_exe = args.python or default_python(ROOT)
    if args.push_range and not args.list:
        rc = push_range_check(args.push_range, python_exe=python_exe, root=ROOT)
        if rc != 0:
            return rc
        if not (args.kit_only or args.editor_only or args.auto_scope or args.full):
            print(f"Push range checks (check_public + DCO) passed for {args.push_range}.")
            return 0

    resolved_scope: dict[str, bool] | None = None
    is_partial_auto_scope = False
    if args.auto_scope:
        paths = changed_paths_for_range(args.push_range, root=ROOT, include_worktree=True) if args.push_range else None
        resolved_scope = classify_paths(paths)
        is_partial_auto_scope = not resolved_scope["full_ci"]
        scope_summary = ", ".join(k for k in ("kit_full", "ocr", "editor", "packaging", "docs_tests", "docs_site") if resolved_scope[k])
        print(f"Auto-scoped CI plan: {scope_summary or 'tier-1 only'} (full_ci={'true' if resolved_scope['full_ci'] else 'false'}).")

    is_full = not (args.kit_only or args.editor_only or args.no_docs or is_partial_auto_scope)

    if args.release_check:
        problems = release_check(ROOT)
        if problems:
            print("Release readiness check failed:", file=sys.stderr)
            for p in problems:
                print(f"  - {p}", file=sys.stderr)
            return 1
        print("Release readiness check passed.")

    if args.list:
        steps = build_steps(
            root=ROOT,
            python_exe=python_exe,
            kit_only=args.kit_only,
            editor_only=args.editor_only,
            no_docs=args.no_docs,
            serial=args.serial,
            msrv=args.msrv,
            audit=args.audit,
            require_about=bool(args.release_check),
            scope=resolved_scope,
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
            audit=args.audit,
            require_about=bool(args.release_check),
            cpp_dir=Path(tmp),
            scope=resolved_scope,
        )
        step_names = [name for name, _ in steps]
        if args.if_unverified and (args.full or args.auto_scope or not (args.kit_only or args.editor_only)):
            ok, age = has_fresh_verify_stamp(ROOT, required_steps=None if is_full else step_names)
            if ok:
                res = subprocess.run([python_exe, "kit/tools/check_public.py", "--all"], cwd=ROOT, check=False)
                if res.returncode != 0:
                    return res.returncode
                label = "full verify_ci.py" if is_full else f"scoped verify_ci.py ({', '.join(step_names)})"
                print(f"[PASS] Workspace tree already passed {label} {age:.0f}s ago; skipping duplicate rebuild.")
                return 0
        rc = run_steps(steps, root=ROOT)
        if rc == 0:
            if is_full:
                write_verify_stamp(ROOT)
            elif args.auto_scope and not args.no_docs:
                write_verify_stamp(ROOT, steps=step_names)
        return rc


if __name__ == "__main__":
    raise SystemExit(main())

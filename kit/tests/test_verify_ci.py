"""Tests for kit/tools/verify_ci.py: CLI step selection, CI parity coverage, and release-readiness checks."""
from __future__ import annotations

import subprocess
import sys
from pathlib import Path

import yaml

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))

import verify_ci  # noqa: E402
from camkit import ROOT  # noqa: E402


def _init_release_repo(tmp_path: Path, version: str = "0.5.1") -> Path:
    (tmp_path / "editor").mkdir()
    (tmp_path / "docs").mkdir()
    (tmp_path / "editor" / "Cargo.toml").write_text(
        f'[package]\nname = "camset-editor"\nversion = "{version}"\n',
        encoding="utf-8",
    )
    (tmp_path / "editor" / "Cargo.lock").write_text(
        f'[[package]]\nname = "other"\nversion = "1.0.0"\n\n'
        f'[[package]]\nname = "camset-editor"\nversion = "{version}"\n',
        encoding="utf-8",
    )
    (tmp_path / "CHANGELOG.md").write_text(
        f"# Changelog\n\n## Unreleased\n\n## {version} (2026-12-08)\n\nSummary.\n",
        encoding="utf-8",
    )
    (tmp_path / "docs" / "index.md").write_text(
        f"## Version\n\n{version} (released 2026-12-08).\n",
        encoding="utf-8",
    )
    subprocess.run(["git", "init"], cwd=tmp_path, check=True, capture_output=True)
    subprocess.run(["git", "config", "user.name", "Test User"], cwd=tmp_path, check=True, capture_output=True)
    subprocess.run(["git", "config", "user.email", "test@example.com"], cwd=tmp_path, check=True, capture_output=True)
    subprocess.run(["git", "add", "."], cwd=tmp_path, check=True, capture_output=True)
    subprocess.run(["git", "commit", "-m", "init"], cwd=tmp_path, check=True, capture_output=True)
    return tmp_path


def test_build_steps_respects_scope_and_serial_flags(tmp_path, monkeypatch):
    py = sys.executable
    monkeypatch.setattr(verify_ci, "has_xdist", lambda p: True)

    full = verify_ci.build_steps(root=ROOT, python_exe=py, cpp_dir=tmp_path)
    names = [name for name, _ in full]
    assert names == [
        "ruff", "pytest", "check_public", "build_docs", "json_schemas",
        "cpp_tests", "web_js", "cargo_clippy", "cargo_test", "web_live_contract", "docs_site",
    ]
    assert "-n" in dict(full)["pytest"][0]

    kit_only = verify_ci.build_steps(root=ROOT, python_exe=py, kit_only=True, no_docs=True, serial=True, cpp_dir=tmp_path)
    kit_names = [name for name, _ in kit_only]
    assert kit_names == ["ruff", "pytest", "check_public", "build_docs", "json_schemas", "cpp_tests"]
    assert "-n" not in dict(kit_only)["pytest"][0]

    editor_only = verify_ci.build_steps(root=ROOT, python_exe=py, editor_only=True, cpp_dir=tmp_path)
    assert [name for name, _ in editor_only] == ["web_js", "cargo_clippy", "cargo_test", "web_live_contract"]


def test_list_cli_exits_zero_and_skips_execution(capsys):
    code = verify_ci.main(["--list", "--editor-only"])
    out = capsys.readouterr().out
    assert (
        code == 0
        and "cargo_clippy:" in out
        and "cargo_test:" in out
        and "web_live_contract:" in out
        and "pytest:" not in out
    )


def test_release_check_passes_when_clean_and_flags_each_mismatch(tmp_path):
    repo = _init_release_repo(tmp_path, "0.5.1")
    assert verify_ci.release_check(repo) == []

    # Existing tag
    subprocess.run(["git", "tag", "v0.5.1"], cwd=repo, check=True, capture_output=True)
    assert any("already exists" in p for p in verify_ci.release_check(repo))
    subprocess.run(["git", "tag", "-d", "v0.5.1"], cwd=repo, check=True, capture_output=True)

    # Lockfile version mismatch
    (repo / "editor" / "Cargo.lock").write_text('[[package]]\nname = "camset-editor"\nversion = "0.5.0"\n', encoding="utf-8")
    assert any("Cargo.lock" in p for p in verify_ci.release_check(repo))
    (repo / "editor" / "Cargo.lock").write_text('[[package]]\nname = "camset-editor"\nversion = "0.5.1"\n', encoding="utf-8")

    # Missing CHANGELOG heading
    (repo / "CHANGELOG.md").write_text("# Changelog\n\n## Unreleased\n", encoding="utf-8")
    assert any("CHANGELOG.md" in p for p in verify_ci.release_check(repo))
    (repo / "CHANGELOG.md").write_text("# Changelog\n\n## 0.5.1 (2026-12-08)\n", encoding="utf-8")

    # Missing docs/index.md version (also leaves working tree dirty)
    (repo / "docs" / "index.md").write_text("## Version\n\nold\n", encoding="utf-8")
    problems = verify_ci.release_check(repo)
    assert any("not clean" in p for p in problems) and any("docs/index.md" in p for p in problems)


def test_verify_ci_stays_in_sync_with_kit_ci_schemas_and_cpp_tests():
    wf = yaml.safe_load((ROOT / ".github" / "workflows" / "kit-ci.yml").read_text(encoding="utf-8"))
    kit_steps = wf["jobs"]["kit"]["steps"]
    ci_schema_lines = "\n".join(s.get("run", "") for s in kit_steps if "schema" in (s.get("name") or "").lower())
    for schema_rel, glob_pat in verify_ci.SCHEMA_CHECKS:
        assert schema_rel in ci_schema_lines and glob_pat in ci_schema_lines, (schema_rel, glob_pat)
    assert any("check_help_guide_menu.py" in (s.get("run") or "") for s in kit_steps)

    cpp_runs = "\n".join(s.get("run", "") for s in kit_steps if ".cpp" in (s.get("run") or ""))
    for target in verify_ci.CPP_TESTS:
        assert f"{target}.cpp" in cpp_runs, target

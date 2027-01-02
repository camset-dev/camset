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
    monkeypatch.setattr(verify_ci.shutil, "which", lambda name: None)

    full = verify_ci.build_steps(root=ROOT, python_exe=py, cpp_dir=tmp_path)
    names = [name for name, _ in full]
    assert names == [
        "ruff", "pytest", "check_public", "build_docs", "json_schemas",
        "cpp_tests", "web_js", "cargo_clippy", "cargo_test", "web_live_contract", "docs_site",
    ]
    assert "-n" in dict(full)["pytest"][0]
    docs_cmds = dict(full)["docs_site"]
    assert any("proof_viewer.py" in " ".join(c) and "--single" not in c for c in docs_cmds)
    assert any("proof_viewer.py" in " ".join(c) and "--single" in c for c in docs_cmds)

    kit_only = verify_ci.build_steps(root=ROOT, python_exe=py, kit_only=True, no_docs=True, serial=True, cpp_dir=tmp_path)
    kit_names = [name for name, _ in kit_only]
    assert kit_names == ["ruff", "pytest", "check_public", "build_docs", "json_schemas", "cpp_tests"]
    assert "-n" not in dict(kit_only)["pytest"][0]

    editor_only = verify_ci.build_steps(root=ROOT, python_exe=py, editor_only=True, cpp_dir=tmp_path)
    assert [name for name, _ in editor_only] == ["web_js", "cargo_clippy", "cargo_test", "web_live_contract"]

    monkeypatch.setattr(verify_ci.sys, "platform", "darwin")
    monkeypatch.setattr(verify_ci.shutil, "which", lambda name: f"/usr/bin/{name}" if name in ("swiftc", "cargo-about", "uvx") else None)
    with_extras = verify_ci.build_steps(root=ROOT, python_exe=py, audit=True, cpp_dir=tmp_path)
    extra_names = [name for name, _ in with_extras]
    assert "ocr_swift" in extra_names and "cargo_about" in extra_names
    assert "cargo_audit" in extra_names and "pip_audit" in extra_names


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


def test_cargo_rust_version_and_msrv_step(tmp_path, monkeypatch):
    monkeypatch.setattr(verify_ci.shutil, "which", lambda _name: None)
    assert verify_ci.cargo_rust_version(ROOT / "editor" / "Cargo.toml") == "1.95"
    steps = verify_ci.build_steps(root=ROOT, python_exe=sys.executable, editor_only=True, msrv=True, cpp_dir=tmp_path)
    assert [name for name, _ in steps] == ["web_js", "cargo_clippy", "cargo_test", "web_live_contract", "cargo_msrv"]
    msrv_cmds = dict(steps)["cargo_msrv"]
    assert msrv_cmds[0] == ["rustup", "toolchain", "install", "1.95", "--profile", "minimal", "--no-self-update"]
    assert msrv_cmds[1] == ["cargo", "+1.95", "check", "--manifest-path", "editor/Cargo.toml", "--locked"]


def test_install_pre_push_hook_gates_gitea_fast_and_github_stamped(tmp_path):
    import json
    import os
    import shutil

    sh_exe = shutil.which("sh")
    assert sh_exe, "POSIX sh is required to run git pre-push hook tests"

    repo = _init_release_repo(tmp_path, "0.5.1")
    tools_dir = repo / "kit" / "tools"
    tools_dir.mkdir(parents=True)
    calls_log = repo / "verify_calls.jsonl"
    (tools_dir / "verify_ci.py").write_text(
        f"import json, pathlib, sys\np = pathlib.Path({str(calls_log)!r})\n"
        "lines = p.read_text() if p.exists() else ''\n"
        "p.write_text(lines + json.dumps(sys.argv[1:]) + '\\n')\n",
        encoding="utf-8",
    )

    hook = verify_ci.install_pre_push_hook(repo)
    assert hook.is_file()
    if os.name != "nt":
        assert hook.stat().st_mode & 0o111

    real_oid = "1" * 40
    zero_oid = "0" * 40
    base = subprocess.run(["git", "rev-parse", "HEAD"], cwd=repo, capture_output=True, text=True, check=True).stdout.strip()

    # Delete-only push on either remote skips verify_ci.py
    for remote, url in (
        ("gitea", "https://git.example.org/camset/camset.git"),
        ("github", "https://github.com/camset-dev/camset.git"),
    ):
        del_res = subprocess.run(
            [sh_exe, str(hook), remote, url],
            cwd=repo,
            input=f"(delete) {zero_oid} refs/heads/old {real_oid}\n",
            text=True,
            capture_output=True,
            check=False,
        )
        assert del_res.returncode == 0, del_res.stderr
    assert not calls_log.exists()

    # Gitea push runs fast --push-range gate without --all
    gitea_res = subprocess.run(
        [sh_exe, str(hook), "gitea", "https://git.example.org/camset/camset.git"],
        cwd=repo,
        input=f"refs/heads/main {real_oid} refs/heads/main {base}\n",
        text=True,
        capture_output=True,
        check=False,
    )
    assert gitea_res.returncode == 0, gitea_res.stderr

    # GitHub push runs --auto-scope --if-unverified --push-range gate
    gh_res = subprocess.run(
        [sh_exe, str(hook), "github", "https://github.com/camset-dev/camset.git"],
        cwd=repo,
        input=f"refs/heads/main {real_oid} refs/heads/main {base}\n",
        text=True,
        capture_output=True,
        check=False,
    )
    assert gh_res.returncode == 0, gh_res.stderr
    recorded = [json.loads(line) for line in calls_log.read_text(encoding="utf-8").splitlines()]
    assert recorded == [
        ["--push-range", f"{base}..{real_oid}"],
        ["--auto-scope", "--if-unverified", "--push-range", f"{base}..{real_oid}"],
    ]


def test_push_range_check_enforces_dco_and_forwards_range_from_pre_push_hook(tmp_path):
    import json
    import shutil

    repo = _init_release_repo(tmp_path, "0.5.1")
    tools_dir = repo / "kit" / "tools"
    tools_dir.mkdir(parents=True)
    # Create a signed commit vs base commit.
    base = subprocess.run(["git", "rev-parse", "HEAD"], cwd=repo, capture_output=True, text=True, check=True).stdout.strip()
    (repo / "README.md").write_text("# Doc\n", encoding="utf-8")
    subprocess.run(["git", "add", "README.md"], cwd=repo, check=True, capture_output=True)
    subprocess.run(["git", "commit", "-s", "-m", "signed doc update"], cwd=repo, check=True, capture_output=True)
    signed_head = subprocess.run(["git", "rev-parse", "HEAD"], cwd=repo, capture_output=True, text=True, check=True).stdout.strip()

    # Copy stub check_public.py so push_range_check runs offline inside tmp_path.
    (tools_dir / "check_public.py").write_text("import sys\nsys.exit(0)\n", encoding="utf-8")
    assert verify_ci.push_range_check(f"{base}..{signed_head}", sys.executable, root=repo) == 0

    # Add an unsigned commit -> push_range_check must fail DCO check.
    (repo / "README.md").write_text("# Doc 2\n", encoding="utf-8")
    subprocess.run(["git", "add", "README.md"], cwd=repo, check=True, capture_output=True)
    subprocess.run(["git", "commit", "-m", "unsigned doc update"], cwd=repo, check=True, capture_output=True)
    unsigned_head = subprocess.run(["git", "rev-parse", "HEAD"], cwd=repo, check=True, capture_output=True, text=True).stdout.strip()
    assert verify_ci.push_range_check(f"{signed_head}..{unsigned_head}", sys.executable, root=repo) != 0

    # Commit with mismatched Signed-off-by identity must also be rejected.
    (repo / "README.md").write_text("# Doc 3\n", encoding="utf-8")
    subprocess.run(["git", "add", "README.md"], cwd=repo, check=True, capture_output=True)
    subprocess.run(
        ["git", "commit", "-m", "mismatched dco\n\nSigned-off-by: Other Person <other@example.com>"],
        cwd=repo,
        check=True,
        capture_output=True,
    )
    mismatch_head = subprocess.run(["git", "rev-parse", "HEAD"], cwd=repo, check=True, capture_output=True, text=True).stdout.strip()
    assert verify_ci.push_range_check(f"{unsigned_head}..{mismatch_head}", sys.executable, root=repo) != 0

    # Non-GitHub local commit with matching email but differing author name must be rejected.
    import os
    base_env = os.environ.copy()
    local_diff_env = {
        **base_env,
        "GIT_AUTHOR_NAME": "taggie313",
        "GIT_AUTHOR_EMAIL": "contrib@example.com",
        "GIT_COMMITTER_NAME": "Maintainer",
        "GIT_COMMITTER_EMAIL": "maintainer@example.com",
    }
    (repo / "README.md").write_text("# Doc 4\n", encoding="utf-8")
    subprocess.run(["git", "add", "README.md"], cwd=repo, check=True, capture_output=True)
    subprocess.run(
        ["git", "commit", "-m", "local diff name\n\nSigned-off-by: Real Name <contrib@example.com>"],
        cwd=repo, env=local_diff_env, check=True, capture_output=True,
    )
    local_diff_head = subprocess.run(["git", "rev-parse", "HEAD"], cwd=repo, check=True, capture_output=True, text=True).stdout.strip()
    assert verify_ci.push_range_check(f"{mismatch_head}..{local_diff_head}", sys.executable, root=repo) != 0

    # GitHub web squash-merge commit with matching email and different display name must pass.
    gh_env = {
        **base_env,
        "GIT_AUTHOR_NAME": "taggie313",
        "GIT_AUTHOR_EMAIL": "contrib@example.com",
        "GIT_COMMITTER_NAME": "GitHub",
        "GIT_COMMITTER_EMAIL": "noreply@github.com",
    }
    (repo / "README.md").write_text("# Doc 5\n", encoding="utf-8")
    subprocess.run(["git", "add", "README.md"], cwd=repo, check=True, capture_output=True)
    subprocess.run(
        ["git", "commit", "-m", "github squash ok\n\nSigned-off-by: Real Name <contrib@example.com>"],
        cwd=repo, env=gh_env, check=True, capture_output=True,
    )
    gh_ok_head = subprocess.run(["git", "rev-parse", "HEAD"], cwd=repo, check=True, capture_output=True, text=True).stdout.strip()
    assert verify_ci.push_range_check(f"{local_diff_head}..{gh_ok_head}", sys.executable, root=repo) == 0

    # GitHub web squash-merge commit with mismatched email must still be rejected.
    (repo / "README.md").write_text("# Doc 6\n", encoding="utf-8")
    subprocess.run(["git", "add", "README.md"], cwd=repo, check=True, capture_output=True)
    subprocess.run(
        ["git", "commit", "-m", "github squash bad email\n\nSigned-off-by: Real Name <wrong@example.com>"],
        cwd=repo, env=gh_env, check=True, capture_output=True,
    )
    gh_bad_head = subprocess.run(["git", "rev-parse", "HEAD"], cwd=repo, check=True, capture_output=True, text=True).stdout.strip()
    assert verify_ci.push_range_check(f"{gh_ok_head}..{gh_bad_head}", sys.executable, root=repo) != 0

    sh_exe = shutil.which("sh")
    assert sh_exe
    argv_log = repo / "argv.txt"
    (tools_dir / "verify_ci.py").write_text(
        f"import json, pathlib, sys\npathlib.Path({str(argv_log)!r}).write_text(json.dumps(sys.argv[1:]))\n",
        encoding="utf-8",
    )
    hook = verify_ci.install_pre_push_hook(repo)
    assert b"\r" not in hook.read_bytes()
    res = subprocess.run(
        [sh_exe, str(hook), "github", "https://github.com/camset-dev/camset.git"],
        cwd=repo,
        input=f"refs/heads/main {unsigned_head} refs/heads/main {base}\r\n".encode(),
        capture_output=True,
        check=False,
    )
    assert res.returncode == 0, res.stderr.decode("utf-8", "replace")
    assert json.loads(argv_log.read_text(encoding="utf-8")) == [
        "--auto-scope", "--if-unverified", "--push-range", f"{base}..{unsigned_head}",
    ]


def test_workspace_digest_stamp_skips_duplicate_rebuild_and_invalidates_on_edit(tmp_path):
    repo = _init_release_repo(tmp_path, "0.5.1")
    ok, _ = verify_ci.has_fresh_verify_stamp(repo)
    assert ok is False

    # Edit file, write stamp, then commit identical bytes -> stamp stays valid!
    (repo / "README.md").write_text("hello\n", encoding="utf-8")
    verify_ci.write_verify_stamp(repo)
    ok_dirty, _ = verify_ci.has_fresh_verify_stamp(repo)
    assert ok_dirty is True

    subprocess.run(["git", "add", "README.md"], cwd=repo, check=True, capture_output=True)
    subprocess.run(["git", "commit", "-s", "-m", "add readme"], cwd=repo, check=True, capture_output=True)
    ok_committed, _ = verify_ci.has_fresh_verify_stamp(repo)
    assert ok_committed is True

    # Modify tracked file -> stamp invalidates
    (repo / "README.md").write_text("changed\n", encoding="utf-8")
    assert verify_ci.has_fresh_verify_stamp(repo)[0] is False

    # Restore tracked file -> valid again; add untracked file -> invalidates
    (repo / "README.md").write_text("hello\n", encoding="utf-8")
    assert verify_ci.has_fresh_verify_stamp(repo)[0] is True
    (repo / "extra.txt").write_text("new\n", encoding="utf-8")
    assert verify_ci.has_fresh_verify_stamp(repo)[0] is False


def test_classify_paths_scopes_and_fails_closed():
    docs = verify_ci.classify_paths(["docs/images/proof-viewer-menu.png", "docs/index.md"])
    assert docs["kit_full"] is False
    assert docs["kit_matrix"] is False
    assert docs["editor"] is False
    assert docs["packaging"] is False
    assert docs["docs_tests"] is True
    assert docs["docs_site"] is True
    assert docs["run_macos"] is False
    assert docs["run_windows"] is False
    assert docs["full_ci"] is False

    viewer = verify_ci.classify_paths(["kit/tools/proof_viewer.html", "kit/tests/test_proof_viewer.py"])
    assert viewer["kit_full"] is True
    assert viewer["kit_matrix"] is True
    assert viewer["editor"] is False
    assert viewer["packaging"] is False
    assert viewer["docs_site"] is True
    assert viewer["run_macos"] is True
    assert viewer["run_windows"] is True
    assert viewer["full_ci"] is False

    editor_only = verify_ci.classify_paths(["editor/src/pages/detail.rs"])
    assert editor_only["editor"] is True
    assert editor_only["packaging"] is False
    assert editor_only["kit_full"] is False
    assert editor_only["docs_site"] is False
    assert editor_only["run_macos"] is True
    assert editor_only["run_windows"] is True
    assert editor_only["full_ci"] is False

    release_prep = verify_ci.classify_paths(["editor/Cargo.toml", "CHANGELOG.md", "docs/index.md"])
    assert release_prep["packaging"] is True
    assert release_prep["editor"] is True
    assert release_prep["full_ci"] is True

    installer = verify_ci.classify_paths(["editor/packaging/windows/installer.iss"])
    assert installer["packaging"] is True
    assert installer["editor"] is True
    assert installer["full_ci"] is True

    unknown = verify_ci.classify_paths(["mystery_new_file.xyz"])
    assert unknown["kit_full"] is True
    assert unknown["editor"] is True
    assert unknown["packaging"] is True
    assert unknown["full_ci"] is True

    everything = verify_ci.classify_paths(None)
    assert all(everything.values())


def test_scoped_verify_stamp_never_satisfies_full_ci(tmp_path):
    repo = _init_release_repo(tmp_path, "0.5.1")
    subset = ["check_public", "build_docs", "docs_site"]
    verify_ci.write_verify_stamp(repo, steps=subset)
    assert verify_ci.has_fresh_verify_stamp(repo, required_steps=subset)[0] is True
    assert verify_ci.has_fresh_verify_stamp(repo, required_steps=["check_public"])[0] is True
    assert verify_ci.has_fresh_verify_stamp(repo, required_steps=["check_public", "cargo_test"])[0] is False
    assert verify_ci.has_fresh_verify_stamp(repo, required_steps=None)[0] is False

    verify_ci.write_verify_stamp(repo)
    assert verify_ci.has_fresh_verify_stamp(repo, required_steps=None)[0] is True
    assert verify_ci.has_fresh_verify_stamp(repo, required_steps=subset)[0] is True


def test_install_pre_push_hook_refuses_external_hookspath_symlinks_and_foreign_hooks(tmp_path):
    import os
    import pytest

    # conftest isolates every test's git config from the host's global config (issue #67).
    assert os.environ.get("GIT_CONFIG_NOSYSTEM") == "1"
    assert os.environ.get("GIT_CONFIG_GLOBAL") and Path(os.environ["GIT_CONFIG_GLOBAL"]).is_file()

    repo_dir = tmp_path / "repo"
    repo_dir.mkdir()
    repo = _init_release_repo(repo_dir, "0.5.1")
    shared_hooks = tmp_path / "shared_hooks"
    shared_hooks.mkdir()
    shared_pre_push = shared_hooks / "pre-push"
    shared_pre_push.write_text("#!/bin/sh\necho user-global-hook\n", encoding="utf-8")

    # 1. External core.hooksPath is unconditionally refused (even with force=True) and never touched.
    subprocess.run(["git", "config", "core.hooksPath", str(shared_hooks)], cwd=repo, check=True, capture_output=True)
    for force in (False, True):
        with pytest.raises(RuntimeError, match="outside repository git directory"):
            verify_ci.install_pre_push_hook(repo, force=force)
    assert shared_pre_push.read_text(encoding="utf-8") == "#!/bin/sh\necho user-global-hook\n"
    subprocess.run(["git", "config", "--unset", "core.hooksPath"], cwd=repo, check=True, capture_output=True)

    # 2. Existing custom .git/hooks/pre-push is refused without force=True, and replaced with force=True.
    local_hook = repo / ".git" / "hooks" / "pre-push"
    local_hook.parent.mkdir(parents=True, exist_ok=True)
    local_hook.write_text("#!/bin/sh\necho custom-local-hook\n", encoding="utf-8")
    with pytest.raises(RuntimeError, match="existing custom pre-push hook"):
        verify_ci.install_pre_push_hook(repo)
    assert local_hook.read_text(encoding="utf-8") == "#!/bin/sh\necho custom-local-hook\n"
    verify_ci.install_pre_push_hook(repo, force=True)
    assert "kit/tools/verify_ci.py" in local_hook.read_text(encoding="utf-8")
    # Re-installing over Camset's own hook stays idempotent without force=True.
    verify_ci.install_pre_push_hook(repo)

    # 3. Symlinked .git/hooks/pre-push is refused without force=True, and force=True unlinks the symlink
    #    without overwriting the target file it pointed to.
    local_hook.unlink()
    try:
        local_hook.symlink_to(shared_pre_push)
    except OSError:
        return  # Windows without symlink privilege
    with pytest.raises(RuntimeError, match="symlinked pre-push hook"):
        verify_ci.install_pre_push_hook(repo)
    assert shared_pre_push.read_text(encoding="utf-8") == "#!/bin/sh\necho user-global-hook\n"
    verify_ci.install_pre_push_hook(repo, force=True)
    assert not local_hook.is_symlink()
    assert shared_pre_push.read_text(encoding="utf-8") == "#!/bin/sh\necho user-global-hook\n"

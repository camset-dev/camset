"""Offline structural tests for .gitea/workflows/ci.yml and .gitea/workflows/release.yml."""
from __future__ import annotations

import ast
import os
from pathlib import Path
import re
import subprocess
import yaml

ROOT = Path(__file__).resolve().parents[2]
GITEA_CI = ROOT / ".gitea" / "workflows" / "ci.yml"
GITEA_RELEASE = ROOT / ".gitea" / "workflows" / "release.yml"
GITHUB_EDITOR_CI = ROOT / ".github" / "workflows" / "editor-ci.yml"


def _gitea_wf(path: Path = GITEA_CI) -> dict:
    return yaml.safe_load(path.read_text(encoding="utf-8"))


def _pinned_gh_checkout() -> str:
    return next(
        s["uses"]
        for s in yaml.safe_load(GITHUB_EDITOR_CI.read_text(encoding="utf-8"))["jobs"]["changes"]["steps"]
        if s.get("uses", "").startswith("actions/checkout@")
    )


def test_gitea_workflow_triggers_permissions_and_pinned_checkout():
    wf = _gitea_wf()
    on = wf.get("on", wf.get(True))
    assert set(on) == {"pull_request", "workflow_dispatch"}
    assert wf["permissions"] == {"contents": "read"}

    gh_checkout = _pinned_gh_checkout()
    jobs = wf["jobs"]
    assert set(jobs) == {"linux", "macos", "windows"}
    for job_name, job in jobs.items():
        assert 0 < job["timeout-minutes"] <= 90, job_name
        checkouts = [s for s in job["steps"] if s.get("uses", "").startswith("actions/checkout@")]
        assert checkouts and checkouts[0]["uses"] == gh_checkout, job_name
        assert checkouts[0]["with"]["persist-credentials"] is False, job_name
        assert checkouts[0]["with"].get("fetch-depth") == 0, job_name


def test_gitea_workflow_covers_all_three_os_checks_hash_locks_and_vm_teardown():
    ci_wf = _gitea_wf()
    assert ci_wf.get("env", {}).get("CAMSET_REQUIRE_BROWSER") == "1"
    jobs = ci_wf["jobs"]

    linux_steps = jobs["linux"]["steps"]
    for job_name in ("linux", "macos", "windows"):
        scope_step = next(s for s in jobs[job_name]["steps"] if s.get("id") == "scope")
        assert "verify_ci.py --classify-range" in scope_step["run"], job_name
        assert "--event" in scope_step["run"] and "--write-github-output" in scope_step["run"], job_name

    linux_text = "\n".join(s.get("run", "") for s in linux_steps)
    assert "sys.modules[spec.name] = mod" in linux_text
    assert "CAMSET_DEFINITIONS_DIR" in linux_text
    assert "verify_ci.py" in linux_text and "--msrv" in linux_text
    assert "--auto-scope" in linux_text
    assert "--push-range" in linux_text
    assert "--require-hashes -r kit/requirements.txt" in linux_text
    assert "--no-deps --require-hashes -r kit/requirements-rapidocr.txt" in linux_text
    assert "smoke_packages.py --linux-docker" in linux_text
    assert 'ERROR: CAMSET_CRSDK_LINUX_ZIP is set' in linux_text
    linux_smoke = next(s for s in linux_steps if "smoke_packages.py --linux-docker" in s.get("run", ""))
    assert linux_smoke.get("if") == "steps.scope.outputs.packaging == 'true'"

    mac_steps = jobs["macos"]["steps"]
    mac_text = "\n".join(s.get("run", "") for s in mac_steps)
    assert "python3.14" in mac_text
    assert "--require-hashes -r kit/requirements.txt" in mac_text
    assert "ocr.swift" in mac_text and "kit/ocr/build/ocr" in mac_text and "smoke_packages.py --macos" in mac_text
    assert "CAMSET_CRSDK_MAC_ZIP" in mac_text
    assert 'ERROR: CAMSET_CRSDK_MAC_ZIP is set' in mac_text
    assert 'if [ "$PACKAGING" = "true" ]' in mac_text
    assert "live_contract.test.mjs" in mac_text

    win_steps = jobs["windows"]["steps"]
    win_start = next(s for s in win_steps if s.get("name") == "Start Windows KVM guest on demand")
    assert win_start.get("if") == "steps.scope.outputs.run_windows == 'true'"
    win_ci = next(s for s in win_steps if "Inno Setup installer smoke" in s.get("name", ""))
    assert win_ci.get("if") == "steps.scope.outputs.run_windows == 'true'"
    win_text = "\n".join(s.get("run", "") for s in win_steps)
    assert "git bundle create" in win_text
    assert "-products *" in win_text
    assert "cargo clippy --release --locked --all-targets -- -D warnings" in win_text
    assert "smoke_packages.py --windows-kvm --keep-win-running" in win_text
    assert 'if [ "$PACKAGING" = "true" ]' in win_text
    assert "CAMSET_CRSDK_WIN_ZIP" in win_text
    assert 'ERROR: CAMSET_CRSDK_WIN_ZIP is set' in win_text
    assert "--require-hashes -r kit\\requirements.txt" in win_text

    stop_step = win_steps[-1]
    assert stop_step.get("if") == "always()"
    assert "docker compose" in stop_step.get("run", "") and "stop" in stop_step.get("run", "")


def test_gitea_release_workflow_triggers_jobs_and_release_contracts():
    wf = _gitea_wf(GITEA_RELEASE)
    assert wf.get("env", {}).get("CAMSET_REQUIRE_BROWSER") == "1"
    on = wf.get("on", wf.get(True))
    assert on["push"] == {"tags": ["v*"]}
    assert "workflow_dispatch" in on
    assert wf["permissions"] == {"contents": "write"}

    gh_checkout = _pinned_gh_checkout()
    jobs = wf["jobs"]
    assert set(jobs) == {"prepare", "build-linux", "build-macos", "build-windows", "publish"}
    for job_name, job in jobs.items():
        assert 0 < job["timeout-minutes"] <= 90, job_name
        uses = [s["uses"] for s in job["steps"] if "uses" in s]
        assert uses == [gh_checkout], f"{job_name}: expected only pinned checkout action, got {uses}"
        checkout = job["steps"][0]
        assert checkout["with"]["persist-credentials"] is False, job_name
        assert checkout["with"].get("fetch-depth") == 0, job_name

    prep_text = "\n".join(s.get("run", "") for s in jobs["prepare"]["steps"])
    assert "refs/remotes/origin/main" in prep_text
    assert "editor/Cargo.toml" in prep_text
    assert "CHANGELOG.md" in prep_text
    assert "docs/index.md" in prep_text
    assert "verify_ci.py" in prep_text
    assert "SKIP_VERIFY_CI" in prep_text
    assert "HEAD^{tree}" in prep_text
    assert "Camset Gitea CI / " in prep_text
    assert "check_public.py --all" in prep_text
    assert "proof_viewer.py --public --single" in prep_text
    assert "camset-viewer.html" in prep_text

    for build_name in ("build-linux", "build-macos", "build-windows"):
        assert jobs[build_name]["needs"] == "prepare"
        text = "\n".join(s.get("run", "") for s in jobs[build_name]["steps"])
        assert "cargo test --release --locked" in text, build_name
        assert "cargo about generate --locked" in text, build_name
        assert "live_contract.test.mjs" in text, build_name

    linux_rel_text = "\n".join(s.get("run", "") for s in jobs["build-linux"]["steps"])
    assert "/tmp/rel-linux-smoke/unpack" in linux_rel_text

    win_steps = jobs["build-windows"]["steps"]
    win_text = "\n".join(s.get("run", "") for s in win_steps)
    assert "VersionInfo" in win_text
    assert "installer.iss" in win_text
    assert "x86_64-pc-windows-msvc" in win_text
    assert win_steps[-1].get("if") == "always()"
    assert "docker compose" in win_steps[-1].get("run", "") and "stop" in win_steps[-1].get("run", "")

    pub = jobs["publish"]
    assert pub["needs"] == ["prepare", "build-linux", "build-macos", "build-windows"]
    pub_text = "\n".join(s.get("run", "") for s in pub["steps"])
    assert "SHA256SUMS" in pub_text
    assert '"draft": False' in pub_text
    assert "sha256sum -c SHA256SUMS" in pub_text


def test_gitea_workflows_shell_and_heredoc_syntax():
    for path in (GITEA_CI, GITEA_RELEASE):
        wf = _gitea_wf(path)
        for job_name, job in wf["jobs"].items():
            for idx, step in enumerate(job["steps"]):
                run = step.get("run", "")
                if not run:
                    continue
                sname = step.get("name", f"step[{idx}]")
                for m in re.finditer(r"<<'([A-Z0-9_]+)'", run):
                    tag = m.group(1)
                    rest = run[m.end():].splitlines()[1:]
                    assert tag in rest, f"{path.name} {job_name} {sname}: missing {tag}"
                    if tag == "PY":
                        ast.parse("\n".join(rest[: rest.index(tag)]))
                if os.name != "nt":
                    shell = "bash" if step.get("shell") == "bash" else "sh"
                    res = subprocess.run([shell, "-n"], input=run, text=True, capture_output=True, check=False)
                    assert res.returncode == 0, f"{path.name} {job_name} {sname}: {res.stderr}"

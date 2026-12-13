"""Offline structural tests for .gitea/workflows/ci.yml."""
from __future__ import annotations

from pathlib import Path
import yaml

ROOT = Path(__file__).resolve().parents[2]
GITEA_CI = ROOT / ".gitea" / "workflows" / "ci.yml"
GITHUB_EDITOR_CI = ROOT / ".github" / "workflows" / "editor-ci.yml"


def _gitea_wf() -> dict:
    return yaml.safe_load(GITEA_CI.read_text(encoding="utf-8"))


def test_gitea_workflow_triggers_permissions_and_pinned_checkout():
    wf = _gitea_wf()
    on = wf.get("on", wf.get(True))
    assert {"push", "pull_request", "workflow_dispatch"}.issubset(set(on))
    assert wf["permissions"] == {"contents": "read"}

    gh_checkout = next(
        s["uses"]
        for s in yaml.safe_load(GITHUB_EDITOR_CI.read_text(encoding="utf-8"))["jobs"]["changes"]["steps"]
        if s.get("uses", "").startswith("actions/checkout@")
    )
    jobs = wf["jobs"]
    assert set(jobs) == {"linux", "macos", "windows"}
    for job_name, job in jobs.items():
        assert 0 < job["timeout-minutes"] <= 45, job_name
        checkouts = [s for s in job["steps"] if s.get("uses", "").startswith("actions/checkout@")]
        assert checkouts and checkouts[0]["uses"] == gh_checkout, job_name
        assert checkouts[0]["with"]["persist-credentials"] is False, job_name
        assert checkouts[0]["with"].get("fetch-depth") == 0, job_name


def test_gitea_workflow_covers_all_three_os_checks_hash_locks_and_vm_teardown():
    jobs = _gitea_wf()["jobs"]

    linux_text = "\n".join(s.get("run", "") for s in jobs["linux"]["steps"])
    assert "sys.modules[spec.name] = mod" in linux_text
    assert "CAMSET_DEFINITIONS_DIR" in linux_text
    assert "verify_ci.py" in linux_text and "--msrv" in linux_text
    assert "--push-range" in linux_text
    assert "--require-hashes -r kit/requirements.txt" in linux_text
    assert "--no-deps --require-hashes -r kit/requirements-rapidocr.txt" in linux_text
    assert "smoke_packages.py --linux-docker" in linux_text

    mac_text = "\n".join(s.get("run", "") for s in jobs["macos"]["steps"])
    assert "python3.14" in mac_text
    assert "--require-hashes -r kit/requirements.txt" in mac_text
    assert "ocr.swift" in mac_text and "smoke_packages.py --macos" in mac_text
    assert "CAMSET_CRSDK_MAC_ZIP" in mac_text

    win_steps = jobs["windows"]["steps"]
    win_text = "\n".join(s.get("run", "") for s in win_steps)
    assert "git bundle create" in win_text
    assert "-products *" in win_text
    assert "cargo clippy --release --locked --all-targets -- -D warnings" in win_text
    assert "smoke_packages.py --windows-kvm --keep-win-running" in win_text
    assert "CAMSET_CRSDK_WIN_ZIP" in win_text
    assert "--require-hashes -r kit\\requirements.txt" in win_text

    stop_step = win_steps[-1]
    assert stop_step.get("if") == "always()"
    assert "docker compose" in stop_step.get("run", "") and "stop" in stop_step.get("run", "")

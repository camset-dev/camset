"""Unit tests for kit/tools/smoke_packages.py (plan generation, hygiene, dry-run, list)."""
from __future__ import annotations

import importlib.util
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
MOD_PATH = ROOT / "kit" / "tools" / "smoke_packages.py"

SPEC = importlib.util.spec_from_file_location("smoke_packages", MOD_PATH)
assert SPEC and SPEC.loader
smoke_packages = importlib.util.module_from_spec(SPEC)
sys.modules["smoke_packages"] = smoke_packages
SPEC.loader.exec_module(smoke_packages)


def test_list_and_dry_run_macos_plan(capsys):
    rc = smoke_packages.main(["--macos", "--list"])
    assert rc == 0
    out = capsys.readouterr().out
    assert "macos:" in out
    assert "build_macos_app.sh" in out
    assert "live_contract.test.mjs" in out

    rc_dry = smoke_packages.main(["--macos", "--dry-run"])
    assert rc_dry == 0
    dry_out = capsys.readouterr().out
    assert "cargo build --release --locked" in dry_out
    assert "codesign --verify --deep --strict" in dry_out


def test_linux_docker_plan_supports_local_remote_and_sdk_zip(capsys):
    rc_local = smoke_packages.main(["--linux-docker", "--list"])
    assert rc_local == 0
    out_local = capsys.readouterr().out
    assert "linux-docker:" in out_local
    assert "/var/tmp/camset-ci" in out_local

    rc_remote = smoke_packages.main([
        "--linux-docker",
        "--remote", "builder@ci.example.org",
        "--remote-dir", "/var/tmp/custom-ci",
        "--sdk-zip", "/var/tmp/CrSDK_test_Linux64PC.zip",
        "--dry-run",
    ])
    assert rc_remote == 0
    out_remote = capsys.readouterr().out
    assert "builder@ci.example.org" in out_remote
    assert "/var/tmp/custom-ci" in out_remote
    assert "/tmp/crsdk.zip:ro" in out_remote
    assert "--features cli --root /usr/local cargo-about" in smoke_packages.LINUX_DOCKERFILE
    assert "google-chrome-stable" in smoke_packages.LINUX_DOCKERFILE
    assert "kaitai-struct-compiler" in smoke_packages.LINUX_DOCKERFILE
    for pkg in ("fonts-noto-core", "fonts-symbola", "fonts-noto-color-emoji", "fonts-dejavu-core", "fc-cache -f"):
        assert pkg in smoke_packages.LINUX_DOCKERFILE

    inner = smoke_packages.linux_container_inner_script(with_sdk=True)
    assert 'HOME="/tmp/camset home"' in inner
    assert "--setup-sdk /tmp/crsdk.zip" in inner
    assert "press C4" in inner
    assert "camlink --ip 999.1.1.1" in inner
    assert "desktop-file-validate" in inner
    assert "live_contract.test.mjs" in inner


def test_windows_kvm_plan_handles_direct_and_remote_ssh(capsys):
    rc = smoke_packages.main([
        "--windows-kvm",
        "--remote", "builder@ci.example.org",
        "--win-ssh-port", "2222",
        "--win-user", "Docker",
        "--win-ssh-key", "/var/tmp/win_key",
        "--sdk-zip", "/var/tmp/CrSDK_test_Win64.zip",
        "--keep-win-running",
        "--dry-run",
    ])
    assert rc == 0
    out = capsys.readouterr().out
    assert "smoke_packages: windows-kvm" in out
    assert "builder@ci.example.org" in out
    assert "Docker@127.0.0.1" in out
    assert "/var/tmp/win_key" in out
    assert "installer.iss" in out
    assert "camset_editor.exe --setup-sdk" in out
    assert "live_contract.test.mjs" in out

    rc_list = smoke_packages.main(["--windows-kvm", "--list"])
    assert rc_list == 0
    assert "windows-kvm:" in capsys.readouterr().out


def test_all_flag_selects_every_platform():
    args = smoke_packages.parse_args(["--all", "--list"])
    assert smoke_packages.resolve_targets(args) == ("macos", "linux-docker", "windows-kvm")

#!/usr/bin/env python3
"""End-to-end installer and first-run package smoke tests for Camset.

Exercises real packaged outputs (not just raw cargo targets):
  - --macos: builds Camset Editor.app + .dmg, mounts read-only, runs codesign --verify,
    and runs editor/web/tests/live_contract.test.mjs against the bundled binary.
  - --linux-docker: builds the Linux release tarball in a cached Ubuntu 24.04 container
    (locally or over --remote SSH), installs with a space in $HOME, checks the .desktop
    Exec= quoting and bundled definitions, runs live_contract.test.mjs, and (with --sdk-zip)
    builds and smoke-checks kit/probe against a read-only mounted Sony CrSDK zip.
  - --windows-kvm: connects over SSH to a Windows guest, optionally exercises silent Inno
    Setup install/uninstall, and runs live_contract.test.mjs against camset_editor.exe.
"""
from __future__ import annotations

import argparse
from dataclasses import dataclass
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
DEFAULT_REMOTE_DIR = "/var/tmp/camset-ci"
DOCKER_IMAGE = "camset-ci-ubuntu:24.04"
REMOTE_HOST_RE_SAFE_EXAMPLE = "builder@ci.example.org"

LINUX_DOCKERFILE = """FROM ubuntu:24.04
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \\
    ca-certificates curl build-essential cmake pkg-config python3 python3-venv python3-pip nodejs unzip git file \\
    libxkbcommon-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \\
    libwayland-dev libudev-dev libxml2 libxml2-dev \\
    && rm -rf /var/lib/apt/lists/*
ENV RUSTUP_HOME=/opt/rust/rustup CARGO_HOME=/opt/rust/cargo PATH=/opt/rust/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
RUN mkdir -p /opt/rust/rustup /opt/rust/cargo \\
    && curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable --profile minimal --component clippy \\
    && rustup toolchain install 1.88 --profile minimal --no-self-update \\
    && chmod -R a+rwX /opt/rust
"""


@dataclass(frozen=True)
class SmokeConfig:
    """Resolved target selection and host parameters for a smoke run."""

    targets: tuple[str, ...]
    remote: str | None = None
    remote_dir: str = DEFAULT_REMOTE_DIR
    sdk_zip: str | None = None
    win_host: str = "127.0.0.1"
    win_ssh_port: int = 2222
    win_user: str = "Docker"
    win_ssh_key: str | None = None
    win_installer: str | None = None
    keep_win_running: bool = False
    dry_run: bool = False


def resolve_targets(args: argparse.Namespace) -> tuple[str, ...]:
    """Resolve requested target list from CLI flags, defaulting to the current host."""
    if args.all:
        return ("macos", "linux-docker", "windows-kvm")
    picked: list[str] = []
    if args.macos:
        picked.append("macos")
    if args.linux_docker:
        picked.append("linux-docker")
    if args.windows_kvm:
        picked.append("windows-kvm")
    if picked:
        return tuple(picked)
    if sys.platform == "darwin" and not args.remote:
        return ("macos",)
    return ("linux-docker",)


def _run_cmd(cmd: list[str], *, cwd: Path | None = None, dry_run: bool = False, env: dict[str, str] | None = None) -> int:
    print(f"    $ {shlex.join(cmd)}", flush=True)
    if dry_run:
        return 0
    res = subprocess.run(cmd, cwd=cwd, env=env, check=False)
    return res.returncode


def _ensure_licenses_placeholder(editor_dir: Path, dry_run: bool) -> None:
    """Populate editor/target/dist/THIRD_PARTY_LICENSES.html via cargo-about or a valid placeholder."""
    dist_dir = editor_dir / "target" / "dist"
    licenses = dist_dir / "THIRD_PARTY_LICENSES.html"
    if dry_run:
        print(f"    # stage {licenses} (via cargo about generate --locked or minimal HTML fallback)")
        return
    dist_dir.mkdir(parents=True, exist_ok=True)
    if shutil.which("cargo-about"):
        host_res = subprocess.run(["rustc", "-vV"], capture_output=True, text=True, check=True)
        host_triple = next(
            (ln.split("host:", 1)[1].strip() for ln in host_res.stdout.splitlines() if ln.startswith("host:")),
            "",
        )
        cmd = ["cargo", "about", "generate", "--locked"]
        if host_triple:
            cmd.extend(["--target", host_triple])
        cmd.extend(["-o", str(licenses), "about.hbs"])
        res = subprocess.run(cmd, cwd=editor_dir, check=False)
        if res.returncode == 0 and licenses.is_file():
            return
    licenses.write_text(
        "<!doctype html><meta charset=utf-8><title>Third-Party Licenses</title>"
        "<p>Local package smoke placeholder; releases use cargo about generate --locked.</p>\n",
        encoding="utf-8",
    )


def run_macos_smoke(root: Path, cfg: SmokeConfig) -> int:
    """Build macOS .app + .dmg, verify codesign, and run live_contract.test.mjs from the mounted DMG."""
    if sys.platform != "darwin" and not cfg.dry_run:
        print("[FAIL] --macos smoke check requires macOS (darwin).", file=sys.stderr)
        return 2
    editor_dir = root / "editor"
    if not cfg.dry_run:
        for rel in ("target/dist", "target/dmg", "target/AppIcon.iconset"):
            shutil.rmtree(editor_dir / rel, ignore_errors=True)
    _ensure_licenses_placeholder(editor_dir, cfg.dry_run)

    for cmd in (
        ["cargo", "build", "--release", "--locked"],
        ["sh", "packaging/build_macos_app.sh"],
    ):
        rc = _run_cmd(cmd, cwd=editor_dir, dry_run=cfg.dry_run)
        if rc != 0:
            return rc

    if cfg.dry_run:
        print("    # hdiutil attach -nobrowse -readonly <dmg> -> codesign --verify --deep --strict -> "
              "ditto Camset Editor.app -> CAMSET_EDITOR_BIN=... node --test editor/web/tests/live_contract.test.mjs")
        return 0

    dmgs = sorted((editor_dir / "target" / "dist").glob("*.dmg"))
    if not dmgs:
        print("[FAIL] packaging/build_macos_app.sh produced no .dmg in editor/target/dist/", file=sys.stderr)
        return 1
    dmg = dmgs[0]
    mounted = False
    tmp_dir = Path(tempfile.mkdtemp(prefix="camset-macos-smoke-"))
    mnt = tmp_dir / "mnt"
    stage = tmp_dir / "stage"
    mnt.mkdir()
    stage.mkdir()
    try:
        rc = _run_cmd(["hdiutil", "attach", "-nobrowse", "-readonly", "-mountpoint", str(mnt), str(dmg)])
        if rc != 0:
            return rc
        mounted = True
        mounted_app = mnt / "Camset Editor.app"
        rc = _run_cmd(["codesign", "--verify", "--deep", "--strict", str(mounted_app)])
        if rc != 0:
            return rc
        staged_app = stage / "Camset Editor.app"
        rc = _run_cmd(["ditto", str(mounted_app), str(staged_app)])
        if rc != 0:
            return rc
        env = {**os.environ, "CAMSET_EDITOR_BIN": str(staged_app / "Contents" / "MacOS" / "camset_editor")}
        return _run_cmd(["node", "--test", "editor/web/tests/live_contract.test.mjs"], cwd=root, env=env)
    finally:
        if mounted:
            subprocess.run(["hdiutil", "detach", str(mnt), "-force"], capture_output=True, check=False)
        shutil.rmtree(tmp_dir, ignore_errors=True)
        for rel in ("target/dist", "target/dmg", "target/AppIcon.iconset"):
            shutil.rmtree(editor_dir / rel, ignore_errors=True)


def linux_container_inner_script(*, with_sdk: bool) -> str:
    """Return the shell script executed inside the Ubuntu 24.04 smoke container."""
    sdk_block = ""
    if with_sdk:
        sdk_block = """
echo "==> Verifying Sony CrSDK zip + camset_probe CMake build"
python3 - <<'PY'
import pathlib, zipfile
sdk = pathlib.Path("/tmp/work/kit/sdk")
sdk.mkdir(parents=True, exist_ok=True)
with zipfile.ZipFile("/tmp/crsdk.zip") as outer:
    names = outer.namelist()
    if "SimpleCli.zip" in names:
        with outer.open("SimpleCli.zip") as src, zipfile.ZipFile(src) as inner:
            inner.extractall(sdk / "SimpleCli")
    else:
        for n in names:
            if n.startswith("SimpleCli/"):
                outer.extract(n, sdk)
PY
cmake -S /tmp/work/kit/probe -B /tmp/probe-build
cmake --build /tmp/probe-build -j"$(nproc)"
ldd_out="$(ldd /tmp/probe-build/camset_probe)"
echo "$ldd_out"
if printf '%s\n' "$ldd_out" | grep -q "not found"; then
    echo "ERROR: missing shared library dependencies for camset_probe" >&2
    exit 1
fi
set +e
probe_out="$(/tmp/probe-build/camset_probe press C4 2>&1)"
probe_rc=$?
set -e
printf '%s\n' "$probe_out"
if [ "$probe_rc" -ne 2 ] || ! printf '%s\n' "$probe_out" | grep -q "C4 REFUSED:"; then
    echo "ERROR: unexpected camset_probe safety refusal output (rc=$probe_rc)" >&2
    exit 1
fi
"""
    return f"""set -eu
mkdir -p /cache/cargo/registry /cache/cargo/git /cache/target /tmp/work
tar -xzf /tmp/src.tar.gz -C /tmp/work
rm -rf /tmp/work/editor/target
ln -s /cache/target /tmp/work/editor/target
rm -rf /tmp/work/editor/target/dist
mkdir -p /tmp/work/editor/target/dist
cd /tmp/work
export CARGO_HOME=/cache/cargo
export RUSTUP_HOME=/opt/rust/rustup
export HOME=/tmp/builder-home
mkdir -p "$HOME"
cat >/tmp/work/editor/target/dist/THIRD_PARTY_LICENSES.html <<'HTML'
<!doctype html><meta charset=utf-8><title>Third-Party Licenses</title><p>Linux Docker smoke placeholder.</p>
HTML
cd /tmp/work/editor
cargo build --release --locked
sh packaging/build_linux.sh
tarball=$(ls target/dist/*.tar.gz | head -n 1)
test -n "$tarball"
rm -rf /tmp/pkg-stage "/tmp/camset home"
mkdir -p /tmp/pkg-stage "/tmp/camset home"
tar -xzf "$tarball" -C /tmp/pkg-stage
pkg=$(find /tmp/pkg-stage -mindepth 1 -maxdepth 1 -type d | head -n 1)
HOME="/tmp/camset home" sh "$pkg/install.sh"
grep -F 'Exec="/tmp/camset home/.local/bin/camset_editor"' "/tmp/camset home/.local/share/applications"/*.desktop
ls "/tmp/camset home/.local/share/camset-editor/definitions"/*.json >/dev/null
node --version
CAMSET_EDITOR_BIN="/tmp/camset home/.local/bin/camset_editor" node --test web/tests/live_contract.test.mjs
rm -rf /tmp/work/editor/target/dist
{sdk_block}
echo "Linux Docker smoke checks passed."
"""


def build_linux_docker_plan(cfg: SmokeConfig) -> list[list[str]]:
    """Return representative commands for --list/--dry-run output."""
    prefix = ["ssh", cfg.remote] if cfg.remote else []
    base = cfg.remote_dir.rstrip("/")
    sdk_flag = f" -v {shlex.quote(cfg.sdk_zip)}:/tmp/crsdk.zip:ro" if cfg.sdk_zip else ""
    cmds = [
        ["git", "archive", "--format=tar.gz", "HEAD"],
        [*prefix, "mkdir", "-p", f"{base}/docker", f"{base}/cache/cargo", f"{base}/cache/target", f"{base}/work"],
        [*prefix, "docker", "build", "-t", DOCKER_IMAGE, f"{base}/docker"],
        [*prefix, f"docker run --rm ...{sdk_flag} {DOCKER_IMAGE} sh -eu /tmp/smoke.sh"],
        [*prefix, "rm", "-rf", f"{base}/work-*"],
    ]
    return cmds


def _exec_linux_docker_host(host_script: str, archive_bytes: bytes, *, remote: str | None) -> int:
    """Execute the host-side Docker driver script locally or over SSH with archive_bytes on stdin."""
    if remote:
        import base64
        encoded = base64.b64encode(host_script.encode("utf-8")).decode("ascii")
        wrapper = (
            f"python3 -c \"import base64,subprocess,sys; "
            f"rc=subprocess.run(['sh','-c',base64.b64decode({encoded!r}).decode()],stdin=sys.stdin).returncode; "
            f"sys.exit(rc)\""
        )
        res = subprocess.run(["ssh", "-o", "BatchMode=yes", remote, wrapper], input=archive_bytes, check=False)
        return res.returncode

    res = subprocess.run(["sh", "-c", host_script], input=archive_bytes, check=False)
    return res.returncode


def run_linux_docker_smoke(root: Path, cfg: SmokeConfig) -> int:
    """Build and test the Linux tarball (and optional CrSDK camset_probe) inside Ubuntu 24.04 Docker."""
    if cfg.dry_run:
        for cmd in build_linux_docker_plan(cfg):
            print(f"    $ {shlex.join(cmd)}")
        return 0

    archive = subprocess.run(
        ["git", "archive", "--format=tar.gz", "HEAD"],
        cwd=root,
        capture_output=True,
        check=True,
    ).stdout

    import base64
    base_dir = shlex.quote(cfg.remote_dir.rstrip("/"))
    dockerfile_b64 = base64.b64encode(LINUX_DOCKERFILE.encode("utf-8")).decode("ascii")
    inner_b64 = base64.b64encode(linux_container_inner_script(with_sdk=bool(cfg.sdk_zip)).encode("utf-8")).decode("ascii")
    sdk_mount = f"-v {shlex.quote(cfg.sdk_zip)}:/tmp/crsdk.zip:ro " if cfg.sdk_zip else ""

    host_script = f"""set -eu
BASE={base_dir}
mkdir -p "$BASE/docker" "$BASE/cache/cargo" "$BASE/cache/target"
WORK=$(mktemp -d "$BASE/work-XXXXXX")
cleanup() {{ rm -rf "$WORK"; }}
trap cleanup EXIT
cat >"$WORK/src.tar.gz"
python3 - <<'PY' "$WORK/smoke.sh" "$BASE/docker/Dockerfile" {inner_b64!r} {dockerfile_b64!r}
import base64, pathlib, sys
pathlib.Path(sys.argv[1]).write_bytes(base64.b64decode(sys.argv[3]))
df = pathlib.Path(sys.argv[2])
want = base64.b64decode(sys.argv[4])
if not df.exists() or df.read_bytes() != want:
    df.write_bytes(want)
PY
docker build -t {shlex.quote(DOCKER_IMAGE)} "$BASE/docker"
docker run --rm --user "$(id -u):$(id -g)" \\
  -v "$BASE/cache/cargo:/cache/cargo" \\
  -v "$BASE/cache/target:/cache/target" \\
  -v "$WORK/src.tar.gz:/tmp/src.tar.gz:ro" \\
  -v "$WORK/smoke.sh:/tmp/smoke.sh:ro" \\
  {sdk_mount}{shlex.quote(DOCKER_IMAGE)} sh -eu /tmp/smoke.sh
"""
    return _exec_linux_docker_host(host_script, archive, remote=cfg.remote)


def build_windows_kvm_plan(cfg: SmokeConfig) -> list[list[str]]:
    """Return planned commands for Windows KVM SSH smoke testing."""
    target = f"{cfg.win_user}@{cfg.win_host}"
    key_args = ["-i", cfg.win_ssh_key] if cfg.win_ssh_key else []
    ssh_base = ["ssh", "-o", "BatchMode=yes", *key_args, "-p", str(cfg.win_ssh_port), target]
    ssh_cmd = ["ssh", "-o", "BatchMode=yes", cfg.remote, shlex.join(ssh_base)] if cfg.remote else ssh_base
    cmds = [
        [*ssh_cmd, "powershell -NoProfile -Command 'node --version; cargo --version; & \"C:\\Program Files (x86)\\Inno Setup 6\\ISCC.exe\" /? | Out-Null'"],
        [*ssh_cmd, "powershell -NoProfile -Command 'cargo build --release --locked; compile installer.iss; silent install -> live_contract.test.mjs -> silent uninstall'"],
    ]
    return cmds


def run_windows_kvm_smoke(root: Path, cfg: SmokeConfig) -> int:
    """Run full build, Inno Setup installer, live headless contract, and uninstall smoke on Windows KVM."""
    if cfg.dry_run:
        for cmd in build_windows_kvm_plan(cfg):
            print(f"    $ {shlex.join(cmd)}")
        return 0

    archive = subprocess.run(
        ["git", "archive", "--format=tar.gz", "HEAD"],
        cwd=root,
        capture_output=True,
        check=True,
    ).stdout

    import base64
    src_name = "camset-win-src.tar.gz"
    if cfg.win_installer:
        inst_escaped = cfg.win_installer.replace("'", "''")
        win_ps = f"""
$ErrorActionPreference = 'Stop'
$work = Join-Path $env:TEMP ("camset-win-smoke-" + [guid]::NewGuid().ToString("N"))
$instDir = Join-Path $env:LOCALAPPDATA "CamsetSmokeTest"
if (Test-Path $instDir) {{ Remove-Item -Recurse -Force $instDir }}
New-Item -ItemType Directory -Force -Path $work | Out-Null
try {{
    tar -xzf "C:\\Windows\\Temp\\{src_name}" -C $work
    Push-Location (Join-Path $work "editor")
    $p = Start-Process -FilePath '{inst_escaped}' -ArgumentList '/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/CURRENTUSER',"/DIR=$instDir" -Wait -PassThru
    if ($p.ExitCode -ne 0) {{ throw "Installer exited $($p.ExitCode)" }}
    $exe = Join-Path $instDir "camset_editor.exe"
    if (-not (Test-Path $exe)) {{ throw "Missing installed $exe" }}
    $env:CAMSET_EDITOR_BIN = $exe
    node --test web/tests/live_contract.test.mjs
}} finally {{
    Pop-Location -ErrorAction SilentlyContinue
    Remove-Item -Force "C:\\Windows\\Temp\\{src_name}" -ErrorAction SilentlyContinue
    $uninst = Join-Path $instDir "unins000.exe"
    if (Test-Path $uninst) {{
        Start-Process -FilePath $uninst -ArgumentList '/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART' -Wait | Out-Null
        for ($i = 0; $i -lt 30; $i++) {{
            if (-not (Test-Path (Join-Path $instDir "camset_editor.exe"))) {{ break }}
            Start-Sleep -Milliseconds 500
        }}
    }}
    if (Test-Path $instDir) {{ Remove-Item -Recurse -Force $instDir -ErrorAction SilentlyContinue }}
    if (Test-Path $work) {{ Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue }}
}}
"""
    else:
        win_ps = f"""
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$extraPaths = @(
    "$env:USERPROFILE\\.cargo\\bin",
    "$env:ProgramFiles\\Git\\cmd",
    "$env:ProgramFiles\\nodejs",
    "$env:ProgramFiles\\Python312",
    "$env:ProgramFiles\\Python312\\Scripts"
)
$curPaths = @(
    [Environment]::GetEnvironmentVariable('Path', 'Machine'),
    [Environment]::GetEnvironmentVariable('Path', 'User')
) + $extraPaths
$env:Path = ($curPaths -join ';')
$env:CARGO_HOME = 'C:\\camset-cache\\cargo'
$env:CARGO_TARGET_DIR = 'C:\\camset-cache\\target'
New-Item -ItemType Directory -Force -Path $env:CARGO_HOME, $env:CARGO_TARGET_DIR | Out-Null

$work = Join-Path $env:TEMP ("camset-win-smoke-" + [guid]::NewGuid().ToString("N"))
$instDir = Join-Path $env:LOCALAPPDATA "CamsetSmokeTest"
if (Test-Path $instDir) {{ Remove-Item -Recurse -Force $instDir }}
New-Item -ItemType Directory -Force -Path $work | Out-Null
try {{
    tar -xzf "C:\\Windows\\Temp\\{src_name}" -C $work
    $edDir = Join-Path $work "editor"
    Push-Location $edDir
    cargo build --release --locked
    if ($LASTEXITCODE) {{ throw "cargo build exited $LASTEXITCODE" }}

    $v = (Select-String -Path Cargo.toml -Pattern '^version = "(.*)"').Matches[0].Groups[1].Value
    $builtExe = Join-Path $env:CARGO_TARGET_DIR "release\\camset_editor.exe"
    $info = (Get-Item $builtExe).VersionInfo
    if ($info.ProductName -cne 'Camset Editor' -or $info.FileDescription -cne 'Camset Editor' -or $info.ProductVersion -cne $v) {{
        throw "camset_editor.exe lacks expected VersionInfo (got $($info.ProductName) / $($info.FileDescription) / $($info.ProductVersion))"
    }}

    if (Test-Path "target\\dist") {{ Remove-Item -Recurse -Force "target\\dist" }}
    $stage = "target\\dist\\camset-editor-$v-windows-x64"
    New-Item -ItemType Directory -Force -Path $stage | Out-Null
    Copy-Item $builtExe $stage
    Copy-Item -Recurse definitions "$stage\\definitions"
    Copy-Item ..\\LICENSE "$stage\\LICENSE.txt"
    Set-Content -Path "$stage\\THIRD_PARTY_LICENSES.html" -Value "<!doctype html><meta charset=utf-8><title>Third-Party Licenses</title><p>Windows KVM smoke placeholder.</p>" -Encoding UTF8

    $stagedExe = Get-Item "$stage\\camset_editor.exe"
    $copyright = ($stagedExe.VersionInfo.LegalCopyright -split '(?<=\\.) ', 2)[0]
    $iscc = @("${{env:ProgramFiles(x86)}}\\Inno Setup 6\\ISCC.exe", (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source) | Where-Object {{ $_ -and (Test-Path $_) }} | Select-Object -First 1
    if (-not $iscc) {{ throw "Inno Setup (ISCC.exe) not found on Windows guest" }}
    & $iscc "/DAppVersion=$v" "/DAppCopyright=$copyright" packaging\\windows\\installer.iss
    if ($LASTEXITCODE) {{ throw "ISCC.exe exited $LASTEXITCODE" }}

    $setup = Get-Item "target\\dist\\camset-editor-$v-windows-x64-setup.exe" -ErrorAction SilentlyContinue
    if (-not $setup -or $setup.Length -lt 1MB) {{ throw "Installer missing or too small" }}
    $sinfo = [ordered]@{{}}
    foreach ($k in 'ProductName', 'ProductVersion', 'FileVersion', 'FileDescription', 'CompanyName', 'LegalCopyright') {{
        $sinfo[$k] = "$($setup.VersionInfo.$k)".TrimEnd()
    }}
    if ($sinfo.ProductName -cne 'Camset Editor' -or $sinfo.ProductVersion -cne $v -or $sinfo.FileVersion -cne $v -or $sinfo.FileDescription -cne 'Camset Editor Setup' -or $sinfo.CompanyName -cne 'Camset contributors' -or $sinfo.LegalCopyright -cne $copyright) {{
        throw "Installer VersionInfo mismatch: $($sinfo | ConvertTo-Json -Compress)"
    }}

    $p = Start-Process -FilePath $setup.FullName -ArgumentList '/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/CURRENTUSER',"/DIR=$instDir" -Wait -PassThru
    if ($p.ExitCode -ne 0) {{ throw "Installer exited $($p.ExitCode)" }}
    $installedExe = Join-Path $instDir "camset_editor.exe"
    if (-not (Test-Path $installedExe)) {{ throw "Installed $installedExe not found" }}
    if (-not (Get-ChildItem (Join-Path $instDir "definitions") -Filter "*.json")) {{
        throw "Bundled definitions missing under $instDir\\definitions"
    }}
    $env:CAMSET_EDITOR_BIN = $installedExe
    node --version
    node --test web/tests/live_contract.test.mjs
    if ($LASTEXITCODE) {{ throw "live_contract.test.mjs exited $LASTEXITCODE" }}
}} finally {{
    Pop-Location -ErrorAction SilentlyContinue
    Remove-Item -Force "C:\\Windows\\Temp\\{src_name}" -ErrorAction SilentlyContinue
    $uninst = Join-Path $instDir "unins000.exe"
    if (Test-Path $uninst) {{
        Start-Process -FilePath $uninst -ArgumentList '/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART' -Wait | Out-Null
        for ($i = 0; $i -lt 30; $i++) {{
            if (-not (Test-Path (Join-Path $instDir "camset_editor.exe"))) {{ break }}
            Start-Sleep -Milliseconds 500
        }}
        if (Test-Path (Join-Path $instDir "camset_editor.exe")) {{
            throw "Uninstaller left camset_editor.exe behind in $instDir"
        }}
    }}
    if (Test-Path $instDir) {{ Remove-Item -Recurse -Force $instDir -ErrorAction SilentlyContinue }}
    if (Test-Path $work) {{ Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue }}
}}
"""
    ps_name = "camset-win-smoke.ps1"
    ps_b64 = base64.b64encode(win_ps.encode("utf-8")).decode("ascii")
    base_dir = shlex.quote(cfg.remote_dir.rstrip("/"))
    explicit_key = shlex.quote(cfg.win_ssh_key) if cfg.win_ssh_key else '""'
    keep_running = "1" if cfg.keep_win_running else "0"
    host_script = f"""set -eu
BASE={base_dir}
COMPOSE="$BASE/windows-kvm/docker-compose.yml"
EXPLICIT_KEY={explicit_key}
KNOWN="$BASE/keys/known_hosts"
STARTED_VM=0
WORK=$(mktemp -d "${{TMPDIR:-/tmp}}/camset-win-host-XXXXXX")

cleanup() {{
  rm -rf "$WORK"
  if [ "$STARTED_VM" -eq 1 ] && [ "{keep_running}" != "1" ] && [ -f "$COMPOSE" ]; then
    echo "==> Stopping on-demand Windows KVM guest"
    docker compose -f "$COMPOSE" stop >/dev/null
  fi
}}
trap cleanup EXIT

cat >"$WORK/{src_name}"
python3 -c "import base64,pathlib,sys; pathlib.Path(sys.argv[1]).write_bytes(base64.b64decode(sys.argv[2]))" "$WORK/{ps_name}" {ps_b64!r}

KEY="$EXPLICIT_KEY"
if [ -z "$KEY" ] && [ -f "$BASE/keys/win_kvm_ed25519" ]; then
  KEY="$BASE/keys/win_kvm_ed25519"
fi

SSH_OPTS="-o BatchMode=yes -o ConnectTimeout=5 -o StrictHostKeyChecking=accept-new"
if [ -n "$KEY" ]; then
  mkdir -p "$(dirname "$KNOWN")"
  SSH_OPTS="$SSH_OPTS -i $KEY -o UserKnownHostsFile=$KNOWN"
fi

if [ -f "$COMPOSE" ]; then
  running=$(docker inspect -f '{{{{.State.Running}}}}' camset-windows-kvm 2>/dev/null || echo "false")
  if [ "$running" != "true" ]; then
    echo "==> Starting on-demand Windows KVM guest"
    docker compose -f "$COMPOSE" up -d
    STARTED_VM=1
  fi
fi

ready=0
for i in $(seq 1 36); do
  if ssh $SSH_OPTS -p {cfg.win_ssh_port} {shlex.quote(f"{cfg.win_user}@{cfg.win_host}")} ver >/dev/null 2>&1; then
    ready=1
    break
  fi
  sleep 5
done
[ "$ready" -eq 1 ] || {{ echo "ERROR: Windows KVM SSH not reachable on {cfg.win_host}:{cfg.win_ssh_port}" >&2; exit 1; }}

scp -q $SSH_OPTS -P {cfg.win_ssh_port} "$WORK/{src_name}" "$WORK/{ps_name}" {shlex.quote(f"{cfg.win_user}@{cfg.win_host}:C:/Windows/Temp/")}
ssh $SSH_OPTS -p {cfg.win_ssh_port} {shlex.quote(f"{cfg.win_user}@{cfg.win_host}")} 'powershell -NoProfile -ExecutionPolicy Bypass -File C:\\Windows\\Temp\\{ps_name}'
ssh $SSH_OPTS -p {cfg.win_ssh_port} {shlex.quote(f"{cfg.win_user}@{cfg.win_host}")} 'del /f /q C:\\Windows\\Temp\\{ps_name}' >/dev/null 2>&1 || true
"""
    return _exec_linux_docker_host(host_script, archive, remote=cfg.remote)


def print_plan(cfg: SmokeConfig) -> None:
    """Print the resolved execution plan without running external tools."""
    print(f"Targets: {', '.join(cfg.targets)}")
    if "macos" in cfg.targets:
        print("macos:")
        print("  stage editor/target/dist/THIRD_PARTY_LICENSES.html")
        print("  (cd editor && cargo build --release --locked && sh packaging/build_macos_app.sh)")
        print("  hdiutil attach -> codesign --verify --deep --strict -> node --test editor/web/tests/live_contract.test.mjs")
    if "linux-docker" in cfg.targets:
        print("linux-docker:")
        for cmd in build_linux_docker_plan(cfg):
            print(f"  {shlex.join(cmd)}")
    if "windows-kvm" in cfg.targets:
        print("windows-kvm:")
        for cmd in build_windows_kvm_plan(cfg):
            print(f"  {shlex.join(cmd)}")


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    ap = argparse.ArgumentParser(
        description="Build and smoke-test Camset release packages cleanly across macOS, Ubuntu Docker, and Windows KVM.",
        epilog=f"Example: python3 kit/tools/smoke_packages.py --linux-docker --remote {REMOTE_HOST_RE_SAFE_EXAMPLE} --remote-dir {DEFAULT_REMOTE_DIR}",
    )
    ap.add_argument("--macos", action="store_true", help="Smoke-test macOS .app + .dmg bundle")
    ap.add_argument("--linux-docker", action="store_true", help="Smoke-test Linux tarball (and optional --sdk-zip) in Ubuntu 24.04 Docker")
    ap.add_argument("--windows-kvm", action="store_true", help="Smoke-test Windows binary / installer over SSH to Windows KVM")
    ap.add_argument("--all", action="store_true", help="Run all three targets (macos, linux-docker, windows-kvm)")
    ap.add_argument("--remote", default=os.environ.get("CAMSET_SMOKE_REMOTE"), help=f"Optional SSH host (e.g. {REMOTE_HOST_RE_SAFE_EXAMPLE}) for Linux Docker / Windows KVM")
    ap.add_argument("--remote-dir", default=os.environ.get("CAMSET_SMOKE_REMOTE_DIR", DEFAULT_REMOTE_DIR), help=f"Self-contained directory on remote host (default: {DEFAULT_REMOTE_DIR})")
    ap.add_argument("--sdk-zip", default=os.environ.get("CAMSET_SMOKE_SDK_ZIP"), help="Optional Sony Linux CrSDK zip path on Docker host to mount read-only and verify camset_probe build")
    ap.add_argument("--win-host", default="127.0.0.1", help="Windows KVM SSH host (default: 127.0.0.1)")
    ap.add_argument("--win-ssh-port", type=int, default=2222, help="Windows KVM SSH port (default: 2222)")
    ap.add_argument("--win-user", default="Docker", help="Windows KVM SSH user (default: Docker)")
    ap.add_argument("--win-ssh-key", default=os.environ.get("CAMSET_SMOKE_WIN_SSH_KEY"), help="Optional SSH private key path for Windows KVM")
    ap.add_argument("--win-installer", default=None, help="Optional installer exe path on Windows guest to test silent install/uninstall")
    ap.add_argument("--keep-win-running", action="store_true", help="Do not stop an on-demand started Windows KVM guest on exit")
    ap.add_argument("--list", action="store_true", help="Print resolved targets and planned commands without running")
    ap.add_argument("--dry-run", action="store_true", help="Print commands without executing builds or SSH calls")
    return ap.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    cfg = SmokeConfig(
        targets=resolve_targets(args),
        remote=args.remote,
        remote_dir=args.remote_dir,
        sdk_zip=args.sdk_zip,
        win_host=args.win_host,
        win_ssh_port=args.win_ssh_port,
        win_user=args.win_user,
        win_ssh_key=args.win_ssh_key,
        win_installer=args.win_installer,
        keep_win_running=args.keep_win_running,
        dry_run=args.dry_run,
    )
    if args.list:
        print_plan(cfg)
        return 0

    runners = {
        "macos": run_macos_smoke,
        "linux-docker": run_linux_docker_smoke,
        "windows-kvm": run_windows_kvm_smoke,
    }
    for target in cfg.targets:
        print(f"==> smoke_packages: {target}", flush=True)
        rc = runners[target](ROOT, cfg)
        if rc != 0:
            print(f"[FAIL] smoke_packages target {target} exited {rc}", file=sys.stderr)
            return rc
        print(f"[PASS] smoke_packages: {target}", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

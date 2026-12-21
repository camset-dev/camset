#!/usr/bin/env python3
"""End-to-end installer and first-run package smoke tests for Camset.

Exercises real packaged outputs (not just raw cargo targets):
  - --macos: builds Camset Editor.app + .dmg, mounts read-only, runs codesign --verify,
    validates Info.plist, minos 11.0, layout, live_contract.test.mjs, and (with --sdk-zip)
    verifies --setup-sdk + camset_probe + camlink against Sony's Mac CrSDK zip.
  - --linux-docker: builds the Linux release tarball in a cached Ubuntu 24.04 container
    (locally or over --remote SSH), verifies portable run + install.sh + desktop-file-validate +
    live_contract.test.mjs, and (with --sdk-zip) verifies --setup-sdk + camset_probe + camlink
    against a read-only mounted Sony Linux CrSDK zip.
  - --windows-kvm: connects over SSH to a Windows guest, verifies portable zip + Inno Setup
    silent install / in-place upgrade / live_contract.test.mjs / uninstall, and (with --sdk-zip)
    verifies --setup-sdk + camset_probe + camlink against Sony's Win64 CrSDK zip.
"""
from __future__ import annotations

import argparse
import base64
from dataclasses import dataclass
import os
from pathlib import Path
import plistlib
import re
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
    desktop-file-utils libxkbcommon-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \\
    libwayland-dev libudev-dev libxml2 libxml2-dev \\
    fontconfig fonts-ubuntu fonts-dejavu-core fonts-noto-core fonts-noto-color-emoji fonts-symbola \\
    && fc-cache -f \\
    && rm -rf /var/lib/apt/lists/*
ENV RUSTUP_HOME=/opt/rust/rustup CARGO_HOME=/opt/rust/cargo PATH=/opt/rust/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
RUN mkdir -p /opt/rust/rustup /opt/rust/cargo \\
    && curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable --profile minimal --component clippy \\
    && rustup toolchain install 1.88 --profile minimal --no-self-update \\
    && cargo install --locked --version 0.9.3 --features cli --root /usr/local cargo-about \\
    && chmod -R a+rwX /opt/rust
RUN apt-get update && apt-get install -y --no-install-recommends gnupg default-jre-headless \\
    && if [ "$(dpkg --print-architecture)" = "amd64" ]; then \\
         install -d -m 0755 /usr/share/keyrings /etc/apt/sources.list.d && \\
         curl -fsSL https://dl.google.com/linux/linux_signing_key.pub | gpg --dearmor -o /usr/share/keyrings/google-chrome.gpg && \\
         echo "deb [arch=amd64 signed-by=/usr/share/keyrings/google-chrome.gpg] https://dl.google.com/linux/chrome/deb/ stable main" > /etc/apt/sources.list.d/google-chrome.list && \\
         apt-get update && \\
         apt-get install -y --no-install-recommends google-chrome-stable; \\
       fi \\
    && curl -fsSL -o /tmp/ksc.zip https://github.com/kaitai-io/kaitai_struct_compiler/releases/download/0.11/kaitai-struct-compiler-0.11.zip \\
    && echo "ff89389d9dc9e770d78a24af328763cb1f8e7b31ce7766c9edf10669a060f2a2  /tmp/ksc.zip" | sha256sum -c - \\
    && unzip -q /tmp/ksc.zip -d /opt && rm -f /tmp/ksc.zip \\
    && chmod -R a+rX /opt/kaitai-struct-compiler-0.11 \\
    && chmod a+rx /opt/kaitai-struct-compiler-0.11/bin/kaitai-struct-compiler \\
    && ln -sf /opt/kaitai-struct-compiler-0.11/bin/kaitai-struct-compiler /usr/local/bin/kaitai-struct-compiler \\
    && rm -rf /var/lib/apt/lists/*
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


def _ensure_licenses_placeholder(editor_dir: Path, dry_run: bool) -> bool:
    """Populate editor/target/dist/THIRD_PARTY_LICENSES.html via cargo-about (required in CI) or local HTML fallback.

    Returns True when generated by cargo-about cleanly.
    """
    dist_dir = editor_dir / "target" / "dist"
    licenses = dist_dir / "THIRD_PARTY_LICENSES.html"
    if dry_run:
        print(f"    # stage {licenses} (via cargo about generate --locked or minimal HTML fallback)")
        return bool(shutil.which("cargo-about"))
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
        if res.returncode != 0 or not licenses.is_file():
            raise RuntimeError(f"cargo about generate --locked failed (exit {res.returncode})")
        return True
    if os.environ.get("CI"):
        raise RuntimeError("cargo-about is required in CI to generate THIRD_PARTY_LICENSES.html")
    licenses.write_text(
        "<!doctype html><meta charset=utf-8><title>Third-Party Licenses</title>"
        "<p>Local package smoke placeholder; releases use cargo about generate --locked.</p>\n",
        encoding="utf-8",
    )
    return False


def _cargo_toml_version(editor_dir: Path) -> str:
    m = re.search(r'^version = "([^"]+)"', (editor_dir / "Cargo.toml").read_text(encoding="utf-8"), re.M)
    if not m:
        raise RuntimeError("Could not parse package version from editor/Cargo.toml")
    return m.group(1)


def run_macos_smoke(root: Path, cfg: SmokeConfig) -> int:
    """Build macOS .app + .dmg, verify layout/signing/minos/live_contract, and optionally test --setup-sdk + camlink."""
    if sys.platform != "darwin" and not cfg.dry_run:
        print("[FAIL] --macos smoke check requires macOS (darwin).", file=sys.stderr)
        return 2
    editor_dir = root / "editor"
    if not cfg.dry_run:
        for rel in ("target/dist", "target/dmg", "target/AppIcon.iconset"):
            shutil.rmtree(editor_dir / rel, ignore_errors=True)
    real_licenses = _ensure_licenses_placeholder(editor_dir, cfg.dry_run)

    for cmd in (
        ["cargo", "build", "--release", "--locked"],
        ["sh", "packaging/build_macos_app.sh"],
    ):
        rc = _run_cmd(cmd, cwd=editor_dir, dry_run=cfg.dry_run)
        if rc != 0:
            return rc

    if cfg.dry_run:
        print("    # hdiutil attach -nobrowse -readonly <dmg> -> codesign --verify --deep --strict -> "
              "plutil -lint Info.plist + otool minos -> ditto Camset Editor.app -> live_contract.test.mjs")
        if cfg.sdk_zip:
            print(f"    # camset_editor --setup-sdk {cfg.sdk_zip} -> camset_probe press C4 -> camlink --ip 999.1.1.1")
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

        apps_link = mnt / "Applications"
        if not apps_link.is_symlink() or os.readlink(apps_link) != "/Applications":
            raise RuntimeError(f"Expected Applications -> /Applications symlink in DMG, got {apps_link}")
        if not (mnt / "LICENSE.txt").is_file() or not (mnt / "THIRD_PARTY_LICENSES.html").is_file():
            raise RuntimeError("Missing LICENSE.txt or THIRD_PARTY_LICENSES.html in DMG root")

        staged_app = stage / "Camset Editor.app"
        rc = _run_cmd(["ditto", str(mounted_app), str(staged_app)])
        if rc != 0:
            return rc

        plist_path = staged_app / "Contents" / "Info.plist"
        rc = _run_cmd(["plutil", "-lint", "-s", str(plist_path)])
        if rc != 0:
            return rc
        plist = plistlib.loads(plist_path.read_bytes())
        expected_ver = _cargo_toml_version(editor_dir)
        assert plist.get("CFBundleIdentifier") == "app.camset.editor", plist
        assert plist.get("CFBundleShortVersionString") == expected_ver, plist
        assert not any(
            isinstance(v, str) and any(tok in v for tok in ("@VERSION@", "@IDENTIFIER@", "@COPYRIGHT@"))
            for v in plist.values()
        ), f"Unsubstituted Info.plist placeholder: {plist}"

        res_dir = staged_app / "Contents" / "Resources"
        mac_dir = staged_app / "Contents" / "MacOS"
        assert (res_dir / "AppIcon.icns").is_file() and (res_dir / "AppIcon.icns").stat().st_size > 1000
        assert (res_dir / "LICENSE.txt").is_file()
        lic_html = res_dir / "THIRD_PARTY_LICENSES.html"
        assert lic_html.is_file()
        if real_licenses:
            assert "smoke placeholder" not in lic_html.read_text(encoding="utf-8", errors="replace").lower()

        want_json = sorted(p.name for p in (editor_dir / "definitions").glob("*.json"))
        want_dat = sorted(p.name for p in (editor_dir / "definitions").glob("*.DAT"))
        got_json = sorted(p.name for p in (res_dir / "definitions").glob("*.json"))
        got_dat = sorted(p.name for p in (res_dir / "definitions").glob("*.DAT"))
        assert got_json == want_json and got_dat == want_dat, (len(got_json), len(want_json), len(got_dat), len(want_dat))
        assert not (res_dir / "help").exists(), "Public DMG must not ship internal help directory"
        assert not (mac_dir / "camset_probe").exists(), "Public DMG must not ship camset_probe"
        assert not list(mac_dir.glob("*.dylib")), "Public DMG must not ship Sony SDK dylibs"

        exe = mac_dir / "camset_editor"
        otool_out = subprocess.run(["otool", "-l", str(exe)], capture_output=True, text=True, check=True).stdout
        if not re.search(r"minos\s+11\.0\b|version\s+11\.0\b", otool_out):
            raise RuntimeError(f"Expected macOS minos 11.0 in otool -l output:\n{otool_out[:1200]}")

        env = {**os.environ, "CAMSET_EDITOR_BIN": str(exe)}
        rc = _run_cmd(["node", "--test", "editor/web/tests/live_contract.test.mjs"], cwd=root, env=env)
        if rc != 0:
            return rc

        if cfg.sdk_zip:
            sdk_zip = Path(cfg.sdk_zip)
            if not sdk_zip.is_file():
                raise RuntimeError(f"Sony SDK archive not found: {sdk_zip}")
            print(f"==> Verifying macOS new-install --setup-sdk & camlink against {sdk_zip.name}", flush=True)
            sdk_home = tmp_dir / "sdk-home"
            sdk_home.mkdir()
            sdk_env = {**os.environ, "HOME": str(sdk_home), "XDG_CONFIG_HOME": str(sdk_home / ".config")}
            rc = _run_cmd([str(exe), "--setup-sdk", str(sdk_zip)], cwd=root, env=sdk_env)
            if rc != 0:
                return rc
            cfg_base = sdk_home / ".config" / "camset_editor"
            link_base = cfg_base / "camera_link"
            probe_exe = link_base / "probe" / "build" / "camset_probe"
            assert probe_exe.is_file(), f"Missing built camset_probe at {probe_exe}"
            assert (probe_exe.parent / "libCr_Core.dylib").is_file()
            assert (probe_exe.parent / "Contents" / "Frameworks" / "CrAdapter").is_dir()
            assert (cfg_base / "prefs.json").is_file()
            assert "probe_path" in (cfg_base / "prefs.json").read_text(encoding="utf-8")

            probe_res = subprocess.run([str(probe_exe), "press", "C4"], capture_output=True, text=True, check=False)
            combined = probe_res.stdout + probe_res.stderr
            if probe_res.returncode != 2 or "C4 REFUSED:" not in combined:
                raise RuntimeError(f"Unexpected macOS camset_probe press C4 result (rc={probe_res.returncode}): {combined}")

            link_ws = tmp_dir / "link_ws"
            shutil.copytree(root / "kit" / "link", link_ws / "kit" / "link")
            shutil.copytree(root / "kit" / "common", link_ws / "kit" / "common")
            os.symlink(link_base / "sdk", link_ws / "kit" / "sdk")
            link_build = tmp_dir / "link_build"
            mac_arch = subprocess.run(["uname", "-m"], capture_output=True, text=True, check=True).stdout.strip()
            rc = _run_cmd(["cmake", "-S", str(link_ws / "kit" / "link"), "-B", str(link_build), f"-DCMAKE_OSX_ARCHITECTURES={mac_arch}"])
            if rc != 0:
                return rc
            rc = _run_cmd(["cmake", "--build", str(link_build), "--parallel"])
            if rc != 0:
                return rc
            camlink = link_build / "camlink"
            cl_res = subprocess.run([str(camlink), "--ip", "999.1.1.1"], capture_output=True, text=True, check=False)
            cl_out = cl_res.stdout + cl_res.stderr
            if cl_res.returncode != 1 or '"bad_address"' not in cl_out:
                raise RuntimeError(f"Unexpected macOS camlink --ip 999.1.1.1 output (rc={cl_res.returncode}): {cl_out}")
        return 0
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
echo "==> Verifying installed camset_editor --setup-sdk (new-install) + camlink against Sony CrSDK zip"
HOME="/tmp/camset home" XDG_CONFIG_HOME="/tmp/camset home/.config" "/tmp/camset home/.local/bin/camset_editor" --setup-sdk /tmp/crsdk.zip
probe_bin="/tmp/camset home/.config/camset_editor/camera_link/probe/build/camset_probe"
test -x "$probe_bin"
test -f "/tmp/camset home/.config/camset_editor/camera_link/probe/build/libCr_Core.so"
ldd_out="$(ldd "$probe_bin")"
echo "$ldd_out"
if printf '%s\\n' "$ldd_out" | grep -q "not found"; then
    echo "ERROR: missing shared library dependencies for camset_probe" >&2
    exit 1
fi
set +e
probe_out="$("$probe_bin" press C4 2>&1)"
probe_rc=$?
set -e
printf '%s\\n' "$probe_out"
if [ "$probe_rc" -ne 2 ] || ! printf '%s\\n' "$probe_out" | grep -q "C4 REFUSED:"; then
    echo "ERROR: unexpected camset_probe safety refusal output (rc=$probe_rc)" >&2
    exit 1
fi
rm -rf /tmp/work/kit/sdk
ln -s "/tmp/camset home/.config/camset_editor/camera_link/sdk" /tmp/work/kit/sdk
cmake -S /tmp/work/kit/link -B /tmp/link-build
cmake --build /tmp/link-build -j"$(nproc)"
ldd_link="$(ldd /tmp/link-build/camlink)"
echo "$ldd_link"
if printf '%s\\n' "$ldd_link" | grep -q "not found"; then
    echo "ERROR: missing shared library dependencies for camlink" >&2
    exit 1
fi
set +e
link_out="$(/tmp/link-build/camlink --ip 999.1.1.1 2>&1)"
link_rc=$?
set -e
printf '%s\\n' "$link_out"
if [ "$link_rc" -ne 1 ] || ! printf '%s\\n' "$link_out" | grep -q '"bad_address"'; then
    echo "ERROR: unexpected camlink --ip refusal output (rc=$link_rc)" >&2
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
cd /tmp/work/editor
export CARGO_HOME=/cache/cargo
export RUSTUP_HOME=/opt/rust/rustup
export HOME=/tmp/builder-home
mkdir -p "$HOME"
if command -v cargo-about >/dev/null 2>&1; then
  host_triple=$(rustc -vV | sed -n 's/^host: //p')
  cargo about generate --locked --target "$host_triple" -o target/dist/THIRD_PARTY_LICENSES.html about.hbs
else
  cat >target/dist/THIRD_PARTY_LICENSES.html <<'HTML'
<!doctype html><meta charset=utf-8><title>Third-Party Licenses</title><p>Linux Docker smoke placeholder.</p>
HTML
fi
cargo build --release --locked
sh packaging/build_linux.sh
tarball=$(ls target/dist/*.tar.gz | head -n 1)
test -n "$tarball"
rm -rf /tmp/pkg-stage "/tmp/camset home"
mkdir -p /tmp/pkg-stage "/tmp/camset home/.local/share/camset-editor/definitions" "/tmp/camset home/.config/camset_editor/definitions"
tar -xzf "$tarball" -C /tmp/pkg-stage
pkg=$(find /tmp/pkg-stage -mindepth 1 -maxdepth 1 -type d | head -n 1)
if ldd "$pkg/camset_editor" | grep -q "not found"; then
  ldd "$pkg/camset_editor" >&2
  echo "ERROR: missing shared library in unpacked portable Linux tarball" >&2
  exit 1
fi
echo "==> Verifying unpacked portable Linux tarball runs before install.sh"
CAMSET_EDITOR_BIN="$pkg/camset_editor" node --test web/tests/live_contract.test.mjs
printf '%s\\n' '{{"stale":true}}' > "/tmp/camset home/.local/share/camset-editor/definitions/OLD_fw1.00.json"
printf '%s\\n' '{{"user":true}}' > "/tmp/camset home/.config/camset_editor/definitions/USER_fw1.00.json"
HOME="/tmp/camset home" sh "$pkg/install.sh"
test ! -e "/tmp/camset home/.local/share/camset-editor/definitions/OLD_fw1.00.json"
test -f "/tmp/camset home/.config/camset_editor/definitions/USER_fw1.00.json"
test -f "/tmp/camset home/.local/share/camset-editor/LICENSE"
test -f "/tmp/camset home/.local/share/camset-editor/THIRD_PARTY_LICENSES.html"
if command -v cargo-about >/dev/null 2>&1 && grep -qi "smoke placeholder" "/tmp/camset home/.local/share/camset-editor/THIRD_PARTY_LICENSES.html"; then
  echo "ERROR: expected real cargo-about licenses page, found placeholder" >&2
  exit 1
fi
test -f "/tmp/camset home/.local/share/icons/hicolor/512x512/apps/camset-editor.png"
desktop-file-validate "/tmp/camset home/.local/share/applications/camset-editor.desktop"
grep -F 'Exec="/tmp/camset home/.local/bin/camset_editor"' "/tmp/camset home/.local/share/applications"/*.desktop
want_defs=$(find definitions -maxdepth 1 -name '*.json' | wc -l)
got_defs=$(find "/tmp/camset home/.local/share/camset-editor/definitions" -maxdepth 1 -name '*.json' | wc -l)
test "$want_defs" -eq "$got_defs"
want_dats=$(find definitions -maxdepth 1 -name '*.DAT' | wc -l)
got_dats=$(find "/tmp/camset home/.local/share/camset-editor/definitions" -maxdepth 1 -name '*.DAT' | wc -l)
test "$want_dats" -eq "$got_dats"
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
    """Build and test the Linux tarball (and optional CrSDK --setup-sdk / camlink) inside Ubuntu 24.04 Docker."""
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

    base_dir = shlex.quote(cfg.remote_dir.rstrip("/"))
    dockerfile_b64 = base64.b64encode(LINUX_DOCKERFILE.encode("utf-8")).decode("ascii")
    inner_b64 = base64.b64encode(linux_container_inner_script(with_sdk=bool(cfg.sdk_zip)).encode("utf-8")).decode("ascii")
    sdk_mount = f"-v {shlex.quote(cfg.sdk_zip)}:/tmp/crsdk.zip:ro " if cfg.sdk_zip else ""
    req_browser = (
        "0" if os.environ.get("CAMSET_ALLOW_NO_BROWSER") == "1"
        else ("1" if (os.environ.get("CAMSET_REQUIRE_BROWSER") == "1" or os.environ.get("CI")) else "0")
    )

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
  -e CAMSET_REQUIRE_BROWSER={shlex.quote(req_browser)} \\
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
        [*ssh_cmd, "powershell -NoProfile -Command 'cargo build --release --locked; portable zip + compile installer.iss; silent install + upgrade + live_contract.test.mjs -> silent uninstall'"],
    ]
    if cfg.sdk_zip:
        cmds.append([*ssh_cmd, "powershell -NoProfile -Command 'camset_editor.exe --setup-sdk -> camset_probe.exe press C4 -> camlink.exe --ip 999.1.1.1'"])
    return cmds


def _windows_sdk_ps_block() -> str:
    return r"""
    if (Test-Path 'C:\Windows\Temp\camset-win-crsdk.zip') {
        "==> Verifying Windows camset_editor.exe --setup-sdk + camlink against Sony CrSDK"
        $sdkAppData = Join-Path $work 'sdk-appdata'
        $sdkLocalAppData = Join-Path $work 'sdk-localappdata'
        New-Item -ItemType Directory -Force -Path $sdkAppData, $sdkLocalAppData | Out-Null
        $oldAppData = $env:APPDATA
        $oldLocalAppData = $env:LOCALAPPDATA
        $env:APPDATA = $sdkAppData
        $env:LOCALAPPDATA = $sdkLocalAppData
        $sdkOut = Join-Path $work 'setup-sdk-stdout.txt'
        $sdkErr = Join-Path $work 'setup-sdk-stderr.txt'
        try {
            $sp = Start-Process -FilePath $installedExe -ArgumentList '--setup-sdk','C:\Windows\Temp\camset-win-crsdk.zip' -Wait -PassThru -NoNewWindow -RedirectStandardOutput $sdkOut -RedirectStandardError $sdkErr
            if (Test-Path $sdkOut) { Get-Content $sdkOut }
            if ($sp.ExitCode -ne 0) {
                if (Test-Path $sdkErr) { Get-Content $sdkErr }
                throw "camset_editor.exe --setup-sdk exited $($sp.ExitCode)"
            }
            $probeExe = Join-Path $sdkAppData 'camset_editor\camera_link\probe\build\Release\camset_probe.exe'
            if (-not (Test-Path $probeExe)) { throw "Built camset_probe.exe missing at $probeExe" }
            if (-not (Test-Path (Join-Path (Split-Path $probeExe) 'Cr_Core.dll'))) { throw "Cr_Core.dll missing beside $probeExe" }
            $prefsJson = Join-Path $sdkAppData 'camset_editor\prefs.json'
            if (-not (Test-Path $prefsJson) -or -not ((Get-Content $prefsJson -Raw) -match 'probe_path')) {
                throw "prefs.json missing probe_path after --setup-sdk"
            }

            $oldEap = $ErrorActionPreference
            $ErrorActionPreference = 'Continue'
            $probeOut = (& $probeExe press C4 2>&1 | Out-String)
            $probeCode = $LASTEXITCODE
            $ErrorActionPreference = $oldEap
            $probeOut
            if ($probeCode -ne 2 -or ($probeOut -notmatch 'C4 REFUSED:')) {
                throw "Unexpected camset_probe press C4 result (rc=$probeCode)"
            }

            $sdkTarget = Join-Path $sdkAppData 'camset_editor\camera_link\sdk'
            $linkSdk = Join-Path $work 'kit\sdk'
            if (Test-Path $linkSdk) { cmd.exe /c "rmdir /s /q `"$linkSdk`"" | Out-Null }
            cmd.exe /c "mklink /J `"$linkSdk`" `"$sdkTarget`"" | Out-Null
            if ($LASTEXITCODE) { throw "mklink /J for kit\sdk failed" }

            $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
            $vsPath = (& $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath | Select-Object -First 1)
            $cmakeExe = @(
                (Get-Command cmake.exe -ErrorAction SilentlyContinue).Source,
                (Join-Path $vsPath 'Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe'),
                "$env:ProgramFiles\CMake\bin\cmake.exe"
            ) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
            if (-not $cmakeExe) { throw "CMake not found for Windows camlink smoke check" }
            & $cmakeExe -S (Join-Path $work 'kit\link') -B (Join-Path $work 'link-build') -A x64
            if ($LASTEXITCODE) { throw "CMake configure for kit\link failed" }
            & $cmakeExe --build (Join-Path $work 'link-build') --config Release
            if ($LASTEXITCODE) { throw "CMake build for kit\link failed" }
            $camlinkExe = Join-Path $work 'link-build\Release\camlink.exe'
            $oldEap = $ErrorActionPreference
            $ErrorActionPreference = 'Continue'
            $linkOut = (& $camlinkExe --ip 999.1.1.1 2>&1 | Out-String)
            $linkCode = $LASTEXITCODE
            $ErrorActionPreference = $oldEap
            $linkOut
            if ($linkCode -ne 1 -or ($linkOut -notmatch '"bad_address"')) {
                throw "Unexpected camlink --ip result (rc=$linkCode)"
            }
        } finally {
            $env:APPDATA = $oldAppData
            $env:LOCALAPPDATA = $oldLocalAppData
        }
    }
"""


def run_windows_kvm_smoke(root: Path, cfg: SmokeConfig) -> int:
    """Run full build, portable zip + Inno Setup installer/upgrade, live contract, uninstall, and optional SDK smoke on Windows KVM."""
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

    src_name = "camset-win-src.tar.gz"
    win_sdk_block = _windows_sdk_ps_block() if cfg.sdk_zip else ""
    req_browser = (
        "0" if os.environ.get("CAMSET_ALLOW_NO_BROWSER") == "1"
        else ("1" if (os.environ.get("CAMSET_REQUIRE_BROWSER") == "1" or os.environ.get("CI")) else "0")
    )
    if cfg.win_installer:
        inst_escaped = cfg.win_installer.replace("'", "''")
        win_ps = f"""
$ErrorActionPreference = 'Stop'
$work = Join-Path $env:TEMP ("camset-win-smoke-" + [guid]::NewGuid().ToString("N"))
$instDir = Join-Path $env:LOCALAPPDATA "Camset Smoke Test"
if (Test-Path $instDir) {{ Remove-Item -Recurse -Force $instDir }}
New-Item -ItemType Directory -Force -Path $work | Out-Null
try {{
    tar -xzf "C:\\Windows\\Temp\\{src_name}" -C $work
    Push-Location (Join-Path $work "editor")
    $instLog = Join-Path $work "inno-install.log"
    $p = Start-Process -FilePath '{inst_escaped}' -ArgumentList ('/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /DIR="' + $instDir + '" /LOG="' + $instLog + '"') -Wait -PassThru
    if ($p.ExitCode -ne 0) {{ throw "Installer exited $($p.ExitCode)" }}
    $installedExe = Join-Path $instDir "camset_editor.exe"
    if (-not (Test-Path $installedExe)) {{
        if (Test-Path $instLog) {{ Get-Content $instLog }}
        throw "Missing installed $installedExe"
    }}
    $env:CAMSET_REQUIRE_BROWSER = '{req_browser}'
    $env:CAMSET_EDITOR_BIN = $installedExe
    node --test web/tests/live_contract.test.mjs
    if ($LASTEXITCODE) {{ throw "live_contract.test.mjs exited $LASTEXITCODE" }}
{win_sdk_block}
}} finally {{
    Pop-Location -ErrorAction SilentlyContinue
    Remove-Item -Force "C:\\Windows\\Temp\\{src_name}" -ErrorAction SilentlyContinue
    Remove-Item -Force "C:\\Windows\\Temp\\camset-win-crsdk.zip" -ErrorAction SilentlyContinue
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
$env:Path = ($curPaths | Where-Object {{ $_ -and ($_ -notmatch 'WindowsApps') }}) -join ';'
$env:CARGO_HOME = 'C:\\camset-cache\\cargo'
$env:CARGO_TARGET_DIR = 'C:\\camset-cache\\target'
New-Item -ItemType Directory -Force -Path $env:CARGO_HOME, $env:CARGO_TARGET_DIR | Out-Null

$work = Join-Path $env:TEMP ("camset-win-smoke-" + [guid]::NewGuid().ToString("N"))
$instDir = Join-Path $env:LOCALAPPDATA "Camset Smoke Test"
$portDir = Join-Path $work "Camset Portable Smoke"
$userDefsDir = Join-Path $env:APPDATA "camset_editor"
$prefsMarker = Join-Path $userDefsDir "prefs.json"
$hadPrefs = Test-Path $prefsMarker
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
    $cargoAbout = Get-Command cargo-about -ErrorAction SilentlyContinue
    if ($cargoAbout) {{
        $hostTriple = ((rustc -vV | Select-String '^host: ').Line -split 'host:\\s*', 2)[1].Trim()
        & cargo about generate --locked --target $hostTriple -o "$stage\\THIRD_PARTY_LICENSES.html" about.hbs
        if ($LASTEXITCODE -or -not (Test-Path "$stage\\THIRD_PARTY_LICENSES.html")) {{
            throw "cargo about generate exited $LASTEXITCODE"
        }}
    }} else {{
        Set-Content -Path "$stage\\THIRD_PARTY_LICENSES.html" -Value "<!doctype html><meta charset=utf-8><title>Third-Party Licenses</title><p>Windows KVM smoke placeholder.</p>" -Encoding UTF8
    }}

    Compress-Archive -LiteralPath $stage -DestinationPath "target\\dist\\camset-editor-$v-windows-x64.zip" -Force
    Expand-Archive -LiteralPath "target\\dist\\camset-editor-$v-windows-x64.zip" -DestinationPath $portDir -Force
    $portRoot = Join-Path $portDir "camset-editor-$v-windows-x64"
    $portExe = Join-Path $portRoot "camset_editor.exe"
    if (-not (Test-Path $portExe) -or -not (Test-Path (Join-Path $portRoot "LICENSE.txt")) -or -not (Test-Path (Join-Path $portRoot "THIRD_PARTY_LICENSES.html"))) {{
        throw "Portable zip extract missing expected root files"
    }}
    $env:CAMSET_REQUIRE_BROWSER = '{req_browser}'
    $env:CAMSET_EDITOR_BIN = $portExe
    node --test web/tests/live_contract.test.mjs
    if ($LASTEXITCODE) {{ throw "portable live_contract.test.mjs exited $LASTEXITCODE" }}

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

    $instLog = Join-Path $work "inno-install.log"
    $p = Start-Process -FilePath $setup.FullName -ArgumentList ('/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /DIR="' + $instDir + '" /LOG="' + $instLog + '"') -Wait -PassThru
    if ($p.ExitCode -ne 0) {{ throw "Installer exited $($p.ExitCode)" }}
    $installedExe = Join-Path $instDir "camset_editor.exe"
    if (-not (Test-Path $installedExe)) {{
        if (Test-Path $instLog) {{ Get-Content $instLog }}
        throw "Installed $installedExe not found"
    }}
    $wantJson = (Get-ChildItem definitions -Filter "*.json").Count
    $wantDat = (Get-ChildItem definitions -Filter "*.DAT").Count
    $gotJson = (Get-ChildItem (Join-Path $instDir "definitions") -Filter "*.json").Count
    $gotDat = (Get-ChildItem (Join-Path $instDir "definitions") -Filter "*.DAT").Count
    if ($gotJson -ne $wantJson -or $gotDat -ne $wantDat) {{
        throw "Bundled definition count mismatch ($gotJson/$wantJson json, $gotDat/$wantDat DAT)"
    }}

    $staleDef = Join-Path $instDir "definitions\\OLD_fw1.00.json"
    $userDummy = Join-Path $instDir "camset_probe_dummy.txt"
    Set-Content -Path $staleDef -Value '{{"stale":true}}' -Encoding UTF8
    Set-Content -Path $userDummy -Value 'keep' -Encoding UTF8
    if (-not $hadPrefs) {{
        New-Item -ItemType Directory -Force -Path $userDefsDir | Out-Null
        Set-Content -Path $prefsMarker -Value '{{}}' -Encoding UTF8
    }}
    $p2 = Start-Process -FilePath $setup.FullName -ArgumentList ('/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /DIR="' + $instDir + '"') -Wait -PassThru
    if ($p2.ExitCode -ne 0) {{ throw "Upgrade installer exited $($p2.ExitCode)" }}
    if (Test-Path $staleDef) {{ throw "[InstallDelete] did not remove stale definition $staleDef" }}
    if (-not (Test-Path $userDummy)) {{ throw "Upgrade removed unrelated file $userDummy" }}
    if (-not (Test-Path $prefsMarker)) {{ throw "Upgrade removed user prefs $prefsMarker" }}
    Remove-Item -Force $userDummy -ErrorAction SilentlyContinue
    if (-not $hadPrefs) {{ Remove-Item -Force $prefsMarker -ErrorAction SilentlyContinue }}

    $env:CAMSET_EDITOR_BIN = $installedExe
    node --version
    node --test web/tests/live_contract.test.mjs
    if ($LASTEXITCODE) {{ throw "installed live_contract.test.mjs exited $LASTEXITCODE" }}
{win_sdk_block}
}} finally {{
    Pop-Location -ErrorAction SilentlyContinue
    Remove-Item -Force "C:\\Windows\\Temp\\{src_name}" -ErrorAction SilentlyContinue
    Remove-Item -Force "C:\\Windows\\Temp\\camset-win-crsdk.zip" -ErrorAction SilentlyContinue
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
    win_sdk_zip = shlex.quote(cfg.sdk_zip) if cfg.sdk_zip else '""'
    host_script = f"""set -eu
BASE={base_dir}
COMPOSE="$BASE/windows-kvm/docker-compose.yml"
EXPLICIT_KEY={explicit_key}
WIN_SDK_ZIP={win_sdk_zip}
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
if [ -n "$WIN_SDK_ZIP" ]; then
  [ -f "$WIN_SDK_ZIP" ] || {{ echo "ERROR: Windows CrSDK zip not found at $WIN_SDK_ZIP" >&2; exit 1; }}
  scp -q $SSH_OPTS -P {cfg.win_ssh_port} "$WIN_SDK_ZIP" {shlex.quote(f"{cfg.win_user}@{cfg.win_host}:C:/Windows/Temp/camset-win-crsdk.zip")}
fi
ssh $SSH_OPTS -p {cfg.win_ssh_port} {shlex.quote(f"{cfg.win_user}@{cfg.win_host}")} 'powershell -NoProfile -ExecutionPolicy Bypass -File C:\\Windows\\Temp\\{ps_name}' < /dev/null
ssh $SSH_OPTS -p {cfg.win_ssh_port} {shlex.quote(f"{cfg.win_user}@{cfg.win_host}")} 'del /f /q C:\\Windows\\Temp\\{ps_name}' < /dev/null >/dev/null 2>&1 || true
"""
    return _exec_linux_docker_host(host_script, archive, remote=cfg.remote)


def print_plan(cfg: SmokeConfig) -> None:
    """Print the resolved execution plan without running external tools."""
    print(f"Targets: {', '.join(cfg.targets)}")
    if "macos" in cfg.targets:
        print("macos:")
        print("  stage editor/target/dist/THIRD_PARTY_LICENSES.html")
        print("  (cd editor && cargo build --release --locked && sh packaging/build_macos_app.sh)")
        print("  hdiutil attach -> codesign --verify --deep --strict -> plutil/otool -> node --test editor/web/tests/live_contract.test.mjs")
        if cfg.sdk_zip:
            print(f"  camset_editor --setup-sdk {cfg.sdk_zip} -> camset_probe press C4 -> camlink --ip 999.1.1.1")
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
    ap.add_argument("--sdk-zip", default=os.environ.get("CAMSET_SMOKE_SDK_ZIP"), help="Optional Sony CrSDK zip path to test camset_editor --setup-sdk, camset_probe, and camlink on macOS, Linux Docker, or Windows KVM")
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

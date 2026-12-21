//! In-app setup for the Sony Camera Remote SDK camera link helper (`camset_probe`).
//!
//! Standalone installations (macOS `.dmg`, Linux tarball, Windows installer/zip) bundle only
//! the editor binary and omit `kit/` and Sony's SDK because Sony's license prohibits
//! redistributing the SDK. This module embeds the project's own MIT-licensed C++/CMake
//! probe sources, verifies local build tools (CMake and a C++ compiler), validates and
//! unpacks the user's downloaded Sony Camera Remote SDK archive/folder into
//! `<config_dir>/camera_link/`, builds `camset_probe`, and smoke-tests the executable so
//! the editor can communicate with Sony cameras over USB or LAN without cloning the repo.

use crate::*;
use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub(crate) const SONY_SDK_URL: &str = "https://support.d-imaging.sony.co.jp/app/sdk/l/index.php";
const CMAKE_DOWNLOAD_URL: &str = "https://cmake.org/download/";

/// Minimal embedded sources required to build `camset_probe` against the user's Sony SDK.
const EMBEDDED_PROBE_SOURCES: &[(&str, &str)] = &[
    ("probe/CMakeLists.txt", include_str!("../../../kit/probe/CMakeLists.txt")),
    ("probe/camset_probe.cpp", include_str!("../../../kit/probe/camset_probe.cpp")),
    ("common/sdk_program.cmake", include_str!("../../../kit/common/sdk_program.cmake")),
    ("common/macos_deploy.cmake", include_str!("../../../kit/common/macos_deploy.cmake")),
    ("common/callback_wait.h", include_str!("../../../kit/common/callback_wait.h")),
    ("common/camera_net.h", include_str!("../../../kit/common/camera_net.h")),
    ("common/ftp_server_json.h", include_str!("../../../kit/common/ftp_server_json.h")),
    ("common/never_touch.h", include_str!("../../../kit/common/never_touch.h")),
    ("common/remote.h", include_str!("../../../kit/common/remote.h")),
    ("common/sdk_connect.h", include_str!("../../../kit/common/sdk_connect.h")),
    ("common/sdk_session.h", include_str!("../../../kit/common/sdk_session.h")),
    ("common/sdk_values.h", include_str!("../../../kit/common/sdk_values.h")),
    ("common/settings_file.h", include_str!("../../../kit/common/settings_file.h")),
    ("common/sha256.h", include_str!("../../../kit/common/sha256.h")),
];

const MAX_ZIP_FILE_BYTES: u64 = 1024 << 20;
const MAX_INNER_ZIP_BYTES: u64 = 512 << 20;
const MAX_ZIP_ENTRIES: usize = 10_000;
const MAX_ZIP_ENTRY_BYTES: u64 = 768 << 20;
const MAX_ZIP_UNCOMPRESSED_BYTES: u64 = 1536 << 20;
#[cfg(target_os = "linux")]
const LIBXML2_URL: &str = "https://download.gnome.org/sources/libxml2/2.13/libxml2-2.13.9.tar.xz";
#[cfg(target_os = "linux")]
const LIBXML2_SHA256: &str = "a2c9ae7b770da34860050c309f903221c67830c86e4a7e760692b803df95143a";

/// OS tag Sony uses in `CrSDK_v<ver>_<date>_<OS>.zip` filenames and library detection.
pub(crate) fn host_sdk_os() -> Option<&'static str> {
    sdk_os_for(std::env::consts::OS, std::env::consts::ARCH)
}

pub(crate) fn sdk_os_for(os: &str, arch: &str) -> Option<&'static str> {
    match os {
        "macos" => Some("Mac"),
        "windows" => Some("Win64"),
        "linux" => match arch {
            "x86_64" => Some("Linux64PC"),
            "aarch64" => Some("Linux64ARMv8"),
            _ => None,
        },
        _ => None,
    }
}

pub(crate) fn cr_core_name_for(sdk_os: &str) -> Option<&'static str> {
    match sdk_os {
        "Mac" => Some("libCr_Core.dylib"),
        "Win64" => Some("Cr_Core.dll"),
        "Linux64PC" | "Linux64ARMv8" => Some("libCr_Core.so"),
        _ => None,
    }
}

pub(crate) fn probe_exe_filename() -> String {
    format!("camset_probe{}", std::env::consts::EXE_SUFFIX)
}

pub(crate) fn managed_camera_link_dir(config_dir: &Path) -> PathBuf {
    config_dir.join("camera_link")
}

/// Candidate locations for the in-app built `camset_probe` inside `<config_dir>/camera_link/`.
pub(crate) fn managed_probe_candidates(config_dir: &Path) -> Vec<PathBuf> {
    let build = managed_camera_link_dir(config_dir).join("probe").join("build");
    let exe = probe_exe_filename();
    if cfg!(windows) {
        vec![build.join("Release").join(&exe), build.join(&exe)]
    } else {
        vec![build.join(&exe)]
    }
}

/// True when an unpacked Sony SDK (`SimpleCli/app` and `Cr_Core`) is already stored in `camera_link/sdk/`.
pub(crate) fn managed_sdk_ready(config_dir: &Path) -> bool {
    let simple = managed_camera_link_dir(config_dir).join("sdk").join("SimpleCli");
    validate_simplecli(&simple).is_ok()
}

/// True when a managed `camset_probe` binary exists but at least one unpacked helper source file
/// in `<config_dir>/camera_link/` differs from (or is missing compared to) the sources embedded in
/// this build of Camset Editor.
pub(crate) fn managed_probe_outdated(config_dir: &Path) -> bool {
    if !managed_probe_candidates(config_dir).iter().any(|p| p.is_file()) {
        return false;
    }
    let base = managed_camera_link_dir(config_dir);
    EMBEDDED_PROBE_SOURCES.iter().any(|(rel, expected)| {
        let path = rel.split('/').fold(base.clone(), |acc, s| acc.join(s));
        match std::fs::read_to_string(&path) {
            Ok(actual) => actual.replace("\r\n", "\n") != expected.replace("\r\n", "\n"),
            Err(_) => true,
        }
    })
}

/// Locate Visual Studio Installer's `vswhere.exe` on Windows.
#[cfg(windows)]
fn windows_vswhere_path() -> PathBuf {
    std::env::var_os("ProgramFiles(x86)")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)"))
        .join("Microsoft Visual Studio")
        .join("Installer")
        .join("vswhere.exe")
}

/// Append CMake / Ninja tool directories bundled inside Visual Studio 2022+ when present.
#[cfg(windows)]
fn windows_vs_tool_dirs() -> Vec<PathBuf> {
    let vswhere = windows_vswhere_path();
    if !vswhere.is_file() {
        return Vec::new();
    }
    let args = ["-latest", "-products", "*", "-property", "installationPath"];
    let Ok((Some(0), out)) = run_checked(&vswhere, &args, None, Duration::from_secs(10)) else {
        return Vec::new();
    };
    let mut extra = Vec::new();
    for line in out.lines().map(str::trim).filter(|s| !s.is_empty()) {
        let cm_base = PathBuf::from(line)
            .join("Common7")
            .join("IDE")
            .join("CommonExtensions")
            .join("Microsoft")
            .join("CMake");
        for sub in [cm_base.join("CMake").join("bin"), cm_base.join("Ninja")] {
            if sub.is_dir() && !extra.contains(&sub) {
                extra.push(sub);
            }
        }
    }
    extra
}

#[cfg(not(windows))]
fn windows_vs_tool_dirs() -> Vec<PathBuf> {
    Vec::new()
}

/// Map `vswhere -property installationVersion` output onto CMake's `-G` Visual Studio generator name.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn parse_vs_cmake_generator(version_output: &str) -> Option<&'static str> {
    let first = version_output.lines().next()?.trim();
    let major: u32 = first.split('.').next()?.parse().ok()?;
    match major {
        18 => Some("Visual Studio 18 2026"),
        17 => Some("Visual Studio 17 2022"),
        16 => Some("Visual Studio 16 2019"),
        _ => None,
    }
}

#[cfg(windows)]
fn windows_vs_cmake_generator() -> Option<&'static str> {
    let vswhere = windows_vswhere_path();
    if !vswhere.is_file() {
        return None;
    }
    let args = [
        "-latest",
        "-products",
        "*",
        "-requires",
        "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
        "-property",
        "installationVersion",
    ];
    let (Some(0), out) = run_checked(&vswhere, &args, None, Duration::from_secs(10)).ok()? else {
        return None;
    };
    parse_vs_cmake_generator(&out)
}

#[cfg(not(windows))]
fn windows_vs_cmake_generator() -> Option<&'static str> {
    None
}

/// Build search `PATH` entries including common GUI-omitted developer tool directories.
pub(crate) fn augmented_path_dirs(existing: Option<&OsStr>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let mut push_unique = |p: PathBuf| {
        if !p.as_os_str().is_empty() && !dirs.contains(&p) {
            dirs.push(p);
        }
    };

    if cfg!(target_os = "macos") {
        for fixed in [
            "/opt/homebrew/bin",
            "/opt/homebrew/sbin",
            "/usr/local/bin",
            "/usr/local/sbin",
            "/Applications/CMake.app/Contents/bin",
            "/Library/Developer/CommandLineTools/usr/bin",
        ] {
            push_unique(PathBuf::from(fixed));
        }
    } else if cfg!(windows) {
        if let Some(pf) = std::env::var_os("ProgramFiles") {
            push_unique(PathBuf::from(pf).join("CMake").join("bin"));
        } else {
            push_unique(PathBuf::from(r"C:\Program Files\CMake\bin"));
        }
        if let Some(pf86) = std::env::var_os("ProgramFiles(x86)") {
            push_unique(PathBuf::from(pf86).join("CMake").join("bin"));
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            push_unique(PathBuf::from(local).join("Programs").join("CMake").join("bin"));
        }
        for d in windows_vs_tool_dirs() {
            push_unique(d);
        }
    } else {
        push_unique(PathBuf::from("/usr/local/bin"));
        push_unique(PathBuf::from("/usr/bin"));
        push_unique(PathBuf::from("/bin"));
        if let Some(home) = camset_editor::schema::home_dir() {
            push_unique(home.join(".local").join("bin"));
        }
    }

    if let Some(raw) = existing {
        for p in std::env::split_paths(raw) {
            push_unique(p);
        }
    }
    dirs
}

fn find_executable_in(dirs: &[PathBuf], name: &str) -> Option<PathBuf> {
    let suffix = std::env::consts::EXE_SUFFIX;
    let file_name = if !suffix.is_empty() && !name.to_ascii_lowercase().ends_with(&suffix.to_ascii_lowercase()) {
        format!("{name}{suffix}")
    } else {
        name.to_string()
    };
    dirs.iter().map(|d| d.join(&file_name)).find(|p| p.is_file())
}

/// Parse `"cmake version X.Y..."` into `(major, minor)`.
pub(crate) fn parse_cmake_version(output: &str) -> Option<(u32, u32)> {
    let line = output.lines().next()?.trim();
    let ver_part = line.strip_prefix("cmake version").unwrap_or(line).trim();
    let mut nums = ver_part
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<u32>().ok());
    Some((nums.next()?, nums.next()?))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ToolCheck {
    pub(crate) ok: bool,
    pub(crate) name: &'static str,
    pub(crate) detail: String,
    pub(crate) hint_cmd: Option<String>,
    pub(crate) hint_url: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SdkToolStatus {
    pub(crate) cmake_path: Option<PathBuf>,
    pub(crate) cmake: ToolCheck,
    pub(crate) compiler: ToolCheck,
    pub(crate) extra_note: Option<String>,
    pub(crate) ready: bool,
}

fn run_checked(exe: &Path, args: &[&str], path_env: Option<&OsStr>, timeout: Duration) -> std::io::Result<(Option<i32>, String)> {
    let mut cmd = std::process::Command::new(exe);
    cmd.args(args);
    if let Some(p) = path_env {
        cmd.env("PATH", p);
    }
    run_helper(&mut cmd, timeout)
}

#[cfg(any(target_os = "linux", test))]
fn ldconfig_has_libxml2(ldconfig_out: &str, arch: &str) -> bool {
    let wanted = match arch {
        "x86_64" => Some("x86-64"),
        "aarch64" => Some("AArch64"),
        _ => None,
    };
    ldconfig_out.lines().any(|line| {
        let s = line.trim();
        if let Some(rest) = s.strip_prefix("libxml2.so.2 ") {
            let flags = rest.split("=>").next().unwrap_or("");
            wanted.is_none_or(|w| flags.contains(w))
        } else {
            false
        }
    })
}

/// Probe local CMake and C++ toolchain readiness using GUI-safe augmented `PATH`.
pub(crate) fn check_build_tools() -> SdkToolStatus {
    let dirs = augmented_path_dirs(std::env::var_os("PATH").as_deref());
    let path_env = std::env::join_paths(&dirs).unwrap_or_default();
    let min_cmake = if cfg!(windows) { (3, 21) } else { (3, 16) };

    let mut cmake_path = find_executable_in(&dirs, "cmake");
    let cmake = match cmake_path.clone() {
        Some(exe) => match run_checked(&exe, &["--version"], Some(&path_env), Duration::from_secs(10)) {
            Ok((Some(0), out)) => {
                let first = out.lines().next().unwrap_or("cmake").trim().to_string();
                match parse_cmake_version(&out) {
                    Some(v) if v < min_cmake => {
                        cmake_path = None;
                        ToolCheck {
                            ok: false,
                            name: "CMake",
                            detail: format!("{first} is older than required {}.{}", min_cmake.0, min_cmake.1),
                            hint_cmd: Some(cmake_install_cmd(&dirs)),
                            hint_url: Some(CMAKE_DOWNLOAD_URL),
                        }
                    }
                    _ => ToolCheck {
                        ok: true,
                        name: "CMake",
                        detail: format!("{first} ({})", exe.display()),
                        hint_cmd: None,
                        hint_url: None,
                    },
                }
            }
            _ => {
                cmake_path = None;
                ToolCheck {
                    ok: false,
                    name: "CMake",
                    detail: "CMake was found on disk but did not run cleanly.".into(),
                    hint_cmd: Some(cmake_install_cmd(&dirs)),
                    hint_url: Some(CMAKE_DOWNLOAD_URL),
                }
            }
        },
        None => ToolCheck {
            ok: false,
            name: "CMake",
            detail: "CMake not found.".into(),
            hint_cmd: Some(cmake_install_cmd(&dirs)),
            hint_url: Some(CMAKE_DOWNLOAD_URL),
        },
    };

    let compiler = check_cpp_compiler(&dirs, &path_env);
    let extra_note = check_platform_note(&dirs, &path_env);
    let ready = cmake.ok && compiler.ok;
    SdkToolStatus { cmake_path, cmake, compiler, extra_note, ready }
}

fn cmake_install_cmd(dirs: &[PathBuf]) -> String {
    if cfg!(target_os = "macos") {
        if find_executable_in(dirs, "brew").is_some() {
            "brew install cmake".into()
        } else {
            "Install CMake from cmake.org (or run: brew install cmake)".into()
        }
    } else if cfg!(windows) {
        "winget install Kitware.CMake".into()
    } else {
        "sudo apt install cmake".into()
    }
}

fn check_cpp_compiler(dirs: &[PathBuf], path_env: &OsStr) -> ToolCheck {
    if cfg!(target_os = "macos") {
        let xs = find_executable_in(dirs, "xcode-select").unwrap_or_else(|| PathBuf::from("/usr/bin/xcode-select"));
        let xc = find_executable_in(dirs, "xcrun").unwrap_or_else(|| PathBuf::from("/usr/bin/xcrun"));
        match run_checked(&xs, &["-p"], Some(path_env), Duration::from_secs(10)) {
            Ok((Some(0), out)) if !out.trim().is_empty() => {
                match run_checked(&xc, &["clang++", "--version"], Some(path_env), Duration::from_secs(10)) {
                    Ok((Some(0), clang_out)) if !clang_out.trim().is_empty() => {
                        let first = clang_out.lines().next().unwrap_or("clang++").trim();
                        ToolCheck {
                            ok: true,
                            name: "C++ compiler",
                            detail: format!("Xcode tools ({}): {first}", out.trim()),
                            hint_cmd: None,
                            hint_url: None,
                        }
                    }
                    _ => ToolCheck {
                        ok: false,
                        name: "C++ compiler",
                        detail: "Xcode path is set, but xcrun clang++ did not run cleanly (accept the Xcode license or reinstall tools).".into(),
                        hint_cmd: Some("xcode-select --install".into()),
                        hint_url: None,
                    },
                }
            }
            _ => ToolCheck {
                ok: false,
                name: "C++ compiler",
                detail: "Xcode Command Line Tools are not installed.".into(),
                hint_cmd: Some("xcode-select --install".into()),
                hint_url: None,
            },
        }
    } else if cfg!(windows) {
        if let Some(cl) = find_executable_in(dirs, "cl") {
            return ToolCheck {
                ok: true,
                name: "C++ compiler",
                detail: format!("MSVC compiler ({})", cl.display()),
                hint_cmd: None,
                hint_url: None,
            };
        }
        #[cfg(windows)]
        {
            let vswhere = windows_vswhere_path();
            if vswhere.is_file() {
                let args = [
                    "-latest",
                    "-products",
                    "*",
                    "-requires",
                    "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
                    "-property",
                    "installationPath",
                ];
                if let Ok((Some(0), out)) = run_checked(&vswhere, &args, Some(path_env), Duration::from_secs(15)) {
                    if let Some(vs) = out.lines().next().map(str::trim).filter(|s| !s.is_empty()) {
                        return ToolCheck {
                            ok: true,
                            name: "C++ compiler",
                            detail: format!("Visual Studio C++ tools ({vs})"),
                            hint_cmd: None,
                            hint_url: None,
                        };
                    }
                }
            }
        }
        #[cfg(not(windows))]
        let _ = path_env;
        ToolCheck {
            ok: false,
            name: "C++ compiler",
            detail: "Visual Studio C++ Desktop build tools not found.".into(),
            hint_cmd: Some(
                r#"winget install Microsoft.VisualStudio.2022.Community --override "--add Microsoft.VisualStudio.Workload.NativeDesktop --includeRecommended --passive""#.into(),
            ),
            hint_url: None,
        }
    } else {
        let cxx = ["c++", "g++", "clang++"].iter().find_map(|n| find_executable_in(dirs, n));
        let make = ["make", "ninja"].iter().find_map(|n| find_executable_in(dirs, n));
        match (cxx, make) {
            (Some(c), Some(_)) => ToolCheck {
                ok: true,
                name: "C++ compiler",
                detail: format!("Found {}", c.display()),
                hint_cmd: None,
                hint_url: None,
            },
            _ => ToolCheck {
                ok: false,
                name: "C++ compiler",
                detail: "C++ compiler or make not found.".into(),
                hint_cmd: Some("sudo apt install build-essential".into()),
                hint_url: None,
            },
        }
    }
}

#[cfg(target_os = "linux")]
fn check_platform_note(dirs: &[PathBuf], path_env: &OsStr) -> Option<String> {
    let ldconfig = find_executable_in(dirs, "ldconfig")
        .or_else(|| [PathBuf::from("/sbin/ldconfig"), PathBuf::from("/usr/sbin/ldconfig")].into_iter().find(|p| p.is_file()));
    if let Some(ld) = ldconfig {
        if let Ok((Some(0), out)) = run_checked(&ld, &["-p"], Some(path_env), Duration::from_secs(10)) {
            if !ldconfig_has_libxml2(&out, std::env::consts::ARCH) {
                let crsdk = managed_camera_link_dir(&camset_editor::schema::config_dir())
                    .join("sdk")
                    .join("SimpleCli")
                    .join("external")
                    .join("crsdk");
                return Some(format!(
                    "Note: system ldconfig lists no libxml2.so.2. Setup will try to build libxml2.so.2 locally if curl/tar/make/cc are present, or you can copy libxml2.so.2 into {}.",
                    shown_path(&crsdk)
                ));
            }
        }
    }
    None
}

#[cfg(not(target_os = "linux"))]
fn check_platform_note(_dirs: &[PathBuf], _path_env: &OsStr) -> Option<String> {
    None
}

/// Reject archive member paths with absolute prefixes, Windows drive letters, NUL/control chars, or `..` traversal.
pub(crate) fn is_unsafe_archive_entry(raw: &str) -> bool {
    let entry = raw.trim_end_matches(&['\r', '\n'][..]);
    if entry.is_empty() || entry.chars().any(|c| (c as u32) < 0x20) {
        return true;
    }
    let norm = entry.replace('\\', "/");
    if norm.starts_with('/') {
        return true;
    }
    let bytes = norm.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return true;
    }
    norm.split('/').any(|seg| seg == "..")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ArchiveKind {
    OuterWithSimpleCli(String),
    DirectSimpleCli,
    ApiReferenceOnly,
    Unknown,
}

/// Classify archive contents without extracting any bytes.
pub(crate) fn classify_archive_entries(entries: &[String]) -> ArchiveKind {
    if let Some(inner) = entries
        .iter()
        .map(|s| s.trim_end_matches(&['\r', '\n'][..]).replace('\\', "/"))
        .find(|n| n == "SimpleCli.zip" || n.ends_with("/SimpleCli.zip"))
    {
        return ArchiveKind::OuterWithSimpleCli(inner);
    }
    let has_header = entries.iter().any(|s| {
        let n = s.trim_end_matches(&['\r', '\n'][..]).replace('\\', "/");
        n == "app/CRSDK/CameraRemote_SDK.h" || n.ends_with("/app/CRSDK/CameraRemote_SDK.h")
    });
    let has_lib_dir = entries.iter().any(|s| {
        let n = s.trim_end_matches(&['\r', '\n'][..]).replace('\\', "/");
        n.starts_with("external/crsdk/") || n.contains("/external/crsdk/")
    });
    if has_header && has_lib_dir {
        return ArchiveKind::DirectSimpleCli;
    }
    let is_api_ref = entries.iter().any(|s| {
        let n = s.trim_end_matches(&['\r', '\n'][..]).replace('\\', "/");
        n == "html/index.html"
            || n.ends_with("/html/index.html")
            || n.starts_with("html/release_notes/")
            || n.contains("/html/release_notes/")
    });
    if is_api_ref {
        ArchiveKind::ApiReferenceOnly
    } else {
        ArchiveKind::Unknown
    }
}

/// Read CPU architecture tags (`cputype`) from a Mach-O or Universal FAT binary on macOS.
pub(crate) fn macho_cputypes(path: &Path) -> Option<Vec<u32>> {
    use std::io::Read as _;
    let mut f = std::fs::File::open(path).ok()?;
    let mut hdr = [0u8; 512];
    let n = f.read(&mut hdr).ok()?;
    if n < 8 {
        return None;
    }
    let m_be = u32::from_be_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]);
    let m_le = u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]);
    match m_le {
        // MH_MAGIC_64 / MH_MAGIC
        0xfeed_facf | 0xfeed_face => Some(vec![u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]])]),
        _ => match m_be {
            // Big-endian Mach-O
            0xfeed_facf | 0xfeed_face => Some(vec![u32::from_be_bytes([hdr[4], hdr[5], hdr[6], hdr[7]])]),
            // Universal FAT binary (distinguish from Java .class where nfat_arch is class version >= 45)
            0xcafe_babe | 0xcafe_babf => {
                let count = u32::from_be_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
                let stride = if m_be == 0xcafe_babf { 32 } else { 20 };
                if count == 0 || count > 16 || 8 + count * stride > n {
                    return None;
                }
                let mut arches = Vec::with_capacity(count);
                for i in 0..count {
                    let off = 8 + i * stride;
                    arches.push(u32::from_be_bytes([hdr[off], hdr[off + 1], hdr[off + 2], hdr[off + 3]]));
                }
                Some(arches)
            }
            _ => None,
        },
    }
}

/// Detect which Sony SDK OS target `crsdk_dir` was built for, checking ELF/Mach-O headers.
pub(crate) fn detect_crsdk_os(crsdk_dir: &Path) -> Option<&'static str> {
    let dylib = crsdk_dir.join("libCr_Core.dylib");
    if dylib.is_file() {
        let len = std::fs::metadata(&dylib).map(|m| m.len()).unwrap_or(0);
        if len == 0 || macho_cputypes(&dylib).is_some() {
            return Some("Mac");
        }
        return None;
    }
    if crsdk_dir.join("Cr_Core.dll").is_file() {
        return Some("Win64");
    }
    let so = crsdk_dir.join("libCr_Core.so");
    if so.is_file() {
        if let Ok(mut f) = std::fs::File::open(&so) {
            use std::io::Read as _;
            let mut buf = [0u8; 20];
            if f.read_exact(&mut buf).is_ok() && &buf[0..4] == b"\x7fELF" {
                let machine = u16::from_le_bytes([buf[18], buf[19]]);
                return match machine {
                    62 => Some("Linux64PC"),
                    183 => Some("Linux64ARMv8"),
                    _ => None,
                };
            }
        }
    }
    None
}

fn check_sibling_symlink(path: &Path, target: &Path) -> Result<(), String> {
    let raw = target.to_string_lossy();
    let mut comps = target.components();
    let sibling_only = matches!(comps.next(), Some(Component::Normal(_)))
        && comps.next().is_none()
        && !raw.contains('/')
        && !raw.contains('\\')
        && raw != "."
        && raw != "..";
    if !sibling_only {
        return Err(format!(
            "Refused unsafe symbolic link {} -> {}",
            path.display(),
            target.display()
        ));
    }
    Ok(())
}

/// Ensure neither `root` nor any symlink anywhere under `root` points outside its parent directory.
pub(crate) fn validate_safe_tree(root: &Path) -> Result<(), String> {
    let root_meta = std::fs::symlink_metadata(root).map_err(|e| format!("Could not stat {}: {e}", root.display()))?;
    if root_meta.file_type().is_symlink() {
        let target = std::fs::read_link(root).map_err(|e| format!("Could not read link {}: {e}", root.display()))?;
        return Err(format!("Refused unsafe symbolic link root {} -> {}", root.display(), target.display()));
    }
    if !root_meta.file_type().is_dir() {
        return Err(format!("{} is not a directory", root.display()));
    }
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let rd = std::fs::read_dir(&dir).map_err(|e| format!("Could not read {}: {e}", dir.display()))?;
        for item in rd {
            let entry = item.map_err(|e| format!("Could not inspect entry in {}: {e}", dir.display()))?;
            let path = entry.path();
            let meta = std::fs::symlink_metadata(&path).map_err(|e| format!("Could not stat {}: {e}", path.display()))?;
            if meta.file_type().is_symlink() {
                let target = std::fs::read_link(&path).map_err(|e| format!("Could not read link {}: {e}", path.display()))?;
                check_sibling_symlink(&path, &target)?;
            } else if meta.file_type().is_dir() {
                stack.push(path);
            }
        }
    }
    Ok(())
}

/// Ensure a file is owner-writable so overwrite/remove succeeds on Unix and Windows without making it world-writable.
#[allow(clippy::permissions_set_readonly_false)]
fn make_owner_writable(path: &Path, meta: &std::fs::Metadata) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let old = meta.permissions().mode() & 0o777;
        let new = old | 0o200;
        if new != old {
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(new));
        }
    }
    #[cfg(not(unix))]
    {
        let mut perms = meta.permissions();
        if perms.readonly() {
            perms.set_readonly(false);
            let _ = std::fs::set_permissions(path, perms);
        }
    }
}

/// Apply owner-writable permissions and executable bits on shared libraries under extracted/copied SDK trees.
fn normalize_file_permissions(path: &Path, meta: &std::fs::Metadata) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let is_shared = name.ends_with(".dylib") || name.ends_with(".so") || name.contains(".so.");
        let old_mode = meta.permissions().mode() & 0o777;
        let new_mode = (old_mode | if is_shared { 0o755 } else { 0o600 }) & 0o755;
        if new_mode != old_mode {
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(new_mode));
        }
    }
    #[cfg(not(unix))]
    make_owner_writable(path, meta);
}

/// Normalize permissions so read-only archive files never break rebuilds or deletions and shared libraries are executable.
fn normalize_tree_permissions(root: &Path) {
    let Ok(root_meta) = std::fs::symlink_metadata(root) else { return };
    if root_meta.file_type().is_symlink() || !root_meta.file_type().is_dir() {
        return;
    }
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755));
        }
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for entry in rd.flatten() {
            let p = entry.path();
            let Ok(meta) = std::fs::symlink_metadata(&p) else { continue };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.file_type().is_dir() {
                stack.push(p);
            } else if meta.file_type().is_file() {
                normalize_file_permissions(&p, &meta);
            }
        }
    }
}

/// Remove a directory tree, clearing read-only attributes on Windows first so archive files never wedge cleanup.
pub(crate) fn remove_dir_all_force(path: &Path) -> std::io::Result<()> {
    if !path.exists() && path.symlink_metadata().is_err() {
        return Ok(());
    }
    normalize_tree_permissions(path);
    std::fs::remove_dir_all(path)
}

/// Copy `src` into `dst`, keeping valid sibling symlinks and rejecting unsafe links.
pub(crate) fn copy_dir_safe(src: &Path, dst: &Path) -> Result<(), String> {
    validate_safe_tree(src)?;
    copy_dir_inner(src, dst)
}

fn copy_dir_inner(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| format!("Could not create {}: {e}", dst.display()))?;
    let rd = std::fs::read_dir(src).map_err(|e| format!("Could not read {}: {e}", src.display()))?;
    for item in rd {
        let entry = item.map_err(|e| format!("Could not read entry in {}: {e}", src.display()))?;
        let sp = entry.path();
        let dp = dst.join(entry.file_name());
        let meta = std::fs::symlink_metadata(&sp).map_err(|e| format!("Could not stat {}: {e}", sp.display()))?;
        if meta.file_type().is_symlink() {
            let target = std::fs::read_link(&sp).map_err(|e| format!("Could not read link {}: {e}", sp.display()))?;
            if dp.symlink_metadata().is_ok() {
                let _ = std::fs::remove_file(&dp);
            }
            #[cfg(unix)]
            std::os::unix::fs::symlink(&target, &dp)
                .map_err(|e| format!("Could not create link {}: {e}", dp.display()))?;
            #[cfg(not(unix))]
            return Err(format!(
                "Symbolic links are not supported in SDK copy on this OS ({} -> {})",
                sp.display(),
                target.display()
            ));
        } else if meta.file_type().is_dir() {
            copy_dir_inner(&sp, &dp)?;
        } else if meta.file_type().is_file() {
            if let Ok(dm) = std::fs::symlink_metadata(&dp) {
                make_owner_writable(&dp, &dm);
                let _ = std::fs::remove_file(&dp);
            }
            std::fs::copy(&sp, &dp).map_err(|e| format!("Could not copy {} -> {}: {e}", sp.display(), dp.display()))?;
            normalize_file_permissions(&dp, &meta);
        }
    }
    Ok(())
}

fn has_simplecli_layout(dir: &Path) -> bool {
    !std::fs::symlink_metadata(dir).is_ok_and(|m| m.file_type().is_symlink())
        && dir.join("app").join("CRSDK").join("CameraRemote_SDK.h").is_file()
        && dir.join("external").join("crsdk").is_dir()
}

pub(crate) fn locate_simplecli_root(dir: &Path) -> Option<PathBuf> {
    if std::fs::symlink_metadata(dir).is_ok_and(|m| m.file_type().is_symlink()) {
        return None;
    }
    if has_simplecli_layout(dir) {
        return Some(dir.to_path_buf());
    }
    let direct = dir.join("SimpleCli");
    if has_simplecli_layout(&direct) {
        return Some(direct);
    }
    let mut found = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if std::fs::symlink_metadata(&p).is_ok_and(|m| !m.file_type().is_symlink() && m.file_type().is_dir()) {
                if has_simplecli_layout(&p) {
                    found.push(p);
                } else if has_simplecli_layout(&p.join("SimpleCli")) {
                    found.push(p.join("SimpleCli"));
                }
            }
        }
    }
    if found.len() == 1 { found.pop() } else { None }
}

pub(crate) fn validate_simplecli(root: &Path) -> Result<(), String> {
    let want_os = host_sdk_os().ok_or_else(|| {
        format!(
            "Sony's Camera Remote SDK has no download for {} ({}).",
            std::env::consts::OS,
            std::env::consts::ARCH
        )
    })?;
    let cr_core = cr_core_name_for(want_os).ok_or_else(|| "Unsupported SDK target OS".to_string())?;
    let mut missing = Vec::new();
    for rel in [
        "app/CRSDK/CameraRemote_SDK.h",
        "app/CrDebugString.cpp",
        "external/crsdk/CrAdapter",
    ] {
        let p = rel.split('/').fold(root.to_path_buf(), |acc, s| acc.join(s));
        if !p.exists() {
            missing.push(rel);
        }
    }
    let crsdk = root.join("external").join("crsdk");
    if !crsdk.join(cr_core).is_file() {
        missing.push(cr_core);
    }
    if want_os == "Win64" && !crsdk.join("Cr_Core.lib").is_file() {
        missing.push("external/crsdk/Cr_Core.lib");
    }
    if !missing.is_empty() {
        if let Some(got_os) = detect_crsdk_os(&crsdk) {
            if got_os != want_os {
                return Err(format!(
                    "This SDK is Sony's download for {got_os}, but this computer needs the {want_os} SDK."
                ));
            }
        }
        return Err(format!(
            "Selected SDK is incomplete (missing {}). Choose Sony's full Camera Remote SDK zip (CrSDK_v..._{want_os}.zip) or SimpleCli.",
            missing.join(", ")
        ));
    }
    let got_os = detect_crsdk_os(&crsdk).ok_or_else(|| {
        format!("Could not recognize Sony SDK library architecture in {}", crsdk.display())
    })?;
    if got_os != want_os {
        return Err(format!(
            "This SDK is Sony's download for {got_os}, but this computer needs the {want_os} SDK."
        ));
    }
    if want_os == "Mac" {
        let dylib = crsdk.join("libCr_Core.dylib");
        if std::fs::metadata(&dylib).map(|m| m.len()).unwrap_or(0) > 0 {
            let want_cpu = if std::env::consts::ARCH == "aarch64" { 0x0100_000c } else { 0x0100_0007 };
            let arches = macho_cputypes(&dylib).ok_or_else(|| {
                format!("Could not read Mach-O architecture slices from {}", dylib.display())
            })?;
            if !arches.contains(&want_cpu) {
                return Err(format!(
                    "{} does not contain a {} architecture slice for this Mac.",
                    dylib.display(),
                    std::env::consts::ARCH
                ));
            }
        }
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub(crate) enum SdkSource {
    Zip(PathBuf),
    /// Temporary archive uploaded from the web UI; unconditionally deleted when the build finishes.
    UploadedZip(PathBuf),
    Folder(PathBuf),
    ExistingSdk,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SdkBuildOutcome {
    Ok {
        probe_path: PathBuf,
        note: Option<String>,
    },
    Err(String),
}

pub(crate) struct SdkBuildProgress {
    pub(crate) stage: String,
    pub(crate) log: String,
    pub(crate) started: Instant,
    pub(crate) cancel: Arc<std::sync::atomic::AtomicBool>,
    pub(crate) done: Option<SdkBuildOutcome>,
}

#[derive(Default)]
pub(crate) struct SdkSetupState {
    pub(crate) tools: Option<SdkToolStatus>,
    pub(crate) checking_tools: Option<Arc<Mutex<Option<SdkToolStatus>>>>,
    pub(crate) building: Option<Arc<Mutex<SdkBuildProgress>>>,
    pub(crate) last_outcome: Option<SdkBuildOutcome>,
    pub(crate) last_log: String,
    /// Cached `(checked_at, sdk_ready, probe_outdated)` to avoid inspecting `libCr_Core` and 13 source files every frame.
    pub(crate) fs_cache: Option<(Instant, bool, bool)>,
    /// Incrementally mirrored build log buffer `(len, text)` during an active build.
    pub(crate) live_log_cache: (usize, String),
}


mod build;
mod ui;
#[cfg(test)]
mod tests;
pub(crate) use build::*;

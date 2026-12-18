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

impl SdkSetupState {
    pub(crate) fn is_busy(&self) -> bool {
        self.checking_tools.is_some() || self.building.is_some()
    }
}

fn push_log(prog: &Arc<Mutex<SdkBuildProgress>>, stage: Option<&str>, line: &str) {
    if let Ok(mut p) = prog.lock() {
        if let Some(s) = stage {
            p.stage = s.to_string();
        }
        if !line.is_empty() {
            if !p.log.is_empty() && !p.log.ends_with('\n') {
                p.log.push('\n');
            }
            p.log.push_str(line);
        }
    }
}

fn cancelled_err(cancel: &std::sync::atomic::AtomicBool) -> Result<(), String> {
    if cancel.load(std::sync::atomic::Ordering::Relaxed) {
        Err("Setup cancelled by user.".into())
    } else {
        Ok(())
    }
}

fn zip_u16(b: &[u8]) -> u16 {
    u16::from_le_bytes([b[0], b[1]])
}
fn zip_u32(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}
fn zip_u64(b: &[u8]) -> u64 {
    u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
}

/// Validate every entry of a ZIP archive from its Central Directory & Local File Headers before invoking
/// `cmake -E tar xf`, blocking symlink zip-slip, non-ZIP formats disguised as `.zip`, zip bombs, and special files.
pub(crate) fn inspect_zip_archive(
    zip: &Path,
    max_file_bytes: u64,
    max_entries: usize,
    max_total_uncompressed: u64,
) -> Result<Vec<String>, String> {
    use std::io::{Read as _, Seek as _, SeekFrom};
    let mut f = std::fs::File::open(zip).map_err(|e| format!("Could not open {}: {e}", zip.display()))?;
    let meta = f.metadata().map_err(|e| format!("Could not stat {}: {e}", zip.display()))?;
    if !meta.is_file() {
        return Err(format!("Refused {}: not a regular file", zip.display()));
    }
    let file_len = meta.len();
    if file_len < 22 {
        return Err(format!("Could not read {}: file is too small to be a ZIP archive", zip.display()));
    }
    if file_len > max_file_bytes {
        return Err(format!(
            "Refused {}: archive file ({} MiB) exceeds {} MiB limit",
            zip.display(),
            file_len >> 20,
            max_file_bytes >> 20
        ));
    }
    let mut magic = [0u8; 4];
    f.read_exact(&mut magic).map_err(|e| format!("Could not read {}: {e}", zip.display()))?;
    if &magic != b"PK\x03\x04" && &magic != b"PK\x05\x06" {
        return Err(format!("Refused {}: not a ZIP archive", zip.display()));
    }

    let tail_len = file_len.min(65_557) as usize;
    let tail_start = file_len - tail_len as u64;
    f.seek(SeekFrom::Start(tail_start)).map_err(|e| format!("Could not seek {}: {e}", zip.display()))?;
    let mut tail = vec![0u8; tail_len];
    f.read_exact(&mut tail).map_err(|e| format!("Could not read end of {}: {e}", zip.display()))?;

    let mut eocd_rel = None;
    if tail_len >= 22 {
        for i in (0..=tail_len - 22).rev() {
            if &tail[i..i + 4] == b"PK\x05\x06" {
                let c_len = zip_u16(&tail[i + 20..i + 22]) as u64;
                if tail_start + i as u64 + 22 + c_len == file_len {
                    eocd_rel = Some(i);
                    break;
                }
            }
        }
    }
    let eocd_i = eocd_rel.ok_or_else(|| format!("Refused {}: invalid ZIP End of Central Directory", zip.display()))?;
    let eocd = &tail[eocd_i..eocd_i + 22];
    if zip_u16(&eocd[4..6]) != 0 || zip_u16(&eocd[6..8]) != 0 {
        return Err(format!("Refused {}: multi-disk ZIP archives are not supported", zip.display()));
    }
    let mut entries_total = zip_u16(&eocd[10..12]) as u64;
    let mut cd_size = zip_u32(&eocd[12..16]) as u64;
    let mut cd_offset = zip_u32(&eocd[16..20]) as u64;

    let zip64_u16 = u16::MAX as u64;
    let zip64_u32 = u32::MAX as u64;
    if entries_total == zip64_u16 || cd_size == zip64_u32 || cd_offset == zip64_u32 {
        if eocd_i < 20 || &tail[eocd_i - 20..eocd_i - 16] != b"PK\x06\x07" {
            return Err(format!("Refused {}: missing ZIP64 locator", zip.display()));
        }
        let z64_off = zip_u64(&tail[eocd_i - 12..eocd_i - 4]);
        if z64_off + 56 > file_len {
            return Err(format!("Refused {}: invalid ZIP64 offset", zip.display()));
        }
        f.seek(SeekFrom::Start(z64_off)).map_err(|e| format!("Could not seek ZIP64 header in {}: {e}", zip.display()))?;
        let mut z64 = [0u8; 56];
        f.read_exact(&mut z64).map_err(|e| format!("Could not read ZIP64 header in {}: {e}", zip.display()))?;
        if &z64[0..4] != b"PK\x06\x06" || zip_u32(&z64[16..20]) != 0 || zip_u32(&z64[20..24]) != 0 {
            return Err(format!("Refused {}: unsupported ZIP64 End of Central Directory", zip.display()));
        }
        entries_total = zip_u64(&z64[32..40]);
        cd_size = zip_u64(&z64[40..48]);
        cd_offset = zip_u64(&z64[48..56]);
    }

    if entries_total > max_entries as u64 {
        return Err(format!(
            "Refused {}: archive contains {entries_total} entries (limit {max_entries})",
            zip.display()
        ));
    }
    let cd_end = cd_offset
        .checked_add(cd_size)
        .filter(|&e| e <= file_len && cd_size <= 64 << 20)
        .ok_or_else(|| format!("Refused {}: invalid ZIP Central Directory bounds", zip.display()))?;

    f.seek(SeekFrom::Start(cd_offset)).map_err(|e| format!("Could not seek Central Directory in {}: {e}", zip.display()))?;
    let mut cd = vec![0u8; cd_size as usize];
    f.read_exact(&mut cd).map_err(|e| format!("Could not read Central Directory in {}: {e}", zip.display()))?;

    let mut pos: usize = 0;
    let mut entries = Vec::with_capacity(entries_total as usize);
    let mut symlink_prefixes: Vec<String> = Vec::new();
    let mut total_uncompressed: u64 = 0;

    for _ in 0..entries_total {
        if pos + 46 > cd.len() || &cd[pos..pos + 4] != b"PK\x01\x02" {
            return Err(format!("Refused {}: malformed ZIP Central Directory header", zip.display()));
        }
        let ver_made = zip_u16(&cd[pos + 4..pos + 6]);
        let gp_flag = zip_u16(&cd[pos + 8..pos + 10]);
        let method = zip_u16(&cd[pos + 10..pos + 12]);
        let mut comp_size = zip_u32(&cd[pos + 20..pos + 24]) as u64;
        let mut uncomp_size = zip_u32(&cd[pos + 24..pos + 28]) as u64;
        let name_len = zip_u16(&cd[pos + 28..pos + 30]) as usize;
        let extra_len = zip_u16(&cd[pos + 30..pos + 32]) as usize;
        let comment_len = zip_u16(&cd[pos + 32..pos + 34]) as usize;
        let ext_attr = zip_u32(&cd[pos + 38..pos + 42]);
        let mut lfh_offset = zip_u32(&cd[pos + 42..pos + 46]) as u64;

        let next_pos = pos
            .checked_add(46)
            .and_then(|v| v.checked_add(name_len))
            .and_then(|v| v.checked_add(extra_len))
            .and_then(|v| v.checked_add(comment_len))
            .filter(|&v| v <= cd.len())
            .ok_or_else(|| format!("Refused {}: truncated ZIP Central Directory entry", zip.display()))?;

        if (gp_flag & 1) != 0 {
            return Err(format!("Refused {}: encrypted ZIP entries are not supported", zip.display()));
        }

        let raw_name = &cd[pos + 46..pos + 46 + name_len];
        let extra = &cd[pos + 46 + name_len..pos + 46 + name_len + extra_len];

        if uncomp_size == zip64_u32 || comp_size == zip64_u32 || lfh_offset == zip64_u32 {
            let mut ep = 0;
            while ep + 4 <= extra.len() {
                let tag = zip_u16(&extra[ep..ep + 2]);
                let elen = zip_u16(&extra[ep + 2..ep + 4]) as usize;
                let data = extra.get(ep + 4..ep + 4 + elen).unwrap_or(&[]);
                if tag == 1 {
                    let mut dp = 0;
                    if uncomp_size == zip64_u32 && dp + 8 <= data.len() {
                        uncomp_size = zip_u64(&data[dp..dp + 8]);
                        dp += 8;
                    }
                    if comp_size == zip64_u32 && dp + 8 <= data.len() {
                        comp_size = zip_u64(&data[dp..dp + 8]);
                        dp += 8;
                    }
                    if lfh_offset == zip64_u32 && dp + 8 <= data.len() {
                        lfh_offset = zip_u64(&data[dp..dp + 8]);
                    }
                    break;
                }
                ep = ep.saturating_add(4 + elen);
            }
        }

        let name = std::str::from_utf8(raw_name)
            .map_err(|_| format!("Refused {}: non-UTF8 ZIP entry name", zip.display()))?
            .to_string();
        if is_unsafe_archive_entry(&name) {
            return Err(format!("Refused {}: unsafe archive entry {name:?}", zip.display()));
        }
        if uncomp_size > MAX_ZIP_ENTRY_BYTES {
            return Err(format!(
                "Refused {}: entry {name:?} exceeds {} MiB limit",
                zip.display(),
                MAX_ZIP_ENTRY_BYTES >> 20
            ));
        }
        total_uncompressed = total_uncompressed
            .checked_add(uncomp_size)
            .filter(|&tot| tot <= max_total_uncompressed)
            .ok_or_else(|| {
                format!(
                    "Refused {}: archive uncompressed size exceeds {} MiB limit",
                    zip.display(),
                    max_total_uncompressed >> 20
                )
            })?;

        if lfh_offset + 30 > cd_end {
            return Err(format!("Refused {}: invalid local header offset for {name:?}", zip.display()));
        }
        f.seek(SeekFrom::Start(lfh_offset)).map_err(|e| format!("Could not seek {}: {e}", zip.display()))?;
        let mut lfh = [0u8; 30];
        f.read_exact(&mut lfh).map_err(|e| format!("Could not read local header in {}: {e}", zip.display()))?;
        if &lfh[0..4] != b"PK\x03\x04" {
            return Err(format!("Refused {}: invalid local file header for {name:?}", zip.display()));
        }
        let l_name_len = zip_u16(&lfh[26..28]) as usize;
        let l_extra_len = zip_u16(&lfh[28..30]) as usize;
        if l_name_len != name_len {
            return Err(format!("Refused {}: ZIP header mismatch for {name:?}", zip.display()));
        }
        let mut l_name = vec![0u8; l_name_len];
        f.read_exact(&mut l_name).map_err(|e| format!("Could not read local entry name in {}: {e}", zip.display()))?;
        if l_name.as_slice() != raw_name {
            return Err(format!("Refused {}: ZIP local/central header filename mismatch for {name:?}", zip.display()));
        }

        if (ver_made >> 8) == 3 {
            let ftype = (ext_attr >> 16) & 0o170000;
            match ftype {
                0 | 0o100000 | 0o040000 => {}
                0o120000 => {
                    if method != 0 || comp_size != uncomp_size || uncomp_size == 0 || uncomp_size > 255 {
                        return Err(format!("Refused {}: unsafe or compressed symbolic link {name:?}", zip.display()));
                    }
                    f.seek(SeekFrom::Current(l_extra_len as i64))
                        .map_err(|e| format!("Could not seek symlink data in {}: {e}", zip.display()))?;
                    let mut target_bytes = vec![0u8; uncomp_size as usize];
                    f.read_exact(&mut target_bytes)
                        .map_err(|e| format!("Could not read symlink target for {name:?}: {e}"))?;
                    let target_str = std::str::from_utf8(&target_bytes)
                        .map_err(|_| format!("Refused {}: non-UTF8 symlink target for {name:?}", zip.display()))?;
                    check_sibling_symlink(Path::new(&name), Path::new(target_str))?;
                    let norm_sym = name.replace('\\', "/").trim_end_matches('/').to_string();
                    symlink_prefixes.push(norm_sym);
                }
                _ => {
                    return Err(format!("Refused {}: unsupported special file entry {name:?}", zip.display()));
                }
            }
        }

        entries.push(name);
        pos = next_pos;
    }

    if !symlink_prefixes.is_empty() {
        for e in &entries {
            let norm = e.replace('\\', "/");
            if symlink_prefixes.iter().any(|sym| norm.starts_with(sym) && norm[sym.len()..].starts_with('/')) {
                return Err(format!("Refused {}: archive extracts through symlink directory {norm:?}", zip.display()));
            }
        }
    }

    Ok(entries)
}

fn check_extracted_size(root: &Path, max_bytes: u64) -> Result<(), String> {
    let mut total: u64 = 0;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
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
                total = total
                    .checked_add(meta.len())
                    .filter(|&t| t <= max_bytes)
                    .ok_or_else(|| format!("Extracted archive exceeded {} MiB safety limit", max_bytes >> 20))?;
            }
        }
    }
    Ok(())
}

fn list_zip_entries(_cmake: &Path, _path_env: &OsStr, zip: &Path, max_file_bytes: u64) -> Result<Vec<String>, String> {
    inspect_zip_archive(zip, max_file_bytes, MAX_ZIP_ENTRIES, MAX_ZIP_UNCOMPRESSED_BYTES)
}

fn extract_zip_all(
    cmake: &Path,
    path_env: &OsStr,
    zip: &Path,
    dest: &Path,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<(), String> {
    cancelled_err(cancel)?;
    let zip_abs = std::fs::canonicalize(zip).map_err(|e| format!("Could not resolve {}: {e}", zip.display()))?;
    std::fs::create_dir_all(dest).map_err(|e| format!("Could not create {}: {e}", dest.display()))?;
    let mut cmd = std::process::Command::new(cmake);
    cmd.args(["-E", "tar", "xf"]).arg(&zip_abs).current_dir(dest).env("PATH", path_env);
    let (code, out) = run_helper_cancellable(&mut cmd, None, Duration::from_secs(120), Some(cancel))
        .map_err(|e| format!("Could not extract {}: {e}", zip.display()))?;
    cancelled_err(cancel)?;
    if code != Some(0) {
        return Err(format!("Failed to unpack {}:\n{}", zip.display(), out.trim()));
    }
    validate_safe_tree(dest)?;
    normalize_tree_permissions(dest);
    check_extracted_size(dest, MAX_ZIP_UNCOMPRESSED_BYTES)
}

fn extract_zip_entry(
    cmake: &Path,
    path_env: &OsStr,
    zip: &Path,
    entry: &str,
    dest: &Path,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<PathBuf, String> {
    cancelled_err(cancel)?;
    if is_unsafe_archive_entry(entry) {
        return Err(format!("Refused {}: unsafe archive entry {entry:?}", zip.display()));
    }
    let zip_abs = std::fs::canonicalize(zip).map_err(|e| format!("Could not resolve {}: {e}", zip.display()))?;
    std::fs::create_dir_all(dest).map_err(|e| format!("Could not create {}: {e}", dest.display()))?;
    let mut cmd = std::process::Command::new(cmake);
    cmd.args(["-E", "tar", "xf"]).arg(&zip_abs).arg("--").arg(entry).current_dir(dest).env("PATH", path_env);
    let (code, out) = run_helper_cancellable(&mut cmd, None, Duration::from_secs(120), Some(cancel))
        .map_err(|e| format!("Could not extract {entry} from {}: {e}", zip.display()))?;
    cancelled_err(cancel)?;
    if code != Some(0) {
        return Err(format!("Failed to unpack {entry} from {}:\n{}", zip.display(), out.trim()));
    }
    validate_safe_tree(dest)?;
    normalize_tree_permissions(dest);
    check_extracted_size(dest, MAX_INNER_ZIP_BYTES)?;
    let extracted = entry
        .trim_end_matches('/')
        .split(['/', '\\'])
        .filter(|s| !s.is_empty())
        .fold(dest.to_path_buf(), |acc, s| acc.join(s));
    if !extracted.is_file() {
        return Err(format!("Extracted archive did not produce {}", extracted.display()));
    }
    Ok(extracted)
}

fn install_simplecli_from_staged(staged_root: &Path, sdk_dir: &Path) -> Result<(), String> {
    validate_safe_tree(staged_root)?;
    validate_simplecli(staged_root)?;
    let new_dir = sdk_dir.join(".new");
    let target = sdk_dir.join("SimpleCli");
    let _ = remove_dir_all_force(&new_dir);
    std::fs::create_dir_all(&new_dir).map_err(|e| format!("Could not create {}: {e}", new_dir.display()))?;
    copy_dir_safe(&staged_root.join("app"), &new_dir.join("app"))?;
    copy_dir_safe(&staged_root.join("external").join("crsdk"), &new_dir.join("external").join("crsdk"))?;
    normalize_tree_permissions(&new_dir);
    validate_simplecli(&new_dir)?;
    if target.exists() || target.symlink_metadata().is_ok() {
        remove_dir_all_force(&target).map_err(|e| format!("Could not replace existing SDK at {}: {e}", target.display()))?;
    }
    std::fs::rename(&new_dir, &target).map_err(|e| format!("Could not finalize SDK at {}: {e}", target.display()))?;
    Ok(())
}

fn stage_sdk_zip(
    cmake: &Path,
    path_env: &OsStr,
    zip: &Path,
    sdk_dir: &Path,
    prog: &Arc<Mutex<SdkBuildProgress>>,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<(), String> {
    cancelled_err(cancel)?;
    push_log(prog, Some("Inspecting Sony SDK archive…"), &format!("Inspecting {}", zip.display()));
    let entries = list_zip_entries(cmake, path_env, zip, MAX_ZIP_FILE_BYTES)?;
    let stage = sdk_dir.join(".stage");
    let _ = remove_dir_all_force(&stage);
    std::fs::create_dir_all(&stage).map_err(|e| format!("Could not create {}: {e}", stage.display()))?;

    let res = (|| -> Result<(), String> {
        let inner_dir = stage.join("inner");
        match classify_archive_entries(&entries) {
            ArchiveKind::OuterWithSimpleCli(entry) => {
                push_log(prog, Some("Unpacking SimpleCli.zip from Sony SDK…"), &format!("Extracting {entry}…"));
                let outer_dir = stage.join("outer");
                let inner_zip = extract_zip_entry(cmake, path_env, zip, &entry, &outer_dir, cancel)?;
                let _ = list_zip_entries(cmake, path_env, &inner_zip, MAX_INNER_ZIP_BYTES)?;
                push_log(prog, Some("Unpacking Sony SDK headers & libraries…"), "Extracting SimpleCli/app and external/crsdk…");
                extract_zip_all(cmake, path_env, &inner_zip, &inner_dir, cancel)?;
            }
            ArchiveKind::DirectSimpleCli => {
                push_log(prog, Some("Unpacking Sony SDK headers & libraries…"), &format!("Extracting {}…", zip.display()));
                extract_zip_all(cmake, path_env, zip, &inner_dir, cancel)?;
            }
            ArchiveKind::ApiReferenceOnly => {
                return Err(format!(
                    "{} is Sony's API Reference documentation zip only. Select Sony's Camera Remote SDK download (CrSDK_v..._{}.zip) or SimpleCli.zip inside it.",
                    zip.file_name().unwrap_or_default().to_string_lossy(),
                    host_sdk_os().unwrap_or("OS")
                ));
            }
            ArchiveKind::Unknown => {
                return Err(format!(
                    "{} does not look like Sony's Camera Remote SDK download (no SimpleCli.zip or app/CRSDK/CameraRemote_SDK.h found).",
                    zip.file_name().unwrap_or_default().to_string_lossy()
                ));
            }
        }
        cancelled_err(cancel)?;
        let simple_root = locate_simplecli_root(&inner_dir)
            .ok_or_else(|| "Unpacked SDK archive did not contain SimpleCli/app/CRSDK/CameraRemote_SDK.h and external/crsdk.".to_string())?;
        install_simplecli_from_staged(&simple_root, sdk_dir)
    })();

    let _ = remove_dir_all_force(&stage);
    let _ = remove_dir_all_force(&sdk_dir.join(".new"));
    res
}

fn is_zip_filename(name: &str) -> bool {
    Path::new(name).extension().is_some_and(|e| e.eq_ignore_ascii_case("zip"))
}

pub(crate) fn find_folder_archive(folder: &Path) -> Option<PathBuf> {
    let direct_simple = folder.join("SimpleCli.zip");
    if direct_simple.is_file() {
        return Some(direct_simple);
    }
    let mut sdk_zips = Vec::new();
    let mut sdk_subdirs = Vec::new();
    let mut other_zips = Vec::new();
    let mut other_subdirs = Vec::new();
    if let Ok(rd) = std::fs::read_dir(folder) {
        for entry in rd.flatten() {
            let p = entry.path();
            if std::fs::symlink_metadata(&p).is_ok_and(|m| m.file_type().is_symlink()) {
                continue;
            }
            if p.is_file() {
                let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                let lower = name.to_ascii_lowercase();
                if is_zip_filename(&name) && !lower.starts_with("crsdk_api_reference") {
                    if lower.starts_with("crsdk_") {
                        sdk_zips.push(p);
                    } else {
                        other_zips.push(p);
                    }
                }
            } else if p.is_dir() {
                let name = p.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
                let sub = p.join("SimpleCli.zip");
                if sub.is_file() {
                    if name.starts_with("crsdk_") {
                        sdk_subdirs.push(sub);
                    } else {
                        other_subdirs.push(sub);
                    }
                }
            }
        }
    }
    if sdk_zips.len() == 1 {
        return sdk_zips.pop();
    }
    if sdk_subdirs.len() == 1 {
        return sdk_subdirs.pop();
    }
    if sdk_zips.is_empty() && sdk_subdirs.is_empty() {
        if other_zips.len() == 1 {
            return other_zips.pop();
        }
        if other_subdirs.len() == 1 {
            return other_subdirs.pop();
        }
    }
    None
}

fn stage_sdk_folder(
    cmake: &Path,
    path_env: &OsStr,
    folder: &Path,
    sdk_dir: &Path,
    prog: &Arc<Mutex<SdkBuildProgress>>,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<(), String> {
    cancelled_err(cancel)?;
    if !folder.is_dir() {
        return Err(format!("Selected folder does not exist: {}", folder.display()));
    }
    if let Some(simple_root) = locate_simplecli_root(folder) {
        push_log(prog, Some("Checking & copying unpacked Sony SDK…"), &format!("Using SDK folder {}", simple_root.display()));
        let res = install_simplecli_from_staged(&simple_root, sdk_dir);
        let _ = remove_dir_all_force(&sdk_dir.join(".new"));
        return res;
    }
    if let Some(zip) = find_folder_archive(folder) {
        return stage_sdk_zip(cmake, path_env, &zip, sdk_dir, prog, cancel);
    }
    Err(format!(
        "Could not find SimpleCli.zip or an unpacked SimpleCli folder (app/CRSDK/CameraRemote_SDK.h + external/crsdk) inside {}.",
        folder.display()
    ))
}

fn write_embedded_sources(base: &Path) -> Result<(), String> {
    for (rel, content) in EMBEDDED_PROBE_SOURCES {
        let path = rel.split('/').fold(base.to_path_buf(), |acc, s| acc.join(s));
        if let Some(parent) = path.parent() {
            private_dir(parent).map_err(|e| format!("Could not create {}: {e}", parent.display()))?;
        }
        std::fs::write(&path, content).map_err(|e| format!("Could not write {}: {e}", path.display()))?;
    }
    Ok(())
}

fn stale_cmake_cache(build_dir: &Path, probe_src: &Path) -> bool {
    let cache = build_dir.join("CMakeCache.txt");
    let Ok(text) = std::fs::read_to_string(&cache) else { return false };
    let want = probe_src.to_string_lossy().replace('\\', "/");
    !text.lines().any(|l| {
        l.starts_with("CMAKE_HOME_DIRECTORY:") && l.replace('\\', "/").ends_with(&want)
    })
}

fn locate_built_probe_in(build_dir: &Path) -> Option<PathBuf> {
    let exe = probe_exe_filename();
    let tries = if cfg!(windows) {
        vec![build_dir.join("Release").join(&exe), build_dir.join(&exe)]
    } else {
        vec![build_dir.join(&exe)]
    };
    newest_existing_file(tries)
}

#[cfg(any(target_os = "linux", test))]
fn sha256_hex_file(path: &Path) -> Result<String, String> {
    use std::io::Read as _;
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let compress = |st: &mut [u32; 8], block: &[u8]| {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([block[i * 4], block[i * 4 + 1], block[i * 4 + 2], block[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = *st;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, delta) in st.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(delta);
        }
    };
    let mut f = std::fs::File::open(path).map_err(|e| format!("Could not open {}: {e}", path.display()))?;
    let mut total: u64 = 0;
    let mut buf = Vec::with_capacity(65_536);
    let mut chunk = [0u8; 8192];
    loop {
        let n = f.read(&mut chunk).map_err(|e| format!("Could not read {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > 64 << 20 {
            return Err("Downloaded libxml2 tarball exceeded 64 MiB limit".into());
        }
        buf.extend_from_slice(&chunk[..n]);
        let full = (buf.len() / 64) * 64;
        let mut off = 0;
        while off < full {
            compress(&mut h, &buf[off..off + 64]);
            off += 64;
        }
        buf.drain(..full);
    }
    buf.push(0x80);
    while buf.len() % 64 != 56 {
        buf.push(0);
    }
    buf.extend_from_slice(&(total * 8).to_be_bytes());
    let mut off = 0;
    while off + 64 <= buf.len() {
        compress(&mut h, &buf[off..off + 64]);
        off += 64;
    }
    Ok(h.iter().map(|v| format!("{v:08x}")).collect())
}

#[cfg(target_os = "linux")]
fn linux_system_has_libxml2(dirs: &[PathBuf], path_env: &OsStr) -> bool {
    let sys_dirs = [
        "/lib/x86_64-linux-gnu",
        "/usr/lib/x86_64-linux-gnu",
        "/lib/aarch64-linux-gnu",
        "/usr/lib/aarch64-linux-gnu",
        "/usr/lib64",
        "/usr/lib",
        "/lib",
    ];
    if sys_dirs.iter().any(|d| Path::new(d).join("libxml2.so.2").exists()) {
        return true;
    }
    let ldconfig = find_executable_in(dirs, "ldconfig")
        .or_else(|| [PathBuf::from("/sbin/ldconfig"), PathBuf::from("/usr/sbin/ldconfig")].into_iter().find(|p| p.is_file()));
    if let Some(ld) = ldconfig {
        if let Ok((Some(0), out)) = run_checked(&ld, &["-p"], Some(path_env), Duration::from_secs(10)) {
            if ldconfig_has_libxml2(&out, std::env::consts::ARCH) {
                return true;
            }
        }
    }
    false
}

/// On Linux distributions lacking system `libxml2.so.2`, build minimal SHA-256-verified `libxml2-2.13.9` into `crsdk_dir`.
#[cfg(target_os = "linux")]
fn linux_ensure_libxml2(
    base: &Path,
    crsdk_dir: &Path,
    dirs: &[PathBuf],
    path_env: &OsStr,
    prog: &Arc<Mutex<SdkBuildProgress>>,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<(), String> {
    if crsdk_dir.join("libxml2.so.2").exists() || linux_system_has_libxml2(dirs, path_env) {
        return Ok(());
    }
    let Some(curl) = find_executable_in(dirs, "curl") else { return Ok(()); };
    let Some(tar) = find_executable_in(dirs, "tar") else { return Ok(()); };
    let Some(make) = find_executable_in(dirs, "make") else { return Ok(()); };
    if ["cc", "gcc", "clang"].iter().all(|c| find_executable_in(dirs, c).is_none()) {
        return Ok(());
    }
    cancelled_err(cancel)?;
    push_log(prog, Some("Fetching & building libxml2.so.2…"), &format!("System libxml2.so.2 is absent; fetching {LIBXML2_URL}"));
    let tmp = base.join(".libxml2-build");
    let _ = remove_dir_all_force(&tmp);
    private_dir(&tmp).map_err(|e| format!("Could not create {}: {e}", tmp.display()))?;

    let res = (|| -> Result<(), String> {
        let tgz = tmp.join("libxml2-2.13.9.tar.xz");
        let mut dl = std::process::Command::new(&curl);
        dl.args(["-fsSL", "--proto", "=https", "--tlsv1.2", "-o"]).arg(&tgz).arg(LIBXML2_URL).env("PATH", path_env);
        let (code, out) = run_helper_cancellable(&mut dl, None, Duration::from_secs(120), Some(cancel))
            .map_err(|e| format!("Could not run curl: {e}"))?;
        cancelled_err(cancel)?;
        if code != Some(0) {
            return Err(format!("Failed downloading libxml2:\n{}", out.trim()));
        }
        let got_sha = sha256_hex_file(&tgz)?;
        if got_sha != LIBXML2_SHA256 {
            return Err(format!("libxml2 SHA-256 mismatch: expected {LIBXML2_SHA256}, got {got_sha}"));
        }
        let mut list = std::process::Command::new(&tar);
        list.args(["-tf"]).arg(&tgz).env("PATH", path_env);
        let (lcode, lout) = run_helper_cancellable(&mut list, None, Duration::from_secs(30), Some(cancel))
            .map_err(|e| format!("Could not inspect {}: {e}", tgz.display()))?;
        if lcode != Some(0) {
            return Err(format!("Could not list libxml2 archive:\n{}", lout.trim()));
        }
        if lout.lines().any(is_unsafe_archive_entry) {
            return Err("Refused unsafe path inside libxml2 archive".into());
        }
        let mut ext = std::process::Command::new(&tar);
        ext.args(["-xf"]).arg(&tgz).current_dir(&tmp).env("PATH", path_env);
        let (ecode, eout) = run_helper_cancellable(&mut ext, None, Duration::from_secs(60), Some(cancel))
            .map_err(|e| format!("Could not extract libxml2: {e}"))?;
        if ecode != Some(0) {
            return Err(format!("Failed extracting libxml2:\n{}", eout.trim()));
        }
        let src_dir = tmp.join("libxml2-2.13.9");
        validate_safe_tree(&src_dir)?;
        let prefix = tmp.join("prefix");
        let mut cfg = std::process::Command::new(src_dir.join("configure"));
        cfg.current_dir(&src_dir)
            .env("PATH", path_env)
            .arg(format!("--prefix={}", prefix.display()))
            .args([
                "--without-python",
                "--without-lzma",
                "--without-zlib",
                "--without-iconv",
                "--without-http",
                "--without-ftp",
                "--disable-static",
            ]);
        let (ccode, cout) = run_helper_cancellable(&mut cfg, None, Duration::from_secs(180), Some(cancel))
            .map_err(|e| format!("Could not run libxml2 configure: {e}"))?;
        if ccode != Some(0) {
            return Err(format!("libxml2 configure failed:\n{}", cout.trim()));
        }
        let mut mk = std::process::Command::new(&make);
        mk.current_dir(&src_dir).env("PATH", path_env).args(["-j2", "install"]);
        let (mcode, mout) = run_helper_cancellable(&mut mk, None, Duration::from_secs(240), Some(cancel))
            .map_err(|e| format!("Could not build libxml2: {e}"))?;
        if mcode != Some(0) {
            return Err(format!("libxml2 build failed:\n{}", mout.trim()));
        }
        let built_lib = prefix.join("lib").join("libxml2.so.2.13.9");
        if !built_lib.is_file() {
            return Err(format!("libxml2 build did not produce {}", built_lib.display()));
        }
        let dst_real = crsdk_dir.join("libxml2.so.2.13.9");
        std::fs::copy(&built_lib, &dst_real).map_err(|e| format!("Could not copy {}: {e}", dst_real.display()))?;
        let dst_link = crsdk_dir.join("libxml2.so.2");
        let _ = std::fs::remove_file(&dst_link);
        std::os::unix::fs::symlink("libxml2.so.2.13.9", &dst_link)
            .map_err(|e| format!("Could not symlink {}: {e}", dst_link.display()))?;
        normalize_tree_permissions(crsdk_dir);
        push_log(prog, None, "Built libxml2.so.2 locally into external/crsdk/.");
        Ok(())
    })();

    let _ = remove_dir_all_force(&tmp);
    res
}

fn post_build_note() -> Option<String> {
    if cfg!(target_os = "linux") && !Path::new("/etc/udev/rules.d/60-sony-camera.rules").exists() {
        Some("For USB connections on Linux, ensure your user has Sony USB permissions (udev rule 054c).".into())
    } else if cfg!(windows) {
        Some("For USB connections on Windows, install Sony's Driver.exe (from the Sony SDK download) if Windows does not recognize the camera in PC Remote mode.".into())
    } else {
        None
    }
}

/// Run the full SDK unpack, CMake configure, CMake build, and `camset_probe` smoke-test pipeline.
pub(crate) fn run_sdk_build_sync(config_dir: &Path, source: SdkSource, prog: &Arc<Mutex<SdkBuildProgress>>) -> SdkBuildOutcome {
    let dirs = augmented_path_dirs(std::env::var_os("PATH").as_deref());
    let path_env = std::env::join_paths(&dirs).unwrap_or_else(|_| std::env::var_os("PATH").unwrap_or_default());
    run_sdk_build_sync_with_tools(config_dir, source, prog, &dirs, &path_env)
}

fn run_sdk_build_sync_with_tools(
    config_dir: &Path,
    source: SdkSource,
    prog: &Arc<Mutex<SdkBuildProgress>>,
    dirs: &[PathBuf],
    path_env: &OsStr,
) -> SdkBuildOutcome {
    let cancel = prog
        .lock()
        .map(|p| p.cancel.clone())
        .unwrap_or_else(|_| Arc::new(std::sync::atomic::AtomicBool::new(false)));

    let Some(cmake) = find_executable_in(dirs, "cmake") else {
        return SdkBuildOutcome::Err("CMake was not found. Install CMake and click Re-check before building.".into());
    };

    let base = managed_camera_link_dir(config_dir);
    let sdk_dir = base.join("sdk");
    let probe_src = base.join("probe");
    let build_dir = probe_src.join("build");

    if let Err(e) = private_dir(&base).and_then(|()| private_dir(&sdk_dir)) {
        return SdkBuildOutcome::Err(format!("Could not create {}: {e}", sdk_dir.display()));
    }

    let sdk_res = match &source {
        SdkSource::Zip(zip) => stage_sdk_zip(&cmake, path_env, zip, &sdk_dir, prog, &cancel),
        SdkSource::Folder(dir) => stage_sdk_folder(&cmake, path_env, dir, &sdk_dir, prog, &cancel),
        SdkSource::ExistingSdk => {
            push_log(prog, Some("Checking installed Sony SDK…"), &format!("Validating {}", sdk_dir.join("SimpleCli").display()));
            validate_simplecli(&sdk_dir.join("SimpleCli"))
        }
    };
    if let Err(msg) = sdk_res {
        push_log(prog, Some("Failed"), &msg);
        return SdkBuildOutcome::Err(msg);
    }

    #[cfg(target_os = "linux")]
    if let Err(msg) = linux_ensure_libxml2(
        &base,
        &sdk_dir.join("SimpleCli").join("external").join("crsdk"),
        dirs,
        path_env,
        prog,
        &cancel,
    ) {
        push_log(prog, Some("Warning"), &format!("Continuing without bundled libxml2.so.2 build ({msg})"));
    }

    if let Err(msg) = cancelled_err(&cancel) {
        push_log(prog, Some("Cancelled"), &msg);
        return SdkBuildOutcome::Err(msg);
    }

    push_log(prog, Some("Preparing probe C++ source files…"), &format!("Writing camset_probe sources into {}", base.display()));
    if let Err(msg) = write_embedded_sources(&base) {
        push_log(prog, Some("Failed"), &msg);
        return SdkBuildOutcome::Err(msg);
    }

    if stale_cmake_cache(&build_dir, &probe_src) {
        push_log(prog, None, "Clearing stale CMake cache…");
        let _ = remove_dir_all_force(&build_dir);
    }

    push_log(prog, Some("Configuring build with CMake…"), "Running cmake -S probe -B probe/build…");
    let mut cfg = std::process::Command::new(&cmake);
    cfg.arg("-S").arg(&probe_src).arg("-B").arg(&build_dir).env("PATH", path_env);
    if cfg!(windows) {
        cfg.env("VSLANG", "1033");
        if find_executable_in(dirs, "cl").is_none() {
            cfg.env_remove("CMAKE_GENERATOR")
                .env_remove("CMAKE_GENERATOR_PLATFORM")
                .env_remove("CMAKE_GENERATOR_TOOLSET");
            if let Some(vs_gen) = windows_vs_cmake_generator() {
                cfg.args(["-G", vs_gen]);
            }
            cfg.args(["-A", "x64"]);
        }
    } else if cfg!(target_os = "macos") {
        let mac_arch = if std::env::consts::ARCH == "aarch64" { "arm64" } else { "x86_64" };
        cfg.arg(format!("-DCMAKE_OSX_ARCHITECTURES={mac_arch}"));
    }
    match run_helper_cancellable(&mut cfg, None, Duration::from_secs(300), Some(&cancel)) {
        Ok((Some(0), out)) => push_log(prog, None, &out),
        Ok((code, out)) => {
            let _ = remove_dir_all_force(&build_dir);
            push_log(prog, Some("Configure failed"), &out);
            return SdkBuildOutcome::Err(format!(
                "CMake configuration failed (exit {code:?}). Check the build log below for missing compiler or SDK details."
            ));
        }
        Err(e) => {
            let _ = remove_dir_all_force(&build_dir);
            let msg = format!("Could not start CMake configure: {e}");
            push_log(prog, Some("Configure failed"), &msg);
            return SdkBuildOutcome::Err(msg);
        }
    }

    if let Err(msg) = cancelled_err(&cancel) {
        push_log(prog, Some("Cancelled"), &msg);
        return SdkBuildOutcome::Err(msg);
    }

    push_log(prog, Some("Compiling camset_probe (usually 1–3 minutes)…"), "Running cmake --build probe/build --config Release --clean-first…");
    let mut build = std::process::Command::new(&cmake);
    build.args(["--build"]).arg(&build_dir).args(["--config", "Release", "--clean-first"]).env("PATH", path_env);
    if cfg!(windows) {
        build.env("VSLANG", "1033");
    }
    match run_helper_cancellable(&mut build, None, Duration::from_secs(600), Some(&cancel)) {
        Ok((Some(0), out)) => push_log(prog, None, &out),
        Ok((code, out)) => {
            let crsdk_hint = shown_path(&sdk_dir.join("SimpleCli").join("external").join("crsdk"));
            let hint = if cfg!(target_os = "linux") && out.contains("libxml2.so.2") {
                format!(" Missing libxml2.so.2 — install libxml2 or place libxml2.so.2 inside {crsdk_hint}.")
            } else {
                String::new()
            };
            push_log(prog, Some("Build failed"), &out);
            return SdkBuildOutcome::Err(format!(
                "Building camset_probe failed (exit {code:?}).{hint} Check the build log below for compiler or linker errors."
            ));
        }
        Err(e) => {
            let msg = format!("Could not start CMake build: {e}");
            push_log(prog, Some("Build failed"), &msg);
            return SdkBuildOutcome::Err(msg);
        }
    }

    let Some(built_exe) = locate_built_probe_in(&build_dir) else {
        let msg = format!("Build succeeded cleanly, but no executable was found inside {}", build_dir.display());
        push_log(prog, Some("Verification failed"), &msg);
        return SdkBuildOutcome::Err(msg);
    };

    let sdk_os = host_sdk_os().unwrap_or("");
    let cr_core = cr_core_name_for(sdk_os).unwrap_or("");
    if !cr_core.is_empty() && !built_exe.parent().is_some_and(|d| d.join(cr_core).is_file()) {
        let msg = format!("Built {}, but Sony SDK library {cr_core} was not copied beside it.", built_exe.display());
        push_log(prog, Some("Verification failed"), &msg);
        return SdkBuildOutcome::Err(msg);
    }

    push_log(prog, Some("Verifying built executable…"), &format!("Running {} smoke test…", built_exe.display()));
    let mut smoke = std::process::Command::new(&built_exe);
    if let Some(dir) = built_exe.parent() {
        smoke.current_dir(dir);
    }
    match run_helper_cancellable(&mut smoke, None, Duration::from_secs(15), Some(&cancel)) {
        Ok((Some(2), out)) if out.contains("camset_probe") => {
            push_log(prog, Some("Done"), &format!("Smoke test OK:\n{}", out.trim()));
            SdkBuildOutcome::Ok { probe_path: built_exe, note: post_build_note() }
        }
        Ok((code, out)) => {
            let crsdk_hint = shown_path(&sdk_dir.join("SimpleCli").join("external").join("crsdk"));
            let hint = if cfg!(target_os = "linux") && out.contains("libxml2.so.2") {
                format!(" Missing libxml2.so.2 on this system — install libxml2 or place libxml2.so.2 in {crsdk_hint}.")
            } else {
                String::new()
            };
            push_log(prog, Some("Smoke test failed"), &out);
            SdkBuildOutcome::Err(format!(
                "Built {}, but running it failed its verification check (exit {code:?}).{hint} See build log below.",
                built_exe.display()
            ))
        }
        Err(e) => {
            let msg = format!("Built {}, but could not start it: {e}", built_exe.display());
            push_log(prog, Some("Smoke test failed"), &msg);
            SdkBuildOutcome::Err(msg)
        }
    }
}

impl App {
    /// Open the in-app Sony SDK setup window and trigger an initial build-tools check if needed.
    pub(crate) fn open_sdk_setup(&mut self) {
        self.show_sdk_setup = true;
        self.sdk_setup.fs_cache = None;
        if self.sdk_setup.tools.is_none() && self.sdk_setup.checking_tools.is_none() {
            self.start_sdk_tool_check();
        }
    }

    pub(crate) fn start_sdk_tool_check(&mut self) {
        if self.sdk_setup.checking_tools.is_some() {
            return;
        }
        let slot: Arc<Mutex<Option<SdkToolStatus>>> = Arc::new(Mutex::new(None));
        let out = slot.clone();
        let wake_ctx = self.egui_ctx.clone();
        self.sdk_setup.checking_tools = Some(slot);
        std::thread::spawn(move || {
            let status = check_build_tools();
            if let Ok(mut g) = out.lock() {
                *g = Some(status);
            }
            if let Some(ctx) = wake_ctx {
                ctx.request_repaint();
            }
        });
    }

    pub(crate) fn start_sdk_build(&mut self, source: SdkSource) {
        if self.sdk_setup.building.is_some() {
            return;
        }
        self.sdk_setup.last_outcome = None;
        self.sdk_setup.last_log.clear();
        self.sdk_setup.live_log_cache = (0, String::new());
        self.sdk_setup.fs_cache = None;
        let prog = Arc::new(Mutex::new(SdkBuildProgress {
            stage: "Starting setup…".into(),
            log: String::new(),
            started: Instant::now(),
            cancel: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            done: None,
        }));
        let worker = prog.clone();
        let config_dir = camset_editor::schema::config_dir();
        let wake_ctx = self.egui_ctx.clone();
        self.sdk_setup.building = Some(prog);
        std::thread::spawn(move || {
            let outcome = run_sdk_build_sync(&config_dir, source, &worker);
            if let Ok(mut p) = worker.lock() {
                p.done = Some(outcome);
            }
            if let Some(ctx) = wake_ctx {
                ctx.request_repaint();
            }
        });
    }

    pub(crate) fn poll_sdk_setup(&mut self) {
        if let Some(slot) = &self.sdk_setup.checking_tools {
            if let Some(res) = slot.lock().ok().and_then(|mut g| g.take()) {
                self.sdk_setup.tools = Some(res);
                self.sdk_setup.checking_tools = None;
            }
        }
        if let Some(prog) = &self.sdk_setup.building {
            let finished = prog.lock().ok().and_then(|mut p| {
                p.done.take().map(|out| (out, std::mem::take(&mut p.log)))
            });
            if let Some((outcome, log)) = finished {
                self.sdk_setup.building = None;
                self.sdk_setup.last_log = log;
                self.sdk_setup.live_log_cache = (0, String::new());
                self.sdk_setup.fs_cache = None;
                *self.link_fs_cache.borrow_mut() = None;
                if let SdkBuildOutcome::Ok { ref probe_path, .. } = outcome {
                    self.helper_seen.set(None);
                    let mut save = false;
                    if self.prefs.probe_path.as_ref().is_some_and(|p| !Path::new(p).is_file()) {
                        self.prefs.probe_path = None;
                        save = true;
                    }
                    if self.probe_path().as_ref() != Some(probe_path) {
                        self.prefs.probe_path = Some(probe_path.display().to_string());
                        save = true;
                    }
                    if save {
                        self.prefs.save();
                    }
                    self.status = format!("Camera link ready: {}", shown_path(probe_path));
                }
                self.sdk_setup.last_outcome = Some(outcome);
            }
        }
    }

    /// Floating window walking standalone users through verifying tools, supplying Sony's SDK zip, and building `camset_probe`.
    pub(crate) fn sdk_setup_window(&mut self, ctx: &egui::Context) {
        if !self.show_sdk_setup {
            return;
        }
        let mut shown = true;
        let mut recheck = false;
        let mut pick_zip = false;
        let mut pick_folder = false;
        let mut rebuild_existing = false;
        let mut copy_text: Option<String> = None;
        let mut cancel_build = false;
        let mut done_connect = false;

        let want_os = host_sdk_os().unwrap_or("OS");
        let building_snap = self.sdk_setup.building.as_ref().and_then(|b| {
            b.lock().ok().map(|p| {
                if p.log.len() != self.sdk_setup.live_log_cache.0 {
                    self.sdk_setup.live_log_cache = (p.log.len(), p.log.clone());
                }
                (p.stage.clone(), p.started.elapsed().as_secs(), p.cancel.load(std::sync::atomic::Ordering::Relaxed))
            })
        });
        let checking = self.sdk_setup.checking_tools.is_some();
        let tools = self.sdk_setup.tools.clone();
        let tools_ready = tools.as_ref().is_some_and(|t| t.ready);
        let (sdk_cached, probe_outdated) = if cfg!(test) {
            (false, false)
        } else if let Some((at, ready, outdated)) = self.sdk_setup.fs_cache {
            if at.elapsed() < Duration::from_secs(2) {
                (ready, outdated)
            } else {
                let cfg_dir = camset_editor::schema::config_dir();
                let ready = managed_sdk_ready(&cfg_dir);
                let outdated = ready && managed_probe_outdated(&cfg_dir);
                self.sdk_setup.fs_cache = Some((Instant::now(), ready, outdated));
                (ready, outdated)
            }
        } else {
            let cfg_dir = camset_editor::schema::config_dir();
            let ready = managed_sdk_ready(&cfg_dir);
            let outdated = ready && managed_probe_outdated(&cfg_dir);
            self.sdk_setup.fs_cache = Some((Instant::now(), ready, outdated));
            (ready, outdated)
        };
        let managed_root = shown_path(&managed_camera_link_dir(&camset_editor::schema::config_dir()));

        egui::Window::new("Set up camera link").open(&mut shown).resizable(true).default_width(580.0).show(ctx, |ui| {
            ui.add(egui::Label::new(
                RichText::new("Build camset_probe locally on this computer using Sony's free Camera Remote SDK. Nothing of Sony's SDK is bundled with Camset Editor; the unpacked SDK and built helper stay in your local Camset settings folder.")
                    .small()
                    .color(tone::weak(ui.visuals())),
            ).wrap());
            ui.add_space(6.0);

            Self::settings_card(ui, "1. Build tools", |ui| {
                ui.horizontal(|ui| {
                    if ui.add_enabled(!checking && building_snap.is_none(), egui::Button::new("Re-check")).clicked() {
                        recheck = true;
                    }
                    if checking {
                        busy_spinner(ui);
                        ui.label(RichText::new("Checking CMake and C++ compiler…").small().color(tone::weak(ui.visuals())));
                    }
                });
                if let Some(ts) = &tools {
                    ui.add_space(4.0);
                    for tool in [&ts.cmake, &ts.compiler] {
                        let color = if tool.ok { tone::ok(ui.visuals()) } else { tone::caution(ui.visuals()) };
                        let mark = if tool.ok { "✔" } else { "⚠" };
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(format!("{mark} {}:", tool.name)).color(color).strong());
                            ui.label(&tool.detail);
                        });
                        if let Some(cmd) = &tool.hint_cmd {
                            ui.horizontal_wrapped(|ui| {
                                ui.add_space(16.0);
                                ui.label(RichText::new(cmd).monospace().small());
                                if ui.small_button("Copy").on_hover_text("Copy command").clicked() {
                                    copy_text = Some(cmd.clone());
                                }
                            });
                        }
                        if let Some(url) = tool.hint_url {
                            ui.horizontal(|ui| {
                                ui.add_space(16.0);
                                ui.hyperlink_to("CMake download page", url);
                            });
                        }
                    }
                    if let Some(note) = &ts.extra_note {
                        ui.add_space(4.0);
                        ui.add(egui::Label::new(RichText::new(note).small().color(tone::caution(ui.visuals()))).wrap());
                    }
                }
            });

            Self::settings_card(ui, "2. Download Sony's Camera Remote SDK", |ui| {
                ui.add(egui::Label::new(format!(
                    "Download the free Sony Camera Remote SDK for {want_os} (named CrSDK_v..._{want_os}.zip) under Sony's SDK agreement:"
                )).wrap());
                ui.hyperlink_to("Sony's Camera Remote SDK page", SONY_SDK_URL);
                if cfg!(target_os = "macos") {
                    ui.add(egui::Label::new(
                        RichText::new("Safari often unzips downloads automatically into a folder: either select that unzipped folder (or SimpleCli.zip inside it) below.")
                            .small()
                            .color(tone::weak(ui.visuals())),
                    ).wrap());
                }
            });

            Self::settings_card(ui, "3. Build camset_probe", |ui| {
                ui.label(RichText::new(format!("Builds into: {managed_root}")).small().color(tone::weak(ui.visuals())));
                if probe_outdated {
                    ui.add_space(4.0);
                    ui.add(egui::Label::new(
                        RichText::new("⚠ This version of Camset Editor includes an updated camera link helper. Click 'Rebuild with installed SDK' to update it.")
                            .color(tone::caution(ui.visuals())),
                    ).wrap());
                }
                ui.add_space(4.0);
                let can_build = tools_ready && building_snap.is_none();
                let why = if building_snap.is_some() {
                    "Build already running"
                } else if !tools_ready {
                    "Install CMake and a C++ compiler first (step 1), then click Re-check"
                } else {
                    ""
                };
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(can_build, egui::Button::new("Select Sony SDK zip & build…"))
                        .on_disabled_hover_text(why)
                        .clicked()
                    {
                        pick_zip = true;
                    }
                    if ui.add_enabled(can_build, egui::Button::new("Select unpacked SDK folder & build…"))
                        .on_disabled_hover_text(why)
                        .clicked()
                    {
                        pick_folder = true;
                    }
                    if sdk_cached
                        && ui.add_enabled(can_build, egui::Button::new("Rebuild with installed SDK"))
                            .on_disabled_hover_text(why)
                            .clicked()
                    {
                        rebuild_existing = true;
                    }
                });

                if let Some((stage, secs, cancelling)) = &building_snap {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        busy_spinner(ui);
                        ui.label(RichText::new(format!("{stage} ({secs} s)")).strong());
                        if !*cancelling && ui.small_button("Cancel").clicked() {
                            cancel_build = true;
                        }
                    });
                }

                if let Some(outcome) = &self.sdk_setup.last_outcome {
                    ui.add_space(6.0);
                    match outcome {
                        SdkBuildOutcome::Ok { probe_path, note } => {
                            let ok_c = tone::ok(ui.visuals());
                            egui::Frame::new()
                                .corner_radius(4.0)
                                .inner_margin(egui::Margin::same(8))
                                .fill(tone::raised(ui.visuals()))
                                .stroke(egui::Stroke::new(1.0_f32, ok_c.gamma_multiply(0.5)))
                                .show(ui, |ui| {
                                    ui.label(RichText::new("✔ Camera link program built and verified").color(ok_c).strong());
                                    ui.add(egui::Label::new(RichText::new(shown_path(probe_path)).monospace().small()).wrap());
                                    if let Some(n) = note {
                                        ui.add(egui::Label::new(RichText::new(n).small().color(tone::weak(ui.visuals()))).wrap());
                                    }
                                    ui.add_space(4.0);
                                    if ui.button("Done — connect to camera").clicked() {
                                        done_connect = true;
                                    }
                                });
                        }
                        SdkBuildOutcome::Err(msg) => {
                            let bad_c = tone::bad(ui.visuals());
                            egui::Frame::new()
                                .corner_radius(4.0)
                                .inner_margin(egui::Margin::same(8))
                                .fill(tone::raised(ui.visuals()))
                                .stroke(egui::Stroke::new(1.0_f32, bad_c.gamma_multiply(0.5)))
                                .show(ui, |ui| {
                                    ui.label(RichText::new("✖ Camera link setup did not finish").color(bad_c).strong());
                                    ui.add(egui::Label::new(RichText::new(msg)).wrap());
                                    if !self.sdk_setup.last_log.trim().is_empty() && ui.small_button("Copy build log").clicked() {
                                        copy_text = Some(self.sdk_setup.last_log.clone());
                                    }
                                });
                        }
                    }
                }

                let log_text = if building_snap.is_some() {
                    self.sdk_setup.live_log_cache.1.as_str()
                } else {
                    self.sdk_setup.last_log.as_str()
                };
                if !log_text.trim().is_empty() {
                    ui.add_space(6.0);
                    let open_by_default = matches!(self.sdk_setup.last_outcome, Some(SdkBuildOutcome::Err(_)));
                    egui::CollapsingHeader::new("Build log").default_open(open_by_default).show(ui, |ui| {
                        egui::ScrollArea::vertical().max_height(180.0).stick_to_bottom(true).show(ui, |ui| {
                            ui.add(egui::Label::new(RichText::new(log_text).monospace().small()).wrap());
                        });
                    });
                }
            });
        });

        if !shown {
            self.show_sdk_setup = false;
        }
        if cancel_build {
            if let Some(prog) = &self.sdk_setup.building {
                if let Ok(mut p) = prog.lock() {
                    p.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                    p.stage = "Cancelling…".into();
                }
            }
        }
        if let Some(t) = copy_text {
            ctx.copy_text(t);
            self.status = "Copied to clipboard".into();
        }
        if recheck {
            self.start_sdk_tool_check();
        }
        if pick_zip {
            self.ask_titled(ctx, DialogKind::SdkZip, None, Some("Select Sony Camera Remote SDK zip".into()));
        }
        if pick_folder {
            self.ask_titled(ctx, DialogKind::SdkFolder, None, Some("Select unpacked Sony SDK folder".into()));
        }
        if rebuild_existing {
            self.start_sdk_build(SdkSource::ExistingSdk);
        }
        if done_connect {
            self.show_sdk_setup = false;
            self.show_connect = true;
        }
    }
}

#[cfg(test)]
mod sdk_setup_tests {
    use super::*;

    #[test]
    fn embedded_probe_sources_cover_all_local_includes() {
        assert_eq!(EMBEDDED_PROBE_SOURCES.len(), 13);
        for (rel, content) in EMBEDDED_PROBE_SOURCES {
            assert!(!content.trim().is_empty(), "{rel} embedded empty");
        }
        let cpp = EMBEDDED_PROBE_SOURCES.iter().find(|(r, _)| *r == "probe/camset_probe.cpp").unwrap().1;
        let common_names: Vec<&str> = EMBEDDED_PROBE_SOURCES
            .iter()
            .filter_map(|(r, _)| r.strip_prefix("common/"))
            .collect();
        for inc in ["camera_net.h", "sdk_session.h", "callback_wait.h", "ftp_server_json.h", "never_touch.h", "remote.h", "sdk_values.h", "settings_file.h"] {
            assert!(cpp.contains(&format!("\"{inc}\"")), "expected include {inc}");
            assert!(common_names.contains(&inc), "missing embedded header {inc}");
        }
        assert!(common_names.contains(&"sha256.h"), "missing transitive header sha256.h");
        assert!(common_names.contains(&"sdk_program.cmake"), "missing sdk_program.cmake");
        assert!(common_names.contains(&"macos_deploy.cmake"), "missing macos_deploy.cmake");
    }

    #[test]
    fn archive_entry_safety_rejects_zip_slip() {
        for ok in ["SimpleCli.zip", "CrSDK_v2/SimpleCli.zip", "app/CRSDK/CameraRemote_SDK.h", "external/crsdk/libCr_Core.dylib"] {
            assert!(!is_unsafe_archive_entry(ok), "expected safe: {ok}");
        }
        for bad in ["", "/etc/passwd", r"\Windows\System32\x", r"C:\evil.txt", "../outside", "a/../../outside", "a/..\\b", "nul\0byte", "ctrl\x07byte"] {
            assert!(is_unsafe_archive_entry(bad), "expected unsafe: {bad}");
        }
    }

    #[test]
    fn classify_archive_entries_distinguishes_outer_inner_and_api_ref() {
        assert_eq!(
            classify_archive_entries(&["readme.txt".into(), "SimpleCli.zip".into(), "CrSDK_API_Reference_v2.02.00.zip".into()]),
            ArchiveKind::OuterWithSimpleCli("SimpleCli.zip".into())
        );
        assert_eq!(
            classify_archive_entries(&["CrSDK_v2/SimpleCli.zip".into()]),
            ArchiveKind::OuterWithSimpleCli("CrSDK_v2/SimpleCli.zip".into())
        );
        assert_eq!(
            classify_archive_entries(&["app/CRSDK/CameraRemote_SDK.h".into(), "external/crsdk/libCr_Core.dylib".into()]),
            ArchiveKind::DirectSimpleCli
        );
        assert_eq!(
            classify_archive_entries(&["SimpleCli/app/CRSDK/CameraRemote_SDK.h".into(), "SimpleCli/external/crsdk/Cr_Core.dll".into()]),
            ArchiveKind::DirectSimpleCli
        );
        assert_eq!(
            classify_archive_entries(&["html/".into(), "html/index.html".into(), "html/release_notes/2_02_00.html".into()]),
            ArchiveKind::ApiReferenceOnly
        );
        assert_eq!(classify_archive_entries(&["random/file.txt".into()]), ArchiveKind::Unknown);
    }

    #[test]
    fn cmake_version_parser_checks_minimums() {
        assert_eq!(parse_cmake_version("cmake version 4.5.1\n\nCMake suite..."), Some((4, 5)));
        assert_eq!(parse_cmake_version("cmake version 3.16.3\r\n"), Some((3, 16)));
        assert_eq!(parse_cmake_version("cmake version 3.28.0-rc1\n"), Some((3, 28)));
        assert_eq!(parse_cmake_version("not cmake"), None);
    }

    #[test]
    fn detect_sdk_os_identifies_mac_win_and_linux_elf() {
        let dir = std::env::temp_dir().join(format!("camset_sdk_detect_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let mac = dir.join("mac");
        std::fs::create_dir_all(&mac).unwrap();
        std::fs::write(mac.join("libCr_Core.dylib"), b"").unwrap();
        assert_eq!(detect_crsdk_os(&mac), Some("Mac"));

        let win = dir.join("win");
        std::fs::create_dir_all(&win).unwrap();
        std::fs::write(win.join("Cr_Core.dll"), b"").unwrap();
        assert_eq!(detect_crsdk_os(&win), Some("Win64"));

        let x64 = dir.join("lx64");
        std::fs::create_dir_all(&x64).unwrap();
        let mut elf = [0u8; 20];
        elf[..4].copy_from_slice(b"\x7fELF");
        elf[18..20].copy_from_slice(&62u16.to_le_bytes());
        std::fs::write(x64.join("libCr_Core.so"), elf).unwrap();
        assert_eq!(detect_crsdk_os(&x64), Some("Linux64PC"));

        let arm = dir.join("larm");
        std::fs::create_dir_all(&arm).unwrap();
        elf[18..20].copy_from_slice(&183u16.to_le_bytes());
        std::fs::write(arm.join("libCr_Core.so"), elf).unwrap();
        assert_eq!(detect_crsdk_os(&arm), Some("Linux64ARMv8"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn augmented_path_includes_platform_tool_dirs() {
        let dirs = augmented_path_dirs(Some(OsStr::new(if cfg!(windows) { r"C:\Custom\Bin" } else { "/custom/bin" })));
        assert!(dirs.contains(&PathBuf::from(if cfg!(windows) { r"C:\Custom\Bin" } else { "/custom/bin" })));
        if cfg!(target_os = "macos") {
            assert!(dirs.contains(&PathBuf::from("/opt/homebrew/bin")));
            assert!(dirs.contains(&PathBuf::from("/Applications/CMake.app/Contents/bin")));
        } else if cfg!(windows) {
            assert!(dirs.iter().any(|p| p.to_string_lossy().contains("CMake")));
        } else {
            assert!(dirs.contains(&PathBuf::from("/usr/bin")));
        }
    }

    #[test]
    fn managed_probe_candidates_match_config_dir_layout() {
        let base = Path::new("/tmp/cfg_camset_editor");
        let list = managed_probe_candidates(base);
        let exe = probe_exe_filename();
        assert!(list.iter().any(|p| *p == base.join("camera_link").join("probe").join("build").join(&exe)));
        if cfg!(windows) {
            assert_eq!(list[0], base.join("camera_link").join("probe").join("build").join("Release").join(&exe));
        }
    }

    #[test]
    fn managed_probe_outdated_detects_changed_embedded_sources() {
        let dir = std::env::temp_dir().join(format!("camset_probe_outdated_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let base = managed_camera_link_dir(&dir);
        let probe_bin = base.join("probe").join("build").join(probe_exe_filename());

        // No built managed binary yet -> not flagged as outdated.
        assert!(!managed_probe_outdated(&dir));

        std::fs::create_dir_all(probe_bin.parent().unwrap()).unwrap();
        std::fs::write(&probe_bin, b"stub").unwrap();
        write_embedded_sources(&base).unwrap();
        assert!(!managed_probe_outdated(&dir));

        // Both LF and CRLF line endings match embedded content regardless of host checkout line endings.
        let probe_cpp = base.join("probe").join("camset_probe.cpp");
        let orig = std::fs::read_to_string(&probe_cpp).unwrap();
        let lf = orig.replace("\r\n", "\n");
        let crlf = lf.replace('\n', "\r\n");
        std::fs::write(&probe_cpp, &lf).unwrap();
        assert!(!managed_probe_outdated(&dir));
        std::fs::write(&probe_cpp, &crlf).unwrap();
        assert!(!managed_probe_outdated(&dir));

        // Modified or missing embedded source marks the managed build outdated.
        std::fs::write(&probe_cpp, format!("{orig}\n// stale change\n")).unwrap();
        assert!(managed_probe_outdated(&dir));

        write_embedded_sources(&base).unwrap();
        assert!(!managed_probe_outdated(&dir));
        std::fs::remove_file(base.join("common").join("sdk_session.h")).unwrap();
        assert!(managed_probe_outdated(&dir));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stage_and_validate_sdk_folder_rejects_missing_and_escaping_symlinks() {
        let dir = std::env::temp_dir().join(format!("camset_sdk_stage_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let bad_dir = dir.join("empty_folder");
        std::fs::create_dir_all(&bad_dir).unwrap();
        assert!(locate_simplecli_root(&bad_dir).is_none());

        let fake_sdk = dir.join("fake_sdk");
        std::fs::create_dir_all(fake_sdk.join("app").join("CRSDK")).unwrap();
        std::fs::create_dir_all(fake_sdk.join("external").join("crsdk").join("CrAdapter")).unwrap();
        std::fs::write(fake_sdk.join("app").join("CRSDK").join("CameraRemote_SDK.h"), b"").unwrap();
        std::fs::write(fake_sdk.join("app").join("CrDebugString.cpp"), b"").unwrap();

        let wrong_os = if host_sdk_os() == Some("Mac") { "Cr_Core.dll" } else { "libCr_Core.dylib" };
        std::fs::write(fake_sdk.join("external").join("crsdk").join(wrong_os), b"").unwrap();
        let err = validate_simplecli(&fake_sdk).unwrap_err();
        assert!(err.contains("download for"), "{err}");

        #[cfg(unix)]
        {
            let sym_root = dir.join("sym_test");
            std::fs::create_dir_all(&sym_root).unwrap();
            std::fs::write(sym_root.join("real.so"), b"ok").unwrap();
            std::os::unix::fs::symlink("real.so", sym_root.join("good_link.so")).unwrap();
            assert!(validate_safe_tree(&sym_root).is_ok());

            std::os::unix::fs::symlink("../etc/passwd", sym_root.join("bad_link")).unwrap();
            let link_err = validate_safe_tree(&sym_root).unwrap_err();
            assert!(link_err.contains("unsafe symbolic link"), "{link_err}");
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sdk_setup_window_opens_from_connect_and_closes_on_escape() {
        use eframe::App as _;
        use egui::accesskit::{Action as Ak, ActionRequest, NodeId};
        let mut app = App::new(vec![], Prefs::default());
        app.show_connect = true;

        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        let mut run = |app: &mut App, events: Vec<egui::Event>| {
            let out = ctx.run(egui::RawInput { events, ..Default::default() }, |ctx| app.update(ctx, &mut frame));
            out.platform_output.accesskit_update
                .map(|t| t.nodes.iter().filter_map(|(id, n)| n.label().or(n.value()).map(|l| (*id, n.role(), l.to_string()))).collect::<Vec<_>>())
                .unwrap_or_default()
        };
        let click = |target: NodeId| vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target, data: None })];
        let esc = || vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }];

        let _ = run(&mut app, vec![]);
        let said = run(&mut app, vec![]);
        let setup_btn = said
            .iter()
            .find(|(_, r, l)| *r == egui::accesskit::Role::Button && l.contains("Set up from Sony SDK"))
            .expect("Set up from Sony SDK button in Connect window")
            .0;

        let _ = run(&mut app, click(setup_btn));
        assert!(app.show_sdk_setup, "clicking button opens SDK setup window");

        let said = run(&mut app, vec![]);
        assert!(said.iter().any(|(_, r, l)| *r == egui::accesskit::Role::Button && l == "Select Sony SDK zip & build…"), "{said:?}");
        assert!(said.iter().any(|(_, r, l)| *r == egui::accesskit::Role::Button && l == "Select unpacked SDK folder & build…"), "{said:?}");

        let _ = run(&mut app, esc());
        assert!(!app.show_sdk_setup, "Escape closes SDK setup window");
    }

    fn build_test_zip(entries: &[(&str, &[u8], u32, Option<&str>)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut cd = Vec::new();
        for &(name, body, ext_attr, sym_target) in entries {
            let payload = sym_target.map(|t| t.as_bytes()).unwrap_or(body);
            let lfh_off = out.len() as u32;
            let nb = name.as_bytes();
            out.extend_from_slice(b"PK\x03\x04");
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&[0u8; 8]);
            out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            out.extend_from_slice(&(nb.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(nb);
            out.extend_from_slice(payload);

            cd.extend_from_slice(b"PK\x01\x02");
            cd.extend_from_slice(&((3u16 << 8) | 20u16).to_le_bytes());
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&[0u8; 8]);
            cd.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(nb.len() as u16).to_le_bytes());
            cd.extend_from_slice(&[0u8; 6]);
            cd.extend_from_slice(&[0u8; 2]);
            cd.extend_from_slice(&ext_attr.to_le_bytes());
            cd.extend_from_slice(&lfh_off.to_le_bytes());
            cd.extend_from_slice(nb);
        }
        let cd_off = out.len() as u32;
        let cd_sz = cd.len() as u32;
        out.extend_from_slice(&cd);
        out.extend_from_slice(b"PK\x05\x06");
        out.extend_from_slice(&[0u8; 4]);
        let cnt = entries.len() as u16;
        out.extend_from_slice(&cnt.to_le_bytes());
        out.extend_from_slice(&cnt.to_le_bytes());
        out.extend_from_slice(&cd_sz.to_le_bytes());
        out.extend_from_slice(&cd_off.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn zip_preflight_blocks_disguises_symlinks_lfh_mismatch_and_bombs_while_allowing_sibling_links() {
        let dir = std::env::temp_dir().join(format!("camset_zip_preflight_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        // 1. Disguised non-ZIP payload
        let tar_disguised = dir.join("fake.zip");
        std::fs::write(&tar_disguised, [0u8; 64]).unwrap();
        assert!(inspect_zip_archive(&tar_disguised, 1 << 20, 100, 1 << 20).unwrap_err().contains("not a ZIP"));

        // 2. Escaping symlink
        let esc = dir.join("esc.zip");
        std::fs::write(&esc, build_test_zip(&[("app/bad", b"", 0o120777 << 16, Some("../etc/passwd"))])).unwrap();
        let err_esc = inspect_zip_archive(&esc, 1 << 20, 100, 1 << 20).unwrap_err();
        assert!(err_esc.contains("unsafe symbolic link"), "{err_esc}");

        // 3. Symlink directory prefix poisoning
        let dir_sym = dir.join("dir_sym.zip");
        std::fs::write(
            &dir_sym,
            build_test_zip(&[
                ("sub", b"", 0o120777 << 16, Some("target")),
                ("sub/payload.txt", b"hi", 0o100644 << 16, None),
            ]),
        )
        .unwrap();
        let err_sym = inspect_zip_archive(&dir_sym, 1 << 20, 100, 1 << 20).unwrap_err();
        assert!(err_sym.contains("through symlink directory"), "{err_sym}");

        // 4. LFH vs CD name mismatch
        let mut raw = build_test_zip(&[("good.txt", b"hello", 0o100644 << 16, None)]);
        raw[30..38].copy_from_slice(b"evil.txt");
        let mismatch = dir.join("mismatch.zip");
        std::fs::write(&mismatch, raw).unwrap();
        let err_mis = inspect_zip_archive(&mismatch, 1 << 20, 100, 1 << 20).unwrap_err();
        assert!(err_mis.contains("filename mismatch"), "{err_mis}");

        // 5. Decompressed size budget exceeded
        let bomb = dir.join("bomb.zip");
        std::fs::write(&bomb, build_test_zip(&[("big.bin", &[b'a'; 128], 0o100644 << 16, None)])).unwrap();
        assert!(inspect_zip_archive(&bomb, 1 << 20, 100, 64).unwrap_err().contains("uncompressed size"));

        // 6. Valid sibling shared-library symlink passes
        let good = dir.join("good.zip");
        std::fs::write(
            &good,
            build_test_zip(&[
                ("lib/libCr_Core.so.2.0", b"elf", 0o100755 << 16, None),
                ("lib/libCr_Core.so", b"", 0o120777 << 16, Some("libCr_Core.so.2.0")),
            ]),
        )
        .unwrap();
        let names = inspect_zip_archive(&good, 1 << 20, 100, 1 << 20).expect("sibling symlink allowed");
        assert_eq!(names, vec!["lib/libCr_Core.so.2.0", "lib/libCr_Core.so"]);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn macho_cputypes_folder_priority_and_root_symlink_rejection() {
        let dir = std::env::temp_dir().join(format!("camset_sdk_wave2_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let single = dir.join("arm64.dylib");
        let mut h = [0u8; 16];
        h[0..4].copy_from_slice(&0xfeed_facfu32.to_le_bytes());
        h[4..8].copy_from_slice(&0x0100_000cu32.to_le_bytes());
        std::fs::write(&single, h).unwrap();
        assert_eq!(macho_cputypes(&single), Some(vec![0x0100_000c]));

        let fat = dir.join("universal.dylib");
        let mut fh = vec![0u8; 64];
        fh[0..4].copy_from_slice(&0xcafe_babeu32.to_be_bytes());
        fh[4..8].copy_from_slice(&2u32.to_be_bytes());
        fh[8..12].copy_from_slice(&0x0100_0007u32.to_be_bytes());
        fh[28..32].copy_from_slice(&0x0100_000cu32.to_be_bytes());
        std::fs::write(&fat, fh).unwrap();
        assert_eq!(macho_cputypes(&fat), Some(vec![0x0100_0007, 0x0100_000c]));

        let bad = dir.join("tiny");
        std::fs::write(&bad, b"abc").unwrap();
        assert_eq!(macho_cputypes(&bad), None);

        let arc_dir = dir.join("folder");
        std::fs::create_dir_all(&arc_dir).unwrap();
        std::fs::write(arc_dir.join("aaa_other.zip"), b"PK\x05\x06").unwrap();
        std::fs::write(arc_dir.join("CrSDK_API_Reference_v2.00.zip"), b"PK\x05\x06").unwrap();
        let expected_sdk = arc_dir.join("CrSDK_v2.00_Mac.ZIP");
        std::fs::write(&expected_sdk, b"PK\x05\x06").unwrap();
        assert_eq!(find_folder_archive(&arc_dir), Some(expected_sdk));

        #[cfg(unix)]
        {
            let target = dir.join("real_sdk");
            std::fs::create_dir_all(target.join("app").join("CRSDK")).unwrap();
            std::fs::create_dir_all(target.join("external").join("crsdk")).unwrap();
            std::fs::write(target.join("app").join("CRSDK").join("CameraRemote_SDK.h"), b"").unwrap();
            let sym = dir.join("linked_sdk");
            std::os::unix::fs::symlink(&target, &sym).unwrap();
            assert!(validate_safe_tree(&sym).is_err());
            assert!(locate_simplecli_root(&sym).is_none());
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "requires local Sony SDK under ../kit/sdk and build tools; run explicitly with --ignored"]
    fn local_end_to_end_build_with_sdk_if_present() {
        let sdk_simple = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("kit").join("sdk").join("SimpleCli");
        assert!(sdk_simple.is_dir(), "expected local kit/sdk/SimpleCli at {}", sdk_simple.display());
        let dir = std::env::temp_dir().join(format!("camset_e2e_sdk_build_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let prog = Arc::new(Mutex::new(SdkBuildProgress {
            stage: "Starting…".into(),
            log: String::new(),
            started: Instant::now(),
            cancel: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            done: None,
        }));
        let out = run_sdk_build_sync(&dir, SdkSource::Folder(sdk_simple), &prog);
        let log = prog.lock().unwrap().log.clone();
        match out {
            SdkBuildOutcome::Ok { probe_path, .. } => assert!(probe_path.is_file(), "{log}"),
            SdkBuildOutcome::Err(e) => panic!("end-to-end build failed: {e}\n--- log ---\n{log}"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn vs_cmake_generator_mapping_parses_major_versions() {
        assert_eq!(parse_vs_cmake_generator("17.12.34001\r\n"), Some("Visual Studio 17 2022"));
        assert_eq!(parse_vs_cmake_generator("18.0.1"), Some("Visual Studio 18 2026"));
        assert_eq!(parse_vs_cmake_generator("16.11.2"), Some("Visual Studio 16 2019"));
        assert_eq!(parse_vs_cmake_generator(""), None);
        assert_eq!(parse_vs_cmake_generator("unknown"), None);
    }

    #[test]
    fn poll_sdk_setup_updates_prefs_and_status_on_completion() {
        let dir = std::env::temp_dir().join(format!("camset_poll_sdk_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let fake_probe = dir.join(probe_exe_filename());
        std::fs::write(&fake_probe, b"probe").unwrap();

        let mut app = App::new(vec![], Prefs::default());
        app.sdk_setup.building = Some(Arc::new(Mutex::new(SdkBuildProgress {
            stage: "Verifying…".into(),
            log: "fake build log\n".into(),
            started: Instant::now(),
            cancel: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            done: Some(SdkBuildOutcome::Ok {
                probe_path: fake_probe.clone(),
                note: Some("note".into()),
            }),
        })));
        app.poll_sdk_setup();

        assert!(app.sdk_setup.building.is_none());
        assert_eq!(app.sdk_setup.last_log, "fake build log\n");
        assert_eq!(app.prefs.probe_path.as_deref(), Some(fake_probe.to_string_lossy().as_ref()));
        assert!(app.status.starts_with("Camera link ready:"), "{}", app.status);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn run_sdk_build_pipeline_with_fake_cmake_builds_and_verifies() {
        use std::os::unix::fs::PermissionsExt;

        let dir = std::env::temp_dir().join(format!("camset_fake_sdk_pipeline_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let bin_dir = dir.join("bin");
        let cfg_dir = dir.join("config");
        let sdk_src = dir.join("sdk_src").join("SimpleCli");
        let crsdk = sdk_src.join("external").join("crsdk");
        std::fs::create_dir_all(&bin_dir).unwrap();
        std::fs::create_dir_all(&cfg_dir).unwrap();
        std::fs::create_dir_all(sdk_src.join("app").join("CRSDK")).unwrap();
        std::fs::create_dir_all(crsdk.join("CrAdapter")).unwrap();
        std::fs::write(sdk_src.join("app").join("CRSDK").join("CameraRemote_SDK.h"), b"// header\n").unwrap();
        std::fs::write(sdk_src.join("app").join("CrDebugString.cpp"), b"// debug\n").unwrap();
        if let Some(cr_core) = cr_core_name_for(host_sdk_os().unwrap()) {
            let p = crsdk.join(cr_core);
            if cfg!(target_os = "linux") {
                let mut elf = [0u8; 20];
                elf[..4].copy_from_slice(b"\x7fELF");
                let mach: u16 = if std::env::consts::ARCH == "aarch64" { 183 } else { 62 };
                elf[18..20].copy_from_slice(&mach.to_le_bytes());
                std::fs::write(&p, elf).unwrap();
                std::fs::write(crsdk.join("libxml2.so.2"), b"stub").unwrap();
            } else {
                std::fs::write(&p, b"").unwrap();
            }
        }

        let cr_core_name = cr_core_name_for(host_sdk_os().unwrap()).unwrap();
        let fake_cmake = bin_dir.join("cmake");
        let script = format!(
            r#"#!/bin/sh
set -eu
PATH="/usr/bin:/bin:${{PATH:-}}"
export PATH
if [ "${{1:-}}" = "--version" ]; then
  echo "cmake version 3.28.1"
  exit 0
fi
if [ "${{1:-}}" = "-S" ]; then
  src="$2"
  build="$4"
  test -f "$src/CMakeLists.txt"
  test -f "$src/camset_probe.cpp"
  test -f "$src/../common/ftp_server_json.h"
  mkdir -p "$build"
  printf 'CMAKE_HOME_DIRECTORY:INTERNAL=%s\n' "$src" > "$build/CMakeCache.txt"
  exit 0
fi
if [ "${{1:-}}" = "--build" ]; then
  build="$2"
  mkdir -p "$build"
  : > "$build/{cr_core_name}"
  cat > "$build/camset_probe" <<'PROBE'
#!/bin/sh
echo "usage: camset_probe ..." >&2
exit 2
PROBE
  chmod 755 "$build/camset_probe"
  exit 0
fi
exit 1
"#
        );
        std::fs::write(&fake_cmake, script).unwrap();
        std::fs::set_permissions(&fake_cmake, std::fs::Permissions::from_mode(0o755)).unwrap();

        let prog = Arc::new(Mutex::new(SdkBuildProgress {
            stage: "Starting…".into(),
            log: String::new(),
            started: Instant::now(),
            cancel: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            done: None,
        }));
        let dirs = vec![bin_dir];
        let path_env = std::env::join_paths(&dirs).unwrap();
        let out = run_sdk_build_sync_with_tools(&cfg_dir, SdkSource::Folder(sdk_src), &prog, &dirs, &path_env);
        let log = prog.lock().unwrap().log.clone();
        match out {
            SdkBuildOutcome::Ok { probe_path, .. } => {
                assert!(probe_path.is_file(), "missing fake probe at {}: {log}", probe_path.display());
                assert!(managed_sdk_ready(&cfg_dir));
            }
            SdkBuildOutcome::Err(e) => panic!("fake SDK pipeline failed: {e}\n--- log ---\n{log}"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sha256_hex_file_matches_nist_and_multi_block_vectors() {
        let dir = std::env::temp_dir().join(format!("camset_sdk_sha256_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let empty = dir.join("empty.bin");
        std::fs::write(&empty, b"").unwrap();
        assert_eq!(
            sha256_hex_file(&empty).unwrap(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );

        let abc = dir.join("abc.bin");
        std::fs::write(&abc, b"abc").unwrap();
        assert_eq!(
            sha256_hex_file(&abc).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );

        let large = dir.join("large.bin");
        let bytes = vec![b'a'; 10_000];
        std::fs::write(&large, &bytes).unwrap();
        let expected: String = camset_editor::ftpset::sha256(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(sha256_hex_file(&large).unwrap(), expected);

        assert!(sha256_hex_file(&dir.join("missing.bin")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ldconfig_has_libxml2_matches_arch_and_rejects_mismatches() {
        let out_x64 = "\tlibxml2.so.2 (libc6,x86-64) => /lib/x86_64-linux-gnu/libxml2.so.2\n";
        let out_arm = "\tlibxml2.so.2 (libc6,AArch64) => /lib/aarch64-linux-gnu/libxml2.so.2\n";
        let out_i386 = "\tlibxml2.so.2 (libc6) => /lib/i386-linux-gnu/libxml2.so.2\n";
        let out_other = "\tlibxml2.so.99 (libc6,x86-64) => /lib/x86_64-linux-gnu/libxml2.so.99\n";

        assert!(ldconfig_has_libxml2(out_x64, "x86_64"));
        assert!(!ldconfig_has_libxml2(out_x64, "aarch64"));
        assert!(ldconfig_has_libxml2(out_arm, "aarch64"));
        assert!(!ldconfig_has_libxml2(out_arm, "x86_64"));
        assert!(!ldconfig_has_libxml2(out_i386, "x86_64"));
        assert!(!ldconfig_has_libxml2(out_other, "x86_64"));
        assert!(ldconfig_has_libxml2(out_i386, "riscv64"));
    }

    #[test]
    fn detect_crsdk_os_and_validate_simplecli_reject_wrong_os_and_arch() {
        let dir = std::env::temp_dir().join(format!("camset_sdk_arch_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let elf_hdr = |machine: u16| -> [u8; 20] {
            let mut buf = [0u8; 20];
            buf[..4].copy_from_slice(b"\x7fELF");
            buf[18..20].copy_from_slice(&machine.to_le_bytes());
            buf
        };

        let elf_x64 = dir.join("elf_x64");
        std::fs::write(&elf_x64, "").unwrap();
        let cr_elf_x64 = dir.join("crsdk_elf_x64");
        std::fs::create_dir_all(&cr_elf_x64).unwrap();
        std::fs::write(cr_elf_x64.join("libCr_Core.so"), elf_hdr(62)).unwrap();
        assert_eq!(detect_crsdk_os(&cr_elf_x64), Some("Linux64PC"));

        let cr_elf_arm = dir.join("crsdk_elf_arm");
        std::fs::create_dir_all(&cr_elf_arm).unwrap();
        std::fs::write(cr_elf_arm.join("libCr_Core.so"), elf_hdr(183)).unwrap();
        assert_eq!(detect_crsdk_os(&cr_elf_arm), Some("Linux64ARMv8"));

        let cr_elf_bad = dir.join("crsdk_elf_bad");
        std::fs::create_dir_all(&cr_elf_bad).unwrap();
        std::fs::write(cr_elf_bad.join("libCr_Core.so"), elf_hdr(999)).unwrap();
        assert_eq!(detect_crsdk_os(&cr_elf_bad), None);

        let cr_win = dir.join("crsdk_win");
        std::fs::create_dir_all(&cr_win).unwrap();
        std::fs::write(cr_win.join("Cr_Core.dll"), b"").unwrap();
        assert_eq!(detect_crsdk_os(&cr_win), Some("Win64"));

        let mk_simplecli = |name: &str| {
            let root = dir.join(name);
            std::fs::create_dir_all(root.join("app").join("CRSDK")).unwrap();
            std::fs::create_dir_all(root.join("external").join("crsdk").join("CrAdapter")).unwrap();
            std::fs::write(root.join("app").join("CRSDK").join("CameraRemote_SDK.h"), b"").unwrap();
            std::fs::write(root.join("app").join("CrDebugString.cpp"), b"").unwrap();
            root
        };

        // Wrong-OS rejection on current host.
        if let Some(want_os) = host_sdk_os() {
            let wrong = mk_simplecli("wrong_os");
            if want_os == "Win64" {
                std::fs::write(wrong.join("external").join("crsdk").join("libCr_Core.so"), elf_hdr(62)).unwrap();
                let err = validate_simplecli(&wrong).unwrap_err();
                assert!(err.contains("Linux64PC") && err.contains("Win64"), "{err}");
            } else {
                std::fs::write(wrong.join("external").join("crsdk").join("Cr_Core.dll"), b"").unwrap();
                let err = validate_simplecli(&wrong).unwrap_err();
                assert!(err.contains("Win64") && err.contains(want_os), "{err}");
            }

            // Wrong-arch rejection on macOS (Mach-O slice) and Linux (ELF machine).
            #[cfg(target_os = "macos")]
            {
                let wrong_arch = mk_simplecli("wrong_mac_arch");
                let other_cpu: u32 = if std::env::consts::ARCH == "aarch64" { 0x0100_0007 } else { 0x0100_000c };
                let mut mh = [0u8; 16];
                mh[0..4].copy_from_slice(&0xfeed_facfu32.to_le_bytes());
                mh[4..8].copy_from_slice(&other_cpu.to_le_bytes());
                std::fs::write(wrong_arch.join("external").join("crsdk").join("libCr_Core.dylib"), mh).unwrap();
                let err = validate_simplecli(&wrong_arch).unwrap_err();
                assert!(err.contains("architecture slice") && err.contains(std::env::consts::ARCH), "{err}");
            }
            #[cfg(target_os = "linux")]
            {
                let wrong_arch = mk_simplecli("wrong_linux_arch");
                let other_machine: u16 = if want_os == "Linux64PC" { 183 } else { 62 };
                std::fs::write(
                    wrong_arch.join("external").join("crsdk").join("libCr_Core.so"),
                    elf_hdr(other_machine),
                )
                .unwrap();
                let err = validate_simplecli(&wrong_arch).unwrap_err();
                assert!(err.contains(want_os), "{err}");
            }
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn remove_dir_all_force_and_pre_cancelled_helper_behave_safely() {
        let dir = std::env::temp_dir().join(format!("camset_sdk_clean_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let ro_tree = dir.join("readonly_tree");
        let nested = ro_tree.join("sub");
        std::fs::create_dir_all(&nested).unwrap();
        let locked_file = nested.join("locked.txt");
        std::fs::write(&locked_file, b"ro").unwrap();
        let mut perms = std::fs::metadata(&locked_file).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&locked_file, perms).unwrap();

        remove_dir_all_force(&ro_tree).unwrap();
        assert!(!ro_tree.exists());
        // Removing an already-absent path is a clean no-op.
        remove_dir_all_force(&ro_tree).unwrap();

        #[cfg(unix)]
        {
            let cancel = std::sync::atomic::AtomicBool::new(true);
            let mut cmd = std::process::Command::new("/bin/sh");
            cmd.args(["-c", "sleep 20"]);
            let t0 = Instant::now();
            let (code, out) = run_helper_cancellable(&mut cmd, None, Duration::from_secs(20), Some(&cancel)).unwrap();
            assert_eq!(code, None);
            assert!(out.contains(HELPER_CANCELLED), "{out}");
            assert!(t0.elapsed() < Duration::from_secs(4), "took {:?}", t0.elapsed());
        }

        let _ = std::fs::remove_dir_all(&dir);
    }
}

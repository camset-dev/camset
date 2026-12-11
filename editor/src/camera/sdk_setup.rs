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
use std::ffi::{OsStr, OsString};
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
    ("common/callback_wait.h", include_str!("../../../kit/common/callback_wait.h")),
    ("common/camera_net.h", include_str!("../../../kit/common/camera_net.h")),
    ("common/never_touch.h", include_str!("../../../kit/common/never_touch.h")),
    ("common/remote.h", include_str!("../../../kit/common/remote.h")),
    ("common/sdk_session.h", include_str!("../../../kit/common/sdk_session.h")),
    ("common/sdk_values.h", include_str!("../../../kit/common/sdk_values.h")),
    ("common/settings_file.h", include_str!("../../../kit/common/settings_file.h")),
    ("common/sha256.h", include_str!("../../../kit/common/sha256.h")),
];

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
    } else {
        push_unique(PathBuf::from("/usr/local/bin"));
        push_unique(PathBuf::from("/usr/bin"));
        push_unique(PathBuf::from("/bin"));
        if let Some(home) = std::env::var_os("HOME") {
            push_unique(PathBuf::from(home).join(".local").join("bin"));
        }
    }

    if let Some(raw) = existing {
        for p in std::env::split_paths(raw) {
            push_unique(p);
        }
    }
    dirs
}

pub(crate) fn augmented_path_env() -> OsString {
    let dirs = augmented_path_dirs(std::env::var_os("PATH").as_deref());
    std::env::join_paths(&dirs).unwrap_or_else(|_| std::env::var_os("PATH").unwrap_or_default())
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

#[cfg(target_os = "linux")]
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
        match run_checked(&xs, &["-p"], Some(path_env), Duration::from_secs(10)) {
            Ok((Some(0), out)) if !out.trim().is_empty() => ToolCheck {
                ok: true,
                name: "C++ compiler",
                detail: format!("Xcode tools ({})", out.trim()),
                hint_cmd: None,
                hint_url: None,
            },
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
        let vswhere = std::env::var_os("ProgramFiles(x86)")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)"))
            .join("Microsoft Visual Studio")
            .join("Installer")
            .join("vswhere.exe");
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
                return Some("Note: system ldconfig lists no libxml2.so.2. Newer distros may need libxml2.so.2 installed (or built via kit/setup.py) for Sony's libCr_Core.so.".into());
            }
        }
    }
    None
}

#[cfg(not(target_os = "linux"))]
fn check_platform_note(_dirs: &[PathBuf], _path_env: &OsStr) -> Option<String> {
    None
}

/// Reject archive member paths with absolute prefixes, Windows drive letters, NUL bytes, or `..` traversal.
pub(crate) fn is_unsafe_archive_entry(raw: &str) -> bool {
    let entry = raw.trim_end_matches(&['\r', '\n'][..]);
    if entry.is_empty() || entry.contains('\0') {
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

/// Detect which Sony SDK OS target `crsdk_dir` was built for, checking ELF machine header on Linux.
pub(crate) fn detect_crsdk_os(crsdk_dir: &Path) -> Option<&'static str> {
    if crsdk_dir.join("libCr_Core.dylib").is_file() {
        return Some("Mac");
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

/// Ensure no symlink anywhere in `root` points outside its parent directory.
pub(crate) fn validate_safe_tree(root: &Path) -> Result<(), String> {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let rd = std::fs::read_dir(&dir).map_err(|e| format!("Could not read {}: {e}", dir.display()))?;
        for item in rd {
            let entry = item.map_err(|e| format!("Could not inspect entry in {}: {e}", dir.display()))?;
            let path = entry.path();
            let meta = std::fs::symlink_metadata(&path).map_err(|e| format!("Could not stat {}: {e}", path.display()))?;
            if meta.file_type().is_symlink() {
                let target = std::fs::read_link(&path).map_err(|e| format!("Could not read link {}: {e}", path.display()))?;
                let raw = target.to_string_lossy();
                let mut comps = target.components();
                let sibling_only = matches!(comps.next(), Some(Component::Normal(_)))
                    && comps.next().is_none()
                    && !raw.contains('/')
                    && !raw.contains('\\');
                if !sibling_only {
                    return Err(format!(
                        "Refused unsafe symbolic link {} -> {}",
                        path.display(),
                        target.display()
                    ));
                }
            } else if meta.file_type().is_dir() {
                stack.push(path);
            }
        }
    }
    Ok(())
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
            std::fs::copy(&sp, &dp).map_err(|e| format!("Could not copy {} -> {}: {e}", sp.display(), dp.display()))?;
            let _ = std::fs::set_permissions(&dp, meta.permissions());
        }
    }
    Ok(())
}

fn has_simplecli_layout(dir: &Path) -> bool {
    dir.join("app").join("CRSDK").join("CameraRemote_SDK.h").is_file()
        && dir.join("external").join("crsdk").is_dir()
}

pub(crate) fn locate_simplecli_root(dir: &Path) -> Option<PathBuf> {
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
            if p.is_dir() {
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
    pub(crate) done: Option<SdkBuildOutcome>,
}

#[derive(Default)]
pub(crate) struct SdkSetupState {
    pub(crate) tools: Option<SdkToolStatus>,
    pub(crate) checking_tools: Option<Arc<Mutex<Option<SdkToolStatus>>>>,
    pub(crate) building: Option<Arc<Mutex<SdkBuildProgress>>>,
    pub(crate) last_outcome: Option<SdkBuildOutcome>,
    pub(crate) last_log: String,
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

fn list_zip_entries(cmake: &Path, path_env: &OsStr, zip: &Path) -> Result<Vec<String>, String> {
    let mut cmd = std::process::Command::new(cmake);
    cmd.args(["-E", "tar", "tf"]).arg(zip).env("PATH", path_env);
    let (code, out) = run_helper(&mut cmd, Duration::from_secs(60))
        .map_err(|e| format!("Could not run cmake to inspect {}: {e}", zip.display()))?;
    if code != Some(0) {
        return Err(format!(
            "Could not read {} (cmake -E tar tf exited with {code:?}):\n{}",
            zip.display(),
            out.trim()
        ));
    }
    let entries: Vec<String> = out
        .lines()
        .map(|l| l.trim_end_matches(&['\r', '\n'][..]).to_string())
        .filter(|l| !l.is_empty())
        .collect();
    if let Some(bad) = entries.iter().find(|e| is_unsafe_archive_entry(e)) {
        return Err(format!("Refused {}: unsafe archive entry {bad:?}", zip.display()));
    }
    Ok(entries)
}

fn extract_zip_all(cmake: &Path, path_env: &OsStr, zip: &Path, dest: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dest).map_err(|e| format!("Could not create {}: {e}", dest.display()))?;
    let mut cmd = std::process::Command::new(cmake);
    cmd.args(["-E", "tar", "xf"]).arg(zip).current_dir(dest).env("PATH", path_env);
    let (code, out) = run_helper(&mut cmd, Duration::from_secs(120))
        .map_err(|e| format!("Could not extract {}: {e}", zip.display()))?;
    if code != Some(0) {
        return Err(format!("Failed to unpack {}:\n{}", zip.display(), out.trim()));
    }
    validate_safe_tree(dest)
}

fn extract_zip_entry(cmake: &Path, path_env: &OsStr, zip: &Path, entry: &str, dest: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dest).map_err(|e| format!("Could not create {}: {e}", dest.display()))?;
    let mut cmd = std::process::Command::new(cmake);
    cmd.args(["-E", "tar", "xf"]).arg(zip).arg("--").arg(entry).current_dir(dest).env("PATH", path_env);
    let (code, out) = run_helper(&mut cmd, Duration::from_secs(120))
        .map_err(|e| format!("Could not extract {entry} from {}: {e}", zip.display()))?;
    if code != Some(0) {
        return Err(format!("Failed to unpack {entry} from {}:\n{}", zip.display(), out.trim()));
    }
    validate_safe_tree(dest)?;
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
    let _ = std::fs::remove_dir_all(&new_dir);
    std::fs::create_dir_all(&new_dir).map_err(|e| format!("Could not create {}: {e}", new_dir.display()))?;
    copy_dir_safe(&staged_root.join("app"), &new_dir.join("app"))?;
    copy_dir_safe(&staged_root.join("external").join("crsdk"), &new_dir.join("external").join("crsdk"))?;
    validate_simplecli(&new_dir)?;
    if target.exists() {
        std::fs::remove_dir_all(&target).map_err(|e| format!("Could not replace existing SDK at {}: {e}", target.display()))?;
    }
    std::fs::rename(&new_dir, &target).map_err(|e| format!("Could not finalize SDK at {}: {e}", target.display()))?;
    Ok(())
}

fn stage_sdk_zip(cmake: &Path, path_env: &OsStr, zip: &Path, sdk_dir: &Path, prog: &Arc<Mutex<SdkBuildProgress>>) -> Result<(), String> {
    push_log(prog, Some("Inspecting Sony SDK archive…"), &format!("Inspecting {}", zip.display()));
    let entries = list_zip_entries(cmake, path_env, zip)?;
    let stage = sdk_dir.join(".stage");
    let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(&stage).map_err(|e| format!("Could not create {}: {e}", stage.display()))?;

    let res = (|| -> Result<(), String> {
        let inner_dir = stage.join("inner");
        match classify_archive_entries(&entries) {
            ArchiveKind::OuterWithSimpleCli(entry) => {
                push_log(prog, Some("Unpacking SimpleCli.zip from Sony SDK…"), &format!("Extracting {entry}…"));
                let outer_dir = stage.join("outer");
                let inner_zip = extract_zip_entry(cmake, path_env, zip, &entry, &outer_dir)?;
                let _ = list_zip_entries(cmake, path_env, &inner_zip)?;
                push_log(prog, Some("Unpacking Sony SDK headers & libraries…"), "Extracting SimpleCli/app and external/crsdk…");
                extract_zip_all(cmake, path_env, &inner_zip, &inner_dir)?;
            }
            ArchiveKind::DirectSimpleCli => {
                push_log(prog, Some("Unpacking Sony SDK headers & libraries…"), &format!("Extracting {}…", zip.display()));
                extract_zip_all(cmake, path_env, zip, &inner_dir)?;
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
        let simple_root = locate_simplecli_root(&inner_dir)
            .ok_or_else(|| "Unpacked SDK archive did not contain SimpleCli/app/CRSDK/CameraRemote_SDK.h and external/crsdk.".to_string())?;
        install_simplecli_from_staged(&simple_root, sdk_dir)
    })();

    let _ = std::fs::remove_dir_all(&stage);
    let _ = std::fs::remove_dir_all(sdk_dir.join(".new"));
    res
}

fn find_folder_archive(folder: &Path) -> Option<PathBuf> {
    let direct_simple = folder.join("SimpleCli.zip");
    if direct_simple.is_file() {
        return Some(direct_simple);
    }
    let mut candidate_zips = Vec::new();
    let mut subdirs = Vec::new();
    if let Ok(rd) = std::fs::read_dir(folder) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_file() {
                let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                if name.ends_with(".zip") && !name.starts_with("CrSDK_API_Reference") {
                    candidate_zips.push(p);
                }
            } else if p.is_dir() {
                let sub = p.join("SimpleCli.zip");
                if sub.is_file() {
                    subdirs.push(sub);
                }
            }
        }
    }
    if candidate_zips.len() == 1 {
        return candidate_zips.pop();
    }
    if subdirs.len() == 1 {
        return subdirs.pop();
    }
    None
}

fn stage_sdk_folder(cmake: &Path, path_env: &OsStr, folder: &Path, sdk_dir: &Path, prog: &Arc<Mutex<SdkBuildProgress>>) -> Result<(), String> {
    if !folder.is_dir() {
        return Err(format!("Selected folder does not exist: {}", folder.display()));
    }
    if let Some(simple_root) = locate_simplecli_root(folder) {
        push_log(prog, Some("Checking & copying unpacked Sony SDK…"), &format!("Using SDK folder {}", simple_root.display()));
        let res = install_simplecli_from_staged(&simple_root, sdk_dir);
        let _ = std::fs::remove_dir_all(sdk_dir.join(".new"));
        return res;
    }
    if let Some(zip) = find_folder_archive(folder) {
        return stage_sdk_zip(cmake, path_env, &zip, sdk_dir, prog);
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
            std::fs::create_dir_all(parent).map_err(|e| format!("Could not create {}: {e}", parent.display()))?;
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
    tries.into_iter().find(|p| p.is_file())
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
    let path_env = augmented_path_env();
    let dirs = augmented_path_dirs(Some(&path_env));
    let Some(cmake) = find_executable_in(&dirs, "cmake") else {
        return SdkBuildOutcome::Err("CMake was not found. Install CMake and click Re-check before building.".into());
    };

    let base = managed_camera_link_dir(config_dir);
    let sdk_dir = base.join("sdk");
    let probe_src = base.join("probe");
    let build_dir = probe_src.join("build");

    if let Err(e) = std::fs::create_dir_all(&sdk_dir) {
        return SdkBuildOutcome::Err(format!("Could not create {}: {e}", sdk_dir.display()));
    }

    let sdk_res = match &source {
        SdkSource::Zip(zip) => stage_sdk_zip(&cmake, &path_env, zip, &sdk_dir, prog),
        SdkSource::Folder(dir) => stage_sdk_folder(&cmake, &path_env, dir, &sdk_dir, prog),
        SdkSource::ExistingSdk => {
            push_log(prog, Some("Checking installed Sony SDK…"), &format!("Validating {}", sdk_dir.join("SimpleCli").display()));
            validate_simplecli(&sdk_dir.join("SimpleCli"))
        }
    };
    if let Err(msg) = sdk_res {
        push_log(prog, Some("Failed"), &msg);
        return SdkBuildOutcome::Err(msg);
    }

    push_log(prog, Some("Preparing probe C++ source files…"), &format!("Writing camset_probe sources into {}", base.display()));
    if let Err(msg) = write_embedded_sources(&base) {
        push_log(prog, Some("Failed"), &msg);
        return SdkBuildOutcome::Err(msg);
    }

    if stale_cmake_cache(&build_dir, &probe_src) {
        push_log(prog, None, "Clearing stale CMake cache…");
        let _ = std::fs::remove_dir_all(&build_dir);
    }

    push_log(prog, Some("Configuring build with CMake…"), "Running cmake -S probe -B probe/build…");
    let mut cfg = std::process::Command::new(&cmake);
    cfg.arg("-S").arg(&probe_src).arg("-B").arg(&build_dir).env("PATH", &path_env);
    match run_helper(&mut cfg, Duration::from_secs(300)) {
        Ok((Some(0), out)) => push_log(prog, None, &out),
        Ok((code, out)) => {
            push_log(prog, Some("Configure failed"), &out);
            return SdkBuildOutcome::Err(format!(
                "CMake configuration failed (exit {code:?}). Check the build log below for missing compiler or SDK details."
            ));
        }
        Err(e) => {
            let msg = format!("Could not start CMake configure: {e}");
            push_log(prog, Some("Configure failed"), &msg);
            return SdkBuildOutcome::Err(msg);
        }
    }

    push_log(prog, Some("Compiling camset_probe (usually 1–3 minutes)…"), "Running cmake --build probe/build --config Release --clean-first…");
    let mut build = std::process::Command::new(&cmake);
    build.args(["--build"]).arg(&build_dir).args(["--config", "Release", "--clean-first"]).env("PATH", &path_env);
    match run_helper(&mut build, Duration::from_secs(600)) {
        Ok((Some(0), out)) => push_log(prog, None, &out),
        Ok((code, out)) => {
            push_log(prog, Some("Build failed"), &out);
            return SdkBuildOutcome::Err(format!(
                "Building camset_probe failed (exit {code:?}). Check the build log below for compiler or linker errors."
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
    match run_helper(&mut smoke, Duration::from_secs(15)) {
        Ok((Some(2), out)) if out.contains("camset_probe") => {
            push_log(prog, Some("Done"), &format!("Smoke test OK:\n{}", out.trim()));
            SdkBuildOutcome::Ok { probe_path: built_exe, note: post_build_note() }
        }
        Ok((code, out)) => {
            let hint = if cfg!(target_os = "linux") && out.contains("libxml2.so.2") {
                " Missing libxml2.so.2 on this system — install libxml2 or build it via kit/setup.py."
            } else {
                ""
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
        self.sdk_setup.checking_tools = Some(slot);
        std::thread::spawn(move || {
            let status = check_build_tools();
            if let Ok(mut g) = out.lock() {
                *g = Some(status);
            }
        });
    }

    pub(crate) fn start_sdk_build(&mut self, source: SdkSource) {
        if self.sdk_setup.building.is_some() {
            return;
        }
        self.sdk_setup.last_outcome = None;
        self.sdk_setup.last_log.clear();
        let prog = Arc::new(Mutex::new(SdkBuildProgress {
            stage: "Starting setup…".into(),
            log: String::new(),
            started: Instant::now(),
            done: None,
        }));
        let worker = prog.clone();
        let config_dir = camset_editor::schema::config_dir();
        self.sdk_setup.building = Some(prog);
        std::thread::spawn(move || {
            let outcome = run_sdk_build_sync(&config_dir, source, &worker);
            if let Ok(mut p) = worker.lock() {
                p.done = Some(outcome);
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
        let mut done_connect = false;

        let want_os = host_sdk_os().unwrap_or("OS");
        let building_snap = self.sdk_setup.building.as_ref().and_then(|b| {
            b.lock().ok().map(|p| (p.stage.clone(), p.log.clone(), p.started.elapsed().as_secs()))
        });
        let checking = self.sdk_setup.checking_tools.is_some();
        let tools = self.sdk_setup.tools.clone();
        let tools_ready = tools.as_ref().is_some_and(|t| t.ready);
        let sdk_cached = if cfg!(test) { false } else { managed_sdk_ready(&camset_editor::schema::config_dir()) };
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
                        ui.spinner();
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

                if let Some((stage, _, secs)) = &building_snap {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new(format!("{stage} ({secs} s)")).strong());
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

                let log_text = building_snap
                    .as_ref()
                    .map(|(_, l, _)| l.as_str())
                    .unwrap_or(self.sdk_setup.last_log.as_str());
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
        assert_eq!(EMBEDDED_PROBE_SOURCES.len(), 11);
        for (rel, content) in EMBEDDED_PROBE_SOURCES {
            assert!(!content.trim().is_empty(), "{rel} embedded empty");
        }
        let cpp = EMBEDDED_PROBE_SOURCES.iter().find(|(r, _)| *r == "probe/camset_probe.cpp").unwrap().1;
        let common_names: Vec<&str> = EMBEDDED_PROBE_SOURCES
            .iter()
            .filter_map(|(r, _)| r.strip_prefix("common/"))
            .collect();
        for inc in ["camera_net.h", "sdk_session.h", "callback_wait.h", "never_touch.h", "remote.h", "sdk_values.h", "settings_file.h"] {
            assert!(cpp.contains(&format!("\"{inc}\"")), "expected include {inc}");
            assert!(common_names.contains(&inc), "missing embedded header {inc}");
        }
        assert!(common_names.contains(&"sha256.h"), "missing transitive header sha256.h");
        assert!(common_names.contains(&"sdk_program.cmake"), "missing sdk_program.cmake");
    }

    #[test]
    fn archive_entry_safety_rejects_zip_slip() {
        for ok in ["SimpleCli.zip", "CrSDK_v2/SimpleCli.zip", "app/CRSDK/CameraRemote_SDK.h", "external/crsdk/libCr_Core.dylib"] {
            assert!(!is_unsafe_archive_entry(ok), "expected safe: {ok}");
        }
        for bad in ["", "/etc/passwd", r"\Windows\System32\x", r"C:\evil.txt", "../outside", "a/../../outside", "a/..\\b", "nul\0byte"] {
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
}

//! Camset Editor: view, edit and compare Sony camera settings files, as the camera definitions describe them.
//!
//! Usage: camset_editor [OPTIONS] [FILE.DAT [COMPARE.DAT [BASE.DAT]]]
//!
//! This file holds the window's state (`App`) and its frame (`update`); each part of the window and of what the editor
//! does has a module of its own below, all of them adding to `App`. The web page (`web`) answers from the same state.
//!
//! The modules, in five groups:
//! - `camera`: the camera link: its jobs and their reports, the known cameras, Connect, Write, the definitions.
//! - `document`: the open file and what the editor keeps about it: edits, history, recovery, exports, its own files.
//! - `pages`: what the pages show: Main, Menu, a row's detail, Compare, Memories, My Menu, Exposure, Expert mode's.
//! - `window`: the window around the pages: top bar, status line, dialogs, keys, colours, preferences, Settings.
//! - `web`: the web page, a small HTTP server inside the editor that answers from the same state.
//!
//! Under test, `test_support` holds the helpers several test modules share.
// no console window behind the app on Windows; the tests' build (`cargo test --release`, as CI runs it) keeps its
// console, so it prints its results and names a failing test
#![cfg_attr(all(not(debug_assertions), not(test)), windows_subsystem = "windows")]

use eframe::egui::{self, Color32, FontFamily, FontId, RichText, TextStyle};
use camset_editor::camset::{self, CamSet, FileFormat};
use camset_editor::menu_rows::{self, Line};
use camset_editor::schema::{Camera, Definitions, LinkTiming, Match, Origin, Schema, Setting, Slot, Tile, TileKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

mod camera;
mod document;
mod pages;
pub(crate) use pages::menu_view::{HeadingSpec, MenuPanelCtx};
mod window;
mod web;
#[cfg(test)]
pub(crate) mod test_support;   // the helpers several test modules share
#[cfg(test)]
mod no_camera_facts;   // the guard for decision 20: the editor's code names no camera
#[cfg(test)]
#[path = "../packaging/windows/resources.rs"]
mod windows_resources;   // the Windows program's icon and version details, which build.rs links: tested on every system

// what the modules define beside `App`'s methods, named here once so every module (`use crate::*`) has it at hand
use camera::*;
use document::*;
use pages::*;
use window::*;

/// Command-line flags and positional file arguments.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct CliOptions {
    pub(crate) web: bool,
    pub(crate) headless: bool,
    pub(crate) web_bind: Option<std::net::IpAddr>,
    pub(crate) web_port: Option<u16>,
    pub(crate) web_allow_ftp: bool,
    pub(crate) web_tls: bool,
    pub(crate) web_tls_cert: Option<PathBuf>,
    pub(crate) web_tls_key: Option<PathBuf>,
    pub(crate) setup_sdk: Option<PathBuf>,
    pub(crate) files: Vec<String>,
}

/// Early CLI exit for `--help` or an invalid option.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CliExit {
    Help(String),
    Error(String),
}

/// Startup web server configuration requested on the CLI (`--web`, `--web-bind`, `--web-port`, `--web-local`, `--web-tls*`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct WebCliStart {
    pub(crate) bind: web::WebBind,
    pub(crate) port: Option<u16>,
    pub(crate) allow_ftp: bool,
    pub(crate) tls: Option<web::WebTlsMode>,
    pub(crate) print_link: bool,
    pub(crate) transport_active: bool,
}

static HEADLESS_STOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(unix)]
extern "C" fn on_headless_signal(_sig: libc::c_int) {
    HEADLESS_STOP.store(true, std::sync::atomic::Ordering::SeqCst);
}

#[cfg(windows)]
unsafe extern "system" fn on_windows_console_ctrl(ctrl_type: u32) -> i32 {
    const CTRL_C_EVENT: u32 = 0;
    const CTRL_BREAK_EVENT: u32 = 1;
    const CTRL_CLOSE_EVENT: u32 = 2;
    if matches!(ctrl_type, CTRL_C_EVENT | CTRL_BREAK_EVENT | CTRL_CLOSE_EVENT) {
        HEADLESS_STOP.store(true, std::sync::atomic::Ordering::SeqCst);
        return 1;
    }
    0
}

fn install_headless_signal_handlers() {
    HEADLESS_STOP.store(false, std::sync::atomic::Ordering::SeqCst);
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGINT, (on_headless_signal as *const ()).addr() as libc::sighandler_t);
        libc::signal(libc::SIGTERM, (on_headless_signal as *const ()).addr() as libc::sighandler_t);
    }
    #[cfg(windows)]
    unsafe {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn SetConsoleCtrlHandler(
                handler: Option<unsafe extern "system" fn(u32) -> i32>,
                add: i32,
            ) -> i32;
        }
        SetConsoleCtrlHandler(Some(on_windows_console_ctrl), 1);
    }
}

fn cli_usage() -> String {
    format!(
        "Camset Editor {}\n\nUsage:\n  camset_editor [OPTIONS] [FILE.DAT [COMPARE.DAT [BASE.DAT]]]\n\nOptions:\n  --web                Turn on the web page at startup (listens on 127.0.0.1; use --web-bind all for LAN)\n                       and print the link with a random access code\n  --headless           Serve only the web page without opening a desktop window\n                       (listens on 127.0.0.1; use --web-bind all for LAN; stop with Ctrl-C)\n  --web-local          Like --web, explicitly listen on 127.0.0.1 only\n  --web-bind <ADDR>    Bind web page to IP (\"all\" = 0.0.0.0, \"local\" = 127.0.0.1)\n                       (implies --web)\n  --web-port <PORT>    Listen on PORT (0 picks a free port; implies --web)\n  --web-allow-ftp      Allow encrypted FTP settings (FTPSET.DAT and live FTP) over non-loopback HTTP\n                       (implies --web; use only on a trusted network)\n  --web-tls            Serve the web page over HTTPS using an automatic local self-signed certificate\n                       (implies --web; stored in the editor's private config/tls folder)\n  --web-tls-cert <PEM> Serve HTTPS using a custom PEM certificate chain (requires --web-tls-key;\n                       implies --web and --web-tls, for corporate CAs, mkcert, or Tailscale)\n  --web-tls-key <PEM>  Private key PEM file matching --web-tls-cert (unencrypted PKCS#8, EC, or RSA)\n  --setup-sdk <PATH>   Build and verify the camera link helper from a Sony SDK zip or folder, then exit\n  -h, --help           Show this help message\n",
        version_short()
    )
}

fn parse_bind_addr(val: &str) -> Result<std::net::IpAddr, String> {
    match val.trim().to_ascii_lowercase().as_str() {
        "all" | "any" => Ok(std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED)),
        "local" | "localhost" => Ok(std::net::IpAddr::from([127, 0, 0, 1])),
        _ => val.trim().parse::<std::net::IpAddr>().map_err(|_| format!("invalid --web-bind address {val:?}: expected 0.0.0.0, 127.0.0.1, ::, or an IP address")),
    }
}

pub(crate) fn parse_cli(raw: &[String]) -> Result<CliOptions, CliExit> {
    let mut opts = CliOptions::default();
    let mut i = 0;
    let mut files_only = false;
    while i < raw.len() {
        let arg = &raw[i];
        if files_only {
            opts.files.push(arg.clone());
            i += 1;
            continue;
        }
        if arg == "--" {
            files_only = true;
            i += 1;
        } else if arg == "-h" || arg == "--help" {
            return Err(CliExit::Help(cli_usage()));
        } else if arg == "--web" {
            opts.web = true;
            i += 1;
        } else if arg == "--headless" {
            opts.headless = true;
            opts.web = true;
            i += 1;
        } else if arg == "--web-local" {
            opts.web = true;
            opts.web_bind = Some(std::net::IpAddr::from([127, 0, 0, 1]));
            i += 1;
        } else if let Some(v) = arg.strip_prefix("--web-bind=") {
            opts.web = true;
            opts.web_bind = Some(parse_bind_addr(v).map_err(CliExit::Error)?);
            i += 1;
        } else if arg == "--web-bind" {
            let Some(v) = raw.get(i + 1) else {
                return Err(CliExit::Error("--web-bind needs an IP address (for example 0.0.0.0)".into()));
            };
            opts.web = true;
            opts.web_bind = Some(parse_bind_addr(v).map_err(CliExit::Error)?);
            i += 2;
        } else if let Some(v) = arg.strip_prefix("--web-port=") {
            opts.web = true;
            opts.web_port = Some(v.trim().parse::<u16>().map_err(|_| format!("invalid --web-port {v:?}: expected 0..=65535")).map_err(CliExit::Error)?);
            i += 1;
        } else if arg == "--web-port" {
            let Some(v) = raw.get(i + 1) else {
                return Err(CliExit::Error("--web-port needs a port number (0..=65535)".into()));
            };
            opts.web = true;
            opts.web_port = Some(v.trim().parse::<u16>().map_err(|_| format!("invalid --web-port {v:?}: expected 0..=65535")).map_err(CliExit::Error)?);
            i += 2;
        } else if arg == "--web-allow-ftp" {
            opts.web = true;
            opts.web_allow_ftp = true;
            i += 1;
        } else if arg == "--web-tls" {
            opts.web = true;
            opts.web_tls = true;
            i += 1;
        } else if let Some(v) = arg.strip_prefix("--web-tls-cert=") {
            if v.trim().is_empty() {
                return Err(CliExit::Error("--web-tls-cert needs a path to a PEM certificate file".into()));
            }
            opts.web = true;
            opts.web_tls = true;
            opts.web_tls_cert = Some(PathBuf::from(v.trim()));
            i += 1;
        } else if arg == "--web-tls-cert" {
            let Some(v) = raw.get(i + 1).filter(|s| !s.trim().is_empty()) else {
                return Err(CliExit::Error("--web-tls-cert needs a path to a PEM certificate file".into()));
            };
            opts.web = true;
            opts.web_tls = true;
            opts.web_tls_cert = Some(PathBuf::from(v.trim()));
            i += 2;
        } else if let Some(v) = arg.strip_prefix("--web-tls-key=") {
            if v.trim().is_empty() {
                return Err(CliExit::Error("--web-tls-key needs a path to a PEM private key file".into()));
            }
            opts.web = true;
            opts.web_tls = true;
            opts.web_tls_key = Some(PathBuf::from(v.trim()));
            i += 1;
        } else if arg == "--web-tls-key" {
            let Some(v) = raw.get(i + 1).filter(|s| !s.trim().is_empty()) else {
                return Err(CliExit::Error("--web-tls-key needs a path to a PEM private key file".into()));
            };
            opts.web = true;
            opts.web_tls = true;
            opts.web_tls_key = Some(PathBuf::from(v.trim()));
            i += 2;
        } else if let Some(v) = arg.strip_prefix("--setup-sdk=") {
            if v.trim().is_empty() {
                return Err(CliExit::Error("--setup-sdk needs a path to Sony's SDK zip or unpacked folder".into()));
            }
            opts.setup_sdk = Some(PathBuf::from(v));
            i += 1;
        } else if arg == "--setup-sdk" {
            let Some(v) = raw.get(i + 1).filter(|s| !s.trim().is_empty()) else {
                return Err(CliExit::Error("--setup-sdk needs a path to Sony's SDK zip or unpacked folder".into()));
            };
            opts.setup_sdk = Some(PathBuf::from(v));
            i += 2;
        } else if arg.starts_with('-') && arg != "-" {
            return Err(CliExit::Error(format!("unknown option {arg:?}\n\n{}", cli_usage())));
        } else {
            opts.files.push(arg.clone());
            i += 1;
        }
    }
    if opts.web_tls_cert.is_some() != opts.web_tls_key.is_some() {
        return Err(CliExit::Error(
            "Provide both --web-tls-cert and --web-tls-key for a custom certificate (or pass --web-tls alone for an automatic self-signed certificate).".into(),
        ));
    }
    if opts.setup_sdk.is_some() && (opts.web || opts.headless || !opts.files.is_empty()) {
        return Err(CliExit::Error(
            "--setup-sdk cannot be combined with --web, --headless, or .DAT file arguments".into(),
        ));
    }
    Ok(opts)
}

fn run_setup_sdk_cli(sdk_path: &Path, mut prefs: Prefs) -> i32 {
    if !sdk_path.exists() {
        eprintln!("Sony SDK path does not exist: {}", sdk_path.display());
        return 1;
    }
    let source = if sdk_path.is_dir() {
        camera::sdk_setup::SdkSource::Folder(sdk_path.to_path_buf())
    } else {
        camera::sdk_setup::SdkSource::Zip(sdk_path.to_path_buf())
    };
    let config_dir = camset_editor::schema::config_dir();
    let prog = std::sync::Arc::new(std::sync::Mutex::new(camera::sdk_setup::SdkBuildProgress {
        stage: "Starting setup…".into(),
        log: String::new(),
        started: std::time::Instant::now(),
        cancel: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        done: None,
    }));
    match camera::sdk_setup::run_sdk_build_sync(&config_dir, source, &prog) {
        camera::sdk_setup::SdkBuildOutcome::Ok { probe_path, note } => {
            let valid = camera::sdk_setup::managed_probe_candidates(&config_dir).contains(&probe_path)
                && probe_path.is_file();
            if !valid {
                eprintln!(
                    "Camera link setup failed: built helper not found at expected location {}",
                    probe_path.display()
                );
                return 1;
            }
            prefs.probe_path = Some(probe_path.display().to_string());
            prefs.save();
            println!("Camera link ready: {}", probe_path.display());
            if let Some(n) = note {
                println!("{n}");
            }
            0
        }
        camera::sdk_setup::SdkBuildOutcome::Err(msg) => {
            let log = prog.lock().map(|p| p.log.clone()).unwrap_or_default();
            if !log.trim().is_empty() {
                eprintln!("{log}");
            }
            eprintln!("Camera link setup failed: {msg}");
            1
        }
    }
}

fn main() -> eframe::Result {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    let cli = match parse_cli(&raw_args) {
        Ok(c) => c,
        Err(CliExit::Help(msg)) => {
            print!("{msg}");
            return Ok(());
        }
        Err(CliExit::Error(msg)) => {
            eprintln!("{msg}");
            std::process::exit(2);
        }
    };
    // an error that stops the editor leaves a short log and the journal of unsaved edits (`recovery`)
    recovery::crash_hook(camset_editor::schema::config_dir().join("crash.log"), version_words());
    let prefs = Prefs::load();
    if let Some(sdk_path) = &cli.setup_sdk {
        std::process::exit(run_setup_sdk_cli(sdk_path, prefs));
    }
    if std::env::var_os("CAMSET_NETTEST").is_some() {
        net_test(&prefs);
        return Ok(());
    }
    if cli.headless {
        install_headless_signal_handlers();
        let mut app = App::new_with_cli(cli, prefs);
        if let Err(err) = app.run_headless_until(&HEADLESS_STOP) {
            eprintln!("Camset Editor: {err}");
            std::process::exit(1);
        }
        return Ok(());
    }
    let size = prefs.window.unwrap_or(DEFAULT_WINDOW_SIZE);
    let mut viewport = egui::ViewportBuilder::default().with_inner_size(size).with_title(window_title()).with_app_id(APP_ID);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")) {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));    // the taskbar / dock icon when run unbundled
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native("Camset Editor", options, Box::new(move |cc| {
        configure_fonts_for(&cc.egui_ctx, prefs.font());
        let mut app = App::new_with_cli(cli, prefs);
        app.win_drag = WinDragGuard::install(cc);
        Ok(Box::new(app))
    }))
}

/// Bundled static `Inter` Regular (`v4.1`, SIL OFL-1.1) typeface used as the default UI font across Desktop and Web.
pub(crate) const INTER_REGULAR_TTF: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");

#[cfg(target_os = "macos")]
fn system_font_candidates() -> Vec<PathBuf> {
    [
        "/System/Library/Fonts/SFNS.ttf",
        "/System/Library/Fonts/Helvetica.ttc",
        "/System/Library/Fonts/Supplemental/Arial.ttf",
    ]
    .into_iter()
    .map(PathBuf::from)
    .collect()
}

#[cfg(target_os = "windows")]
fn system_font_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(windir) = std::env::var_os("WINDIR") {
        let fonts = PathBuf::from(windir).join("Fonts");
        out.push(fonts.join("segoeui.ttf"));
        out.push(fonts.join("arial.ttf"));
    }
    out.push(PathBuf::from(r"C:\Windows\Fonts\segoeui.ttf"));
    out.push(PathBuf::from(r"C:\Windows\Fonts\arial.ttf"));
    out
}

#[cfg(all(unix, not(target_os = "macos")))]
fn system_font_candidates() -> Vec<PathBuf> {
    [
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/cantarell/Cantarell-Regular.otf",
        "/usr/share/fonts/truetype/cantarell/Cantarell-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/ubuntu/Ubuntu-R.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    ]
    .into_iter()
    .map(PathBuf::from)
    .collect()
}

#[cfg(not(any(target_os = "macos", target_os = "windows", unix)))]
fn system_font_candidates() -> Vec<PathBuf> {
    Vec::new()
}

fn system_ui_font_bytes() -> Option<&'static [u8]> {
    static CACHE: std::sync::OnceLock<Option<Vec<u8>>> = std::sync::OnceLock::new();
    CACHE
        .get_or_init(|| {
            use ab_glyph::Font as _;
            const MAX_FONT_BYTES: u64 = 16 * 1024 * 1024;
            for path in system_font_candidates() {
                let Ok(meta) = std::fs::metadata(&path) else { continue };
                if !meta.is_file() || meta.len() > MAX_FONT_BYTES {
                    continue;
                }
                let Ok(bytes) = std::fs::read(&path) else { continue };
                let Ok(parsed) = ab_glyph::FontRef::try_from_slice_and_index(&bytes, 0) else {
                    continue;
                };
                if parsed.glyph_id('A').0 != 0 && parsed.glyph_id('0').0 != 0 {
                    return Some(bytes);
                }
            }
            None
        })
        .as_deref()
}

/// Configure `egui` font families for the selected UI font (`"inter"`, `"system"`, `"ubuntu"`, or `"hack"`),
/// always keeping `Inter`, `Hack`, and `epaint_default_fonts` symbol/emoji fonts in the fallback chain.
pub(crate) fn configure_fonts_for(ctx: &egui::Context, slug: &str) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "Inter".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(INTER_REGULAR_TTF)),
    );
    let primary = match slug {
        "ubuntu" => "Ubuntu-Light",
        "hack" => "Hack",
        "system" => {
            if let Some(bytes) = system_ui_font_bytes() {
                fonts.font_data.insert(
                    "System-UI".to_owned(),
                    std::sync::Arc::new(egui::FontData::from_owned(bytes.to_vec())),
                );
                "System-UI"
            } else {
                "Inter"
            }
        }
        _ => "Inter",
    };
    fn build_family(head: &[&str], existing: &[String]) -> Vec<String> {
        let mut out = Vec::with_capacity(existing.len() + head.len());
        for name in head.iter().copied().chain(existing.iter().map(String::as_str)) {
            if !out.iter().any(|x| x == name) {
                out.push(name.to_owned());
            }
        }
        out
    }
    let existing_prop = fonts
        .families
        .get(&egui::FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    fonts.families.insert(
        egui::FontFamily::Proportional,
        build_family(&[primary, "Inter", "Hack"], &existing_prop),
    );
    let existing_mono = fonts
        .families
        .get(&egui::FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();
    let mono_head: &[&str] = if primary == "System-UI" {
        &["Hack", "System-UI", "Inter"]
    } else {
        &["Hack", "Inter"]
    };
    fonts.families.insert(
        egui::FontFamily::Monospace,
        build_family(mono_head, &existing_mono),
    );
    ctx.set_fonts(fonts);
}

#[cfg(test)]
pub(crate) fn configure_fonts(ctx: &egui::Context) {
    configure_fonts_for(ctx, "inter");
}

/// The application id: the compositor names the window by it and matches it to the menu entry
/// (Wayland; without one GNOME calls the app "Unknown"). The same string as the Mac bundle id
/// (packaging/build_macos_app.sh) and the Linux menu entry's StartupWMClass (packaging/linux).
const APP_ID: &str = "app.camset.editor";

/// Whether a window of `size` at `pos` (its top left corner) shows on a screen of `screen` whose corner is at 0, 0:
/// its title bar on the screen, and at least 100 points of it across.
fn place_on_screen(pos: [f32; 2], size: [f32; 2], screen: [f32; 2]) -> bool {
    pos.iter().chain(size.iter()).all(|v| v.is_finite())
        && pos[1] >= 0.0 && pos[1] <= screen[1] - 100.0
        && pos[0] + size[0] >= 100.0 && pos[0] <= screen[0] - 100.0
}

/// One undo/redo step across file A or file B, in chronological order.
#[derive(Clone)]
pub(crate) struct UndoEntry {
    pub(crate) src: Src,
    pub(crate) snapshot: CamSet,
}

/// The last edit that the next may join (a value being dragged): file, slots, and timestamp.
type LastEdit = (Src, Vec<(usize, Slot)>, std::time::Instant);

/// A camera-exact drill-down sub-view opened inside a group column ("Color/Tone" -> PP1/ST parameters
/// or side-by-side comparison table) in the "As on the camera" layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum GroupSubView {
    OptionPage {
        tab: String,
        group: String,
        owner_key: String,
        owner_name: String,
        option: String,
    },
    FamilyTable {
        tab: String,
        group: String,
        family_title: String,
    },
}

/// Deferred navigation jump to a target heading (e.g. between `Rec. Media Settings` and `Image Quality Settings`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PendingCrossJump(pub(crate) String);

/// One location visited in Edit mode for the Back / Forward navigation stack and clickable breadcrumbs.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct NavEntry {
    pub(crate) view: View,
    pub(crate) menu: Option<String>,
    pub(crate) group: Option<String>,
    pub(crate) item: Option<String>,
    pub(crate) item_key: Option<String>,
    pub(crate) item_head: Option<Vec<String>>,
    pub(crate) sub_view: Option<GroupSubView>,
}

/// How window size and position changes persist to `Prefs::window` / `Prefs::window_pos`.
#[derive(Clone, Copy, Debug, PartialEq)]
enum WindowSave {
    /// Track normal user resize/move events after a short debounce.
    Track,
    /// Send default inner size and centered position on the next frame, then settle briefly.
    PendingReset,
    /// Wait `frames` frames after a reset before recording the settled baseline, then stay idle until moved/resized.
    Hold { frames: u8, size: Option<[f32; 2]>, pos: Option<[f32; 2]> },
}

pub(crate) type SchemaMapKey = (u64, usize);
pub(crate) type ApartIndexCache = (SchemaMapKey, std::collections::HashMap<String, (usize, usize)>);
pub(crate) type SlotIndexCache = (SchemaMapKey, std::rc::Rc<std::collections::HashMap<Slot, Vec<usize>>>);
pub(crate) type ActivateCacheKey = (u64, usize, u64, u64, u8);
pub(crate) type ActivateCache = (ActivateCacheKey, std::collections::HashMap<(usize, Slot, i64), Option<String>>);
pub(crate) type TitleCacheKey = (u64, Mode, Option<(u64, u64)>, Option<(u64, u64)>, bool, bool, bool);
pub(crate) type MemCardsCacheKey = (u64, usize, u64, u64, Vec<usize>, Vec<usize>, Option<String>, bool, bool, bool, Vec<(String, String)>);
pub(crate) type DrillOwnersCache = (SchemaMapKey, std::collections::HashSet<Vec<String>>);
pub(crate) type RecMediaIqCache = ((u64, usize, usize, bool), Option<usize>);
pub(crate) type DocEditLinesKey = (u64, usize, u64, u64, usize, usize, (bool, bool, bool));
pub(crate) type DocEditLinesCache = (DocEditLinesKey, std::rc::Rc<Vec<EditLine>>);
pub(crate) type EditEntriesKey = (
    u64,
    usize,
    Option<(u64, u64)>,
    usize,
    Option<String>,
    String,
    bool,
    (bool, bool, bool, bool, bool),
    Vec<i64>,
);
pub(crate) type EditEntriesCache = (EditEntriesKey, Vec<BarEntry>);
pub(crate) type SearchHitsLenKey = (
    u64,
    usize,
    Option<(u64, u64)>,
    usize,
    Option<String>,
    String,
    Option<String>,
    (bool, bool, bool),
    Vec<i64>,
);
pub(crate) type SearchHitsLenCache = (SearchHitsLenKey, usize);
pub(crate) type CompareSidebarKey = (
    u64,
    usize,
    Option<(u64, u64)>,
    Option<(u64, u64)>,
    Option<String>,
    Vec<Col>,
    Option<String>,
    String,
    (bool, bool, bool, bool),
    Vec<i64>,
);
pub(crate) type CompareSidebarCache = (CompareSidebarKey, Option<Vec<usize>>, Vec<BarEntry>);
#[derive(Clone, PartialEq)]
pub(crate) struct MatrixMetricsKey {
    pub(crate) schema_gen: u64,
    pub(crate) settings_len: usize,
    pub(crate) rows_ptr: usize,
    pub(crate) rows_len: usize,
    pub(crate) doc_a: Option<(u64, u64)>,
    pub(crate) doc_b: Option<(u64, u64)>,
    pub(crate) base_sig: Option<String>,
    pub(crate) cols: Vec<Col>,
    pub(crate) cmp_menu: Option<String>,
    pub(crate) search: String,
    pub(crate) diff_filter: DiffFilter,
    pub(crate) three_filter: ThreeFilter,
    pub(crate) flags: (bool, bool, bool, bool),
    pub(crate) cmp_kept: Option<(String, String)>,
    pub(crate) body_size_bits: u32,
    pub(crate) applied_font: String,
    pub(crate) files_key: Vec<i64>,
}
pub(crate) type MatrixMetricsCache = (MatrixMetricsKey, std::rc::Rc<Vec<RowInfo>>, std::rc::Rc<Vec<usize>>, f32);

struct DerivedCaches {
    /// Cached link filesystem snapshot (`creds_note`, managed probe status, outdated check) to avoid per-frame disk I/O.
    link_fs_cache: std::cell::RefCell<Option<camera::connect::LinkFsCache>>,
    /// Cached `runs/` proof-viewer discovery result `(checked_at, camera_key, value)`.
    proof_viewer_cache: std::cell::RefCell<Option<(std::time::Instant, String, Option<ProofViewer>)>>,
    /// Cached Base `CamSet` layout signature `(sections_ptr, sections_len, sig)`.
    base_sig_cache: std::cell::RefCell<Option<(usize, usize, String)>>,
    /// What is worked out per camera menu (`listed`, `rank_in`), kept until what it was worked out for changes.
    menus_cache: std::cell::RefCell<MenuCache>,
    /// Compare rows worked out for a (definition, search, tab, Expert mode), newest last: they are kept until one
    /// of those changes, not worked out again on every frame.
    rows_cache: std::cell::RefCell<Vec<(RowsKey, std::rc::Rc<Vec<Row>>)>>,
    /// Each setting's position in the camera's order (`menu_rank`), worked out once per definition (its generation).
    rank_cache: std::cell::RefCell<Option<(u64, MenuRank)>>,
    /// The groups the camera's menus hold (`placed_groups`), worked out once per definition (its generation).
    placed_cache: std::cell::RefCell<Option<(u64, PlacedGroups)>>,
    /// The Record map's and the Unmapped page's rows, worked out once per state of the file, not on every frame.
    records_cache: std::cell::RefCell<Option<(RecordsKey, std::rc::Rc<Vec<RecordRow>>)>>,
    /// Each record's setting by (memory set, record number), and the fields known inside array records, worked out
    /// once per definition (its generation) in place of a search through every setting for each record.
    setting_index: std::cell::RefCell<Option<(u64, SettingIndex)>>,
    /// Each setting's index among the definition's settings by its key (`App::index_of_key`), made once per definition
    /// (its generation).
    key_index: std::cell::RefCell<Option<(u64, std::collections::HashMap<String, usize>)>>,
    /// Index from family owner key -> `(switch_setting_idx, keeps_apart_idx)` for O(1) `App::switch_of`.
    apart_index: std::cell::RefCell<Option<ApartIndexCache>>,
    /// Index from `(id, index)` slot -> setting indices for O(1) slot lookups.
    slot_index: std::cell::RefCell<Option<SlotIndexCache>>,
    /// Cached `edit_lines(&doc.original, &doc.edited)` for the active file state.
    edit_lines_cache: std::cell::RefCell<Option<DocEditLinesCache>>,
    /// Cached Edit sidebar menu entries and search match count.
    edit_entries_cache: std::cell::RefCell<Option<EditEntriesCache>>,
    search_hits_len_cache: std::cell::RefCell<Option<SearchHitsLenCache>>,
    /// Cached Compare sidebar differences and entries, and matrix row info / column width metrics.
    compare_sidebar_cache: std::cell::RefCell<Option<CompareSidebarCache>>,
    matrix_metrics_cache: std::cell::RefCell<Option<MatrixMetricsCache>>,
    /// Cached IQ Recording Media setting key `(schema_gen, settings_len, target, expert_hidden)`.
    rec_media_iq_cache: std::cell::RefCell<Option<RecMediaIqCache>>,
    /// Cached parsed factory sample `.DAT` (`camera.sample`) for Picture Profile Reset defaults.
    sample_camset_cache: std::cell::RefCell<Option<(PathBuf, Option<camset::CamSet>)>>,
    fields_cache: std::cell::RefCell<Option<FieldsEntry>>,
    /// The number of edited values the camera may not take (`acceptance_issues`), for a state of the file and a
    /// definition: the page asks for it every few seconds.
    issues_count: std::cell::Cell<Option<((u64, u64), usize)>>,
    issues_count_b: std::cell::Cell<Option<((u64, u64), usize)>>,
    /// Compare: the height of a row as last drawn, for the rows off screen, which only keep their place.
    matrix_row_h: std::cell::Cell<f32>,
    /// History window: the lines of each undo step, worked out once per step (index = step).
    history_cache: std::cell::RefCell<Vec<(HistKey, std::rc::Rc<Vec<EditLine>>)>>,
    /// Whether the camera link program was found, and when it was last looked for (`have_helper`).
    helper_seen: std::cell::Cell<Option<(std::time::Instant, bool)>>,
    /// Cached `activate_blocked_why` verdicts per `(schema_gen, settings_len, doc_opened, doc_rev, flags)`.
    activate_cache: std::cell::RefCell<Option<ActivateCache>>,
    /// Cached `drill_pages_in` fast-path index `(schema_gen, settings_len) -> family owner row paths`.
    drill_owners_cache: std::cell::RefCell<Option<DrillOwnersCache>>,
    /// Cached `memory_summary_cards_refs` entries for the active doc state.
    mem_cards_cache: std::cell::RefCell<Vec<(MemCardsCacheKey, Vec<pages::memories::MemorySummaryCard>)>>,
    /// Last viewport title inputs and string sent to the OS window (`ViewportCommand::Title`).
    last_title_key: Option<TitleCacheKey>,
    last_title: String,
}
impl Default for DerivedCaches {
    fn default() -> Self {
        Self {
            link_fs_cache: Default::default(),
            proof_viewer_cache: Default::default(),
            base_sig_cache: Default::default(),
            menus_cache: Default::default(),
            rows_cache: Default::default(),
            rank_cache: Default::default(),
            placed_cache: Default::default(),
            records_cache: Default::default(),
            setting_index: Default::default(),
            key_index: Default::default(),
            apart_index: Default::default(),
            slot_index: Default::default(),
            edit_lines_cache: Default::default(),
            edit_entries_cache: Default::default(),
            search_hits_len_cache: Default::default(),
            compare_sidebar_cache: Default::default(),
            matrix_metrics_cache: Default::default(),
            rec_media_iq_cache: Default::default(),
            sample_camset_cache: Default::default(),
            fields_cache: Default::default(),
            issues_count: Default::default(),
            issues_count_b: Default::default(),
            matrix_row_h: std::cell::Cell::new(22.0),
            history_cache: Default::default(),
            helper_seen: Default::default(),
            activate_cache: Default::default(),
            drill_owners_cache: Default::default(),
            mem_cards_cache: Default::default(),
            last_title_key: None,
            last_title: window_title(),
        }
    }
}

#[derive(Default)]
struct FtpWorkspace {
    /// Open encrypted FTP transfer settings (`FTPSET.DAT`) document, selection, and modals.
    ftp_doc: Option<camset_editor::ftpset::FtpDoc>,
    ftp_server: usize,
    ftp_reveal_all: bool,
    ftp_revealed: std::collections::HashSet<(u16, usize)>,
    ftp_live_revealed: std::collections::HashSet<(usize, String)>,
    ftp_unlock: Option<pages::ftp::FtpUnlockModal>,
    ftp_save_prompt: Option<pages::ftp::FtpSaveModal>,
    ftp_save_pw: Option<String>,
    ftp_write_confirm: bool,
    ftp_job_pw: Option<String>,
    ftp_job_servers: Vec<camset_editor::ftpset::LiveFtpServer>,
    /// Uploaded CASE container bytes awaiting an unlock password from the Web UI: `(filename, bytes)`.
    web_ftp_pending: Option<(String, Vec<u8>)>,
    /// Failed Web FTP unlock attempt counter & timestamp for throttling brute-force guesses.
    ftp_unlock_fails: (u32, Option<std::time::Instant>),
}

#[derive(Default)]
struct DetailKeyState {
    /// Keyboard cursor and activation state inside the right detail panel (`Focus::Detail`).
    detail_cursor: std::cell::Cell<Option<usize>>,
    detail_key_step: std::cell::Cell<i32>,
    detail_key_activate: std::cell::Cell<bool>,
    detail_scroll_cursor: std::cell::Cell<bool>,
    detail_scrolled: std::cell::Cell<bool>,
    detail_pane_sub: std::cell::Cell<bool>,
    detail_sub_kind: std::cell::Cell<DetailSubKind>,
    detail_key_x: std::cell::Cell<i32>,
    detail_key_val_step: std::cell::Cell<i32>,
    detail_sub_cursor: std::cell::Cell<Option<usize>>,
    detail_sub_scroll: std::cell::Cell<bool>,
    detail_next_focus: std::cell::Cell<Option<(Focus, bool)>>,
    /// Scoped Expand all / Collapse all trigger for collapsible parameter groups in `hybrid_detail_panel`.
    inline_fold_cmd: std::cell::Cell<Option<bool>>,
    /// Bounds of the right `Detail` panel and the last focused widget inside a `CustomPanel`.
    detail_panel_rect: std::cell::Cell<Option<egui::Rect>>,
    detail_prev_widget: std::cell::Cell<Option<egui::Id>>,
    detail_first_widget: std::cell::Cell<Option<egui::Id>>,
    detail_custom_cursor: std::cell::Cell<Option<egui::Id>>,
    detail_custom_arrow_frame: std::cell::Cell<bool>,
    detail_editing_widget: std::cell::Cell<Option<egui::Id>>,
    detail_ctx_custom_head: std::cell::RefCell<Option<Vec<String>>>,
    detail_action_focus: std::cell::Cell<Option<egui::Id>>,
}

#[derive(Default)]
struct CopyTxnState {
    /// Settings a copy left alone, by why (`copy_row`, `Left`); `apply` says how many.
    copy_skipped: std::cell::Cell<Left>,
    /// The keys of the rows a copy over rows goes over (`copying_over`), until `apply`: a fraction's part whose other part
    /// is not among them is left (`copy_row`).
    copy_shown: std::cell::RefCell<Option<std::collections::HashSet<String>>>,
    /// Staged My Menu append placements `(src, page, item, code)` during a batch copy (`copying_over`),
    /// overlaid by `mymenu_pages_for` until `apply` so consecutive rows append cleanly without collisions.
    mymenu_staged: std::cell::RefCell<Vec<(Src, usize, usize, i64)>>,
    /// The actions `apply` takes next are a copy of several rows at once (`pin_families`), from another file (`Some(None)`)
    /// or from a set of file A (`Some(Some(set))`: a memory recalled or registered): only then does a Set to the value a
    /// record holds pass the lock guard, and a refusal says what to do about the copy.
    rows_copied: std::cell::Cell<Option<Option<usize>>>,
    /// The places (set, slot) the rows of that copy set themselves, before `pin_families` pins the rest: a switch that
    /// keeps copies apart, changed by the copy, asks first unless they set its whole family (`untick_ask`).
    rows_set: std::cell::RefCell<Vec<(usize, Slot)>>,
    /// What the last step `apply` made moved besides what it was asked, to keep two limits in order (`limit_moves`):
    /// each place moved (set, setting index) and the words that say so, for the page's reply and its status line.
    limits_moved: (Vec<(usize, usize)>, Option<String>),
    /// The window's changes held back by the question before a switch that keeps copies apart is unticked
    /// (`hold_untick`), until it is answered (`untick_window`), plus any queued follow-up prompt.
    untick_pending: Option<UntickPending>,
    untick_more: Vec<UntickPending>,
    /// The last edit that the next may join (a value being dragged): its file, its slots and when, so a drag is one undo step.
    last_edit: Option<LastEdit>,
}

/// Active file-scope selection for Compare's 2-axis `Files:` × `Presets:` bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum CmpScope {
    #[default]
    Auto,
    A,
    B,
    AB,
    BaseA,
    BaseB,
    BaseAB,
}

struct CompareAndMemState {
    three_filter: ThreeFilter,
    /// Compare view: the row the difference cursor is on (index into the rows shown), the focused
    /// column index, the focused tab/group heading (`Some((tab, group_or_empty))` when a heading is
    /// selected instead of a row), a row to scroll into view on the next frame, and a pending
    /// Next/Previous difference step from the keyboard.
    diff_cursor: Option<usize>,
    cmp_col: usize,
    cmp_head: Option<(String, String)>,
    cmp_drag_col: Option<usize>,
    scroll_to_row: Option<usize>,
    diff_step: i32,
    /// Compare view: 1-frame keyboard navigation step, cell activation, entry into matrix, and soft scroll flags.
    cmp_nav_y: i32,
    cmp_nav_activate: bool,
    cmp_enter_matrix: bool,
    cmp_scroll_soft: bool,
    /// Compare view: active in-place value picker popup id and 1-frame Left/Right step inside numeric pickers.
    cmp_picker_id: std::cell::Cell<Option<egui::Id>>,
    cmp_picker_x_step: std::cell::Cell<i32>,
    /// Compare's "Open in Edit" (`open_in_edit_from_compare`): where it went and the row it came from, while Edit
    /// offers "← Back to Compare"; and the row (tab, setting key) that Back puts under the difference cursor.
    from_compare: Option<FromCompare>,
    compare_row_to: Option<(String, String)>,
    /// The Compare row (tab, setting key) last changed with Compare's picker (`compare_picker`): kept shown while
    /// "Only rows that differ" or the three-way filter would now leave it out, so the rows and the difference cursor
    /// stay where they were; let go when one of those filters changes.
    cmp_kept: Option<(String, String)>,
    /// Compare view: one mark per row shown (for the minimap) and the rows currently on screen.
    mm_rows: Vec<RowMark>,
    mm_visible: Option<(usize, usize)>,
    /// Compare view: the tabs (tab, "") and groups (tab, group) folded shut.
    matrix_closed: std::collections::HashSet<(String, String)>,
    /// The Memories page's active bank/comparison mode, selected columns, tab filter, and last edited row key.
    mem_bank: memories::MemBank,
    mem_selected_slot: Option<usize>,
    mem_selected_slots: Option<Vec<usize>>,
    mem_cols: Option<Vec<memories::MemCol>>,
    mem_tab_filters: Option<Vec<String>>,
    mem_only_same: bool,
    mem_kept: Option<String>,
    /// The Memories page's groups folded, by "tab > group" (all open to start with, as the page has always been drawn).
    mem_closed: std::collections::HashSet<String>,
    /// The search the Memories page last opened its hits' groups for (`memories_view`): a new one opens them again.
    mem_search_seen: String,
    /// The Memories group whose row control had egui's focus last frame, so a fold that hides it gives the focus to the
    /// group's heading.
    mem_focus_group: Option<String>,
    /// Roving keyboard focus over Memories setup bars (`Shooting Mode:`, `M1–M3` slot cards, card actions, filters, categories).
    mem_bar_focus: Option<(usize, usize)>,
    mem_bar_focus_id: Option<egui::Id>,
    mem_bar_rows: std::cell::RefCell<Vec<Vec<egui::Id>>>,
    mem_bar_activate: std::cell::Cell<Option<egui::Id>>,
    mem_table_has_rows: std::cell::Cell<bool>,
    mem_at_top_stop: std::cell::Cell<bool>,
    mem_enter_table: bool,
    mem_resume_table: bool,
    mem_last_in_table: bool,
    mem_saved_bar: Option<(usize, usize, Option<egui::Id>)>,
    cmp_saved_bar: Option<(usize, usize, Option<egui::Id>)>,
    mem_nav_y: i32,
    mem_nav_x: i32,
    mem_nav_activate: bool,
    mem_col: usize,
    /// Compare mode: the Menu's entry shown, by its key (All settings, Main, My Menu, or a tab by its name), so a tab named
    /// as the Main page or My Menu is never taken for them.
    compare_entry: BarKey,
    matrix_only_diff: bool,
    matrix_only_same: bool,
    /// Beyond Compare shortcut (`Alt+Left` = -1 Copy Left, `Alt+Right` = +1 Copy Right on cursor row).
    cmp_key_copy: i32,
    /// Compare view: show every record in file order (mapped or not) instead of the settings list.
    compare_records: bool,
    /// Compare 2-axis `Files:` scope, column ordering (`Pair by slot` vs `Group by file`), Solo latch, and inline save form.
    cmp_scope: CmpScope,
    cmp_pair_by_slot: bool,
    cmp_solo: bool,
    cmp_preset_save_open: bool,
    cmp_preset_name: String,
    /// Roving keyboard focus over Compare header bars (`Files:`/`Order:`, `Presets:`, `Columns:`), excluding `Collapse all`/`Expand all`.
    cmp_bar_focus: Option<(usize, usize)>,
    cmp_bar_focus_id: Option<egui::Id>,
    cmp_bar_rows: std::cell::RefCell<Vec<Vec<egui::Id>>>,
    cmp_bar_activate: std::cell::Cell<Option<egui::Id>>,
    cmp_presets_row_idx: std::cell::Cell<usize>,
    cmp_matrix_has_rows: std::cell::Cell<bool>,
    cmp_at_top_stop: std::cell::Cell<bool>,
    /// Opt-in toggle for cross-file `Copy ALL settings` to include per-body `Set File Name`, `Title Name`, and `Exposure Std. Adjust`.
    include_per_body_copy: bool,
}

struct CameraLinkState {
    /// Which file (A or B) `self.link_ui.sent` was sent from, for `Verify` read-back and `retry_job`.
    sent_src: Src,
    camera_job: Option<CameraJob>,
    /// Outcome of the last camera action, shown until dismissed.
    camera_report: Option<CameraReport>,
    /// Most recent camera report, kept for clicking the bottom status pill even when quiet-link hides popups.
    last_camera_report: Option<CameraReport>,
    /// Skip spawning a toast for the next `log_status` when a quiet camera failure was surfaced directly in the status bar.
    suppress_toast_once: bool,
    /// Observational Wi-Fi / LAN link health check for the configured camera IP.
    net_health: Option<NetHealth>,
    net_check: Option<NetCheckJob>,
    show_connect: bool,
    connect_was_open: bool,
    login_edit_open: bool,
    connect_manual_open: Option<bool>,
    connect_tips_open: Option<bool>,
    /// Prompt shown after selecting a camera in Connect while File A is already open (Decision 5).
    connect_read_ask: bool,
    /// The setup steps ticked off (all set once a search finds a camera).
    connect_checks: Vec<bool>,
    /// The setup steps' card, the same in both windows that show the camera cards: open or folded, and the value of
    /// `steps_open` it last followed. It follows that rule when the rule changes, opens after a search that finds
    /// nothing, and otherwise stays as the person left it.
    steps_shown: bool,
    steps_rule: bool,
    /// Folding state for Known cameras in Settings > Camera link (defaults to non-empty).
    known_shown_settings: Option<bool>,
    /// Folding state for Camera link program (defaults to open when outdated or using a custom path).
    helper_shown: Option<bool>,
    link_state: LinkState,
    /// The camera's settings as last read (or read back), for the plain-language send summary.
    last_camera: Option<(String, CamSet)>,
    /// The Write window's read of the camera, made when it opens: what the write is compared with, and the copy kept
    /// for "Put the camera back" (`JobKind::BeforeWrite`).
    before_write: Option<BeforeWrite>,
    /// The camera's settings read just before the last write (local stamp, file): "Put the camera back".
    camera_backup: Option<(String, PathBuf)>,
    /// True when the most recent Send job skipped the pre-write camera read (no fresh backup kept).
    last_send_skipped_pre_read: bool,
    /// One-shot override set by clicking the inline `Skip read` button while a `BeforeWrite` read is spinning.
    skip_pre_read_once: bool,
    show_sdk_setup: bool,
    sdk_setup: SdkSetupState,
    discovered: Vec<Discovered>,
    discover_msg: String,
    /// The helper's own words about the last search when it found nothing or failed (shown in Expert mode).
    discover_detail: String,
    /// The helper's whole output from the last search, found rows included (shown in Expert mode only).
    discover_text: String,
    net_user: String,
    net_pass: String,
    /// The file last sent to the camera, for the read-back check after it restarts.
    sent: Option<(PathBuf, CamSet)>,
    /// The open file's revision when `sent` came from `send_with` (None for Put-the-camera-back), so retrying a
    /// failed write refuses if the file was edited, closed or became blocked meanwhile.
    sent_rev: Option<u64>,
    /// A file from disk whose edits the camera's read-back confirmed (its opening, its state, the file sent): while it
    /// stays in that state and nothing else is sent, its edits are on the camera but not saved to it (`edits_on_camera`).
    on_camera: Option<(Src, u64, u64, PathBuf)>,
    /// The next read opens as file B beside the edits ("Compare with what the camera holds"); `run_job` takes it.
    read_as_b: bool,
    /// The read-back after a write is tried again (`retry_job`): `run_job` reads at once, with no wait for a restart.
    read_back_now: bool,
}

/// Responsive-push viewport width breakpoint for the Sony-style collapsible left rails:
/// both `Menu` and `Subgroups` default to `AutoExpand` at all widths until pinned or collapsed;
/// `>= 1100 pt` expands inline (pushing middle pane right) while `< 1100 pt` floats over the middle pane.
pub(crate) const GROUPS_RAIL_AUTO_BREAKPOINT: f32 = 1100.0;
const NAV_RAIL_HOVER_OPEN_S: f64 = 0.20;
const NAV_RAIL_HOVER_CLOSE_S: f64 = 0.25;

impl Default for NavRailState {
    fn default() -> Self {
        Self {
            kbd_expand_tabs: false,
            kbd_expand_groups: false,
            hover_expand_tabs: false,
            hover_expand_groups: false,
            tabs_enter_at: None,
            tabs_leave_at: None,
            groups_enter_at: None,
            groups_leave_at: None,
            tabs_rect: None,
            tabs_flyout_rect: None,
            groups_rect: None,
            groups_flyout_rect: None,
            collapsed_tabs_pill: None,
            collapsed_groups_pill: None,
            show_collapsed_pill: false,
            last_viewport_w: None,
            menu_bar_focus: false,
            hover_saved_focus: None,
            hover_suppressed_until_move: true,
            last_hover_pos: None,
            groups_wheel_accum: 0.0,
            groups_wheel_cross_at: None,
            last_detail_layout_sig: None,
            detail_drag_origin_w: None,
            detail_fit_to_mid: false,
            detail_panel_id: None,
            detail_split_top_id: None,
            detail_ctx_split_top_id: None,
        }
    }
}

pub(crate) struct NavRailState {
    pub(crate) kbd_expand_tabs: bool,
    pub(crate) kbd_expand_groups: bool,
    pub(crate) hover_expand_tabs: bool,
    pub(crate) hover_expand_groups: bool,
    pub(crate) tabs_enter_at: Option<f64>,
    pub(crate) tabs_leave_at: Option<f64>,
    pub(crate) groups_enter_at: Option<f64>,
    pub(crate) groups_leave_at: Option<f64>,
    pub(crate) tabs_rect: Option<egui::Rect>,
    pub(crate) tabs_flyout_rect: Option<egui::Rect>,
    pub(crate) groups_rect: Option<egui::Rect>,
    pub(crate) groups_flyout_rect: Option<egui::Rect>,
    pub(crate) collapsed_tabs_pill: Option<(egui::Rect, String)>,
    pub(crate) collapsed_groups_pill: Option<(egui::Rect, String)>,
    pub(crate) show_collapsed_pill: bool,
    pub(crate) last_viewport_w: Option<f32>,
    pub(crate) menu_bar_focus: bool,
    pub(crate) hover_saved_focus: Option<Focus>,
    pub(crate) hover_suppressed_until_move: bool,
    pub(crate) last_hover_pos: Option<egui::Pos2>,
    pub(crate) groups_wheel_accum: f32,
    pub(crate) groups_wheel_cross_at: Option<std::time::Instant>,
    pub(crate) last_detail_layout_sig: Option<(i32, Option<i32>, Option<i32>)>,
    pub(crate) detail_drag_origin_w: Option<f32>,
    pub(crate) detail_fit_to_mid: bool,
    pub(crate) detail_panel_id: Option<egui::Id>,
    pub(crate) detail_split_top_id: Option<egui::Id>,
    pub(crate) detail_ctx_split_top_id: Option<egui::Id>,
}

impl NavRailState {
    pub(crate) fn clear_temp(&mut self) {
        self.kbd_expand_tabs = false;
        self.kbd_expand_groups = false;
        self.hover_expand_tabs = false;
        self.hover_expand_groups = false;
        self.tabs_enter_at = None;
        self.tabs_leave_at = None;
        self.groups_enter_at = None;
        self.groups_leave_at = None;
        self.tabs_flyout_rect = None;
        self.groups_flyout_rect = None;
        self.show_collapsed_pill = false;
    }
}

struct App {
    /// The camera definition the open file is read with (`Schema::default()`, no definition, before one is picked).
    schema: Schema,
    /// Every definition found, the shipped ones and the user's, to pick from per file.
    defs: Definitions,
    /// Add definition…: a definition whose file name the user's folder holds already (its path, and the name it
    /// goes by), waiting for the answer to "Replace it?".
    def_replace: Option<(PathBuf, String)>,
    prefs: Prefs,
    /// Font slug last loaded into `egui::Context::set_fonts` so runtime changes apply cleanly once.
    applied_font: String,
    /// Visual theme, highlight spec, density, zoom bits, and button line-height bits last applied to `egui::Context`.
    applied_style: Option<(tone::ThemeId, tone::HighlightSpec, u8, u32, u32)>,
    /// Desktop UI context captured on frame 1 so background worker threads can wake the window immediately on completion.
    egui_ctx: Option<egui::Context>,
    /// Transient hover-intent & bounding rects for the collapsible Sony-style left navigation rail.
    nav_rail: NavRailState,
    show_settings: bool,
    settings_tab: SettingsTab,
    /// Pending inline confirmation in Settings > Appearance > Reset to defaults.
    settings_reset_ask: Option<settings::ResetAsk>,
    /// Settings comes over the other windows, unfolded, at its next frame (`open_about`, the status bar's version).
    raise_settings: bool,
    /// Snapshots of file A or file B before each edit (undo) and after each undo (redo), in chronological order.
    undo: Vec<UndoEntry>,
    redo: Vec<UndoEntry>,
    /// Which file (A or B) plain `Action`s, `save_file_dialog`, `apply_one` and `confirmed_write` apply to right now.
    undo_src: Src,
    /// Which file (A or B) the Save/Write review window is inspecting.
    review_src: Src,
    /// Which file (A or B) `show_unchecked` ("Edit anyway…") applies to.
    unchecked_src: Src,
    /// Which file (A or B) `show_draft_unlock` ("Edit draft anyway…") applies to.
    draft_unlock_src: Src,
    focus: Focus,
    /// The window before a save or a write (`Review`), with the edited values the camera may refuse.
    pending: Option<(Review, Vec<Issue>)>,
    show_history: bool,
    show_backups: bool,
    show_samples: bool,
    pub(crate) show_write_safety_tip: bool,
    pub(crate) allow_unreg_write: bool,
    /// The window that turns editing on for a file from a firmware not checked.
    show_unchecked: bool,
    /// The window that turns editing on for settings from an unverified draft definition.
    show_draft_unlock: bool,
    /// Deferred click trigger from inside `detail_panel` to open `show_draft_unlock` for file A.
    open_draft_unlock: std::cell::Cell<bool>,
    /// Deferred click trigger from inline cards or `detail_panel` to enable `Unlock unproved edits`.
    unlock_unproved_req: std::cell::Cell<bool>,
    /// The Backups window's list, read when it opens.
    backups: Vec<Backup>,
    /// The question asked before unsaved edits would be lost (`guard`): what happens once they are dealt with.
    unsaved_ask: Option<Replace>,
    /// Save As was chosen in that question: what happens once the save has succeeded.
    after_save: Option<Replace>,
    /// Confirming `Review::Save` saves directly to `doc.path` instead of opening Save As.
    review_in_place: bool,
    /// Queued files to save sequentially (e.g., Save All across A and B in Compare mode).
    save_queue: std::collections::VecDeque<Src>,
    /// The window may close: the question was answered, or nothing would be lost.
    close_ok: bool,
    /// The file as the Write window checked it (`revision`): Write to camera refuses any other.
    review_rev: Option<u64>,
    /// When the window's size last changed, while that size is not saved yet (it is once it stays put a second).
    window_changed: Option<std::time::Instant>,
    /// The window's place from the last session, put back on one of the first frames (`restore_place`).
    place_to_restore: Option<([f32; 2], u32)>,
    /// Suppress overwriting `window` / `window_pos` right after resetting layout defaults.
    window_save: WindowSave,
    /// Windows title-bar drag subclass guard (removed cleanly on exit / window destroy).
    win_drag: WinDragGuard,
    /// Session tuple captured on "Reset all preferences" so session metadata stays cleared until navigation or file open.
    session_reset_at: Option<(bool, usize, String)>,
    doc: Option<Doc>,
    compare: Option<Doc>,
    /// Three-way compare: the file both A and B started from.
    base: Option<(PathBuf, CamSet)>,
    /// Edit `All settings` view: tabs (tab, "") and groups (tab, group) folded shut, focused heading, 1-frame nav step, and scroll flag.
    all_closed: std::collections::HashSet<(String, String)>,
    all_head: Option<(String, String)>,
    all_nav_y: i32,
    all_scroll_to: bool,
    /// The view in front's own folds (a family group's table, the record
    /// map's records), all to fold (true) or all to open (false) as it is drawn this frame (`fold_all`, by the keys before
    /// the panel, or a button above them); dropped after the central panel, so it never acts on a later view. Each keeps
    /// its state where a click leaves it (egui's, the record map's).
    head_fold: Option<bool>,
    /// The control that had egui's focus when the fold keys were pressed, to have it back the next frame: egui moves the
    /// focus with an arrow whatever the modifiers (`fold_keys`).
    refocus: Option<egui::Id>,
    target: usize,
    mode: Mode,
    view: View,
    /// The camera's menu the window shows, as last picked (`set_menu`, a jump) for a set and an opening of the file;
    /// None, or picked for another, the one the set edited opens on (`menu_shown`).
    menu: Option<MenuChoice>,
    /// Welcome screen keyboard selection index and activation flag (cards, recent files, sample cameras).
    welcome_idx: usize,
    welcome_activate: std::cell::Cell<bool>,
    /// Widget IDs of the TopBar `Edit` and `Compare` mode buttons so plain arrow/Tab navigation never gets trapped on them.
    top_mode_ids: std::cell::Cell<[Option<egui::Id>; 2]>,
    /// Roving keyboard focus across TopBar Row 1 (main toolbar) and Row 2 (context/filter bar).
    pub(crate) top_bar_focus: Option<TopBarFocusState>,
    pub(crate) top_bar_locked_id: std::cell::Cell<Option<egui::Id>>,
    pub(crate) top_bar_activate_id: std::cell::Cell<Option<egui::Id>>,
    pub(crate) top_row1_ids: std::cell::RefCell<Vec<egui::Id>>,
    pub(crate) top_row2_ids: std::cell::RefCell<Vec<egui::Id>>,
    pub(crate) top_menu_triggers: std::cell::Cell<TopMenuTriggers>,
    /// True when any `egui` popup, context menu, or tracked `menu_button` menu was open entering this frame.
    had_popup_open_this_frame: bool,
    /// Main page: movie tiles instead of stills, the tile/row last focused, and keyboard state for tile popups.
    main_set: usize,
    main_focus: Option<String>,
    main_row_idx: Option<usize>,
    main_row_col: usize,
    main_last_tile_idx: Option<usize>,
    main_popup_id: std::cell::Cell<Option<egui::Id>>,
    main_popup_cursor: std::cell::Cell<Option<usize>>,
    main_popup_step: std::cell::Cell<i32>,
    main_key_activate: std::cell::Cell<bool>,
    main_key_val_step: std::cell::Cell<i32>,
    /// Selected group and item in the menu columns (item = setting name within the group).
    group: Option<String>,
    item: Option<String>,
    /// Which of the rows named `item` is meant when its group holds two of that name in different places on the
    /// camera ("Fixed Speed REC" under Remote Zoom Speed and under Custom Key Z. Speed): a key of one of its
    /// settings. Ignored when only one row bears the name, so a jump that sets `item` alone still lands.
    item_key: Option<String>,
    /// Active `lines` index when the same setting appears under multiple branches (`also_rows`, such as Subject
    /// Recognition's `Auto > Animal`, `Animal/Bird > Animal: Detailed Setting`, and `Animal`), so keyboard stepping
    /// stays in the user's branch instead of jumping back to the first copy.
    item_line: Option<usize>,
    /// A row of the camera's menu that holds others, chosen in the items column in place of a setting (its labels, as
    /// `fold_key` takes them): Up and Down stop on it, Enter or Space folds or shows what it holds, Left folds it and
    /// Right shows it. Any setting chosen clears it (`select`).
    item_head: Option<Vec<String>>,
    /// A camera-only menu row (`Line::NoRecord`) currently chosen in the items column (shown with its context in
    /// the detail panel): cleared when any setting or heading is chosen (`select`).
    item_no_record: Option<(String, usize, i64)>,
    /// The camera's rows folded in the "As on the camera" layout, by tab, group and labels (`fold_key`). A definition
    /// starts with every opener folded (`all_fold_keys`), so each group opens as the camera's flush top rows; opening
    /// one shows its rows indented under it, in place, and takes its key out.
    folded: std::collections::HashSet<String>,
    /// The sub-choice opened from a search, F3, All edits, Compare or the history while the rows are laid out as on
    /// the camera (`menu_rows::beside_owner`): its owner's row is chosen and the detail panel marks its box, by key.
    sub_focus: Option<String>,
    /// The detail panel is still to scroll to `sub_focus`'s box (once, the frame it is drawn).
    sub_scroll: std::cell::Cell<bool>,
    /// The page an option's link asked to open ("Open the PP1 page", `option_choice_ui`), by a setting on it: opened
    /// by `apply`, after the frame that drew the link (`open_page_of`).
    open_page: std::cell::RefCell<Option<String>>,
    /// Active drill-down sub-view inside the current tab & group (`GroupSubView`), in the camera layout.
    sub_view: Option<GroupSubView>,
    /// An option's parameter page queued by clicking `›` in the detail panel: `(owner_key, owner_name, option)`.
    open_drill: std::cell::RefCell<Option<(String, String, String)>>,
    /// Which drillable option's parameters are currently shown in the bottom half of the right inspector, keyed by owner setting key.
    inspect_opt: std::cell::RefCell<std::collections::HashMap<String, String>>,
    /// A family comparison table queued by clicking "Compare all in table" in the detail panel.
    open_table: std::cell::RefCell<Option<String>>,
    /// Persistent Back / Forward history stack in Edit mode (`nav_go_back` / `nav_go_forward`).
    nav_back: Vec<NavEntry>,
    nav_forward: Vec<NavEntry>,
    nav_tracking: bool,
    pending_cross_jump: Option<PendingCrossJump>,
    /// Horizontal option/filter strip & 2D grid navigation inside `Focus::Items`.
    item_strip: Option<ItemStrip>,
    items_horiz_step: i32,
    items_activate: bool,
    items_has_grid_row: std::cell::Cell<bool>,
    cross_col: usize,
    search: String,
    only_changed: bool,
    show_raw: bool,
    allow_raw_edits: bool,
    /// Offer values no proof on the camera established (`Setting::established`; the camera may refuse a file holding one).
    allow_unobserved: bool,
    status: String,
    /// Compare view: columns (the first is the baseline) and whether to hide identical rows.
    cols: Vec<Col>,
    /// Test hook: CAMSET_SCREENSHOT=out.png saves a screenshot of the window and quits.
    screenshot: Option<(String, u32)>,
    /// The web page's server while it is on, why it last failed to start, and a start waiting for
    /// the first frame (it needs the window's context).
    web: Option<web::WebServer>,
    web_error: String,
    web_start_pending: bool,
    /// Deferred web server restart/code rotation executed right after replying to `/api/web_server`.
    pending_web_action: Option<(std::time::Instant, web::PendingWebAction)>,
    /// CLI-requested web server startup parameters (bind address, port, and whether to print the code link once).
    web_cli: Option<WebCliStart>,
    /// The web page's Write, from its read of the camera until it writes or the read ends it (`WebWrite`).
    web_write: Option<WebWrite>,
    /// File dialogs run on a helper thread (`ask`) and their answers come back here; one is open
    /// while `dialog_open` is set, and further requests wait for it.
    dialog_tx: std::sync::mpsc::Sender<(DialogKind, Option<PathBuf>)>,
    dialog_rx: std::sync::mpsc::Receiver<(DialogKind, Option<PathBuf>)>,
    dialog_open: bool,
    /// Counts each change of camera definition, so what was worked out from one is not reused for another.
    schema_gen: u64,
    /// The file from a camera no definition covers that the status line last spoke about (`note_foreign`).
    foreign_noted: Option<PathBuf>,
    /// The status line's last messages, oldest first (local time, text), at most `STATUS_LOG` of them, the last
    /// one logged, and whether the window listing them is open. A message that matters also shows as a toast
    /// for a while (`toast`, with when it came).
    status_log: Vec<(String, String)>,
    status_seen: String,
    status_tone: status::StatusTone,
    show_log: bool,
    toast: Option<(String, std::time::Instant)>,
    /// The journal of the open file's unsaved edits (`recovery`), kept while they are not saved.
    journal: recovery::Journal,
    journal_b: recovery::Journal,
    /// Journals an earlier session left (it stopped with edits not saved), offered one at a time, newest first.
    recovered: Vec<recovery::Found>,
    /// Dismissed the recovered-edits prompt via Escape for this session without deleting the journal files.
    recovery_dismissed: bool,
    /// Settings > About > Changes: the changelog's window is open.
    show_changes: bool,
    /// Derived read/layout caches (`Cell`/`RefCell`) invalidated by schema or document generation.
    caches: DerivedCaches,
    /// Open encrypted FTP transfer settings (`FTPSET.DAT`) workspace and modals.
    ftp: FtpWorkspace,
    /// Keyboard cursor and activation state inside the right detail panel.
    detail_nav: DetailKeyState,
    /// Transactional copy-batch and untick-confirmation state.
    copy_txn: CopyTxnState,
    /// Compare matrix and Memories page navigation/filter state.
    cmp_mem: CompareAndMemState,
    /// Camera link connection, discovery, backup, and SDK setup state.
    link_ui: CameraLinkState,
}

impl App {
    #[cfg(test)]
    fn new(args: Vec<String>, prefs: Prefs) -> Self {
        Self::new_with_cli(CliOptions { files: args, ..Default::default() }, prefs)
    }

    #[cfg(test)]
    fn new_with_defs(args: Vec<String>, prefs: Prefs, defs: Definitions) -> Self {
        Self::new_with_cli_and_defs(CliOptions { files: args, ..Default::default() }, prefs, Some(defs))
    }

    fn new_with_cli(cli: CliOptions, prefs: Prefs) -> Self {
        Self::new_with_cli_and_defs(cli, prefs, None)
    }

    fn new_with_cli_and_defs(cli: CliOptions, prefs: Prefs, preloaded_defs: Option<Definitions>) -> Self {
        let args = cli.files;
        // no definition until a file picks one (`use_definition`)
        let schema = Schema::default();
        let first_tab = schema.tabs.first().cloned().unwrap_or_default();
        let show_raw = prefs.show_raw;
        let allow_raw_edits = prefs.expert && prefs.allow_raw_edits;
        let allow_unobserved = prefs.expert && prefs.allow_unobserved;
        let matrix_only_diff = prefs.matrix_only_diff;
        let steps = steps_open(prefs.cameras.len(), 0);
        let place_to_restore = prefs.window_pos.map(|p| (p, 0));
        let cols = vec![Col::a(0)];   // the definition picked for a file names the rest (`start_cols`)
        let (dialog_tx, dialog_rx) = std::sync::mpsc::channel();
        let rec_dir = Self::recovery_dir();
        let mut app = App {
            schema,
            defs: preloaded_defs.unwrap_or_else(Self::find_definitions),
            def_replace: None,
            prefs,
            applied_font: String::new(),
            applied_style: None,
            egui_ctx: None,
            nav_rail: NavRailState::default(),
            show_settings: false,
            settings_tab: SettingsTab::Appearance,
            settings_reset_ask: None,
            raise_settings: false,
            undo: Vec::new(),
            redo: Vec::new(),
            undo_src: Src::A,
            review_src: Src::A,
            unchecked_src: Src::A,
            draft_unlock_src: Src::A,
            focus: Focus::Tabs,
            pending: None,
            show_history: false,
            show_backups: false,
            show_samples: false,
            show_write_safety_tip: false,
            allow_unreg_write: false,
            show_unchecked: false,
            show_draft_unlock: false,
            open_draft_unlock: std::cell::Cell::new(false),
            unlock_unproved_req: std::cell::Cell::new(false),
            backups: Vec::new(),
            unsaved_ask: None,
            after_save: None,
            review_in_place: false,
            save_queue: Default::default(),
            close_ok: false,
            review_rev: None,
            window_changed: None,
            place_to_restore,
            window_save: WindowSave::Track,
            win_drag: WinDragGuard::none(),
            session_reset_at: None,
            doc: None,
            compare: None,
            base: None,
            all_closed: Default::default(),
            all_head: None,
            all_nav_y: 0,
            all_scroll_to: false,
            head_fold: None,
            refocus: None,
            target: 0,
            mode: Mode::Edit,
            view: View::Tab(first_tab),
            menu: None,
            welcome_idx: 0,
            welcome_activate: std::cell::Cell::new(false),
            top_mode_ids: std::cell::Cell::new([None, None]),
            top_bar_focus: None,
            top_bar_locked_id: std::cell::Cell::new(None),
            top_bar_activate_id: std::cell::Cell::new(None),
            top_row1_ids: std::cell::RefCell::new(Vec::new()),
            top_row2_ids: std::cell::RefCell::new(Vec::new()),
            top_menu_triggers: std::cell::Cell::new(TopMenuTriggers::default()),
            had_popup_open_this_frame: false,
            main_set: 0,
            main_focus: None,
            main_row_idx: None,
            main_row_col: 0,
            main_last_tile_idx: None,
            main_popup_id: std::cell::Cell::new(None),
            main_popup_cursor: std::cell::Cell::new(None),
            main_popup_step: std::cell::Cell::new(0),
            main_key_activate: std::cell::Cell::new(false),
            main_key_val_step: std::cell::Cell::new(0),
            group: None,
            item: None,
            item_key: None,
            item_line: None,
            item_head: None,
            item_no_record: None,
            folded: Default::default(),
            sub_focus: None,
            sub_scroll: Default::default(),
            open_page: Default::default(),
            sub_view: None,
            open_drill: Default::default(),
            inspect_opt: Default::default(),
            open_table: Default::default(),
            nav_back: Vec::new(),
            nav_forward: Vec::new(),
            nav_tracking: true,
            pending_cross_jump: None,
            item_strip: None,
            items_horiz_step: 0,
            items_activate: false,
            items_has_grid_row: std::cell::Cell::new(false),
            cross_col: 0,
            search: String::new(),
            only_changed: false,
            show_raw,
            allow_raw_edits,
            allow_unobserved,
            status: String::new(),
            cols,
            screenshot: std::env::var("CAMSET_SCREENSHOT").ok().map(|p| (p, 0)),
            web: None,
            web_error: String::new(),
            web_start_pending: false,
            pending_web_action: None,
            web_cli: cli.web.then(|| {
                let tls = match (cli.web_tls_cert, cli.web_tls_key) {
                    (Some(cert), Some(key)) => Some(web::WebTlsMode::Custom { cert, key }),
                    _ if cli.web_tls => Some(web::WebTlsMode::SelfSigned),
                    _ => None,
                };
                WebCliStart {
                    bind: web::WebBind::Addr(cli.web_bind.unwrap_or(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST))),
                    port: cli.web_port,
                    allow_ftp: cli.web_allow_ftp,
                    tls,
                    print_link: true,
                    transport_active: true,
                }
            }),
            web_write: None,
            dialog_tx,
            dialog_rx,
            dialog_open: false,
            schema_gen: 0,
            foreign_noted: None,
            status_log: Vec::new(),
            status_seen: String::new(),
            status_tone: status::StatusTone::Neutral,
            show_log: false,
            toast: None,
            journal: recovery::Journal::new(rec_dir.clone()),
            journal_b: recovery::Journal::new(rec_dir.clone()),
            recovered: recovery::list(&rec_dir, &recovery::running),
            recovery_dismissed: false,
            show_changes: false,
            caches: Default::default(),
            ftp: Default::default(),
            detail_nav: Default::default(),
            copy_txn: Default::default(),
            cmp_mem: CompareAndMemState {
                three_filter: ThreeFilter::All,
                diff_cursor: None,
                cmp_col: 0,
                cmp_head: None,
                cmp_drag_col: None,
                scroll_to_row: None,
                diff_step: 0,
                cmp_nav_y: 0,
                cmp_nav_activate: false,
                cmp_enter_matrix: false,
                cmp_scroll_soft: false,
                cmp_picker_id: std::cell::Cell::new(None),
                cmp_picker_x_step: std::cell::Cell::new(0),
                from_compare: None,
                compare_row_to: None,
                cmp_kept: None,
                mm_rows: Vec::new(),
                mm_visible: None,
                matrix_closed: Default::default(),
                mem_bank: Default::default(),
                mem_selected_slot: None,
                mem_selected_slots: None,
                mem_cols: None,
                mem_tab_filters: None,
                mem_only_same: false,
                mem_kept: None,
                mem_closed: Default::default(),
                mem_search_seen: String::new(),
                mem_focus_group: None,
                mem_bar_focus: None,
                mem_bar_focus_id: None,
                mem_bar_rows: std::cell::RefCell::new(Vec::new()),
                mem_bar_activate: std::cell::Cell::new(None),
                mem_table_has_rows: std::cell::Cell::new(false),
                mem_at_top_stop: std::cell::Cell::new(false),
                mem_enter_table: false,
                mem_resume_table: false,
                mem_last_in_table: false,
                mem_saved_bar: None,
                cmp_saved_bar: None,
                mem_nav_y: 0,
                mem_nav_x: 0,
                mem_nav_activate: false,
                mem_col: 0,
                compare_entry: BarKey::All,
                matrix_only_diff,
                matrix_only_same: false,
                cmp_key_copy: 0,
                compare_records: std::env::var("CAMSET_VIEW").is_ok_and(|v| v == "compare_records"),
                cmp_scope: CmpScope::Auto,
                cmp_pair_by_slot: true,
                cmp_solo: false,
                cmp_preset_save_open: false,
                cmp_preset_name: String::new(),
                cmp_bar_focus: None,
                cmp_bar_focus_id: None,
                cmp_bar_rows: std::cell::RefCell::new(Vec::new()),
                cmp_bar_activate: std::cell::Cell::new(None),
                cmp_presets_row_idx: std::cell::Cell::new(0),
                cmp_matrix_has_rows: std::cell::Cell::new(false),
                cmp_at_top_stop: std::cell::Cell::new(false),
                include_per_body_copy: false,
            },
            link_ui: CameraLinkState {
                sent_src: Src::A,
                camera_job: None,
                camera_report: None,
                last_camera_report: None,
                suppress_toast_once: false,
                net_health: None,
                net_check: None,
                show_connect: false,
                connect_was_open: false,
                login_edit_open: false,
                connect_manual_open: None,
                connect_tips_open: None,
                connect_read_ask: false,
                connect_checks: Vec::new(),
                steps_shown: steps,
                steps_rule: steps,
                known_shown_settings: None,
                helper_shown: None,
                link_state: LinkState::Untried,
                last_camera: None,
                before_write: None,
                camera_backup: None,
                last_send_skipped_pre_read: false,
                skip_pre_read_once: false,
                show_sdk_setup: false,
                sdk_setup: SdkSetupState::default(),
                discovered: Vec::new(),
                discover_msg: String::new(),
                discover_detail: String::new(),
                discover_text: String::new(),
                net_user: String::new(),
                net_pass: String::new(),
                sent: None,
                sent_rev: None,
                on_camera: None,
                read_as_b: false,
                read_back_now: false,
            },
        };
        app.web_start_pending = app.prefs.web_at_start || app.web_cli.is_some();
        if let Some(p) = args.first() {
            app.open(PathBuf::from(p));
        } else if app.prefs.reopen_last {
            // last session: files, mode, set being edited and the page shown
            let p = app.prefs.clone();
            if let Some(a) = p.last_a.as_ref().map(PathBuf::from).filter(|a| a.exists()) {
                app.open(a);
                if app.doc.is_some() {
                    app.target = app.doc.as_ref().map_or(0, |d| d.edited.clamp_target(p.target));
                    if let Some(b) = p.last_b.as_ref().map(PathBuf::from).filter(|b| b.exists()) {
                        app.open_compare(b);
                        if let Some(x) = p.last_base.as_ref().map(PathBuf::from).filter(|x| x.exists()) {
                            app.open_base(x);
                        }
                    }
                    app.mode = if p.compare_mode { Mode::Compare } else { Mode::Edit };
                    app.target = app.doc.as_ref().map_or(0, |d| d.edited.clamp_target(p.target));
                    if let Some(v) = p.view.as_deref().and_then(|k| View::from_key(k, p.expert, &app.schema.tabs)) {
                        app.view = v;
                    }
                }
            }
        }
        if let Ok(v) = std::env::var("CAMSET_VIEW") {
            match v.as_str() {
                "all" => app.view = View::All,
                "main" => app.view = View::Main,
                "changes" => app.view = View::Changes,
                "unmapped" => app.view = View::Unmapped,
                "records" => app.view = View::Records,
                "memories" => app.view = View::Memories,
                "mymenu" => app.view = View::MyMenu,
                "settings" => app.show_settings = true,
                "about" => app.open_about(),
                "settings_definitions" => { app.show_settings = true; app.settings_tab = SettingsTab::Definitions; }
                "settings_camera" => { app.show_settings = true; app.settings_tab = SettingsTab::Camera; }
                "write" | "write_reading" | "history" | "backups" | "connect" | "statuslog" => app.view = View::Main,
                "matrix" | "compare" | "compare_records" => app.mode = Mode::Compare,
                t => app.view = View::Tab(t.to_string()),
            }
        }
        if app.doc.is_some() && app.mode == Mode::Edit && app.view == View::Main {
            app.focus = Focus::Items;
            app.ensure_single_pane_selection();
        }
        if args.is_empty() || app.doc.is_some() {
            if let Some(p) = args.get(1) {
                app.open_compare(PathBuf::from(p));
            }
            if let Some(p) = args.get(2) {
                app.open_base(PathBuf::from(p));
            }
        }
        // test hook: CAMSET_DEMO_EDITS=1 edits a few settings of file A, so a screenshot shows how edits look
        if std::env::var_os("CAMSET_DEMO_EDITS").is_some() {
            let edits = app.demo_edits();
            app.apply(edits);
        }
        // test hook: some CAMSET_VIEW values also open a window over the file, for a screenshot of it
        match std::env::var("CAMSET_VIEW").as_deref() {
            Ok("write") => app.write_window_shot(false),
            Ok("write_reading") => app.write_window_shot(true),
            Ok("history") => app.show_history = true,
            Ok("backups") => { app.show_backups = true; app.backups = Self::list_backups(); }
            Ok("samples") => app.show_samples = true,
            Ok("sdk_setup") => app.open_sdk_setup(),
            Ok("connect") => app.link_ui.show_connect = true,
            Ok("statuslog") => {
                app.log_status();
                app.status = format!(
                    "Saved /Volumes/CARD/{}/CAMSET02.DAT with 4 change(s) (warning: 11 settings files in that folder; the camera lists only 10)",
                    app.card_folder()
                );
                app.log_status();
                app.show_log = true;
            }
            _ => {}
        }
        app
    }

    /// Test hook for a screenshot (CAMSET_VIEW=write or write_reading, with CAMSET_SCREENSHOT): the Write window as it
    /// shows once the camera was read, the camera stood for by the file as it was opened (before the demo edits), or
    /// while it is read. Nothing is read or written, and without a screenshot to take it does nothing.
    fn write_window_shot(&mut self, reading: bool) {
        let Some(d) = self.doc.as_ref().filter(|_| self.screenshot.is_some()) else { return };
        let (cam, path) = (d.original.clone(), d.path.clone());
        self.pending = Some((Review::Send, self.write_issues()));
        self.review_rev = self.revision();
        if reading {
            let result = std::sync::Arc::new(std::sync::Mutex::new(None));
            self.link_ui.camera_job = Some(CameraJob { kind: JobKind::BeforeWrite, started: std::time::Instant::now(), result, backup: None, agreed: None, as_b: false, timing: self.job_timing(), target: self.current_write_target(), skip_pre_read: false, skip_verify: false });
        } else {
            self.link_ui.before_write = Some(BeforeWrite { came: std::time::Instant::now(), path, cam, target: self.current_write_target() });
        }
    }

    /// A few edits for the CAMSET_DEMO_EDITS test hook: the next offered value of the first Main page settings
    /// that can be edited, in the live settings and in the first memory: one row each (none the camera keeps in more
    /// than one record, whose edit takes others with it).
    fn demo_edits(&self) -> Vec<Action> {
        let Some(doc) = &self.doc else { return Vec::new() };
        let Some(first_set) = self.schema.camera.main_tiles.as_ref().and_then(|t| t.0.first()) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (section, n) in [(0, 3), (1, 1)] {
            let mut candidates: Vec<Setting> = Vec::new();
            for tile in &first_set.tiles {
                for (s, _) in self.main_tile_resolved(doc, section, Some(&first_set.name), tile).0 {
                    if !candidates.iter().any(|c| c.key == s.key) {
                        candidates.push(s);
                    }
                }
            }
            let picked = candidates
                .iter()
                .filter(|s| s.scalar && s.values.len() >= 2 && (section == 0 || s.in_sets) && self.shape_ok_in(s, section) && self.locked_why(s, section).is_none() && s.copies.is_empty() && s.copy_of.is_none())
                .filter_map(|s| {
                    let cur = doc.value(section, s.slot())?;
                    let offered = s.offered(false);
                    let iq_fmt_row = self.schema.camera.ui.as_ref()
                        .and_then(|u| u.image_quality.as_ref())
                        .and_then(crate::pages::image_quality::iq_file_format_row)
                        .filter(|r| r.standard_key.as_deref() == Some(s.key.as_str()));
                    let next = if let Some(fr) = iq_fmt_row {
                        offered
                            .iter()
                            .find(|(v, _)| *v != cur && fr.raw_values.contains(v) && fr.jh_values.contains(v))
                            .or_else(|| offered.iter().find(|(v, _)| *v != cur))
                            .map(|(v, _)| *v)?
                    } else {
                        offered.iter().map(|(v, _)| *v).find(|v| *v != cur)?
                    };
                    Some(Action::Set(section, s.slot(), next))
                })
                .take(n);
            out.extend(picked);
        }
        out
    }

    /// Put the window back where the last session left it, on one of the first frames, once the window knows the
    /// screen it opened on: only when that place shows it on that screen (a place on a second screen, or on a screen
    /// no longer there, is left for the window's own).
    fn restore_place(&mut self, ctx: &egui::Context) {
        let Some((pos, tries)) = self.place_to_restore else { return };
        let zoom = ctx.zoom_factor();
        let screen = ctx.input(|i| i.viewport().monitor_size).map(|s| [s.x * zoom, s.y * zoom]);
        let size = self.prefs.window.unwrap_or(DEFAULT_WINDOW_SIZE);
        match screen {
            Some(screen) => {
                if place_on_screen(pos, size, screen) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(pos[0] / zoom, pos[1] / zoom)));
                }
                self.place_to_restore = None;
            }
            None if tries >= 10 => self.place_to_restore = None,
            None => self.place_to_restore = Some((pos, tries + 1)),
        }
    }

    /// Context-aware OS window title naming the active file in Edit mode and the files in Compare mode.
    pub(crate) fn current_window_title(&self) -> String {
        let base = window_title();
        let with_id = |name: String, tag: Option<String>| match tag {
            Some(t) => format!("{name} — {t}"),
            None => name,
        };
        let slot_id = |src: Src| match self.doc_identity_tag(src) {
            Some(t) => format!("{} ({t})", self.display_name_for(src)),
            None => self.display_name_for(src),
        };
        match self.mode {
            Mode::Edit => {
                if self.doc.is_some() && self.letters_in_use() {
                    format!("Editing File A: {} — {base}", with_id(self.display_name_for(Src::A), self.doc_identity_tag(Src::A)))
                } else if self.doc.is_some() {
                    format!("{} — {base}", with_id(self.display_name_for(Src::A), self.doc_identity_tag(Src::A)))
                } else if self.ftp.ftp_doc.is_some() {
                    format!("FTP Settings — {base}")
                } else {
                    base
                }
            }
            Mode::Compare => match (self.doc.is_some(), self.compare.is_some()) {
                (true, true) => format!("Compare: A ({}) vs B ({}) — {base}", slot_id(Src::A), slot_id(Src::B)),
                (true, false) => format!("Compare: {} — {base}", with_id(self.display_name_for(Src::A), self.doc_identity_tag(Src::A))),
                (false, true) => format!("Compare: B ({}) — {base}", with_id(self.display_name_for(Src::B), self.doc_identity_tag(Src::B))),
                (false, false) => base,
            },
        }
    }

    /// Start the web server for `--headless` mode and return `(bound_addr, access_code)`.
    pub(crate) fn start_headless(&mut self) -> Result<(std::net::SocketAddr, String), String> {
        let ctx = egui::Context::default();
        self.web_start_pending = true;
        self.web_poll(&ctx);
        self.web
            .as_ref()
            .map(|w| (w.bind_addr, w.code.clone()))
            .ok_or_else(|| {
                if self.web_error.is_empty() {
                    "The web page could not start.".to_string()
                } else {
                    self.web_error.clone()
                }
            })
    }

    /// Poll web requests, camera jobs, net checks, and the recovery journal until `stop` becomes true,
    /// then drop the server (answering queued clients with 503) and close the session cleanly.
    pub(crate) fn run_headless_loop(&mut self, stop: &std::sync::atomic::AtomicBool) {
        use std::sync::mpsc::RecvTimeoutError;
        while !stop.load(std::sync::atomic::Ordering::Relaxed) {
            let first = self
                .web
                .as_ref()
                .map(|w| w.requests.recv_timeout(std::time::Duration::from_millis(50)));
            let mut pending = Vec::new();
            match first {
                Some(Ok(req)) => {
                    pending.push(req);
                    if let Some(w) = &self.web {
                        pending.extend(w.requests.try_iter());
                    }
                }
                Some(Err(RecvTimeoutError::Disconnected)) | None => break,
                Some(Err(RecvTimeoutError::Timeout)) => {}
            }
            for r in pending {
                if r.is_stale() {
                    continue;
                }
                let reply = self.web_answer(&r);
                if let Some(w) = &mut self.web {
                    w.last = Some((r.peer.clone(), local_stamp()));
                }
                let _ = r.reply.send(reply);
            }
            self.poll_camera_job();
            self.poll_net_check();
            self.poll_sdk_setup();
            self.poll_pending_web_action(&egui::Context::default());
            self.note_foreign();
            let _ = self.journal_at(std::time::Instant::now());
            self.log_status();
            if self.web.is_none() {
                break;
            }
        }
        self.web = None;
        self.end_session();
    }

    /// Run headless HTTP-only web serving until `stop` is signalled (`SIGINT` / `SIGTERM`).
    pub(crate) fn run_headless_until(&mut self, stop: &std::sync::atomic::AtomicBool) -> Result<(), String> {
        let _started = self.start_headless()?;
        println!("Headless mode active — press Ctrl-C to stop.");
        let _ = std::io::Write::flush(&mut std::io::stdout());
        self.run_headless_loop(stop);
        Ok(())
    }
}

impl App {
    pub(crate) fn run_root_ui(&mut self, root_ui: &mut egui::Ui) {
        let ctx_owned = root_ui.ctx().clone();
        let ctx = &ctx_owned;
        if self.egui_ctx.is_none() {
            self.egui_ctx = Some(ctx.clone());
        }
        let want_font = self.prefs.font();
        if self.applied_font != want_font {
            self.applied_font = want_font.to_owned();
            configure_fonts_for(ctx, want_font);
            ctx.request_repaint();
        }
        // as the computer is set (dark until it says) when Theme is "system"
        let theme = self.prefs.resolved_theme(ctx.system_theme() == Some(egui::Theme::Light));
        let hi_spec = self.prefs.highlight_spec();
        let clean_zoom = self.prefs.clean_zoom();
        let btn_lh = ctx.fonts_mut(|f| f.row_height(&FontId::new(14.0, FontFamily::Proportional)));
        let want_style = (theme, hi_spec, self.prefs.density, clean_zoom.to_bits(), btn_lh.to_bits());
        if self.applied_style != Some(want_style) {
            ctx.set_visuals(tone::visuals_for_highlight(theme, hi_spec));
            ctx.global_style_mut(|style| {
                match self.prefs.density {
                    0 => {
                        style.spacing.item_spacing = egui::vec2(6.0, 3.0);
                        style.spacing.button_padding = egui::vec2(5.0, 2.0);
                    }
                    1 => {
                        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
                        style.spacing.button_padding = egui::vec2(7.0, 4.0);
                    }
                    _ => {
                        style.spacing.item_spacing = egui::vec2(10.0, 9.0);
                        style.spacing.button_padding = egui::vec2(9.0, 6.0);
                    }
                }
                let ctrl_h = (btn_lh.max(style.spacing.icon_width) + 2.0 * style.spacing.button_padding.y).ceil();
                style.spacing.interact_size.y = ctrl_h.max(18.0);
                style.text_styles = [
                    (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
                    (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
                    (TextStyle::Button, FontId::new(14.0, FontFamily::Proportional)),
                    (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
                    (TextStyle::Heading, FontId::new(19.0, FontFamily::Proportional)),
                ]
                .into();
            });
            if self.applied_style.is_none() {
                ctx.options_mut(|o| o.zoom_with_keyboard = false);
            }
            ctx.set_zoom_factor(clean_zoom);
            self.applied_style = Some(want_style);
        }
        // the page an option's link asked for, the frame before
        let page = self.open_page.take();
        if let Some(key) = page {
            self.open_page_of(&key);
        }
        if let Some((owner_key, owner_name, option)) = self.open_drill.take() {
            match (self.view.clone(), self.group.clone()) {
                (View::Tab(tab), Some(group)) => {
                    self.nav_record_before_change();
                    self.sub_view = Some(GroupSubView::OptionPage { tab, group, owner_key, owner_name, option });
                    self.select(None, self.group.clone(), None);
                }
                (View::All, cur_group) => {
                    if let Some(s) = self.index_of_key(&owner_key).map(|i| self.schema.settings[i].clone()) {
                        let tab = self.entry_here(&s);
                        let group = cur_group.unwrap_or_else(|| self.group_here(&s));
                        self.nav_record_before_change();
                        self.view = View::Tab(tab.clone());
                        self.sub_view = Some(GroupSubView::OptionPage { tab, group: group.clone(), owner_key, owner_name, option });
                        self.select(None, Some(group), None);
                    }
                }
                _ => {}
            }
        }
        if let Some(family_title) = self.open_table.take() {
            match (self.view.clone(), self.group.clone()) {
                (View::Tab(tab), Some(group)) => {
                    self.nav_record_before_change();
                    self.sub_view = Some(GroupSubView::FamilyTable { tab, group, family_title });
                }
                (View::All, cur_group) => {
                    if let Some(s) = self.item_key.as_deref().and_then(|k| self.index_of_key(k)).map(|i| self.schema.settings[i].clone()) {
                        let tab = self.entry_here(&s);
                        let group = cur_group.unwrap_or_else(|| self.group_here(&s));
                        self.nav_record_before_change();
                        self.view = View::Tab(tab.clone());
                        self.sub_view = Some(GroupSubView::FamilyTable { tab, group: group.clone(), family_title });
                        self.select(None, Some(group), None);
                    }
                }
                _ => {}
            }
        }

        // shortcuts: zoom in, out, reset (ignored while a popup menu is open)
        if !self.any_popup_or_menu_open(ctx) {
            let reset_zoom = ctx.input_mut(|i| i.consume_shortcut(&egui::gui_zoom::kb_shortcuts::ZOOM_RESET));
            let inc_zoom = ctx.input_mut(|i| {
                i.consume_shortcut(&egui::gui_zoom::kb_shortcuts::ZOOM_IN)
                    || i.consume_shortcut(&egui::gui_zoom::kb_shortcuts::ZOOM_IN_SECONDARY)
            });
            let dec_zoom = ctx.input_mut(|i| i.consume_shortcut(&egui::gui_zoom::kb_shortcuts::ZOOM_OUT));
            if reset_zoom {
                self.prefs.reset_zoom();
                self.prefs.save();
                let z = self.prefs.clean_zoom();
                ctx.set_zoom_factor(z);
                self.applied_style = None;
            } else if inc_zoom {
                self.prefs.step_zoom(0.1);
                self.prefs.save();
                let z = self.prefs.clean_zoom();
                ctx.set_zoom_factor(z);
                self.applied_style = None;
            } else if dec_zoom {
                self.prefs.step_zoom(-0.1);
                self.prefs.save();
                let z = self.prefs.clean_zoom();
                ctx.set_zoom_factor(z);
                self.applied_style = None;
            }
        }

        // drag and drop: encrypted CASE files unlock into FTP Settings; otherwise first opens A, later compares B
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        for p in dropped {
            if self.ftp.ftp_doc.is_none() && matches!(self.maybe_open_ftp(&p), Ok(true)) {
                continue;
            }
            if camset_editor::schema::read_bytes_bounded(&p, camset_editor::schema::MAX_DAT_BYTES)
                .is_ok_and(|b| camset_editor::ftpset::is_case_file(&b))
            {
                self.guard(Replace::OpenFtp(p));
                continue;
            }
            if self.doc.is_none() { self.open(p) } else { self.open_compare(p) }
        }
        // a file dialog's answer (they run on a helper thread: `ask`)
        while let Ok((kind, path)) = self.dialog_rx.try_recv() {
            self.on_dialog(kind, path);
        }
        if !self.dialog_open && self.pending.is_none() && !self.save_queue.is_empty() {
            self.continue_save_queue(ctx);
        }
        self.had_popup_open_this_frame = begin_frame_menu_state(ctx);
        // shortcuts: undo / redo, and arrow keys between the menu columns
        // a text field with the caret keeps them for its own text (`typing`)
        if !typing(ctx) && !self.modal_open() && !self.any_popup_or_menu_open(ctx) {
            let (undo, redo) = ctx.input(|i| (
                i.modifiers.command && !i.modifiers.shift && !i.modifiers.alt && i.key_pressed(egui::Key::Z),
                (i.modifiers.command && i.modifiers.shift && !i.modifiers.alt && i.key_pressed(egui::Key::Z))
                    || (i.modifiers.command && !i.modifiers.shift && !i.modifiers.alt && i.key_pressed(egui::Key::Y)),
            ));
            if undo { self.undo(); }
            if redo { self.redo(); }
        }
        // Collapse all / Expand all (Cmd/Ctrl+Shift+↑ / ↓) before the arrows move anything (`fold_keys`)
        self.fold_keys(ctx);
        // Up and Down through the Menu's own entries, before the columns' keys (`bar_nav`)
        self.bar_nav(ctx);
        self.keyboard_nav(ctx);
        // compare view: F3 / Shift+F3 (also Alt+Down / Alt+Up) step through the differences;
        // Alt+Left / Alt+Right copy the cursor row's value between columns (Beyond Compare style)
        if self.mode == Mode::Compare && !typing(ctx) && !self.modal_open() && !self.any_popup_or_menu_open(ctx) {
            let (next, prev, cp_left, cp_right) = ctx.input(|i| (
                (i.key_pressed(egui::Key::F3) && !i.modifiers.shift) || (i.modifiers.alt && i.key_pressed(egui::Key::ArrowDown)),
                (i.key_pressed(egui::Key::F3) && i.modifiers.shift) || (i.modifiers.alt && i.key_pressed(egui::Key::ArrowUp)),
                i.modifiers.alt && !i.modifiers.shift && i.key_pressed(egui::Key::ArrowLeft),
                i.modifiers.alt && !i.modifiers.shift && i.key_pressed(egui::Key::ArrowRight),
            ));
            if next { self.cmp_mem.diff_step = 1; }
            if prev { self.cmp_mem.diff_step = -1; }
            if cp_left { self.cmp_mem.cmp_key_copy = -1; }
            if cp_right { self.cmp_mem.cmp_key_copy = 1; }
            if next || prev || cp_left || cp_right {
                self.keep_focus(ctx);
            }
        }
        // remember the window size and the session (files, mode, page) for the next start
        // (the window reports them in the editor's points, which the text size scales: kept at 100%, as it opens)
        self.restore_place(ctx);
        let zoom = ctx.zoom_factor();
        let mut track_now = matches!(self.window_save, WindowSave::Track);
        if !track_now {
            match self.window_save {
                WindowSave::PendingReset => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(DEFAULT_WINDOW_SIZE[0], DEFAULT_WINDOW_SIZE[1])));
                    if let Some(screen) = ctx.input(|i| i.viewport().monitor_size).map(|s| [s.x * zoom, s.y * zoom]) {
                        let pos = [
                            ((screen[0] - DEFAULT_WINDOW_SIZE[0]) * 0.5).max(0.0),
                            ((screen[1] - DEFAULT_WINDOW_SIZE[1]) * 0.5).max(0.0),
                        ];
                        if place_on_screen(pos, DEFAULT_WINDOW_SIZE, screen) {
                            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(pos[0] / zoom, pos[1] / zoom)));
                        }
                    }
                    self.window_changed = None;
                    self.place_to_restore = None;
                    self.window_save = WindowSave::Hold { frames: 6, size: None, pos: None };
                    ctx.request_repaint();
                }
                WindowSave::Hold { frames, size, pos } => {
                    if frames > 0 {
                        self.window_save = WindowSave::Hold { frames: frames - 1, size, pos };
                        ctx.request_repaint();
                    } else {
                        let cur_size = ctx.input(|i| i.viewport().inner_rect)
                            .map(|r| [(r.width() * zoom).round(), (r.height() * zoom).round()]);
                        let cur_pos = ctx.input(|i| i.viewport().outer_rect)
                            .map(|r| [(r.min.x * zoom).round(), (r.min.y * zoom).round()]);
                        if size.is_none() && pos.is_none() {
                            self.window_save = WindowSave::Hold { frames: 0, size: cur_size, pos: cur_pos };
                        } else if cur_size != size || cur_pos != pos {
                            self.window_save = WindowSave::Track;
                            track_now = true;
                        }
                    }
                }
                WindowSave::Track => {}
            }
        }
        if track_now {
            if let Some(r) = ctx.input(|i| i.viewport().inner_rect) {
                let size = [(r.width() * zoom).round(), (r.height() * zoom).round()];
                if self.prefs.window != Some(size) && size[0] > 200.0 && size[1] > 200.0 {
                    self.prefs.window = Some(size);
                    self.window_changed = Some(std::time::Instant::now());
                }
            }
            // the place once it is put back (or there is none to put back), so the first frame's default place is not kept
            if let (None, Some(r)) = (self.place_to_restore, ctx.input(|i| i.viewport().outer_rect)) {
                let pos = [(r.min.x * zoom).round(), (r.min.y * zoom).round()];
                if self.prefs.window_pos != Some(pos) {
                    self.prefs.window_pos = Some(pos);
                    self.window_changed = Some(std::time::Instant::now());
                }
            }
            // saved once the size has stayed put for a second, not on every frame of a resize
            if let Some(at) = self.window_changed {
                let wait = std::time::Duration::from_secs(1);
                if at.elapsed() >= wait {
                    self.window_changed = None;
                    self.prefs.save();
                } else {
                    ctx.request_repaint_after(wait - at.elapsed());
                }
            }
        }
        // closing: unsaved edits, or a camera write and its check, are not given up without a question (`guard`)
        let closing = ctx.input(|i| i.viewport().close_requested());
        if closing && !self.close_ok && self.screenshot.is_none() && (self.total_unsaved() > 0 || self.ftp_unsaved() > 0 || self.writing()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.guard(Replace::Quit);
        }
        if self.close_ok && !closing {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        // a jump to a setting names its tab: the page that shows that tab's settings is the one shown (`shown_view`)
        let view = std::mem::replace(&mut self.view, View::Main);
        self.view = self.shown_view(view);
        // the row a jump chose, in the camera's menu that shows it; another set or file, its own menu (`follow_selection`)
        self.follow_selection();
        // closing: the Menu's folds go with the session, so the next start brings the groups back as they were left
        if closing {
            self.remember_folds();
        }
        let session = (self.mode == Mode::Compare, self.target, self.view.clone());
        let session_key = (session.0, session.1, session.2.key().to_string());
        if self.session_reset_at.as_ref() != Some(&session_key) {
            self.session_reset_at = None;
            if closing || (self.prefs.compare_mode, self.prefs.target) != (session.0, session.1)
                || self.prefs.view.as_deref() != Some(session.2.key())
            {
                self.remember_session();
            }
        }
        self.settings_window(ctx);
        self.pending_window(ctx);
        self.camera_report_window(ctx);
        self.connect_window(ctx);
        self.connect_read_window(ctx);
        self.sdk_setup_window(ctx);
        self.history_window(ctx);
        self.backups_window(ctx);
        self.samples_window(ctx);
        self.unchecked_window(ctx);
        self.draft_unlock_window(ctx);
        self.def_replace_window(ctx);
        self.untick_window(ctx);
        self.recovery_window(ctx);
        self.changes_window(ctx);
        self.unsaved_window(ctx);
        self.ftp_modals(ctx);
        self.shortcuts(ctx);
        self.poll_camera_job();
        self.poll_net_check();
        self.poll_sdk_setup();
        self.note_foreign();
        self.web_poll(ctx);
        if self.link_ui.camera_job.is_some() || self.link_ui.net_check.is_some() || self.link_ui.sdk_setup.is_busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(300));
        }

        let block_bg = self.blocking_modal_open();
        let roving_top = !block_bg && !self.modal_open() && !self.any_popup_or_menu_open(ctx) && self.top_bar_focus.is_some();
        ctx.data_mut(|d| {
            d.insert_temp(egui::Id::unique("camset_top_bar_roving_active"), roving_top);
            d.insert_temp::<Option<egui::Id>>(egui::Id::unique("camset_active_top_bar_id"), None);
        });
        egui::Panel::top("top").show(root_ui, |ui| {
            if block_bg {
                ui.disable();
            }
            self.top_row1_ids.borrow_mut().clear();
            self.top_row2_ids.borrow_mut().clear();
            self.top_menu_triggers.set(TopMenuTriggers::default());
            ui.add_space(4.0);
            self.top_bar(ui);
            ui.add_space(4.0);
        });
        self.sync_top_bar_focus_after_ui(ctx);
        self.log_status();
        self.log_window(ctx);
        self.toast_ui(ctx);
        egui::Panel::bottom("status").show(root_ui, |ui| {
            ui.horizontal(|ui| {
                let na = self.doc.as_ref().map(|d| d.changes_len()).unwrap_or(0);
                let nb = self.compare.as_ref().map(|d| d.changes_len()).unwrap_or(0);
                let nf = self.ftp.ftp_doc.as_ref().map(|f| f.changed_count()).unwrap_or(0);
                let status_edits = match (na, nb, nf) {
                    (0, 0, 0) => None,
                    (a, 0, 0) => Some(self.unsaved_words(a)),
                    (0, b, 0) => Some(self.unsaved_words_for(Src::B, b)),
                    (0, 0, f) => Some(format!("FTP: {f} edit(s)")),
                    (a, 0, f) => Some(format!("{} · FTP: {f}", self.unsaved_words(a))),
                    (a, b, 0) => Some(format!("A: {a}, B: {b} unsaved edits")),
                    (a, b, f) => Some(format!("A: {a}, B: {b}, FTP: {f} unsaved edits")),
                };
                ui.label(match status_edits {
                    Some(words) => RichText::new(format!("{EDIT_MARK} {words}")).color(tone::edit(ui.visuals())),
                    None => RichText::new("No edits"),
                });
                ui.separator();
                self.camera_status_pill(ui);
                if self.top_bar_focus.is_some() {
                    ui.label(RichText::new("Pane: Top bar · ←/→ move · ↓/Enter open · F6 next row · Esc back").small().color(tone::weak(ui.visuals())));
                    ui.separator();
                } else if self.mode == Mode::Edit && matches!(self.view, View::Tab(_) | View::All) {
                    let pane_txt = match self.focus {
                        Focus::Tabs => "Pane: Menu",
                        Focus::Groups => "Pane: Groups",
                        Focus::Items if self.view == View::All && self.all_head.is_some() => "Pane: All settings · ↑/↓ move · ←/→/Enter fold",
                        Focus::Items if self.view == View::All => "Pane: All settings · ↑/↓ move · → detail · ← menu",
                        Focus::Items if self.item_strip.is_some() => "Pane: Items · ←/→ options · ↑/↓ move",
                        Focus::Items if self.items_has_grid_row.get() => "Pane: Items · ↑/↓/←/→ grid · → detail",
                        Focus::Items => "Pane: Items",
                        Focus::Detail => match (self.detail_nav.detail_sub_kind.get(), self.detail_nav.detail_pane_sub.get()) {
                            (DetailSubKind::HybridParams, false) => "Pane: Detail · ←/→/↑/↓ options · Enter select · Tab next pane",
                            (DetailSubKind::HybridParams, true) => "Pane: Parameters · ↑/↓ rows · Enter edit · −/+ step · ←/Esc options · Tab next pane",
                            (DetailSubKind::SubChoices, false) => "Pane: Detail · ↑/↓ move · Enter select · →/Tab sub-option",
                            (DetailSubKind::SubChoices, true) => "Pane: Sub-option · ↑/↓ move · Enter edit · −/+ step · ←/Esc options · Tab next pane",
                            (DetailSubKind::Orientations, false) => "Pane: Detail · ↑/↓ move · Enter select · →/↓/Tab orientations",
                            (DetailSubKind::Orientations, true) => "Pane: Orientations · ↑/↓/←/→ move · Enter edit · −/+ step · ←/Esc options · Tab next pane",
                            (DetailSubKind::Categorized, false) => "Pane: Categories · ↑/↓ filter · →/Enter options · ← back",
                            (DetailSubKind::Categorized, true) => "Pane: Options · ↑/↓ move · Enter select · ← categories · Esc back",
                            (DetailSubKind::CustomPanel, _) => "Pane: Detail · ↑/↓/←/→ controls · Enter/Space edit · ←/Esc back",
                            (DetailSubKind::None, _) => "Pane: Detail · ↑/↓ move · Enter select · ←/Esc back",
                        },
                    };
                    ui.label(RichText::new(pane_txt).small().color(tone::weak(ui.visuals())));
                    ui.separator();
                } else if self.mode == Mode::Edit && (self.doc.is_some() || self.ftp.ftp_doc.is_some()) {
                    let pane_txt = if self.view == View::Main {
                        if self.main_popup_id.get().is_some_and(|id| egui::Popup::is_id_open(ctx, id)) {
                            "Pane: Main · ↑/↓ choose · Enter apply · Esc cancel"
                        } else if self.focus == Focus::Tabs {
                            "Pane: Menu · ↑/↓ move · →/Tab Main"
                        } else if self.main_row_idx.is_some() {
                            "Pane: Main rows · ↑/↓ move (↑ tiles) · Enter change · −/+ step · ← menu"
                        } else {
                            "Pane: Main · ↑/↓/←/→ move (↓ rows below) · Enter change · −/+ step · ← menu"
                        }
                    } else if self.view == View::Memories {
                        if self.focus == Focus::Tabs {
                            "Pane: Menu · ↑/↓ move · →/Tab Memories"
                        } else if self.cmp_mem.mem_bar_focus.is_some() {
                            "Pane: Memories header · ←/→/↑/↓ move (↓ table) · Space/Enter toggle · F6 table · ← menu"
                        } else {
                            "Pane: Memories table · ↑/↓ rows (↑/Home Shooting Mode) · ←/→ cols · Enter edit · F6 header"
                        }
                    } else if self.focus == Focus::Tabs {
                        "Pane: Menu · ↑/↓ move · →/Tab page"
                    } else {
                        "Pane: Page · ←/Tab menu"
                    };
                    ui.label(RichText::new(pane_txt).small().color(tone::weak(ui.visuals())));
                    ui.separator();
                } else if self.mode == Mode::Compare && !self.cmp_mem.compare_records && (self.doc.is_some() || self.compare.is_some()) {
                    let picker_open = self.cmp_mem.cmp_picker_id.get().is_some_and(|id| egui::Popup::is_id_open(ctx, id));
                    let pane_txt = if picker_open {
                        "Pane: Value · ↑/↓ choose · Enter apply · Esc cancel"
                    } else if self.focus == Focus::Tabs {
                        "Pane: Menu · ↑/↓ move · →/Tab matrix"
                    } else if self.cmp_mem.cmp_head.is_some() {
                        "Pane: Matrix · ↑/↓ move · ←/→/Enter fold"
                    } else {
                        "Pane: Matrix · ↑/↓ rows · ←/→ cols · Enter edit · Alt+←/→ copy"
                    };
                    ui.label(RichText::new(pane_txt).small().color(tone::weak(ui.visuals())));
                    ui.separator();
                }
                // the room the right end keeps: the editor's version always, the web page's address while it is on
                let room = ui.available_width() - Self::version_label_width(ui) - if self.web.is_some() { 280.0 } else { 0.0 };
                self.status_line(ui, room);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    self.version_label(ui);
                    if let Some(w) = &self.web {
                        if ui.link(format!("Web page on · {}", w.url)).on_hover_text("Open in a browser on another computer or a phone; the access code is in Settings").clicked() {
                            self.show_settings = true;
                            self.settings_tab = SettingsTab::Definitions;
                        }
                    }
                });
            });
        });
        // the Menu on the left, Edit's and Compare's (not beside Compare's record map)
        let has_compare_any = self.doc.is_some() || self.compare.is_some();
        let show_left_nav = (self.mode == Mode::Edit && (self.doc.is_some() || self.ftp.ftp_doc.is_some()))
            || (self.mode == Mode::Compare && !self.cmp_mem.compare_records && has_compare_any);
        self.update_nav_rail_state(ctx, show_left_nav);
        let tabs_inline_open = show_left_nav && self.tabs_inline_open(ctx);
        let tabs_auto_inline = tabs_inline_open && !self.tabs_rail_docked_open(ctx);
        self.nav_rail.tabs_rect = None;
        self.nav_rail.tabs_flyout_rect = None;
        self.nav_rail.groups_rect = None;
        self.nav_rail.groups_flyout_rect = None;
        self.nav_rail.collapsed_tabs_pill = None;
        self.nav_rail.collapsed_groups_pill = None;
        if show_left_nav {
            let resp = if tabs_inline_open {
                let open_frame = egui::Frame::side_top_panel(&ctx.global_style())
                    .inner_margin(egui::Margin { left: 10, right: 8, top: 8, bottom: 6 });
                let panel_id = if tabs_auto_inline { "tabs_auto_inline" } else { "tabs" };
                egui::Panel::left(panel_id).resizable(!tabs_auto_inline).default_size(190.0).frame(open_frame).show(root_ui, |ui| {
                    if block_bg {
                        ui.disable();
                    }
                    match self.mode {
                        Mode::Edit => self.side_bar(ui),
                        Mode::Compare => self.compare_side_bar(ui),
                    }
                })
            } else {
                let rail_frame = egui::Frame::side_top_panel(&ctx.global_style())
                    .inner_margin(egui::Margin { left: 10, right: 10, top: 8, bottom: 6 });
                egui::Panel::left("tabs_rail")
                    .resizable(false)
                    .exact_size(48.0)
                    .frame(rail_frame)
                    .show(root_ui, |ui| {
                        if block_bg {
                            ui.disable();
                        }
                        match self.mode {
                            Mode::Edit => self.compact_tabs_rail(ui),
                            Mode::Compare => self.compact_compare_rail(ui),
                        }
                    })
            };
            self.nav_rail.tabs_rect = Some(resp.response.rect);
            if tabs_auto_inline {
                self.nav_rail.tabs_flyout_rect = Some(resp.response.rect);
            }
        }
        let show_compare_minimap = self.mode == Mode::Compare
            && !self.cmp_mem.compare_records
            && has_compare_any
            && self.cols.len() >= 2;
        if show_compare_minimap {
            egui::Panel::right("minimap").resizable(false).exact_size(20.0).show_separator_line(false)
                .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(3, 4)).fill(ctx.global_style().visuals.panel_fill))
                .show(root_ui, |ui| self.minimap(ui));
        }
        let actions = egui::CentralPanel::default()
            .show(root_ui, |ui| {
                if block_bg {
                    ui.disable();
                }
                if let Some(job) = &self.link_ui.camera_job {
                    let (title, line, bar) = job.progress();
                    let bg = tone::raised(&ctx.global_style().visuals);
                    egui::Frame::new().fill(bg).corner_radius(2).inner_margin(12).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            busy_spinner(ui);
                            ui.label(RichText::new(title).strong().size(16.0));
                        });
                        match bar {
                            Some(f) => { ui.add(egui::ProgressBar::new(f.clamp(0.0, 1.0)).text(line)); }
                            None => { ui.label(RichText::new(line).color(tone::weak(ui.visuals()))); }
                        }
                    });
                    ui.add_space(6.0);
                }
                if self.on_welcome() {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.welcome_view(ui));
                    return Vec::new();
                }
                if self.mode == Mode::Edit && (self.view == View::Ftp || (self.doc.is_none() && self.ftp.ftp_doc.is_some())) {
                    let content_focused = self.workspace_pane_focused(ctx, self.focus) && self.focus != Focus::Tabs;
                    Self::with_pane_focus(ui, content_focused, |ui| {
                        self.focus_items_on_click(ui);
                        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| self.ftp_page(ui));
                    });
                    return Vec::new();
                }
                match (self.mode, self.view.clone()) {
                    (Mode::Compare, _) => {
                        if self.cmp_mem.compare_records {
                            egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| self.records_matrix(ui)).inner
                        } else {
                            let content_focused = self.workspace_pane_focused(ctx, self.focus) && self.focus != Focus::Tabs;
                            Self::with_pane_focus(ui, content_focused, |ui| {
                                self.focus_items_on_click(ui);
                                self.matrix_view(ui)
                            })
                        }
                    }
                    (Mode::Edit, View::All) => self.all_settings_view(ui),
                    (Mode::Edit, View::Tab(t)) => self.menu_view(ui, &t),
                    (Mode::Edit, v) => {
                        let content_focused = self.workspace_pane_focused(ctx, self.focus) && self.focus != Focus::Tabs;
                        Self::with_pane_focus(ui, content_focused, |ui| {
                            self.focus_items_on_click(ui);
                            egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| match v {
                                View::Main => self.main_view(ui),
                                View::Changes => self.changes_view(ui),
                                View::Memories => self.memories_view(ui),
                                View::MyMenu => self.mymenu_view(ui),
                                View::Search => self.search_view(ui),
                                View::Records => self.records_view(ui),
                                View::Ftp => {
                                    self.ftp_page(ui);
                                    Vec::new()
                                }
                                _ => self.unmapped_view(ui),
                            }).inner
                        })
                    },
                }
            })
            .inner;
        // a Collapse all / Expand all request the view in front did not take this frame acts on no later one
        self.head_fold = None;
        self.all_nav_y = 0;
        self.all_scroll_to = false;
        self.cmp_mem.cmp_key_copy = 0;
        self.cmp_mem.cmp_nav_y = 0;
        self.cmp_mem.cmp_nav_activate = false;
        self.cmp_mem.cmp_enter_matrix = false;
        self.cmp_mem.cmp_scroll_soft = false;
        self.cmp_mem.cmp_picker_x_step.set(0);
        self.detail_nav.detail_key_step.set(0);
        self.detail_nav.detail_key_x.set(0);
        self.detail_nav.detail_key_activate.set(false);
        self.detail_nav.detail_scroll_cursor.set(false);
        self.detail_nav.inline_fold_cmd.set(None);
        self.main_popup_step.set(0);
        self.main_key_activate.set(false);
        self.main_key_val_step.set(0);
        if self.open_draft_unlock.replace(false) {
            self.draft_unlock_src = Src::A;
            self.show_draft_unlock = true;
        }
        if self.unlock_unproved_req.replace(false) {
            self.set_unlock_unproved_edits(true);
        }
        // a change that unticks a switch keeping copies apart waits for the question's answer (`untick_window`)
        let actions = self.hold_untick(actions);
        self.apply(actions);
        if show_left_nav {
            self.draw_rail_flyouts(ctx);
            self.draw_collapsed_rail_pills(ctx);
        }
        self.journal_tick(ctx);
        let title_key: TitleCacheKey = (
            self.schema_gen,
            self.mode,
            self.doc.as_ref().map(|d| (d.opened, d.rev)),
            self.compare.as_ref().map(|d| (d.opened, d.rev)),
            self.base.is_some(),
            self.prefs.show_raw,
            self.prefs.expert,
        );
        if self.caches.last_title_key.as_ref() != Some(&title_key) {
            self.caches.last_title_key = Some(title_key);
            let title = self.current_window_title();
            if title != self.caches.last_title {
                self.caches.last_title = title.clone();
                ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
            }
        }

        if let Some((path, frames)) = &mut self.screenshot {
            *frames += 1;
            if *frames == 15 {
                let p = path.clone();
                let c = ctx.clone();
                ctx.request_screenshot(move |img| {
                    let [w, h] = img.resolution();
                    let rgba: Vec<u8> = img.pixels().iter().flat_map(|px| px.to_array()).collect();
                    let _ = image::save_buffer(&p, &rgba, w as u32, h as u32, image::ExtendedColorType::Rgba8);
                    c.send_viewport_cmd(egui::ViewportCommand::Close);
                    c.request_repaint();
                });
            }
            ctx.request_repaint();
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.run_root_ui(ui);
    }

    /// The window closes as it should: the journal of unsaved edits goes (they were saved, or thrown away when asked).
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.win_drag.uninstall();
        self.end_session();
    }
}

impl App {
    pub(crate) fn pointer_in_active_flyout(&self, ctx: &egui::Context, p: egui::Pos2) -> bool {
        (self.tabs_flyout_open(ctx) && self.nav_rail.tabs_flyout_rect.is_some_and(|r| r.contains(p)))
            || ((self.groups_flyout_open(ctx)
                || (self.tabs_flyout_open(ctx) && self.mode == Mode::Edit && matches!(self.view, View::Tab(_))))
                && self.nav_rail.groups_flyout_rect.is_some_and(|r| r.contains(p)))
    }

    pub(crate) fn dismiss_rail_flyouts(&mut self) {
        self.nav_rail.kbd_expand_tabs = false;
        self.nav_rail.kbd_expand_groups = false;
        self.nav_rail.hover_expand_tabs = false;
        self.nav_rail.hover_expand_groups = false;
        self.nav_rail.tabs_enter_at = None;
        self.nav_rail.tabs_leave_at = None;
        self.nav_rail.groups_enter_at = None;
        self.nav_rail.groups_leave_at = None;
    }

    fn focus_items_on_click(&mut self, ui: &egui::Ui) {
        let rect = ui.max_rect();
        if !self.modal_open() && !self.any_popup_or_menu_open(ui.ctx()) {
            let press_pos = ui.input(|i| i.pointer.primary_pressed().then(|| i.pointer.interact_pos()).flatten());
            if press_pos.is_some_and(|p| rect.contains(p) && !self.pointer_in_active_flyout(ui.ctx(), p)) {
                if self.focus != Focus::Items && self.mode == Mode::Edit && self.view == View::Memories && self.cmp_mem.mem_bar_focus.is_none() {
                    self.enter_memories_pane(ui.ctx());
                } else {
                    self.focus = Focus::Items;
                }
                self.dismiss_rail_flyouts();
            }
        }
    }
}

#[cfg(test)]
mod cli_tests {
    use super::*;

    fn vecs(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| (*x).to_string()).collect()
    }

    #[test]
    fn cli_parses_web_flags_and_files() {
        let plain = parse_cli(&vecs(&["CAMSET01.DAT", "CAMSET02.DAT"])).unwrap();
        assert_eq!(plain, CliOptions { web: false, headless: false, web_bind: None, web_port: None, web_allow_ftp: false, web_tls: false, web_tls_cert: None, web_tls_key: None, setup_sdk: None, files: vecs(&["CAMSET01.DAT", "CAMSET02.DAT"]) });

        let web_default = parse_cli(&vecs(&["--web", "CAMSET01.DAT"])).unwrap();
        assert!(web_default.web && !web_default.headless);
        assert_eq!(web_default.web_bind, None);
        assert_eq!(web_default.files, vecs(&["CAMSET01.DAT"]));

        let app = App::new_with_cli(web_default, Prefs::default());
        assert!(app.web_start_pending);
        assert_eq!(
            app.web_cli,
            Some(WebCliStart {
                bind: web::WebBind::Addr(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST)),
                port: None,
                allow_ftp: false,
                tls: None,
                print_link: true,
                transport_active: true,
            })
        );

        let allow_ftp = parse_cli(&vecs(&["--web-bind", "all", "--web-allow-ftp"])).unwrap();
        assert!(allow_ftp.web && allow_ftp.web_allow_ftp);
        assert_eq!(allow_ftp.web_bind, Some("0.0.0.0".parse().unwrap()));

        let tls_self = parse_cli(&vecs(&["--web-tls"])).unwrap();
        assert!(tls_self.web && tls_self.web_tls && tls_self.web_tls_cert.is_none() && tls_self.web_tls_key.is_none());
        let app_tls = App::new_with_cli(tls_self, Prefs::default());
        assert_eq!(app_tls.web_cli.as_ref().unwrap().tls, Some(web::WebTlsMode::SelfSigned));

        let tls_custom = parse_cli(&vecs(&["--web-tls-cert", "a.pem", "--web-tls-key", "b.pem"])).unwrap();
        assert!(tls_custom.web && tls_custom.web_tls);
        assert_eq!(tls_custom.web_tls_cert, Some(PathBuf::from("a.pem")));
        assert_eq!(tls_custom.web_tls_key, Some(PathBuf::from("b.pem")));

        let tls_custom_eq = parse_cli(&vecs(&["--web-tls-cert=a.pem", "--web-tls-key=b.pem"])).unwrap();
        assert_eq!(tls_custom_eq.web_tls_cert, Some(PathBuf::from("a.pem")));
        assert_eq!(tls_custom_eq.web_tls_key, Some(PathBuf::from("b.pem")));

        assert!(matches!(parse_cli(&vecs(&["--web-tls-cert", "a.pem"])), Err(CliExit::Error(_))));
        assert!(matches!(parse_cli(&vecs(&["--web-tls-key", "b.pem"])), Err(CliExit::Error(_))));
        assert!(matches!(parse_cli(&vecs(&["--web-tls-cert="])), Err(CliExit::Error(_))));
        assert!(matches!(parse_cli(&vecs(&["--web-tls-key="])), Err(CliExit::Error(_))));

        let bind_port = parse_cli(&vecs(&["--web-bind", "0.0.0.0", "--web-port=9090", "--", "-weird.DAT"])).unwrap();
        assert!(bind_port.web);
        assert_eq!(bind_port.web_bind, Some("0.0.0.0".parse().unwrap()));
        assert_eq!(bind_port.web_port, Some(9090));
        assert_eq!(bind_port.files, vecs(&["-weird.DAT"]));

        let local = parse_cli(&vecs(&["--web-local"])).unwrap();
        assert_eq!(local.web_bind, Some("127.0.0.1".parse().unwrap()));

        let hl = parse_cli(&vecs(&["--headless", "--web-local", "--web-port=0"])).unwrap();
        assert!(hl.headless && hl.web);
        assert_eq!(hl.web_bind, Some("127.0.0.1".parse().unwrap()));
        assert_eq!(hl.web_port, Some(0));

        assert!(matches!(parse_cli(&vecs(&["--help"])), Err(CliExit::Help(_))));
        assert!(matches!(parse_cli(&vecs(&["--unknown"])), Err(CliExit::Error(_))));
        assert!(matches!(parse_cli(&vecs(&["--web-port", "abc"])), Err(CliExit::Error(_))));
        assert!(matches!(parse_cli(&vecs(&["--web-bind", "not-an-ip"])), Err(CliExit::Error(_))));
        assert!(matches!(parse_cli(&vecs(&["--setup-sdk"])), Err(CliExit::Error(_))));
        assert!(matches!(parse_cli(&vecs(&["--setup-sdk="])), Err(CliExit::Error(_))));
        assert!(matches!(parse_cli(&vecs(&["--setup-sdk", "/tmp/sdk.zip", "--headless"])), Err(CliExit::Error(_))));
        assert!(matches!(parse_cli(&vecs(&["--setup-sdk", "/tmp/sdk.zip", "CAMSET01.DAT"])), Err(CliExit::Error(_))));
        let sdk_eq = parse_cli(&vecs(&["--setup-sdk=/tmp/sdk.zip"])).unwrap();
        assert_eq!(sdk_eq.setup_sdk, Some(PathBuf::from("/tmp/sdk.zip")));
        let sdk_sp = parse_cli(&vecs(&["--setup-sdk", "/tmp/sdk_dir"])).unwrap();
        assert_eq!(sdk_sp.setup_sdk, Some(PathBuf::from("/tmp/sdk_dir")));
        assert_eq!(run_setup_sdk_cli(&std::env::temp_dir().join("camset_no_such_sdk_archive.zip"), Prefs::default()), 1);
    }

    #[test]
    fn cli_missing_first_arg_does_not_clobber_error_with_compare_and_reopen_last_keeps_target() {
        let dir = std::env::temp_dir().join(format!("camset_cli_order_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let valid_a = dir.join("VALID_A.DAT");
        let valid_b = dir.join("VALID_B.DAT");
        let sample = include_bytes!("../definitions/ILCE-1M2_fw4.00.DAT");
        std::fs::write(&valid_a, sample).unwrap();
        std::fs::write(&valid_b, sample).unwrap();

        let missing = dir.join("NO_SUCH_A.DAT");
        let app_bad = App::new(
            vec![missing.to_string_lossy().into_owned(), valid_b.to_string_lossy().into_owned()],
            Prefs::default(),
        );
        assert!(app_bad.doc.is_none() && app_bad.compare.is_none());
        assert!(app_bad.status.contains("NO_SUCH_A.DAT"), "{}", app_bad.status);

        // Compare on a CASE FTPSET file gives explicit Edit-mode guidance.
        let mut app_cmp = App::new(vec![], Prefs::default());
        let plain_inner = {
            let cs = test_parse(sample).unwrap();
            let mut one = cs;
            one.sections.truncate(1);
            one.to_bytes()
        };
        let ftp_path = dir.join("FTPSET.DAT");
        std::fs::write(&ftp_path, camset_editor::ftpset::encrypt_case(&plain_inner, "pw").unwrap()).unwrap();
        let err = app_cmp.open_compare_now(ftp_path).unwrap_err();
        assert!(err.contains("FTP transfer settings") && err.contains("Edit mode"), "{err}");

        // reopen_last builds Compare columns for the saved target section (> 0), not section 0.
        let prefs = Prefs {
            reopen_last: true,
            last_a: Some(valid_a.to_string_lossy().into_owned()),
            last_b: Some(valid_b.to_string_lossy().into_owned()),
            compare_mode: true,
            target: 2,
            ..Default::default()
        };
        let app_reopen = App::new(vec![], prefs);
        assert_eq!(app_reopen.target, 2);
        assert_eq!(app_reopen.cols, vec![Col::a(2), Col::b(2)]);

        let _ = std::fs::remove_dir_all(&dir);
    }

    fn http_roundtrip(addr: std::net::SocketAddr, req: &str) -> (u16, String) {
        use std::io::{Read, Write};
        let mut s = std::net::TcpStream::connect(addr).unwrap();
        s.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
        s.write_all(req.as_bytes()).unwrap();
        let _ = s.shutdown(std::net::Shutdown::Write);
        let mut raw = String::new();
        let _ = s.read_to_string(&mut raw);
        let (head, body) = raw.split_once("\r\n\r\n").unwrap_or((&raw, ""));
        let code = head
            .lines()
            .next()
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|n| n.parse::<u16>().ok())
            .unwrap_or(0);
        (code, body.to_string())
    }

    #[test]
    fn headless_mode_serves_web_and_exits_cleanly() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let cli = parse_cli(&vecs(&["--headless", "--web-local", "--web-port=0"])).unwrap();
        let prefs = Prefs::default();
        let (tx, rx) = std::sync::mpsc::channel();
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        let stop_srv = stop.clone();

        let worker = std::thread::spawn(move || {
            let mut app = App::new_with_cli(cli, prefs);
            app.recovered.clear();
            let started = app.start_headless().unwrap();
            tx.send(started).unwrap();
            app.run_headless_loop(&stop_srv);
            assert!(app.web.is_none());
        });

        let (addr, code) = rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        let host = format!("127.0.0.1:{}", addr.port());

        let (st_index, body_index) = http_roundtrip(addr, &format!("GET / HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"));
        assert_eq!(st_index, 200);
        assert!(body_index.contains("Camset"));

        let (st_login, body_login) = http_roundtrip(
            addr,
            &format!("POST /api/login HTTP/1.1\r\nHost: {host}\r\nX-Camset-Code: {code}\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}"),
        );
        assert_eq!(st_login, 200, "login failed: {body_login}");
        let login_json: serde_json::Value = serde_json::from_str(&body_login).unwrap();
        let tok = login_json["session"].as_str().unwrap().to_string();

        let (st_state, body_state) = http_roundtrip(
            addr,
            &format!("POST /api/state HTTP/1.1\r\nHost: {host}\r\nX-Camset-Session: {tok}\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}"),
        );
        assert_eq!(st_state, 200, "state failed: {body_state}");
        let st_json: serde_json::Value = serde_json::from_str(&body_state).unwrap();
        assert!(st_json["version_short"].is_string());

        stop.store(true, Ordering::SeqCst);
        worker.join().unwrap();
    }
}

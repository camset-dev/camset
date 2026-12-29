//! The Settings window, its About tab among the others, its Changes window, the status bar's version (a click opens
//! Settings on the About tab), and the switches that only Expert mode shows.

use crate::*;
use egui_extras::{Column, TableBuilder};

/// The narrowest a text column may be dragged: a sliver that still shows its grip and a little text (with an ellipsis).
const TEXT_MIN: f32 = 24.0;

/// The editor's version alone, `version` in Cargo.toml ("0.2.0"): the window's title and the status bar give it, short.
pub(crate) fn version_short() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// The commit a build made in a git checkout was built from ("1a2b3c4"; build.rs); none for any other build.
pub(crate) fn build_hash() -> Option<&'static str> {
    match env!("CAMSET_GIT_HASH") {
        "" => None,
        hash => Some(hash),
    }
}

/// The editor's version as the status bar's hover, Changes, About's Copy details, the web page and a crash log give
/// it: `version_short` and, for a build made in a git checkout, its commit ("0.2.0 (build 1a2b3c4)").
pub(crate) fn version_words() -> String {
    match build_hash() {
        None => version_short().to_string(),
        Some(hash) => format!("{} (build {hash})", version_short()),
    }
}

/// The window's title: the editor's name and its short version ("Camset Editor 0.2.0").
pub(crate) fn window_title() -> String {
    format!("Camset Editor {}", version_short())
}

/// What the welcome page and Settings > About say, in the window and on the web page alike.
pub(crate) const NOT_SONY: &str = "Independent project; not affiliated with or endorsed by Sony.";

/// The project's pages, from Cargo.toml (`repository`, `homepage`; mkdocs.yml names the same, a test holds them
/// together): Settings > About links to them, in the window and on the web page, and problems are reported on the
/// issues page.
pub(crate) const PROJECT_URL: &str = env!("CARGO_PKG_REPOSITORY");
pub(crate) const DOCS_URL: &str = env!("CARGO_PKG_HOMEPAGE");
pub(crate) const ISSUES_URL: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/issues");

/// About's links, in the window and on the web page alike: (words, address, what it opens).
pub(crate) const ABOUT_LINKS: [(&str, &str, &str); 3] = [
    ("Project page", PROJECT_URL, "The editor's source code and releases, on GitHub"),
    ("Documentation", DOCS_URL, "How to use the editor, and how a camera is mapped"),
    ("Report a problem", ISSUES_URL, "Tell the project about a problem, on GitHub: Copy details first, to paste into it"),
];

/// The licence (Cargo.toml's `license`) and LICENSE's copyright line, as About gives them ("MIT licence. Copyright (c)
/// 2026 Camset contributors."): the macOS app's About panel and the Windows program's details take that same line from
/// LICENSE when they are built.
pub(crate) fn licence_words() -> String {
    const LICENSE: &str = include_str!("../../../LICENSE");
    let licence = env!("CARGO_PKG_LICENSE");
    match LICENSE.lines().map(str::trim).find(|l| l.starts_with("Copyright (c) ")) {
        Some(c) => format!("{licence} licence. {}.", c.trim_end_matches('.')),
        None => format!("{licence} licence."),
    }
}

/// The system the editor runs on, for About and a message about a problem: its name, its version where the system
/// gives it (macOS and Linux in a file they keep, Windows by a system call, `windows_version`), and the processor the
/// program was built for ("macOS 15.2 (aarch64)", "Windows 11 build 26100 (x86_64)"). Read once.
pub(crate) fn system_words() -> &'static str {
    static WORDS: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    WORDS.get_or_init(|| {
        let os = std::env::consts::OS;
        // cfg! rather than #[cfg], so every system's build compiles all of it; on Linux /usr/lib/os-release when there
        // is no /etc/os-release, as the os-release specification has it
        let files: &[&str] = if cfg!(target_os = "macos") { &["/System/Library/CoreServices/SystemVersion.plist"] } else if cfg!(target_os = "linux") { &["/etc/os-release", "/usr/lib/os-release"] } else { &[] };
        let name = match windows_version() {
            Some(v) => windows_name(v),
            None => system_name(os, &files.iter().find_map(|f| std::fs::read_to_string(f).ok()).unwrap_or_default()),
        };
        format!("{name} ({})", std::env::consts::ARCH)
    })
}

/// Windows' version as the system gives it: its numbers (10.0 for Windows 10 and 11 alike), its build, and whether
/// it is a server edition (Windows Server, which shares its numbers with the Windows of its day).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WindowsVersion { pub major: u32, pub minor: u32, pub build: u32, pub server: bool }

/// Windows' version by ntdll's RtlGetVersion: the true numbers, where GetVersionEx says Windows 8 (6.2) to a program
/// whose manifest does not name a later Windows. None where the call fails. No crate and no other program for it:
/// `ver` is a console command, and the editor would flash up a console window to run it.
#[cfg(windows)]
fn windows_version() -> Option<WindowsVersion> {
    // ntdll's RtlGetVersion and its RTL_OSVERSIONINFOEXW, declared here: no crate for one call
    #[repr(C)]
    struct VersionInfo { size: u32, major: u32, minor: u32, build: u32, platform_id: u32, service_pack: [u16; 128], sp_major: u16, sp_minor: u16, suite_mask: u16, product_type: u8, reserved: u8 }
    const _: () = assert!(std::mem::size_of::<VersionInfo>() == 284, "RTL_OSVERSIONINFOEXW's size");
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlGetVersion(info: *mut VersionInfo) -> i32;
    }
    let mut info = VersionInfo { size: std::mem::size_of::<VersionInfo>() as u32, major: 0, minor: 0, build: 0, platform_id: 0, service_pack: [0; 128], sp_major: 0, sp_minor: 0, suite_mask: 0, product_type: 0, reserved: 0 };
    // SAFETY: the pointer is to an RTL_OSVERSIONINFOEXW (284 bytes), its own size in its first field as the call asks
    // to fill the longer form, alive for the call; it returns an NTSTATUS, 0 for success
    let ok = unsafe { RtlGetVersion(&mut info) } == 0;
    let _ = (info.platform_id, info.service_pack, info.sp_major, info.sp_minor, info.suite_mask, info.reserved);
    // VER_NT_WORKSTATION is 1; a domain controller (2) and a server (3) are Windows Server
    ok.then_some(WindowsVersion { major: info.major, minor: info.minor, build: info.build, server: info.product_type != 1 })
}

/// Elsewhere than on Windows there is no Windows version: the system keeps its own in a file.
#[cfg(not(windows))]
fn windows_version() -> Option<WindowsVersion> {
    None
}

/// Windows' version in words, as About gives it: Windows 11 is 10.0 with a build from 22000 on ("Windows 11 build
/// 26100"), Windows 10 is 10.0 before it ("Windows 10 build 19045"), a server edition says so ("Windows Server build
/// 26100"), any other by its numbers ("Windows 6.3 build 9600"); "Windows" alone for numbers no Windows gives.
pub(crate) fn windows_name(v: WindowsVersion) -> String {
    match v {
        WindowsVersion { major: 0, .. } | WindowsVersion { build: 0, .. } => "Windows".to_string(),
        WindowsVersion { server: true, build, .. } => format!("Windows Server build {build}"),
        WindowsVersion { major: 10, minor: 0, build, .. } if build >= 22000 => format!("Windows 11 build {build}"),
        WindowsVersion { major: 10, minor: 0, build, .. } => format!("Windows 10 build {build}"),
        WindowsVersion { major, minor, build, .. } => format!("Windows {major}.{minor} build {build}"),
    }
}

/// A system's name and version from `std::env::consts::OS` and the file `system_words` read: macOS's
/// SystemVersion.plist (its ProductVersion), Linux's os-release (its PRETTY_NAME, "Ubuntu 26.04 LTS"); the name alone
/// when the file says nothing usable, and on Windows, which keeps no such file (its version: `windows_name`). Short and
/// printable only, as it goes into About and a copied report.
pub(crate) fn system_name(os: &str, text: &str) -> String {
    let fit = |v: &str| -> Option<String> {
        let v = v.trim().trim_matches(|c| c == '"' || c == '\'').trim();
        (!v.is_empty() && v.len() <= 60 && v.chars().all(|c| !c.is_control())).then(|| v.to_string())
    };
    match os {
        "macos" => {
            let version = text.split_once("<key>ProductVersion</key>").and_then(|(_, rest)| rest.split_once("<string>")).and_then(|(_, rest)| rest.split_once("</string>")).map(|(v, _)| v)
                .filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_digit() || c == '.'));
            version.map_or_else(|| "macOS".to_string(), |v| format!("macOS {v}"))
        }
        "linux" => text.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).and_then(fit).unwrap_or_else(|| "Linux".to_string()),
        "windows" => "Windows".to_string(),
        other => other.to_string(),
    }
}

/// The third-party licences button of Settings > About: it opens the licences page the packages carry in the browser,
/// and says so greyed out in a build that has none.
fn licences_button(ui: &mut egui::Ui) {
    let licences = licences_page();
    let (label, hover) = match &licences {
        Some(p) => ("Third-party licences", format!("The licences of the crates and fonts built into the editor, in your browser ({})", shown_path(p))),
        None => ("Third-party licences: not in a development build", "The editor's packages carry the licences page (THIRD_PARTY_LICENSES.html); a build of your own has it once cargo about writes it into editor/target/dist (see editor/about.toml).".to_string()),
    };
    if ui.add_enabled(licences.is_some(), egui::Button::new(label)).on_hover_text(&hover).on_disabled_hover_text(&hover).clicked() {
        if let Some(p) = &licences { open_in_file_manager(p); }
    }
}

/// What changed, release by release (CHANGELOG.md), built into the program: Settings > About > Changes shows it.
pub(crate) const CHANGELOG: &str = include_str!("../../../CHANGELOG.md");

/// Memoized parse of [`CHANGELOG`] so Settings > About > Changes never re-parses Markdown every frame.
pub(crate) fn cached_changelog_blocks() -> &'static [(u8, String)] {
    static BLOCKS: std::sync::OnceLock<Vec<(u8, String)>> = std::sync::OnceLock::new();
    BLOCKS.get_or_init(|| changelog_blocks(CHANGELOG))
}

/// The changelog as Settings > About > Changes shows it: (kind, text), kind 2 a release's heading ("## …"), 3 a
/// part's ("### …"), 1 a point ("- …", its following lines joined), 0 a paragraph. Markdown's marks are taken out:
/// code's backticks, a link's address (its words stay), and the title.
pub(crate) fn changelog_blocks(md: &str) -> Vec<(u8, String)> {
    fn plain(t: &str) -> String {
        let mut out = String::new();
        let mut rest = t.replace('`', "");
        // [words](address) → words
        while let Some(open) = rest.find('[') {
            let Some(mid) = rest[open..].find("](").map(|m| open + m) else { break };
            let Some(close) = rest[mid..].find(')').map(|c| mid + c) else { break };
            out.push_str(&rest[..open]);
            out.push_str(&rest[open + 1..mid]);
            rest = rest[close + 1..].to_string();
        }
        out.push_str(&rest);
        out
    }
    let mut blocks: Vec<(u8, String)> = Vec::new();
    let mut joining = false;
    for line in md.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with("# ") {
            joining = false;
            continue;
        }
        if let Some(h) = t.strip_prefix("### ") {
            blocks.push((3, plain(h)));
            joining = false;
        } else if let Some(h) = t.strip_prefix("## ") {
            blocks.push((2, plain(h)));
            joining = false;
        } else if let Some(p) = t.strip_prefix("- ") {
            blocks.push((1, plain(p)));
            joining = true;
        } else if joining {
            // the next line of a point or a paragraph
            if let Some(b) = blocks.last_mut() {
                b.1.push(' ');
                b.1.push_str(&plain(t));
            }
        } else {
            blocks.push((0, plain(t)));
            joining = true;
        }
    }
    blocks
}

/// The Settings window's id: its title's, as egui gives a window by default, named here so that what brings it to the
/// front and unfolds it (`open_about`) finds the same window. Its fold state is egui's, under `.with("collapsing")`.
pub(crate) fn settings_window_id() -> egui::Id {
    egui::Id::new("Settings")
}

/// The Changes window's id, as `settings_window_id` names Settings'.
pub(crate) fn changes_window_id() -> egui::Id {
    egui::Id::new("Changes")
}

/// Whether Settings is over Changes, by their places in egui's order of the windows (back to front): Changes opens
/// over Settings, and the status bar's version (`open_about`) or a click brings Settings back over it. Changes is
/// taken to be on top when it cannot be told (either not drawn yet).
pub(crate) fn settings_over_changes(ctx: &egui::Context) -> bool {
    let at = |id: egui::Id| ctx.memory(|m| m.layer_ids().position(|l| l == egui::LayerId::new(egui::Order::Middle, id)));
    matches!((at(settings_window_id()), at(changes_window_id())), (Some(s), Some(c)) if s > c)
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) enum SettingsTab {
    #[default]
    Appearance,
    Camera,
    Editing,
    Files,
    Definitions,
    /// Which editor this is, the last tab: the status bar's version opens Settings on it (`open_about`).
    About,
}

impl SettingsTab {
    pub(crate) const ALL: [SettingsTab; 6] = [
        SettingsTab::Appearance,
        SettingsTab::Camera,
        SettingsTab::Editing,
        SettingsTab::Files,
        SettingsTab::Definitions,
        SettingsTab::About,
    ];

    pub(crate) fn label(&self) -> &'static str {
        match self {
            SettingsTab::Appearance => "🎨 Appearance",
            SettingsTab::Camera => "📷 Camera link",
            SettingsTab::Editing => "⚙ Editing & Compare",
            SettingsTab::Files => "📂 Backups & start-up",
            SettingsTab::Definitions => "📐 Camera support & web page",
            // U+2139, which egui's built-in emoji font (NotoEmoji) draws
            SettingsTab::About => "ℹ About",
        }
    }

    pub(crate) fn subtitle(&self) -> &'static str {
        match self {
            SettingsTab::Appearance => "Theme, font, text size, row spacing, keyboard shortcuts, and how setting names and values are shown.",
            SettingsTab::Camera => "USB or network connection, camera search and setup steps, known cameras, the camera login, and the camera link program.",
            SettingsTab::Editing => "How Compare and Memories start, and Expert mode for mapping work.",
            SettingsTab::Files => "The copies kept before saving or writing, what opens at start, and recent files.",
            SettingsTab::Definitions => "The files that tell the editor what each camera's settings mean, and the web page for a phone or tablet.",
            SettingsTab::About => "Which editor this is: its version, the system it runs on, the cameras it works with, the licence, the project's pages, what changed, and Copy details for a message about a problem.",
        }
    }
}

/// Pending confirmation inside Settings > Appearance > Reset to defaults.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ResetAsk {
    DisplayLayout,
    AllPrefs,
}

impl App {
    /// The proof line and badges are drawn only in Expert mode, with Settings' switch on (the window's and the page's rule).
    pub(crate) fn shows_proof(&self) -> bool { self.prefs.expert && self.prefs.show_proof }

    /// Record numbers beside setting names, likewise in Expert mode only.
    pub(crate) fn shows_record_ids(&self) -> bool { self.prefs.expert && self.prefs.show_record_ids }

    /// Expert feature: show and edit each shooting-mode copy independently.
    pub(crate) fn expert_mode_copies(&self) -> bool { self.prefs.expert && self.prefs.expert_mode_copies }

    /// Expert feature: show every memory set in Editing and Compare.
    pub(crate) fn expert_all_memories(&self) -> bool { self.prefs.expert && self.prefs.expert_all_memories }

    /// Expert feature: show internal, derived, and split settings.
    pub(crate) fn expert_hidden_settings(&self) -> bool { self.prefs.expert && self.prefs.expert_hidden_settings }

    /// Quick filter toggle for `Show hidden` in Edit, Compare, and View menus.
    /// Enabling it while Expert mode is off enables only `expert_hidden_settings` without
    /// turning on unrelated Expert diagnostics, unmapped pages, or raw-edit unlocks.
    pub(crate) fn set_show_hidden_settings(&mut self, on: bool) {
        if on == self.expert_hidden_settings() {
            return;
        }
        if on && !self.prefs.expert {
            self.prefs.expert = true;
            self.prefs.expert_mode_copies = false;
            self.prefs.expert_all_memories = false;
            self.prefs.expert_record_pages = false;
            self.prefs.expert_tech_details = false;
            self.prefs.expert_unlock_edits = false;
            self.prefs.show_record_ids = false;
            self.prefs.show_proof = false;
            self.prefs.expert_hidden_settings = true;
        } else {
            self.prefs.expert_hidden_settings = on;
        }
        self.caches.rows_cache.borrow_mut().clear();
        self.sync_expert_state();
        self.prefs.save();
    }

    /// Quick toggle for `Unlock unproved edits` in inline cards, the detail panel, and View menu.
    /// Enabling it while Expert mode is off enables only `expert_unlock_edits` without
    /// turning on hidden settings, diagnostics, unmapped pages, or record IDs.
    pub(crate) fn set_unlock_unproved_edits(&mut self, on: bool) {
        if on == self.expert_unlock_edits() {
            return;
        }
        if on && !self.prefs.expert {
            self.prefs.expert = true;
            self.prefs.expert_mode_copies = false;
            self.prefs.expert_all_memories = false;
            self.prefs.expert_hidden_settings = false;
            self.prefs.expert_record_pages = false;
            self.prefs.expert_tech_details = false;
            self.prefs.show_record_ids = false;
            self.prefs.show_proof = false;
            self.prefs.expert_unlock_edits = true;
        } else {
            self.prefs.expert_unlock_edits = on;
        }
        self.caches.rows_cache.borrow_mut().clear();
        self.sync_expert_state();
        self.prefs.save();
        self.status = if on {
            "Unlocked unverified settings for editing (Save and Write to camera still flag unchecked values).".into()
        } else {
            "Locked unverified settings (view-only outside Expert mode).".into()
        };
    }

    /// Expert feature: show Unmapped records and Record map pages.
    pub(crate) fn expert_record_pages(&self) -> bool { self.prefs.expert && self.prefs.expert_record_pages }

    /// Expert feature: show mapping notes, record addresses, Open with…, and diagnostic logs.
    pub(crate) fn expert_tech_details(&self) -> bool { self.prefs.expert && self.prefs.expert_tech_details }

    /// Expert feature: unlock view-only, unproved, disputed, and protected settings for editing.
    pub(crate) fn expert_unlock_edits(&self) -> bool { self.prefs.expert && self.prefs.expert_unlock_edits }

    /// Expert feature: suppress automatic Camera link popups and surface status in the bottom bar pill instead.
    pub(crate) fn expert_quiet_link(&self) -> bool { self.prefs.expert && self.prefs.expert_quiet_link }

    /// Expert feature: skip downloading the camera's current settings before opening/confirming Write to camera.
    pub(crate) fn expert_skip_pre_write_read(&self) -> bool { self.prefs.expert && self.prefs.expert_skip_pre_write_read }

    /// Expert feature: skip waiting for restart and reading the camera back after an upload completes.
    pub(crate) fn expert_skip_post_write_verify(&self) -> bool { self.prefs.expert && self.prefs.expert_skip_post_write_verify }

    /// Sync runtime flags and active pages/columns after toggling Expert mode or any individual Expert setting.
    pub(crate) fn sync_expert_state(&mut self) {
        if !self.prefs.expert {
            self.expert_off();
            return;
        }
        self.allow_unobserved = self.prefs.allow_unobserved;
        self.allow_raw_edits = self.prefs.allow_raw_edits;
        if !self.expert_record_pages() {
            if matches!(self.view, View::Unmapped | View::Records) {
                self.view = View::Main;
            }
            self.cmp_mem.compare_records = false;
        }
        if !self.expert_tech_details() && self.doc.as_ref().is_some_and(|d| d.override_def.is_some()) {
            self.override_definition(None);
        }
        if !self.expert_all_memories() {
            let allowed = self.shown_sections();
            if !allowed.contains(&self.target) {
                self.target = 0;
            }
            self.cols.retain(|c| allowed.contains(&c.section));
        }
        if self.doc.is_some()
            && (!self.prefs.expert_menu_open.is_empty() || !self.prefs.expert_camera_menu_open.is_empty())
        {
            self.apply_open_fold_policy();
        }
    }

    /// What turning Expert mode off hides again: its pages, the other memory sets, the raw switches, and a
    /// definition chosen by hand for the open file (the file is read with the one its header picks again).
    pub(crate) fn expert_off(&mut self) {
        if matches!(self.view, View::Unmapped | View::Records) { self.view = View::Main; }
        self.cmp_mem.compare_records = false;
        if self.doc.as_ref().is_some_and(|d| d.override_def.is_some()) {
            self.override_definition(None);
        }
        let primary = self.dial_sets();
        if self.target != 0 && !primary.contains(&self.target) { self.target = 0; }
        self.cols.retain(|c| c.section == 0 || primary.contains(&c.section));
        self.allow_unobserved = false;
        self.allow_raw_edits = false;
        if self.doc.is_some()
            && (!self.prefs.expert_menu_open.is_empty() || !self.prefs.expert_camera_menu_open.is_empty())
        {
            self.apply_open_fold_policy();
        }
    }

    /// Apply display & layout defaults while keeping open/recent files, saved cameras, backups, and web server settings.
    pub(crate) fn apply_reset_display_and_layout(&mut self, ctx: &egui::Context) {
        self.prefs.reset_display_and_layout();
        self.apply_post_reset_runtime(ctx);
        self.status = "Display and layout settings reset to defaults.".into();
        self.toast = Some((self.status.clone(), std::time::Instant::now()));
    }

    /// Reset all preferences (`Prefs::default()`) and live layout while keeping open/saved files, backups, and camera login.
    pub(crate) fn apply_reset_all_prefs(&mut self, ctx: &egui::Context) {
        self.prefs.reset_all();
        self.session_reset_at = Some((self.mode == Mode::Compare, self.target, self.view.key().to_string()));
        self.follow_steps_rule();
        self.apply_post_reset_runtime(ctx);
        self.status = "All preferences reset to defaults (open files, backups, and camera login kept).".into();
        self.toast = Some((self.status.clone(), std::time::Instant::now()));
    }

    fn apply_post_reset_runtime(&mut self, ctx: &egui::Context) {
        self.show_raw = self.prefs.show_raw;
        self.cmp_mem.matrix_only_diff = self.prefs.matrix_only_diff;
        self.cmp_mem.matrix_only_same = false;
        self.sync_expert_state();
        self.folded = self.all_fold_keys();
        self.cmp_mem.matrix_closed.clear();
        self.all_closed.clear();
        self.all_head = None;
        self.cmp_mem.mem_closed.clear();
        self.inspect_opt.borrow_mut().clear();
        self.item_strip = None;
        self.detail_nav.detail_pane_sub.set(false);
        self.sub_view = None;
        self.caches.rows_cache.borrow_mut().clear();
        *self.open_page.borrow_mut() = None;
        *self.open_drill.borrow_mut() = None;
        *self.open_table.borrow_mut() = None;
        if self.doc.is_some() && self.cols.iter().all(|c| c.src == Src::A) {
            self.cols = self.start_cols();
        }
        self.window_changed = None;
        self.place_to_restore = None;
        self.window_save = WindowSave::PendingReset;
        ctx.set_zoom_factor(self.prefs.clean_zoom());
        ctx.data_mut(|d| d.clear());
        ctx.memory_mut(|m| m.reset_areas());
        self.settings_reset_ask = None;
        self.prefs.save();
        ctx.request_repaint();
    }

    pub(crate) fn settings_card<R>(ui: &mut egui::Ui, title: &str, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
        let ret = egui::Frame::group(ui.style())
            .inner_margin(egui::Margin::same(12))
            .corner_radius(2.0)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new(title).strong().size(14.0));
                ui.add_space(6.0);
                add_contents(ui)
            })
            .inner;
        ui.add_space(8.0);
        ret
    }

    /// A card like `settings_card` that folds: a click on its title opens or folds it, and `open` says which.
    pub(crate) fn settings_card_folding(ui: &mut egui::Ui, title: &str, open: &mut bool, add_contents: impl FnOnce(&mut egui::Ui)) {
        egui::Frame::group(ui.style())
            .inner_margin(egui::Margin::same(12))
            .corner_radius(2.0)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                let r = egui::CollapsingHeader::new(RichText::new(title).strong().size(14.0))
                    .open(Some(*open))
                    .show_unindented(ui, |ui| {
                        ui.add_space(2.0);
                        add_contents(ui)
                    });
                if r.header_response.clicked() {
                    *open = !*open;
                    ui.ctx().request_repaint();
                }
            });
        ui.add_space(8.0);
    }

    /// Top-left position that centers a floating window of `(width, height)` inside the main viewport (clamped to a 12 pt margin).
    pub(crate) fn centered_window_pos(ctx: &egui::Context, width: f32, height: f32) -> egui::Pos2 {
        let avail = ctx.screen_rect().shrink(12.0);
        let w = width.clamp(200.0_f32.min(avail.width().max(1.0)), avail.width().max(1.0));
        let h = height.clamp(120.0_f32.min(avail.height().max(1.0)), avail.height().max(1.0));
        egui::pos2(
            (avail.center().x - w * 0.5).max(avail.left()),
            (avail.center().y - h * 0.5).max(avail.top()),
        )
    }

    /// Configure a resizable floating sub-window with persisted `[x, y, w, h]` geometry (clamped to the current viewport),
    /// centered default opening position, and generous vertical/horizontal expansion bounds up to the main viewport.
    pub(crate) fn prepare_window<'a>(
        prefs: &Prefs,
        ctx: &egui::Context,
        key: &str,
        id: egui::Id,
        win: egui::Window<'a>,
        default_size: [f32; 2],
        min_size: [f32; 2],
    ) -> egui::Window<'a> {
        let screen = ctx.screen_rect();
        let avail = screen.shrink(12.0);
        let max_w = (avail.width() - 16.0).max(260.0);
        // egui's max_height constrains the inner body, excluding title bar and frame margins (~44 pt).
        let max_h = (avail.height() - 44.0).max(180.0);
        let min_w = min_size[0].min(max_w);
        let min_h = min_size[1].min(max_h);
        let (pos, w, h) = match prefs.sub_windows.get(key).copied() {
            Some([sx, sy, sw, sh])
                if [sx, sy, sw, sh].iter().all(|v| v.is_finite()) && sw >= 200.0 && sh >= 120.0 =>
            {
                let cw = sw.clamp(min_w, max_w);
                let ch = sh.clamp(min_h, max_h);
                let cx = sx.clamp(avail.left(), (avail.right() - cw).max(avail.left()));
                let cy = sy.clamp(avail.top(), (avail.bottom() - ch).max(avail.top()));
                (egui::pos2(cx, cy), cw, ch)
            }
            _ => {
                let cw = default_size[0].clamp(min_w, max_w);
                let ch = default_size[1].clamp(min_h, max_h);
                (Self::centered_window_pos(ctx, cw, ch), cw, ch)
            }
        };
        win.id(id)
            .resizable(true)
            .default_pos(pos)
            .default_size([w, h])
            .min_width(min_w)
            .min_height(min_h)
            .max_width(max_w)
            .max_height(max_h)
            .constrain_to(screen)
    }

    /// Persist a resizable floating sub-window's `[x, y, w, h]` rectangle after it settles (1 s debounced save).
    pub(crate) fn record_sub_window_rect<R>(
        &mut self,
        key: &str,
        resp: Option<&egui::InnerResponse<Option<R>>>,
    ) {
        let Some(inner) = resp else { return };
        if inner.inner.is_none() {
            return;
        }
        let r = inner.response.rect;
        if !r.is_finite() || r.width() < 200.0 || r.height() < 120.0 {
            return;
        }
        let rect = [r.min.x.round(), r.min.y.round(), r.width().round(), r.height().round()];
        if self.prefs.sub_windows.get(key).copied() != Some(rect) {
            self.prefs.sub_windows.insert(key.to_string(), rect);
            self.window_changed = Some(std::time::Instant::now());
        }
    }

    pub(crate) fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.show_settings {
            clear_modal_open_marker(ctx, "settings");
            return;
        }
        let mut open = self.show_settings;
        let mut changed = false;
        let mut reload = false;
        let mut open_file: Option<PathBuf> = None;
        let mut cards = CameraCardsOutcome::default();
        let mut pending_reset: Option<ResetAsk> = None;
        let prev_tab = self.settings_tab;
        let id = settings_window_id();
        if std::mem::take(&mut self.raise_settings) && open {
            // opened from the status bar's version: over the other windows, and unfolded if its title bar folded it
            ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, id));
            let mut fold = egui::collapsing_header::CollapsingState::load_with_default_open(ctx, id.with("collapsing"), true);
            fold.set_open(true);
            fold.store(ctx);
        }
        let resp = Self::prepare_window(
            &self.prefs,
            ctx,
            "settings",
            id,
            egui::Window::new("Settings").open(&mut open),
            [860.0, 640.0],
            [560.0, 360.0],
        )
        .show(ctx, |ui| {
            modal_window_scope(ui, "settings", None, |ui| {
                let mut tab_ids = [egui::Id::NULL; 4];
                let mut tab_focused = None;
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().button_padding = egui::vec2(8.0, 5.0);
                    for (ti, tab) in SettingsTab::ALL.into_iter().enumerate() {
                        let r = ui.selectable_value(&mut self.settings_tab, tab, RichText::new(tab.label()).size(14.0).strong());
                        if let Some(slot) = tab_ids.get_mut(ti) {
                            *slot = r.id;
                        }
                        if r.has_focus() {
                            tab_focused = Some(ti);
                        }
                    }
                });
                if let Some(ti) = tab_focused {
                    if !self.any_popup_or_menu_open(ui.ctx()) {
                        let (l, r) = ui.input(|i| (i.key_pressed(egui::Key::ArrowLeft), i.key_pressed(egui::Key::ArrowRight)));
                        if (l || r) && !SettingsTab::ALL.is_empty() {
                            let next = if r { (ti + 1) % SettingsTab::ALL.len() } else { (ti + SettingsTab::ALL.len() - 1) % SettingsTab::ALL.len() };
                            self.settings_tab = SettingsTab::ALL[next];
                            if let Some(&nid) = tab_ids.get(next) {
                                ui.ctx().memory_mut(|m| m.request_focus(nid));
                            }
                        }
                    }
                }
                ui.separator();
                ui.label(RichText::new(self.settings_tab.subtitle()).small().color(tone::weak(ui.visuals())));
                ui.add_space(6.0);

                // Dock the footer before the ScrollArea so dragging Settings taller/shorter expands the content pane smoothly.
                egui::TopBottomPanel::bottom("settings_footer")
                    .frame(egui::Frame::NONE)
                    .show_separator_line(false)
                    .show_inside(ui, |ui| {
                        ui.separator();
                        ui.label(RichText::new("⚙ Settings are kept on this computer").small().color(tone::weak(ui.visuals())))
                            .on_hover_text(format!("Preferences file: {}", shown_path(&Prefs::path())));
                    });

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        match self.settings_tab {
                            SettingsTab::Appearance => {
                                Self::settings_card(ui, "Theme and text size", |ui| {
                                    if self.draw_theme_selector(ui) {
                                        changed = true;
                                    }
                                    ui.add_space(6.0);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label("Highlight color:");
                                        let cur_hi = self.prefs.clean_highlight_mode();
                                        for (mode, tip) in [
                                            (prefs::HighlightMode::SonyOrange, "Use Sony camera orange for selections, focus rings, and active tiles across every theme"),
                                            (prefs::HighlightMode::FollowTheme, "Use the selected theme's own native accent color"),
                                            (prefs::HighlightMode::Custom, "Pick any custom highlight color (contrast is adjusted automatically)"),
                                        ] {
                                            if ui.selectable_label(cur_hi == mode, mode.label()).on_hover_text(tip).clicked() && cur_hi != mode {
                                                self.prefs.highlight_mode = mode.slug().into();
                                                if mode == prefs::HighlightMode::Custom && self.prefs.highlight_color.trim().is_empty() {
                                                    self.prefs.highlight_color = self.prefs.highlight_hex();
                                                }
                                                changed = true;
                                            }
                                        }
                                        if cur_hi == prefs::HighlightMode::Custom {
                                            let mut rgb = self.prefs.clean_highlight_rgb();
                                            if ui.color_edit_button_srgb(&mut rgb).changed() {
                                                self.prefs.highlight_color = format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]);
                                                changed = true;
                                            }
                                            let hex_id = egui::Id::new("settings_hi_hex");
                                            let cur_hex = self.prefs.highlight_hex();
                                            let mut buf = ui.ctx().data(|d| d.get_temp::<String>(hex_id)).unwrap_or_else(|| cur_hex.clone());
                                            let resp = ui.add(egui::TextEdit::singleline(&mut buf).desired_width(72.0).char_limit(7).hint_text("#f2762e"));
                                            if let Some([r, g, b]) = prefs::parse_hex_rgb(&buf) {
                                                let norm = format!("#{r:02x}{g:02x}{b:02x}");
                                                if self.prefs.highlight_color != norm {
                                                    self.prefs.highlight_color = norm;
                                                    changed = true;
                                                }
                                            }
                                            if resp.lost_focus() {
                                                buf = self.prefs.highlight_hex();
                                            }
                                            ui.ctx().data_mut(|d| d.insert_temp(hex_id, buf));
                                        }
                                    });
                                    ui.add_space(6.0);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label("Font:");
                                        let cur_font = self.prefs.font();
                                        for (slug, label, tip) in Prefs::FONT_CHOICES {
                                            if ui.selectable_label(cur_font == slug, label).on_hover_text(tip).clicked() && cur_font != slug {
                                                self.prefs.font = slug.into();
                                                changed = true;
                                            }
                                        }
                                    });
                                    ui.add_space(6.0);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label("Text size:");
                                        let presets = [(0.9, "90%"), (1.0, "100%"), (1.15, "115%"), (1.3, "130%"), (1.5, "150%")];
                                        for (val, label) in presets {
                                            let active = (self.prefs.clean_zoom() - val).abs() < 0.02;
                                            if ui.selectable_label(active, label).clicked() {
                                                self.prefs.zoom = val;
                                                ctx.set_zoom_factor(val);
                                                changed = true;
                                            }
                                        }
                                        let is_mac = is_mac_os(ctx);
                                        if named(ui.button("−"), "Smaller text").on_hover_text(if is_mac { "Smaller text (⌘ −)" } else { "Smaller text (Ctrl −)" }).clicked() {
                                            self.prefs.step_zoom(-0.1);
                                            ctx.set_zoom_factor(self.prefs.clean_zoom());
                                            changed = true;
                                        }
                                        if named(ui.button("+"), "Larger text").on_hover_text(if is_mac { "Larger text (⌘ +)" } else { "Larger text (Ctrl +)" }).clicked() {
                                            self.prefs.step_zoom(0.1);
                                            ctx.set_zoom_factor(self.prefs.clean_zoom());
                                            changed = true;
                                        }
                                    });
                                    let zoom_hint = if is_mac_os(ctx) {
                                        "Shortcut: ⌘ + and ⌘ −, or ⌘ 0 for 100%."
                                    } else {
                                        "Shortcut: Ctrl + and Ctrl −, or Ctrl 0 for 100%."
                                    };
                                    ui.label(RichText::new(zoom_hint).small().color(tone::weak(ui.visuals())));
                                    ui.add_space(4.0);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label("Row spacing:");
                                        if ui.selectable_label(self.prefs.density == 0, "Compact").clicked() {
                                            self.prefs.density = 0;
                                            changed = true;
                                        }
                                        if ui.selectable_label(self.prefs.density == 1, "Comfortable").clicked() {
                                            self.prefs.density = 1;
                                            changed = true;
                                        }
                                        if ui.selectable_label(self.prefs.density == 2, "Spacious").clicked() {
                                            self.prefs.density = 2;
                                            changed = true;
                                        }
                                    });
                                });

                                Self::settings_card(ui, "Keyboard shortcuts", |ui| {
                                    let is_mac = is_mac_os(ctx);
                                    let f = |s: &egui::KeyboardShortcut| format_shortcut(ctx, s);
                                    let rows: Vec<(String, &str)> = vec![
                                        (f(&KEY_OPEN), "Open a settings file"),
                                        (f(&KEY_SAVE), "Save (prompts Save As on first save to protect the original file)"),
                                        (f(&KEY_SAVE_AS), "Save As"),
                                        (f(&KEY_SAVE_ALL), "Compare: Save All open edited files"),
                                        (f(&KEY_SWAP), "Compare: swap File A and File B"),
                                        (f(&KEY_FIND), "Search"),
                                        (f(&KEY_CLOSE), "Close the file (with unsaved edits it asks first)"),
                                        (f(&KEY_READ), "Read the camera (with the camera link program)"),
                                        (f(&KEY_SETTINGS), "Settings"),
                                        (f(&KEY_TOGGLE_RAIL), "Toggle left Menu pane between pinned open and collapsed"),
                                        (f(&KEY_TOGGLE_GROUPS_RAIL), "Toggle left Subgroups pane between pinned open and collapsed"),
                                        (format!("{} / {}", f(&KEY_UNDO), f(&KEY_REDO)), if is_mac { "Undo / Redo" } else { "Undo / Redo (also Ctrl+Y)" }),
                                        (
                                            if is_mac { "F3 / ⇧ F3".into() } else { "F3 / Shift+F3".into() },
                                            if is_mac {
                                                "Edit: the next / previous edit. Compare: the next / previous difference (also ⌥ ↓ / ⌥ ↑)"
                                            } else {
                                                "Edit: the next / previous edit. Compare: the next / previous difference (also Alt+↓ / Alt+↑)"
                                            },
                                        ),
                                        ("← → ↑ ↓".into(), "Edit: move through menu panes, horizontal option/filter strips, option boxes and Detail split panes"),
                                        (if is_mac { "Tab / ⇧ Tab".into() } else { "Tab / Shift+Tab".into() }, "Edit: cycle forward / backward through panes and Detail sub-panes (or move through focused toolbar controls)"),
                                        (format!("{} / {}", f(&KEY_COLLAPSE_ALL), f(&KEY_EXPAND_ALL)), "Collapse all / expand all, where the view in front has groups that fold (elsewhere they do nothing)"),
                                        ("Esc".into(), "Close the window on top, step back from a drilled-in menu page, or clear the search"),
                                        (if is_mac { "⌘ + / ⌘ − / ⌘ 0".into() } else { "Ctrl + / Ctrl − / Ctrl 0".into() }, "Larger / smaller text / 100%"),
                                    ];
                                    egui::Grid::new("shortcuts").num_columns(2).spacing([16.0, 3.0]).show(ui, |ui| {
                                        for (keys, what) in rows {
                                            ui.label(RichText::new(keys).strong());
                                            ui.add(egui::Label::new(what).wrap());
                                            ui.end_row();
                                        }
                                    });
                                });

                                Self::settings_card(ui, "Menu", |ui| {
                                    if ui.checkbox(&mut self.prefs.show_raw, "Show raw values (number stored beside each value's name)")
                                        .on_hover_text("Display the raw integer stored in the settings file next to the camera's value")
                                        .changed()
                                    {
                                        self.show_raw = self.prefs.show_raw;
                                        changed = true;
                                    }
                                    if ui.checkbox(&mut self.prefs.show_no_record, "Show rows the file does not hold").on_hover_text("The camera's menu rows a settings file does not store, shown in camera order and marked Camera only").changed() {
                                        changed = true;
                                    }
                                    if self.places() {
                                        ui.horizontal(|ui| {
                                            ui.label("Layout:");
                                            let flat = self.prefs.flat_list;
                                            if ui.selectable_label(!flat, "As on the camera")
                                                .on_hover_text("The rows in the camera's order, each submenu's rows indented under it, as the camera's menu lists them")
                                                .clicked()
                                            {
                                                self.set_flat_list(false);
                                            }
                                            if ui.selectable_label(flat, "Flat list")
                                                .on_hover_text("Every setting of the group in one list")
                                                .clicked()
                                            {
                                                self.set_flat_list(true);
                                            }
                                        });
                                    }
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label("Photographer guide (AI):");
                                        let cur_ai = self.prefs.clean_ai_help_mode();
                                        for (mode, label, tip) in [
                                            (AiHelpMode::Brief, "Brief", "Show concise 1-sentence summary below camera help"),
                                            (AiHelpMode::Detailed, "Detailed", "Show summary plus extended photographer tips"),
                                            (AiHelpMode::Off, "Off", "Hide AI photographer guide (keeps real camera help)"),
                                        ] {
                                            if ui.selectable_label(cur_ai == mode, label)
                                                .on_hover_text(tip)
                                                .clicked()
                                            {
                                                self.set_ai_help_mode(mode);
                                            }
                                        }
                                    });
                                });

                                Self::settings_card(ui, "Reset to defaults", |ui| {
                                    ui.add(egui::Label::new(
                                        RichText::new("Open files, unsaved edits, saved files, backups on disk, custom definitions, and camera login credentials are never removed.")
                                            .small()
                                            .color(tone::weak(ui.visuals())),
                                    ).wrap());
                                    ui.add_space(6.0);
                                    match self.settings_reset_ask {
                                        None => {
                                            ui.horizontal_wrapped(|ui| {
                                                if ui.button("Reset display & layout defaults…")
                                                    .on_hover_text("Reset theme, text size, row spacing, menu/compare/Expert display options, folded sections, window size and position, and pane/column widths. Keeps open and recent files, backups, saved cameras, and web page settings.")
                                                    .clicked()
                                                {
                                                    self.settings_reset_ask = Some(ResetAsk::DisplayLayout);
                                                }
                                                if ui.button("Reset all preferences…")
                                                    .on_hover_text("Reset every stored preference (display, layout, recent files, start-up restore, saved cameras, and web page settings) to defaults. Keeps open files, backups, and camera login credentials.")
                                                    .clicked()
                                                {
                                                    self.settings_reset_ask = Some(ResetAsk::AllPrefs);
                                                }
                                            });
                                        }
                                        Some(ResetAsk::DisplayLayout) => {
                                            egui::Frame::group(ui.style())
                                                .fill(tone::boxed(ui.visuals()))
                                                .inner_margin(egui::Margin::same(10))
                                                .corner_radius(2.0)
                                                .show(ui, |ui| {
                                                    ui.label(RichText::new("Reset display & layout defaults?").strong());
                                                    ui.add(egui::Label::new(
                                                        RichText::new("Resets theme, text size, row spacing, menu/compare/Expert display switches, folded headings, window size and position, and pane/table column widths. Keeps open and recent files, saved cameras, backup/start-up, and web page settings.")
                                                            .small(),
                                                    ).wrap());
                                                    ui.add_space(6.0);
                                                    ui.horizontal(|ui| {
                                                        if ui.button("Confirm reset").clicked() {
                                                            pending_reset = Some(ResetAsk::DisplayLayout);
                                                        }
                                                        if ui.button("Cancel").clicked() {
                                                            self.settings_reset_ask = None;
                                                        }
                                                    });
                                                });
                                        }
                                        Some(ResetAsk::AllPrefs) => {
                                            egui::Frame::group(ui.style())
                                                .fill(tone::boxed(ui.visuals()))
                                                .inner_margin(egui::Margin::same(10))
                                                .corner_radius(2.0)
                                                .show(ui, |ui| {
                                                    ui.label(RichText::new("Reset all preferences?").strong().color(tone::bad(ui.visuals())));
                                                    ui.add(egui::Label::new(
                                                        RichText::new("Resets all display and layout settings, plus recent files, start-up session restore, saved cameras/link settings, and web page settings. Open files, unsaved edits, backups, custom definitions, and camera login credentials are kept.")
                                                            .small(),
                                                    ).wrap());
                                                    ui.add_space(6.0);
                                                    ui.horizontal(|ui| {
                                                        if ui.button("Reset all preferences").clicked() {
                                                            pending_reset = Some(ResetAsk::AllPrefs);
                                                        }
                                                        if ui.button("Cancel").clicked() {
                                                            self.settings_reset_ask = None;
                                                        }
                                                    });
                                                });
                                        }
                                    }
                                });

                            }

                            SettingsTab::Camera => {
                                cards = self.camera_cards(ui);
                            }

                            SettingsTab::Editing => {
                                Self::settings_card(ui, "Compare and Memories", |ui| {
                                    if ui.checkbox(&mut self.prefs.matrix_only_diff, "Compare starts with only the rows that differ").changed() {
                                        self.cmp_mem.matrix_only_diff = self.prefs.matrix_only_diff;
                                        self.cmp_mem.matrix_only_same = false;
                                        changed = true;
                                    }
                                    // the first two shooting modes the definition names (Stills, Movie, …)
                                    let label = match self.schema.camera.more_columns_modes() {
                                        Some((first, second)) => format!("Compare starts with the {second} memories too, beside the live settings and the {first} memories"),
                                        None => "Compare starts with a second shooting mode's memories too".to_string(),
                                    };
                                    if ui.checkbox(&mut self.prefs.all_memory_cols, label).changed() {
                                        changed = true;
                                        if self.doc.is_some() && self.cols.iter().all(|c| c.src == Src::A) {
                                            self.cols = self.start_cols();
                                        }
                                    }
                                });

                                Self::settings_card(ui, "Expert mode", |ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        if ui.checkbox(&mut self.prefs.expert, "Expert mode")
                                            .on_hover_text("Master switch for advanced and mapping options. Choose individual features below.")
                                            .changed()
                                        {
                                            self.sync_expert_state();
                                            changed = true;
                                        }
                                        if self.prefs.expert {
                                            ui.add_space(8.0);
                                            if ui.small_button("All off")
                                                .on_hover_text("Turn off all individual Expert features so you can enable just the ones you want")
                                                .clicked()
                                            {
                                                self.prefs.expert_mode_copies = false;
                                                self.prefs.expert_all_memories = false;
                                                self.prefs.expert_hidden_settings = false;
                                                self.prefs.expert_record_pages = false;
                                                self.prefs.expert_tech_details = false;
                                                self.prefs.expert_unlock_edits = false;
                                                self.prefs.expert_quiet_link = false;
                                                self.prefs.expert_skip_pre_write_read = false;
                                                self.prefs.expert_skip_post_write_verify = false;
                                                self.prefs.show_record_ids = false;
                                                self.prefs.show_proof = false;
                                                self.prefs.allow_unobserved = false;
                                                self.prefs.allow_raw_edits = false;
                                                let had_open_mode = !self.prefs.expert_menu_open.is_empty();
                                                self.prefs.expert_menu_open.clear();
                                                self.sync_expert_state();
                                                if had_open_mode && self.doc.is_some() {
                                                    self.apply_open_fold_policy();
                                                }
                                                changed = true;
                                            }
                                            if ui.small_button("Defaults")
                                                .on_hover_text("Enable the standard Expert views while keeping raw value codes and editing overrides off")
                                                .clicked()
                                            {
                                                self.prefs.expert_mode_copies = true;
                                                self.prefs.expert_all_memories = true;
                                                self.prefs.expert_hidden_settings = true;
                                                self.prefs.expert_record_pages = true;
                                                self.prefs.expert_tech_details = true;
                                                self.prefs.expert_unlock_edits = true;
                                                self.prefs.expert_quiet_link = false;
                                                self.prefs.expert_skip_pre_write_read = false;
                                                self.prefs.expert_skip_post_write_verify = false;
                                                self.prefs.show_record_ids = false;
                                                self.prefs.show_proof = false;
                                                self.prefs.allow_unobserved = false;
                                                self.prefs.allow_raw_edits = false;
                                                let had_open_mode = !self.prefs.expert_menu_open.is_empty();
                                                self.prefs.expert_menu_open.clear();
                                                self.sync_expert_state();
                                                if had_open_mode && self.doc.is_some() {
                                                    self.apply_open_fold_policy();
                                                }
                                                changed = true;
                                            }
                                        }
                                    });
                                    ui.indent("expert_indented", |ui| {
                                        ui.add_enabled_ui(self.prefs.expert, |ui| {
                                            ui.label(RichText::new("Layout & data").small().strong().color(tone::weak(ui.visuals())));
                                            if ui.checkbox(&mut self.prefs.expert_mode_copies, "Separate shooting-mode copies (show and edit each mode's copy independently)").changed() {
                                                self.sync_expert_state();
                                                changed = true;
                                            }
                                            if ui.checkbox(&mut self.prefs.expert_all_memories, "Show every memory set in Editing and Compare").changed() {
                                                self.sync_expert_state();
                                                changed = true;
                                            }
                                            if ui.checkbox(&mut self.prefs.expert_hidden_settings, "Show settings not on the camera's menu (off-menu & internal records)").changed() {
                                                self.sync_expert_state();
                                                changed = true;
                                            }
                                            if ui.checkbox(&mut self.prefs.expert_record_pages, "Show Unmapped records and Record map pages").changed() {
                                                self.sync_expert_state();
                                                changed = true;
                                            }
                                            ui.add_space(4.0);
                                            ui.label("Menu state when opening a file:")
                                                .on_hover_text("Choose whether menus start expanded, collapsed, or as last left when opening a file");
                                            let cur_open = self.prefs.clean_menu_open();
                                            ui.horizontal_wrapped(|ui| {
                                                for mode in [MenuOpenMode::Remember, MenuOpenMode::Expanded, MenuOpenMode::Collapsed] {
                                                    if ui.selectable_label(cur_open == mode, mode.label()).clicked() {
                                                        self.prefs.expert_menu_open = if mode == MenuOpenMode::Remember {
                                                            String::new()
                                                        } else {
                                                            mode.slug().to_string()
                                                        };
                                                        if self.doc.is_some() {
                                                            self.apply_open_fold_policy();
                                                        }
                                                        changed = true;
                                                    }
                                                }
                                            });
                                            let mut cam_targets: Vec<(String, String)> = Vec::new();
                                            for k in &self.prefs.cameras {
                                                let key = k.scope_key();
                                                if cam_targets.iter().any(|(ek, _)| ek == &key) {
                                                    continue;
                                                }
                                                let base = if !k.name.trim().is_empty() {
                                                    k.name.trim().to_string()
                                                } else {
                                                    self.defs.model_words(&k.model)
                                                };
                                                let link = k.link_text();
                                                let label = if link.is_empty() { base } else { format!("{base} ({link})") };
                                                cam_targets.push((key, label));
                                            }
                                            if let Some(def) = self.fold_def_id() {
                                                if self.active_known_camera_for(None).is_none()
                                                    && !cam_targets.iter().any(|(ek, _)| ek == &def)
                                                {
                                                    let label = format!("{} (fw {}, file definition)", self.schema.model_words(), self.schema.firmware());
                                                    cam_targets.push((def, label));
                                                }
                                            }
                                            for key in self.prefs.expert_camera_menu_open.keys() {
                                                if !cam_targets.iter().any(|(ek, _)| ek == key) {
                                                    cam_targets.push((key.clone(), key.clone()));
                                                }
                                            }
                                            if cam_targets.is_empty() {
                                                ui.indent("cam_menu_open_empty", |ui| {
                                                    ui.label(RichText::new("Connect a camera or open a file to set per-camera overrides.").small().color(tone::weak(ui.visuals())));
                                                });
                                            } else {
                                                ui.indent("cam_menu_open_rows", |ui| {
                                                    ui.label(RichText::new("Per-camera overrides").small().color(tone::weak(ui.visuals())));
                                                    for (key, label) in cam_targets {
                                                        let current = self.prefs.camera_menu_open_override(&key);
                                                        let shown = current.map_or("Follow default", MenuOpenMode::label);
                                                        let mut picked: Option<&'static str> = None;
                                                        ui.horizontal(|ui| {
                                                            ui.label(RichText::new(&label).small());
                                                            egui::ComboBox::from_id_salt(("cam_menu_open", &key))
                                                                .selected_text(shown)
                                                                .show_ui(ui, |ui| {
                                                                    full_width_combo_menu(ui, |ui| {
                                                                        if ui.selectable_label(current.is_none(), "Follow default").clicked() {
                                                                            picked = Some("");
                                                                        }
                                                                        for m in [MenuOpenMode::Remember, MenuOpenMode::Expanded, MenuOpenMode::Collapsed] {
                                                                            if ui.selectable_label(current == Some(m), m.label()).clicked() {
                                                                                picked = Some(m.slug());
                                                                            }
                                                                        }
                                                                    });
                                                                });
                                                        });
                                                        if let Some(slug) = picked {
                                                            self.prefs.set_camera_menu_open_override(&key, slug);
                                                            if self.doc.is_some() {
                                                                self.apply_open_fold_policy();
                                                            }
                                                            changed = true;
                                                        }
                                                    }
                                                });
                                            }
                                            ui.add_space(4.0);
                                            ui.label(RichText::new("Mapping & diagnostics").small().strong().color(tone::weak(ui.visuals())));
                                            if ui.checkbox(&mut self.prefs.expert_tech_details, "Show mapping notes, record addresses, Open with…, and diagnostic logs").changed() {
                                                self.sync_expert_state();
                                                changed = true;
                                            }
                                            if ui.checkbox(&mut self.prefs.show_record_ids, "Show each setting's record number beside its name (for mapping work)").changed() {
                                                changed = true;
                                            }
                                            if ui.checkbox(&mut self.prefs.show_proof, "Show whether each setting was proved on the camera (e.g. Proved on the camera (3/3))").changed() {
                                                changed = true;
                                            }
                                            if ui.checkbox(&mut self.prefs.expert_quiet_link, "Skip camera connection popups (show live status in the bottom bar instead)")
                                                .on_hover_text("Reads, writes, and connection failures update the bottom status bar pill instead of opening a blocking popup. Click the bottom camera pill whenever you want the full report or Retry controls.")
                                                .changed()
                                            {
                                                self.sync_expert_state();
                                                changed = true;
                                            }
                                            ui.add_space(4.0);
                                            ui.label(RichText::new("Editing overrides (use with care)").small().strong().color(tone::weak(ui.visuals())));
                                            if ui.checkbox(&mut self.prefs.expert_unlock_edits, "Unlock view-only, unverified, and protected settings for editing").changed() {
                                                self.sync_expert_state();
                                                changed = true;
                                            }
                                            if ui.checkbox(&mut self.prefs.allow_unobserved, "Offer values not checked on the camera yet (the camera may refuse a file holding one)").changed() {
                                                self.allow_unobserved = self.prefs.expert && self.prefs.allow_unobserved;
                                                changed = true;
                                            }
                                            if ui.checkbox(&mut self.prefs.allow_raw_edits, "Allow changing the stored number of the settings without a name yet").changed() {
                                                self.allow_raw_edits = self.prefs.expert && self.prefs.allow_raw_edits;
                                                changed = true;
                                            }
                                            if ui.checkbox(&mut self.prefs.expert_skip_pre_write_read, "Skip pre-write camera read and change check (opens instant confirmation; no automatic backup)")
                                                .on_hover_text("Opens the Write to camera confirmation immediately without downloading the camera's current settings first (~10 s faster). Local file checks and flagged-value warnings still run, but no pre-write backup is saved for Put the camera back and live firmware/NTSC-PAL differences are not checked before uploading.")
                                                .changed()
                                            {
                                                self.sync_expert_state();
                                                changed = true;
                                            }
                                            if ui.checkbox(&mut self.prefs.expert_skip_post_write_verify, "Skip post-write read-back verification after the camera restarts")
                                                .on_hover_text("Finishes as soon as the camera accepts the upload instead of waiting for the camera to restart and reading its settings back to verify every record.")
                                                .changed()
                                            {
                                                self.sync_expert_state();
                                                changed = true;
                                            }
                                        });
                                    });
                                });
                            }

                            SettingsTab::Files => {
                                Self::settings_card(ui, "Copies kept", |ui| {
                                    ui.add(egui::Label::new(RichText::new(format!("Kept copies: files as first opened in {}, the camera's settings in {}", shown_path(&Self::originals_dir()), shown_path(&Self::camera_dir()))).small().color(tone::weak(ui.visuals()))).wrap());
                                    if ui.checkbox(&mut self.prefs.backup_on_save, "Keep a copy of a file before Save As replaces it").changed() {
                                        changed = true;
                                    }
                                    ui.horizontal(|ui| {
                                        if ui.button("📂 View backups…").clicked() {
                                            self.show_backups = true;
                                            self.backups = Self::list_backups();
                                        }
                                        if ui.button("Open backups folder").clicked() {
                                            let dir = Self::originals_dir();
                                            let _ = std::fs::create_dir_all(&dir);
                                            open_in_file_manager(&dir);
                                        }
                                    });
                                });

                                Self::settings_card(ui, "Start-up and recent files", |ui| {
                                    if ui.checkbox(&mut self.prefs.reopen_last, "Reopen the last files, mode and page at start").changed() {
                                        changed = true;
                                    }
                                    ui.add_space(4.0);
                                    ui.label(RichText::new("Recent files:").strong());
                                    if self.prefs.recent.is_empty() {
                                        ui.label(RichText::new("none yet").color(tone::weak(ui.visuals())));
                                    } else {
                                        for r in self.prefs.recent.clone() {
                                            ui.horizontal(|ui| {
                                                if ui.small_button("Open").clicked() {
                                                    open_file = Some(PathBuf::from(&r));
                                                }
                                                ui.add(egui::Label::new(RichText::new(shown_path(Path::new(&r))).monospace().small()).wrap());
                                            });
                                        }
                                        if ui.small_button("Clear list").clicked() {
                                            self.prefs.recent.clear();
                                            changed = true;
                                        }
                                    }
                                });
                            }

                            SettingsTab::Definitions => {
                                Self::settings_card(ui, "Camera definitions", |ui| {
                                    ui.label(RichText::new("A camera definition tells the editor what every setting of one camera model and firmware means. The built-in ones come with the editor. Add your own, such as one verified on a camera body, and the editor uses it for that camera's files, in place of a built-in one of the same model and firmware.").small().color(tone::weak(ui.visuals())));
                                    ui.horizontal(|ui| {
                                        if ui.button("Add definition…").on_hover_text("Choose a definition file (.json): it is checked, then copied into your definitions folder").clicked() {
                                            self.ask(ui.ctx(), DialogKind::AddDefinition, None);
                                        }
                                        if ui.button("Open folder").on_hover_text("Your definitions folder, where Add definition… copies them: remove one there, then Reload").clicked() {
                                            let dir = self.defs.user_dir.clone();
                                            match std::fs::create_dir_all(&dir) {
                                                Ok(()) => open_in_file_manager(&dir),
                                                Err(e) => self.status = format!("Your definitions folder could not be made: {}", io_words(&e, true)),
                                            }
                                        }
                                        if ui.button("Reload").on_hover_text("Read every definition again").clicked() {
                                            reload = true;
                                        }
                                    });
                                    if self.defs.shipped_dir.is_none() {
                                        let looked: Vec<String> = self.defs.looked_in.iter().map(|d| shown_path(d)).collect();
                                        ui.label(RichText::new("The definitions that come with the editor were not found: the program may have been moved without its definitions folder. Reinstall the editor, or add a definition.").color(tone::bad(ui.visuals())))
                                            .on_hover_text(format!("Looked in:\n{}", looked.join("\n")));
                                    }
                                    ui.add_space(4.0);
                                    let filter_id = egui::Id::new("defs_status_filter");
                                    let mut status_filter: u8 = ui.ctx().data_mut(|d| d.get_temp(filter_id).unwrap_or(0));
                                    let total_n = self.defs.list.len();
                                    let verified_n = self.defs.list.iter().filter(|s| !s.has_unverified_draft()).count();
                                    let mixed_n = self.defs.list.iter().filter(|s| s.is_mixed_draft()).count();
                                    let draft_n = self.defs.list.iter().filter(|s| s.is_unverified_draft()).count();
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new("Show:").color(tone::weak(ui.visuals())));
                                        for (val, label) in [
                                            (0u8, format!("All ({total_n})")),
                                            (1u8, format!("Verified ({verified_n})")),
                                            (3u8, format!("Partly verified ({mixed_n})")),
                                            (2u8, format!("Draft ({draft_n})")),
                                        ] {
                                            if val == 3 && mixed_n == 0 {
                                                continue;
                                            }
                                            if ui.selectable_label(status_filter == val, label).clicked() {
                                                status_filter = val;
                                            }
                                        }
                                    });
                                    ui.ctx().data_mut(|d| d.insert_temp(filter_id, status_filter));
                                    ui.add_space(4.0);
                                    let in_use = self.schema.origin.clone();
                                    // the Proved column is mapping work: Expert tech details only
                                    let expert = self.expert_tech_details();
                                    // a table with drag-resizable columns: the widths are kept for the session
                                    // (egui_extras' own ui.data temp storage, as Expert's record map keeps its folds);
                                    // Expert mode's column comes and goes, and with the column count the widths start over
                                    let row_h = ui.spacing().interact_size.y;
                                    let (ok_ink, weak_ink, caution_ink) = (tone::ok(ui.visuals()), tone::weak(ui.visuals()), tone::caution(ui.visuals()));
                                    ui.scope(|ui| {
                                        ui.spacing_mut().item_spacing = egui::vec2(14.0, 4.0);
                                        let mut t = TableBuilder::new(ui)
                                            .id_salt("schema_list")
                                            .striped(true)
                                            .resizable(true)
                                            .vscroll(false)
                                            .column(Column::initial(100.0).clip(true).at_least(TEXT_MIN))   // Model
                                            .column(Column::initial(70.0).clip(true).at_least(TEXT_MIN))    // Firmware
                                            .column(Column::initial(72.0).clip(true).at_least(TEXT_MIN))    // Status
                                            .column(Column::initial(190.0).clip(true).at_least(TEXT_MIN))   // Source
                                            .column(Column::initial(60.0).clip(true).at_least(TEXT_MIN));   // Settings
                                        if expert {
                                            t = t.column(Column::initial(60.0).clip(true).at_least(TEXT_MIN));  // Proved
                                        }
                                        t.column(Column::initial(240.0).clip(true).at_least(TEXT_MIN))         // File
                                            .header(row_h, |mut h| {
                                                for name in ["Model", "Firmware", "Status", "Source", "Settings", "Proved", "File"] {
                                                    if expert || name != "Proved" { h.col(|ui| { ui.strong(name); }); }
                                                }
                                            })
                                            .body(|mut body| {
                                                for s in self.defs.list.iter().filter(|s| match status_filter {
                                                    1 => !s.has_unverified_draft(),
                                                    2 => s.is_unverified_draft(),
                                                    3 => s.is_mixed_draft(),
                                                    _ => true,
                                                }) {
                                                    body.row(row_h, |mut row| {
                                                        let active = s.origin == in_use;
                                                        let draft = s.is_unverified_draft();
                                                        let mixed = s.is_mixed_draft();
                                                        let mark = |t: String| if active { RichText::new(t).strong().color(ok_ink) } else if s.overridden { RichText::new(t).color(weak_ink) } else { RichText::new(t) };
                                                        let source = match (&s.origin, s.overrides, s.overridden) {
                                                            (_, true, _) => "yours, in place of the built-in one".to_string(),
                                                            (_, _, true) => "built-in, not used: yours is".to_string(),
                                                            (o, _, _) => o.word().to_string(),
                                                        };
                                                        let (status_label, status_color, status_tip) = if draft {
                                                            ("Draft", if s.overridden { weak_ink } else { caution_ink }, "Unverified draft definition: opens view-only by default until you unlock editing")
                                                        } else if mixed {
                                                            ("Partly verified", if s.overridden { weak_ink } else { caution_ink }, "Partly verified definition: camera-verified settings can be edited; unverified settings stay view-only until unlocked with \"Edit draft anyway…\"")
                                                        } else {
                                                            ("Verified", if s.overridden { weak_ink } else { ok_ink }, "Verified on a physical camera body")
                                                        };
                                                        row.col(|ui| { ui.label(mark(s.model.clone())); });
                                                        row.col(|ui| { ui.label(mark(s.firmware().to_string())); });
                                                        row.col(|ui| {
                                                            let mut rt = RichText::new(status_label).color(status_color);
                                                            if active { rt = rt.strong(); }
                                                            ui.label(rt).on_hover_text(status_tip);
                                                        });
                                                        row.col(|ui| { ui.add(egui::Label::new(mark(source)).truncate()); });
                                                        row.col(|ui| { ui.label(mark(s.settings.len().to_string())); });
                                                        if expert {
                                                            row.col(|ui| { ui.label(mark(s.proved().to_string())).on_hover_text("Settings proved on the camera: each option chosen in its menu and the file compared"); });
                                                        }
                                                        row.col(|ui| {
                                                            let file = s.origin.path().and_then(Path::file_name).unwrap_or_default().to_string_lossy().to_string();
                                                            let path = s.origin.path().map(shown_path).unwrap_or_default();
                                                            ui.label(mark(file)).on_hover_text(if active { format!("{path}\nIn use for the open file") } else { path });
                                                        });
                                                    });
                                                }
                                            });
                                    });
                                    for (p, why) in &self.defs.rejected {
                                        let name = p.file_name().unwrap_or_default().to_string_lossy();
                                        ui.label(RichText::new(format!("Not used: {name}: {why}.")).small().color(tone::caution(ui.visuals())))
                                            .on_hover_text(shown_path(p));
                                    }
                                    for (p, name) in &self.defs.misnamed {
                                        let file = p.file_name().unwrap_or_default().to_string_lossy();
                                        ui.label(RichText::new(format!("{file} is used, but its name should be {name}.")).small().color(tone::weak(ui.visuals()))).on_hover_text(shown_path(p));
                                    }
                                    ui.add(egui::Label::new(RichText::new(format!("Yours: {}", shown_path(&self.defs.user_dir))).monospace().small().color(tone::weak(ui.visuals()))).wrap());
                                    if let Some(d) = &self.defs.shipped_dir {
                                        ui.add(egui::Label::new(RichText::new(format!("Built in: {}", shown_path(d))).monospace().small().color(tone::weak(ui.visuals()))).wrap());
                                    }
                                    if !self.schema.help_src.is_empty() {
                                        // the file's name; its folder and who wrote it in Expert mode
                                        let src = if self.expert_tech_details() { self.schema.help_src.clone() } else { self.schema.help_file_name() };
                                        ui.add(egui::Label::new(RichText::new(format!("The camera's own help text: {src}")).small().color(tone::weak(ui.visuals()))).wrap());
                                    }
                                    // a help file of a definition's name that is another camera's (or not a help file): not used, and why
                                    for s in &self.defs.list {
                                        for ((p, _), line) in s.help_refused.iter().zip(s.help_refusals()) {
                                            let l = ui.add(egui::Label::new(RichText::new(line).small().color(tone::caution(ui.visuals()))).wrap());
                                            if self.expert_tech_details() {
                                                l.on_hover_text(shown_path(p));
                                            }
                                        }
                                    }
                                });

                                if self.prefs.expert {
                                    if let Some(pv) = self.proof_viewer() {
                                        Self::settings_card(ui, "Proof viewer", |ui| {
                                            match &pv {
                                                ProofViewer::Ready { camera, path } => {
                                                    ui.label(format!("Shows {camera}'s settings beside the camera screens recorded by the mapping kit."));
                                                    if ui.button("Open proof viewer").on_hover_text(format!("Open the proof viewer for {camera} in your browser ({})", shown_path(path))).clicked() {
                                                        open_in_file_manager(path);
                                                    }
                                                }
                                                ProofViewer::RunsOnly { camera } => {
                                                    ui.label(format!("Kit runs found for {camera}, but the proof viewer page has not been built yet."));
                                                    ui.label(RichText::new("Build it with: python3 kit/tools/proof_viewer.py --open").small().monospace().color(tone::weak(ui.visuals())));
                                                }
                                            }
                                        });
                                    }
                                }

                                Self::settings_card(ui, "Web page for a phone or tablet", |ui| {
                                    if self.web_settings(ui) {
                                        changed = true;
                                    }
                                });
                            }

                            SettingsTab::About => {
                                self.about_cards(ui);
                            }
                        }
                    });
            });
            });
        self.record_sub_window_rect("settings", resp.as_ref());
        self.show_settings = open;
        if !open || self.settings_tab != prev_tab {
            self.settings_reset_ask = None;
        }
        if let Some(ask) = pending_reset {
            match ask {
                ResetAsk::DisplayLayout => self.apply_reset_display_and_layout(ctx),
                ResetAsk::AllPrefs => self.apply_reset_all_prefs(ctx),
            }
            changed = false;
        }
        if reload {
            self.reload_definitions();
            *self.caches.proof_viewer_cache.borrow_mut() = None;
            self.status = self.definitions_loaded();
        }
        if changed {
            self.prefs.save();
        }
        self.camera_cards_done(cards);
        if let Some(p) = open_file {
            self.open(p);
            self.show_settings = false;
        }
    }

    /// Theme picker card contents: a single grouped dropdown (Follow the system, then themes by group).
    fn draw_theme_selector(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;
        let current = self.prefs.theme().to_string();
        let active_label = if current == "system" {
            "Follow the system"
        } else {
            tone::ThemeId::from_slug(&current).map_or("Dark", tone::ThemeId::label)
        };

        ui.horizontal_wrapped(|ui| {
            ui.label("Theme:");
            let combo_resp = egui::ComboBox::from_id_salt("settings_theme_combo")
                .selected_text(active_label)
                .width(220.0)
                .height(360.0)
                .show_ui(ui, |ui| {
                    full_width_combo_menu(ui, |ui| {
                        if ui
                            .selectable_label(current == "system", "Follow the system")
                            .on_hover_text("Dark or light as this computer is set, changing when it does")
                            .clicked()
                        {
                            self.prefs.set_theme("system");
                            changed = true;
                        }
                        for group in tone::ThemeGroup::ALL {
                            ui.separator();
                            ui.label(RichText::new(group.label()).small().strong().color(tone::weak(ui.visuals())));
                            for theme in tone::ThemeId::ALL.iter().copied().filter(|t| t.group() == *group) {
                                if ui.selectable_label(current == theme.slug(), theme.label()).clicked() {
                                    self.prefs.set_theme(theme.slug());
                                    changed = true;
                                }
                            }
                        }
                    });
                });
            named(combo_resp.response, "Theme selector");
        });
        changed
    }

    /// Settings > About > Changes: the changelog built into this editor, release by release.
    pub(crate) fn changes_window(&mut self, ctx: &egui::Context) {
        if !self.show_changes {
            clear_modal_open_marker(ctx, "changes");
            return;
        }
        let mut open = true;
        let resp = Self::prepare_window(
            &self.prefs,
            ctx,
            "changes",
            changes_window_id(),
            egui::Window::new("Changes").open(&mut open),
            [640.0, 520.0],
            [440.0, 280.0],
        )
        .show(ctx, |ui| {
            modal_window_scope(ui, "changes", None, |ui| {
                ui.label(RichText::new(format!("Camset Editor {}", version_words())).color(tone::weak(ui.visuals())));
                ui.add_space(4.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    if !self.any_popup_or_menu_open(ui.ctx()) && !typing(ui.ctx()) {
                        let (up, down, pgu, pgd) = ui.input(|i| (i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown), i.key_pressed(egui::Key::PageUp), i.key_pressed(egui::Key::PageDown)));
                        let dy = if down { -40.0 } else if up { 40.0 } else if pgd { -260.0 } else if pgu { 260.0 } else { 0.0 };
                        if dy != 0.0 {
                            ui.scroll_with_delta(egui::vec2(0.0, dy));
                        }
                    }
                    for (kind, text) in cached_changelog_blocks() {
                        match kind {
                            2 => { ui.add_space(6.0); ui.heading(text); }
                            3 => { ui.add_space(4.0); ui.label(RichText::new(text).strong()); }
                            1 => { ui.horizontal_top(|ui| { ui.label("•"); ui.add(egui::Label::new(text).wrap()); }); }
                            _ => { ui.add(egui::Label::new(text).wrap()); }
                        }
                    }
                });
            });
        });
        self.record_sub_window_rect("changes", resp.as_ref());
        self.show_changes = open;
    }

    /// Settings, open on its About tab: what the status bar's version opens, the one version that can be clicked. Open
    /// already, it comes over the other windows and unfolds (`raise_settings`).
    pub(crate) fn open_about(&mut self) {
        self.show_settings = true;
        self.settings_tab = SettingsTab::About;
        self.raise_settings = true;
    }

    /// The status bar's version, at its right end: the editor's name and short version, weak and small, the whole
    /// version on hover; a click opens Settings on its About tab (`open_about`).
    pub(crate) fn version_label(&mut self, ui: &mut egui::Ui) {
        let words = format!("Camset Editor {}", version_short());
        if ui.add(egui::Button::new(RichText::new(words).small().color(tone::weak(ui.visuals()))).frame(false))
            .on_hover_text(format!("Camset Editor {}\nClick for Settings > About", version_words())).clicked() {
            self.open_about();
        }
    }

    /// How wide the status bar's version is (`version_label`), so the status line leaves it room.
    pub(crate) fn version_label_width(ui: &egui::Ui) -> f32 {
        let words = format!("Camset Editor {}", version_short());
        let w = ui.fonts(|f| f.layout_no_wrap(words, egui::TextStyle::Small.resolve(ui.style()), Color32::PLACEHOLDER)).size().x;
        w + 2.0 * ui.spacing().button_padding.x + 2.0 * ui.spacing().item_spacing.x
    }

    /// Whether the camera link program is there, in About's words (`have_helper`, which looks again every few seconds).
    pub(crate) fn helper_words(&self) -> &'static str {
        if self.have_helper() { "Camera link program: found" } else { "Camera link program: not found (files only)" }
    }

    /// What About's Copy details copies, for a message about a problem: the editor's version and build, the system,
    /// the cameras it works with by model and firmware (with the names the definitions in use give them, which for a
    /// definition the person added are that file's words), and whether the camera link program is there. No file,
    /// folder, user name, network address or camera serial.
    pub(crate) fn about_details(&self) -> String {
        let models = self.defs.works_with();
        let cameras = if models.is_empty() { "no camera definition".to_string() } else { models.join(", ") };
        format!("Camset Editor {}\nSystem: {}\nWorks with: {cameras}\n{}", version_words(), system_words(), self.helper_words())
    }

    /// Settings > About, the last tab: which editor this is (its version, and the commit of a build made from the
    /// repository), the system it runs on, the cameras it works with, whether the camera link program is there, the
    /// licence, the project's pages, and the ways to what changed, to the licences and to a copy of these details for a
    /// message about a problem. The status bar's version opens Settings on it (`open_about`), on every system: Windows
    /// and Linux have no menu bar, and macOS's application menu opens the system's own About panel instead (the
    /// Info.plist's name, version and copyright line).
    pub(crate) fn about_cards(&mut self, ui: &mut egui::Ui) {
        let weak = tone::weak(ui.visuals());
        Self::settings_card(ui, "Camset Editor", |ui| {
            ui.label(format!("Version {}", version_short()));
            if let Some(hash) = build_hash() {
                ui.label(format!("Build {hash}")).on_hover_text("The commit it was built from, in the project's repository");
            }
            ui.label(format!("System: {}", system_words())).on_hover_text("The computer the editor runs on, and the processor the program was built for");
            let summary = self.defs.support_summary();
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("Supported cameras: {summary}")).color(weak))
                    .on_hover_text("The cameras and firmware the editor has a definition for: built in, or added in Settings > Camera support & web page");
                if ui.button("View supported cameras…")
                    .on_hover_text("Open Settings > Camera support & web page to see all supported cameras and their status")
                    .clicked()
                {
                    self.settings_tab = SettingsTab::Definitions;
                }
            });
            if self.defs.in_use().next().is_some() {
                let mut entries: Vec<(String, String, bool, bool, String)> = self.defs.in_use().map(|s| {
                    let note = match (&s.origin, s.overrides) {
                        (Origin::User(_), true) => "yours, in place of the built-in one".to_string(),
                        (Origin::User(_), false) => "added by you".to_string(),
                        _ => String::new(),
                    };
                    (s.model_words(), s.firmware().to_string(), s.is_unverified_draft(), s.is_mixed_draft(), note)
                }).collect();
                entries.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
                egui::CollapsingHeader::new("Supported camera list")
                    .default_open(false)
                    .show(ui, |ui| {
                        for (model, fw, draft, mixed, note) in &entries {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(format!("{model} (firmware {fw})"));
                                if *draft {
                                    ui.label(RichText::new("Draft").small().color(tone::caution(ui.visuals())))
                                        .on_hover_text("Unverified draft definition: opens view-only by default until you unlock editing");
                                } else if *mixed {
                                    ui.label(RichText::new("Partly verified").small().color(tone::caution(ui.visuals())))
                                        .on_hover_text("Partly verified definition: camera-verified settings can be edited; unverified settings stay view-only until unlocked with \"Edit draft anyway…\"");
                                } else {
                                    ui.label(RichText::new("Verified").small().color(tone::ok(ui.visuals())))
                                        .on_hover_text("Verified on a physical camera body");
                                }
                                if !note.is_empty() {
                                    ui.label(RichText::new(note).small().color(weak));
                                }
                            });
                        }
                    });
            }
            ui.label(RichText::new(self.helper_words()).color(weak))
                .on_hover_text("The program that reads and writes a camera over USB or the network; without it the editor opens files only");
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                let details = self.about_details();
                if ui.button("Copy details").on_hover_text(format!("Copies these lines, to paste into a message about a problem:\n{details}")).clicked() {
                    ui.ctx().copy_text(details);
                    self.status = "About's details copied, to paste into a message about a problem".into();
                }
                if ui.button("Changes").on_hover_text("What changed, release by release").clicked() {
                    self.show_changes = true;
                    // an open Changes that Settings covers comes back over it (a new one is on top anyway)
                    ui.ctx().move_to_top(egui::LayerId::new(egui::Order::Middle, changes_window_id()));
                }
            });
        });
        Self::settings_card(ui, "The project's pages", |ui| {
            // in the browser (egui opens a link with the system's own handler)
            ui.horizontal_wrapped(|ui| {
                // a link whose words can be selected is told to a screen reader as plain text (egui 0.31's text
                // selection sets its role to Label); not selectable, it is a link, reached with Tab
                ui.style_mut().interaction.selectable_labels = false;
                for (words, url, what) in ABOUT_LINKS {
                    ui.hyperlink_to(words, url).on_hover_text(format!("{what}\n{url}"));
                }
            });
        });
        Self::settings_card(ui, "Licence", |ui| {
            ui.label(RichText::new(licence_words()).color(weak));
            ui.label(RichText::new(NOT_SONY).color(weak));
            ui.add_space(4.0);
            licences_button(ui);
        });
    }
}

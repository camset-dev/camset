//! The preferences and the session the editor keeps between runs, in `prefs.json` in its own folder.

use crate::*;

/// Default main window size in points at 100% text scale.
pub(crate) const DEFAULT_WINDOW_SIZE: [f32; 2] = [1280.0, 860.0];

fn default_zoom() -> f32 {
    1.0
}

fn default_density() -> u8 {
    1
}

fn default_font() -> String {
    "inter".into()
}

fn default_true() -> bool {
    true
}

/// Expert setting: how a camera file's menus start when opened.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum MenuOpenMode {
    #[default]
    Remember,
    Expanded,
    Collapsed,
}

impl MenuOpenMode {
    pub(crate) fn from_slug(s: &str) -> Self {
        match s.trim() {
            "expanded" => Self::Expanded,
            "collapsed" => Self::Collapsed,
            _ => Self::Remember,
        }
    }

    pub(crate) fn slug(self) -> &'static str {
        match self {
            Self::Remember => "remember",
            Self::Expanded => "expanded",
            Self::Collapsed => "collapsed",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Remember => "Remember last state",
            Self::Expanded => "Always expanded",
            Self::Collapsed => "Always collapsed",
        }
    }
}

/// Sticky Photographer guide (AI) display mode across Desktop, Web, and Compare.
/// Camera In-Camera Guide text from local `private/help/` always stays visible above it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum AiHelpMode {
    #[default]
    Brief,
    Detailed,
    Off,
}

impl AiHelpMode {
    pub(crate) fn from_slug(s: &str) -> Self {
        match s.trim() {
            "detailed" => Self::Detailed,
            "off" => Self::Off,
            _ => Self::Brief,
        }
    }

    pub(crate) fn slug(self) -> &'static str {
        match self {
            Self::Brief => "brief",
            Self::Detailed => "detailed",
            Self::Off => "off",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Brief => "Brief",
            Self::Detailed => "Detailed",
            Self::Off => "Off",
        }
    }
}

/// One saved column inside a custom Compare preset (`src`: `"a"`, `"b"`, or `"base"`, optional shooting `mode`).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(crate) struct SavedCompareCol {
    pub(crate) src: String,
    pub(crate) section: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) mode: Option<String>,
}

/// A named custom Compare column preset stored in `prefs.json`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(crate) struct SavedComparePreset {
    pub(crate) name: String,
    pub(crate) cols: Vec<SavedCompareCol>,
}

pub(crate) const MAX_COMPARE_PRESETS: usize = 24;
pub(crate) const MAX_COMPARE_PRESET_NAME_CHARS: usize = 48;

/// Display/behavior mode for each collapsible left navigation rail (`Tabs` and `Groups`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum RailMode {
    /// Permanently docked open at full width beside the settings list.
    PinnedOpen,
    /// Stays as a compact icon/number rail until hovered or keyboard-focused, opening as a zero-shift flyout overlay.
    AutoExpand,
    /// Locked as a compact Sony-style icon/number rail; never widens on hover or keyboard arrows.
    PinnedCollapsed,
}

/// Active highlight / selection accent mode across Desktop, Web, and Proof Viewer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum HighlightMode {
    #[default]
    SonyOrange,
    FollowTheme,
    Custom,
}

impl HighlightMode {
    pub(crate) fn from_slug(s: &str) -> Self {
        match s.trim() {
            "theme" => Self::FollowTheme,
            "custom" => Self::Custom,
            _ => Self::SonyOrange,
        }
    }

    pub(crate) fn slug(self) -> &'static str {
        match self {
            Self::SonyOrange => "orange",
            Self::FollowTheme => "theme",
            Self::Custom => "custom",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::SonyOrange => "Sony Orange",
            Self::FollowTheme => "Follow theme",
            Self::Custom => "Custom",
        }
    }
}

pub(crate) const DEFAULT_HIGHLIGHT_RGB: [u8; 3] = [242, 118, 46];

pub(crate) fn parse_hex_rgb(raw: &str) -> Option<[u8; 3]> {
    let s = raw.trim().trim_start_matches('#');
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some([r, g, b])
}

/// User preferences and session state, kept in the user's config folder.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Prefs {
    // (a "schema_dir" an older version wrote is ignored: the definitions are the shipped ones and the user's folder)
    #[serde(default)]
    pub(crate) reopen_last: bool,
    /// The window's theme: "system" (as the computer is set), "dark" or "light". Empty in a preferences file from
    /// before the choice existed: then `light` says which (`theme`).
    #[serde(default)]
    pub(crate) theme: String,
    /// Light or dark as last chosen, kept beside `theme` for an older editor reading the same file.
    #[serde(default)]
    pub(crate) light: bool,
    #[serde(default = "default_zoom")]
    pub(crate) zoom: f32,
    #[serde(default = "default_density")]
    pub(crate) density: u8,
    /// The window's UI font: `"inter"` (default), `"system"`, `"ubuntu"`, or `"hack"`.
    #[serde(default = "default_font")]
    pub(crate) font: String,
    /// Selection/focus highlight mode: `""`/`"orange"` (Sony Orange default), `"theme"` (follow theme accent), or `"custom"`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) highlight_mode: String,
    /// Custom highlight hex color (`#RRGGBB`) used when `highlight_mode == "custom"`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) highlight_color: String,
    #[serde(default)]
    pub(crate) show_record_ids: bool,
    /// The line under a setting's name saying whether it was proved on the camera ("Proved on the camera (3/3)"):
    /// off unless turned on, and off from a prefs file that lacks it.
    #[serde(default)]
    pub(crate) show_proof: bool,
    #[serde(default)]
    pub(crate) show_raw: bool,
    #[serde(default)]
    pub(crate) allow_unobserved: bool,
    #[serde(default)]
    pub(crate) allow_raw_edits: bool,
    #[serde(default = "default_true")]
    pub(crate) backup_on_save: bool,
    #[serde(default = "default_true")]
    pub(crate) matrix_only_diff: bool,
    /// The Memories page shows only the rows where a memory differs from the live settings (on unless turned off).
    #[serde(default = "default_true")]
    pub(crate) memories_only_diff: bool,
    /// A group's rows as one flat list in the definition's order, instead of as on the camera (its rows in the
    /// camera's order, a submenu's rows under it), which is the default when the definition places its settings.
    #[serde(default)]
    pub(crate) flat_list: bool,
    /// The camera's layout also draws the camera menu rows a settings file does not hold ("Camera only", dimmed,
    /// static): on unless turned off, and on from a prefs file that lacks the switch. Settings' "Show rows the file
    /// does not hold".
    #[serde(default = "default_true")]
    pub(crate) show_no_record: bool,
    /// The search's scope ("All tabs" / "This tab"): every tab (true, the default, also from a prefs file that
    /// lacks the switch), or only the Menu entry the window or page shows (`search_tab`; without one, the search
    /// falls back to every tab). Kept for the window and the web page alike.
    #[serde(default = "default_true")]
    pub(crate) search_all_tabs: bool,
    /// The Menu entry the window showed before its search page (the entry "This tab" scopes to): session state as
    /// `view`, kept while the search page is shown, cleared by any other page but a tab's. Not kept in the file: a
    /// restart starts with no tab context, so "This tab" falls back to every tab until a tab is shown again.
    #[serde(skip)]
    pub(crate) search_tab: Option<String>,
    /// The Menu's folded rows of the camera, kept between runs (`menu_rows::Folds`), each definition's apart by its
    /// own id: a restart brings the groups back as the person left them. Empty from a preferences file that lacks it,
    /// and it must always read back: a field that fails to parse costs the whole file (`read_from` keeps it aside as
    /// `prefs.json.bad`), the known cameras and the recent files with it.
    #[serde(default)]
    pub(crate) folded: menu_rows::Folds,
    /// Fold scopes whose state has been explicitly saved at least once, so an empty `folded` entry means
    /// "all expanded" rather than "never opened".
    #[serde(default)]
    pub(crate) folded_known: std::collections::BTreeSet<String>,
    #[serde(default)]
    pub(crate) all_memory_cols: bool,
    #[serde(default)]
    pub(crate) last_a: Option<String>,
    #[serde(default)]
    pub(crate) last_b: Option<String>,
    #[serde(default)]
    pub(crate) last_base: Option<String>,
    #[serde(default)]
    pub(crate) recent: Vec<String>,
    /// The window's size and the place of its top left corner, in the computer's own points (at 100% text).
    #[serde(default)]
    pub(crate) window: Option<[f32; 2]>,
    #[serde(default)]
    pub(crate) window_pos: Option<[f32; 2]>,
    /// User-dragged right Detail inspector width in points (`None` = responsive default).
    #[serde(default)]
    pub(crate) detail_width: Option<f32>,
    #[serde(default)]
    pub(crate) compare_mode: bool,
    #[serde(default)]
    pub(crate) target: usize,
    #[serde(default)]
    pub(crate) view: Option<String>,
    /// Show unmapped records, derived copies, the other memory sets and raw values.
    #[serde(default)]
    pub(crate) expert: bool,
    /// Expert feature: show each shooting-mode copy as its own row and edit copies independently.
    #[serde(default = "default_true")]
    pub(crate) expert_mode_copies: bool,
    /// Legacy Expert flag kept for config backwards-compatibility (Compare now shows all banks outside Expert).
    #[serde(default = "default_true")]
    pub(crate) expert_all_memories: bool,
    /// Expert feature: show internal, derived, and split settings.
    #[serde(default = "default_true")]
    pub(crate) expert_hidden_settings: bool,
    /// Expert feature: show Unmapped records and Record map pages.
    #[serde(default = "default_true")]
    pub(crate) expert_record_pages: bool,
    /// Expert feature: show mapping notes, record addresses, Open with…, and diagnostic logs.
    #[serde(default = "default_true")]
    pub(crate) expert_tech_details: bool,
    /// Expert feature: unlock view-only, unproved, disputed, and protected settings for editing.
    #[serde(default = "default_true")]
    pub(crate) expert_unlock_edits: bool,
    /// Expert feature: skip the Camera link popup after reads/writes/failures and surface status in the bottom bar instead.
    #[serde(default)]
    pub(crate) expert_quiet_link: bool,
    /// Expert feature: skip downloading the camera's current settings before opening/confirming Write to camera.
    #[serde(default)]
    pub(crate) expert_skip_pre_write_read: bool,
    /// Expert feature: skip waiting for restart and reading the camera back after an upload completes.
    #[serde(default)]
    pub(crate) expert_skip_post_write_verify: bool,
    /// Whether the first-time full Write to camera safety & SD-card backup tip has been acknowledged or completed.
    #[serde(default)]
    pub(crate) write_safety_seen: bool,
    /// Expert feature: how a camera file's menus start when opened (`""`/`"remember"`, `"expanded"`, or `"collapsed"`).
    #[serde(default)]
    pub(crate) expert_menu_open: String,
    /// Expert feature: per-camera or per-definition overrides for `expert_menu_open`, keyed by `KnownCamera::scope_key()`
    /// or `<model>_fw<fw>`.
    #[serde(default)]
    pub(crate) expert_camera_menu_open: BTreeMap<String, String>,
    /// Camera link: "usb" or "network".
    #[serde(default)]
    pub(crate) link: String,
    /// Camera link: the camset_probe executable and the camera's LAN address (empty = USB).
    #[serde(default)]
    pub(crate) probe_path: Option<String>,
    #[serde(default)]
    pub(crate) camera_ip: String,
    /// The chosen camera's MAC address: passed to the helper as CAMSET_MAC on every network job, so it uses that
    /// camera's own login even when its search misses the camera.
    #[serde(default)]
    pub(crate) camera_mac: String,
    /// Every camera this editor has met, with the person's own name for each.
    #[serde(default)]
    pub(crate) cameras: Vec<KnownCamera>,
    /// How long the last reads of the camera took on this computer, in seconds, per link ("usb", "network"): the
    /// helper's run of each download that brought its file back, oldest first, at most `READ_TIMES_KEPT`. Their
    /// median is what the editor names as a read's usual time (`App::usual_read_s`).
    #[serde(default)]
    pub(crate) read_times: std::collections::BTreeMap<String, Vec<f32>>,
    /// Web page: its port (None = the default), whether only this computer may open it, and whether it turns on when
    /// the editor starts (then for this computer only). It is always off until turned on. Its access code is made
    /// each time it is turned on and kept in memory only (a "web_code" an older version wrote is ignored).
    #[serde(default)]
    pub(crate) web_port: Option<u16>,
    #[serde(default = "default_true")]
    pub(crate) web_local_only: bool,
    #[serde(default)]
    pub(crate) web_at_start: bool,
    #[serde(default)]
    pub(crate) web_allow_ftp: bool,
    #[serde(default)]
    pub(crate) web_tls: bool,
    #[serde(default)]
    pub(crate) web_tls_custom: bool,
    #[serde(default)]
    pub(crate) web_tls_cert: Option<String>,
    #[serde(default)]
    pub(crate) web_tls_key: Option<String>,
    /// Saved `[x, y, width, height]` of resizable floating sub-windows (`"settings"`, `"connect"`, `"backups"`, `"history"`, `"messages"`, `"changes"`, `"sdk_setup"`, `"samples"`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) sub_windows: BTreeMap<String, [f32; 4]>,
    /// Saved custom Compare column presets (preserved across Reset display & layout defaults).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) compare_presets: Vec<SavedComparePreset>,
    /// Sticky AI Photographer guide mode (`""`/`"detailed"`, `"brief"`, or `"off"`).
    /// Local camera help from `private/help/` always renders first regardless of this setting.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) ai_help_mode: String,
    /// Left Tabs rail mode: `None` = `AutoExpand` at all window widths until explicitly pinned or collapsed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) tabs_rail_mode: Option<RailMode>,
    /// Left Groups rail mode: `None` = `AutoExpand` at all window widths until explicitly pinned or collapsed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) groups_rail_mode: Option<RailMode>,
    /// Arrow-key behavior on collapsible rows/headings: `""` / `"camera"` (Sony camera: Left moves panes immediately)
    /// or `"tree"` (first Left collapses open heading, second Left moves panes).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) fold_arrow_mode: String,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            reopen_last: false,
            // a new user's window follows the computer's dark or light setting
            theme: "system".into(),
            highlight_mode: "orange".into(),
            highlight_color: format!("#{:02X}{:02X}{:02X}", DEFAULT_HIGHLIGHT_RGB[0], DEFAULT_HIGHLIGHT_RGB[1], DEFAULT_HIGHLIGHT_RGB[2]),
            light: false,
            zoom: 1.0,
            density: 1,
            font: "inter".into(),
            show_record_ids: false,
            show_proof: false,
            show_raw: false,
            allow_unobserved: false,
            allow_raw_edits: false,
            backup_on_save: true,
            matrix_only_diff: true,
            memories_only_diff: true,
            flat_list: false,
            show_no_record: true,
            search_all_tabs: true,
            search_tab: None,
            folded: Default::default(),
            folded_known: Default::default(),
            all_memory_cols: false,
            last_a: None,
            last_b: None,
            last_base: None,
            recent: Vec::new(),
            window: None,
            window_pos: None,
            detail_width: None,
            sub_windows: BTreeMap::new(),
            compare_mode: false,
            target: 0,
            view: None,
            expert: false,
            expert_mode_copies: true,
            expert_all_memories: true,
            expert_hidden_settings: true,
            expert_record_pages: true,
            expert_tech_details: true,
            expert_unlock_edits: true,
            expert_quiet_link: false,
            expert_skip_pre_write_read: false,
            expert_skip_post_write_verify: false,
            write_safety_seen: false,
            expert_menu_open: String::new(),
            expert_camera_menu_open: Default::default(),
            link: String::new(),
            probe_path: None,
            camera_ip: String::new(),
            camera_mac: String::new(),
            cameras: Vec::new(),
            read_times: Default::default(),
            web_port: None,
            web_local_only: true,
            web_at_start: false,
            web_allow_ftp: false,
            web_tls: false,
            web_tls_custom: false,
            web_tls_cert: None,
            web_tls_key: None,
            compare_presets: Vec::new(),
            ai_help_mode: String::new(),
            tabs_rail_mode: None,
            groups_rail_mode: None,
            fold_arrow_mode: String::new(),
        }
    }
}

impl Prefs {
    pub(crate) fn path() -> PathBuf {
        // tests keep their preferences, kept originals and camera files out of the user's folder
        if cfg!(test) {
            return std::env::temp_dir().join(format!("camset_editor_test_{}", std::process::id())).join("prefs.json");
        }
        camset_editor::schema::config_dir().join("prefs.json")
    }

    /// The preferences in `path`; the defaults when there are none. A damaged file is kept aside as
    /// `prefs.json.bad`, not written over by the next save: the known cameras and recent files are in it.
    pub(crate) fn read_from(path: &Path) -> Prefs {
        let text = std::fs::read_to_string(path).ok();
        let parsed = text.as_deref().map(serde_json::from_str::<Prefs>);
        if let Some(Err(_)) = &parsed {
            let _ = std::fs::rename(path, path.with_extension("json.bad"));
        }
        let mut prefs = parsed.and_then(Result::ok).unwrap_or_default();
        coalesce_known_cameras(&mut prefs.cameras);
        prefs
    }

    pub(crate) fn load() -> Prefs {
        let mut p = Self::read_from(&Self::path());
        // the editor's folder (preferences, kept copies, the camera's files) is this user's only, as write_private keeps it
        if let Some(dir) = Self::path().parent().filter(|d| d.is_dir()) {
            let _ = private_dir(dir);
        }
        p.normalize_zoom();
        if !cfg!(test) && p.camera_ip.trim().is_empty() {
            let mut roots = vec![PathBuf::from("."), PathBuf::from("..")];
            if let Ok(exe) = std::env::current_exe() {
                for a in exe.ancestors().take(6) {
                    roots.push(a.to_path_buf());
                }
            }
            for r in roots {
                let cfg = r.join("private").join("config.json");
                if let Ok(t) = std::fs::read_to_string(&cfg) {
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) {
                        if let Some(ip) = v.get("camera_ip").and_then(|s| s.as_str()).filter(|s| !s.trim().is_empty()) {
                            p.camera_ip = ip.trim().to_string();
                            if p.link.is_empty() {
                                p.link = "network".into();
                            }
                            break;
                        }
                    }
                }
            }
        }
        p
    }

    /// The window's theme: `"system"`, a built-in theme slug, or an older preferences file's `light` when omitted.
    pub(crate) fn theme(&self) -> &str {
        if self.theme == "system" {
            "system"
        } else if crate::tone::ThemeId::from_slug(self.theme.as_str()).is_some() {
            self.theme.as_str()
        } else if self.light {
            "light"
        } else {
            "dark"
        }
    }

    /// Resolve the active [`crate::tone::ThemeId`] given whether the host OS is in light mode.
    pub(crate) fn resolved_theme(&self, system_light: bool) -> crate::tone::ThemeId {
        match self.theme() {
            "system" => if system_light { crate::tone::ThemeId::Light } else { crate::tone::ThemeId::Dark },
            slug => crate::tone::ThemeId::from_slug(slug).unwrap_or(crate::tone::ThemeId::Dark),
        }
    }

    /// Choose the window's theme (`"system"` or any [`crate::tone::ThemeId`] slug), keeping `light` in sync.
    pub(crate) fn set_theme(&mut self, theme: &str) {
        self.theme = theme.into();
        if let Some(id) = crate::tone::ThemeId::from_slug(theme) {
            self.light = id.is_light();
        }
    }

    pub(crate) fn clean_highlight_mode(&self) -> HighlightMode {
        HighlightMode::from_slug(&self.highlight_mode)
    }

    pub(crate) fn clean_highlight_rgb(&self) -> [u8; 3] {
        parse_hex_rgb(&self.highlight_color).unwrap_or(DEFAULT_HIGHLIGHT_RGB)
    }

    pub(crate) fn highlight_hex(&self) -> String {
        let [r, g, b] = self.clean_highlight_rgb();
        format!("#{r:02x}{g:02x}{b:02x}")
    }

    pub(crate) fn highlight_spec(&self) -> crate::tone::HighlightSpec {
        match self.clean_highlight_mode() {
            HighlightMode::SonyOrange => crate::tone::HighlightSpec::SonyOrange,
            HighlightMode::FollowTheme => crate::tone::HighlightSpec::FollowTheme,
            HighlightMode::Custom => crate::tone::HighlightSpec::Custom(self.clean_highlight_rgb()),
        }
    }

    pub(crate) fn clean_zoom(&self) -> f32 {
        if (0.75..=1.75).contains(&self.zoom) {
            self.zoom
        } else {
            1.0
        }
    }

    fn normalize_zoom(&mut self) {
        self.zoom = self.clean_zoom();
    }

    pub(crate) const FONT_CHOICES: [(&'static str, &'static str, &'static str); 4] = [
        ("inter", "Inter", "Crisp cross-platform UI sans-serif (default)"),
        ("system", "System UI", "This computer's native UI font (falls back to Inter if unavailable)"),
        ("ubuntu", "Ubuntu", "Classic egui humanist sans-serif"),
        ("hack", "Hack", "Fixed-width monospace typeface"),
    ];

    /// The window's UI font slug: `"inter"` (default), `"system"`, `"ubuntu"`, or `"hack"`.
    pub(crate) fn font(&self) -> &'static str {
        match self.font.as_str() {
            "system" => "system",
            "ubuntu" => "ubuntu",
            "hack" => "hack",
            _ => "inter",
        }
    }

    /// Global Expert menu-opening policy, falling back to `MenuOpenMode::Remember` for unknown or empty values.
    pub(crate) fn clean_menu_open(&self) -> MenuOpenMode {
        MenuOpenMode::from_slug(&self.expert_menu_open)
    }

    /// Sticky AI Photographer guide mode (`""`/`"brief"`, `"detailed"`, or `"off"`).
    pub(crate) fn clean_ai_help_mode(&self) -> AiHelpMode {
        AiHelpMode::from_slug(&self.ai_help_mode)
    }

    /// True when `ArrowLeft` collapses an open collapsible heading/row before moving left to the prior pane.
    pub(crate) fn tree_fold_arrows(&self) -> bool {
        self.fold_arrow_mode.trim() == "tree"
    }

    /// Canonical slug for `fold_arrow_mode` (`"camera"` default or `"tree"`).
    pub(crate) fn fold_arrow_slug(&self) -> &'static str {
        if self.tree_fold_arrows() { "tree" } else { "camera" }
    }

    /// Per-camera or per-definition override for `expert_menu_open`, if explicitly configured.
    pub(crate) fn camera_menu_open_override(&self, key: &str) -> Option<MenuOpenMode> {
        let slug = self.expert_camera_menu_open.get(key)?.trim();
        match slug {
            "remember" | "expanded" | "collapsed" => Some(MenuOpenMode::from_slug(slug)),
            _ => None,
        }
    }

    /// Set or clear a per-camera/per-definition override (`""` or `"default"` clears it).
    pub(crate) fn set_camera_menu_open_override(&mut self, key: &str, slug: &str) {
        let k = key.trim();
        if k.is_empty() {
            return;
        }
        match slug.trim() {
            "remember" | "expanded" | "collapsed" => {
                self.expert_camera_menu_open.insert(k.to_string(), slug.trim().to_string());
            }
            _ => {
                self.expert_camera_menu_open.remove(k);
            }
        }
    }

    /// The known camera the next camera action goes to, when the editor knows it: over the network the chosen one
    /// (by its MAC address, else the one last met at the address), over USB the one last met over USB.
    pub(crate) fn current_camera(&self) -> Option<usize> {
        let latest = |pick: &dyn Fn(&KnownCamera) -> bool| self.cameras.iter().enumerate().filter(|(_, k)| pick(k))
            .max_by(|a, b| a.1.last_seen.cmp(&b.1.last_seen)).map(|(i, _)| i);
        match self.link.as_str() {
            "network" => {
                let (mac, ip) = (norm_mac(&self.camera_mac), self.camera_ip.trim());
                latest(&|k| !mac.is_empty() && k.has_mac(&mac)).or_else(|| latest(&|k| !ip.is_empty() && k.ip.trim() == ip))
            }
            "usb" => latest(&|k| k.link == "usb"),
            _ => None,
        }
    }

    /// All normalized MAC addresses belonging to the currently selected network camera, starting with `camera_mac`.
    pub(crate) fn active_macs(&self) -> Vec<String> {
        let mut out = Vec::new();
        let active = norm_mac(&self.camera_mac);
        if !active.is_empty() { out.push(active); }
        if self.link == "network" {
            if let Some(i) = self.current_camera() {
                for m in self.cameras[i].all_macs() {
                    if !out.contains(&m) { out.push(m); }
                }
            }
        }
        out
    }

    /// The model of the camera at the chosen address, when the editor has met it (the chosen camera over the network,
    /// else the one last met at the address); empty otherwise. The helper takes it as CAMSET_MODEL, for a camera its
    /// search misses and it reaches by the address.
    pub(crate) fn camera_model(&self) -> String {
        let ip = self.camera_ip.trim();
        let at = || self.cameras.iter().enumerate().filter(|(_, k)| !ip.is_empty() && k.ip.trim() == ip)
            .max_by(|a, b| a.1.last_seen.cmp(&b.1.last_seen)).map(|(i, _)| i);
        let chosen = if self.link == "network" { self.current_camera() } else { None };
        chosen.or_else(at).map(|i| self.cameras[i].model.trim().to_string()).unwrap_or_default()
    }

    /// After an address was typed: the chosen camera is the one last met at it, when the editor knows its MAC.
    pub(crate) fn address_typed(&mut self) {
        let ip = self.camera_ip.trim();
        self.camera_mac = self.cameras.iter().filter(|k| !ip.is_empty() && k.ip.trim() == ip && !k.all_macs().is_empty())
            .max_by(|a, b| a.last_seen.cmp(&b.last_seen)).and_then(|k| k.all_macs().into_iter().next()).unwrap_or_default();
    }

    /// A read over `link` ("usb", "network") brought its file back in `secs`: kept with the last `READ_TIMES_KEPT`.
    pub(crate) fn note_read(&mut self, link: &str, secs: f32) {
        if !secs.is_finite() || secs <= 0.0 { return; }
        let v = self.read_times.entry(link.to_string()).or_default();
        v.push(secs);
        let over = v.len().saturating_sub(READ_TIMES_KEPT);
        v.drain(..over);
    }

    pub(crate) fn step_zoom(&mut self, delta: f32) {
        let cur = self.clean_zoom();
        self.zoom = (((cur + delta) * 20.0).round() / 20.0).clamp(0.8, 1.6);
    }

    pub(crate) fn reset_zoom(&mut self) {
        self.zoom = 1.0;
    }

    /// Reset display, appearance, menu layout, Expert switches, folded headings, window size/place,
    /// and inspector width to defaults while keeping saved cameras, recent files, session restore,
    /// backups, and web server settings intact.
    pub(crate) fn reset_display_and_layout(&mut self) {
        *self = Prefs {
            reopen_last: self.reopen_last,
            backup_on_save: self.backup_on_save,
            last_a: self.last_a.clone(),
            last_b: self.last_b.clone(),
            last_base: self.last_base.clone(),
            recent: self.recent.clone(),
            compare_mode: self.compare_mode,
            target: self.target,
            view: self.view.clone(),
            link: self.link.clone(),
            probe_path: self.probe_path.clone(),
            camera_ip: self.camera_ip.clone(),
            camera_mac: self.camera_mac.clone(),
            cameras: self.cameras.clone(),
            read_times: self.read_times.clone(),
            web_port: self.web_port,
            web_local_only: self.web_local_only,
            web_at_start: self.web_at_start,
            web_allow_ftp: self.web_allow_ftp,
            web_tls: self.web_tls,
            web_tls_custom: self.web_tls_custom,
            web_tls_cert: self.web_tls_cert.clone(),
            web_tls_key: self.web_tls_key.clone(),
            compare_presets: self.compare_presets.clone(),
            write_safety_seen: self.write_safety_seen,
            ..Prefs::default()
        };
    }

    /// Reset all stored preferences (display, layout, recent files, session restore, saved cameras,
    /// and web server settings) back to `Prefs::default()`.
    pub(crate) fn reset_all(&mut self) {
        *self = Prefs::default();
    }

    /// Write the preferences whole and private (`write_private`: a temporary file renamed into place, readable by this
    /// user only): they hold the known cameras' serial numbers, MAC addresses and addresses, and the recent files' paths.
    /// Only when they changed since the last save.
    pub(crate) fn save(&self) {
        static LAST: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
        let Ok(t) = serde_json::to_string_pretty(self) else { return };
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if last.as_deref() == Some(t.as_str()) && Self::path().is_file() {
            return;
        }
        if write_private(&Self::path(), &t).is_ok() {
            *last = Some(t);
        }
    }

    pub(crate) fn remember(&mut self, path: &Path) {
        let s = path.display().to_string();
        self.recent.retain(|r| r != &s);
        self.recent.insert(0, s);
        self.recent.truncate(12);
    }

    /// Save or overwrite (case-insensitively by name) a custom Compare column preset.
    pub(crate) fn save_compare_preset(
        &mut self,
        name: &str,
        cols: Vec<SavedCompareCol>,
    ) -> Result<String, String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("Enter a name for the preset.".into());
        }
        if trimmed.chars().count() > MAX_COMPARE_PRESET_NAME_CHARS {
            return Err(format!("Preset name must be {MAX_COMPARE_PRESET_NAME_CHARS} characters or fewer."));
        }
        if cols.len() < 2 {
            return Err("Pick at least two columns before saving a preset.".into());
        }
        if cols.len() > 64 {
            return Err("A preset can keep at most 64 columns.".into());
        }
        if let Some(existing) = self
            .compare_presets
            .iter_mut()
            .find(|p| p.name.eq_ignore_ascii_case(trimmed))
        {
            existing.name = trimmed.to_string();
            existing.cols = cols;
        } else {
            if self.compare_presets.len() >= MAX_COMPARE_PRESETS {
                return Err(format!("At most {MAX_COMPARE_PRESETS} saved presets are kept; delete one first."));
            }
            self.compare_presets.push(SavedComparePreset {
                name: trimmed.to_string(),
                cols,
            });
        }
        Ok(trimmed.to_string())
    }

    /// Delete a saved custom Compare column preset by name (case-insensitive). Returns whether one was removed.
    pub(crate) fn delete_compare_preset(&mut self, name: &str) -> bool {
        let target = name.trim();
        let before = self.compare_presets.len();
        self.compare_presets.retain(|p| !p.name.eq_ignore_ascii_case(target));
        self.compare_presets.len() < before
    }
}

#[cfg(test)]
pub(crate) mod prefs_tests {
    use super::*;

    /// E-22, E-24: the Expert pages' rows and the page's revision are worked out once per state of the file, and
    /// change with it: an edit, Undo and a save each give a new state; the rows name what `Schema::find` names.
    #[test]
    fn rows_and_revision_follow_the_file() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample();
        let rows = app.record_rows();
        assert!(std::rc::Rc::ptr_eq(&rows, &app.record_rows()), "worked out once, not on every frame");
        let in_set = app.target != 0;
        for r in rows.iter() {
            assert_eq!(r.setting.map(|i| app.schema.settings[i].key.clone()), app.schema.find(in_set, r.id).map(|s| s.key.clone()), "0x{:04x}", r.id);
        }
        app.target = 1;
        let set_rows = app.record_rows();
        assert!(!std::rc::Rc::ptr_eq(&rows, &set_rows), "another set, other rows");
        for r in set_rows.iter() {
            assert_eq!(r.setting.map(|i| app.schema.settings[i].key.clone()), app.schema.find(true, r.id).map(|s| s.key.clone()), "0x{:04x}", r.id);
        }
        app.target = 0;
        let (rev, issues) = (app.web_rev(), app.issue_count());
        assert_eq!(issues, app.acceptance_issues().len());
        let s = app.schema.settings.iter().find(|s| s.area == "global" && s.scalar && s.text.is_none() && s.values.len() >= 2 && app.shape_ok_in(s, 0) && app.locked_why(s, 0).is_none()).unwrap().clone();
        let cur = app.col_value(Col::a(0), &s).unwrap();
        let other = s.values.iter().map(|(v, _)| *v).find(|v| *v != cur).unwrap();
        app.apply(vec![Action::Set(0, s.slot(), other)]);
        let after = app.record_rows();
        assert!(!std::rc::Rc::ptr_eq(&rows, &after) && after.iter().any(|r| r.id == s.id && r.edited), "an edit is seen");
        assert_ne!(app.web_rev(), rev);
        assert_eq!(app.issue_count(), app.acceptance_issues().len());
        app.undo();
        assert!(app.record_rows().iter().all(|r| !r.edited), "Undo is seen");
        assert_ne!(app.web_rev(), rev, "a new state, though the bytes are the same again");
    }

    /// E-31: a value put on its steps never goes past the range's top, even when the range is not a whole number of
    /// steps, nor below its bottom.
    #[test]
    fn steps_capped_at_the_range() {
        assert_eq!(snap_to_step(11, 0, 11, 4), 8, "the nearest step, 12, is past the top: the last step below it");
        assert_eq!(snap_to_step(10, 0, 10, 3), 9);
        assert_eq!(snap_to_step(5, 0, 10, 2), 6, "half way rounds up");
        assert_eq!(snap_to_step(-5, 0, 10, 2), 0);
        assert_eq!(snap_to_step(7, -6, 6, 4), 6);
        assert_eq!(snap_to_step(3, 1, 3, 5), 1, "a range shorter than a step holds its bottom only");
        assert_eq!(snap_to_step(3, 0, 10, 0), 3, "a step of 0 counts as 1");
        assert_eq!(snap_to_step(0, i64::MIN, i64::MAX, 2), 0);
        assert_eq!(snap_to_step(1, i64::MIN, i64::MAX, 2), 2);
        assert_eq!(snap_to_step(-1, i64::MIN, i64::MAX, i64::MAX), -1);
        assert_eq!(snap_to_step(i64::MAX, i64::MIN, i64::MAX, i64::MAX), i64::MAX - 1);
        assert_eq!(snap_to_step(i64::MIN, i64::MIN, i64::MAX, i64::MAX), i64::MIN);
    }

    /// U-39: the window's place is kept with its size, and put back only where it shows on the screen.
    #[test]
    fn window_place_kept_and_put_back_on_screen() {
        let p: Prefs = serde_json::from_str(r#"{"window": [1280.0, 860.0], "window_pos": [40.0, 60.0]}"#).unwrap();
        assert_eq!(p.window_pos, Some([40.0, 60.0]));
        let screen = [1920.0, 1080.0];
        assert!(place_on_screen([40.0, 60.0], [1280.0, 860.0], screen));
        assert!(place_on_screen([-200.0, 30.0], [1280.0, 860.0], screen), "partly off the left edge, still reachable");
        assert!(!place_on_screen([2500.0, 60.0], [1280.0, 860.0], screen), "on a screen to the right, maybe gone");
        assert!(!place_on_screen([40.0, -20.0], [1280.0, 860.0], screen), "title bar above the screen");
        assert!(!place_on_screen([40.0, 1050.0], [1280.0, 860.0], screen));
        assert!(!place_on_screen([f32::NAN, 0.0], [1280.0, 860.0], screen));
        assert_eq!(Prefs::default().window_pos, None);
    }

    /// The search's scope ("Search (c)"): every tab is the default, from a preferences file that lacks the switch
    /// too, and the choice round-trips through the file; the entry the "This tab" scope would restrict to is
    /// session state, empty by default and not kept in the file.
    #[test]
    fn search_scope_pref_defaults_to_all_tabs_and_round_trips() {
        assert!(Prefs::default().search_all_tabs, "the search looks at every tab until told otherwise");
        let old: Prefs = serde_json::from_str("{}").expect("parse empty prefs");
        assert!(old.search_all_tabs, "a preferences file from before the scope keeps every tab");
        let p = Prefs { search_all_tabs: false, search_tab: Some("Shooting".into()), ..Default::default() };
        let back: Prefs = serde_json::from_str(&serde_json::to_string(&p).expect("serialize")).expect("deserialize");
        assert!(!back.search_all_tabs, "the scope choice round-trips through the file");
        assert_eq!(back.search_tab, None, "the tab context is session state, not kept in the file");
        assert_eq!(Prefs::default().search_tab, None);
    }

    /// U-18: a new user's window follows the computer's dark or light setting; a preferences file from before the
    /// choice keeps the theme it had; Dark and Light can still be chosen, and an older editor still reads `light`.
    #[test]
    fn theme_follows_the_system_for_a_new_user() {
        assert_eq!(Prefs::default().theme(), "system");
        let old_dark: Prefs = serde_json::from_str(r#"{"light": false}"#).unwrap();
        let old_light: Prefs = serde_json::from_str(r#"{"light": true}"#).unwrap();
        assert_eq!((old_dark.theme(), old_light.theme()), ("dark", "light"), "an existing user keeps their theme");
        let mut p = Prefs::default();
        p.set_theme("light");
        assert!(p.theme() == "light" && p.light);
        p.set_theme("system");
        assert!(p.theme() == "system" && p.light, "the last light or dark stays for an older editor");
        let back: Prefs = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back.theme(), "system");
        let odd: Prefs = serde_json::from_str(r#"{"theme": "purple"}"#).unwrap();
        assert_eq!(odd.theme(), "dark");
    }

    #[test]
    fn all_seventeen_themes_round_trip_and_sync_light_flag() {
        let mut p = Prefs::default();
        assert_eq!(p.resolved_theme(false), crate::tone::ThemeId::Dark);
        assert_eq!(p.resolved_theme(true), crate::tone::ThemeId::Light);

        for id in crate::tone::ThemeId::ALL {
            p.set_theme(id.slug());
            assert_eq!(p.theme(), id.slug());
            assert_eq!(p.light, id.is_light());
            assert_eq!(p.resolved_theme(false), *id);
            assert_eq!(p.resolved_theme(true), *id);
            let json = serde_json::to_string(&p).unwrap();
            let back: Prefs = serde_json::from_str(&json).unwrap();
            assert_eq!(back.theme(), id.slug());
        }

        // Switching back to system preserves the last concrete `light` hint without failing.
        p.set_theme("catppuccin-latte");
        p.set_theme("system");
        assert_eq!(p.theme(), "system");
        assert!(p.light);
    }

    #[test]
    fn test_prefs_zoom_normalization_and_serialization() {
        // 0.0 normalizes to 1.0
        let p_zero = Prefs { zoom: 0.0, ..Default::default() };
        assert_eq!(p_zero.clean_zoom(), 1.0);

        // Deserializing JSON with missing zoom uses default 1.0
        let p_missing: Prefs = serde_json::from_str("{}").expect("parse empty prefs");
        assert_eq!(p_missing.clean_zoom(), 1.0);
        assert_eq!(p_missing.zoom, 1.0);

        // Deserializing JSON with zoom = 0.0 normalizes to 1.0
        let mut p_json_zero: Prefs = serde_json::from_str(r#"{"zoom": 0.0}"#).expect("parse zero zoom");
        assert_eq!(p_json_zero.clean_zoom(), 1.0);
        p_json_zero.normalize_zoom();
        assert_eq!(p_json_zero.zoom, 1.0);

        // Deserializing JSON with out-of-range zoom normalizes to 1.0
        let mut p_out_of_range: Prefs = serde_json::from_str(r#"{"zoom": 5.0}"#).expect("parse high zoom");
        assert_eq!(p_out_of_range.clean_zoom(), 1.0);
        p_out_of_range.normalize_zoom();
        assert_eq!(p_out_of_range.zoom, 1.0);

        // Valid values like 1.15 are preserved
        let mut p_valid = Prefs { zoom: 1.15, ..Default::default() };
        assert_eq!(p_valid.clean_zoom(), 1.15);
        p_valid.normalize_zoom();
        assert_eq!(p_valid.zoom, 1.15);

        // Serialization and deserialization roundtrip preserves 1.15
        let serialized = serde_json::to_string(&p_valid).expect("serialize");
        let mut loaded: Prefs = serde_json::from_str(&serialized).expect("deserialize");
        assert_eq!(loaded.clean_zoom(), 1.15);
        loaded.normalize_zoom();
        assert_eq!(loaded.zoom, 1.15);

        // Stepping zoom
        let mut p_step = Prefs { zoom: 1.0, ..Default::default() };
        p_step.step_zoom(0.1);
        assert_eq!(p_step.zoom, 1.1);
        p_step.step_zoom(-0.1);
        assert_eq!(p_step.zoom, 1.0);
        p_step.zoom = 1.15;
        p_step.step_zoom(0.1);
        assert_eq!(p_step.zoom, 1.25);
    }

    #[test]
    fn test_new_prefs_defaults_and_roundtrip() {
        // Defaults on Prefs::default()
        let p_default = Prefs::default();
        assert_eq!(p_default.density, 1);
        assert!(!p_default.show_record_ids);
        assert!(!p_default.show_proof);
        assert!(!p_default.show_raw);
        assert!(!p_default.allow_unobserved);
        assert!(!p_default.allow_raw_edits);
        assert!(p_default.backup_on_save);
        assert!(p_default.matrix_only_diff);
        assert!(!p_default.all_memory_cols);

        // Deserializing empty JSON uses all defaults
        let p_empty: Prefs = serde_json::from_str("{}").expect("parse empty json");
        assert_eq!(p_empty.density, 1);
        assert!(!p_empty.show_record_ids);
        assert!(!p_empty.show_proof, "a prefs file without the switch comes up with the proof line off");
        assert!(!p_empty.show_raw);
        assert!(!p_empty.allow_unobserved);
        assert!(!p_empty.allow_raw_edits);
        assert!(p_empty.backup_on_save);
        assert!(p_empty.matrix_only_diff);
        assert!(!p_empty.flat_list, "a prefs file without the switch lays the rows out as on the camera");
        assert!(!p_empty.all_memory_cols);

        // Roundtrip with custom values
        let p_custom = Prefs {
            density: 2,
            show_record_ids: true,
            show_proof: true,
            show_raw: true,
            allow_unobserved: true,
            allow_raw_edits: true,
            backup_on_save: false,
            matrix_only_diff: false,
            all_memory_cols: true,
            ..Default::default()
        };
        let serialized = serde_json::to_string(&p_custom).expect("serialize");
        let loaded: Prefs = serde_json::from_str(&serialized).expect("deserialize");
        assert_eq!(loaded.density, 2);
        assert!(loaded.show_record_ids);
        assert!(loaded.show_proof);
        assert!(loaded.show_raw);
        assert!(loaded.allow_unobserved);
        assert!(loaded.allow_raw_edits);
        assert!(!loaded.backup_on_save);
        assert!(!loaded.matrix_only_diff);
        assert!(loaded.all_memory_cols);
    }

    #[test]
    fn test_app_init_from_prefs() {
        let prefs = Prefs {
            show_raw: true,
            expert: true,
            allow_unobserved: true,
            allow_raw_edits: true,
            matrix_only_diff: false,
            all_memory_cols: true,
            ..Default::default()
        };
        let mut app = App::new(vec![], prefs);
        assert_eq!(app.cols.len(), 1, "no definition yet: the live settings only");
        app.open_sample();
        assert!(app.show_raw);
        assert!(app.allow_unobserved);
        assert!(app.allow_raw_edits);
        assert!(!app.cmp_mem.matrix_only_diff);
        assert_eq!(app.cols.len(), 13, "the definition's default columns and every additional shooting mode's memories (0..=12)");

        // Non-expert disables raw edits and unobserved values
        let prefs_non_expert = Prefs {
            expert: false,
            expert_mode_copies: true,
            expert_all_memories: true,
            expert_hidden_settings: true,
            expert_record_pages: true,
            expert_tech_details: true,
            expert_unlock_edits: true,
            expert_quiet_link: false,
            expert_skip_pre_write_read: false,
            expert_skip_post_write_verify: false,
            write_safety_seen: false,
            expert_menu_open: String::new(),
            expert_camera_menu_open: Default::default(),
            allow_unobserved: true,
            allow_raw_edits: true,
            all_memory_cols: false,
            ..Default::default()
        };
        let mut app2 = App::new(vec![], prefs_non_expert);
        app2.open_sample();
        assert!(!app2.allow_unobserved);
        assert!(!app2.allow_raw_edits);
        assert_eq!(app2.cols.len(), 4, "the definition's default columns (0..=3)");
    }

    #[test]
    fn test_setting_title_show_record_ids() {
        let mut app = App::new(vec![], Prefs::default());
        if let Some(s) = app.schema.settings.first() {
            assert_eq!(app.setting_title(s), s.name);
            app.prefs.show_record_ids = true;
            assert_eq!(app.setting_title(s), s.name, "the switch draws nothing with Expert mode off");
            app.prefs.expert = true;
            assert!(app.setting_title(s).contains(&format!("0x{:04x}", s.id)));
        }
    }

    /// `show_raw` works independently of Expert mode.
    #[test]
    fn raw_numbers_independent_of_expert_mode() {
        let app = App::new(vec![], Prefs { show_raw: true, expert: false, ..Default::default() });
        assert!(app.show_raw, "show_raw works with Expert mode off");
        let mut app = App::new(vec![], Prefs { show_raw: true, expert: true, ..Default::default() });
        assert!(app.show_raw);
        app.prefs.expert = false;
        app.expert_off();
        assert!(app.show_raw && app.prefs.show_raw, "stays enabled when Expert mode is turned off");
    }

    /// `shown_as`: a number shown divided, with its decimals and unit, everywhere the stored number is shown; typed in
    /// those terms and stored multiplied back; the range and its step in shown terms. Without it, as before.
    #[test]
    fn numbers_shown_as_the_definition_says() {
        let mut s: Setting = serde_json::from_value(serde_json::json!({
            "key": "global:0x0001", "area": "global", "id": 1, "name": "Level", "tab": "Shooting", "group": "G",
            "order": 1, "in_sets": false, "scalar": true, "values": [], "range": [0, 10000], "step": 100, "unit": "%",
            "shown_as": { "divide": 100, "decimals": 0 },
        })).unwrap();
        assert_eq!(App::describe(&s, Some(7500)), "75 %");
        assert_eq!((s.shown_number(7500), s.shown_value(7500)), ("75".to_string(), "75 %".to_string()));
        assert_eq!(range_words(&s, 0, 10000, 100), "0 – 100 %, in steps of 1");
        assert_eq!((App::describe(&s, Some(9250)), range_words(&s, 9000, 10000, 250)), ("92.5 %".to_string(), "90 – 100 %, in steps of 2.5".to_string()), "never rounded away");
        assert_eq!([s.stored_number("75"), s.stored_number("75 %"), s.stored_number(" 12.5 "), s.stored_number("x")], [Some(7500), Some(7500), Some(1250), None]);
        s.shown_as = Some(camset_editor::schema::ShownAs { divide: 10, decimals: 1 });
        s.unit.clear();
        assert_eq!((App::describe(&s, Some(3)).trim(), s.shown_value(3)), ("0.3", "0.3".to_string()));
        assert_eq!((s.stored_number("0.3"), s.stored_number("0,3"), s.stored_number("-1.5")), (Some(3), Some(3), Some(-15)));
        assert_eq!(range_words(&s, -50, 50, 1), "-5.0 – 5.0, in steps of 0.1");
        // no shown_as: the number as stored, the step only when more than one
        s.shown_as = None;
        s.unit = "ms".into();
        assert_eq!((App::describe(&s, Some(3)), s.stored_number("3 ms")), ("3 ms".to_string(), Some(3)));
        assert_eq!(range_words(&s, 0, 10, 1), "0 – 10 ms");
        // the list's value, with the number the camera stores beside it while Expert mode shows it
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample();
        let doc = app.doc.as_ref().unwrap();
        let mut real = app.schema.settings.iter().find(|x| x.range.is_some() && x.text.is_none() && x.area == "global" && doc.value(0, x.slot()).is_some_and(|v| x.label_for(v).is_none())).unwrap().clone();
        let v = doc.value(0, real.slot()).unwrap();
        real.shown_as = Some(camset_editor::schema::ShownAs { divide: 10, decimals: 1 });
        let shown = app.row_value(&real);
        assert_eq!(shown, App::describe(&real, Some(v)));
        app.show_raw = true;
        assert_eq!(app.row_value(&real), format!("{shown}  [{v}]"));
    }

    #[test]
    fn test_settings_tab_definitions_and_app_init() {
        assert_eq!(SettingsTab::default(), SettingsTab::Appearance);
        assert_eq!(SettingsTab::ALL.len(), 6);
        assert_eq!(SettingsTab::ALL.last(), Some(&SettingsTab::About), "About is the last tab");

        assert_eq!(SettingsTab::Appearance.label(), "🎨 Appearance");
        assert_eq!(SettingsTab::Camera.label(), "📷 Camera link");
        assert_eq!(SettingsTab::Editing.label(), "⚙ Editing & Compare");
        assert_eq!(SettingsTab::Files.label(), "📂 Backups & start-up");
        assert_eq!(SettingsTab::Definitions.label(), "📐 Camera support & web page");
        assert_eq!(SettingsTab::About.label(), "ℹ About");
        // each tab's symbol is one egui's built-in fonts draw (About's U+2139 is NotoEmoji's), not a look-alike letter
        assert_eq!(SettingsTab::About.label().chars().next(), Some('\u{2139}'));
        let ctx = egui::Context::default();
        let _ = ctx.run_pass(egui::RawInput::default(), |_| {});
        for tab in SettingsTab::ALL {
            assert!(ctx.fonts_mut(|f| f.has_glyphs(&egui::FontId::proportional(14.0), tab.label())), "{tab:?}: {}", tab.label());
        }

        for tab in SettingsTab::ALL {
            assert!(!tab.subtitle().is_empty());
        }
        assert!(SettingsTab::About.subtitle().contains("version") && SettingsTab::About.subtitle().contains("Copy details"));

        let app = App::new(vec![], Prefs::default());
        assert_eq!(app.settings_tab, SettingsTab::Appearance);
    }

    #[test]
    fn granular_expert_prefs_default_true_and_round_trip() {
        let p = Prefs::default();
        assert!(p.expert_mode_copies && p.expert_all_memories && p.expert_hidden_settings && p.expert_record_pages && p.expert_tech_details && p.expert_unlock_edits);
        let empty: Prefs = serde_json::from_str("{}").unwrap();
        assert!(empty.expert_mode_copies && empty.expert_all_memories && empty.expert_hidden_settings && empty.expert_record_pages && empty.expert_tech_details && empty.expert_unlock_edits);

        let custom = Prefs {
            expert: true,
            expert_mode_copies: false,
            expert_all_memories: false,
            expert_hidden_settings: true,
            expert_record_pages: false,
            expert_tech_details: false,
            expert_unlock_edits: false,
            ..Default::default()
        };
        let back: Prefs = serde_json::from_str(&serde_json::to_string(&custom).unwrap()).unwrap();
        assert!((!back.expert_mode_copies, !back.expert_all_memories, back.expert_hidden_settings, !back.expert_record_pages, !back.expert_tech_details, !back.expert_unlock_edits) == (true, true, true, true, true, true));

        let mut app = App::new(vec![], Prefs::default());
        assert!(!app.expert_mode_copies() && !app.expert_all_memories() && !app.expert_hidden_settings() && !app.expert_record_pages() && !app.expert_tech_details() && !app.expert_unlock_edits());
        app.prefs = back;
        assert!(!app.expert_mode_copies() && !app.expert_all_memories() && app.expert_hidden_settings() && !app.expert_record_pages() && !app.expert_tech_details() && !app.expert_unlock_edits());
    }

    #[test]
    fn individual_expert_toggles_work_independently() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample();
        app.prefs.expert = true;
        app.prefs.expert_mode_copies = true;
        app.prefs.expert_all_memories = false;
        app.prefs.expert_hidden_settings = false;
        app.prefs.expert_record_pages = false;
        app.prefs.expert_tech_details = false;
        app.prefs.expert_unlock_edits = false;
        app.sync_expert_state();

        // Only mode copies is enabled: movie menu still lists copy rows independently
        let has_copy = app.settings_in_menu(0, "Movie", None).into_iter().any(|s| s.copy_of.is_some());
        assert!(has_copy, "expert_mode_copies keeps mode copies separate");
        assert!(app.compare_mode_label(&app.schema.settings[0], Some("Movie")).is_none());

        // Hidden settings, all memories, tech details, and unlock edits stay off
        assert!(app.settings_in(0, None).all(|s| !App::expert_only(s)));
        assert!(app.schema.settings.iter().any(|s| app.locked_why(s, 0).is_some()));
        assert!(app.menu_sets(Some("Still")).len() < app.n_sections());
        assert!(!app.modes_hover().starts_with("From "));

        // sync_expert_state closes Record map / Unmapped when expert_record_pages is false
        app.view = View::Unmapped;
        app.cmp_mem.compare_records = true;
        app.sync_expert_state();
        assert_eq!(app.view, View::Main);
        assert!(!app.cmp_mem.compare_records);
    }

    #[test]
    fn expert_quiet_link_opt_in_works_outside_expert_mode() {
        let mut p = Prefs::default();
        assert!(!p.expert_quiet_link);
        let empty: Prefs = serde_json::from_str("{}").unwrap();
        assert!(!empty.expert_quiet_link);

        p.expert = false;
        p.expert_quiet_link = true;
        let round: Prefs = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert!(round.expert_quiet_link);

        let mut app = App::new(vec![], round);
        assert!(app.expert_quiet_link(), "works independently of master Expert mode");
        app.prefs.expert = true;
        assert!(app.expert_quiet_link());
    }

    #[test]
    fn expert_fast_write_prefs_opt_in_works_outside_expert_mode() {
        let mut p = Prefs::default();
        assert!(!p.expert_skip_pre_write_read && !p.expert_skip_post_write_verify);
        let empty: Prefs = serde_json::from_str("{}").unwrap();
        assert!(!empty.expert_skip_pre_write_read && !empty.expert_skip_post_write_verify);

        p.expert = false;
        p.expert_skip_pre_write_read = true;
        p.expert_skip_post_write_verify = true;
        let round: Prefs = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert!(round.expert_skip_pre_write_read && round.expert_skip_post_write_verify);

        let mut app = App::new(vec![], round);
        assert!(app.expert_skip_pre_write_read() && app.expert_skip_post_write_verify(), "works independently of master Expert mode");
        app.prefs.expert = true;
        assert!(app.expert_skip_pre_write_read() && app.expert_skip_post_write_verify());
    }

    #[test]
    fn detail_width_defaults_to_none_and_round_trips() {
        let p = Prefs::default();
        assert_eq!(p.detail_width, None);
        let legacy: Prefs = serde_json::from_str("{}").unwrap();
        assert_eq!(legacy.detail_width, None);

        let custom = Prefs { detail_width: Some(460.0), ..Default::default() };
        let back: Prefs = serde_json::from_str(&serde_json::to_string(&custom).unwrap()).unwrap();
        assert_eq!(back.detail_width, Some(460.0));
    }

    #[test]
    fn compare_presets_save_update_delete_and_limits() {
        let mut p = Prefs::default();
        assert!(p.compare_presets.is_empty());
        let empty: Prefs = serde_json::from_str("{}").unwrap();
        assert!(empty.compare_presets.is_empty());

        let cols = vec![
            SavedCompareCol { src: "a".into(), section: 0, mode: Some("Still".into()) },
            SavedCompareCol { src: "b".into(), section: 1, mode: None },
        ];
        assert!(p.save_compare_preset("   ", cols.clone()).is_err());
        assert!(p.save_compare_preset(&"x".repeat(MAX_COMPARE_PRESET_NAME_CHARS + 1), cols.clone()).is_err());
        assert!(p.save_compare_preset("One", cols[..1].to_vec()).is_err());

        assert_eq!(p.save_compare_preset("  Wildlife  ", cols.clone()).unwrap(), "Wildlife");
        assert_eq!(p.compare_presets.len(), 1);

        let round: Prefs = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(round.compare_presets, p.compare_presets);

        // Case-insensitive overwrite keeps count at 1
        let cols2 = vec![
            SavedCompareCol { src: "base".into(), section: 1, mode: None },
            SavedCompareCol { src: "a".into(), section: 1, mode: None },
            SavedCompareCol { src: "b".into(), section: 1, mode: None },
        ];
        assert_eq!(p.save_compare_preset("wildlife", cols2.clone()).unwrap(), "wildlife");
        assert_eq!(p.compare_presets.len(), 1);
        assert_eq!(p.compare_presets[0].cols, cols2);

        for i in 1..MAX_COMPARE_PRESETS {
            assert!(p.save_compare_preset(&format!("P{i}"), cols.clone()).is_ok());
        }
        assert!(p.save_compare_preset("Overflow", cols).is_err());
        assert!(p.delete_compare_preset("WILDLIFE"));
        assert!(!p.delete_compare_preset("missing"));
        assert_eq!(p.compare_presets.len(), MAX_COMPARE_PRESETS - 1);

        p.reset_all();
        assert!(p.compare_presets.is_empty());
    }

    #[test]
    fn prefs_font_defaults_to_inter_and_normalizes_unknown() {
        let legacy: Prefs = serde_json::from_str("{}").unwrap();
        assert_eq!(legacy.font(), "inter");
        let unknown: Prefs = serde_json::from_str(r#"{"font":"comic-sans"}"#).unwrap();
        assert_eq!(unknown.font(), "inter");
        for slug in ["inter", "system", "ubuntu", "hack"] {
            let valid = Prefs { font: slug.into(), ..Default::default() };
            assert_eq!(valid.font(), slug);
        }
    }

    #[test]
    fn reset_display_and_layout_preserves_files_cameras_and_web() {
        let mut p = Prefs {
            theme: "dracula".into(),
            highlight_mode: "custom".into(),
            highlight_color: "#2288FF".into(),
            light: true,
            zoom: 1.3,
            density: 2,
            font: "hack".into(),
            show_record_ids: true,
            show_proof: true,
            show_raw: true,
            allow_unobserved: true,
            allow_raw_edits: true,
            matrix_only_diff: false,
            memories_only_diff: false,
            flat_list: true,
            fold_arrow_mode: "tree".into(),
            show_no_record: false,
            search_all_tabs: false,
            search_tab: Some("Shooting".into()),
            all_memory_cols: true,
            window: Some([1440.0, 920.0]),
            window_pos: Some([120.0, 80.0]),
            detail_width: Some(475.0),
            expert: true,
            expert_mode_copies: false,
            expert_all_memories: false,
            expert_hidden_settings: false,
            expert_record_pages: false,
            expert_tech_details: false,
            expert_unlock_edits: false,
            expert_quiet_link: true,
            expert_skip_pre_write_read: true,
            expert_skip_post_write_verify: true,
            write_safety_seen: true,
            sub_windows: [("settings".into(), [100.0, 90.0, 960.0, 720.0])].into_iter().collect(),
            expert_menu_open: "expanded".into(),
            expert_camera_menu_open: [("ser:TEST0001".into(), "collapsed".into())].into_iter().collect(),
            ai_help_mode: "brief".into(),
            tabs_rail_mode: Some(RailMode::PinnedCollapsed),
            groups_rail_mode: Some(RailMode::AutoExpand),
            reopen_last: true,
            backup_on_save: false,
            last_a: Some("/tmp/A.DAT".into()),
            last_b: Some("/tmp/B.DAT".into()),
            last_base: Some("/tmp/BASE.DAT".into()),
            recent: vec!["/tmp/A.DAT".into(), "/tmp/C.DAT".into()],
            compare_mode: true,
            target: 2,
            view: Some("compare".into()),
            link: "network".into(),
            probe_path: Some("/opt/camset_probe".into()),
            camera_ip: "192.0.2.10".into(),
            camera_mac: "02:00:00:00:00:01".into(),
            cameras: vec![KnownCamera {
                name: "Body A".into(),
                model: "CAM-TEST".into(),
                serial: "TEST0001".into(),
                mac: "02:00:00:00:00:01".into(),
                ip: "192.0.2.10".into(),
                link: "network".into(),
                ..Default::default()
            }],
            read_times: [("network".into(), vec![3.5])].into_iter().collect(),
            web_port: Some(8123),
            web_local_only: true,
            web_at_start: true,
            web_allow_ftp: true,
            web_tls: true,
            web_tls_custom: true,
            web_tls_cert: Some("/etc/ssl/camset.pem".into()),
            web_tls_key: Some("/etc/ssl/camset.key".into()),
            folded: Default::default(),
            folded_known: Default::default(),
            compare_presets: vec![SavedComparePreset {
                name: "Custom AB".into(),
                cols: vec![
                    SavedCompareCol { src: "a".into(), section: 0, mode: None },
                    SavedCompareCol { src: "b".into(), section: 0, mode: None },
                ],
            }],
        };
        p.folded.remember("cam_fw1", ["k1".into(), "k2".into()]);

        p.reset_display_and_layout();

        let d = Prefs::default();
        assert_eq!(p.theme, d.theme);
        assert_eq!(p.light, d.light);
        assert_eq!(p.zoom, d.zoom);
        assert_eq!(p.density, d.density);
        assert_eq!(p.font(), "inter");
        assert!((p.show_record_ids, p.show_proof, p.show_raw, p.allow_unobserved, p.allow_raw_edits) == (false, false, false, false, false));
        assert!((p.matrix_only_diff, p.memories_only_diff, p.flat_list, p.show_no_record, p.search_all_tabs) == (true, true, false, true, true));
        assert_eq!(p.search_tab, None);
        assert!(p.folded.restore("cam_fw1").is_empty());
        assert!(!p.all_memory_cols);
        assert_eq!((p.window, p.window_pos, p.detail_width), (None, None, None));
        assert!(!p.expert && p.expert_mode_copies && p.expert_all_memories && p.expert_hidden_settings && p.expert_record_pages && p.expert_tech_details && p.expert_unlock_edits && !p.expert_quiet_link && !p.expert_skip_pre_write_read && !p.expert_skip_post_write_verify);
        assert!(p.expert_menu_open.is_empty() && p.expert_camera_menu_open.is_empty() && p.folded_known.is_empty());
        assert_eq!(p.clean_ai_help_mode(), AiHelpMode::Brief);

        // Preserved non-display preferences
        assert!(p.reopen_last && !p.backup_on_save);
        assert_eq!(p.last_a.as_deref(), Some("/tmp/A.DAT"));
        assert_eq!(p.last_b.as_deref(), Some("/tmp/B.DAT"));
        assert_eq!(p.last_base.as_deref(), Some("/tmp/BASE.DAT"));
        assert_eq!(p.recent, vec!["/tmp/A.DAT", "/tmp/C.DAT"]);
        assert!(p.compare_mode && p.target == 2 && p.view.as_deref() == Some("compare"));
        assert_eq!(p.link, "network");
        assert_eq!(p.probe_path.as_deref(), Some("/opt/camset_probe"));
        assert_eq!(p.camera_ip, "192.0.2.10");
        assert_eq!(p.camera_mac, "02:00:00:00:00:01");
        assert_eq!(p.cameras.len(), 1);
        assert_eq!(p.compare_presets.len(), 1);
        assert_eq!(p.compare_presets[0].name, "Custom AB");
        assert!(p.write_safety_seen);
        assert_eq!(p.read_times.get("network").map(Vec::as_slice), Some(&[3.5][..]));
        assert_eq!((p.web_port, p.web_local_only, p.web_at_start, p.web_allow_ftp), (Some(8123), true, true, true));
        assert_eq!(
            (p.web_tls, p.web_tls_custom, p.web_tls_cert.as_deref(), p.web_tls_key.as_deref()),
            (true, true, Some("/etc/ssl/camset.pem"), Some("/etc/ssl/camset.key"))
        );
    }

    #[test]
    fn reset_all_restores_every_pref_to_default() {
        let mut p = Prefs {
            theme: "nord".into(),
            zoom: 1.25,
            reopen_last: true,
            backup_on_save: false,
            last_a: Some("/tmp/A.DAT".into()),
            recent: vec!["/tmp/A.DAT".into()],
            camera_ip: "192.0.2.10".into(),
            camera_mac: "02:00:00:00:00:01".into(),
            cameras: vec![KnownCamera { model: "CAM-TEST".into(), ..Default::default() }],
            web_port: Some(8123),
            web_local_only: true,
            web_at_start: true,
            web_allow_ftp: true,
            web_tls: true,
            web_tls_custom: true,
            web_tls_cert: Some("/etc/ssl/camset.pem".into()),
            web_tls_key: Some("/etc/ssl/camset.key".into()),
            detail_width: Some(460.0),
            window: Some([1400.0, 900.0]),
            write_safety_seen: true,
            sub_windows: [("settings".into(), [100.0, 90.0, 960.0, 720.0])].into_iter().collect(),
            ..Default::default()
        };
        p.reset_all();
        assert!(!p.write_safety_seen);
        assert_eq!(serde_json::to_value(&p).unwrap(), serde_json::to_value(Prefs::default()).unwrap());
    }

    #[test]
    fn legacy_and_v054_prefs_fixtures_preserve_defaults() {
        let dir = std::env::temp_dir().join(format!("camset_prefs_upgrade_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("prefs.json");
        let bad = dir.join("prefs.json.bad");

        // Legacy v0.3 prefs carrying removed `schema_dir` and omitting newer default_true booleans.
        std::fs::write(&path, r#"{"schema_dir":"/old/path","light":true,"zoom":1.25,"recent":["/x/A.DAT"]}"#).unwrap();
        let v03 = Prefs::read_from(&path);
        assert!(!bad.exists(), "legacy v0.3 prefs must not be treated as corrupt");
        assert_eq!(v03.theme(), "light");
        assert_eq!(v03.zoom, 1.25);
        assert_eq!(v03.recent, vec!["/x/A.DAT"]);
        assert!(v03.backup_on_save && v03.matrix_only_diff && v03.memories_only_diff && v03.show_no_record && v03.search_all_tabs && v03.expert_mode_copies);

        // Full v0.5.4 prefs including folded sets, detail_width, and known cameras.
        std::fs::write(&path, r#"{
            "theme": "nord",
            "zoom": 1.1,
            "density": 2,
            "backup_on_save": false,
            "detail_width": 440.0,
            "expert_mode_copies": false,
            "folded": {"CAM_fw1.00": ["k1", "k2"]},
            "cameras": [{"name":"Studio","model":"CAM-TEST","serial":"0001","mac":"00:11:22:33:44:55","ip":"192.0.2.50","link":"network"}],
            "future_option": 123
        }"#).unwrap();
        let v054 = Prefs::read_from(&path);
        assert!(!bad.exists(), "v0.5.4 prefs must not be treated as corrupt");
        assert_eq!((v054.theme(), v054.density, v054.detail_width), ("nord", 2, Some(440.0)));
        assert!(!v054.backup_on_save && !v054.expert_mode_copies);
        assert_eq!(v054.folded.restore("CAM_fw1.00"), ["k1", "k2"].into_iter().map(String::from).collect());
        assert_eq!(v054.cameras.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

//! Shared palette and theme system for the desktop (`egui`) and web UIs.
//!
//! Every visual token for the built-in Default, Dark, Light and High Contrast
//! themes is defined here from a single `ThemePalette` table so desktop widgets
//! and generated web stylesheets/scripts stay in parity.

use eframe::egui::{Color32, Stroke, Visuals};
use std::fmt::Write as _;
use std::sync::OnceLock;

const fn rgb(r: u8, g: u8, b: u8) -> Color32 { Color32::from_rgb(r, g, b) }

/// Display grouping for themes in Settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeGroup {
    Default,
    Dark,
    Light,
    HighContrast,
}

impl ThemeGroup {
    /// Display order of groups in Settings.
    pub const ALL: &'static [ThemeGroup] = &[
        ThemeGroup::Default,
        ThemeGroup::Dark,
        ThemeGroup::Light,
        ThemeGroup::HighContrast,
    ];

    /// Human-readable heading for this group.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::Dark => "Dark",
            Self::Light => "Light",
            Self::HighContrast => "High Contrast",
        }
    }
}

/// Every concrete theme the editor supports (`"system"` resolves to `Dark` or `Light`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ThemeId {
    Dark,
    Light,
    GitHubDark,
    OneDark,
    Dracula,
    Nord,
    TokyoNight,
    CatppuccinMocha,
    GruvboxDark,
    SolarizedDark,
    Monokai,
    GitHubLight,
    SolarizedLight,
    CatppuccinLatte,
    GruvboxLight,
    HighContrastDark,
    HighContrastLight,
}

impl ThemeId {
    /// All 17 built-in themes in display order.
    pub const ALL: &'static [ThemeId] = &[
        Self::Dark,
        Self::Light,
        Self::GitHubDark,
        Self::OneDark,
        Self::Dracula,
        Self::Nord,
        Self::TokyoNight,
        Self::CatppuccinMocha,
        Self::GruvboxDark,
        Self::SolarizedDark,
        Self::Monokai,
        Self::GitHubLight,
        Self::SolarizedLight,
        Self::CatppuccinLatte,
        Self::GruvboxLight,
        Self::HighContrastDark,
        Self::HighContrastLight,
    ];

    /// Stable preference slug used in `prefs.json`, CSS `[data-theme]`, and browser `localStorage`.
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
            Self::GitHubDark => "github-dark",
            Self::OneDark => "one-dark",
            Self::Dracula => "dracula",
            Self::Nord => "nord",
            Self::TokyoNight => "tokyo-night",
            Self::CatppuccinMocha => "catppuccin-mocha",
            Self::GruvboxDark => "gruvbox-dark",
            Self::SolarizedDark => "solarized-dark",
            Self::Monokai => "monokai",
            Self::GitHubLight => "github-light",
            Self::SolarizedLight => "solarized-light",
            Self::CatppuccinLatte => "catppuccin-latte",
            Self::GruvboxLight => "gruvbox-light",
            Self::HighContrastDark => "hc-dark",
            Self::HighContrastLight => "hc-light",
        }
    }

    /// Human-readable theme name shown in Settings.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
            Self::GitHubDark => "GitHub Dark",
            Self::OneDark => "One Dark",
            Self::Dracula => "Dracula",
            Self::Nord => "Nord",
            Self::TokyoNight => "Tokyo Night",
            Self::CatppuccinMocha => "Catppuccin Mocha",
            Self::GruvboxDark => "Gruvbox Dark",
            Self::SolarizedDark => "Solarized Dark",
            Self::Monokai => "Monokai",
            Self::GitHubLight => "GitHub Light",
            Self::SolarizedLight => "Solarized Light",
            Self::CatppuccinLatte => "Catppuccin Latte",
            Self::GruvboxLight => "Gruvbox Light",
            Self::HighContrastDark => "High Contrast Dark",
            Self::HighContrastLight => "High Contrast Light",
        }
    }

    /// Settings category for this theme.
    pub const fn group(self) -> ThemeGroup {
        match self {
            Self::Dark | Self::Light => ThemeGroup::Default,
            Self::GitHubDark
            | Self::OneDark
            | Self::Dracula
            | Self::Nord
            | Self::TokyoNight
            | Self::CatppuccinMocha
            | Self::GruvboxDark
            | Self::SolarizedDark
            | Self::Monokai => ThemeGroup::Dark,
            Self::GitHubLight
            | Self::SolarizedLight
            | Self::CatppuccinLatte
            | Self::GruvboxLight => ThemeGroup::Light,
            Self::HighContrastDark | Self::HighContrastLight => ThemeGroup::HighContrast,
        }
    }

    /// Resolve a preference slug back to its `ThemeId`.
    pub fn from_slug(slug: &str) -> Option<ThemeId> {
        Self::ALL.iter().copied().find(|t| t.slug() == slug)
    }

    /// True for light-surface themes.
    pub const fn is_light(self) -> bool { !self.palette().dark }

    /// Full color palette for this theme.
    pub const fn palette(self) -> &'static ThemePalette { palette_for_id(self) }
}

/// Complete surface, control, text, and semantic palette for one theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemePalette {
    pub dark: bool,
    pub high_contrast: bool,
    // Surfaces
    pub panel: Color32,
    pub stripe: Color32,
    pub card: Color32,
    pub field: Color32,
    // Text
    pub text: Color32,
    pub weak: Color32,
    pub strong: Color32,
    pub card_cap: Color32,
    // Dividers & outlines
    pub sep: Color32,
    pub check_line: Color32,
    pub win_line: Color32,
    // Interactive buttons
    pub w_bg: Color32,
    pub w_fg: Color32,
    pub h_bg: Color32,
    pub h_fg: Color32,
    pub h_line: Color32,
    pub a_bg: Color32,
    pub a_fg: Color32,
    pub a_line: Color32,
    pub d_bg: Color32,
    pub d_fg: Color32,
    // Selection & focus
    pub sel_bg: Color32,
    pub sel_fg: Color32,
    pub focus: Color32,
    pub link: Color32,
    // Semantics
    pub edit: Color32,
    pub differs: Color32,
    pub differs_mark: Color32,
    pub differs_ink: Color32,
    pub ok: Color32,
    pub bad: Color32,
    pub caution: Color32,
    pub note: Color32,
    pub unnamed: Color32,
    pub file_b: Color32,
    pub file_base: Color32,
    pub camera: Color32,
    // Domain / web extras
    pub focus_tile: Color32,
    pub focus_tile_fg: Color32,
    pub focus_tile_cap: Color32,
    pub focus_name: Color32,
    pub main_mark: Color32,
    pub proof_na: Color32,
    pub banner_bg: Color32,
    pub banner_fg: Color32,
    pub modes: Color32,
    pub blocked: Color32,
    pub um_warn: Color32,
    pub cmp_edited: Color32,
    pub cmp_cursor: Color32,
    pub cmp_map: Color32,
    pub ex_you: Color32,
}

/// Core inputs for building a `ThemePalette` without duplicating derivation rules.
struct PaletteSpec {
    dark: bool,
    high_contrast: bool,
    panel: Color32,
    stripe: Color32,
    card: Color32,
    field: Color32,
    text: Color32,
    weak: Color32,
    strong: Color32,
    card_cap: Color32,
    sep: Color32,
    check_line: Color32,
    w_bg: Color32,
    w_fg: Color32,
    h_bg: Color32,
    h_fg: Color32,
    h_line: Color32,
    a_bg: Color32,
    a_fg: Color32,
    a_line: Color32,
    d_bg: Color32,
    d_fg: Color32,
    sel_bg: Color32,
    sel_fg: Color32,
    focus: Color32,
    link: Color32,
    edit: Color32,
    differs: Color32,
    differs_mark: Color32,
    ok: Color32,
    bad: Color32,
    caution: Color32,
    note: Color32,
    unnamed: Color32,
    file_b: Color32,
    file_base: Color32,
    camera: Color32,
    focus_tile: Color32,
    focus_tile_fg: Color32,
    focus_tile_cap: Color32,
    focus_name: Color32,
    main_mark: Color32,
    proof_na: Color32,
    banner_bg: Color32,
    banner_fg: Color32,
    modes: Color32,
    blocked: Color32,
    um_warn: Color32,
    cmp_edited: Color32,
    cmp_cursor: Color32,
    cmp_map: Color32,
    ex_you: Color32,
}

const fn from_spec(s: PaletteSpec) -> ThemePalette {
    ThemePalette {
        dark: s.dark,
        high_contrast: s.high_contrast,
        panel: s.panel,
        stripe: s.stripe,
        card: s.card,
        field: s.field,
        text: s.text,
        weak: s.weak,
        strong: s.strong,
        card_cap: s.card_cap,
        sep: s.sep,
        check_line: s.check_line,
        win_line: s.sep,
        w_bg: s.w_bg,
        w_fg: s.w_fg,
        h_bg: s.h_bg,
        h_fg: s.h_fg,
        h_line: s.h_line,
        a_bg: s.a_bg,
        a_fg: s.a_fg,
        a_line: s.a_line,
        d_bg: s.d_bg,
        d_fg: s.d_fg,
        sel_bg: s.sel_bg,
        sel_fg: s.sel_fg,
        focus: s.focus,
        link: s.link,
        edit: s.edit,
        differs: s.differs,
        differs_mark: s.differs_mark,
        differs_ink: s.unnamed,
        ok: s.ok,
        bad: s.bad,
        caution: s.caution,
        note: s.note,
        unnamed: s.unnamed,
        file_b: s.file_b,
        file_base: s.file_base,
        camera: s.camera,
        focus_tile: s.focus_tile,
        focus_tile_fg: s.focus_tile_fg,
        focus_tile_cap: s.focus_tile_cap,
        focus_name: s.focus_name,
        main_mark: s.main_mark,
        proof_na: s.proof_na,
        banner_bg: s.banner_bg,
        banner_fg: s.banner_fg,
        modes: s.modes,
        blocked: s.blocked,
        um_warn: s.um_warn,
        cmp_edited: s.cmp_edited,
        cmp_cursor: s.cmp_cursor,
        cmp_map: s.cmp_map,
        ex_you: s.ex_you,
    }
}

const CLASSIC_DARK: ThemePalette = from_spec(PaletteSpec {
    dark: true,
    high_contrast: false,
    panel: rgb(27, 27, 27),
    stripe: rgb(32, 32, 32),
    card: rgb(38, 38, 42),
    field: rgb(10, 10, 10),
    text: rgb(175, 180, 190),
    weak: rgb(142, 145, 152),
    strong: rgb(255, 255, 255),
    card_cap: rgb(160, 160, 170),
    sep: rgb(60, 60, 60),
    check_line: rgb(140, 140, 140),
    w_bg: rgb(60, 60, 60),
    w_fg: rgb(195, 195, 195),
    h_bg: rgb(70, 70, 70),
    h_fg: rgb(240, 240, 240),
    h_line: rgb(150, 150, 150),
    a_bg: rgb(55, 55, 55),
    a_fg: rgb(255, 255, 255),
    a_line: rgb(255, 255, 255),
    d_bg: rgb(43, 43, 43),
    d_fg: rgb(147, 147, 147),
    sel_bg: rgb(170, 60, 20),
    sel_fg: rgb(255, 255, 255),
    focus: rgb(242, 118, 46),
    link: rgb(90, 170, 255),
    edit: rgb(255, 165, 0),
    differs: rgb(74, 52, 16),
    differs_mark: rgb(190, 130, 40),
    ok: rgb(90, 190, 110),
    bad: rgb(240, 110, 100),
    caution: rgb(235, 160, 60),
    note: rgb(120, 175, 230),
    unnamed: rgb(230, 190, 90),
    file_b: rgb(173, 216, 230),
    file_base: rgb(190, 170, 230),
    camera: rgb(120, 180, 255),
    focus_tile: rgb(170, 60, 20),
    focus_tile_fg: rgb(255, 255, 255),
    focus_tile_cap: rgb(245, 220, 206),
    focus_name: rgb(255, 140, 60),
    main_mark: rgb(230, 230, 235),
    proof_na: rgb(140, 160, 200),
    banner_bg: rgb(140, 42, 31),
    banner_fg: rgb(255, 255, 255),
    modes: rgb(170, 190, 220),
    blocked: rgb(200, 180, 120),
    um_warn: rgb(230, 120, 80),
    cmp_edited: rgb(88, 48, 4),
    cmp_cursor: rgb(255, 140, 60),
    cmp_map: rgb(38, 38, 38),
    ex_you: rgb(235, 235, 235),
});

const CLASSIC_LIGHT: ThemePalette = from_spec(PaletteSpec {
    dark: false,
    high_contrast: false,
    panel: rgb(248, 248, 248),
    stripe: rgb(253, 253, 253),
    card: rgb(235, 235, 240),
    field: rgb(255, 255, 255),
    text: rgb(72, 77, 86),
    weak: rgb(95, 98, 105),
    strong: rgb(0, 0, 0),
    card_cap: rgb(90, 90, 100),
    sep: rgb(190, 190, 190),
    check_line: rgb(118, 118, 118),
    w_bg: rgb(230, 230, 230),
    w_fg: rgb(52, 52, 52),
    h_bg: rgb(220, 220, 220),
    h_fg: rgb(0, 0, 0),
    h_line: rgb(105, 105, 105),
    a_bg: rgb(165, 165, 165),
    a_fg: rgb(0, 0, 0),
    a_line: rgb(0, 0, 0),
    d_bg: rgb(239, 239, 239),
    d_fg: rgb(105, 105, 105),
    sel_bg: rgb(255, 206, 176),
    sel_fg: rgb(122, 36, 8),
    focus: rgb(176, 56, 18),
    link: rgb(0, 98, 173),
    edit: rgb(150, 87, 0),
    differs: rgb(245, 230, 200),
    differs_mark: rgb(175, 108, 18),
    ok: rgb(36, 110, 50),
    bad: rgb(176, 40, 32),
    caution: rgb(142, 86, 18),
    note: rgb(42, 92, 152),
    unnamed: rgb(122, 90, 10),
    file_b: rgb(32, 102, 128),
    file_base: rgb(102, 72, 168),
    camera: rgb(28, 96, 170),
    focus_tile: rgb(170, 60, 20),
    focus_tile_fg: rgb(255, 255, 255),
    focus_tile_cap: rgb(248, 226, 214),
    focus_name: rgb(160, 66, 22),
    main_mark: rgb(200, 200, 208),
    proof_na: rgb(70, 95, 142),
    banner_bg: rgb(176, 42, 32),
    banner_fg: rgb(255, 255, 255),
    modes: rgb(70, 94, 140),
    blocked: rgb(112, 92, 36),
    um_warn: rgb(165, 64, 26),
    cmp_edited: rgb(247, 219, 182),
    cmp_cursor: rgb(160, 66, 22),
    cmp_map: rgb(230, 230, 230),
    ex_you: rgb(56, 56, 56),
});

const GITHUB_DARK: ThemePalette = from_spec(PaletteSpec {
    dark: true,
    high_contrast: false,
    panel: rgb(13, 17, 23),
    stripe: rgb(17, 22, 29),
    card: rgb(22, 27, 34),
    field: rgb(6, 9, 13),
    text: rgb(201, 209, 217),
    weak: rgb(145, 154, 165),
    strong: rgb(248, 250, 252),
    card_cap: rgb(156, 166, 178),
    sep: rgb(48, 54, 61),
    check_line: rgb(139, 148, 158),
    w_bg: rgb(33, 38, 45),
    w_fg: rgb(201, 209, 217),
    h_bg: rgb(48, 54, 61),
    h_fg: rgb(248, 250, 252),
    h_line: rgb(158, 167, 177),
    a_bg: rgb(38, 44, 52),
    a_fg: rgb(255, 255, 255),
    a_line: rgb(242, 122, 52),
    d_bg: rgb(24, 29, 36),
    d_fg: rgb(142, 150, 160),
    sel_bg: rgb(158, 58, 24),
    sel_fg: rgb(255, 255, 255),
    focus: rgb(242, 122, 52),
    link: rgb(88, 166, 255),
    edit: rgb(240, 156, 48),
    differs: rgb(64, 48, 18),
    differs_mark: rgb(210, 148, 52),
    ok: rgb(63, 185, 80),
    bad: rgb(248, 108, 98),
    caution: rgb(210, 153, 34),
    note: rgb(121, 192, 255),
    unnamed: rgb(227, 179, 65),
    file_b: rgb(165, 214, 255),
    file_base: rgb(210, 168, 255),
    camera: rgb(88, 166, 255),
    focus_tile: rgb(158, 58, 24),
    focus_tile_fg: rgb(255, 255, 255),
    focus_tile_cap: rgb(248, 224, 210),
    focus_name: rgb(255, 162, 86),
    main_mark: rgb(215, 222, 230),
    proof_na: rgb(146, 174, 216),
    banner_bg: rgb(164, 38, 44),
    banner_fg: rgb(255, 255, 255),
    modes: rgb(165, 196, 235),
    blocked: rgb(218, 188, 114),
    um_warn: rgb(244, 134, 92),
    cmp_edited: rgb(78, 44, 10),
    cmp_cursor: rgb(255, 162, 86),
    cmp_map: rgb(28, 33, 40),
    ex_you: rgb(230, 237, 243),
});

const ONE_DARK: ThemePalette = from_spec(PaletteSpec {
    dark: true,
    high_contrast: false,
    panel: rgb(40, 44, 52),
    stripe: rgb(45, 50, 59),
    card: rgb(51, 56, 67),
    field: rgb(30, 34, 40),
    text: rgb(196, 203, 215),
    weak: rgb(162, 169, 182),
    strong: rgb(242, 246, 252),
    card_cap: rgb(171, 178, 191),
    sep: rgb(66, 72, 84),
    check_line: rgb(150, 158, 172),
    w_bg: rgb(58, 64, 76),
    w_fg: rgb(206, 212, 224),
    h_bg: rgb(72, 79, 94),
    h_fg: rgb(246, 249, 255),
    h_line: rgb(166, 176, 194),
    a_bg: rgb(50, 56, 66),
    a_fg: rgb(255, 255, 255),
    a_line: rgb(242, 132, 68),
    d_bg: rgb(46, 50, 60),
    d_fg: rgb(156, 163, 175),
    sel_bg: rgb(168, 66, 36),
    sel_fg: rgb(255, 255, 255),
    focus: rgb(242, 132, 68),
    link: rgb(97, 175, 239),
    edit: rgb(229, 172, 92),
    differs: rgb(74, 58, 32),
    differs_mark: rgb(208, 154, 74),
    ok: rgb(152, 195, 121),
    bad: rgb(242, 134, 142),
    caution: rgb(229, 192, 123),
    note: rgb(120, 194, 242),
    unnamed: rgb(229, 192, 123),
    file_b: rgb(146, 208, 224),
    file_base: rgb(206, 146, 230),
    camera: rgb(110, 185, 246),
    focus_tile: rgb(168, 66, 36),
    focus_tile_fg: rgb(255, 255, 255),
    focus_tile_cap: rgb(248, 226, 216),
    focus_name: rgb(238, 154, 96),
    main_mark: rgb(220, 226, 236),
    proof_na: rgb(158, 180, 218),
    banner_bg: rgb(158, 46, 52),
    banner_fg: rgb(255, 255, 255),
    modes: rgb(174, 200, 235),
    blocked: rgb(220, 190, 126),
    um_warn: rgb(238, 142, 114),
    cmp_edited: rgb(88, 56, 22),
    cmp_cursor: rgb(238, 154, 96),
    cmp_map: rgb(47, 52, 62),
    ex_you: rgb(230, 235, 242),
});

const DRACULA: ThemePalette = from_spec(PaletteSpec {
    dark: true,
    high_contrast: false,
    panel: rgb(40, 42, 54),
    stripe: rgb(46, 49, 63),
    card: rgb(54, 57, 74),
    field: rgb(28, 30, 40),
    text: rgb(226, 228, 236),
    weak: rgb(168, 176, 206),
    strong: rgb(248, 248, 242),
    card_cap: rgb(180, 188, 218),
    sep: rgb(72, 76, 98),
    check_line: rgb(156, 164, 198),
    w_bg: rgb(62, 66, 86),
    w_fg: rgb(232, 234, 242),
    h_bg: rgb(78, 84, 108),
    h_fg: rgb(255, 255, 255),
    h_line: rgb(180, 188, 218),
    a_bg: rgb(52, 56, 74),
    a_fg: rgb(255, 255, 255),
    a_line: rgb(244, 128, 60),
    d_bg: rgb(48, 50, 64),
    d_fg: rgb(162, 170, 196),
    sel_bg: rgb(164, 58, 28),
    sel_fg: rgb(255, 255, 255),
    focus: rgb(244, 128, 60),
    link: rgb(139, 233, 253),
    edit: rgb(255, 184, 108),
    differs: rgb(74, 56, 36),
    differs_mark: rgb(228, 162, 86),
    ok: rgb(80, 250, 123),
    bad: rgb(255, 122, 136),
    caution: rgb(241, 250, 140),
    note: rgb(139, 233, 253),
    unnamed: rgb(241, 250, 140),
    file_b: rgb(139, 233, 253),
    file_base: rgb(189, 147, 249),
    camera: rgb(139, 233, 253),
    focus_tile: rgb(166, 54, 78),
    focus_tile_fg: rgb(255, 255, 255),
    focus_tile_cap: rgb(252, 224, 232),
    focus_name: rgb(255, 148, 206),
    main_mark: rgb(236, 238, 244),
    proof_na: rgb(172, 188, 236),
    banner_bg: rgb(170, 42, 66),
    banner_fg: rgb(255, 255, 255),
    modes: rgb(186, 206, 246),
    blocked: rgb(234, 214, 136),
    um_warn: rgb(255, 150, 132),
    cmp_edited: rgb(90, 56, 24),
    cmp_cursor: rgb(255, 148, 206),
    cmp_map: rgb(50, 53, 68),
    ex_you: rgb(240, 242, 248),
});

const NORD: ThemePalette = from_spec(PaletteSpec {
    dark: true,
    high_contrast: false,
    panel: rgb(46, 52, 64),
    stripe: rgb(52, 58, 71),
    card: rgb(59, 66, 82),
    field: rgb(36, 41, 51),
    text: rgb(224, 230, 240),
    weak: rgb(184, 194, 210),
    strong: rgb(248, 250, 252),
    card_cap: rgb(192, 202, 216),
    sep: rgb(76, 86, 106),
    check_line: rgb(166, 178, 198),
    w_bg: rgb(67, 76, 94),
    w_fg: rgb(229, 233, 240),
    h_bg: rgb(76, 86, 106),
    h_fg: rgb(255, 255, 255),
    h_line: rgb(172, 182, 198),
    a_bg: rgb(56, 64, 80),
    a_fg: rgb(255, 255, 255),
    a_line: rgb(240, 138, 80),
    d_bg: rgb(54, 60, 74),
    d_fg: rgb(172, 182, 198),
    sel_bg: rgb(156, 68, 48),
    sel_fg: rgb(255, 255, 255),
    focus: rgb(240, 138, 80),
    link: rgb(136, 192, 208),
    edit: rgb(238, 178, 108),
    differs: rgb(78, 66, 40),
    differs_mark: rgb(222, 168, 92),
    ok: rgb(163, 208, 146),
    bad: rgb(246, 154, 158),
    caution: rgb(235, 203, 139),
    note: rgb(143, 198, 224),
    unnamed: rgb(235, 203, 139),
    file_b: rgb(152, 212, 224),
    file_base: rgb(206, 172, 214),
    camera: rgb(148, 200, 238),
    focus_tile: rgb(156, 68, 48),
    focus_tile_fg: rgb(255, 255, 255),
    focus_tile_cap: rgb(246, 226, 220),
    focus_name: rgb(236, 166, 122),
    main_mark: rgb(229, 233, 240),
    proof_na: rgb(168, 196, 226),
    banner_bg: rgb(154, 58, 64),
    banner_fg: rgb(255, 255, 255),
    modes: rgb(184, 210, 238),
    blocked: rgb(230, 204, 146),
    um_warn: rgb(238, 156, 130),
    cmp_edited: rgb(88, 60, 32),
    cmp_cursor: rgb(236, 166, 122),
    cmp_map: rgb(54, 61, 76),
    ex_you: rgb(236, 239, 244),
});

const TOKYO_NIGHT: ThemePalette = from_spec(PaletteSpec {
    dark: true,
    high_contrast: false,
    panel: rgb(26, 27, 38),
    stripe: rgb(31, 33, 46),
    card: rgb(36, 40, 59),
    field: rgb(18, 19, 28),
    text: rgb(192, 202, 245),
    weak: rgb(152, 164, 206),
    strong: rgb(244, 246, 255),
    card_cap: rgb(164, 176, 216),
    sep: rgb(59, 66, 97),
    check_line: rgb(144, 156, 198),
    w_bg: rgb(41, 46, 66),
    w_fg: rgb(192, 202, 245),
    h_bg: rgb(56, 62, 89),
    h_fg: rgb(246, 248, 255),
    h_line: rgb(164, 176, 216),
    a_bg: rgb(46, 52, 74),
    a_fg: rgb(255, 255, 255),
    a_line: rgb(242, 126, 58),
    d_bg: rgb(32, 35, 50),
    d_fg: rgb(144, 154, 192),
    sel_bg: rgb(164, 62, 34),
    sel_fg: rgb(255, 255, 255),
    focus: rgb(242, 126, 58),
    link: rgb(122, 162, 247),
    edit: rgb(255, 166, 96),
    differs: rgb(72, 56, 30),
    differs_mark: rgb(224, 175, 104),
    ok: rgb(158, 206, 106),
    bad: rgb(247, 118, 142),
    caution: rgb(224, 175, 104),
    note: rgb(125, 207, 255),
    unnamed: rgb(224, 175, 104),
    file_b: rgb(138, 212, 245),
    file_base: rgb(187, 154, 247),
    camera: rgb(122, 162, 247),
    focus_tile: rgb(164, 62, 34),
    focus_tile_fg: rgb(255, 255, 255),
    focus_tile_cap: rgb(250, 224, 214),
    focus_name: rgb(255, 158, 100),
    main_mark: rgb(220, 228, 250),
    proof_na: rgb(158, 182, 232),
    banner_bg: rgb(168, 42, 64),
    banner_fg: rgb(255, 255, 255),
    modes: rgb(176, 202, 248),
    blocked: rgb(224, 192, 124),
    um_warn: rgb(255, 148, 118),
    cmp_edited: rgb(88, 52, 20),
    cmp_cursor: rgb(255, 158, 100),
    cmp_map: rgb(32, 35, 52),
    ex_you: rgb(224, 232, 252),
});

const CATPPUCCIN_MOCHA: ThemePalette = from_spec(PaletteSpec {
    dark: true,
    high_contrast: false,
    panel: rgb(30, 30, 46),
    stripe: rgb(36, 36, 54),
    card: rgb(49, 50, 68),
    field: rgb(17, 17, 27),
    text: rgb(205, 214, 244),
    weak: rgb(166, 173, 200),
    strong: rgb(245, 247, 255),
    card_cap: rgb(176, 184, 214),
    sep: rgb(69, 71, 90),
    check_line: rgb(154, 160, 188),
    w_bg: rgb(58, 60, 80),
    w_fg: rgb(205, 214, 244),
    h_bg: rgb(69, 71, 90),
    h_fg: rgb(248, 250, 255),
    h_line: rgb(176, 184, 214),
    a_bg: rgb(49, 50, 68),
    a_fg: rgb(255, 255, 255),
    a_line: rgb(244, 132, 68),
    d_bg: rgb(38, 40, 56),
    d_fg: rgb(154, 162, 188),
    sel_bg: rgb(166, 62, 36),
    sel_fg: rgb(255, 255, 255),
    focus: rgb(244, 132, 68),
    link: rgb(137, 180, 250),
    edit: rgb(250, 179, 135),
    differs: rgb(78, 62, 38),
    differs_mark: rgb(249, 204, 132),
    ok: rgb(166, 227, 161),
    bad: rgb(243, 139, 168),
    caution: rgb(249, 226, 175),
    note: rgb(137, 220, 235),
    unnamed: rgb(249, 226, 175),
    file_b: rgb(148, 226, 213),
    file_base: rgb(203, 166, 247),
    camera: rgb(137, 180, 250),
    focus_tile: rgb(168, 62, 46),
    focus_tile_fg: rgb(255, 255, 255),
    focus_tile_cap: rgb(252, 226, 220),
    focus_name: rgb(250, 179, 135),
    main_mark: rgb(224, 230, 248),
    proof_na: rgb(168, 192, 236),
    banner_bg: rgb(168, 46, 72),
    banner_fg: rgb(255, 255, 255),
    modes: rgb(180, 208, 248),
    blocked: rgb(236, 212, 152),
    um_warn: rgb(248, 158, 132),
    cmp_edited: rgb(92, 58, 32),
    cmp_cursor: rgb(250, 179, 135),
    cmp_map: rgb(42, 43, 60),
    ex_you: rgb(228, 234, 250),
});

const GRUVBOX_DARK: ThemePalette = from_spec(PaletteSpec {
    dark: true,
    high_contrast: false,
    panel: rgb(40, 40, 40),
    stripe: rgb(46, 44, 42),
    card: rgb(58, 54, 52),
    field: rgb(28, 30, 31),
    text: rgb(235, 219, 178),
    weak: rgb(189, 174, 147),
    strong: rgb(251, 241, 199),
    card_cap: rgb(198, 184, 156),
    sep: rgb(80, 73, 69),
    check_line: rgb(168, 153, 132),
    w_bg: rgb(66, 62, 58),
    w_fg: rgb(235, 219, 178),
    h_bg: rgb(84, 77, 72),
    h_fg: rgb(251, 241, 199),
    h_line: rgb(250, 189, 47),
    a_bg: rgb(56, 52, 48),
    a_fg: rgb(255, 248, 224),
    a_line: rgb(250, 189, 47),
    d_bg: rgb(50, 48, 46),
    d_fg: rgb(174, 160, 136),
    sel_bg: rgb(164, 56, 24),
    sel_fg: rgb(255, 250, 238),
    focus: rgb(246, 128, 50),
    link: rgb(142, 178, 164),
    edit: rgb(254, 150, 44),
    differs: rgb(80, 62, 26),
    differs_mark: rgb(232, 168, 42),
    ok: rgb(184, 187, 38),
    bad: rgb(252, 126, 110),
    caution: rgb(250, 189, 47),
    note: rgb(142, 192, 164),
    unnamed: rgb(250, 189, 47),
    file_b: rgb(142, 192, 164),
    file_base: rgb(218, 144, 166),
    camera: rgb(142, 188, 180),
    focus_tile: rgb(164, 56, 24),
    focus_tile_fg: rgb(255, 250, 238),
    focus_tile_cap: rgb(250, 224, 206),
    focus_name: rgb(254, 148, 66),
    main_mark: rgb(235, 219, 178),
    proof_na: rgb(164, 192, 184),
    banner_bg: rgb(164, 42, 32),
    banner_fg: rgb(255, 250, 238),
    modes: rgb(174, 198, 192),
    blocked: rgb(232, 194, 118),
    um_warn: rgb(250, 144, 96),
    cmp_edited: rgb(92, 54, 14),
    cmp_cursor: rgb(254, 148, 66),
    cmp_map: rgb(52, 48, 45),
    ex_you: rgb(242, 228, 192),
});

const SOLARIZED_DARK: ThemePalette = from_spec(PaletteSpec {
    dark: true,
    high_contrast: false,
    panel: rgb(0, 43, 54),
    stripe: rgb(4, 49, 61),
    card: rgb(7, 54, 66),
    field: rgb(0, 32, 41),
    text: rgb(206, 218, 216),
    weak: rgb(156, 174, 176),
    strong: rgb(253, 246, 227),
    card_cap: rgb(166, 184, 186),
    sep: rgb(32, 82, 94),
    check_line: rgb(138, 162, 168),
    w_bg: rgb(14, 68, 82),
    w_fg: rgb(218, 228, 226),
    h_bg: rgb(22, 82, 98),
    h_fg: rgb(253, 246, 227),
    h_line: rgb(147, 176, 182),
    a_bg: rgb(8, 58, 70),
    a_fg: rgb(253, 246, 227),
    a_line: rgb(244, 126, 54),
    d_bg: rgb(6, 50, 62),
    d_fg: rgb(148, 166, 170),
    sel_bg: rgb(166, 62, 32),
    sel_fg: rgb(253, 246, 227),
    focus: rgb(244, 126, 54),
    link: rgb(78, 182, 238),
    edit: rgb(240, 162, 62),
    differs: rgb(44, 60, 24),
    differs_mark: rgb(212, 164, 52),
    ok: rgb(156, 194, 48),
    bad: rgb(250, 118, 114),
    caution: rgb(226, 178, 48),
    note: rgb(86, 200, 194),
    unnamed: rgb(226, 178, 48),
    file_b: rgb(104, 212, 206),
    file_base: rgb(186, 166, 236),
    camera: rgb(96, 188, 242),
    focus_tile: rgb(166, 62, 32),
    focus_tile_fg: rgb(253, 246, 227),
    focus_tile_cap: rgb(248, 224, 208),
    focus_name: rgb(246, 148, 86),
    main_mark: rgb(224, 232, 228),
    proof_na: rgb(144, 184, 216),
    banner_bg: rgb(168, 42, 40),
    banner_fg: rgb(253, 246, 227),
    modes: rgb(152, 196, 224),
    blocked: rgb(220, 192, 118),
    um_warn: rgb(246, 138, 98),
    cmp_edited: rgb(74, 56, 14),
    cmp_cursor: rgb(246, 148, 86),
    cmp_map: rgb(5, 51, 63),
    ex_you: rgb(238, 232, 213),
});

const MONOKAI: ThemePalette = from_spec(PaletteSpec {
    dark: true,
    high_contrast: false,
    panel: rgb(39, 40, 34),
    stripe: rgb(45, 46, 39),
    card: rgb(54, 55, 47),
    field: rgb(28, 29, 24),
    text: rgb(232, 232, 222),
    weak: rgb(174, 174, 158),
    strong: rgb(248, 248, 242),
    card_cap: rgb(186, 186, 170),
    sep: rgb(76, 78, 66),
    check_line: rgb(156, 158, 140),
    w_bg: rgb(62, 64, 54),
    w_fg: rgb(236, 236, 226),
    h_bg: rgb(78, 80, 68),
    h_fg: rgb(255, 255, 250),
    h_line: rgb(166, 226, 46),
    a_bg: rgb(50, 52, 44),
    a_fg: rgb(255, 255, 255),
    a_line: rgb(166, 226, 46),
    d_bg: rgb(48, 49, 42),
    d_fg: rgb(166, 166, 150),
    sel_bg: rgb(168, 56, 36),
    sel_fg: rgb(255, 255, 255),
    focus: rgb(246, 126, 54),
    link: rgb(102, 217, 239),
    edit: rgb(253, 151, 31),
    differs: rgb(76, 60, 24),
    differs_mark: rgb(230, 219, 116),
    ok: rgb(166, 226, 46),
    bad: rgb(252, 124, 158),
    caution: rgb(230, 219, 116),
    note: rgb(102, 217, 239),
    unnamed: rgb(230, 219, 116),
    file_b: rgb(120, 224, 242),
    file_base: rgb(190, 152, 255),
    camera: rgb(102, 217, 239),
    focus_tile: rgb(168, 56, 36),
    focus_tile_fg: rgb(255, 255, 255),
    focus_tile_cap: rgb(250, 224, 214),
    focus_name: rgb(253, 151, 56),
    main_mark: rgb(236, 236, 226),
    proof_na: rgb(162, 198, 222),
    banner_bg: rgb(166, 38, 68),
    banner_fg: rgb(255, 255, 255),
    modes: rgb(176, 208, 226),
    blocked: rgb(230, 204, 126),
    um_warn: rgb(253, 142, 92),
    cmp_edited: rgb(90, 54, 14),
    cmp_cursor: rgb(253, 151, 56),
    cmp_map: rgb(48, 49, 42),
    ex_you: rgb(244, 244, 236),
});

const GITHUB_LIGHT: ThemePalette = from_spec(PaletteSpec {
    dark: false,
    high_contrast: false,
    panel: rgb(255, 255, 255),
    stripe: rgb(246, 248, 250),
    card: rgb(239, 242, 245),
    field: rgb(246, 248, 250),
    text: rgb(36, 41, 47),
    weak: rgb(87, 96, 106),
    strong: rgb(10, 14, 20),
    card_cap: rgb(87, 96, 106),
    sep: rgb(208, 215, 222),
    check_line: rgb(110, 119, 129),
    w_bg: rgb(243, 244, 246),
    w_fg: rgb(36, 41, 47),
    h_bg: rgb(230, 234, 239),
    h_fg: rgb(10, 14, 20),
    h_line: rgb(110, 119, 129),
    a_bg: rgb(212, 218, 226),
    a_fg: rgb(10, 14, 20),
    a_line: rgb(172, 52, 16),
    d_bg: rgb(240, 242, 245),
    d_fg: rgb(96, 104, 114),
    sel_bg: rgb(255, 206, 176),
    sel_fg: rgb(116, 32, 6),
    focus: rgb(172, 52, 16),
    link: rgb(9, 105, 218),
    edit: rgb(162, 82, 0),
    differs: rgb(252, 240, 208),
    differs_mark: rgb(172, 106, 14),
    ok: rgb(26, 122, 55),
    bad: rgb(196, 32, 44),
    caution: rgb(144, 88, 12),
    note: rgb(14, 96, 186),
    unnamed: rgb(124, 90, 8),
    file_b: rgb(18, 104, 134),
    file_base: rgb(116, 68, 192),
    camera: rgb(9, 105, 218),
    focus_tile: rgb(168, 58, 22),
    focus_tile_fg: rgb(255, 255, 255),
    focus_tile_cap: rgb(248, 228, 216),
    focus_name: rgb(162, 62, 22),
    main_mark: rgb(208, 214, 222),
    proof_na: rgb(68, 94, 144),
    banner_bg: rgb(196, 32, 44),
    banner_fg: rgb(255, 255, 255),
    modes: rgb(56, 86, 136),
    blocked: rgb(110, 90, 34),
    um_warn: rgb(166, 62, 26),
    cmp_edited: rgb(252, 228, 188),
    cmp_cursor: rgb(162, 62, 22),
    cmp_map: rgb(234, 238, 242),
    ex_you: rgb(36, 41, 47),
});

const SOLARIZED_LIGHT: ThemePalette = from_spec(PaletteSpec {
    dark: false,
    high_contrast: false,
    panel: rgb(253, 246, 227),
    stripe: rgb(247, 240, 221),
    card: rgb(238, 232, 213),
    field: rgb(255, 252, 242),
    text: rgb(42, 60, 68),
    weak: rgb(68, 88, 96),
    strong: rgb(0, 43, 54),
    card_cap: rgb(68, 88, 96),
    sep: rgb(202, 194, 174),
    check_line: rgb(96, 114, 118),
    w_bg: rgb(232, 225, 204),
    w_fg: rgb(32, 50, 58),
    h_bg: rgb(222, 214, 192),
    h_fg: rgb(0, 43, 54),
    h_line: rgb(96, 114, 118),
    a_bg: rgb(204, 196, 174),
    a_fg: rgb(0, 43, 54),
    a_line: rgb(0, 43, 54),
    d_bg: rgb(238, 232, 213),
    d_fg: rgb(88, 106, 112),
    sel_bg: rgb(248, 196, 158),
    sel_fg: rgb(104, 26, 4),
    focus: rgb(168, 52, 14),
    link: rgb(22, 102, 160),
    edit: rgb(158, 68, 12),
    differs: rgb(245, 228, 192),
    differs_mark: rgb(162, 104, 10),
    ok: rgb(66, 106, 0),
    bad: rgb(184, 34, 32),
    caution: rgb(138, 92, 0),
    note: rgb(20, 106, 110),
    unnamed: rgb(122, 86, 0),
    file_b: rgb(20, 108, 104),
    file_base: rgb(94, 72, 158),
    camera: rgb(22, 102, 160),
    focus_tile: rgb(164, 56, 20),
    focus_tile_fg: rgb(253, 246, 227),
    focus_tile_cap: rgb(248, 226, 212),
    focus_name: rgb(158, 62, 18),
    main_mark: rgb(208, 200, 180),
    proof_na: rgb(62, 88, 134),
    banner_bg: rgb(184, 34, 32),
    banner_fg: rgb(253, 246, 227),
    modes: rgb(54, 86, 128),
    blocked: rgb(108, 88, 30),
    um_warn: rgb(162, 58, 22),
    cmp_edited: rgb(244, 216, 174),
    cmp_cursor: rgb(158, 62, 18),
    cmp_map: rgb(232, 226, 206),
    ex_you: rgb(42, 60, 68),
});

const CATPPUCCIN_LATTE: ThemePalette = from_spec(PaletteSpec {
    dark: false,
    high_contrast: false,
    panel: rgb(239, 241, 245),
    stripe: rgb(244, 246, 249),
    card: rgb(228, 232, 239),
    field: rgb(252, 253, 255),
    text: rgb(64, 68, 92),
    weak: rgb(88, 92, 114),
    strong: rgb(28, 30, 46),
    card_cap: rgb(88, 92, 114),
    sep: rgb(188, 192, 204),
    check_line: rgb(102, 108, 126),
    w_bg: rgb(220, 224, 232),
    w_fg: rgb(54, 58, 82),
    h_bg: rgb(204, 208, 218),
    h_fg: rgb(28, 30, 46),
    h_line: rgb(102, 108, 126),
    a_bg: rgb(172, 176, 190),
    a_fg: rgb(20, 22, 36),
    a_line: rgb(172, 50, 14),
    d_bg: rgb(228, 231, 238),
    d_fg: rgb(94, 98, 118),
    sel_bg: rgb(255, 202, 168),
    sel_fg: rgb(112, 30, 6),
    focus: rgb(172, 50, 14),
    link: rgb(24, 84, 198),
    edit: rgb(164, 72, 8),
    differs: rgb(244, 228, 198),
    differs_mark: rgb(166, 100, 14),
    ok: rgb(42, 116, 30),
    bad: rgb(186, 20, 56),
    caution: rgb(146, 88, 12),
    note: rgb(16, 104, 134),
    unnamed: rgb(126, 90, 10),
    file_b: rgb(16, 106, 112),
    file_base: rgb(112, 46, 196),
    camera: rgb(24, 84, 198),
    focus_tile: rgb(168, 56, 30),
    focus_tile_fg: rgb(255, 255, 255),
    focus_tile_cap: rgb(248, 226, 218),
    focus_name: rgb(164, 60, 20),
    main_mark: rgb(198, 202, 214),
    proof_na: rgb(66, 90, 148),
    banner_bg: rgb(186, 20, 56),
    banner_fg: rgb(255, 255, 255),
    modes: rgb(60, 86, 142),
    blocked: rgb(108, 88, 34),
    um_warn: rgb(164, 58, 28),
    cmp_edited: rgb(246, 216, 180),
    cmp_cursor: rgb(164, 60, 20),
    cmp_map: rgb(220, 224, 232),
    ex_you: rgb(56, 60, 82),
});

const GRUVBOX_LIGHT: ThemePalette = from_spec(PaletteSpec {
    dark: false,
    high_contrast: false,
    panel: rgb(251, 241, 199),
    stripe: rgb(244, 233, 190),
    card: rgb(235, 219, 178),
    field: rgb(254, 248, 224),
    text: rgb(60, 56, 54),
    weak: rgb(92, 84, 78),
    strong: rgb(29, 32, 33),
    card_cap: rgb(92, 84, 78),
    sep: rgb(189, 174, 147),
    check_line: rgb(104, 94, 84),
    w_bg: rgb(228, 212, 168),
    w_fg: rgb(50, 46, 44),
    h_bg: rgb(213, 196, 152),
    h_fg: rgb(29, 32, 33),
    h_line: rgb(124, 76, 18),
    a_bg: rgb(189, 174, 138),
    a_fg: rgb(29, 32, 33),
    a_line: rgb(29, 32, 33),
    d_bg: rgb(235, 220, 178),
    d_fg: rgb(98, 90, 82),
    sel_bg: rgb(246, 188, 146),
    sel_fg: rgb(100, 24, 4),
    focus: rgb(162, 46, 12),
    link: rgb(7, 102, 120),
    edit: rgb(156, 58, 4),
    differs: rgb(242, 220, 172),
    differs_mark: rgb(156, 98, 12),
    ok: rgb(92, 102, 14),
    bad: rgb(166, 16, 18),
    caution: rgb(126, 78, 6),
    note: rgb(18, 98, 114),
    unnamed: rgb(120, 82, 8),
    file_b: rgb(42, 106, 72),
    file_base: rgb(126, 44, 88),
    camera: rgb(7, 102, 120),
    focus_tile: rgb(162, 52, 16),
    focus_tile_fg: rgb(254, 248, 228),
    focus_tile_cap: rgb(248, 224, 204),
    focus_name: rgb(156, 54, 14),
    main_mark: rgb(206, 192, 156),
    proof_na: rgb(64, 88, 124),
    banner_bg: rgb(166, 16, 18),
    banner_fg: rgb(254, 248, 228),
    modes: rgb(58, 84, 118),
    blocked: rgb(104, 84, 30),
    um_warn: rgb(156, 52, 20),
    cmp_edited: rgb(242, 206, 156),
    cmp_cursor: rgb(156, 54, 14),
    cmp_map: rgb(228, 212, 170),
    ex_you: rgb(54, 50, 48),
});

const HIGH_CONTRAST_DARK: ThemePalette = from_spec(PaletteSpec {
    dark: true,
    high_contrast: true,
    panel: rgb(0, 0, 0),
    stripe: rgb(14, 16, 20),
    card: rgb(22, 25, 32),
    field: rgb(8, 10, 14),
    text: rgb(244, 246, 250),
    weak: rgb(202, 208, 218),
    strong: rgb(255, 255, 255),
    card_cap: rgb(212, 218, 228),
    sep: rgb(118, 126, 140),
    check_line: rgb(216, 222, 232),
    w_bg: rgb(30, 34, 42),
    w_fg: rgb(248, 250, 252),
    h_bg: rgb(52, 58, 72),
    h_fg: rgb(255, 255, 255),
    h_line: rgb(255, 146, 72),
    a_bg: rgb(118, 34, 10),
    a_fg: rgb(255, 255, 255),
    a_line: rgb(255, 255, 255),
    d_bg: rgb(26, 28, 34),
    d_fg: rgb(196, 200, 208),
    sel_bg: rgb(146, 42, 12),
    sel_fg: rgb(255, 255, 255),
    focus: rgb(255, 146, 72),
    link: rgb(124, 210, 255),
    edit: rgb(255, 198, 74),
    differs: rgb(44, 32, 6),
    differs_mark: rgb(255, 208, 86),
    ok: rgb(118, 236, 142),
    bad: rgb(255, 142, 142),
    caution: rgb(255, 216, 96),
    note: rgb(138, 218, 255),
    unnamed: rgb(255, 216, 96),
    file_b: rgb(160, 234, 255),
    file_base: rgb(224, 188, 255),
    camera: rgb(136, 214, 255),
    focus_tile: rgb(146, 42, 12),
    focus_tile_fg: rgb(255, 255, 255),
    focus_tile_cap: rgb(255, 242, 234),
    focus_name: rgb(255, 186, 102),
    main_mark: rgb(248, 250, 255),
    proof_na: rgb(174, 206, 255),
    banner_bg: rgb(148, 20, 20),
    banner_fg: rgb(255, 255, 255),
    modes: rgb(186, 216, 255),
    blocked: rgb(248, 218, 134),
    um_warn: rgb(255, 168, 124),
    cmp_edited: rgb(52, 24, 0),
    cmp_cursor: rgb(255, 186, 102),
    cmp_map: rgb(18, 20, 26),
    ex_you: rgb(255, 255, 255),
});

const HIGH_CONTRAST_LIGHT: ThemePalette = from_spec(PaletteSpec {
    dark: false,
    high_contrast: true,
    panel: rgb(255, 255, 255),
    stripe: rgb(244, 246, 249),
    card: rgb(236, 239, 244),
    field: rgb(255, 255, 255),
    text: rgb(15, 23, 42),
    weak: rgb(42, 54, 72),
    strong: rgb(0, 0, 0),
    card_cap: rgb(42, 54, 72),
    sep: rgb(92, 102, 118),
    check_line: rgb(54, 62, 76),
    w_bg: rgb(232, 236, 242),
    w_fg: rgb(12, 18, 30),
    h_bg: rgb(208, 216, 228),
    h_fg: rgb(0, 0, 0),
    h_line: rgb(146, 42, 12),
    a_bg: rgb(242, 188, 156),
    a_fg: rgb(0, 0, 0),
    a_line: rgb(0, 0, 0),
    d_bg: rgb(234, 236, 240),
    d_fg: rgb(58, 66, 78),
    sel_bg: rgb(255, 214, 188),
    sel_fg: rgb(92, 22, 0),
    focus: rgb(146, 42, 12),
    link: rgb(0, 64, 148),
    edit: rgb(118, 52, 0),
    differs: rgb(255, 236, 186),
    differs_mark: rgb(128, 66, 0),
    ok: rgb(12, 86, 24),
    bad: rgb(146, 12, 20),
    caution: rgb(104, 56, 0),
    note: rgb(0, 66, 132),
    unnamed: rgb(92, 62, 0),
    file_b: rgb(0, 76, 102),
    file_base: rgb(74, 32, 146),
    camera: rgb(0, 68, 144),
    focus_tile: rgb(136, 38, 10),
    focus_tile_fg: rgb(255, 255, 255),
    focus_tile_cap: rgb(255, 240, 232),
    focus_name: rgb(126, 42, 10),
    main_mark: rgb(180, 186, 196),
    proof_na: rgb(32, 58, 114),
    banner_bg: rgb(146, 12, 20),
    banner_fg: rgb(255, 255, 255),
    modes: rgb(28, 56, 110),
    blocked: rgb(84, 62, 14),
    um_warn: rgb(128, 40, 12),
    cmp_edited: rgb(255, 236, 204),
    cmp_cursor: rgb(126, 42, 10),
    cmp_map: rgb(224, 228, 236),
    ex_you: rgb(12, 18, 30),
});

const fn palette_for_id(id: ThemeId) -> &'static ThemePalette {
    match id {
        ThemeId::Dark => &CLASSIC_DARK,
        ThemeId::Light => &CLASSIC_LIGHT,
        ThemeId::GitHubDark => &GITHUB_DARK,
        ThemeId::OneDark => &ONE_DARK,
        ThemeId::Dracula => &DRACULA,
        ThemeId::Nord => &NORD,
        ThemeId::TokyoNight => &TOKYO_NIGHT,
        ThemeId::CatppuccinMocha => &CATPPUCCIN_MOCHA,
        ThemeId::GruvboxDark => &GRUVBOX_DARK,
        ThemeId::SolarizedDark => &SOLARIZED_DARK,
        ThemeId::Monokai => &MONOKAI,
        ThemeId::GitHubLight => &GITHUB_LIGHT,
        ThemeId::SolarizedLight => &SOLARIZED_LIGHT,
        ThemeId::CatppuccinLatte => &CATPPUCCIN_LATTE,
        ThemeId::GruvboxLight => &GRUVBOX_LIGHT,
        ThemeId::HighContrastDark => &HIGH_CONTRAST_DARK,
        ThemeId::HighContrastLight => &HIGH_CONTRAST_LIGHT,
    }
}

/// Look up the active theme's `ThemePalette` from an `egui::Visuals`.
///
/// Matches `(panel_fill, dark_mode, extreme_bg_color)` because local scoped overrides
/// (such as row-hover `selection.bg_fill`) never alter panel or field fills.
pub fn palette_of(v: &Visuals) -> &'static ThemePalette {
    for id in ThemeId::ALL {
        let p = id.palette();
        if p.panel == v.panel_fill && p.dark == v.dark_mode && p.field == v.extreme_bg_color {
            return p;
        }
    }
    if v.dark_mode { &CLASSIC_DARK } else { &CLASSIC_LIGHT }
}

/// Active highlight / selection accent preference (`SonyOrange` default, `FollowTheme`, or `Custom`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HighlightSpec {
    #[default]
    SonyOrange,
    FollowTheme,
    Custom([u8; 3]),
}

/// Resolved selection and focus accent tokens derived from a theme palette and [`HighlightSpec`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccentTokens {
    pub sel_bg: Color32,
    pub sel_fg: Color32,
    pub focus: Color32,
    pub a_line: Color32,
    pub focus_tile: Color32,
    pub focus_tile_fg: Color32,
    pub focus_tile_cap: Color32,
    pub focus_name: Color32,
    pub cmp_cursor: Color32,
}

const fn accent(
    sel: (Color32, Color32),
    focus_pair: (Color32, Color32),
    tile: (Color32, Color32, Color32),
    names: (Color32, Color32),
) -> AccentTokens {
    AccentTokens {
        sel_bg: sel.0,
        sel_fg: sel.1,
        focus: focus_pair.0,
        a_line: focus_pair.1,
        focus_tile: tile.0,
        focus_tile_fg: tile.1,
        focus_tile_cap: tile.2,
        focus_name: names.0,
        cmp_cursor: names.1,
    }
}

/// Each theme's original native accent palette used when `HighlightSpec::FollowTheme` is active.
pub const fn native_accent_for(id: ThemeId) -> AccentTokens {
    match id {
        ThemeId::Dark => accent((rgb(0, 92, 128), rgb(192, 222, 255)), (rgb(90, 170, 255), rgb(255, 255, 255)), (rgb(0, 92, 128), rgb(255, 255, 255), rgb(206, 232, 252)), (rgb(120, 190, 255), rgb(230, 230, 230))),
        ThemeId::Light => accent((rgb(144, 209, 255), rgb(0, 62, 100)), (rgb(0, 98, 173), rgb(0, 0, 0)), (rgb(0, 92, 158), rgb(255, 255, 255), rgb(214, 236, 255)), (rgb(0, 82, 148), rgb(0, 0, 0))),
        ThemeId::GitHubDark => accent((rgb(19, 68, 122), rgb(210, 234, 255)), (rgb(88, 166, 255), rgb(88, 166, 255)), (rgb(19, 68, 122), rgb(255, 255, 255), rgb(210, 234, 255)), (rgb(110, 182, 255), rgb(240, 246, 252))),
        ThemeId::OneDark => accent((rgb(35, 84, 128), rgb(214, 234, 255)), (rgb(97, 175, 239), rgb(97, 175, 239)), (rgb(35, 84, 128), rgb(255, 255, 255), rgb(214, 234, 255)), (rgb(116, 190, 248), rgb(236, 240, 246))),
        ThemeId::Dracula => accent((rgb(82, 58, 134), rgb(242, 234, 255)), (rgb(189, 147, 249), rgb(189, 147, 249)), (rgb(82, 58, 134), rgb(255, 255, 255), rgb(242, 234, 255)), (rgb(206, 172, 255), rgb(248, 248, 242))),
        ThemeId::Nord => accent((rgb(52, 92, 126), rgb(232, 242, 252)), (rgb(136, 192, 208), rgb(136, 192, 208)), (rgb(52, 92, 126), rgb(255, 255, 255), rgb(232, 242, 252)), (rgb(156, 208, 224), rgb(236, 239, 244))),
        ThemeId::TokyoNight => accent((rgb(48, 72, 128), rgb(220, 232, 255)), (rgb(122, 162, 247), rgb(122, 162, 247)), (rgb(48, 72, 128), rgb(255, 255, 255), rgb(220, 232, 255)), (rgb(148, 184, 255), rgb(236, 240, 255))),
        ThemeId::CatppuccinMocha => accent((rgb(58, 76, 130), rgb(224, 236, 255)), (rgb(137, 180, 250), rgb(137, 180, 250)), (rgb(58, 76, 130), rgb(255, 255, 255), rgb(224, 236, 255)), (rgb(162, 198, 255), rgb(238, 242, 255))),
        ThemeId::GruvboxDark => accent((rgb(46, 86, 94), rgb(226, 244, 236)), (rgb(250, 189, 47), rgb(250, 189, 47)), (rgb(120, 82, 18), rgb(255, 250, 238), rgb(252, 234, 188)), (rgb(250, 196, 68), rgb(251, 241, 199))),
        ThemeId::SolarizedDark => accent((rgb(22, 90, 134), rgb(232, 246, 255)), (rgb(72, 178, 236), rgb(72, 178, 236)), (rgb(22, 90, 134), rgb(253, 246, 227), rgb(222, 242, 255)), (rgb(98, 196, 248), rgb(253, 246, 227))),
        ThemeId::Monokai => accent((rgb(73, 72, 62), rgb(248, 248, 242)), (rgb(102, 217, 239), rgb(166, 226, 46)), (rgb(44, 98, 114), rgb(255, 255, 255), rgb(216, 244, 252)), (rgb(124, 226, 246), rgb(248, 248, 242))),
        ThemeId::GitHubLight => accent((rgb(202, 228, 255), rgb(5, 62, 134)), (rgb(9, 105, 218), rgb(9, 105, 218)), (rgb(9, 105, 218), rgb(255, 255, 255), rgb(255, 255, 255)), (rgb(9, 86, 182), rgb(10, 14, 20))),
        ThemeId::SolarizedLight => accent((rgb(188, 218, 230), rgb(10, 62, 98)), (rgb(22, 102, 160), rgb(0, 43, 54)), (rgb(22, 98, 152), rgb(253, 246, 227), rgb(224, 240, 252)), (rgb(16, 86, 136), rgb(0, 43, 54))),
        ThemeId::CatppuccinLatte => accent((rgb(174, 204, 248), rgb(14, 56, 132)), (rgb(24, 84, 198), rgb(24, 84, 198)), (rgb(24, 84, 198), rgb(255, 255, 255), rgb(226, 236, 255)), (rgb(18, 70, 170), rgb(28, 30, 46))),
        ThemeId::GruvboxLight => accent((rgb(180, 210, 194), rgb(10, 72, 82)), (rgb(7, 102, 120), rgb(29, 32, 33)), (rgb(7, 94, 112), rgb(254, 248, 228), rgb(216, 240, 236)), (rgb(7, 88, 104), rgb(29, 32, 33))),
        ThemeId::HighContrastDark => accent((rgb(16, 78, 138), rgb(255, 255, 255)), (rgb(116, 208, 255), rgb(255, 255, 255)), (rgb(16, 78, 138), rgb(255, 255, 255), rgb(230, 244, 255)), (rgb(148, 222, 255), rgb(255, 255, 255))),
        ThemeId::HighContrastLight => accent((rgb(180, 216, 255), rgb(0, 36, 90)), (rgb(0, 64, 148), rgb(0, 0, 0)), (rgb(0, 56, 132), rgb(255, 255, 255), rgb(226, 240, 255)), (rgb(0, 52, 124), rgb(0, 0, 0))),
    }
}

/// Derive WCAG-compliant highlight tokens from a user-chosen sRGB color on `p`.
pub fn custom_accent_for(p: &ThemePalette, rgb_in: [u8; 3]) -> AccentTokens {
    let base = Color32::from_rgb(rgb_in[0], rgb_in[1], rgb_in[2]);
    let text_min = if p.high_contrast { 7.0 } else { 4.5 };
    let non_text_min = if p.high_contrast { 4.5 } else { 3.0 };
    let boxed_bg = mix(p.panel, p.text, if p.dark { 0.065 } else { 0.045 });
    let pull_focus = if p.dark { Color32::WHITE } else { Color32::BLACK };
    let mut focus = base;
    for step in 0..=24 {
        let cand = mix(base, pull_focus, (step as f32) / 24.0);
        if contrast(cand, p.panel) >= non_text_min
            && contrast(cand, p.card) >= non_text_min
            && contrast(cand, p.field) >= non_text_min
            && contrast(cand, p.a_bg) >= non_text_min
        {
            focus = cand;
            break;
        }
    }
    let (mut sel_bg, sel_fg) = if p.dark {
        let mut bg = mix(base, Color32::BLACK, 0.35);
        for step in 0..=16 {
            let cand = mix(base, Color32::BLACK, (0.35 + (step as f32) * 0.04).min(0.95));
            bg = cand;
            if contrast(Color32::WHITE, cand) >= text_min {
                break;
            }
        }
        (bg, contrast_ink(bg))
    } else {
        let mut bg = mix(base, Color32::WHITE, 0.60);
        for step in 0..=16 {
            let cand = mix(base, Color32::WHITE, (0.60 + (step as f32) * 0.025).min(0.95));
            bg = cand;
            if contrast(Color32::BLACK, cand) >= text_min {
                break;
            }
        }
        (bg, contrast_ink(bg))
    };
    if contrast(sel_fg, sel_bg) < text_min {
        sel_bg = if p.dark { mix(base, Color32::BLACK, 0.85) } else { mix(base, Color32::WHITE, 0.88) };
    }
    let mut focus_tile = mix(base, Color32::BLACK, 0.35);
    for step in 0..=16 {
        let cand = mix(base, Color32::BLACK, (0.35 + (step as f32) * 0.04).min(0.95));
        focus_tile = cand;
        if contrast(Color32::WHITE, cand) >= text_min {
            break;
        }
    }
    let focus_tile_fg = Color32::WHITE;
    let cap_cand = mix(Color32::WHITE, base, 0.12);
    let focus_tile_cap = if contrast(cap_cand, focus_tile) >= text_min { cap_cand } else { Color32::WHITE };
    let mut focus_name = base;
    for step in 0..=24 {
        let cand = mix(base, p.strong, (step as f32) / 24.0);
        if contrast(cand, p.panel) >= text_min
            && contrast(cand, p.stripe) >= text_min
            && contrast(cand, p.card) >= text_min
            && contrast(cand, boxed_bg) >= text_min
        {
            focus_name = cand;
            break;
        }
    }
    let a_line = if contrast(focus, p.a_bg) >= 3.0 { focus } else { p.a_fg };
    AccentTokens { sel_bg, sel_fg, focus, a_line, focus_tile, focus_tile_fg, focus_tile_cap, focus_name, cmp_cursor: focus_name }
}

/// Resolve highlight tokens for `(theme, spec)`.
pub fn accent_for(theme: ThemeId, spec: HighlightSpec) -> AccentTokens {
    let p = theme.palette();
    match spec {
        HighlightSpec::SonyOrange => accent((p.sel_bg, p.sel_fg), (p.focus, p.a_line), (p.focus_tile, p.focus_tile_fg, p.focus_tile_cap), (p.focus_name, p.cmp_cursor)),
        HighlightSpec::FollowTheme => native_accent_for(theme),
        HighlightSpec::Custom(rgb_in) => custom_accent_for(p, rgb_in),
    }
}

fn theme_id_of(v: &Visuals) -> ThemeId {
    for id in ThemeId::ALL {
        let p = id.palette();
        if p.panel == v.panel_fill && p.dark == v.dark_mode && p.field == v.extreme_bg_color {
            return *id;
        }
    }
    if v.dark_mode { ThemeId::Dark } else { ThemeId::Light }
}

fn encode_highlight(spec: HighlightSpec) -> Color32 {
    match spec {
        HighlightSpec::SonyOrange => Color32::from_rgba_unmultiplied(0, 0, 0, 255),
        HighlightSpec::FollowTheme => Color32::from_rgba_unmultiplied(1, 0, 0, 254),
        HighlightSpec::Custom([r, g, b]) => Color32::from_rgba_unmultiplied(r, g, b, 253),
    }
}

fn decode_highlight(v: &Visuals) -> HighlightSpec {
    let [r, g, b, a] = v.code.bg_color.to_srgba_unmultiplied();
    match a {
        254 if r == 1 && g == 0 && b == 0 => HighlightSpec::FollowTheme,
        253 => HighlightSpec::Custom([r, g, b]),
        _ => HighlightSpec::SonyOrange,
    }
}

/// Active highlight tokens decoded purely from `v` (no global state).
pub fn accent_of(v: &Visuals) -> AccentTokens {
    accent_for(theme_id_of(v), decode_highlight(v))
}

/// Build an `egui::Visuals` configured for `theme` and `spec` with crisp `2 px` Sony-camera corners.
pub fn visuals_for_highlight(theme: ThemeId, spec: HighlightSpec) -> Visuals {
    let p = theme.palette();
    let ac = accent_for(theme, spec);
    let mut v = if p.dark { Visuals::dark() } else { Visuals::light() };
    let border_w = if p.high_contrast { 1.75_f32 } else { 1.0_f32 };
    let r2 = eframe::egui::CornerRadius::same(2);
    v.dark_mode = p.dark;
    v.override_text_color = None;
    v.panel_fill = p.panel;
    v.window_fill = p.panel;
    v.faint_bg_color = p.stripe;
    v.extreme_bg_color = p.field;
    v.code.bg_color = encode_highlight(spec);
    v.window_corner_radius = r2;
    v.menu_corner_radius = r2;
    v.hyperlink_color = p.link;
    v.warn_fg_color = p.caution;
    v.error_fg_color = p.bad;
    v.window_stroke = Stroke::new(if p.high_contrast { 1.5_f32 } else { 1.0_f32 }, p.win_line);
    v.selection.bg_fill = ac.sel_bg;
    v.selection.stroke = Stroke::new(if p.high_contrast { 1.5_f32 } else { 1.0_f32 }, ac.sel_fg);
    v.text_cursor.stroke = Stroke::new(2.0_f32, ac.focus);

    v.widgets.noninteractive.bg_fill = p.panel;
    v.widgets.noninteractive.weak_bg_fill = p.panel;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.sep);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.noninteractive.corner_radius = r2;

    v.widgets.inactive.bg_fill = p.w_bg;
    v.widgets.inactive.weak_bg_fill = p.w_bg;
    v.widgets.inactive.bg_stroke = Stroke::new(border_w, p.check_line);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.w_fg);
    v.widgets.inactive.corner_radius = r2;

    v.widgets.hovered.bg_fill = p.h_bg;
    v.widgets.hovered.weak_bg_fill = p.h_bg;
    v.widgets.hovered.bg_stroke = Stroke::new(border_w, p.h_line);
    v.widgets.hovered.fg_stroke = Stroke::new(1.5_f32, p.h_fg);
    v.widgets.hovered.expansion = 0.5;
    v.widgets.hovered.corner_radius = r2;

    let act_bg = mix(p.a_bg, ac.sel_bg, 0.35);
    v.widgets.active.bg_fill = act_bg;
    v.widgets.active.weak_bg_fill = act_bg;
    v.widgets.active.bg_stroke = Stroke::new(1.75_f32.max(border_w), ac.focus);
    v.widgets.active.fg_stroke = Stroke::new(1.5_f32, p.a_fg);
    v.widgets.active.expansion = -0.5;
    v.widgets.active.corner_radius = r2;

    v.widgets.open.bg_fill = p.h_bg;
    v.widgets.open.weak_bg_fill = p.h_bg;
    v.widgets.open.bg_stroke = Stroke::new(border_w, p.h_line);
    v.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.strong);
    v.widgets.open.corner_radius = r2;
    v
}

/// Build an `egui::Visuals` configured for `theme` using the default `SonyOrange` highlight.
#[cfg(test)]
pub fn visuals_for(theme: ThemeId) -> Visuals {
    visuals_for_highlight(theme, HighlightSpec::SonyOrange)
}

/// Blend `a` toward `b` by `t` in `0.0..=1.0`, rounded per channel.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |x: u8, y: u8| ((x as f32) * (1.0 - t) + (y as f32) * t).round() as u8;
    Color32::from_rgb(ch(a.r(), b.r()), ch(a.g(), b.g()), ch(a.b(), b.b()))
}

/// Secondary text — hints, captions and field labels — halfway between body text and the panel.
pub fn weak(v: &Visuals) -> Color32 { palette_of(v).weak }

/// Colour for edited values and change markers: saturated amber on dark, deep burnt amber on light.
pub fn edit(v: &Visuals) -> Color32 { palette_of(v).edit }

/// Cell fill highlighting a setting whose value differs from the baseline in Compare or Memories.
pub fn differs(v: &Visuals) -> Color32 { palette_of(v).differs }

/// Marker colour on narrow bars (compare map, group header badge) for a value that differs from the baseline.
pub fn differs_mark(v: &Visuals) -> Color32 { palette_of(v).differs_mark }

/// Accessible foreground text colour for difference highlights (WCAG AA/AAA across every theme).
pub fn differs_ink(v: &Visuals) -> Color32 { palette_of(v).differs_ink }

/// Text colour inside an edited-count pill: whichever of black or white clears the badge fill cleanly.
pub fn on_edit(v: &Visuals) -> Color32 { contrast_ink(edit(v)) }

/// Text colour inside a diff-count pill: whichever of black or white has higher contrast on `differs_mark`.
pub fn on_differs(v: &Visuals) -> Color32 { contrast_ink(differs_mark(v)) }

/// Affirmative / applied / in-sync accent.
pub fn ok(v: &Visuals) -> Color32 { palette_of(v).ok }

/// Error / conflict accent.
pub fn bad(v: &Visuals) -> Color32 { palette_of(v).bad }

/// Caution / retry accent.
pub fn caution(v: &Visuals) -> Color32 { palette_of(v).caution }

/// Informational badge or note accent.
pub fn note(v: &Visuals) -> Color32 { palette_of(v).note }

/// Unmapped record highlight accent.
pub fn unnamed(v: &Visuals) -> Color32 { palette_of(v).unnamed }

/// Compare file B header and marker colour.
pub fn file_b(v: &Visuals) -> Color32 { palette_of(v).file_b }

/// Compare baseline file colour.
pub fn file_base(v: &Visuals) -> Color32 { palette_of(v).file_base }

/// Subtle card fill just distinct from `panel_fill`.
pub fn raised(v: &Visuals) -> Color32 { palette_of(v).card }

/// Subtle recessed box fill inside a card or detail view.
pub fn boxed(v: &Visuals) -> Color32 {
    let p = palette_of(v);
    mix(p.panel, p.text, if p.dark { 0.065 } else { 0.045 })
}

/// Active selection background fill.
pub fn chosen(v: &Visuals) -> Color32 { v.selection.bg_fill }

/// Foreground text colour paired with [`chosen`].
pub fn chosen_text(v: &Visuals) -> Color32 { v.selection.stroke.color }

/// Neutral grey breadcrumb selection background for inactive panes so only the focused pane/popup glows with accent.
pub fn neutral_muted_bg(p: &ThemePalette) -> Color32 {
    mix(p.panel, p.text, if p.dark {
        if p.high_contrast { 0.22 } else { 0.16 }
    } else if p.high_contrast {
        0.18
    } else {
        0.13
    })
}

/// Dimmed neutral selection fill for inactive panes so the breadcrumb trail stays visible without competing accents.
pub fn muted_chosen(v: &Visuals) -> Color32 {
    neutral_muted_bg(palette_of(v))
}

/// Foreground text colour paired with [`muted_chosen`].
pub fn muted_chosen_text(v: &Visuals) -> Color32 { palette_of(v).strong }

/// Subtle active-row background wash for data tables (`Memories`, `Compare`, `Changes`) so semantic
/// cell boxes (`differs`, `edit`) and inner controls stay legible without a solid accent-on-box clash.
pub fn row_wash(v: &Visuals, focused: bool) -> Color32 {
    let p = palette_of(v);
    if focused {
        mix(v.panel_fill, focus(v), if p.dark { 0.14 } else { 0.12 })
    } else {
        mix(v.panel_fill, muted_chosen(v), 0.65)
    }
}

/// Paint a crisp 3 px left accent bar on the active table row's leading cell.
pub fn paint_row_left_bar(ui: &eframe::egui::Ui, cell_clip: eframe::egui::Rect, focused: bool) {
    let v = ui.visuals();
    let bar_col = if focused { focus(v) } else { weak(v) };
    let left = cell_clip.left();
    let bar = eframe::egui::Rect::from_min_max(
        eframe::egui::pos2(left, cell_clip.top() + 1.0),
        eframe::egui::pos2(left + 3.0, (cell_clip.bottom() - 1.0).max(cell_clip.top() + 2.0)),
    );
    ui.painter().rect_filled(bar, 1.0, bar_col);
}

/// Accent colour for active pane bars, focus rings, and non-fill selection outlines on `panel`/`card`.
pub fn focus(v: &Visuals) -> Color32 { accent_of(v).focus }

/// Background fill for the focused `Main` page tile.
pub fn focus_tile(v: &Visuals) -> Color32 { accent_of(v).focus_tile }

/// Primary value text colour on the focused `Main` page tile.
pub fn focus_tile_fg(v: &Visuals) -> Color32 { accent_of(v).focus_tile_fg }

/// Caption and badge text colour on the focused `Main` page tile.
pub fn focus_tile_cap(v: &Visuals) -> Color32 { accent_of(v).focus_tile_cap }

/// Highlight text colour for a row linked to a sub-focus target.
#[allow(dead_code)]
pub fn focus_name(v: &Visuals) -> Color32 { accent_of(v).focus_name }

/// Pull an accent `c` toward high-contrast ink until it clears WCAG AA (or AAA in High Contrast) on `panel` and `card`.
pub fn readable(v: &Visuals, c: Color32) -> Color32 {
    let p = palette_of(v);
    let target = p.strong;
    let min_ratio = if p.high_contrast { 7.0 } else { 4.5 };
    if contrast(c, p.panel) >= min_ratio && contrast(c, p.card) >= min_ratio {
        return c;
    }
    for step in 1..=20 {
        let t = (step as f32) / 20.0;
        let cand = mix(c, target, t);
        if contrast(cand, p.panel) >= min_ratio && contrast(cand, p.card) >= min_ratio {
            return cand;
        }
    }
    target
}

/// Muted progress/map track background behind coloured ticks.
pub fn track(v: &Visuals) -> Color32 {
    let p = palette_of(v);
    mix(p.panel, p.text, if p.dark { 0.09 } else { 0.08 })
}

fn contrast_ink(bg: Color32) -> Color32 {
    if contrast(Color32::BLACK, bg) >= contrast(Color32::WHITE, bg) {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

/// Relative luminance per WCAG 2.x using the sRGB 0.04045 piecewise threshold.
pub(crate) fn relative_luminance(c: Color32) -> f64 {
    let lin = |u: u8| {
        let s = u as f64 / 255.0;
        if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

/// WCAG contrast ratio in `1.0..=21.0`.
pub(crate) fn contrast(a: Color32, b: Color32) -> f64 {
    let (l1, l2) = (relative_luminance(a), relative_luminance(b));
    let (hi, lo) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

fn hex_color(c: Color32) -> String { format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b()) }

/// Generated `/themes.css` defining every `html[data-theme="<slug>"]` rule from [`ThemePalette`].
pub fn web_themes_css() -> &'static str {
    static CSS: OnceLock<String> = OnceLock::new();
    CSS.get_or_init(|| {
        let mut out = String::from("/* Generated by editor/src/window/tone.rs */\n");
        for id in ThemeId::ALL {
            let p = id.palette();
            let boxed_c = mix(p.panel, p.text, if p.dark { 0.065 } else { 0.045 });
            let sel_muted_c = neutral_muted_bg(p);
            let on_edit_c = contrast_ink(p.edit);
            let cmp_diff_c = hex_color(p.differs);
            let cmp_edited_c = hex_color(p.cmp_edited);
            let _ = writeln!(out, "html[data-theme=\"{}\"] {{", id.slug());
            let _ = writeln!(out, "  color-scheme: {};", if p.dark { "dark" } else { "light" });
            let vars: &[(&str, String)] = &[
                ("bg", hex_color(p.panel)),
                ("panel", hex_color(p.panel)),
                ("text", hex_color(p.text)),
                ("weak", hex_color(p.weak)),
                ("strong", hex_color(p.strong)),
                ("sep", hex_color(p.sep)),
                ("w-bg", hex_color(p.w_bg)),
                ("w-fg", hex_color(p.w_fg)),
                ("h-bg", hex_color(p.h_bg)),
                ("h-fg", hex_color(p.h_fg)),
                ("h-line", hex_color(p.h_line)),
                ("a-bg", hex_color(p.a_bg)),
                ("a-fg", hex_color(p.a_fg)),
                ("a-line", hex_color(p.a_line)),
                ("d-bg", hex_color(p.d_bg)),
                ("d-fg", hex_color(p.d_fg)),
                ("check-line", hex_color(p.check_line)),
                ("sel", hex_color(p.sel_bg)),
                ("sel-bg", hex_color(p.sel_bg)),
                ("sel-fg", hex_color(p.sel_fg)),
                ("sel-muted-bg", hex_color(sel_muted_c)),
                ("sel-muted-fg", hex_color(p.strong)),
                ("focus", hex_color(p.focus)),
                ("field", hex_color(p.field)),
                ("stripe", hex_color(p.stripe)),
                ("win-line", hex_color(p.win_line)),
                ("shadow", if p.dark { "rgba(0, 0, 0, 0.42)".into() } else { "rgba(0, 0, 0, 0.12)".into() }),
                ("backdrop", if p.dark { "rgba(0, 0, 0, 0.56)".into() } else { "rgba(0, 0, 0, 0.28)".into() }),
                ("link", hex_color(p.link)),
                ("card", hex_color(p.card)),
                ("card-cap", hex_color(p.card_cap)),
                ("focus-tile", hex_color(p.focus_tile)),
                ("focus-tile-fg", hex_color(p.focus_tile_fg)),
                ("focus-tile-cap", hex_color(p.focus_tile_cap)),
                ("focus-name", hex_color(p.focus_name)),
                ("main-mark", hex_color(p.main_mark)),
                ("edit", hex_color(p.edit)),
                ("on-edit", hex_color(on_edit_c)),
                ("ok", hex_color(p.ok)),
                ("bad", hex_color(p.bad)),
                ("warn", hex_color(p.caution)),
                ("note", hex_color(p.note)),
                ("proof-ok", hex_color(p.ok)),
                ("proof-na", hex_color(p.proof_na)),
                ("banner-bg", hex_color(p.banner_bg)),
                ("banner-fg", hex_color(p.banner_fg)),
                ("modes", hex_color(p.modes)),
                ("blocked", hex_color(p.blocked)),
                ("unmapped", hex_color(p.unnamed)),
                ("um-warn", hex_color(p.um_warn)),
                ("file-b", hex_color(p.file_b)),
                ("cmp-base", hex_color(p.file_base)),
                ("cmp-diff", cmp_diff_c),
                ("differs-ink", hex_color(p.differs_ink)),
                ("cmp-edited", cmp_edited_c),
                ("cmp-cursor", hex_color(p.cmp_cursor)),
                ("cmp-tag-a", hex_color(p.text)),
                ("cmp-tag-both", hex_color(p.ok)),
                ("cmp-tag-conflict", hex_color(p.bad)),
                ("cmp-map", hex_color(p.cmp_map)),
                ("cmp-map-diff", hex_color(p.differs_mark)),
                ("cmp-map-edit", hex_color(p.edit)),
                ("cmp-map-conflict", hex_color(p.bad)),
                (
                    "cmp-map-frame",
                    if p.dark { "rgba(255, 255, 255, 0.16)".into() } else { "rgba(0, 0, 0, 0.16)".into() },
                ),
                (
                    "cmp-map-line",
                    if p.dark { "rgba(255, 255, 255, 0.52)".into() } else { "rgba(0, 0, 0, 0.52)".into() },
                ),
                ("ex-you", hex_color(p.ex_you)),
                ("ex-camera", hex_color(p.camera)),
                ("boxed", hex_color(boxed_c)),
            ];
            for (name, val) in vars {
                let _ = writeln!(out, "  --{name}: {val};");
            }
            let _ = writeln!(out, "}}");
        }
        out
    })
}

/// Generated `/js/themes.js` exporting the ordered theme list, groups, and labels.
pub fn web_themes_js() -> &'static str {
    static JS: OnceLock<String> = OnceLock::new();
    JS.get_or_init(|| {
        let mut out = String::from("/* Generated by editor/src/window/tone.rs */\nconst THEMES = [\n");
        for id in ThemeId::ALL {
            let p = id.palette();
            let _ = writeln!(
                out,
                "  {{ id: {:?}, label: {:?}, group: {:?}, dark: {}, highContrast: {} }},",
                id.slug(),
                id.label(),
                id.group().label(),
                p.dark,
                p.high_contrast,
            );
        }
        out.push_str("];\nconst THEME_MAP = Object.fromEntries(THEMES.map(t => [t.id, t]));\n");
        out.push_str("const THEME_NATIVE_ACCENTS = {\n");
        for id in ThemeId::ALL {
            let p = id.palette();
            let ac = native_accent_for(*id);
            let sel_muted = neutral_muted_bg(p);
            let _ = writeln!(
                out,
                "  {:?}: {{ selBg: {:?}, selFg: {:?}, selMutedBg: {:?}, selMutedFg: {:?}, focus: {:?}, aLine: {:?}, focusTile: {:?}, focusTileFg: {:?}, focusTileCap: {:?}, focusName: {:?}, cmpCursor: {:?} }},",
                id.slug(),
                hex_color(ac.sel_bg),
                hex_color(ac.sel_fg),
                hex_color(sel_muted),
                hex_color(p.strong),
                hex_color(ac.focus),
                hex_color(ac.a_line),
                hex_color(ac.focus_tile),
                hex_color(ac.focus_tile_fg),
                hex_color(ac.focus_tile_cap),
                hex_color(ac.focus_name),
                hex_color(ac.cmp_cursor),
            );
        }
        out.push_str("};\n");
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn all_themes_meet_wcag_contrast_and_hierarchy() {
        let mut keys = HashSet::new();
        let mut fails = Vec::new();
        for id in ThemeId::ALL {
            let p = id.palette();
            let name = id.slug();
            let boxed_bg = mix(p.panel, p.text, if p.dark { 0.065 } else { 0.045 });
            let v = visuals_for(*id);

            assert!(keys.insert((p.panel, p.dark, p.field)), "duplicate fingerprint for {name}");
            assert_eq!(palette_of(&v).edit, p.edit, "palette_of lookup failed for {name}");

            // Simulate menu_view row selection override: palette_of must stay stable.
            let mut mutated = v.clone();
            mutated.selection.bg_fill = muted_chosen(&v);
            assert_eq!(palette_of(&mutated).panel, p.panel, "palette_of shifted on selection override for {name}");

            let text_min = if p.high_contrast { 7.0 } else { 4.5 };
            let non_text_min = if p.high_contrast { 4.5 } else { 3.0 };

            let mut check = |ok: bool, msg: String| {
                if !ok { fails.push(msg); }
            };

            // Polarity and luminance hierarchy
            let (lp, lt, ls) = (relative_luminance(p.panel), relative_luminance(p.text), relative_luminance(p.strong));
            if p.dark {
                check(lp < lt && lt <= ls, format!("{name}: expected panel < text <= strong luma"));
            } else {
                check(lp > lt && lt >= ls, format!("{name}: expected panel > text >= strong luma"));
            }
            check(contrast(p.weak, p.panel) < contrast(p.text, p.panel), format!("{name}: weak must sit closer to panel than text"));
            check(contrast(p.text, p.panel) <= contrast(p.strong, p.panel) + 0.01, format!("{name}: text <= strong contrast"));

            // Core text against panel, stripe, card, field, boxed
            for (bg_name, bg) in [("panel", p.panel), ("stripe", p.stripe), ("card", p.card), ("boxed", boxed_bg)] {
                check(contrast(p.weak, bg) >= text_min, format!("{name}: weak on {bg_name} = {:.2}", contrast(p.weak, bg)));
                check(contrast(p.text, bg) >= text_min, format!("{name}: text on {bg_name} = {:.2}", contrast(p.text, bg)));
                check(contrast(p.card_cap, bg) >= text_min, format!("{name}: card_cap on {bg_name} = {:.2}", contrast(p.card_cap, bg)));
                check(contrast(p.strong, bg) >= 7.0, format!("{name}: strong on {bg_name} = {:.2}", contrast(p.strong, bg)));
            }
            check(contrast(p.text, p.field) >= text_min, format!("{name}: text on field = {:.2}", contrast(p.text, p.field)));
            check(contrast(p.strong, p.field) >= 7.0, format!("{name}: strong on field = {:.2}", contrast(p.strong, p.field)));
            check(contrast(p.text, p.differs) >= text_min, format!("{name}: text on differs = {:.2}", contrast(p.text, p.differs)));
            check(contrast(p.text, p.cmp_edited) >= text_min, format!("{name}: text on cmp_edited = {:.2}", contrast(p.text, p.cmp_edited)));

            // Control states
            check(contrast(p.w_fg, p.w_bg) >= text_min, format!("{name}: w_fg on w_bg = {:.2}", contrast(p.w_fg, p.w_bg)));
            check(contrast(p.h_fg, p.h_bg) >= text_min, format!("{name}: h_fg on h_bg = {:.2}", contrast(p.h_fg, p.h_bg)));
            check(contrast(p.a_fg, p.a_bg) >= text_min, format!("{name}: a_fg on a_bg = {:.2}", contrast(p.a_fg, p.a_bg)));
            check(contrast(p.d_fg, p.d_bg) >= 4.5, format!("{name}: d_fg on d_bg = {:.2}", contrast(p.d_fg, p.d_bg)));
            check(contrast(p.sel_fg, p.sel_bg) >= text_min, format!("{name}: sel_fg on sel_bg = {:.2}", contrast(p.sel_fg, p.sel_bg)));
            check(contrast(p.sel_fg, p.panel) >= text_min, format!("{name}: sel_fg on panel = {:.2}", contrast(p.sel_fg, p.panel)));
            check(contrast(p.sel_fg, p.card) >= text_min, format!("{name}: sel_fg on card = {:.2}", contrast(p.sel_fg, p.card)));
            check(contrast(muted_chosen_text(&v), muted_chosen(&v)) >= text_min, format!("{name}: muted_chosen_text on muted_chosen = {:.2}", contrast(muted_chosen_text(&v), muted_chosen(&v))));
            check(contrast(muted_chosen(&v), p.panel) >= 1.15, format!("{name}: muted_chosen vs panel = {:.2}", contrast(muted_chosen(&v), p.panel)));

            // Semantic foregrounds against primary surfaces
            let semantics = [
                ("link", p.link),
                ("edit", p.edit),
                ("ok", p.ok),
                ("bad", p.bad),
                ("caution", p.caution),
                ("note", p.note),
                ("unnamed", p.unnamed),
                ("file_b", p.file_b),
                ("file_base", p.file_base),
                ("camera", p.camera),
                ("modes", p.modes),
                ("blocked", p.blocked),
                ("um_warn", p.um_warn),
                ("focus_name", p.focus_name),
                ("proof_na", p.proof_na),
                ("ex_you", p.ex_you),
                ("differs_ink", p.differs_ink),
            ];
            for (tok, fg) in semantics {
                for (bg_name, bg) in [("panel", p.panel), ("stripe", p.stripe), ("card", p.card), ("boxed", boxed_bg)] {
                    let c = contrast(fg, bg);
                    check(c >= text_min, format!("{name}: {tok} on {bg_name} = {c:.2} (< {text_min:.1})"));
                }
            }
            for (bg_name, bg) in [("w_bg", p.w_bg), ("differs", p.differs)] {
                let c = contrast(p.differs_ink, bg);
                check(c >= text_min, format!("{name}: differs_ink on {bg_name} = {c:.2} (< {text_min:.1})"));
            }
            check(contrast(on_edit(&v), p.edit) >= 4.5, format!("{name}: on_edit on edit"));
            check(contrast(on_differs(&v), p.differs_mark) >= 4.5, format!("{name}: on_differs on differs_mark"));
            check(contrast(p.focus_tile_fg, p.focus_tile) >= text_min, format!("{name}: focus_tile_fg on focus_tile = {:.2}", contrast(p.focus_tile_fg, p.focus_tile)));
            check(contrast(p.focus_tile_cap, p.focus_tile) >= text_min, format!("{name}: focus_tile_cap on focus_tile = {:.2}", contrast(p.focus_tile_cap, p.focus_tile)));
            check(contrast(p.banner_fg, p.banner_bg) >= text_min, format!("{name}: banner_fg on banner_bg = {:.2}", contrast(p.banner_fg, p.banner_bg)));

            // WCAG SC 1.4.11 non-text UI component contrast (>= 3.0, HC >= 4.5)
            for (bg_name, bg) in [("panel", p.panel), ("card", p.card), ("field", p.field)] {
                check(contrast(p.check_line, bg) >= non_text_min, format!("{name}: check_line on {bg_name} = {:.2}", contrast(p.check_line, bg)));
                check(contrast(p.focus, bg) >= non_text_min, format!("{name}: focus on {bg_name} = {:.2}", contrast(p.focus, bg)));
            }
            check(contrast(p.h_line, p.panel) >= 3.0, format!("{name}: h_line on panel = {:.2}", contrast(p.h_line, p.panel)));
            check(contrast(p.a_line, p.a_bg) >= 3.0, format!("{name}: a_line on a_bg = {:.2}", contrast(p.a_line, p.a_bg)));

            // Surface differentiation
            check(contrast(p.differs, p.panel) >= 1.10, format!("{name}: differs vs panel too subtle"));
            check(contrast(p.card, p.panel) >= 1.04, format!("{name}: card vs panel too subtle"));

            // Tactile button push feedback: active press visibly contracts relative to hovered & resting states.
            check(
                v.widgets.active.expansion < v.widgets.inactive.expansion
                    && v.widgets.active.expansion < v.widgets.hovered.expansion,
                format!(
                    "{name}: active expansion ({}) must contract below inactive ({}) and hovered ({})",
                    v.widgets.active.expansion, v.widgets.inactive.expansion, v.widgets.hovered.expansion
                ),
            );
        }
        assert!(fails.is_empty(), "WCAG failures:\n{}", fails.join("\n"));
    }

    #[test]
    fn readable_keeps_camera_tabs_accessible_in_every_theme() {
        let defs_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("definitions");
        let defs = camset_editor::schema::Definitions::load(Some(defs_dir), vec![], std::path::PathBuf::new(), &[]);
        assert!(!defs.list.is_empty(), "expected at least one shipped camera definition");
        for id in ThemeId::ALL {
            let v = visuals_for(*id);
            let p = id.palette();
            let min_ratio = if p.high_contrast { 7.0 } else { 4.5 };
            for entry in &defs.list {
                for tab in entry.camera.tab_colors.values() {
                    let out = readable(&v, Color32::from_rgb(tab[0], tab[1], tab[2]));
                    assert!(contrast(out, p.panel) >= min_ratio, "{}: tab color on panel", id.slug());
                    assert!(contrast(out, p.card) >= min_ratio, "{}: tab color on card", id.slug());
                }
            }
        }
    }

    #[test]
    fn web_themes_cover_every_css_var_and_theme_id() {
        let css = web_themes_css();
        let js = web_themes_js();
        let html = include_str!("../../web/index.html");
        let frame_js = include_str!("../../web/js/frame.js");

        // Extract every var(--name) reference across web HTML and JS helpers.
        let mut refs = HashSet::new();
        for src in [html, frame_js] {
            let mut rest = src;
            while let Some(pos) = rest.find("var(--") {
                rest = &rest[pos + 6..];
                let name: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
                if !matches!(
                    name.as_str(),
                    "c" | "depth" | "if-light" | "if-dark" | "side-w" | "groups-w" | "detail-w"
                        | "grid-name-w" | "grid-ctl-w" | "gh-name-w" | "gh-ctl-w" | "gh-pad"
                        | "tile-c" | "tile-ac" | "tile-bg" | "tile-fg" | "tile-hov-bg" | "tile-hov-fg"
                        | "sony-act-bd" | "sony-act-bg" | "sony-act-fg"
                        | "sony-dbg" | "sony-dfg" | "sony-dhfg" | "sony-dhov"
                        | "sony-lbg" | "sony-lfg" | "sony-lhov"
                        | "tab-c" | "tab-ac"
                ) {
                    refs.insert(name);
                }
            }
        }

        // Verify `:root` defines every referenced token for `"system"` mode.
        let root_start = html.find(":root {").expect("missing :root block in index.html");
        let root_end = html[root_start..].find('}').map(|e| root_start + e).expect("unclosed :root block");
        let root_block = &html[root_start..root_end];
        for var_name in &refs {
            let decl = format!("  --{var_name}:");
            assert!(root_block.contains(&decl), ":root missing CSS token --{var_name}");
        }

        // Split generated CSS per theme block and verify every referenced var is defined.
        for id in ThemeId::ALL {
            let header = format!("html[data-theme=\"{}\"] {{", id.slug());
            let start = css.find(&header).unwrap_or_else(|| panic!("missing block {header}"));
            let block = &css[start..css[start..].find('}').map(|e| start + e).unwrap()];
            for var_name in &refs {
                let decl = format!("  --{var_name}:");
                assert!(block.contains(&decl), "theme {} missing CSS token --{var_name}", id.slug());
            }
            assert!(js.contains(&format!("\"{}\"", id.slug())), "themes.js missing slug {}", id.slug());
        }
        assert_eq!(ThemeId::ALL.len(), 17);
    }

    #[test]
    fn all_themes_use_sony_orange_selection() {
        for id in ThemeId::ALL {
            let p = id.palette();
            let v = visuals_for(*id);
            let muted = muted_chosen(&v);
            assert!(
                p.sel_bg.r() > p.sel_bg.b(),
                "{}: sel_bg {:?} should be warm Sony orange",
                id.slug(),
                p.sel_bg
            );
            assert!(
                p.focus.r() > p.focus.b(),
                "{}: focus {:?} should be warm Sony orange",
                id.slug(),
                p.focus
            );
            assert!(
                muted == neutral_muted_bg(p) && muted != p.sel_bg,
                "{}: muted_chosen {:?} should equal neutral_muted_bg and differ from sel_bg {:?}",
                id.slug(),
                muted,
                p.sel_bg
            );
            assert!(
                p.cmp_cursor.r() > p.cmp_cursor.b(),
                "{}: cmp_cursor {:?} should be warm Sony orange",
                id.slug(),
                p.cmp_cursor
            );
            assert_eq!(v.widgets.inactive.corner_radius, eframe::egui::CornerRadius::same(2));
            assert_eq!(v.window_corner_radius, eframe::egui::CornerRadius::same(2));
            assert_eq!(v.menu_corner_radius, eframe::egui::CornerRadius::same(2));
        }
    }

    #[test]
    fn highlight_modes_follow_theme_and_custom_meet_wcag_across_all_17_themes() {
        let customs = [[242, 118, 46], [255, 238, 0], [0, 17, 51], [16, 185, 129], [168, 85, 247]];
        for id in ThemeId::ALL {
            let p = id.palette();
            let text_min = if p.high_contrast { 7.0 } else { 4.5 };
            let non_text_min = if p.high_contrast { 4.5 } else { 3.0 };
            for spec in std::iter::once(HighlightSpec::FollowTheme).chain(customs.into_iter().map(HighlightSpec::Custom)) {
                let v = visuals_for_highlight(*id, spec);
                let ac = accent_of(&v);
                assert_eq!(v.selection.bg_fill, ac.sel_bg);
                assert_eq!(focus(&v), ac.focus);
                assert_eq!(focus_tile(&v), ac.focus_tile);
                assert!(contrast(ac.sel_fg, ac.sel_bg) >= text_min, "{:?}/{:?}: sel contrast", id, spec);
                assert!(contrast(ac.focus_tile_fg, ac.focus_tile) >= text_min, "{:?}/{:?}: tile fg contrast", id, spec);
                assert!(contrast(ac.focus_tile_cap, ac.focus_tile) >= text_min, "{:?}/{:?}: tile cap contrast", id, spec);
                assert!(contrast(ac.focus, p.panel) >= non_text_min, "{:?}/{:?}: focus on panel", id, spec);
                assert!(contrast(ac.focus, p.card) >= non_text_min, "{:?}/{:?}: focus on card", id, spec);
                assert!(contrast(ac.focus, p.field) >= non_text_min, "{:?}/{:?}: focus on field", id, spec);
            }
        }
        assert!(web_themes_js().contains("const THEME_NATIVE_ACCENTS = {"));
    }
}

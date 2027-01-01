//! Where a setting is shown: the Menu's entries and pages, a tab's groups and rows as on the camera or as a flat list,
//! and the sets of the file a page shows.

use crate::*;
use camset_editor::schema::{MenuDef, MenuRow};

/// The window's choice of one of the camera's menus (`App::set_menu`): the menu's name, and the set edited and the
/// opening of the file it was made for, so that a file opened, or another set edited, opens on its own menu again
/// (`App::menu_shown`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MenuChoice {
    pub(crate) name: String,
    pub(crate) target: usize,
    pub(crate) opened: u64,
}

/// How a menu's rows pick the record they show for a setting the camera keeps a copy of per shooting mode (`copy_for`,
/// `App::copy_for_menu`). `Set(mode)`: for a set saved in `mode` (None where it is not known), the setting itself where
/// `mode` is one of the menu's modes, else its copy for the menu, as Edit shows the set edited. `Menu`: always its copy
/// for the menu, as Compare shows every column, so that two files saved in different modes are compared like for like.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Bind {
    Set(Option<String>),
    Menu,
}

/// The settings one menu lists (`App::listed`): each laid out as that menu has it (`Setting::place_in`), and where each
/// of the definition's settings is among them, by its key: a copy hidden in its setting's row, and the setting whose
/// row shows a copy, at that row.
pub(crate) struct Listed {
    pub(crate) rows: Vec<Setting>,
    pub(crate) by_key: std::collections::HashMap<String, usize>,
    pub(crate) family_sub_indices: Vec<usize>,
}

/// What a menu's listing and order were worked out for: the definition (its generation), the menu, how rows pick their
/// record (`Bind`) and Expert mode flags (`expert_mode_copies`, `expert_hidden_settings`).
type MenuKey = (u64, String, Bind, (bool, bool));

/// One tab's groups and linked setting rows as `App::tab_groups_shared` caches them.
pub(crate) type TabGroupList = Vec<(String, bool, Vec<Vec<Setting>>)>;

/// Cache key for one tab's groups under the current layout, menu, bind, and query (`!only_changed`).
type TabGroupsKey = (
    u64,
    usize,
    Option<String>,
    Bind,
    String,
    (bool, bool, bool, bool),
    Vec<i64>,
    String,
);

/// Cache key for one group's laid-out camera lines under `!only_changed`.
type ViewLinesKey = (TabGroupsKey, String, usize);

/// Cache key for Edit mode's `All settings` flat-across-tabs group list under `!only_changed`.
type AllGroupsKey = (
    u64,
    Option<(u64, u64, usize)>,
    usize,
    Option<String>,
    Bind,
    String,
    bool,
    (bool, bool, bool, bool),
    Vec<i64>,
);

/// What is worked out per menu (`App::listed`, `App::rank_in`, `App::tab_groups_shared`, `App::cached_view_lines`), kept
/// until what it was worked out for changes.
#[derive(Default)]
pub(crate) struct MenuCache {
    pub(crate) listed: Vec<(MenuKey, std::rc::Rc<Listed>)>,
    ranks: Vec<(MenuKey, MenuRank)>,
    /// The groups each menu's rows hold (`App::menu_groups`), by definition generation and menu.
    groups: Vec<((u64, String), MenuGroups)>,
    pub(crate) tab_groups: Vec<(TabGroupsKey, std::rc::Rc<TabGroupList>)>,
    view_lines: Vec<(ViewLinesKey, std::rc::Rc<Vec<Line>>)>,
    all_groups: Option<(AllGroupsKey, std::rc::Rc<Vec<AllEditGroup>>)>,
}

/// The (tab, group) of every row one menu places a setting on (`App::menu_groups`).
type MenuGroups = std::rc::Rc<std::collections::HashSet<(String, String)>>;

/// Where a row sits in a menu, to tell a row alone on its place: its area, labels, sort key, tab and group.
type PlaceKey = (String, Vec<String>, Vec<i64>, String, String);
/// The heading rows sit under in a menu (`listed`): area, tab and group as the camera's layout has them, the labels and
/// positions of the rows above.
type HeadKey = (String, String, String, Vec<String>, Vec<i64>);

/// How many listings of menus are kept (three menus, two ways of picking records, a little room).
const MENUS_KEPT: usize = 12;
const TAB_GROUPS_KEPT: usize = 24;
const VIEW_LINES_KEPT: usize = 48;

/// An entry of the Menu, the left bar, the same in Edit and in Compare (`App::bar_keys`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum BarKey {
    /// First in both Edit and Compare: every setting across all tabs.
    All,
    /// The camera's Main page (`camera.main_tiles`), by `text.main_title`.
    Main,
    /// My Menu (`camera.my_menu`), by `text.my_menu_name`.
    MyMenu,
    /// A tab, "Other", or the entry for what the camera's menus do not hold, by its name (`menu_tabs`).
    Tab(String),
}

/// An entry of the Menu as the bar draws it (`App::edit_entries`, `App::compare_bar`): its key, its words without a
/// count, its colour (None: Main's mark, the strong text colour, or no mark for All), its hover, how many it lists
/// (None where the bar shows no count: Main, and My Menu, whose words say it) and its badge (Edit: the settings edited
/// in it; Compare: the rows that differ).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BarEntry {
    pub(crate) key: BarKey,
    pub(crate) label: String,
    pub(crate) color: Option<Color32>,
    pub(crate) hover: Option<String>,
    pub(crate) count: Option<usize>,
    pub(crate) badge: usize,
}

/// The label of the Menu's first entry, which lists every setting.
pub(crate) const ALL_SETTINGS: &str = "All settings";

/// A tab's colour from the camera definition (camera.tab_colors); grey when not listed.
pub(crate) fn tab_color(cam: &Camera, tab: &str) -> Color32 {
    cam.tab_colors.get(tab).map_or_else(
        || if tab == cam.text.my_menu_name() { Color32::from_rgb(130, 127, 129) } else { Color32::GRAY },
        |[r, g, b]| Color32::from_rgb(*r, *g, *b),
    )
}

/// A tab's colour for text, darkened on the light theme so it reads on white.
pub(crate) fn tab_ink(v: &egui::Visuals, cam: &Camera, tab: &str) -> Color32 {
    tone::readable(v, tab_color(cam, tab))
}

/// The Menu's entry for the settings of the tabs the definition does not list (`menu_entry_of`).
pub(crate) const OTHER_TAB: &str = "Other";

/// Edit: the camera-menu columns for one file. Compare: the long-form side-by-side list.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Mode {
    Edit,
    Compare,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum View {
    /// Every setting across all tabs in one scrollable list.
    All,
    Main,
    Tab(String),
    Changes,
    /// Memories 1-3 beside the live settings, with recall / register.
    Memories,
    /// My Menu as the camera shows it (camera.my_menu): its pages and items, then the settings of its own tab.
    MyMenu,
    /// Matches of the search box across every tab.
    Search,
    Unmapped,
    /// Every record of the section in file order, mapped or not.
    Records,
    /// Encrypted FTP transfer settings (`FTPSET.DAT`).
    Ftp,
}

impl View {
    /// The name the preferences keep the page by (`Prefs::view`): a tab's own name for a tab; a search is kept as Main.
    pub(crate) fn key(&self) -> &str {
        match self {
            View::All => "All",
            View::Main | View::Search | View::Ftp => "Main",
            View::Changes => "Changes",
            View::Unmapped => "Unmapped",
            View::Records => "Records",
            View::Memories => "Memories",
            View::MyMenu => "MyMenu",
            View::Tab(t) => t,
        }
    }

    /// The page a name the preferences kept stands for (`key`): one of `tabs`, the definition's, for a tab name; the
    /// pages for mapping work only in Expert mode (`expert`). None for a name that is none of them.
    pub(crate) fn from_key(key: &str, expert: bool, tabs: &[String]) -> Option<View> {
        Some(match key {
            "All" => View::All,
            "Main" => View::Main,
            "Changes" => View::Changes,
            "Memories" => View::Memories,
            "MyMenu" => View::MyMenu,
            "Unmapped" | "Records" if !expert => return None,
            "Unmapped" => View::Unmapped,
            "Records" => View::Records,
            t if tabs.iter().any(|x| x == t) => View::Tab(t.to_string()),
            _ => return None,
        })
    }
}

/// One group inside Edit's `All settings` view (`App::all_edit_groups`).
pub(crate) struct AllEditGroup {
    pub(crate) tab: String,
    pub(crate) group: String,
    /// Rows displayed in the continuous `All settings` list for this group.
    pub(crate) rows: Vec<Vec<Setting>>,
    /// Full resting rows of this group (passed to `hybrid_detail_panel` for drill-down inspection).
    pub(crate) group_rows: Vec<Vec<Setting>>,
}

/// A family option's drill-down summary (`drill_pages_in`), unifying both page-based (`on_page`) and
/// sub-choice-based (`beside_owner`) families.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DrillPage {
    pub(crate) option: String,
    pub(crate) count: usize,
    pub(crate) edited: usize,
    pub(crate) first_key: String,
    pub(crate) family_title: String,
}

/// Each setting's position in the camera's order, by key (`menu_rank`).
pub(crate) type MenuRank = std::rc::Rc<std::collections::HashMap<String, i64>>;

/// The groups the camera's menus hold, as on the camera, by tab (`placed_groups`).
pub(crate) type PlacedGroups = std::rc::Rc<std::collections::HashMap<String, std::collections::HashSet<String>>>;

/// Grouped search hits under a menu path label.
type MenuSearchGroup = (String, Vec<(Setting, Option<String>)>);

impl App {
    /// Edited settings, for the settings of one Menu entry (or all: `in_entry`), in the set and menu the window shows
    /// (`counts_in`, which the bar's entries count by: `edit_entries`).
    #[cfg(test)]
    pub(crate) fn counts(&self, tab: Option<&str>) -> usize {
        self.counts_in(self.target, self.menu_shown().as_deref(), tab)
    }

    pub(crate) fn listed_row_visible(&self, s: &Setting, in_set: bool, in_entry: &dyn Fn(&Setting) -> bool) -> bool {
        in_entry(s)
            && (if in_set { s.in_sets } else { s.area == "global" })
            && (self.expert_hidden_settings() || !Self::expert_only(s))
    }

    /// Edited settings of set `target`, for the settings one Menu entry lists in menu `menu` (or all: `in_entry`; None:
    /// no menu shown, every setting as before menus), as the bar's badge counts them; My Menu's places count on its own
    /// entry (`mymenu_edits`), not on a tab's.
    pub(crate) fn counts_in(&self, target: usize, menu: Option<&str>, tab: Option<&str>) -> usize {
        let Some(d) = &self.doc else { return 0 };
        let edited = |s: &Setting| Self::setting_changed_in(d, target, s);
        if let Some(m) = menu.filter(|m| self.menu_named(m).is_some()) {
            let listed = self.listed(m, &self.bind_for(target));
            let in_set = target != 0;
            let in_entry = self.in_entry(tab);
            return listed.rows.iter()
                .filter(|s| self.listed_row_visible(s, in_set, &in_entry))
                .filter(|s| tab.is_none() || !self.is_mymenu_place(s))
                .filter(|s| edited(s))
                .count();
        }
        let in_set = target != 0;
        let in_entry = self.in_entry(tab);
        self.schema.settings.iter().filter(|s| in_entry(s)).filter(|s| if in_set { s.in_sets } else { s.area == "global" })
            .filter(|s| tab.is_none() || !self.is_mymenu_place(s))
            .filter(|s| edited(s))
            .count()
    }

    /// Sections in the open file (live settings plus memory sets); 1 when no file is open.
    pub(crate) fn n_sections(&self) -> usize {
        self.doc.as_ref().map_or(1, |d| d.edited.sections.len().max(1))
    }

    pub(crate) fn doc_has_section(&self, s: usize) -> bool {
        self.doc.as_ref().is_none_or(|d| d.edited.has_section(s))
    }

    pub(crate) fn src_has_section(&self, src: Src, s: usize) -> bool {
        self.set_for(src).is_some_and(|c| c.has_section(s))
    }

    /// The primary memories the camera definition names that this file holds: `memory_sets.dial` when the camera
    /// has mode-dial memory positions, else the non-live columns of `memory_sets.default_columns` (or the first
    /// mode's memory sets) on cameras without mode-dial memory positions.
    pub(crate) fn dial_sets(&self) -> Vec<usize> {
        self.dial_sets_up_to(self.n_sections())
    }

    pub(crate) fn dial_sets_up_to(&self, n: usize) -> Vec<usize> {
        let keep = |s: usize| s >= 1 && s < n && self.doc_has_section(s);
        let dial: Vec<usize> = self.schema.camera.dial().iter().copied().filter(|&s| keep(s)).collect();
        if !dial.is_empty() {
            return dial;
        }
        if let Some(ms) = self.schema.camera.memory_sets.as_ref() {
            let cols: Vec<usize> = ms.default_columns.iter().copied().filter(|&s| keep(s)).collect();
            if !cols.is_empty() {
                return cols;
            }
            if let Some((_, secs)) = self.schema.camera.modes().first() {
                let first_mode: Vec<usize> = secs.iter().copied().filter(|&s| keep(s)).collect();
                if !first_mode.is_empty() {
                    return first_mode;
                }
            }
            let mut named: Vec<usize> = ms.names.keys()
                .filter_map(|k| k.parse::<usize>().ok())
                .filter(|&s| keep(s))
                .collect();
            named.sort_unstable();
            if !named.is_empty() {
                return named;
            }
        }
        let body_lim = self.schema.camera.body_section_count().max(n);
        (1..n.min(body_lim)).filter(|&s| keep(s)).collect()
    }

    /// Sections offered as columns and as sets to edit: the live settings and the dial memories, and where the Menu
    /// shows the camera's menus the memory sets of each menu's modes (`menu_sets`); every present set in expert mode.
    pub(crate) fn attached_card_preset_sections(&self) -> Vec<usize> {
        let body_lim = self.schema.camera.body_section_count();
        if body_lim == 0 || self.n_sections() <= body_lim {
            return Vec::new();
        }
        (body_lim..self.n_sections())
            .filter(|&s| self.doc_has_section(s))
            .collect()
    }

    pub(crate) fn shown_sections(&self) -> Vec<usize> {
        if self.expert_all_memories() {
            return (0..self.n_sections()).filter(|&s| self.doc_has_section(s)).collect();
        }
        let mut v: Vec<usize> = std::iter::once(0)
            .filter(|&s| self.doc_has_section(s))
            .chain(self.dial_sets())
            .chain(self.attached_card_preset_sections())
            .collect();
        for m in self.menus() {
            v.extend(self.menu_sets(Some(&m.name)));
        }
        v.sort_unstable();
        v.dedup();
        v
    }

    /// Derived working copies, flags and alternate numberings, as the definition marks them: shown only in expert
    /// mode.
    pub(crate) fn expert_only(s: &Setting) -> bool {
        s.expert
    }

    /// The search as every answer takes it, the window's and the page's: trimmed and in lower case, once.
    pub(crate) fn query(q: &str) -> String {
        q.trim().to_lowercase()
    }

    /// The name, group or a value label holds `q` (lower case), or each of its words is in the setting's row as drawn
    /// (`menu_rows::drawn_row`, its labels with their words), so "Custom Key Still" finds the settings under the row the
    /// camera draws as "Custom Key/Dial Set." with a stills icon.
    pub(crate) fn matches_query(s: &Setting, q: &str) -> bool {
        s.name.to_lowercase().contains(q)
            || s.display_title().to_ascii_lowercase().contains(q)
            || s.group.to_lowercase().contains(q)
            || s.values.iter().any(|(_, l)| l.to_lowercase().contains(q))
            || (s.placed() && { let row = menu_rows::drawn_row(s).to_lowercase(); q.split_whitespace().all(|w| row.contains(w)) && !q.trim().is_empty() })
    }

    /// The Menu entry that shows the settings of `tab`: a tab the definition lists is its own entry, My Menu's tab
    /// (`text.my_menu_name`) is the My Menu page's when the definition has My Menu, and any other tab is shown under
    /// "Other" (`OTHER_TAB`), so no setting is out of the Menu's reach.
    pub(crate) fn menu_entry_of<'a>(&self, tab: &'a str) -> &'a str {
        let my_menu = self.has_mymenu_page() && tab == self.schema.camera.text.my_menu_name();
        if my_menu || self.schema.tabs.iter().any(|t| t == tab) || tab == self.schema.camera.text.off_menu_name() { tab } else { OTHER_TAB }
    }

    /// Whether a setting is shown under the Menu entry `tab` (None: any): one of its own tab, or, under an entry the
    /// definition does not list ("Other"), one of a tab it gathers (`menu_entry_of`); as on the camera, a setting the
    /// camera's menus do not hold (`off_menu_in`) only under the entry for those (`text.off_menu_name`), and that
    /// entry only those.
    pub(crate) fn in_entry(&self, tab: Option<&str>) -> impl Fn(&Setting) -> bool {
        let gathers = tab.is_some_and(|t| !self.schema.tabs.iter().any(|x| x == t));
        let placed = (tab.is_some() && self.camera_layout()).then(|| self.placed_groups());
        let off = self.schema.camera.text.off_menu_name();
        // My Menu's places are its page's (`entry_here`), under no tab and not under the entry for what the menus do not hold
        move |s| tab.is_none_or(|t| !self.is_mymenu_place(s) && {
            let away = placed.as_ref().is_some_and(|p| self.off_menu_in(s, p));
            // as on the camera in the tab whose menu holds its row (`layout_tab`)
            let tab = self.layout_tab(s);
            if t == off { away } else { !away && (tab == t || (gathers && self.menu_entry_of(tab) == t)) }
        })
    }

    /// The groups the camera's menus hold, as on the camera: the tab (`menu_rows::camera_tab`) and the camera group
    /// (`menu_rows::camera_group`) of every setting the definition places on a row of the camera, in any of its menus
    /// (`row_places` too). Worked out once per definition.
    pub(crate) fn placed_groups(&self) -> PlacedGroups {
        if let Some((generation, set)) = &*self.caches.placed_cache.borrow() {
            if *generation == self.schema_gen {
                return set.clone();
            }
        }
        let mut by_tab: std::collections::HashMap<String, std::collections::HashSet<String>> = Default::default();
        for s in self.schema.settings.iter().filter(|s| s.placed_anywhere()) {
            // its own place, and each one menu gives it (`row_places`)
            let places = std::iter::once(s.clone()).chain(s.row_places.keys().map(|m| s.place_in(m)));
            for p in places.filter(Setting::placed) {
                by_tab.entry(menu_rows::camera_tab(&p).to_string()).or_default().insert(menu_rows::camera_group(&p).to_string());
            }
        }
        let set: PlacedGroups = std::rc::Rc::new(by_tab);
        *self.caches.placed_cache.borrow_mut() = Some((self.schema_gen, set.clone()));
        set
    }

    /// Whether `s` is one of the settings the camera's menus do not hold, given the groups they do (`placed_groups`):
    /// a setting of a tab the definition lists on no row of the camera (in none of its menus), whose group has no
    /// setting on one either (a
    /// group with some keeps the others under "More settings in this group"), not of a family (`camera.families`: its
    /// settings, placed or not, are rows of the group the camera reaches them from, `family_group`), and not of My
    /// Menu's own tab or one of its places, which its page shows. Only the definition's places decide it; the layout
    /// is not asked here (`off_menu`).
    fn off_menu_in(&self, s: &Setting, placed: &std::collections::HashMap<String, std::collections::HashSet<String>>) -> bool {
        !s.placed_anywhere() && self.schema.tabs.contains(&s.tab)
            && !(self.has_mymenu_page() && s.tab == self.schema.camera.text.my_menu_name()) && !self.is_mymenu_place(s)
            && !self.is_family(s)
            && !placed.get(&s.tab).is_some_and(|g| g.contains(&s.group))
    }

    /// The records a Main tile shows (of every tile set: `keys`, `memory_keys`, a fraction's `numerator_key` and
    /// `denominator_key`) that the live settings' rows leave out: a record a memory keeps alone, and one of Expert mode's
    /// outside it (a fraction's parts). Compare lists them under Main, and in All under the entry that shows them
    /// (`entry_here`), since every record shown anywhere outside Expert mode is All's. Those the search `q` (lower case,
    /// trimmed) finds, each once, in the definition's order.
    pub(crate) fn tile_records(&self, q: &str) -> Vec<Setting> {
        let Some(sets) = self.schema.camera.main_tiles.as_ref() else { return Vec::new() };
        let keys: std::collections::HashSet<&String> = sets.0.iter().flat_map(|set| &set.tiles)
            .flat_map(|t| t.keys.iter().chain(&t.memory_keys).chain(&t.numerator_key).chain(&t.denominator_key)).collect();
        self.schema.settings.iter()
            .filter(|s| keys.contains(&s.key) && !(s.area == "global" && (self.expert_hidden_settings() || !Self::expert_only(s))))
            .filter(|s| q.is_empty() || Self::matches_query(s, q))
            .cloned().collect()
    }

    /// Whether `s` is shown under the Menu's entry for what the camera's menus do not hold (`text.off_menu_name`): as
    /// on the camera only (`off_menu_in`); the flat list keeps every setting in its tab.
    pub(crate) fn off_menu(&self, s: &Setting) -> bool {
        self.camera_layout() && self.off_menu_in(s, &self.placed_groups())
    }

    /// The Menu entry that shows `s` in the layout in use: the entry for what the camera's menus do not hold
    /// (`off_menu`), else the entry of the tab that shows it (`layout_tab`, `menu_entry_of`); where the Menu shows the
    /// camera's menus, in the menu a jump to `s` opens (`jump_place`).
    pub(crate) fn entry_of(&self, s: &Setting) -> String {
        let s = self.shown_as(s);
        self.entry_here(&s)
    }

    /// `s` as the menu a jump to it opens lays it out, for set edited (`jump_place`, `listed_record`); `s` itself
    /// without menus.
    fn shown_as<'a>(&self, s: &'a Setting) -> std::borrow::Cow<'a, Setting> {
        match self.menu_for(s, self.target, self.menu_shown().as_deref()) {
            Some(m) => std::borrow::Cow::Owned(self.listed_record(s, self.target, &m)),
            None => std::borrow::Cow::Borrowed(s),
        }
    }

    /// `entry_of` for a setting as the menu it is listed in lays it out.
    pub(crate) fn entry_here(&self, s: &Setting) -> String {
        if self.is_mymenu_place(s) {
            // one of My Menu's places: its page's, in Expert mode too
            self.schema.camera.text.my_menu_name().to_string()
        } else if self.off_menu(s) {
            self.schema.camera.text.off_menu_name().to_string()
        } else {
            self.menu_entry_of(self.layout_tab(s)).to_string()
        }
    }

    /// The page a jump to `s` opens, in the layout in use: the page of the Menu entry that shows it (`entry_of`,
    /// `shown_view`). Every jump to a setting goes by it, with `shown_group_of` for its group (`go_to` does both, and
    /// picks the menu first).
    pub(crate) fn view_of(&self, s: &Setting) -> View {
        self.shown_view(View::Tab(self.entry_of(s)))
    }

    /// Where `s` is shown, in words: its tab, or the entry for what the menus do not hold, and the group that shows it;
    /// where the Menu shows the camera's menus, the menu first ("Movie > Shooting > Audio Recording": `where_in`).
    pub(crate) fn where_shown(&self, s: &Setting) -> String {
        self.where_in(s, self.target, self.menu_shown().as_deref())
    }

    /// Where `s` is shown for set `target`, the Menu showing menu `now` (None: no menu shown), in words: the menu a jump
    /// to it opens and then, as `where_shown` has it, its entry and group.
    pub(crate) fn where_in(&self, s: &Setting, target: usize, now: Option<&str>) -> String {
        let (menu, _, _) = self.jump_place(s, target, now);
        let shown = match &menu { Some(m) => self.listed_record(s, target, m), None => s.clone() };
        // the entry a click opens (`entry_here`, as the jump: My Menu's page for one of its places)
        let here = format!("{} > {}", self.entry_here(&shown), self.group_here(&shown));
        match menu { Some(m) => format!("{m} > {here}"), None => here }
    }

    /// One of My Menu's places (a live setting of a record `camera.my_menu` names) while My Menu has its page: the page
    /// edits it, its Menu entry counts it, and next edit lands on the page.
    pub(crate) fn is_mymenu_place(&self, s: &Setting) -> bool {
        self.has_mymenu_page() && s.area == "global" && self.schema.camera.my_menu.as_ref().is_some_and(|m| m.records.contains(&s.id))
    }

    /// The settings of a Menu entry (a tab, or "Other": `in_entry`; None: every tab) that `target` holds, before the
    /// search and filters.
    pub(crate) fn settings_in(&self, target: usize, tab: Option<&str>) -> impl Iterator<Item = &Setting> {
        let in_set = target != 0;
        let in_entry = self.in_entry(tab);
        self.schema
            .settings
            .iter()
            .filter(move |s| in_entry(s))
            .filter(move |s| if in_set { s.in_sets } else { s.area == "global" })
            .filter(|s| self.expert_hidden_settings() || !Self::expert_only(s))
    }

    /// How many settings `visible_settings` lists, in the set and menu the window shows (`visible_count_in`, which the
    /// bar's entries count by: `edit_entries`).
    #[cfg(test)]
    pub(crate) fn visible_count(&self, tab: Option<&str>) -> usize {
        self.visible_count_in(self.target, self.menu_shown().as_deref(), tab, &self.search, self.only_changed)
    }

    /// Canonical count of visible rows in one group, matching the `Groups` rail and `All settings` row model.
    pub(crate) fn group_visible_row_count_in(
        &self,
        target: usize,
        tab: &str,
        gname: &str,
        family: bool,
        rows: &[Vec<Setting>],
        q: &str,
    ) -> usize {
        if family {
            return rows.first().map_or(0, Vec::len);
        }
        let hide_clean = !self.expert_hidden_settings();
        let row_changed = |r: &[Setting]| {
            self.doc.as_ref().is_some_and(|d| r.iter().any(|s| Self::setting_changed_in(d, target, s)))
        };
        if self.camera_layout() && Self::query(q).is_empty() {
            let lines = if target == self.target {
                self.cached_view_lines(tab, gname, rows)
            } else {
                std::rc::Rc::new(self.view_lines(tab, gname, rows))
            };
            let mut seen = std::collections::HashSet::new();
            let mut push_idx = |i: usize| {
                seen.insert(i);
            };
            for l in lines.iter() {
                match l {
                    Line::Row { index, .. } => push_idx(*index),
                    Line::Screen { index, .. } => {
                        push_idx(*index);
                        if !hide_clean {
                            for p in menu_rows::screen_panes(&rows[*index][0], rows) {
                                for i in p.rows {
                                    push_idx(i);
                                }
                            }
                            for i in menu_rows::also_kept(&rows[*index][0], rows) {
                                push_idx(i);
                            }
                        }
                    }
                    _ => {}
                }
            }
            seen.into_iter()
                .filter(|&i| {
                    let s0 = &rows[i][0];
                    !(hide_clean
                        && (s0.not_on_camera()
                            || self.is_af_registration_stored_data_row(s0)
                            || self.is_internal_mode_row(s0, target))
                        && !row_changed(&rows[i]))
                })
                .count()
        } else {
            rows.iter()
                .filter(|r| !(hide_clean && r[0].not_on_camera() && !row_changed(r)))
                .count()
        }
    }

    /// How many visible menu rows one Menu entry lists for set `target` in menu `menu`, with search `q` and Only edited:
    /// matches the sum of its `Groups` rail counts (and never counts hidden/folded sub-records twice).
    pub(crate) fn visible_count_in(&self, target: usize, menu: Option<&str>, tab: Option<&str>, q: &str, only_changed: bool) -> usize {
        if let Some(t) = tab {
            return self
                .tab_groups_in(target, menu, t, q, only_changed)
                .into_iter()
                .map(|(gname, family, rows)| self.group_visible_row_count_in(target, t, &gname, family, &rows, q))
                .sum();
        }
        self.menu_tabs()
            .into_iter()
            .filter(|t| self.side_bar_lists_in(target, menu, t, q, only_changed))
            .map(|t| self.visible_count_in(target, menu, Some(&t), q, only_changed))
            .sum()
    }

    /// Whether Only edited shows `s` in set `target` and menu `menu`: edited (or no file open), or, as on the camera, the
    /// row's own setting of an edited sub-choice shown beside its option (`beside_in`), which is reached through it.
    fn shown_edited_in(&self, target: usize, menu: Option<&str>, s: &Setting) -> bool {
        let Some(d) = &self.doc else { return true };
        let changed = |x: &Setting| Self::setting_changed_in(d, target, x);
        changed(s) || (self.camera_layout() && self.beside_in(target, menu, s).iter().any(|(x, _)| changed(x)))
    }

    pub(crate) fn visible_settings(&self, tab: Option<&str>) -> Vec<Setting> {
        self.visible_in(self.target, self.menu_shown().as_deref(), tab, &self.search, self.only_changed)
    }

    /// The settings one Menu entry lists (`tab`; None: every entry) for set `target` in menu `menu` (None: no menu
    /// shown, every setting as before menus), with the search `q` (as the search box takes it) and Only edited, each as
    /// that menu lays it out (`listed`): what the bar counts and the entry's groups hold. The window and the page alike.
    pub(crate) fn visible_in(&self, target: usize, menu: Option<&str>, tab: Option<&str>, q: &str, only_changed: bool) -> Vec<Setting> {
        let q = Self::query(q);
        // by the setting's own name too, where a menu titles its row as the camera draws it
        let matches = |s: &Setting| q.is_empty() || Self::matches_query(s, &q) || Self::matches_query(self.def_of(s), &q);
        match menu.filter(|m| self.menu_named(m).is_some()) {
            Some(m) => self.settings_in_menu(target, m, tab).into_iter()
                .filter(|s| matches(s))
                .filter(|s| !only_changed || self.shown_edited_in(target, Some(m), s))
                .collect(),
            None => self.settings_in(target, tab)
                .filter(|s| matches(s))
                .filter(|s| !only_changed || self.shown_edited_in(target, None, s))
                .cloned()
                .collect(),
        }
    }

    /// The group a setting's group is opened by: a group shown as one table (Picture Profiles…) by its title.
    fn shown_group(&self, g: &str) -> String {
        self.schema.camera.families.iter().find(|f| !f.prefix.is_empty() && g.starts_with(&f.prefix)).map(|f| f.title.clone()).unwrap_or_else(|| g.to_string())
    }

    /// The group that shows `s` now, in the layout in use: as on the camera, the camera group whose page holds its row
    /// (`menu_rows::camera_group`: Recall Custom hold 1's settings in Shooting Mode); in the flat list, its own; a group
    /// shown as one table by its title (`shown_group`). Every jump to a setting and every count by group goes by it.
    /// Where the Menu shows the camera's menus: in the menu a jump to `s` opens (`jump_place`), as it lays `s` out.
    pub(crate) fn shown_group_of(&self, s: &Setting) -> String {
        let s = self.shown_as(s);
        self.group_here(&s)
    }

    /// `shown_group_of` for a setting as the menu it is listed in lays it out.
    pub(crate) fn group_here(&self, s: &Setting) -> String {
        if self.off_menu(s) { return Self::off_group(s); }
        // In the camera layout every setting sits in the group the camera reaches it from (`layout_group`, never a
        // standalone family table group); only the flat list groups families by `shown_group`.
        if self.camera_layout() { return self.layout_group(s).to_string(); }
        self.shown_group(self.layout_group(s))
    }

    /// A group of the entry for what the camera's menus do not hold, which gathers groups of several tabs: by its tab
    /// and its own name ("Shooting > …").
    pub(crate) fn off_group(s: &Setting) -> String {
        format!("{} > {}", s.tab, s.group)
    }

    /// Whether `s` is one of a family's settings (`camera.families`: the parameters of a profile or of a look,
    /// which in the flat list live in a standalone table and in the camera layout drill down from their hosting row).
    pub(crate) fn is_family(&self, s: &Setting) -> bool {
        self.schema.camera.families.iter().any(|f| !f.prefix.is_empty() && s.group.starts_with(&f.prefix))
    }

    /// Whether a family's standalone side-by-side table is listed as its own sidebar group: in the flat list only.
    /// In the camera layout every family hosted by a group stays inside that group via drill-down and a "Compare in table" action.
    pub(crate) fn family_table(&self) -> bool {
        !self.camera_layout()
    }

    /// `camera_group_shown` with an owned `memo` for the loops that lay a whole entry out (`groups_of`, `rank_over`):
    /// the look-up that finds the row opening a family's page walks the definition, so it is made once per family
    /// group - one profile or look, one row that opens it - and not once per setting.
    pub(crate) fn camera_group_memo(&self, s: &Setting, memo: &mut std::collections::HashMap<String, String>) -> String {
        if !self.is_family(s) {
            return menu_rows::camera_group(s).to_string();
        }
        memo.entry(s.group.clone()).or_insert_with(|| self.camera_group_shown(s).to_string()).clone()
    }

    /// The group the camera reaches a family's setting from (`camera.families`): for one the definition places, the
    /// group of the row whose option opens its page (`menu_rows::opener_group`: Picture Profile's row in Color/Tone
    /// for a profile's parameter) or, where it is on no page of its own, the camera group the definition gives it (a
    /// look's parameter, placed on the look's row itself); for one it places on no row - a profile the camera's menu
    /// does not offer, a copy the camera keeps beside the record in use - the family's home (`family_home`), so that
    /// it stays beside its family's other settings, under "More settings in this group", never out of the Menu's
    /// reach. None for a setting that is no family's, which keeps its camera group.
    fn family_group<'a>(&'a self, s: &'a Setting) -> Option<&'a str> {
        let f = self.schema.camera.families.iter().find(|f| !f.prefix.is_empty() && s.group.starts_with(&f.prefix))?;
        let all = self.schema.settings.iter();
        if s.placed() {
            return Some(menu_rows::opener_group(s, all).unwrap_or_else(|| menu_rows::camera_group(s)));
        }
        Some(self.family_home(&f.prefix, all).unwrap_or(&s.group))
    }

    /// The group the camera reaches a family's settings from, by the family's `prefix`: the group of the row that
    /// opens the pages of the family's settings the definition places (`family_group`), which the ones it places on
    /// no row join. None where the definition places none of them, and so names no row that opens them.
    pub(crate) fn family_home<'a>(&'a self, prefix: &str, all: impl Iterator<Item = &'a Setting> + Clone) -> Option<&'a str> {
        let s = all.clone().find(|s| s.placed() && s.group.starts_with(prefix))?;
        Some(menu_rows::opener_group(s, all).unwrap_or_else(|| menu_rows::camera_group(s)))
    }

    /// `menu_rows::camera_group` with a family's settings in the group the camera reaches them from
    /// (`family_group`): the one rule `groups_of`, `rank_over` and `layout_group` go by, so the groups drawn, the
    /// camera's order and the groups jumped to agree.
    fn camera_group_shown<'a>(&'a self, s: &'a Setting) -> &'a str {
        self.family_group(s).unwrap_or_else(|| menu_rows::camera_group(s))
    }

    /// The settings of the family `prefix` among `list`, as its table holds them (`pp_table`): by the definition's
    /// groups, which are the table's columns, in the order the flat list has them (a group by its place in the
    /// definition, then by its name), each group's settings as `list` holds them. None where `list` holds none.
    pub(crate) fn family_settings<'a>(list: impl IntoIterator<Item = &'a Setting>, prefix: &str) -> Option<Vec<Setting>> {
        let mut buckets: BTreeMap<(i64, String), Vec<Setting>> = BTreeMap::new();
        for s in list.into_iter().filter(|s| s.group.starts_with(prefix)) {
            let first = buckets.keys().find(|(_, g)| *g == s.group).cloned();
            buckets.entry(first.unwrap_or((s.order, s.group.clone()))).or_default().push(s.clone());
        }
        (!buckets.is_empty()).then(|| buckets.into_values().flatten().collect())
    }

    /// A family option's drill-down summary (`drill_pages_in`), unifying both page-based (`on_page`) and
    /// sub-choice-based (`beside_owner`) families.
    pub(crate) fn family_title_of(&self, s: &Setting) -> Option<&str> {
        self.schema.camera.families.iter()
            .find(|f| !f.prefix.is_empty() && s.group.starts_with(&f.prefix))
            .map(|f| f.title.as_str())
    }

    /// Whether `s` differs from the opened file's original value in section `target`.
    pub(crate) fn changed_in(&self, target: usize, s: &Setting) -> bool {
        self.doc.as_ref().is_some_and(|d| Self::setting_changed_in(d, target, s))
    }

    /// Every family (`camera.families`) whose settings live in `rows`, in definition order: `(title, settings)`.
    pub(crate) fn group_families(&self, rows: &[Vec<Setting>]) -> Vec<(String, Vec<Setting>)> {
        self.schema.camera.families.iter()
            .filter(|f| !f.prefix.is_empty())
            .filter_map(|f| Self::family_settings(rows.iter().flatten(), &f.prefix).map(|pp| (f.title.clone(), pp)))
            .collect()
    }

    /// The options of `own` that drill down into family parameter sub-pages in set `target` and camera menu `menu`,
    /// in the order `own` lists its values. Unifies `on_page` families (e.g., profiles) and `sub_choices` families
    /// (e.g., looks). Non-family rows return empty so their existing UI is untouched.
    pub(crate) fn drill_pages_in(&self, target: usize, menu: Option<&str>, own: &Setting) -> Vec<DrillPage> {
        if !menu_rows::is_own(own) || own.values.is_empty() || self.schema.camera.families.is_empty() {
            return Vec::new();
        }
        let sig = (self.schema_gen, self.schema.settings.len());
        let may_have_drill = {
            let mut cache = self.caches.drill_owners_cache.borrow_mut();
            if cache.as_ref().is_none_or(|(k, _)| *k != sig) {
                let mut rows: std::collections::HashSet<Vec<String>> = Default::default();
                for s in &self.schema.settings {
                    if s.under_option.is_none() || !self.is_family(s) || !s.placed() {
                        continue;
                    }
                    if let Some(n) = s.page_prefix() {
                        rows.insert(s.row[..n - 1].to_vec());
                    } else if !s.on_page() {
                        rows.insert(s.row.clone());
                    }
                }
                *cache = Some((sig, rows));
            }
            cache.as_ref().is_some_and(|(_, rows)| rows.contains(&own.row))
        };
        if !may_have_drill {
            return Vec::new();
        }
        // Track distinct setting rows per option (by `links_with`) so `count` and `edited` match what the sub-page lists.
        struct Bucket<'a> {
            at: usize,
            page: DrillPage,
            rows: Vec<Vec<&'a Setting>>,
        }
        fn push_bucket<'a>(app: &App, buckets: &mut Vec<Bucket<'a>>, own_ref: &Setting, s: &'a Setting) {
            let Some(opt) = s.under_option.as_deref() else { return };
            if !app.is_family(s) || !s.placed() || s.key == own_ref.key {
                return;
            }
            let belongs = s.page_of(own_ref) || (!s.on_page() && s.same_row(own_ref) && !own_ref.nests_option(opt));
            if !belongs {
                return;
            }
            let Some(at) = own_ref.values.iter().position(|(_, l)| l == opt) else { return };
            let Some(fam_title) = app.family_title_of(s) else { return };
            let bucket = match buckets.iter_mut().find(|b| b.page.option == opt) {
                Some(b) => b,
                None => {
                    buckets.push(Bucket {
                        at,
                        page: DrillPage {
                            option: opt.to_string(),
                            count: 0,
                            edited: 0,
                            first_key: s.key.clone(),
                            family_title: fam_title.to_string(),
                        },
                        rows: Vec::new(),
                    });
                    let idx = buckets.len() - 1;
                    &mut buckets[idx]
                }
            };
            match bucket.rows.iter_mut().find(|r| r[0].links_with(s)) {
                Some(r) => r.push(s),
                None => bucket.rows.push(vec![s]),
            }
        }
        let listed_ref = menu.filter(|m| self.menu_named(m).is_some()).map(|m| self.listed(m, &self.bind_for(target)));
        let fallback_refs: Vec<&Setting> = if listed_ref.is_none() {
            self.settings_in(target, None).collect()
        } else {
            Vec::new()
        };
        let own_ref = match &listed_ref {
            Some(listed) => listed.by_key.get(&own.key).and_then(|&i| listed.rows.get(i)).unwrap_or(own),
            None => fallback_refs.iter().copied().find(|s| s.key == own.key).unwrap_or(own),
        };
        let in_set = target != 0;
        let show_expert = self.expert_hidden_settings();
        let in_entry = self.in_entry(None);
        let mut buckets: Vec<Bucket<'_>> = Vec::new();
        match &listed_ref {
            Some(listed) => {
                for &idx in &listed.family_sub_indices {
                    let s = &listed.rows[idx];
                    if in_entry(s) && (if in_set { s.in_sets } else { s.area == "global" }) && (show_expert || !Self::expert_only(s)) {
                        push_bucket(self, &mut buckets, own_ref, s);
                    }
                }
            }
            None => {
                for s in fallback_refs {
                    push_bucket(self, &mut buckets, own_ref, s);
                }
            }
        }
        buckets.sort_by_key(|b| b.at);
        buckets.into_iter().map(|mut b| {
            b.page.count = b.rows.len();
            b.page.edited = b.rows.iter().filter(|r| r.iter().any(|s| self.changed_in(target, s))).count();
            b.page
        }).collect()
    }

    /// `drill_pages_in` for the active set edited (`self.target`) and `own`'s menu (`shown_in`).
    pub(crate) fn drill_pages(&self, own: &Setting) -> Vec<DrillPage> {
        self.drill_pages_in(self.target, own.shown_in.as_deref(), own)
    }

    /// Resolve a drill-down owner row in `rows` by key, falling back to `owner_name` across camera menus
    /// (e.g. switching between Still and Movie menus where a copy record represents the same picker row).
    pub(crate) fn find_owner_in<'a>(&self, rows: &'a [Vec<Setting>], owner_key: &str, owner_name: &str) -> Option<&'a Setting> {
        rows.iter().find_map(|r| r.iter().find(|s| s.key == owner_key && menu_rows::is_own(s)))
            .or_else(|| rows.iter().map(|r| &r[0]).find(|s| {
                menu_rows::is_own(s) && (s.name == owner_name || self.def_of(s).name == owner_name)
            }))
    }

    /// The parameter rows inside `group_rows` belonging to `own`'s `option` sub-page.
    pub(crate) fn option_page_rows(&self, group_rows: &[Vec<Setting>], own: &Setting, option: &str) -> Vec<Vec<Setting>> {
        let mut out: Vec<Vec<Setting>> = group_rows.iter().filter(|r| {
            let s = &r[0];
            self.is_family(s) && s.placed() && s.key != own.key
                && s.under_option.as_deref() == Some(option)
                && (s.page_of(own) || (!s.on_page() && s.same_row(own)))
        }).cloned().collect();
        if !out.iter().any(|r| r[0].on_page()) {
            out.sort_by_key(|r| r[0].order);
        }
        out
    }

    /// Lay out an option sub-page's own rows: `on_page` rows lay out with their own camera sub-headings
    /// (with no redundant option wrapper heading because the owner row is absent); non-`on_page` family rows
    /// lay out flat at depth 0 without wrapping them under the picker row's name.
    pub(crate) fn option_page_lines(&self, sub_rows: &[Vec<Setting>]) -> Vec<Line> {
        if sub_rows.is_empty() {
            return Vec::new();
        }
        if sub_rows.iter().any(|r| r[0].on_page()) {
            menu_rows::lay_out(sub_rows, &[], false)
        } else {
            (0..sub_rows.len()).map(|index| Line::Row { index, depth: 0 }).collect()
        }
    }

    /// The owner picker row (`menu_rows::is_own`) that opens the placed family setting `s`, in set `target` and menu `menu`.
    pub(crate) fn owner_of_family_setting(&self, target: usize, menu: Option<&str>, s: &Setting) -> Option<Setting> {
        if !self.is_family(s) || !s.placed() || s.under_option.is_none() {
            return None;
        }
        let tab = self.layout_tab(s);
        let group = self.layout_group(s);
        let matches = |o: &&Setting| {
            !self.is_family(o) && menu_rows::is_own(o)
                && menu_rows::camera_group(o) == group
                && (s.page_of(o) || (!s.on_page() && s.same_row(o)))
        };
        match menu.filter(|m| self.menu_named(m).is_some()) {
            Some(m) => {
                let listed = self.listed(m, &self.bind_for(target));
                let in_set = target != 0;
                let in_entry = self.in_entry(Some(tab));
                listed.rows.iter().filter(|o| self.listed_row_visible(o, in_set, &in_entry)).find(matches).cloned()
            }
            None => self.settings_in(target, Some(tab)).find(matches).cloned(),
        }
    }

    /// The group `s` is listed in, in the layout in use (`shown_group_of` before a family's title). As on the
    /// camera a family's setting is listed where the camera reaches it from: the group of the row whose option
    /// opens its page (a profile's parameters under Color/Tone's Picture Profile row), or, where it is on no page
    /// of its own, the camera group the definition gives it (a look's parameters sit on the look's row itself, as
    /// the choices beside its option); one the definition places on no row joins its family's home group there
    /// (`family_group`), under "More settings in this group". In the flat list every setting keeps its own group, so
    /// the family's table holds them all and counts them once.
    pub(crate) fn layout_group<'a>(&'a self, s: &'a Setting) -> &'a str {
        if !self.camera_layout() { return &s.group; }
        self.camera_group_shown(s)
    }

    /// The tab `s` is listed in, in the layout in use: as on the camera, the tab whose menu holds its row
    /// (`menu_rows::camera_tab`); in the flat list, its own. Every Menu entry, count and jump goes by it.
    pub(crate) fn layout_tab<'a>(&self, s: &'a Setting) -> &'a str {
        // a family's setting follows the row the camera reaches it from, in that row's tab, as in `layout_group`
        if self.camera_layout() { menu_rows::camera_tab(s) } else { &s.tab }
    }

    /// Whether `a` and `b` are one row of linked records in the layout in use, as the Edit page, its detail panel and
    /// the page link them and as a change writes them together (`apply`): the same tab and group as shown, and one
    /// setting kept in several records (`Setting::links_with`: never a copy with its setting). Compare's, the
    /// Memories page's and a tab's groups' rows hold the same records (`groups_of`).
    pub(crate) fn same_row(&self, a: &Setting, b: &Setting) -> bool {
        a.links_with(b) && self.layout_tab(a) == self.layout_tab(b) && self.row_group_of(a) == self.row_group_of(b)
    }

    /// The group that tells two records of one camera row apart (`same_row`): as on the camera, the camera group
    /// (`menu_rows::camera_group`), never the group the camera reaches them from (`family_group`) - two records of
    /// one row are on one row, so it is one for both, and its look-up walks the definition, which a row's records
    /// are found by; in the flat list, the group each is listed in (`layout_group`). A setting the definition
    /// places on no row keeps its own group here, so a profile the camera's menu does not offer is never one row
    /// with another of the same name (PP7's and PP8's "Saturation" are two records, and a change writes one).
    fn row_group_of<'a>(&self, s: &'a Setting) -> &'a str {
        if self.camera_layout() { menu_rows::camera_group(s) } else { &s.group }
    }

    /// Whether the active definition provides at least one `camera.main_tiles` set for the Main page.
    pub(crate) fn has_main_page(&self) -> bool {
        self.schema.camera.main_tiles.as_ref().is_some_and(|t| !t.0.is_empty())
    }

    /// The page that shows `v`: a tab's view is the page of the Menu entry that shows that tab's settings
    /// (`menu_entry_of`), so a jump to a setting on My Menu's tab opens the My Menu page, and one on a tab the
    /// definition does not list opens Other; Main gives way to the first tab without `main_tiles`, and My Menu gives
    /// way without My Menu.
    pub(crate) fn shown_view(&self, v: View) -> View {
        let fallback = || self.schema.tabs.first().cloned().map_or(View::All, View::Tab);
        match v {
            View::Main if !self.has_main_page() => fallback(),
            View::Tab(t) if self.has_mymenu_page() && t == self.schema.camera.text.my_menu_name() => View::MyMenu,
            // the entry for what the menus do not hold is there as on the camera only
            View::Tab(t) if t == self.schema.camera.text.off_menu_name() && !self.camera_layout() => fallback(),
            View::Tab(t) => View::Tab(self.menu_entry_of(&t).to_string()),
            View::MyMenu if !self.has_mymenu_page() => fallback(),
            v => v,
        }
    }

    /// The tabs the Menu lists, in order: the definition's (My Menu's left out when it has its own page) and Other,
    /// once, which gathers the settings of the tabs the definition does not list (`menu_entry_of`); then, as on the
    /// camera, the entry for the settings the camera's menus do not hold (`text.off_menu_name`, `off_menu`).
    pub(crate) fn menu_tabs(&self) -> Vec<String> {
        let my_menu = self.has_mymenu_page().then(|| self.schema.camera.text.my_menu_name());
        let off = self.schema.camera.text.off_menu_name();
        self.schema.tabs.iter().filter(|t| Some(t.as_str()) != my_menu && *t != OTHER_TAB && *t != off).cloned().chain(std::iter::once(OTHER_TAB.to_string()))
            .chain(self.camera_layout().then(|| off.to_string())).collect()
    }

    /// Whether the side bar lists the Menu entry `tab` (`menu_tabs`): every tab the definition lists, but Other and the
    /// entry for what the camera's menus do not hold only while they show a setting. The golden Menu's test reads the
    /// entries by it too, so the kit's copy (kit/camkit/menu_rows.py) follows a change here.
    #[cfg(test)]
    pub(crate) fn side_bar_lists(&self, tab: &str) -> bool {
        self.side_bar_lists_in(self.target, self.menu_shown().as_deref(), tab, &self.search, self.only_changed)
    }

    /// `side_bar_lists` for set `target` in menu `menu`, with the search `q` and Only edited: where a menu is shown, a
    /// tab only while that menu holds one of its settings (whatever the search), as the camera lists none it has not.
    pub(crate) fn side_bar_lists_in(&self, target: usize, menu: Option<&str>, tab: &str, q: &str, only_changed: bool) -> bool {
        let regular = tab != OTHER_TAB && tab != self.schema.camera.text.off_menu_name();
        match menu.filter(|m| self.menu_named(m).is_some()) {
            Some(m) if regular => {
                let listed = self.listed(m, &self.bind_for(target));
                let in_set = target != 0;
                let in_entry = self.in_entry(Some(tab));
                listed.rows.iter().any(|s| self.listed_row_visible(s, in_set, &in_entry))
            }
            _ => regular || self.visible_count_in(target, menu, Some(tab), q, only_changed) > 0,
        }
    }

    /// What the entry for the settings the camera's menus do not hold says on hover, window and page alike.
    pub(crate) fn off_menu_hover() -> &'static str {
        "Settings the file holds that Camset can't place in the camera's menus."
    }

    fn tab_groups_key(&self, target: usize, menu: Option<&str>, tab: &str, q: &str) -> TabGroupsKey {
        let norm_menu = menu.filter(|m| self.menu_named(m).is_some()).map(str::to_string);
        (
            self.schema_gen,
            target,
            norm_menu,
            self.bind_for(target),
            Self::query(q),
            (
                self.expert_mode_copies(),
                self.expert_hidden_settings(),
                self.camera_layout(),
                self.prefs.show_no_record,
            ),
            self.rows_files_key(q),
            tab.to_string(),
        )
    }

    /// `Rc`-cached version of `tab_groups` under `!self.only_changed`.
    pub(crate) fn tab_groups_shared(&self, tab: &str) -> std::rc::Rc<TabGroupList> {
        self.tab_groups_in_shared(self.target, self.menu_shown().as_deref(), tab, &self.search, self.only_changed)
    }

    /// `Rc`-cached version of `tab_groups_in` under `!only_changed`.
    pub(crate) fn tab_groups_in_shared(
        &self,
        target: usize,
        menu: Option<&str>,
        tab: &str,
        q: &str,
        only_changed: bool,
    ) -> std::rc::Rc<TabGroupList> {
        if only_changed {
            return std::rc::Rc::new(self.groups_of(self.visible_in(target, menu, Some(tab), q, true), tab, q, true, menu));
        }
        let key = self.tab_groups_key(target, menu, tab, q);
        if let Some((_, cached)) = self.caches.menus_cache.borrow().tab_groups.iter().find(|(k, _)| *k == key) {
            return cached.clone();
        }
        let built = std::rc::Rc::new(self.groups_of(self.visible_in(target, menu, Some(tab), q, false), tab, q, false, menu));
        let mut cache = self.caches.menus_cache.borrow_mut();
        if cache.tab_groups.len() >= TAB_GROUPS_KEPT {
            cache.tab_groups.remove(0);
        }
        cache.tab_groups.push((key, built.clone()));
        built
    }

    /// The tab's groups in menu order. Each group holds rows of linked settings (one
    /// setting can live in several records). Picture Profiles and Creative Looks are
    /// one entry each (`family`), holding all their settings in a single row, shown as a table, in the flat list and
    /// in Expert mode (`family_table`). As on the camera there is no such table: a family's settings are rows of the
    /// group of the row whose option opens them (`layout_group`: Color/Tone's Picture Profile row), laid out as that
    /// page under it (`menu_rows::lay_out`), so the tab holds the camera's own groups alone.
    pub(crate) fn tab_groups(&self, tab: &str) -> Vec<(String, bool, Vec<Vec<Setting>>)> {
        let menu = self.menu_shown();
        self.groups_of(self.visible_settings(Some(tab)), tab, &self.search, self.only_changed, menu.as_deref())
    }

    /// `tab_groups` for set `target` in menu `menu` (None: no menu shown), with the search `q` and Only edited: the
    /// groups and rows one Menu entry shows, the window's and the page's alike. In a menu, each setting as that menu
    /// lays it out (`listed`): its rows in that menu's order, titled as the camera draws them, and a row of a setting
    /// the camera keeps a copy of per shooting mode showing the record for that menu (`row_record`).
    pub(crate) fn tab_groups_in(&self, target: usize, menu: Option<&str>, tab: &str, q: &str, only_changed: bool) -> Vec<(String, bool, Vec<Vec<Setting>>)> {
        self.groups_of(self.visible_in(target, menu, Some(tab), q, only_changed), tab, q, only_changed, menu)
    }

    /// The groups of Menu entry `tab` that `list` (its settings, as the layout in use has them) makes: `tab_groups`.
    fn groups_of(&self, list: Vec<Setting>, tab: &str, q: &str, only_changed: bool, menu: Option<&str>) -> Vec<(String, bool, Vec<Vec<Setting>>)> {
        let camera = self.camera_layout();
        let off = camera && tab == self.schema.camera.text.off_menu_name();
        // a family's table first, where one is shown (`family_table`): its settings by the definition's groups,
        // which are its columns, before the layout's grouping takes them, so the table is the same in the flat
        // list and in Expert mode, and no group of the family's own is listed beside it
        let table = !off && self.family_table();
        let mut out: Vec<(String, bool, Vec<Vec<Setting>>)> = if !table { Vec::new() } else {
            self.schema.camera.families.iter().filter(|f| !f.prefix.is_empty())
                .filter_map(|f| Self::family_settings(&list, &f.prefix).map(|fam| (f.title.clone(), true, vec![fam])))
                .collect()
        };
        let mut groups: BTreeMap<(i64, String), Vec<Setting>> = BTreeMap::new();
        let mut memo: std::collections::HashMap<String, String> = std::collections::HashMap::new();
        let show_noc = self.expert_hidden_settings();
        for s in list {
            if !table && !show_noc && s.not_on_camera() && !self.changed(&s) {
                continue;
            }
            // the group that shows it in the layout in use (`layout_group`); under the entry for what the menus do not
            // hold, by its tab and name (`off_group`)
            let g = if off { Self::off_group(&s) } else if camera { self.camera_group_memo(&s, &mut memo) } else { s.group.clone() };
            let first = groups.keys().find(|(_, x)| *x == g).cloned();
            let key = first.unwrap_or((s.order, g));
            groups.entry(key).or_default().push(s);
        }
        if table {
            let fam = |g: &str| self.schema.camera.families.iter().any(|f| !f.prefix.is_empty() && g.starts_with(&f.prefix));
            groups.retain(|(_, g), _| !fam(g));
        }
        let present_groups: std::collections::HashSet<String> = groups.keys().map(|(_, g)| g.clone()).collect();
        // as on the camera, the groups in the camera's order (`menu_rows::group_key`); the flat list keeps the definition's
        let mut groups: Vec<_> = groups.into_iter().collect();
        if off {
            // the gathered groups by their tab's place in the Menu, then the definition's order
            let tab_idx = |t: &str| self.schema.tabs.iter().position(|x| x == t).unwrap_or(usize::MAX);
            groups.sort_by_cached_key(|((order, name), items)| (items.first().map(|s| tab_idx(&s.tab)), *order, name.clone()));
        } else if self.camera_layout() {
            groups.sort_by_cached_key(|((order, name), items)| menu_rows::group_key(*order, name, items));
        }
        for ((_, group), items) in groups {
            let mut rows: Vec<Vec<Setting>> = Vec::new();
            for s in items {
                // one setting kept in several records: the same name in the same place on the camera (`same_row`,
                // whose group this bucket answers for, and which keeps a record the definition places on no row
                // apart from another of its name in another group: PP7's and PP8's "Saturation" are two rows)
                match rows.iter_mut().find(|r| self.same_row(&r[0], &s)) {
                    Some(r) => r.push(s),
                    None => rows.push(vec![s]),
                }
            }
            out.push((group, false, rows));
        }
        if !off && camera && self.prefs.show_no_record && q.trim().is_empty() && !only_changed
            && self.schema.tabs.iter().any(|t| t == tab) && !self.schema.menu.is_empty()
        {
            let norm_menu = menu.filter(|m| self.menu_named(m).is_some());
            let mut menu_min: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
            for m in &self.schema.menu {
                if let Some(mname) = norm_menu {
                    if !m.menus.is_empty() && !m.menus.iter().any(|x| x == mname) {
                        continue;
                    }
                }
                if m.tab == tab && !m.group.is_empty() {
                    let e = menu_min.entry(m.group.clone()).or_insert(m.order);
                    *e = (*e).min(m.order);
                }
            }
            // Exclude a missing camera group only in non-primary modes (Movie/S&Q) when all its placed settings
            // live in other modes (e.g. Flash in Movie/S&Q). Never suppress hidden-only groups (e.g. Area/Date).
            let first_menu = self.menus().first().map(|m| m.name.as_str());
            let mut group_menus: std::collections::HashMap<String, std::collections::HashSet<String>> = std::collections::HashMap::new();
            if let Some(mname) = norm_menu {
                if Some(mname) != first_menu {
                    for s in &self.schema.settings {
                        if s.copy_of.is_none() && s.placed_anywhere() {
                            let ms = self.menus_of(s);
                            if menu_rows::camera_tab(s) == tab {
                                group_menus.entry(menu_rows::camera_group(s).to_string()).or_default().extend(ms.iter().cloned());
                            }
                            for rp_menu in s.row_places.keys() {
                                let p = s.place_in(rp_menu);
                                if p.placed() && menu_rows::camera_tab(&p) == tab {
                                    group_menus.entry(menu_rows::camera_group(&p).to_string()).or_default().extend(ms.iter().cloned());
                                }
                            }
                        }
                    }
                }
            }
            let is_other_mode_only = |mg: &str| -> bool {
                let Some(mname) = norm_menu else { return false };
                if Some(mname) == first_menu {
                    return false;
                }
                group_menus.get(mg).is_some_and(|ms| !ms.is_empty() && !ms.contains(mname))
            };
            let mut missing: Vec<(i64, String)> = menu_min.iter()
                .filter(|(mg, _)| !present_groups.contains(mg.as_str()) && !is_other_mode_only(mg.as_str()))
                .map(|(mg, ord)| (*ord, mg.clone()))
                .collect();
            missing.sort();
            if !missing.is_empty() {
                let mut anchors: Vec<Option<i64>> = out.iter().map(|(g_name, fam, rows)| {
                    if *fam {
                        return None;
                    }
                    if let Some(lead) = rows.iter().map(|r| &r[0]).find(|s| s.placed()) {
                        let (ct, cg) = (menu_rows::camera_tab(lead), menu_rows::camera_group(lead));
                        if ct == tab {
                            if let Some(&ord) = menu_min.get(cg) {
                                return Some(ord);
                            }
                        }
                    }
                    menu_min.get(g_name).copied()
                }).collect();
                for (ord, mg) in missing {
                    let fallback = anchors.iter().rposition(Option::is_some)
                        .map_or_else(|| out.iter().position(|(_, fam, _)| !*fam).unwrap_or(out.len()), |i| i + 1);
                    let pos = anchors.iter().position(|a| a.is_some_and(|v| v > ord)).unwrap_or(fallback);
                    out.insert(pos, (mg, false, Vec::new()));
                    anchors.insert(pos, Some(ord));
                }
            }
        }
        out
    }

    /// Whether a group's rows are laid out as on the camera: the definition places its settings (`row`) and Settings
    /// does not ask for the flat list. A definition that places none has the flat list only, and no switch.
    pub(crate) fn camera_layout(&self) -> bool {
        !self.prefs.flat_list && self.places()
    }

    /// Whether the definition places any of its settings on the camera's rows (the layout switch is offered then).
    pub(crate) fn places(&self) -> bool {
        self.schema.settings.iter().any(|s| s.placed())
    }

    /// A group's rows as drawn: as on the camera (`menu_rows::lay_out`), or the flat list in the definition's order.
    #[cfg(test)]
    pub(crate) fn group_lines(&self, rows: &[Vec<Setting>]) -> Vec<Line> {
        if self.camera_layout() {
            menu_rows::lay_out(rows, &[], true)
        } else {
            (0..rows.len()).map(|index| Line::Row { index, depth: 0 }).collect()
        }
    }

    /// A group's rows laid out with its `Schema::menu` entries for `(tab, group)` in `menu`.
    pub(crate) fn group_lines_for(&self, menu: Option<&str>, tab: &str, group: &str, rows: &[Vec<Setting>]) -> Vec<Line> {
        if self.camera_layout() {
            menu_rows::lay_out(rows, &self.group_menu_in(menu, tab, group, rows), true)
        } else {
            (0..rows.len()).map(|index| Line::Row { index, depth: 0 }).collect()
        }
    }

    /// The definition's camera menu rows of `(tab, group)` (or the camera tab/group of `rows`' placed settings)
    /// filtered by `menu` when provided.
    pub(crate) fn group_menu_in(&self, menu: Option<&str>, tab: &str, group: &str, rows: &[Vec<Setting>]) -> Vec<MenuRow> {
        let (t, g) = if let Some(s) = rows.iter().map(|r| &r[0]).find(|s| s.placed()) {
            (menu_rows::camera_tab(s), menu_rows::camera_group(s))
        } else {
            (tab, group)
        };
        let norm_menu = menu.filter(|m| self.menu_named(m).is_some());
        self.schema.menu.iter().filter(|m| {
            m.tab == t && m.group == g
                && norm_menu.is_none_or(|mn| m.menus.is_empty() || m.menus.iter().any(|x| x == mn))
        }).cloned().collect()
    }

    /// The definition's camera menu rows of `(tab, group)` for the currently shown menu.
    pub(crate) fn group_menu_for(&self, tab: &str, group: &str, rows: &[Vec<Setting>]) -> Vec<MenuRow> {
        let shown = self.menu_shown();
        self.group_menu_in(shown.as_deref(), tab, group, rows)
    }

    /// `Rc`-cached version of `view_lines` for a resting group under `!self.only_changed`.
    pub(crate) fn cached_view_lines(&self, tab: &str, group: &str, rows: &[Vec<Setting>]) -> std::rc::Rc<Vec<Line>> {
        if self.only_changed {
            return std::rc::Rc::new(self.view_lines(tab, group, rows));
        }
        let tg_key = self.tab_groups_key(self.target, self.menu_shown().as_deref(), tab, &self.search);
        let key: ViewLinesKey = (tg_key, group.to_string(), rows.len());
        if let Some((_, cached)) = self.caches.menus_cache.borrow().view_lines.iter().find(|(k, _)| *k == key) {
            return cached.clone();
        }
        let built = std::rc::Rc::new(self.view_lines(tab, group, rows));
        let mut cache = self.caches.menus_cache.borrow_mut();
        if cache.view_lines.len() >= VIEW_LINES_KEPT {
            cache.view_lines.remove(0);
        }
        cache.view_lines.push((key, built.clone()));
        built
    }

    pub(crate) fn view_lines(&self, tab: &str, group: &str, rows: &[Vec<Setting>]) -> Vec<Line> {
        if self.camera_layout() {
            // the off-menu entry holds only settings the definition places on no row: drawn flat
            let off = tab == self.schema.camera.text.off_menu_name()
                || (!rows.is_empty() && rows.iter().all(|r| !r[0].placed()));
            if off {
                return (0..rows.len()).map(|index| Line::Row { index, depth: 0 }).collect();
            }
            let full = menu_rows::lay_out(rows, &self.group_menu_for(tab, group, rows), self.prefs.show_no_record);
            // Family parameters (`on_page` or `sub_choices`) whose owner row is present in `rows` drill down
            // from that owner row instead of flooding the resting group list. Unplaced rows (under `Line::More`)
            // also stay out of the resting camera view, and any now-empty headings/`Mode`/`More` stubs are pruned.
            let drill_hidden = |index: usize| -> bool {
                let s = &rows[index][0];
                self.is_family(s) && s.placed() && rows.iter().any(|o| {
                    let own = &o[0];
                    !self.is_family(own) && menu_rows::is_own(own) && (s.page_of(own) || s.same_row(own))
                })
            };
            let kept: Vec<Line> = full.into_iter()
                .filter(|l| match l {
                    Line::Row { index, .. } => rows[*index][0].placed() && !drill_hidden(*index),
                    _ => true,
                })
                .collect();
            Self::prune_empty_lines(kept)
        } else {
            (0..rows.len()).map(|index| Line::Row { index, depth: 0 }).collect()
        }
    }

    /// Drop headings, `Mode` dividers, and `More` dividers left without any concrete leaf (`Row`, `Screen`, or
    /// `NoRecord`) beneath them after `view_lines` filters out unplaced or drilled-in family rows.
    fn prune_empty_lines(lines: Vec<Line>) -> Vec<Line> {
        let is_leaf = |l: &Line| matches!(l, Line::Row { .. } | Line::Screen { .. } | Line::NoRecord { .. });
        let mut out = Vec::with_capacity(lines.len());
        for (i, l) in lines.iter().enumerate() {
            let keep = match l {
                Line::Heading { depth, .. } => lines[i + 1..].iter().take_while(|m| match m {
                    Line::Mode(_) | Line::More => false,
                    Line::Heading { depth: d, .. }
                    | Line::Row { depth: d, .. }
                    | Line::Screen { depth: d, .. }
                    | Line::NoRecord { depth: d, .. } => *d > *depth,
                }).any(is_leaf),
                Line::Mode(_) => lines[i + 1..].iter().take_while(|m| !matches!(m, Line::Mode(_) | Line::More)).any(is_leaf),
                Line::More => lines[i + 1..].iter().any(|m| matches!(m, Line::Row { .. } | Line::Screen { .. })),
                _ => true,
            };
            if keep {
                out.push(l.clone());
            }
        }
        out
    }

    fn fold_keys_for_all_tabs(&self, expanded: bool) -> std::collections::HashSet<String> {
        let mut out = std::collections::HashSet::new();
        if !self.camera_layout() {
            return out;
        }
        let clean_mode = !self.prefs.flat_list;
        let shown = self.menu_shown();
        let menu_names: Vec<Option<String>> = if self.menus().is_empty() {
            vec![None]
        } else {
            self.menus().iter().map(|m| Some(m.name.clone())).collect()
        };
        let tabs = self.menu_tabs();
        for menu in &menu_names {
            for tab in &tabs {
                let groups = self.tab_groups_in_shared(self.target, menu.as_deref(), tab, "", false);
                for (gname, family, rows) in groups.iter() {
                    if *family {
                        continue;
                    }
                    let lines = if menu.is_none() || menu.as_deref() == shown.as_deref() {
                        self.cached_view_lines(tab, gname, rows)
                    } else {
                        std::rc::Rc::new(self.view_lines(tab, gname, rows))
                    };
                    let ui_spec = self.schema.camera.ui.as_ref();
                    for (li, l) in lines.iter().enumerate() {
                        if expanded {
                            if let Line::Screen { index, .. } = l {
                                let s = &rows[*index][0];
                                out.insert(Self::fold_key(tab, gname, &Self::screen_id(s)));
                                out.insert(Self::fold_key(tab, gname, &Self::also_id(s)));
                            }
                        } else {
                            let ids: Vec<Vec<String>> = match l {
                                Line::Heading { path, at, .. } => vec![menu_rows::fold_id(path, at)],
                                Line::Row { index, depth } => {
                                    let mut ids: Vec<Vec<String>> = menu_rows::own_row_fold_id(&lines, rows, li).into_iter().collect();
                                    if clean_mode && *depth == 0
                                        && crate::pages::image_quality::single_slot_image_quality_block(&lines, rows, li, ui_spec).is_some()
                                    {
                                        let iq_lbl = ui_spec.and_then(|u| u.image_quality.as_ref()).and_then(|q| q.heading.as_deref()).unwrap_or("Image Quality");
                                        ids.push(menu_rows::fold_id(&[iq_lbl.into()], &rows[*index][0].row_at));
                                    }
                                    ids
                                }
                                _ => Vec::new(),
                            };
                            for id in ids {
                                out.insert(Self::fold_key(tab, gname, &id));
                            }
                        }
                    }
                }
            }
        }
        out
    }

    /// Every fold key of the camera layout (`fold_key`): each heading's and each own row's that holds records under it,
    /// over every tab's groups (and every menu when the definition defines several). The fold state a definition starts
    /// with when none was kept for it — every opener folded, so each group opens as the camera's flush top rows.
    pub(crate) fn all_fold_keys(&self) -> std::collections::HashSet<String> {
        self.fold_keys_for_all_tabs(false)
    }

    /// The fold keys needed to start every screen and `"Also kept"` section open (since `Line::Screen` inverts
    /// `self.folded`: key present = open).
    pub(crate) fn all_expanded_fold_keys(&self) -> std::collections::HashSet<String> {
        self.fold_keys_for_all_tabs(true)
    }

    /// Fill or clear secondary view fold sets (`all_closed`, `matrix_closed`, `mem_closed`, inline & record folds).
    fn set_secondary_folds(&mut self, collapse: bool) {
        if collapse {
            self.detail_nav.inline_fold_cmd.set(Some(false));
            self.head_fold = Some(true);
            let groups = self.all_edit_groups_shared();
            for g in groups.iter() {
                self.all_closed.insert((g.tab.clone(), String::new()));
                self.all_closed.insert((g.tab.clone(), g.group.clone()));
                let lead_refs: Vec<&Setting> = g.rows.iter().map(|r| &r[0]).collect();
                for sub in Self::resolve_group_sub_sections(&g.group, &lead_refs, self.schema.camera.ui.as_ref()).into_iter().flatten() {
                    self.all_closed.insert((g.tab.clone(), format!("{}\0{sub}", g.group)));
                }
                if self.camera_layout() {
                    let lines = self.cached_view_lines(&g.tab, &g.group, &g.group_rows);
                    for l in lines.iter() {
                        if let Line::Heading { path, at, .. } = l {
                            self.all_closed.insert((g.tab.clone(), format!("{}\0{}", g.group, menu_rows::fold_id(path, at).join("/"))));
                        }
                    }
                }
            }
            if matches!(self.view, View::All) && self.all_head.is_none() {
                let active_tab = groups.iter().find(|g| {
                    g.rows.iter().any(|r| {
                        self.item_key.as_deref().is_some_and(|k| r[0].key == k)
                            || (Some(&g.group) == self.group.as_ref() && self.item.as_ref() == Some(&r[0].name))
                    })
                }).or_else(|| groups.first()).map(|g| g.tab.clone());
                if let Some(t) = active_tab {
                    self.all_head = Some((t, String::new()));
                    self.item = None;
                    self.item_key = None;
                    self.all_scroll_to = true;
                }
            }
            let mem_groups: Vec<String> = self.matrix_rows_shared("", None).iter()
                .filter(|r| r.2[0].in_sets)
                .map(|(t, g, _)| format!("{t} > {g}"))
                .collect();
            self.cmp_mem.mem_closed.extend(mem_groups);
            if self.primary_doc().is_some() {
                let rows = self.compare_rows(None, &self.compare_key(), "");
                let mut group_slice: Vec<crate::pages::compare::Row> = Vec::new();
                let mut last_tg: Option<(String, String)> = None;
                let ui_ref = self.schema.camera.ui.as_ref();
                fn flush_subs(
                    closed: &mut std::collections::HashSet<(String, String)>,
                    slice: &mut Vec<crate::pages::compare::Row>,
                    tg: Option<(String, String)>,
                    ui_spec: Option<&camset_editor::schema::CameraUi>,
                ) {
                    if let Some((t, g)) = tg.filter(|(_, g)| !g.is_empty()) {
                        for sub in App::resolve_rows_sub_sections(slice, ui_spec).into_iter().flatten() {
                            closed.insert((t.clone(), format!("{g}\0{sub}")));
                        }
                    }
                    slice.clear();
                }
                for row in rows.iter() {
                    let (t, g, _) = row;
                    self.cmp_mem.matrix_closed.insert((t.clone(), String::new()));
                    if !g.is_empty() {
                        self.cmp_mem.matrix_closed.insert((t.clone(), g.clone()));
                    }
                    let cur_tg = (t.clone(), g.clone());
                    if last_tg.as_ref() != Some(&cur_tg) {
                        flush_subs(&mut self.cmp_mem.matrix_closed, &mut group_slice, last_tg.replace(cur_tg), ui_ref);
                    }
                    group_slice.push(row.clone());
                }
                flush_subs(&mut self.cmp_mem.matrix_closed, &mut group_slice, last_tg, ui_ref);
            }
        } else {
            self.all_closed.clear();
            self.cmp_mem.matrix_closed.clear();
            self.cmp_mem.mem_closed.clear();
            self.detail_nav.inline_fold_cmd.set(Some(true));
            self.head_fold = Some(false);
        }
    }

    /// Apply the effective Expert open-fold policy for the current file/camera without overwriting saved folds.
    pub(crate) fn apply_open_fold_policy(&mut self) {
        match self.effective_menu_open_mode() {
            MenuOpenMode::Remember => {
                self.folded = self.restore_remembered_folds();
            }
            MenuOpenMode::Expanded => {
                self.folded = self.all_expanded_fold_keys();
                self.set_secondary_folds(false);
            }
            MenuOpenMode::Collapsed => {
                self.folded = self.all_fold_keys();
                self.set_secondary_folds(true);
            }
        }
        self.keep_selection_visible_after_fold();
    }

    /// One-shot expand or collapse of every tab, group, menu heading, screen, and secondary list across the entire file.
    pub(crate) fn fold_entire_file(&mut self, collapse: bool) {
        self.folded = if collapse {
            self.all_fold_keys()
        } else {
            self.all_expanded_fold_keys()
        };
        self.set_secondary_folds(collapse);
        self.keep_selection_visible_after_fold();
        if self.effective_menu_open_mode() == MenuOpenMode::Remember {
            self.remember_folds();
        }
    }

    /// If the currently selected row in a `View::Tab` group became hidden by a fold, move selection to the nearest
    /// visible row (or its enclosing heading).
    fn keep_selection_visible_after_fold(&mut self) {
        let View::Tab(tab) = self.view.clone() else { return };
        let groups = self.tab_groups_shared(&tab);
        let Some((gname, family, rows)) = groups.iter().find(|(n, _, _)| Some(n) == self.group.as_ref()).or(groups.first()) else { return };
        if *family {
            return;
        }
        let lines = self.cached_view_lines(&tab, gname, rows);
        let hidden = menu_rows::hidden(&lines, rows, |p| self.folded.contains(&Self::fold_key(&tab, gname, p)));
        let cur = Self::pick_row(rows, self.item.as_ref(), self.item_key.as_ref());
        if let Some(at) = lines.iter().position(|l| matches!(l, Line::Row { index, .. } | Line::Screen { index, .. } if Some(*index) == cur)).filter(|&a| hidden[a]) {
            let shown = |a: &usize| !hidden[*a] && matches!(lines[*a], Line::Row { .. } | Line::Screen { .. });
            let near = (0..at).rev().find(shown).or_else(|| (at..lines.len()).find(shown));
            let row = near.and_then(|a| match lines[a] { Line::Row { index, .. } | Line::Screen { index, .. } => Some(rows[index][0].clone()), _ => None });
            self.select(None, Some(gname.clone()), row.as_ref().map(|s| (s.name.as_str(), s.key.as_str())));
            if row.is_none() {
                self.item_head = (0..at).rev().find_map(|a| match &lines[a] { Line::Heading { path, at: places, .. } if !hidden[a] => Some(menu_rows::fold_id(path, places)), _ => None });
            }
        }
    }

    /// The row the selection names: the one called `item`, and of two so called, the one holding `item_key`.
    pub(crate) fn pick_row(rows: &[Vec<Setting>], item: Option<&String>, key: Option<&String>) -> Option<usize> {
        let item = item?;
        let named: Vec<usize> = (0..rows.len()).filter(|&i| &rows[i][0].name == item).collect();
        named.iter().copied().find(|&i| named.len() > 1 && key.is_some_and(|k| rows[i].iter().any(|s| &s.key == k))).or(named.first().copied())
    }

    /// A folded heading's name in `folded`: its tab, group and labels. `menu_rows::fold_key` makes it, so the key the
    /// view folds by and the key the preferences keep (`menu_rows::Folds`) are one function and can never drift.
    pub(crate) fn fold_key(tab: &str, group: &str, path: &[String]) -> String {
        menu_rows::fold_key(tab, group, path)
    }

    /// Each setting's position in the camera's order across the tabs (by key): the tabs as the Menu column lists
    /// them, a tab's groups as `tab_groups` orders them, a group's rows as `menu_rows::lay_out` lays them out (linked
    /// records share their row's). Worked out once per definition, over every setting.
    pub(crate) fn menu_rank(&self) -> MenuRank {
        if let Some((generation, rank)) = &*self.caches.rank_cache.borrow() {
            if *generation == self.schema_gen {
                return rank.clone();
            }
        }
        let rank = std::rc::Rc::new(self.rank_over(&self.schema.settings, None));
        *self.caches.rank_cache.borrow_mut() = Some((self.schema_gen, rank.clone()));
        rank
    }

    /// `menu_rank` of the settings `list` (the definition's, or one menu's as it lays them out), by key.
    pub(crate) fn rank_over(&self, list: &[Setting], menu: Option<&str>) -> std::collections::HashMap<String, i64> {
        let tab_idx = |t: &str| self.schema.tabs.iter().position(|x| x == t).unwrap_or(usize::MAX);
        let mut groups: BTreeMap<(usize, String, i64, String), Vec<Setting>> = BTreeMap::new();
        let mut first: std::collections::HashMap<(String, String), i64> = Default::default();
        let mut memo: std::collections::HashMap<String, String> = std::collections::HashMap::new();
        for s in list {
            // as on the camera: in the tab that holds its row (`menu_rows::camera_tab`) and the group that shows it
            // (`camera_group_memo`: the group of the row the camera reaches a family's setting from), as `groups_of`
            // buckets them, so the ranks and the rows drawn agree
            let (t, g) = (menu_rows::camera_tab(s).to_string(), self.camera_group_memo(s, &mut memo));
            let at = *first.entry((t.clone(), g.clone())).or_insert(s.order);
            groups.entry((tab_idx(&t), t, at, g)).or_default().push(s.clone());
        }
        // a tab's groups as `tab_groups` orders them: the camera's order, and a family's group of its own ahead of
        // it - one only the settings the camera's menus do not hold are left in, since as on the camera a family's
        // settings are rows of the group whose row opens them (`camera_group_memo`)
        let family = |g: &str| self.schema.camera.families.iter().any(|f| !f.prefix.is_empty() && g.starts_with(&f.prefix));
        let mut groups: Vec<_> = groups.into_iter().collect();
        groups.sort_by_cached_key(|((t, _, order, name), items)| (*t, !family(name) || items.iter().any(Setting::on_page), menu_rows::group_key(*order, name, items)));
        let mut rank = std::collections::HashMap::new();
        let mut n = 0i64;
        for ((_, t, _, _), items) in groups {
            let mut rows: Vec<Vec<Setting>> = Vec::new();
            for s in items {
                match rows.iter_mut().find(|r| r[0].links_with(&s)) {
                    Some(r) => r.push(s),
                    None => rows.push(vec![s]),
                }
            }
            let firsts: Vec<&Setting> = rows.iter().map(|r| &r[0]).collect();
            let g_name = rows.first().and_then(|r| r.first()).map(menu_rows::camera_group).unwrap_or("");
            // the laid-out order; a screen's line brings its panes' and also-kept rows with it, right after its
            // master's, which `order` alone would leave out (they are no lines of their own)
            let lines = self.group_lines_for(menu, &t, g_name, &rows);
            let mut seq: Vec<usize> = Vec::new();
            for l in &lines {
                match l {
                    Line::Row { index, .. } => seq.push(*index),
                    Line::Screen { index, .. } => {
                        seq.push(*index);
                        for p in menu_rows::screen_panes(&rows[*index][0], &rows) {
                            seq.extend(p.rows);
                        }
                        seq.extend(menu_rows::also_kept(&rows[*index][0], &rows));
                    }
                    _ => {}
                }
            }
            for i in seq {
                for s in &rows[i] {
                    rank.entry(s.key.clone()).or_insert(n);
                }
                n += 1;
                // the sub-choices shown beside its options, right after it, as its detail panel lists them
                for (sub, _) in menu_rows::sub_choices(&rows[i][0], firsts.iter().copied()) {
                    for s in rows.iter().find(|r| r[0].key == sub.key).into_iter().flatten() {
                        rank.entry(s.key.clone()).or_insert(n);
                    }
                    n += 1;
                }
            }
        }
        rank
    }

    /// Where a setting comes in its tab, to sort by beside the tab's position: its place in the camera's order when
    /// the rows are laid out as on the camera (`menu_rank`; in the menu the window shows, that menu's: `rank_in`),
    /// else its `order`, as the flat list has it.
    pub(crate) fn menu_at(&self) -> impl Fn(&Setting) -> i64 + use<> {
        let rank = match self.menu_shown() {
            Some(m) => Some(self.rank_in(&m, &self.bind_for(self.target))),
            None => self.camera_layout().then(|| self.menu_rank()),
        };
        move |s: &Setting| rank.as_ref().and_then(|r| r.get(&s.key).copied()).unwrap_or(s.order)
    }

    /// The camera's order in menu `menu` (`menu_rank` over the settings it lists, `listed`), by the key of each of the
    /// definition's settings it shows: a setting whose row shows a copy, and a copy shown in its setting's row, at
    /// that row's place. A setting the menu does not list has none.
    pub(crate) fn rank_in(&self, menu: &str, bind: &Bind) -> MenuRank {
        let key: MenuKey = (self.schema_gen, menu.to_string(), bind.clone(), (self.expert_mode_copies(), self.expert_hidden_settings()));
        if let Some((_, r)) = self.caches.menus_cache.borrow().ranks.iter().find(|(k, _)| *k == key) {
            return r.clone();
        }
        let listed = self.listed(menu, bind);
        let mut rank = self.rank_over(&listed.rows, Some(menu));
        for (k, &i) in &listed.by_key {
            if let Some(&r) = rank.get(&listed.rows[i].key) {
                rank.entry(k.clone()).or_insert(r);
            }
        }
        let rank = std::rc::Rc::new(rank);
        let mut cache = self.caches.menus_cache.borrow_mut();
        if cache.ranks.len() >= MENUS_KEPT { cache.ranks.remove(0); }
        cache.ranks.push((key, rank.clone()));
        rank
    }

    /// Lay a group's rows out as on the camera or as a flat list (Settings' "As on the camera" / "Flat list"),
    /// remembered. The orders worked out for the other layout are let go.
    pub(crate) fn set_flat_list(&mut self, flat: bool) {
        if self.prefs.flat_list != flat {
            self.prefs.flat_list = flat;
            self.prefs.save();
            self.sub_view = None;
            self.caches.rows_cache.borrow_mut().clear();
            // When switching back from a standalone Flat-list family table to camera layout, land in that
            // family's home group rather than jumping to a stale `item_key` from another tab.
            if !flat && matches!(self.view, View::Tab(_)) {
                if let Some(home) = self.group.as_deref().and_then(|g| {
                    self.schema.camera.families.iter()
                        .find(|f| !f.prefix.is_empty() && f.title == g)
                        .and_then(|f| self.family_home(&f.prefix, self.schema.settings.iter()))
                        .map(str::to_string)
                }) {
                    self.select(None, Some(home), None);
                    return;
                }
            }
            // the setting chosen stays chosen, in the group that shows it in this layout
            let chosen = self.item_key.as_ref().and_then(|k| self.schema.settings.iter().find(|s| &s.key == k));
            if let Some((g, v, s)) = chosen.filter(|s| self.item.as_ref() == Some(&s.name)).map(|s| (self.shown_group_of(s), self.view_of(s), s.clone())) {
                // and on the page that shows it in this layout (in or out of the entry for what the menus do not hold)
                let view = matches!(self.view, View::Tab(_)).then_some(v);
                self.select(view, Some(g), Some((&s.name, &s.key)));
            }
        }
    }

    /// Settings' "Show rows the file does not hold": whether the camera's layout also draws the camera menu rows no
    /// setting's row claims (`Line::NoRecord`). The rows keep their indexes either way, so a choice stays as it is.
    pub(crate) fn set_show_no_record(&mut self, show: bool) {
        if self.prefs.show_no_record != show {
            self.prefs.show_no_record = show;
            self.prefs.save();
        }
    }

    /// Settings matching the search box, in the scope the switch says ("All tabs", or "This tab": the entry the
    /// window showed before the search page, `search_scope_tab`), as `search_hits_in` orders them for the window.
    pub(crate) fn search_hits(&self) -> Vec<Setting> {
        self.search_hits_in(self.target, self.menu_shown().as_deref(), &self.search, self.search_scope_tab()).into_iter().map(|(s, _)| s).collect()
    }

    /// The Menu entry the window showed before its search page, while it is one the Menu lists now (a stale name
    /// from another definition counts as none): the entry the search's "This tab" scopes to. None with no tab
    /// context - a page that is no tab was shown last, or none yet.
    pub(crate) fn search_tab_context(&self) -> Option<&str> {
        let tabs = self.menu_tabs();
        self.prefs.search_tab.as_deref().filter(|t| tabs.iter().any(|x| x == t))
    }

    /// The entry the search is scoped to: "This tab" (`search_tab_context`) while the preference says so, None
    /// while it says "All tabs" - and None with no tab context, so "This tab" then falls back to every tab.
    pub(crate) fn search_scope_tab(&self) -> Option<&str> {
        (!self.prefs.search_all_tabs).then(|| self.search_tab_context()).flatten()
    }

    /// The search's scope switch: "All tabs" (true, the default) or "This tab" (`search_scope_tab`). Kept in the
    /// preferences, for the window and the web page alike.
    pub(crate) fn set_search_all_tabs(&mut self, all: bool) {
        if self.prefs.search_all_tabs != all {
            self.prefs.search_all_tabs = all;
            self.prefs.save();
        }
    }

    /// The settings matching `q` (name, group or value label) visible in set `target` across every tab and menu
    /// (live settings for `target == 0`, memory-kept settings for `target != 0`), paired with the menu a click on it
    /// opens while the Menu shows menu `now` (`jump_place`; None without menus). With `tab`, only the hits of that
    /// Menu entry (the entry's own predicate, `in_entry`, as the window and the page restrict identically). The
    /// window's and page's search alike.
    pub(crate) fn search_hits_in(&self, target: usize, now: Option<&str>, q: &str, tab: Option<&str>) -> Vec<(Setting, Option<String>)> {
        let q = Self::query(q);
        if q.is_empty() { return Vec::new(); }
        let mut seen = std::collections::HashSet::new();
        let in_entry = self.in_entry(tab);
        let tab_idx = |t: &str| self.schema.tabs.iter().position(|x| x == t).unwrap_or(99);
        let list: Vec<Setting> = self.schema.settings.iter()
            .filter(|s| (if target != 0 { s.in_sets } else { s.area == "global" }) && Self::matches_query(s, &q) && (self.expert_hidden_settings() || !Self::expert_only(s)))
            .filter(|s| in_entry(s))
            .filter(|s| seen.insert((s.tab.clone(), s.name.clone())))
            .cloned().collect();
        if self.menus().is_empty() {
            let at = self.menu_at();
            let mut list = list;
            list.sort_by_key(|s| (tab_idx(self.layout_tab(s)), at(s)));
            return list.into_iter().map(|s| (s, None)).collect();
        }
        let menu_idx = |m: &Option<String>| m.as_ref().and_then(|m| self.menus().iter().position(|x| &x.name == m)).unwrap_or(usize::MAX);
        type Hit = ((usize, usize, i64), (Setting, Option<String>));
        let mut hits: Vec<Hit> = list.into_iter().map(|s| {
            let menu = self.jump_place(&s, target, now).0;
            let (tab, at) = match &menu {
                Some(m) => {
                    let shown = self.listed_record(&s, target, m);
                    let rank = self.rank_in(m, &self.bind_for(target));
                    (tab_idx(self.layout_tab(&shown)), rank.get(&s.key).copied().unwrap_or(s.order))
                }
                None => (tab_idx(self.layout_tab(&s)), s.order),
            };
            ((menu_idx(&menu), tab, at), (s, menu))
        }).collect();
        hits.sort_by_key(|(k, _)| *k);
        hits.into_iter().map(|(_, h)| h).collect()
    }

    /// The search's hits grouped for the views that draw them ("Search (c)"): consecutive hits of one place - the
    /// `where_in` words in the menu each hit opens in - under those words, in `search_hits_in`'s order, `tab`
    /// scoping as there. The window's search page draws each group under a heading of its words, and the web
    /// page's search (`web_search`) names its groups by them, so the two cannot drift.
    pub(crate) fn search_groups_in(&self, target: usize, now: Option<&str>, q: &str, tab: Option<&str>) -> Vec<MenuSearchGroup> {
        let mut groups: Vec<MenuSearchGroup> = Vec::new();
        let show_noc = self.expert_hidden_settings();
        for (s, m) in self.search_hits_in(target, now, q, tab) {
            if !show_noc && s.not_on_camera() {
                continue;
            }
            let m = m.or_else(|| now.map(str::to_string));
            let at = self.where_in(&s, target, m.as_deref());
            match groups.last_mut().filter(|g| g.0 == at) {
                Some(g) => g.1.push((s, m)),
                None => groups.push((at, vec![(s, m)])),
            }
        }
        groups
    }

    /// Edit's line under a live-settings search that finds settings only the memories keep, saying how many match and
    /// how to see them. None when editing a memory (`target != 0`) or when none matches.
    pub(crate) fn edit_memory_note(&self, q: &str, target: usize) -> Option<String> {
        let q = Self::query(q);
        if q.is_empty() || target != 0 {
            return None;
        }
        let mut seen = std::collections::HashSet::new();
        let n = self.schema.settings.iter()
            .filter(|s| s.area == "set" && s.in_sets && (self.expert_hidden_settings() || !Self::expert_only(s)) && Self::matches_query(s, &q))
            .filter(|s| seen.insert((s.tab.as_str(), s.name.as_str())))
            .count();
        (n > 0).then(|| format!("{n} setting(s) that match are kept only in the memories: pick a memory in Editing to see them."))
    }

    /// Open the page an option opens on the camera, by a setting on it (`menu_rows::Page::key`): a jump to that
    /// setting (`go_to`), so the tab and the group that show it open with the page's first row chosen - as on the
    /// camera the group of the row whose option opens the page, with the headings above that row unfolded
    /// (`menu_view`), and in the flat list the family's table that holds it; in the menu that shows it.
    pub(crate) fn open_page_of(&mut self, key: &str) {
        let Some(s) = self.schema.settings.iter().find(|s| s.key == key).cloned() else { return };
        self.go_to(&s);
    }

    /// Snapshot of the current Edit location for the Back / Forward navigation stack.
    pub(crate) fn nav_current(&self) -> NavEntry {
        NavEntry {
            view: self.view.clone(),
            menu: self.menu.as_ref().map(|m| m.name.clone()),
            group: self.group.clone(),
            item: self.item.clone(),
            item_key: self.item_key.clone(),
            item_head: self.item_head.clone(),
            sub_view: self.sub_view.clone(),
        }
    }

    /// Push the current Edit location onto the Back stack before moving elsewhere.
    pub(crate) fn nav_record_before_change(&mut self) {
        if !self.nav_tracking || self.mode != Mode::Edit {
            return;
        }
        let cur = self.nav_current();
        if self.nav_back.last() == Some(&cur) {
            return;
        }
        self.nav_back.push(cur);
        if self.nav_back.len() > 64 {
            self.nav_back.remove(0);
        }
        self.nav_forward.clear();
    }

    fn nav_apply(&mut self, entry: NavEntry) {
        self.nav_tracking = false;
        let opened = self.doc.as_ref().map_or(0, |d| d.opened);
        if let Some(name) = entry.menu.filter(|n| self.menu_named(n).is_some()) {
            self.menu = Some(MenuChoice { name, target: self.target, opened });
        }
        self.sub_view = entry.sub_view;
        self.all_head = None;
        self.select(Some(entry.view), entry.group, entry.item.as_deref().zip(entry.item_key.as_deref()));
        if entry.item.is_none() {
            self.item_head = entry.item_head;
        }
        self.focus = Focus::Items;
        self.nav_tracking = true;
    }

    /// Navigate Back in Edit history (`nav_back`), returning true when location changed.
    pub(crate) fn nav_go_back(&mut self) -> bool {
        while let Some(prev) = self.nav_back.pop() {
            let cur = self.nav_current();
            if prev != cur {
                self.nav_forward.push(cur);
                self.nav_apply(prev);
                return true;
            }
        }
        false
    }

    /// Navigate Forward in Edit history (`nav_forward`), returning true when location changed.
    pub(crate) fn nav_go_forward(&mut self) -> bool {
        while let Some(next) = self.nav_forward.pop() {
            let cur = self.nav_current();
            if next != cur {
                self.nav_back.push(cur);
                self.nav_apply(next);
                return true;
            }
        }
        false
    }

    /// Choose a row in the window, the one way every site chooses or clears one (a jump, a click on a row or a group,
    /// the arrow keys, My Menu's page, a menu picked, another set edited): the page `view` (None: the page shown
    /// stays), the group `group`, and the row `row` by its name and key together (None: no row chosen), no option's
    /// box marked. The name and the key then always name one row, which is what `follow_selection` acts on.
    pub(crate) fn select(&mut self, view: Option<View>, group: Option<String>, row: Option<(&str, &str)>) {
        let next_key = row.map(|(_, k)| k.to_string());
        if next_key != self.item_key {
            self.detail_nav.detail_scrolled.set(false);
            self.detail_nav.detail_cursor.set(None);
            self.detail_nav.detail_sub_cursor.set(None);
            self.detail_nav.detail_pane_sub.set(false);
            self.detail_nav.detail_sub_kind.set(DetailSubKind::None);
        }
        if view.is_some() || group.as_ref() != self.group.as_ref() || row.is_some() {
            self.item_strip = None;
        }
        if let Some(v) = view {
            self.view = v;
        }
        self.group = group;
        (self.item, self.item_key) = row.map_or((None, None), |(n, k)| (Some(n.to_string()), Some(k.to_string())));
        self.item_line = None;
        self.item_head = None;
        self.item_no_record = None;
        self.sub_focus = None;
    }

    /// The row camera menu `menu` shows for the definition's setting `s` (or a copy of it) in set `target`, where that
    /// menu lists the setting's row (`menus_of`), as it lays it out (`listed_record`; outside Expert mode the row of the
    /// setting, whichever record it shows there). None where the menu does not list it. Where a picked menu, another
    /// set edited or Compare's Open in Edit keeps the row chosen.
    pub(crate) fn row_in_menu(&self, s: &Setting, target: usize, menu: &str) -> Option<Setting> {
        let d = self.def_of(s);
        let row = if self.expert_mode_copies() { d } else { self.main_of(d).unwrap_or(d) };
        self.menus_of(d).iter().any(|m| m == menu).then(|| self.listed_record(row, target, menu))
    }

    /// The pages `s`'s options open on the camera (`menu_rows::pages`: Picture Profile's PP1…), in the set edited; of a
    /// setting laid out for a menu, in that menu.
    pub(crate) fn option_pages(&self, s: &Setting) -> Vec<menu_rows::Page> {
        if !menu_rows::is_own(s) {
            return Vec::new();
        }
        match s.shown_in.as_deref().filter(|m| self.menu_named(m).is_some()) {
            Some(m) => {
                let listed = self.listed(m, &self.bind_for(self.target));
                let in_set = self.target != 0;
                let in_entry = self.in_entry(None);
                menu_rows::pages(s, listed.rows.iter().filter(|o| self.listed_row_visible(o, in_set, &in_entry)))
            }
            None => menu_rows::pages(s, self.settings_in(self.target, None)),
        }
    }

    /// Open a setting in its menu, as a click on an item of the My Menu page does: `go_to`.
    pub(crate) fn open_in_menu(&mut self, s: &Setting) {
        self.go_to(s);
    }

    /// A jump to setting `s` in the window, the way every jump goes: the menu that shows it (`jump_place`, where the
    /// Menu shows the camera's menus), the page that shows its tab (`shown_view`), its group (a family's by its title:
    /// `shown_group`) and its row chosen, as that menu lays it out (`listed_record`: of a setting the camera keeps a copy
    /// of per shooting mode, the row that shows it). Changes no record.
    pub(crate) fn go_to(&mut self, s: &Setting) {
        self.nav_record_before_change();
        self.switch_menu_for(s);
        let shown = match self.menu_shown() { Some(m) => self.listed_record(s, self.target, &m), None => s.clone() };
        let entry = self.entry_here(&shown);
        let group = self.group_here(&shown);
        self.sub_view = if self.camera_layout() && self.is_family(&shown) {
            if let (true, Some(opt), Some(own)) = (
                shown.placed(),
                shown.under_option.as_deref(),
                self.owner_of_family_setting(self.target, self.menu_shown().as_deref(), &shown),
            ) {
                Some(GroupSubView::OptionPage {
                    tab: entry.clone(),
                    group: group.clone(),
                    owner_key: own.key.clone(),
                    owner_name: own.name.clone(),
                    option: opt.to_string(),
                })
            } else {
                self.family_title_of(&shown).map(|family_title| GroupSubView::FamilyTable {
                    tab: entry.clone(),
                    group: group.clone(),
                    family_title: family_title.to_string(),
                })
            }
        } else {
            None
        };
        // of two rows of one name, this one (`pick_row`)
        self.select(Some(self.shown_view(View::Tab(entry))), Some(group), Some((&shown.name, &shown.key)));
        self.focus = Focus::Items;
    }

    /// Each title the row of the definition's setting `s` takes: its own name (its full name) and its setting's (a
    /// copy), and what each camera menu's row showing it is titled.
    fn titles_of(&self, s: &Setting) -> Vec<String> {
        let d = self.def_of(s);
        let mut t = vec![s.name.clone(), d.name.clone()];
        t.extend(self.main_of(d).map(|m| m.name.clone()));
        t.extend(self.menus().iter().map(|m| self.listed_record(s, self.target, &m.name).name));
        t
    }

    /// Show the menu a jump to `s` opens (`jump_place`), where it is not the one shown.
    pub(crate) fn switch_menu_for(&mut self, s: &Setting) {
        let now = self.menu_shown();
        if let Some(m) = self.menu_for(s, self.target, now.as_deref()) {
            if Some(&m) != now.as_ref() {
                self.menu = Some(MenuChoice { name: m, target: self.target, opened: self.doc.as_ref().map_or(0, |d| d.opened) });
            }
        }
    }

    /// Keep the window's chosen row where a jump set it by the definition's setting (`item_key`, as every jump does):
    /// the menu that shows that setting, and its row there as that menu titles it and picks its record. Called once
    /// a frame, before the pages are drawn; nothing without menus, or with a row of the menu shown chosen.
    pub(crate) fn follow_selection(&mut self) {
        if self.menus().is_empty() || self.mode != Mode::Edit {
            return;
        }
        let chosen_idx = self.item_key.as_ref().and_then(|k| self.index_of_key(k));
        // another set edited, or a file opened: its own menu, and the row chosen only where that menu shows it
        let opened = self.doc.as_ref().map_or(0, |d| d.opened);
        if self.menu.as_ref().is_none_or(|c| c.target != self.target || c.opened != opened) {
            let Some(m) = self.opening_menu(self.target) else { return };
            self.menu = Some(MenuChoice { name: m.clone(), target: self.target, opened });
            let row = chosen_idx.and_then(|i| {
                let s = self.schema.settings[i].clone();
                self.row_in_menu(&s, self.target, &m)
            });
            let prev_head = self.item_head.clone();
            self.select(None, self.group.clone(), row.as_ref().map(|r| (r.name.as_str(), r.key.as_str())));
            if row.is_none() {
                self.item_head = prev_head;
            }
            return;
        }
        if !matches!(self.view, View::Tab(_)) {
            return;
        }
        let Some(idx) = chosen_idx else { return };
        let s = &self.schema.settings[idx];
        // only a row whose name is one its key's setting takes: a name set without its key (no site does: `select`)
        // stays, and the stale key goes
        if !self.item.as_ref().is_some_and(|i| self.titles_of(s).contains(i)) {
            self.item_key = None;
            return;
        }
        let now = self.menu_shown();
        let menu = self.jump_place(s, self.target, now.as_deref()).0;
        let shown = match &menu { Some(m) => self.listed_record(s, self.target, m), None => return };
        if menu == now && self.item.as_ref() == Some(&shown.name) && self.item_key.as_ref() == Some(&shown.key) {
            return;
        }
        // Keep an inline `Recording Media` pick anchored inside the group hosting `Image Quality Settings`
        // rather than jumping out to `Media` when `follow_selection` normalizes its display title.
        if menu == now
            && self.item_key.as_ref() == Some(&shown.key)
            && self.camera_layout()
            && self.cached_rec_media_iq().is_some_and(|rm| rm.key == shown.key)
        {
            if let Some(cur_grp) = match &self.view {
                View::Tab(_) | View::All => self.group.as_deref(),
                _ => None,
            } {
                let iq_head = self.schema.camera.ui.as_ref()
                    .and_then(|u| u.image_quality.as_ref())
                    .and_then(|q| q.heading.as_deref());
                let cur_embeds_iq = iq_head.is_some_and(|want| {
                    self.schema.settings.iter().any(|x| {
                        (matches!(&self.view, View::All) || matches!(&self.view, View::Tab(cur_tab) if menu_rows::camera_tab(x) == cur_tab))
                            && menu_rows::camera_group(x) == cur_grp
                            && x.row.first().map(String::as_str) == Some(want)
                    })
                });
                if cur_embeds_iq {
                    let cur_grp_owned = cur_grp.to_string();
                    self.select(None, Some(cur_grp_owned), Some((&shown.name, &shown.key)));
                    return;
                }
            }
        }
        let s_owned = self.schema.settings[idx].clone();
        let shown_owned = shown.clone();
        self.switch_menu_for(&s_owned);
        let tab = self.entry_here(&shown_owned);
        let grp = self.group_here(&shown_owned);
        self.select(Some(self.shown_view(View::Tab(tab))), Some(grp), Some((&shown_owned.name, &shown_owned.key)));
    }

    // --- the camera's menus (`camera.menus`): the one the Menu shows, what it lists, which record a row shows ---

    /// The camera's menus the Menu offers to pick one of (`Camera::menu_list`), in the definition's order, in the "As on
    /// the camera" layout only. Empty: no choice of menu (none or one in the definition, or the flat list), the rows as
    /// before menus.
    pub(crate) fn menus(&self) -> &[MenuDef] {
        if self.camera_layout() { self.schema.camera.menu_list() } else { &[] }
    }

    /// The menu of `menus` named `name`.
    pub(crate) fn menu_named(&self, name: &str) -> Option<&MenuDef> {
        self.menus().iter().find(|m| m.name == name)
    }

    /// The shooting mode set `target` of the open file is in (`section_mode`: the live settings by `camera.live_mode`,
    /// a memory set by `memory_sets.modes`), as the definition names it; None where it is not known or no file is open.
    pub(crate) fn set_mode(&self, target: usize) -> Option<String> {
        self.doc.as_ref().and_then(|d| self.section_mode(&d.edited, target))
    }

    /// The menu set `target` opens on: the menu whose modes hold the set's shooting mode (`set_mode`), else the first;
    /// None without menus (`menus`).
    pub(crate) fn opening_menu(&self, target: usize) -> Option<String> {
        let first = self.menus().first()?;
        let mode = self.set_mode(target);
        Some(mode.and_then(|m| self.menus().iter().find(|x| x.modes.contains(&m))).unwrap_or(first).name.clone())
    }

    /// The menu the window shows: the one picked for the set edited in this opening of the file (`set_menu`, a jump),
    /// else the one that set opens on (`opening_menu`). So it follows the set edited and a file opened, and otherwise
    /// keeps the choice. None without menus.
    pub(crate) fn menu_shown(&self) -> Option<String> {
        let opened = self.doc.as_ref().map_or(0, |d| d.opened);
        match &self.menu {
            Some(c) if c.opened == opened && c.target == self.target && self.menu_named(&c.name).is_some() => Some(c.name.clone()),
            _ => self.opening_menu(self.target),
        }
    }

    /// Show menu `name` in the window (one of `menus`; any other name changes nothing). Changes no record. The row
    /// chosen stays chosen where the menu shows its setting; else none is, on the page shown where the menu lists it,
    /// else on the first tab it lists.
    pub(crate) fn set_menu(&mut self, name: &str) {
        if self.menu_named(name).is_none() {
            return;
        }
        self.nav_record_before_change();
        let chosen = self.item_key.as_ref().and_then(|k| self.index_of_key(k)).map(|i| self.schema.settings[i].clone());
        self.menu = Some(MenuChoice { name: name.to_string(), target: self.target, opened: self.doc.as_ref().map_or(0, |d| d.opened) });
        match chosen.and_then(|s| self.row_in_menu(&s, self.target, name)) {
            Some(e) => {
                let (view, group) = if matches!(self.view, View::Tab(_)) { (Some(self.shown_view(View::Tab(self.entry_here(&e)))), Some(self.group_here(&e))) } else { (None, self.group.clone()) };
                self.select(view, group, Some((&e.name, &e.key)));
            }
            None => {
                let mut page = (None, self.group.clone());
                if let View::Tab(t) = &self.view {
                    if !self.side_bar_lists_in(self.target, Some(name), t, "", false) {
                        let first = self.menu_tabs().into_iter().find(|t| self.side_bar_lists_in(self.target, Some(name), t, "", false));
                        page = (Some(View::Tab(first.unwrap_or_default())), None);
                    }
                }
                self.select(page.0, page.1, None);
            }
        }
    }

    /// A menu button's hover, window and page alike: the definition's words for it (`MenuDef::hover`), and on the menu
    /// of the mode the open file's live settings were saved in, "This file was saved in Movie mode." Empty with neither.
    pub(crate) fn menu_hover(&self, name: &str) -> String {
        let Some(m) = self.menu_named(name) else { return String::new() };
        let mut words: Vec<String> = m.hover.iter().filter(|h| !h.is_empty()).cloned().collect();
        if let Some(mode) = self.set_mode(0).filter(|x| m.modes.contains(x)) {
            words.push(format!("This file was saved in {mode} mode."));
        }
        words.join(" ")
    }

    /// The indices in `camera.main_tiles` of the tile sets the Main page offers in menu `menu`:
    /// `MenuDef::main_tiles` first, followed by any additional `camera.main_tiles` entry matching a
    /// mode in `MenuDef::modes` (e.g. `S&Q` and `Time-lapse` sharing the `S&Q` switch position).
    /// Empty without menus or where `MenuDef::main_tiles` is unset.
    pub(crate) fn menu_tile_sets(&self, menu: &str) -> Vec<usize> {
        let Some(m) = self.menu_named(menu) else { return Vec::new() };
        let Some(primary) = m.main_tiles.as_deref() else { return Vec::new() };
        let Some(sets) = self.schema.camera.main_tiles.as_ref() else { return Vec::new() };
        let mut out = Vec::new();
        if let Some(i) = sets.0.iter().position(|t| t.name == primary) {
            out.push(i);
        }
        for mode in &m.modes {
            if let Some(i) = sets.0.iter().position(|t| t.name == *mode) {
                if !out.contains(&i) {
                    out.push(i);
                }
            }
        }
        out
    }

    /// The primary index in `camera.main_tiles` of the tile set the Main page shows in menu `menu` (`MenuDef::main_tiles`);
    /// None without menus or where the menu names none there.
    pub(crate) fn menu_tile_set(&self, menu: &str) -> Option<usize> {
        self.menu_tile_sets(menu).first().copied()
    }

    /// The sets the "Editing:" row offers in menu `menu`: the live settings and, outside Expert mode, the memory sets
    /// whose shooting mode is one of the menu's (`memory_sets.modes`); when a camera has only one memory mode (such as
    /// shared 1–3 dial memories on FX3/a1/a7S III), those dial memories stay offered in every mode menu; every set in
    /// Expert mode; without a menu, the live settings and the dial's memories, as before menus.
    pub(crate) fn menu_sets(&self, menu: Option<&str>) -> Vec<usize> {
        let live_iter = std::iter::once(0).filter(|&s| self.doc_has_section(s));
        if self.expert_all_memories() {
            return (0..self.n_sections()).filter(|&s| self.doc_has_section(s)).collect();
        }
        match menu.and_then(|m| self.menu_named(m)) {
            Some(m) => {
                let matching: Vec<usize> = (1..self.n_sections())
                    .filter(|&s| self.doc_has_section(s) && self.schema.camera.memory_mode(s).is_some_and(|x| m.modes.iter().any(|y| y == x)))
                    .collect();
                if matching.is_empty() && self.schema.camera.memory_sets.as_ref().is_some_and(|ms| ms.modes.len() <= 1) {
                    live_iter
                        .chain(self.dial_sets())
                        .chain(self.attached_card_preset_sections())
                        .collect()
                } else {
                    live_iter.chain(matching).collect()
                }
            }
            None => live_iter.chain(self.dial_sets()).collect(),
        }
    }

    /// How set `target`'s rows pick the record they show (`Bind::Set`, by the set's shooting mode). A mode no menu
    /// names counts as one not known: each row shows the setting itself, in every menu, which holds the live value.
    pub(crate) fn bind_for(&self, target: usize) -> Bind {
        Bind::Set(self.set_mode(target).filter(|m| self.menus().iter().any(|x| x.modes.contains(m))))
    }

    /// The definition's own setting a row shows (`s` itself, or the setting a menu laid `s` out from, by key).
    pub(crate) fn def_of<'a>(&'a self, s: &'a Setting) -> &'a Setting {
        if s.shown_in.is_none() {
            return s;
        }
        self.index_of_key(&s.key).map_or(s, |i| &self.schema.settings[i])
    }

    /// The full name of the setting a row shows, as the definition names it: for the detail panel, where a menu titles
    /// the row as the camera draws it (`listed`: "SteadyShot" for "SteadyShot (Movie)", "ISO" for "ISO (movie)").
    pub(crate) fn full_name(&self, s: &Setting) -> String {
        self.def_of(s).name.clone()
    }

    /// The copy of setting `s` that holds menu `menu`'s value: its one copy whose `copy_for` meets the menu's modes;
    /// None when none does, or more than one (then its rows are as before menus).
    pub(crate) fn copy_for_menu(&self, s: &Setting, menu: &str) -> Option<&Setting> {
        let m = self.schema.camera.menu_named(menu)?;
        let s = self.def_of(s);
        let mut hits = s.copies.iter().filter_map(|k| self.index_of_key(k)).map(|i| &self.schema.settings[i])
            .filter(|c| c.copy_for.iter().any(|x| m.modes.contains(x)));
        let first = hits.next()?;
        hits.next().is_none().then_some(first)
    }

    /// The record setting `s`'s row shows and edits in menu `menu` (point 4 of the design), as `bind` picks: `Set(mode)`,
    /// the setting itself where `mode` is one of the menu's modes or not known, else its copy for the menu
    /// (`copy_for_menu`); `Menu`, its copy for the menu. The setting itself where it has no such copy, and for a copy.
    pub(crate) fn row_record<'a>(&'a self, s: &'a Setting, menu: &str, bind: &Bind) -> &'a Setting {
        let s = self.def_of(s);
        let (Some(m), Some(c)) = (self.schema.camera.menu_named(menu), self.copy_for_menu(s, menu)) else { return s };
        match bind {
            Bind::Menu => c,
            Bind::Set(Some(mode)) if !m.modes.contains(mode) => c,
            Bind::Set(_) => s,
        }
    }

    /// The menus whose rows list the definition's setting `s` (in their order): a setting placed on a row, the menus
    /// that place it (`Camera::menus_of`); a copy, its setting's; a setting placed nowhere, the menus whose rows hold
    /// a setting of its group (it is under "More settings in this group" there), else every menu (under the entry for
    /// what the camera's menus do not hold, a family's table, My Menu). Empty without menus.
    pub(crate) fn menus_of(&self, s: &Setting) -> Vec<String> {
        if self.menus().is_empty() {
            return Vec::new();
        }
        let s = self.def_of(s);
        let s = self.main_of(s).unwrap_or(s);
        if s.placed_anywhere() {
            return self.schema.camera.menus_of(s).into_iter().map(str::to_string).collect();
        }
        let holding: Vec<String> = self.menus().iter().filter(|m| self.menu_groups(&m.name).contains(&(s.tab.clone(), s.group.clone()))).map(|m| m.name.clone()).collect();
        if holding.is_empty() { self.menus().iter().map(|m| m.name.clone()).collect() } else { holding }
    }

    /// The (tab, group) of every row menu `menu` places a setting on, as the camera's layout has them
    /// (`menu_rows::camera_tab`, `camera_group`), and of each such setting's own: where a setting placed nowhere joins it.
    fn menu_groups(&self, menu: &str) -> MenuGroups {
        let key = (self.schema_gen, menu.to_string());
        if let Some((_, g)) = self.caches.menus_cache.borrow().groups.iter().find(|(k, _)| *k == key) {
            return g.clone();
        }
        let mut out = std::collections::HashSet::new();
        for s in self.schema.settings.iter().filter(|s| s.copy_of.is_none() && s.placed_anywhere()) {
            if self.schema.camera.menus_of(s).contains(&menu) {
                let p = s.place_in(menu);
                if p.placed() {
                    out.insert((menu_rows::camera_tab(&p).to_string(), menu_rows::camera_group(&p).to_string()));
                    out.insert((s.tab.clone(), s.group.clone()));
                }
            }
        }
        let out = std::rc::Rc::new(out);
        let mut cache = self.caches.menus_cache.borrow_mut();
        if cache.groups.len() >= MENUS_KEPT { cache.groups.remove(0); }
        cache.groups.push((key, out.clone()));
        out
    }

    /// Where a jump to setting `s` (the definition's, or as a menu lays it out) lands for set `target`, the Menu showing
    /// menu `now`: the menu (`menu_for`; None without menus), the Menu entry and the group that show it there. A search
    /// hit's "Where" says these, and the page's links carry the three (`open_menu`, …).
    pub(crate) fn jump_place(&self, s: &Setting, target: usize, now: Option<&str>) -> (Option<String>, String, String) {
        let menu = self.menu_for(s, target, now);
        let shown = match &menu { Some(m) => self.listed_record(s, target, m), None => s.clone() };
        (menu, self.entry_here(&shown), self.group_here(&shown))
    }

    /// The menu of `jump_place`: of the menus that list `s`'s row (`menus_of`), those whose row shows that very record
    /// (`listed_record`: a setting the camera keeps once, every one; the setting itself, the menu of the set's mode; a
    /// copy, the menus whose mode it is the copy for), and of those `now`, else the menu of the set's mode, else the
    /// first. Where no row shows it (the copy for the set's own mode, whose value the setting itself shows there): the
    /// menu of that copy's mode, on the row that shows its setting itself. Else as before: `now` where it lists the row,
    /// the set's mode's, the first.
    fn menu_for(&self, s: &Setting, target: usize, now: Option<&str>) -> Option<String> {
        if self.menus().is_empty() {
            return None;
        }
        let d = self.def_of(s);
        let fit = self.menus_of(d);
        let own = self.opening_menu(target);
        let pick = |among: &[String]| now.filter(|n| among.iter().any(|m| m == n)).map(str::to_string)
            .or_else(|| own.clone().filter(|o| among.contains(o)))
            .or_else(|| among.first().cloned());
        let showing: Vec<String> = fit.iter().filter(|m| self.listed_record(d, target, m).key == d.key).cloned().collect();
        let of_its_mode: Vec<String> = fit.iter().filter(|m| self.schema.camera.menu_named(m).is_some_and(|md| md.modes.iter().any(|x| d.copy_for.contains(x)))).cloned().collect();
        pick(&showing).or_else(|| pick(&of_its_mode)).or_else(|| pick(&fit)).or_else(|| now.map(str::to_string))
    }

    /// The setting the rows of menu `menu` show for the definition's setting `s` in set `target` (`listed`): `s` as that
    /// menu lays it out, or the row that shows it there (a copy in its setting's row, a setting whose row shows its
    /// copy); `s` as the menu would lay it out where the menu does not list it.
    pub(crate) fn listed_record(&self, s: &Setting, target: usize, menu: &str) -> Setting {
        let listed = self.listed(menu, &self.bind_for(target));
        match listed.by_key.get(&s.key) {
            Some(&i) => listed.rows[i].clone(),
            None => self.def_of(s).place_in(menu),
        }
    }

    /// The settings of set `target` one Menu entry lists in menu `menu` (`tab`; None: every entry), before the search
    /// and filters, as that menu lays them out (`listed`).
    pub(crate) fn settings_in_menu(&self, target: usize, menu: &str, tab: Option<&str>) -> Vec<Setting> {
        self.listed_in(target, menu, &self.bind_for(target), tab)
    }

    /// `settings_in_menu`, the rows picking their records as `bind` says.
    fn listed_in(&self, target: usize, menu: &str, bind: &Bind, tab: Option<&str>) -> Vec<Setting> {
        let in_set = target != 0;
        let in_entry = self.in_entry(tab);
        self.listed(menu, bind).rows.iter()
            .filter(|s| in_entry(s))
            .filter(|s| if in_set { s.in_sets } else { s.area == "global" })
            .filter(|s| self.expert_hidden_settings() || !Self::expert_only(s))
            .cloned().collect()
    }

    /// Every setting menu `menu` lists, as it lays each out (`Setting::place_in`, design points 3 and 4): those its rows
    /// hold (`menus_of`), a setting the camera keeps a copy of per shooting mode as the record `bind` picks
    /// (`row_record`) at the setting's place under its name, and outside Expert mode none of those copies as rows of
    /// their own; a setting placed nowhere where `menus_of` lists it. Outside Expert mode a row alone on its place in
    /// the camera's menu (no other setting of its area there, but the choices of its options and Expert mode's) is
    /// titled by its place's last label, as
    /// the camera draws it; the setting's full name is `full_name`. The definition's order. Worked out once per
    /// definition, menu, `bind` and Expert mode.
    pub(crate) fn listed(&self, menu: &str, bind: &Bind) -> std::rc::Rc<Listed> {
        let mode_copies = self.expert_mode_copies();
        let hidden_settings = self.expert_hidden_settings();
        let key: MenuKey = (self.schema_gen, menu.to_string(), bind.clone(), (mode_copies, hidden_settings));
        if let Some((_, l)) = self.caches.menus_cache.borrow().listed.iter().find(|(k, _)| *k == key) {
            return l.clone();
        }
        let mut rows: Vec<Setting> = Vec::new();
        let mut by_key: std::collections::HashMap<String, usize> = Default::default();
        let mut row_of: std::collections::HashMap<String, usize> = Default::default();          // a setting's row, by its key
        let mut hidden: Vec<(String, String)> = Vec::new();          // a copy shown in its setting's row: (copy, setting)
        let in_menu = |s: &Setting| self.menus_of(s).iter().any(|m| m == menu);
        for s in &self.schema.settings {
            if !in_menu(s) {
                continue;
            }
            if let Some(main) = self.main_of(s) {
                if !mode_copies && self.copy_for_menu(main, menu).is_some() {
                    hidden.push((s.key.clone(), main.key.clone()));
                    continue;
                }
            }
            let p = s.place_in(menu);
            let rec = if mode_copies { s } else { self.row_record(s, menu, bind) };
            let row = if rec.key == s.key {
                p
            } else {
                // the copy's record at the setting's place, in its tab and group, under its name
                let mut b = rec.place_in(menu);
                (b.name, b.tab, b.group, b.row, b.row_at, b.row_icons, b.row_tab, b.row_group, b.under_option) = (p.name, p.tab, p.group, p.row, p.row_at, p.row_icons, p.row_tab, p.row_group, p.under_option);
                b.expert = p.expert;
                b.screen |= p.screen;
                if b.pane.is_none() { b.pane = p.pane; }
                if b.option_tree.is_empty() { b.option_tree = p.option_tree; }
                if b.grey_in.is_empty() { b.grey_in = p.grey_in; }
                if b.inactive_when.is_none() { b.inactive_when = p.inactive_when; }
                if b.inactive_if.is_none() { b.inactive_if = p.inactive_if; }
                if b.inactive_rules.is_empty() { b.inactive_rules = p.inactive_rules; }
                if b.option_inactive.is_empty() { b.option_inactive = p.option_inactive; }
                b
            };
            row_of.insert(s.key.clone(), rows.len());
            by_key.insert(s.key.clone(), rows.len());
            by_key.insert(row.key.clone(), rows.len());
            rows.push(row);
        }
        for (copy, main) in hidden {
            if let Some(&i) = row_of.get(&main) {
                by_key.entry(copy).or_insert(i);
            }
        }
        if !mode_copies && !hidden_settings {
            // a row alone on its place in the camera's menu (among the live settings', or one memory set's, that are
            // not Expert mode's), titled as the camera draws it (`menu_rows::leaf_label`), unless another row under the
            // same heading would then be titled alike
            let place = |s: &Setting| (s.area.clone(), s.row.clone(), s.row_at.clone(), menu_rows::camera_tab(s).to_string(), menu_rows::camera_group(s).to_string());
            let above = |s: &Setting| s.row.len().saturating_sub(1);
            let head = |s: &Setting| -> HeadKey { (s.area.clone(), menu_rows::camera_tab(s).to_string(), menu_rows::camera_group(s).to_string(), s.row[..above(s)].to_vec(), s.row_at[..above(s).min(s.row_at.len())].to_vec()) };
            let counted = |s: &Setting| s.placed() && s.under_option.is_none() && !Self::expert_only(s);
            let mut on: std::collections::HashMap<PlaceKey, usize> = Default::default();
            for s in rows.iter().filter(|s| counted(s)) {
                *on.entry(place(s)).or_default() += 1;
            }
            let titles: Vec<Option<String>> = rows.iter().map(|s| {
                (counted(s) && !s.on_page() && on.get(&place(s)) == Some(&1)).then(|| menu_rows::leaf_label(s))
            }).collect();
            let mut alike: std::collections::HashMap<(HeadKey, String), usize> = Default::default();
            for (s, t) in rows.iter().zip(&titles).filter(|(s, _)| counted(s)) {
                *alike.entry((head(s), t.clone().unwrap_or_else(|| s.name.clone()))).or_default() += 1;
            }
            for (s, t) in rows.iter_mut().zip(titles) {
                if let Some(t) = t {
                    if alike.get(&(head(s), t.clone())) == Some(&1) {
                        s.name = t;
                        s.display_name = None;
                    }
                }
            }
        }
        let family_sub_indices: Vec<usize> = rows.iter().enumerate()
            .filter_map(|(i, s)| (s.under_option.is_some() && s.placed()).then_some(i))
            .collect();
        let listed = std::rc::Rc::new(Listed { rows, by_key, family_sub_indices });
        let mut cache = self.caches.menus_cache.borrow_mut();
        if cache.listed.len() >= MENUS_KEPT { cache.listed.remove(0); }
        cache.listed.push((key, listed.clone()));
        listed
    }

    /// `beside` for set `target` in menu `menu` (None: as before menus): the settings shown beside `s`'s options in the
    /// detail panel, each with its option, from its camera group as that menu lays it out.
    pub(crate) fn beside_in(&self, target: usize, menu: Option<&str>, s: &Setting) -> Vec<(Setting, String)> {
        if !menu_rows::is_own(s) {
            return Vec::new();
        }
        let tab = self.layout_tab(s).to_string();
        let group = menu_rows::camera_group(s).to_string();
        match menu.filter(|m| self.menu_named(m).is_some()) {
            Some(m) => {
                let listed = self.listed(m, &self.bind_for(target));
                let in_set = target != 0;
                let in_entry = self.in_entry(Some(&tab));
                menu_rows::sub_choices(
                    s,
                    listed.rows.iter().filter(|o| self.listed_row_visible(o, in_set, &in_entry) && menu_rows::camera_group(o) == group),
                )
                .into_iter()
                .map(|(x, o)| (x.clone(), o))
                .collect()
            }
            None => {
                menu_rows::sub_choices(s, self.settings_in(target, Some(&tab)).filter(|o| menu_rows::camera_group(o) == group))
                    .into_iter()
                    .map(|(x, o)| (x.clone(), o))
                    .collect()
            }
        }
    }

    /// The Menu's entries a section shows (`_compare`: kept for call compatibility) for set `target` in menu `menu`, the
    /// one function both Edit and Compare build their bar from: Main, where the definition has its tiles; My Menu, where
    /// it has My Menu; then the tabs, Other and the entry for what the camera's menus do not hold as `side_bar_lists_in`
    /// lists them (the search `q` and Only edited count for Other and that entry, as in the window); and "All settings"
    /// last (near Memories in Edit's bottom section).
    pub(crate) fn bar_keys(&self, compare: bool, target: usize, menu: Option<&str>, q: &str, only_changed: bool) -> Vec<BarKey> {
        let mut out = Vec::new();
        if self.has_main_page() {
            out.push(BarKey::Main);
        }
        if self.has_mymenu_page() {
            out.push(BarKey::MyMenu);
        }
        out.extend(self.menu_tabs().into_iter().filter(|t| self.side_bar_lists_in(target, menu, t, q, only_changed)).map(BarKey::Tab));
        if compare {
            out.push(BarKey::All);
        }
        out
    }

    /// Edit's entries of the Menu (`bar_keys`) for set `target` in menu `menu`, with the search `q` and Only edited:
    /// Main by `text.main_title`; My Menu by its words and hover (`mymenu_entry_words`) and its edits; each tab by name
    /// with its colour, how many settings it lists (`visible_count_in`) and how many are edited (`counts_in`), the entry
    /// for what the menus do not hold with its hover; and All settings last with total count & edits across listed tabs.
    /// The window's and the page's bar alike.
    pub(crate) fn edit_entries(&self, target: usize, menu: Option<&str>, q: &str, only_changed: bool) -> Vec<BarEntry> {
        let off = self.schema.camera.text.off_menu_name();
        let keys = self.bar_keys(false, target, menu, q, only_changed);
        let mut all_count = 0usize;
        let mut all_badge = 0usize;
        let tab_stats: Vec<(String, usize, usize)> = keys
            .iter()
            .filter_map(|k| match k {
                BarKey::Tab(t) => {
                    let count = self.visible_count_in(target, menu, Some(t), q, only_changed);
                    let badge = self.counts_in(target, menu, Some(t));
                    all_count += count;
                    all_badge += badge;
                    Some((t.clone(), count, badge))
                }
                _ => None,
            })
            .collect();
        keys.into_iter().map(|key| match &key {
            BarKey::Main => BarEntry { label: self.schema.camera.text.main_title().to_string(), color: None, hover: None, count: None, badge: 0, key },
            BarKey::MyMenu => {
                let (label, hover) = self.mymenu_entry_words();
                let name = self.schema.camera.text.my_menu_name();
                BarEntry { label, color: Some(tab_color(&self.schema.camera, name)), hover: Some(hover), count: None, badge: self.mymenu_edits(), key }
            }
            BarKey::Tab(t) => {
                let (_, count, badge) = tab_stats.iter().find(|(name, _, _)| name == t).expect("tab stats built for every Tab entry");
                BarEntry {
                    label: t.clone(), color: Some(tab_color(&self.schema.camera, t)), hover: (t == off).then(|| Self::off_menu_hover().to_string()),
                    count: Some(*count), badge: *badge, key: key.clone(),
                }
            }
            BarKey::All => BarEntry {
                label: ALL_SETTINGS.to_string(),
                color: None,
                hover: Some("Every setting across all tabs in one scrollable list".to_string()),
                count: Some(all_count),
                badge: all_badge,
                key,
            },
        }).collect()
    }

    /// The sets the "Editing:" row offers as buttons for set `target` in menu `menu`, the window's and the page's alike:
    /// outside Expert mode in one of the camera's menus, the live settings and the memory sets of that menu's shooting
    /// modes (`menu_sets`), and `target` should it be another, so the row always shows the set edited; else the live
    /// settings and the dial's memories (in Expert mode the other memories are in a list of their own beside them).
    pub(crate) fn editing_sets_in(&self, target: usize, menu: Option<&str>) -> Vec<usize> {
        match menu.filter(|m| !self.expert_all_memories() && self.menu_named(m).is_some()) {
            Some(m) => {
                let mut v = self.menu_sets(Some(m));
                if !v.contains(&target) && target < self.n_sections() && self.doc_has_section(target) {
                    v.push(target);
                    v.sort_unstable();
                }
                v
            }
            None => {
                let mut v: Vec<usize> = std::iter::once(0)
                    .filter(|&s| self.doc_has_section(s))
                    .chain(self.dial_sets())
                    .collect();
                if !self.expert_all_memories() {
                    for s in self.attached_card_preset_sections() {
                        if !v.contains(&s) {
                            v.push(s);
                        }
                    }
                }
                if (v.is_empty() || !self.expert_all_memories())
                    && !v.contains(&target)
                    && target < self.n_sections()
                    && self.doc_has_section(target)
                {
                    v.push(target);
                    v.sort_unstable();
                }
                v
            }
        }
    }

    /// The sets Compare's column picker offers in menu `menu`, the window's and the page's alike: in one of the camera's
    /// menus outside Expert mode, that menu's (`menu_sets`), so the picker holds as many as before menus; else every set
    /// a column may show (`shown_sections`). A column chosen already stays whatever the menu.
    pub(crate) fn column_sets_in(&self, menu: Option<&str>) -> Vec<usize> {
        match menu.filter(|m| !self.expert_all_memories() && self.menu_named(m).is_some()) {
            Some(m) => self.menu_sets(Some(m)),
            None => self.shown_sections(),
        }
    }

    /// All sections a Compare column can inspect (`Live` 0, dial memories `M1–M3`, and extra memories `S4–S12`),
    /// independently of which single shooting-mode menu is active in Edit.
    pub(crate) fn all_compare_sections(&self) -> Vec<usize> {
        let srcs: Vec<Src> = [Src::Base, Src::A, Src::B]
            .into_iter()
            .filter(|&s| self.set_for(s).is_some())
            .collect();
        if srcs.is_empty() {
            return (0..self.n_sections().max(1)).collect();
        }
        let n = srcs.iter().map(|&s| self.n_sections_for(s)).max().unwrap_or(1);
        (0..n.max(1)).filter(|&sec| srcs.iter().any(|&src| self.src_has_section(src, sec))).collect()
    }

    /// The sets the column picker draws a toggle for in menu `menu`, the window's and the page's alike: those it offers
    /// (`column_sets_in`) and any of the columns `cols` chosen already, in the sets' order.
    pub(crate) fn picker_sets(&self, menu: Option<&str>, cols: &[Col]) -> Vec<usize> {
        let mut v = self.column_sets_in(menu);
        v.extend(cols.iter().map(|c| c.section));
        v.sort_unstable();
        v.dedup();
        v
    }

    /// Compare's rows of Menu entry `entry` in menu `menu` laid out as Edit lays the entry out, the live settings with
    /// the search `q`: (the entry's name, the group, the row's linked records), its groups in their order, a group's
    /// rows as `group_lines` lays them out, the choices beside an option right after its row, a family's settings each a
    /// row under its own group but those the page an option opens shows (which come with that page's group), every row
    /// bound to the record for that menu (`Bind::Menu`, so files saved in different modes compare like for like). Each
    /// setting under one entry once: All is every tab's and My Menu's, in the Menu's order; My Menu its own tab's
    /// settings (`text.my_menu_name`); Main the settings of the menu's tiles (`menu_tile_set`, else the first set) under
    /// each tile's caption, which the tabs list too. Compare lists them through `compare_rows`.
    /// With the settings only the memories keep where `mem` names a memory set (`lists_memory_settings`): those Edit
    /// lists for that memory under the entry, among the live settings' rows, laid out as Edit lays them out.
    pub(crate) fn entry_rows_in(&self, menu: Option<&str>, entry: &BarKey, q: &str, mem: Option<usize>) -> Vec<(String, String, Vec<Setting>)> {
        let q = Self::query(q);
        let menu = menu.filter(|m| self.menu_named(m).is_some());
        let matches = |s: &Setting| q.is_empty() || Self::matches_query(s, &q) || Self::matches_query(self.def_of(s), &q);
        let link = |list: Vec<Setting>| -> Vec<Vec<Setting>> {
            let mut rows: Vec<Vec<Setting>> = Vec::new();
            for s in list {
                let s_canon = self.main_of(&s).unwrap_or(&s);
                match rows.iter_mut().find(|r| {
                    let r_canon = self.main_of(&r[0]).unwrap_or(&r[0]);
                    r_canon.links_with(s_canon)
                }) {
                    Some(r) => r.push(s),
                    None => rows.push(vec![s]),
                }
            }
            rows
        };
        match entry {
            BarKey::All => {
                let mut tabs = Vec::new();
                if self.has_mymenu_page() {
                    tabs.push(BarKey::MyMenu);
                }
                for t in self.menu_tabs() {
                    tabs.push(BarKey::Tab(t));
                }
                tabs.iter().flat_map(|k| self.entry_rows_in(menu, k, &q, mem)).collect()
            }
            BarKey::Main => {
                let Some(sets) = self.schema.camera.main_tiles.as_ref() else { return Vec::new() };
                let at = menu.and_then(|m| self.menu_tile_set(m)).unwrap_or(0);
                let Some(set) = sets.0.get(at) else { return Vec::new() };
                let mut out = Vec::new();
                for tile in &set.tiles {
                    // every record the tile shows, in the live settings or a memory, as Edit's Main draws it: a fraction's
                    // two parts too, Expert-only or not (`tile_records`). For dual-slot Image Quality Settings outside
                    // Show hidden settings, gather all placed non-expert Image Quality Settings rows so Compare filters to
                    // whichever card/format set is active across the compared columns.
                    let mut keys: Vec<&String> = tile.keys.iter().chain(&tile.memory_keys).chain(&tile.numerator_key).chain(&tile.denominator_key).collect();
                    if tile.role.as_deref() == Some("image_quality") && !self.expert_hidden_settings() && self.camera_layout() && !self.menus().is_empty() {
                        if let Some(iq) = self.schema.camera.ui.as_ref().and_then(|u| u.image_quality.as_ref()) {
                            for r in &iq.rows {
                                for k in [&r.standard_key, &r.slot1_key, &r.slot2_key].into_iter().flatten() {
                                    if !keys.contains(&k) {
                                        keys.push(k);
                                    }
                                }
                            }
                        }
                    } else if !self.expert_hidden_settings() && self.camera_layout() && !self.menus().is_empty() {
                        let want_role = tile.role.as_deref();
                        if matches!(want_role, Some("codec_frame_rate" | "codec_record_setting")) {
                            if let Some(cg) = self.schema.camera.ui.as_ref().and_then(|u| {
                                u.codec_groups.iter().find(|c| c.tile_set.as_deref() == Some(set.name.as_str()))
                            }) {
                                for fmt in &cg.formats {
                                    let cands: Vec<&String> = if want_role == Some("codec_frame_rate") {
                                        fmt.fps_key.iter().chain(&fmt.capture_fps_key).chain(&fmt.playback_fps_key).collect()
                                    } else {
                                        fmt.record_setting_key.iter().chain(fmt.record_setting_by_rate.iter().map(|r| &r.key)).collect()
                                    };
                                    for k in cands {
                                        if !keys.contains(&k) {
                                            keys.push(k);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    // a memory's record only with a memory column (`mem`): the live settings hold none of it
                    let list: Vec<Setting> = keys.iter().filter_map(|k| self.index_of_key(k)).map(|i| &self.schema.settings[i]).filter(|s| mem.is_some() || s.area != "set")
                        .map(|s| match menu { Some(m) => self.row_record(s, m, &Bind::Menu).clone(), None => s.clone() })
                        .filter(|s| matches(s)).collect();
                    out.extend(link(list).into_iter().map(|r| (self.schema.camera.text.main_title().to_string(), tile.caption.clone(), r)));
                }
                out
            }
            BarKey::MyMenu => {
                // as Edit's My Menu page: its places, page by page, then the settings of its own tab, under its name
                let name = self.schema.camera.text.my_menu_name().to_string();
                let mut out = self.place_rows(&q);
                out.extend(self.entry_rows_in(menu, &BarKey::Tab(name.clone()), &q, mem));
                out
            }
            BarKey::Tab(t) => {
                let show_noc = self.expert_hidden_settings();
                let mut list: Vec<Setting> = match menu {
                    Some(m) => self.listed_in(0, m, &Bind::Menu, Some(t)),
                    None => self.settings_in(0, Some(t)).cloned().collect(),
                }.into_iter().filter(|s| (show_noc || !s.not_on_camera()) && matches(s)).collect();
                // the settings only the memories keep, as Edit lists them for the memory `mem` under this entry
                if let Some(ms) = mem {
                    let kept: Vec<Setting> = match menu {
                        Some(m) => self.listed_in(ms, m, &Bind::Menu, Some(t)),
                        None => self.settings_in(ms, Some(t)).cloned().collect(),
                    };
                    list.extend(kept.into_iter().filter(|s| s.area == "set" && (show_noc || !s.not_on_camera()) && matches(s)));
                }
                // the records a Main tile shows that the live settings' rows leave out, under the entry that shows them
                // (`tile_records`), so Main's rows are All's; none twice
                let held: std::collections::HashSet<String> = list.iter().map(|s| s.key.clone()).collect();
                list.extend(self.tile_records(&q).into_iter().filter(|s| self.entry_here(s) == *t && !held.contains(&s.key) && (mem.is_some() || s.area != "set")).map(|s| match menu { Some(m) => s.place_in(m), None => s }));
                let groups = self.groups_of(list, t, &q, false, menu);
                // a family's setting on the page an option opens comes with that page's group, not again in the family's
                let on_pages: std::collections::HashSet<String> = groups.iter().filter(|(_, family, _)| !family).flat_map(|(_, _, rows)| rows.iter().flatten().map(|s| s.key.clone())).collect();
                let mut out = Vec::new();
                for (group, family, rows) in groups {
                    if family {
                        // each setting of a family's table a row of its own, under its own group (a profile's)
                        let mut by_group: Vec<(String, Vec<Setting>)> = Vec::new();
                        for s in rows.into_iter().flatten().filter(|s| !on_pages.contains(&s.key)) {
                            match by_group.iter_mut().find(|(g, _)| *g == s.group) {
                                Some((_, v)) => v.push(s),
                                None => by_group.push((s.group.clone(), vec![s])),
                            }
                        }
                        for (g, list) in by_group {
                            out.extend(link(list).into_iter().map(|r| (t.clone(), g.clone(), r)));
                        }
                        continue;
                    }
                    let lines = self.group_lines_for(menu, t, &group, &rows);
                    let firsts: Vec<&Setting> = rows.iter().map(|r| &r[0]).collect();
                    let mut done = vec![false; rows.len()];
                    let mut emit_row = |i: usize| {
                        if !std::mem::replace(&mut done[i], true) {
                            out.push((t.clone(), group.clone(), rows[i].clone()));
                        }
                        // the choices beside its options, right after it, as its detail panel lists them
                        for (sub, _) in menu_rows::sub_choices(&rows[i][0], firsts.iter().copied()) {
                            if let Some(j) = rows.iter().position(|r| r[0].key == sub.key) {
                                if !std::mem::replace(&mut done[j], true) {
                                    out.push((t.clone(), group.clone(), rows[j].clone()));
                                }
                            }
                        }
                    };
                    for l in &lines {
                        match l {
                            Line::Row { index, .. } => emit_row(*index),
                            Line::Screen { index, .. } => {
                                emit_row(*index);
                                for p in menu_rows::screen_panes(&rows[*index][0], &rows) {
                                    for i in p.rows {
                                        emit_row(i);
                                    }
                                }
                                for i in menu_rows::also_kept(&rows[*index][0], &rows) {
                                    emit_row(i);
                                }
                            }
                            _ => {}
                        }
                    }
                    out.extend((0..rows.len()).filter(|&i| !done[i]).map(|i| (t.clone(), group.clone(), rows[i].clone())));
                }
                out
            }
        }
    }

    /// `Rc`-cached version of `all_edit_groups`.
    pub(crate) fn all_edit_groups_shared(&self) -> std::rc::Rc<Vec<AllEditGroup>> {
        let doc_key = self.doc.as_ref().map(|d| (d.opened, d.rev, d.changes_len()));
        let norm_menu = self.menu_shown().filter(|m| self.menu_named(m).is_some());
        let key: AllGroupsKey = (
            self.schema_gen,
            doc_key,
            self.target,
            norm_menu,
            self.bind_for(self.target),
            Self::query(&self.search),
            self.only_changed,
            (
                self.expert_mode_copies(),
                self.expert_hidden_settings(),
                self.camera_layout(),
                self.prefs.show_no_record,
            ),
            self.rows_files_key(&self.search),
        );
        if let Some((cached_key, cached)) = &self.caches.menus_cache.borrow().all_groups {
            if *cached_key == key {
                return cached.clone();
            }
        }
        let built = std::rc::Rc::new(self.all_edit_groups());
        self.caches.menus_cache.borrow_mut().all_groups = Some((key, built.clone()));
        built
    }

    /// All groups and editable rows shown in Edit mode's `All settings` view (`View::All`), ordered by Menu tab and
    /// group, following the active camera menu, search filter, and Only edited toggle.
    pub(crate) fn all_edit_groups(&self) -> Vec<AllEditGroup> {
        let link = |list: Vec<Setting>| -> Vec<Vec<Setting>> {
            let mut rows: Vec<Vec<Setting>> = Vec::new();
            for s in list {
                let s_canon = self.main_of(&s).unwrap_or(&s);
                match rows.iter_mut().find(|r| {
                    let r_canon = self.main_of(&r[0]).unwrap_or(&r[0]);
                    r_canon.links_with(s_canon)
                }) {
                    Some(r) => r.push(s),
                    None => rows.push(vec![s]),
                }
            }
            rows
        };
        let menu = self.menu_shown();
        let hide_noc = !self.expert_hidden_settings();
        let camera_layout = self.camera_layout();
        let mut out = Vec::new();
        for key in self.bar_keys(false, self.target, menu.as_deref(), &self.search, self.only_changed) {
            let BarKey::Tab(tab) = key else { continue };
            let groups = self.tab_groups_shared(&tab);
            let on_pages: std::collections::HashSet<String> = groups
                .iter()
                .filter(|(_, family, _)| !family)
                .flat_map(|(_, _, rows)| rows.iter().flatten().map(|s| s.key.clone()))
                .collect();
            for (gname, family, rows) in groups.iter() {
                if *family {
                    let mut by_group: Vec<(String, Vec<Setting>)> = Vec::new();
                    for s in rows.iter().flatten().filter(|s| (!hide_noc || !s.not_on_camera() || self.changed(s)) && !on_pages.contains(&s.key)).cloned() {
                        match by_group.iter_mut().find(|(g, _)| *g == s.group) {
                            Some((_, v)) => v.push(s),
                            None => by_group.push((s.group.clone(), vec![s])),
                        }
                    }
                    for (g, list) in by_group {
                        let linked = link(list);
                        if !linked.is_empty() {
                            out.push(AllEditGroup {
                                tab: tab.clone(),
                                group: g,
                                rows: linked.clone(),
                                group_rows: linked,
                            });
                        }
                    }
                    continue;
                }
                let display_rows: Vec<Vec<Setting>> = if camera_layout {
                    let lines = self.cached_view_lines(&tab, gname, rows);
                    let mut seq = Vec::new();
                    let mut seen_idx = std::collections::HashSet::new();
                    let mut push_idx = |i: usize| {
                        if seen_idx.insert(i) {
                            seq.push(i);
                        }
                    };
                    for l in lines.iter() {
                        match l {
                            Line::Row { index, .. } => push_idx(*index),
                            Line::Screen { index, .. } => {
                                push_idx(*index);
                                if !camera_layout || !hide_noc {
                                    for p in menu_rows::screen_panes(&rows[*index][0], rows) {
                                        for i in p.rows {
                                            push_idx(i);
                                        }
                                    }
                                    for i in menu_rows::also_kept(&rows[*index][0], rows) {
                                        push_idx(i);
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    seq.into_iter()
                        .filter(|&i| !(hide_noc && rows[i][0].not_on_camera() && !rows[i].iter().any(|s| self.changed(s))))
                        .map(|i| rows[i].clone())
                        .collect()
                } else {
                    rows.iter()
                        .filter(|r| !(hide_noc && r[0].not_on_camera() && !r.iter().any(|s| self.changed(s))))
                        .cloned()
                        .collect()
                };
                if !display_rows.is_empty() {
                    out.push(AllEditGroup {
                        tab: tab.clone(),
                        group: gname.clone(),
                        rows: display_rows,
                        group_rows: rows.clone(),
                    });
                }
            }
        }
        out
    }
}

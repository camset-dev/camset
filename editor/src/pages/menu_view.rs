//! Edit mode's columns: the Menu on the left, a tab's groups and rows, and the search's results.

use crate::*;
use egui_extras::{Column, TableBuilder};

/// How far a submenu's rows are indented under the row that opens it, per level, in the "As on the camera" layout.
const ROW_INDENT: f32 = 14.0;

/// One entry of the items column: a line of the group's layout (`lines[li]`), or a part of a screen's split view
/// (`Line::Screen`): a rail entry's label with the pane's rows under it, and the head of the also-kept section.
enum Item {
    Line(usize),
    Pane(String, usize),
    Member(usize, usize),
    Also(usize, usize, Vec<String>),
}

pub(crate) struct CustomHoldCell {
    pub(crate) reg_idx: usize,
    pub(crate) val_idx: Option<usize>,
}

pub(crate) struct CustomHoldRow {
    pub(crate) name: String,
    pub(crate) cells: Vec<Option<CustomHoldCell>>,
}

pub(crate) struct CustomHoldMatrix {
    pub(crate) holds: Vec<String>,
    pub(crate) rows: Vec<CustomHoldRow>,
    pub(crate) extra_rows: Vec<(usize, usize)>,
}

/// Dynamically resolve `(registered_value, not_registered_value)` from a toggle's value labels so
/// inverted encodings work without hard-coding raw numbers; returns `None` if either label is absent.
pub(crate) fn registered_pair(s: &Setting) -> Option<(i64, i64)> {
    let reg = s.values.iter().find(|(_, l)| {
        let low = l.trim().to_ascii_lowercase();
        low == "registered" || low == "on"
    }).map(|(v, _)| *v)?;
    let unreg = s.values.iter().find(|(_, l)| {
        let low = l.trim().to_ascii_lowercase();
        low == "not registered" || low == "off"
    }).map(|(v, _)| *v)?;
    Some((reg, unreg))
}

/// Short column titles for hold columns by stripping the longest shared leading space-delimited word prefix
/// across all holds (stepping back one word if stripping would leave bare digits) and uppercasing the first ASCII letter.
pub(crate) fn hold_short_titles(holds: &[String]) -> Vec<String> {
    if holds.is_empty() {
        return Vec::new();
    }
    let split: Vec<Vec<&str>> = holds.iter().map(|h| h.split_whitespace().collect()).collect();
    let min_words = split.iter().map(Vec::len).min().unwrap_or(0);
    let mut prefix = 0;
    while prefix + 1 < min_words {
        let word = split[0][prefix];
        if split.iter().all(|w| w[prefix].eq_ignore_ascii_case(word)) {
            prefix += 1;
        } else {
            break;
        }
    }
    if prefix >= 2 && split.iter().all(|w| w[prefix..].len() == 1 && w[prefix].chars().all(|c| c.is_ascii_digit())) {
        prefix -= 1;
    }
    split.into_iter().map(|words| {
        let rest = words[prefix..].join(" ");
        let mut ch = rest.chars();
        match ch.next() {
            Some(first) if first.is_ascii_lowercase() => format!("{}{}", first.to_ascii_uppercase(), ch.as_str()),
            Some(_) => rest,
            None => String::new(),
        }
    }).collect()
}

/// Collect a multi-hold custom registration matrix structurally from `lines[start_li..]`, pairing each
/// `<Param>: registered` toggle with its registered `<Param>` value row per hold. Returns `None` if no such
/// toggles exist or any toggle lacks explicit Registered/Not-registered labels, stopping before non-hold sub-sections.
pub(crate) fn custom_hold_matrix(lines: &[Line], rows: &[Vec<Setting>], def_names: &[String], start_li: usize) -> Option<(usize, CustomHoldMatrix)> {
    let Line::Heading { depth: head_depth, .. } = &lines.get(start_li)? else { return None };
    let mut end_li = start_li + 1;
    while end_li < lines.len() {
        match &lines[end_li] {
            Line::More | Line::Mode(_) => break,
            Line::Heading { depth, .. } | Line::Row { depth, .. } | Line::Screen { depth, .. } | Line::NoRecord { depth, .. }
                if *depth <= *head_depth => break,
            _ => end_li += 1,
        }
    }
    // Check each child sub-heading (depth == head_depth + 1) and stop before the first one
    // that has no `: registered` toggles (e.g. Drive Mode Cont./Single Bracket settings).
    let mut trimmed_end = end_li;
    let mut i = start_li + 1;
    while i < end_li {
        if let Line::Heading { depth, .. } = &lines[i] {
            if *depth == head_depth + 1 {
                let mut sub_end = i + 1;
                while sub_end < end_li {
                    match &lines[sub_end] {
                        Line::Heading { depth: d, .. } if *d <= head_depth + 1 => break,
                        _ => sub_end += 1,
                    }
                }
                let has_reg = lines[(i + 1)..sub_end].iter().any(|l| {
                    matches!(l, Line::Row { index, .. } if rows.get(*index).and_then(|r| r.first()).is_some_and(|s| s.name.ends_with(": registered")))
                });
                if !has_reg {
                    trimmed_end = i;
                    break;
                }
                i = sub_end;
                continue;
            }
        }
        i += 1;
    }
    end_li = trimmed_end;

    let mut holds: Vec<String> = Vec::new();
    let mut param_names: Vec<String> = Vec::new();
    let mut by_hold_param: std::collections::HashMap<(usize, String), CustomHoldCell> = Default::default();
    let mut used: std::collections::HashSet<usize> = Default::default();
    let hold_index = |holds: &mut Vec<String>, name: String| -> usize {
        if let Some(p) = holds.iter().position(|h| h == &name) { p } else { holds.push(name); holds.len() - 1 }
    };
    for l in &lines[(start_li + 1)..end_li] {
        let Line::Row { index, .. } = l else { continue };
        let Some(s) = rows.get(*index).and_then(|r| r.first()) else { continue };
        let Some(hold) = s.row.get(1).cloned() else { continue };
        if let Some(param) = s.name.strip_suffix(": registered") {
            registered_pair(s)?;
            let hi = hold_index(&mut holds, hold);
            if !param_names.iter().any(|n| n == param) {
                param_names.push(param.to_string());
            }
            used.insert(*index);
            by_hold_param.entry((hi, param.to_string()))
                .and_modify(|c| c.reg_idx = *index)
                .or_insert(CustomHoldCell { reg_idx: *index, val_idx: None });
        }
    }
    for l in &lines[(start_li + 1)..end_li] {
        let Line::Row { index, .. } = l else { continue };
        let Some(s) = rows.get(*index).and_then(|r| r.first()) else { continue };
        let canon = def_names.get(*index).map(String::as_str).unwrap_or(s.name.as_str());
        if canon.ends_with(": registered") { continue; }
        let Some(hold) = s.row.get(1) else { continue };
        let Some(hi) = holds.iter().position(|h| h == hold) else { continue };
        if let Some(cell) = by_hold_param.get_mut(&(hi, canon.to_string())) {
            cell.val_idx = Some(*index);
            used.insert(*index);
        }
    }
    if holds.len() < 2 || param_names.len() < 2 {
        return None;
    }
    let extra_rows = lines[(start_li + 1)..end_li]
        .iter()
        .filter_map(|l| match l {
            Line::Row { index, depth } if !used.contains(index) => Some((*index, *depth)),
            _ => None,
        })
        .collect();
    let rows_out = param_names.into_iter().map(|name| {
        let cells = (0..holds.len()).map(|hi| by_hold_param.remove(&(hi, name.clone()))).collect();
        CustomHoldRow { name, cells }
    }).collect();
    Some((end_li, CustomHoldMatrix { holds, rows: rows_out, extra_rows }))
}

/// Top accent bar thickness and clear vertical breathing room below it inside each column/pane.
pub(crate) const PANE_FOCUS_BAR_H: f32 = 2.0;
pub(crate) const PANE_FOCUS_GAP: f32 = 8.0;

/// Responsive default, min, and max widths for the right `Detail` inspector pane:
/// defaults to ~50% of remaining workspace (`380..=520` pt comfortable measure), leaving
/// room for the center `Items` list, while letting users drag wider up to `max_w`.
pub(crate) fn detail_panel_bounds(avail: f32, saved: Option<f32>) -> (f32, f32, f32) {
    let min_w = 300.0_f32.min((avail - 220.0).max(220.0));
    let max_w = (avail - 260.0).max(min_w);
    let auto_w = (avail * 0.50).clamp(380.0, 520.0).clamp(min_w, max_w);
    let default_w = saved.filter(|w| w.is_finite() && *w > 0.0).unwrap_or(auto_w).clamp(min_w, max_w);
    (default_w, min_w, max_w)
}

enum ItemsNavStop {
    CrossView(usize),
    CrossFilter(usize),
    CrossRow { row_indices: Vec<Option<usize>> },
    FnMode { fold_id: Vec<String>, count: usize },
    FnTile { slots: Vec<Option<usize>> },
    CustomKeySurface { fold_id: Vec<String>, count: usize },
    Row(usize),
    NoRecord { label: String, depth: usize, at: i64 },
    Heading(Vec<String>),
}

impl App {
    /// Identify redundant internal mode/memory-bookkeeping rows purely from definition metadata
    /// (`camera.live_mode` and `camera.text.memory_register_menu`).
    pub(crate) fn is_internal_mode_row(&self, s: &Setting, target: usize) -> bool {
        if s.expert {
            return true;
        }
        if s.row.len() != 1 {
            return false;
        }
        let live_row = self.schema.camera.live_mode.as_ref()
            .and_then(|lm| self.index_of_key(&lm.key))
            .and_then(|i| self.schema.settings[i].row.first())
            .map(String::as_str);
        let mem_reg_row = self.schema.camera.text.memory_register_menu.as_deref().filter(|t| !t.is_empty());
        (live_row.is_some_and(|r| s.row[0] == r) && (s.in_sets || !s.scalar))
            || (mem_reg_row.is_some_and(|r| s.row[0] == r) && !s.in_sets && target == 0)
    }

    /// A small count of edits in a pill, like the badges on the camera's menu tabs: the edit's orange.
    pub(crate) fn badge(ui: &mut egui::Ui, text: String, hover: &str) {
        let (fill, ink) = (tone::edit(ui.visuals()), tone::on_edit(ui.visuals()));
        let r = egui::Frame::new().fill(fill).corner_radius(8.0).inner_margin(egui::Margin::symmetric(6, 1))
            .show(ui, |ui| { ui.label(RichText::new(text).small().strong().color(ink)); }).response;
        r.on_hover_text(hover);
    }

    /// A small count of rows that differ in a pill, Compare's: the pale amber of a value that differs, so it is not
    /// taken for a count of edits.
    fn diff_badge(ui: &mut egui::Ui, text: String, hover: &str) {
        let (fill, ink) = (tone::differs_mark(ui.visuals()), tone::on_differs(ui.visuals()));
        let r = egui::Frame::new().fill(fill).corner_radius(8.0).inner_margin(egui::Margin::symmetric(6, 1))
            .show(ui, |ui| { ui.label(RichText::new(text).small().strong().color(ink)); }).response;
        r.on_hover_text(hover);
    }

    /// The camera's menus to pick one of (`menus`: two or more in the definition, the rows as on the camera), at the
    /// head of the Menu, Edit's and Compare's alike: the definition's words before them (`text.menus_label`, its hover
    /// `text.menus_hover`), then one button per menu in the definition's order, labelled from it, the menu shown
    /// pressed, each with its hover (`menu_hover`: the file's own mode says so). In Compare (`differences`) each says
    /// how many rows differ in it. A click shows that menu and changes nothing in the file (`set_menu`). Nothing
    /// without menus.
    fn menu_selector(&mut self, ui: &mut egui::Ui, differences: Option<Vec<usize>>) {
        let menus: Vec<(String, String, String)> = self.menus().iter().map(|m| (m.name.clone(), m.display_label().to_string(), self.menu_hover(&m.name))).collect();
        if menus.is_empty() {
            return;
        }
        let (label, hover) = (self.schema.camera.text.menus_label().to_string(), self.schema.camera.text.menus_hover().to_string());
        ui.label(RichText::new(label).strong()).on_hover_text(&hover);
        let now = self.menu_shown();
        let mut pick = None;
        ui.horizontal_wrapped(|ui| {
            for (i, (name, shown_label, tip)) in menus.iter().enumerate() {
                // named by its label, its pressed state told to screen readers (a selectable button)
                let r = ui.selectable_label(now.as_deref() == Some(name.as_str()), shown_label).on_hover_text(if tip.is_empty() { &hover } else { tip });
                if r.clicked() {
                    pick = Some(name.clone());
                }
                if let Some(&n) = differences.as_ref().and_then(|d| d.get(i)).filter(|n| **n > 0) {
                    Self::diff_badge(ui, n.to_string(), &format!("rows that differ in the {name} menu"));
                }
            }
        });
        if let Some(m) = pick {
            self.set_menu(&m);
            self.diff_cursor = None;
            self.cmp_head = None;
        }
        ui.add_space(4.0);
    }

    /// Reserve a fixed top strip for a pane's focus bar and paint a crisp 2 px accent rule when active,
    /// keeping column headings at a consistent y-offset with clear breathing room above the text.
    pub(crate) fn pane_focus_bar(ui: &mut egui::Ui, focused: bool) {
        let top = ui.cursor().top();
        let x_range = ui.max_rect().x_range();
        if focused {
            let bar = egui::Rect::from_x_y_ranges(x_range, top..=(top + PANE_FOCUS_BAR_H));
            ui.painter().rect_filled(bar, 1.0, ui.visuals().selection.stroke.color);
        }
        ui.add_space(PANE_FOCUS_BAR_H + PANE_FOCUS_GAP);
    }

    /// Apply muted selection visuals inside inactive panes while keeping widget IDs intact.
    pub(crate) fn with_muted_selection<R>(ui: &mut egui::Ui, focused: bool, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
        if focused {
            return body(ui);
        }
        let prev = ui.visuals().selection;
        let v = ui.visuals().clone();
        ui.visuals_mut().selection.bg_fill = tone::boxed(&v);
        ui.visuals_mut().selection.stroke = egui::Stroke::new(1.0_f32, v.text_color());
        let out = body(ui);
        ui.visuals_mut().selection = prev;
        out
    }

    /// Finder-column-style pane framing: reserves clear top space for the 2 px active rule and renders
    /// full accent selection when focused, or muted neutral grey selection when inactive.
    pub(crate) fn with_pane_focus<R>(ui: &mut egui::Ui, focused: bool, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
        Self::pane_focus_bar(ui, focused);
        Self::with_muted_selection(ui, focused, body)
    }

    /// One entry of the Menu (`BarEntry`), Edit's or Compare's: its colour mark (Main's in the strong text colour, none
    /// for All settings), its words `text`, chosen or not, its hover, and its badge (Compare's `diff`: the rows that
    /// differ; Edit's: the settings edited, `badge_hover`). True when clicked.
    fn bar_entry_ui(ui: &mut egui::Ui, e: &BarEntry, text: String, selected: bool, diff: bool, badge_hover: &str) -> bool {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(6.0, 20.0), egui::Sense::hover());
            let mark = match (&e.key, e.color) {
                (BarKey::All, _) => None,
                (_, Some(c)) => Some(c),
                (_, None) => Some(ui.visuals().strong_text_color()),
            };
            if let Some(c) = mark {
                ui.painter().rect_filled(rect, 2.0, c);
            }
            let r = ui.selectable_label(selected, RichText::new(text));
            let r = match &e.hover { Some(h) => r.on_hover_text(h), None => r };
            if e.badge > 0 {
                if diff { Self::diff_badge(ui, e.badge.to_string(), badge_hover) } else { Self::badge(ui, e.badge.to_string(), badge_hover) }
            }
            r.clicked()
        }).inner
    }

    /// Whether Edit shows the page of the Menu's entry `key`.
    fn shows_entry(&self, key: &BarKey) -> bool {
        match key {
            BarKey::All => self.view == View::All,
            BarKey::Main => self.view == View::Main,
            BarKey::MyMenu => self.view == View::MyMenu,
            BarKey::Tab(t) => self.view == View::Tab(t.clone()),
        }
    }

    /// Edit's Menu: the camera's menus to pick one of (`menu_selector`), then the entries of the menu shown
    /// (`edit_entries`: All settings, Main, My Menu, the tabs with how many settings each lists, Other and what the menus
    /// do not hold, each with its edits), then the pages beside them (the search's results, the memories, the exposure
    /// page, All edits, and Expert mode's).
    pub(crate) fn side_bar(&mut self, ui: &mut egui::Ui) {
        // the entry the search's "This tab" scopes to: kept while a tab's page is shown, and the search page keeps
        // the one shown before it (the search overlays that tab); any other page clears it, so the scope falls back
        // to every tab with no tab context (`search_scope_tab`)
        match &self.view {
            View::Tab(t) => self.prefs.search_tab = Some(t.clone()),
            View::Search => {}
            _ => self.prefs.search_tab = None,
        }
        if self.doc.is_some() {
            let side_rect = ui.max_rect();
            if !self.modal_open()
                && !ui.ctx().memory(|m| m.any_popup_open())
                && ui.input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|p| side_rect.contains(p)))
            {
                self.focus = Focus::Tabs;
                self.item_strip = None;
                self.items_has_grid_row.set(false);
            }
            let focused = self.focus == Focus::Tabs;
            Self::pane_focus_bar(ui, focused);
            // the camera's menus head the Menu, as on the page
            self.menu_selector(ui, None);
            let entries = self.edit_entries(self.target, self.menu_shown().as_deref(), &self.search, self.only_changed);
            let my_menu = self.schema.camera.text.my_menu_name().to_string();
            let mut go = None;
            Self::with_muted_selection(ui, focused, |ui| {
                ui.heading("Menu");
                ui.add_space(4.0);
                for e in &entries {
                    let selected = self.shows_entry(&e.key);
                    // All settings and tabs say how many settings they list; Main says nothing, My Menu's words say it
                    let text = match (&e.key, e.count) {
                        (BarKey::All | BarKey::Tab(_), Some(n)) => format!("{}  ({n})", e.label),
                        _ => e.label.clone(),
                    };
                    let hover = match &e.key {
                        BarKey::MyMenu => format!("places and settings edited in {my_menu}"),
                        BarKey::All => "edited settings across all tabs".to_string(),
                        _ => "settings edited in this tab".to_string(),
                    };
                    if Self::bar_entry_ui(ui, e, text, selected, false, &hover) {
                        go = Some(e.key.clone());
                    }
                }
            });
            match go {
                Some(BarKey::All) => {
                    self.nav_record_before_change();
                    self.sub_view = None;
                    self.item_strip = None;
                    self.items_has_grid_row.set(false);
                    self.view = View::All;
                    self.focus = Focus::Items;
                }
                Some(BarKey::Main) => {
                    self.nav_record_before_change();
                    self.sub_view = None;
                    self.item_strip = None;
                    self.items_has_grid_row.set(false);
                    self.view = View::Main;
                    self.focus = Focus::Tabs;
                }
                Some(BarKey::MyMenu) => {
                    self.nav_record_before_change();
                    self.sub_view = None;
                    self.item_strip = None;
                    self.items_has_grid_row.set(false);
                    self.view = View::MyMenu;
                    self.focus = Focus::Tabs;
                }
                Some(BarKey::Tab(t)) => {
                    self.nav_record_before_change();
                    self.sub_view = None;
                    self.item_strip = None;
                    self.items_has_grid_row.set(false);
                    self.view = View::Tab(t);
                    self.focus = Focus::Groups;
                }
                None => {}
            }
            ui.separator();
            if !self.search.trim().is_empty() {
                let n = self.search_hits().len();
                if ui.selectable_label(self.view == View::Search, format!("🔍 Search results ({n})")).clicked() {
                    self.item_strip = None;
                    self.items_has_grid_row.set(false);
                    self.view = View::Search;
                    self.focus = Focus::Tabs;
                }
            }
            if !self.dial_sets().is_empty() && ui.selectable_label(self.view == View::Memories, self.memories_title()).on_hover_text("The memories on the mode dial beside the live settings: recall one into the live settings, or register the live settings into one").clicked() {
                self.item_strip = None;
                self.items_has_grid_row.set(false);
                self.view = View::Memories;
                self.focus = Focus::Tabs;
            }
            // the lines All edits lists, setting by setting (`edit_lines`)
            let n_changes = self.doc.as_ref().map(|d| self.edit_lines(&d.original, &d.edited).len()).unwrap_or(0);
            if ui.selectable_label(self.view == View::Changes, format!("All edits ({n_changes})")).clicked() {
                self.item_strip = None;
                self.items_has_grid_row.set(false);
                self.view = View::Changes;
                self.focus = Focus::Tabs;
            }
            if self.expert_record_pages() {
                if ui.selectable_label(self.view == View::Unmapped, "Unmapped records").clicked() {
                    self.item_strip = None;
                    self.items_has_grid_row.set(false);
                    self.view = View::Unmapped;
                    self.focus = Focus::Tabs;
                }
                if ui.selectable_label(self.view == View::Records, "Record map").on_hover_text("Every record of the set in file order, mapped or not, so an unmapped record can be read next to its neighbours").clicked() {
                    self.item_strip = None;
                    self.items_has_grid_row.set(false);
                    self.view = View::Records;
                    self.focus = Focus::Tabs;
                }
            }
        }
        if self.doc.is_some() || self.ftp_doc.is_some() {
            if self.doc.is_some() {
                ui.separator();
            } else {
                let side_rect = ui.max_rect();
                if !self.modal_open()
                    && !ui.ctx().memory(|m| m.any_popup_open())
                    && ui.input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|p| side_rect.contains(p)))
                {
                    self.focus = Focus::Tabs;
                    self.item_strip = None;
                    self.items_has_grid_row.set(false);
                }
                Self::pane_focus_bar(ui, self.focus == Focus::Tabs);
                ui.heading("Menu");
                ui.add_space(4.0);
            }
            let edits = self.ftp_doc.as_ref().map_or(0, |f| f.changed_count());
            let lbl = if edits > 0 {
                format!("📡 FTP Settings ({edits})")
            } else {
                "📡 FTP Settings".to_string()
            };
            if ui.selectable_label(self.view == View::Ftp, lbl)
                .on_hover_text("Open or edit encrypted Sony FTP transfer settings (FTPSET.DAT)")
                .clicked()
            {
                self.item_strip = None;
                self.items_has_grid_row.set(false);
                self.view = View::Ftp;
                self.focus = if self.doc.is_some() { Focus::Tabs } else { Focus::Items };
            }
        }
        if self.doc.is_some() && self.expert_tech_details() {
            ui.separator();
            ui.label(RichText::new(format!("{} known settings", self.schema.settings.len())).small().color(tone::weak(ui.visuals())))
                .on_hover_text("The settings the editor can name for this camera. Where they come from: ⚙ Settings > Camera support & web page");
        }
    }

    /// Compare's Menu, the same as Edit's: the camera's menus to pick one of, each with how many rows differ in it, then
    /// "All settings" and Edit's entries in the menu shown (`compare_bar`), each with how many rows it lists and how many
    /// of them differ between the columns. A click shows that entry's rows (`compare_entry`); an entry the menu no longer
    /// lists gives way to All settings.
    pub(crate) fn compare_side_bar(&mut self, ui: &mut egui::Ui) {
        let cols = self.cols.clone();
        let any_mode = Self::any_mode_col(&cols);
        // a row's standing worked out once a frame, whichever entries and menus list it
        let seen: std::cell::RefCell<std::collections::HashMap<String, bool>> = Default::default();
        let differs = |s: &Setting| {
            if let Some(&d) = seen.borrow().get(&s.key) {
                return d;
            }
            let d = self.row_differs(&cols, s);
            seen.borrow_mut().insert(s.key.clone(), d);
            d
        };
        let differences = (!any_mode && cols.len() >= 2 && !self.menus().is_empty()).then(|| self.menu_differences(&self.search, &differs));
        let bar_menu = (!any_mode).then(|| self.compare_menu()).flatten();
        let entries = self.compare_bar(bar_menu.as_deref(), &self.search, &differs);
        let side_rect = ui.max_rect();
        if !self.modal_open()
            && !ui.ctx().memory(|m| m.any_popup_open())
            && ui.input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|p| side_rect.contains(p)))
        {
            self.focus = Focus::Tabs;
        }
        Self::pane_focus_bar(ui, self.focus == Focus::Tabs);
        if !any_mode {
            self.menu_selector(ui, differences);
        }
        if !entries.iter().any(|e| e.key == self.compare_key()) {
            self.compare_entry = BarKey::All;
        }
        let mut go = None;
        Self::with_muted_selection(ui, self.focus == Focus::Tabs, |ui| {
            ui.heading("Menu");
            ui.add_space(4.0);
            for e in &entries {
                let selected = e.key == self.compare_key();
                let text = format!("{}  ({})", e.label, e.count.unwrap_or_default());
                if Self::bar_entry_ui(ui, e, text, selected, true, "rows that differ between the columns") {
                    go = Some(e.key.clone());
                }
            }
        });
        if let Some(k) = go {
            self.compare_entry = k;
            self.diff_cursor = None;
            self.cmp_head = None;
            self.focus = Focus::Tabs;
        }
    }

    /// Up and Down while the arrow keys move in the Menu (`Focus::Tabs`, Left from the groups in Edit, a click on an
    /// entry in Compare): the previous or next of the Menu's own entries (`bar_keys`: Main, My Menu, the tabs, Other and
    /// what the menus do not hold; in Compare All settings first), the keys taken so the columns' keys do not move too.
    /// Only plain arrows: Alt with them steps through Compare's differences.
    pub(crate) fn bar_nav(&mut self, ctx: &egui::Context) {
        let no_doc = match self.mode {
            Mode::Edit => self.doc.is_none(),
            Mode::Compare => self.primary_doc().is_none(),
        };
        let single_content_edit = self.mode == Mode::Edit && !matches!(self.view, View::Tab(_) | View::All);
        if no_doc
            || self.modal_open()
            || (self.focus != Focus::Tabs && !single_content_edit)
            || typing(ctx)
            || ctx.memory(|m| m.any_popup_open())
            || ctx.is_context_menu_open()
        {
            return;
        }
        let menu = self.menu_shown();
        let (keys, now) = match self.mode {
            Mode::Edit => {
                let now = match &self.view {
                    View::All => Some(BarKey::All),
                    View::Main => Some(BarKey::Main),
                    View::MyMenu => Some(BarKey::MyMenu),
                    View::Tab(t) => Some(BarKey::Tab(t.clone())),
                    _ => None,
                };
                (self.bar_keys(false, self.target, menu.as_deref(), &self.search, self.only_changed), now)
            }
            Mode::Compare if !self.compare_records => {
                let cmp_menu = (!Self::any_mode_col(&self.cols)).then_some(menu).flatten();
                (self.bar_keys(true, 0, cmp_menu.as_deref(), &self.search, false), Some(self.compare_key()))
            }
            Mode::Compare => return,
        };
        // a page the bar does not list (Only edited, a search): the keys start from its first entry
        let pos = now.as_ref().and_then(|n| keys.iter().position(|k| k == n));
        let arrow = |k: egui::Key| move |e: &egui::Event| matches!(e, egui::Event::Key { key, pressed: true, modifiers, .. } if *key == k && modifiers.is_none());
        let (up, down) = ctx.input_mut(|i| {
            let (up, down) = (i.events.iter().any(arrow(egui::Key::ArrowUp)), i.events.iter().any(arrow(egui::Key::ArrowDown)));
            i.events.retain(|e| !arrow(egui::Key::ArrowUp)(e) && !arrow(egui::Key::ArrowDown)(e));
            (up, down)
        });
        let step = if down { 1 } else if up { -1 } else { return };
        self.focus = Focus::Tabs;
        self.keep_focus(ctx);
        let next = match pos { Some(p) => step_in(keys.len(), p, step), None => (!keys.is_empty()).then_some(0) };
        let Some(key) = next.map(|i| keys[i].clone()) else { return };
        match self.mode {
            Mode::Edit => {
                let view = match key {
                    BarKey::All => View::All,
                    BarKey::Main => View::Main,
                    BarKey::MyMenu => View::MyMenu,
                    BarKey::Tab(t) => View::Tab(t),
                };
                self.nav_record_before_change();
                self.sub_view = None;
                // the row chosen stays chosen, as after a click on the entry
                let (item, key) = (self.item.clone(), self.item_key.clone());
                self.select(Some(view), None, item.as_deref().zip(key.as_deref()));
            }
            Mode::Compare => {
                self.compare_entry = key;
                self.diff_cursor = None;
                self.cmp_head = None;
            }
        }
    }

    pub(crate) fn changed(&self, s: &Setting) -> bool {
        self.doc.as_ref().is_some_and(|d| Self::setting_changed_in(d, self.target, s))
    }

    /// Value of a row as the camera would show it (text settings show their text).
    pub(crate) fn row_value(&self, s: &Setting) -> String {
        self.row_value_in(self.target, s)
    }

    /// Value of a row in the set `target` (`row_value`), as the My Menu page shows the live settings whatever set is
    /// being edited.
    pub(crate) fn row_value_in(&self, target: usize, s: &Setting) -> String {
        let Some(doc) = &self.doc else { return String::new() };
        if s.text.is_some() {
            return doc.edited.sections.get(target).and_then(|sec| sec.get(s.id)).and_then(|r| r.text()).unwrap_or_default();
        }
        if !s.scalar && s.index.is_none() {
            let desc = Self::describe_in_set(&doc.edited, target, s);
            let raw = doc.edited.sections.get(target).and_then(|sec| sec.get(s.id)).map(|r| r.display_value());
            return match raw.filter(|raw| self.show_raw && s.text.is_none() && desc != *raw) {
                Some(raw) => format!("{desc}  [{raw}]"),
                None => desc,
            };
        }
        let v = doc.value(target, s.slot());
        let desc = Self::describe(s, v);
        match v.filter(|raw| self.show_raw && s.text.is_none() && desc != raw.to_string()) {
            Some(raw) => format!("{desc}  [{raw}]"),
            None => desc,
        }
    }

    /// Setting name, optionally badged with its record ID (e.g. "0x01d8" or "0x05db[0]") when show_record_ids is on.
    pub(crate) fn setting_title(&self, s: &Setting) -> String {
        if self.shows_record_ids() {
            format!("{}  {}", s.name, s.record_id_hex())
        } else {
            s.name.clone()
        }
    }

    /// What names a screen's row for folding (its master's labels and places, `menu_rows::fold_id`), and its
    /// also-kept section (that id and the section's words). The section is the one inversion of `folded`: it is
    /// OPEN while `folded` holds its key, so it is folded by default.
    fn screen_id(s: &Setting) -> Vec<String> {
        let labels: Vec<String> = s.row_mode.iter().chain(s.row.iter()).cloned().collect();
        menu_rows::fold_id(&labels, &s.row_at)
    }

    fn also_id(s: &Setting) -> Vec<String> {
        let mut id = Self::screen_id(s);
        id.push(menu_rows::ALSO_KEPT.to_string());
        id
    }

    /// What the items column draws: the group's lines a fold leaves shown, and under each screen's line its rail
    /// entries' labels with their panes' rows (`menu_rows::screen_panes`), then its also-kept section's head
    /// (`menu_rows::also_kept`) and, while it is open, its rows too.
    fn screen_items(&self, lines: &[Line], hidden: &[bool], rows: &[Vec<Setting>], tab: &str, group: &str) -> Vec<Item> {
        let mut out = Vec::new();
        for (li, l) in lines.iter().enumerate() {
            if hidden[li] {
                continue;
            }
            out.push(Item::Line(li));
            let Line::Screen { index, depth } = l else { continue };
            let s = &rows[*index][0];
            let screen_open = self.folded.contains(&Self::fold_key(tab, group, &Self::screen_id(s)));
            if !screen_open {
                continue;
            }
            for pane in menu_rows::screen_panes(s, rows) {
                if pane.rows.is_empty() {
                    continue;
                }
                out.push(Item::Pane(pane.label, depth + 1));
                out.extend(pane.rows.into_iter().map(|i| Item::Member(i, depth + 1)));
            }
            let also = menu_rows::also_kept(s, rows);
            if !also.is_empty() {
                let id = Self::also_id(s);
                let open = self.folded.contains(&Self::fold_key(tab, group, &id));
                out.push(Item::Also(also.len(), depth + 1, id));
                if open {
                    out.extend(also.into_iter().map(|i| Item::Member(i, depth + 1)));
                }
            }
        }
        out
    }

    fn layout_switch_ltr(&self, ui: &mut egui::Ui, set_flat: &mut Option<bool>) {
        let flat = self.prefs.flat_list;
        if ui.selectable_label(!flat, "As on the camera")
            .on_hover_text("The rows in the camera's order, each submenu's rows indented under it, as the camera's menu lists them")
            .clicked()
        {
            *set_flat = Some(false);
        }
        if ui.selectable_label(flat, "Flat list")
            .on_hover_text("Every setting of the group in one list")
            .clicked()
        {
            *set_flat = Some(true);
        }
    }

    fn layout_switch_rtl(&self, ui: &mut egui::Ui, set_flat: &mut Option<bool>) {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let flat = self.prefs.flat_list;
            if ui.selectable_label(flat, "Flat list")
                .on_hover_text("Every setting of the group in one list")
                .clicked()
            {
                *set_flat = Some(true);
            }
            if ui.selectable_label(!flat, "As on the camera")
                .on_hover_text("The rows in the camera's order, each submenu's rows indented under it, as the camera's menu lists them")
                .clicked()
            {
                *set_flat = Some(false);
            }
        });
    }

    /// Place the layout switch right-aligned when enough horizontal space remains, falling back to a wrapped row
    /// underneath when the container is narrow or the header title/controls use the width.
    fn layout_switch_in_header(&self, ui: &mut egui::Ui, set_flat: &mut Option<bool>) -> bool {
        if !self.places() {
            return true;
        }
        if ui.available_width() >= 220.0 {
            self.layout_switch_rtl(ui, set_flat);
            true
        } else {
            false
        }
    }

    /// Left group rail (`groups` panel) for `menu_view`.
    fn menu_group_rail_ui(
        &self,
        ui: &mut egui::Ui,
        tab: &str,
        groups: &[(String, bool, Vec<Vec<Setting>>)],
        pick_group: &mut Option<String>,
        focus_groups: &mut bool,
    ) {
        let group_focused = self.focus == Focus::Groups;
        egui::SidePanel::left("groups").resizable(true).default_width(220.0).show_inside(ui, |ui| {
            let rail_rect = ui.max_rect();
            if !self.modal_open()
                && !ui.ctx().memory(|m| m.any_popup_open())
                && ui.input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|p| rail_rect.contains(p)))
            {
                *focus_groups = true;
            }
            Self::with_pane_focus(ui, group_focused, |ui| {
                ui.label(RichText::new(tab).strong().color(tab_ink(ui.visuals(), &self.schema.camera, tab)));
                ui.separator();
                egui::ScrollArea::vertical().id_salt("groups_scroll").auto_shrink([false, false]).show(ui, |ui| {
                    for (name, family, rows) in groups {
                        let all: Vec<&Setting> = if *family { rows[0].iter().collect() } else { rows.iter().flatten().collect() };
                        let n = if *family {
                            rows[0].len()
                        } else if self.camera_layout() && !rows.iter().all(|r| !r[0].placed()) {
                            rows.iter().filter(|r| r[0].placed()).count()
                        } else {
                            rows.len()
                        };
                        let edited = if *family { all.iter().filter(|s| self.changed(s)).count() } else { rows.iter().filter(|r| r.iter().any(|s| self.changed(s))).count() };
                        let selected = Some(name) == self.group.as_ref();
                        // a group that is only the page an option opens, under the group of its owner's row, as Right
                        // opens it on the camera; a group of the camera's own that holds such a page (Color/Tone's
                        // Picture Profile row, Zebra Level's Custom boxes) is the camera's group, not a page
                        let page = !*family && self.camera_layout() && all.iter().any(|s| s.on_page())
                            && !all.iter().any(|s| s.placed() && !s.on_page());
                        let text = RichText::new(if page { format!("› {name}  ({n})") } else { format!("{name}  ({n})") });
                        ui.horizontal(|ui| {
                            if page {
                                ui.add_space(12.0);
                            }
                            let resp = ui.selectable_label(selected, text);
                            let resp = if page { resp.on_hover_text("A page of settings an option opens on the camera (Right on it)") } else { resp };
                            if resp.clicked() {
                                *pick_group = Some(name.clone());
                            }
                            if edited > 0 {
                                Self::badge(ui, edited.to_string(), "settings edited in this group");
                            }
                        });
                    }
                });
            });
        });
    }

    /// Navigation toolbar for Edit mode: persistent Back / Forward history buttons and clickable breadcrumbs.
    fn edit_nav_bar_ui(&mut self, ui: &mut egui::Ui, tab: &str, group: Option<&str>) {
        if self.nav_back.is_empty() && self.nav_forward.is_empty() && group.is_none() {
            return;
        }
        let mut go_back = false;
        let mut go_forward = false;
        let mut jump_to_group = false;
        let mut jump_to_owner: Option<(String, String)> = None;
        let cur_sub = self.sub_view.clone();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if ui.add_enabled(!self.nav_back.is_empty(), egui::Button::new("◀").small())
                .on_hover_text("Back (Cmd+[ or Alt+Left)")
                .clicked()
            {
                go_back = true;
            }
            if ui.add_enabled(!self.nav_forward.is_empty(), egui::Button::new("▶").small())
                .on_hover_text("Forward (Cmd+] or Alt+Right)")
                .clicked()
            {
                go_forward = true;
            }
            if !tab.is_empty() {
                ui.add_space(4.0);
                if ui.selectable_label(false, RichText::new(tab).small().color(tab_ink(ui.visuals(), &self.schema.camera, tab)))
                    .on_hover_text("Jump to tab")
                    .clicked()
                {
                    jump_to_group = true;
                }
                if let Some(g) = group {
                    ui.label(RichText::new("›").small().color(tone::weak(ui.visuals())));
                    if cur_sub.is_some() {
                        if ui.selectable_label(false, RichText::new(g).small())
                            .on_hover_text(format!("Back to {g}"))
                            .clicked()
                        {
                            jump_to_group = true;
                        }
                    } else {
                        ui.label(RichText::new(g).small().strong());
                    }
                }
                match &cur_sub {
                    Some(GroupSubView::OptionPage { owner_key, owner_name, option, .. }) => {
                        ui.label(RichText::new("›").small().color(tone::weak(ui.visuals())));
                        if ui.selectable_label(false, RichText::new(owner_name).small())
                            .on_hover_text(format!("Back to {owner_name}"))
                            .clicked()
                        {
                            jump_to_owner = Some((owner_name.clone(), owner_key.clone()));
                        }
                        ui.label(RichText::new("›").small().color(tone::weak(ui.visuals())));
                        ui.label(RichText::new(option).small().strong());
                    }
                    Some(GroupSubView::FamilyTable { family_title, .. }) => {
                        ui.label(RichText::new("›").small().color(tone::weak(ui.visuals())));
                        ui.label(RichText::new(family_title).small().strong());
                    }
                    None => {}
                }
            }
        });
        if go_back {
            self.nav_go_back();
        } else if go_forward {
            self.nav_go_forward();
        } else if let Some((own_name, own_key)) = jump_to_owner {
            self.nav_record_before_change();
            self.sub_view = None;
            self.select(None, group.map(str::to_string), Some((&own_name, &own_key)));
            self.focus = Focus::Items;
        } else if jump_to_group && self.sub_view.is_some() {
            self.nav_record_before_change();
            self.sub_view = None;
            self.focus = Focus::Items;
        }
    }

    /// Family-group side-by-side table view (e.g., dedicated Picture Profile / Creative Look group).
    fn menu_family_group_ui(&mut self, ui: &mut egui::Ui, gname: &str, rows: &[Vec<Setting>], editable: bool, actions: &mut Vec<Action>) {
        let mut fold_every = None;
        let mut set_flat = None;
        let cur_tab = match &self.view {
            View::Tab(t) => t.clone(),
            _ => String::new(),
        };
        let items_focused = self.focus == Focus::Items;
        egui::CentralPanel::default().show_inside(ui, |ui| {
            Self::with_pane_focus(ui, items_focused, |ui| {
                self.focus_items_on_click(ui);
                self.edit_nav_bar_ui(ui, &cur_tab, Some(gname));
                let mut drew_switch = false;
                ui.horizontal(|ui| {
                    ui.label(RichText::new(gname).strong());
                    let ctx = ui.ctx().clone();
                    let keys = |s: &egui::KeyboardShortcut| ctx.format_shortcut(s);
                    if ui.small_button("Collapse all").on_hover_text(format!("Fold the table ({})", keys(&KEY_COLLAPSE_ALL))).clicked() { fold_every = Some(true); }
                    if ui.small_button("Expand all").on_hover_text(format!("Open the table ({})", keys(&KEY_EXPAND_ALL))).clicked() { fold_every = Some(false); }
                    drew_switch = self.layout_switch_in_header(ui, &mut set_flat);
                });
                if !drew_switch {
                    ui.horizontal_wrapped(|ui| self.layout_switch_ltr(ui, &mut set_flat));
                }
                ui.separator();
                if let Some(collapse) = fold_every.take() {
                    self.fold_all(collapse);
                }
                egui::ScrollArea::both().id_salt("family_scroll").auto_shrink([false, false]).show(ui, |ui| {
                    self.pp_table(ui, gname, &rows[0], editable, actions);
                });
            });
        });
        if let Some(flat) = set_flat {
            self.set_flat_list(flat);
        }
    }

    /// Drilled-in FamilyTable sub-view opened from a group header or inline detail panel.
    #[allow(clippy::too_many_arguments)]
    fn menu_drilled_family_ui(
        &mut self,
        ui: &mut egui::Ui,
        tab: &str,
        gname: &str,
        group_fams: &[(String, Vec<Setting>)],
        active_fam_table: &str,
        editable: bool,
        actions: &mut Vec<Action>,
    ) {
        let fam_idx = group_fams.iter().position(|(t, _)| t == active_fam_table).unwrap_or(0);
        let (active_title, active_settings) = &group_fams[fam_idx];
        let mut fold_every = None;
        let mut set_flat = None;
        let mut next_sub: Option<Option<GroupSubView>> = None;
        let items_focused = self.focus == Focus::Items;
        egui::CentralPanel::default().show_inside(ui, |ui| {
            Self::with_pane_focus(ui, items_focused, |ui| {
                self.focus_items_on_click(ui);
                self.edit_nav_bar_ui(ui, tab, Some(gname));
                let mut drew_switch = false;
                ui.horizontal(|ui| {
                    ui.label(RichText::new(active_title).strong());
                    drew_switch = self.layout_switch_in_header(ui, &mut set_flat);
                });
                if !drew_switch {
                    ui.horizontal_wrapped(|ui| self.layout_switch_ltr(ui, &mut set_flat));
                }
                ui.horizontal_wrapped(|ui| {
                    if group_fams.len() > 1 {
                        for (title, _) in group_fams {
                            let on = title == active_title;
                            if ui.selectable_label(on, title).clicked() && !on {
                                next_sub = Some(Some(GroupSubView::FamilyTable {
                                    tab: tab.to_string(),
                                    group: gname.to_string(),
                                    family_title: title.clone(),
                                }));
                            }
                        }
                    }
                    let ctx = ui.ctx().clone();
                    let keys = |s: &egui::KeyboardShortcut| ctx.format_shortcut(s);
                    if ui.small_button("Collapse all").on_hover_text(format!("Fold the table ({})", keys(&KEY_COLLAPSE_ALL))).clicked() { fold_every = Some(true); }
                    if ui.small_button("Expand all").on_hover_text(format!("Open the table ({})", keys(&KEY_EXPAND_ALL))).clicked() { fold_every = Some(false); }
                });
                ui.separator();
                if let Some(collapse) = fold_every.take() {
                    self.fold_all(collapse);
                }
                egui::ScrollArea::both().id_salt(("group_family_scroll", tab, gname, active_title)).auto_shrink([false, false]).show(ui, |ui| {
                    self.pp_table(ui, active_title, active_settings, editable, actions);
                });
            });
        });
        if let Some(sv) = next_sub {
            self.nav_record_before_change();
            self.sub_view = sv;
        }
        if let Some(flat) = set_flat {
            self.set_flat_list(flat);
        }
    }

    /// Keep selection valid within `active_rows`/`lines`, promoting sub-choices to owner and unfolding ancestors.
    fn menu_sync_selection(&mut self, active_rows: &[Vec<Setting>], lines: &[Line], tab: &str, gname: &str, in_option_page: bool) {
        let fold_key = |path: &[String]| Self::fold_key(tab, gname, path);
        if !in_option_page {
            if let Some(i) = Self::pick_row(active_rows, self.item.as_ref(), self.item_key.as_ref()).filter(|i| !menu_rows::order(lines).contains(i)) {
                if let Some(o) = menu_rows::beside_owner(active_rows.iter().map(|r| &r[0]), &active_rows[i][0]) {
                    self.select(None, self.group.clone(), Some((&o.name, &o.key)));
                    self.sub_focus = Some(active_rows[i][0].key.clone());
                    self.sub_scroll.set(true);
                }
            }
        }
        match Self::pick_row(active_rows, self.item.as_ref(), self.item_key.as_ref()) {
            None => {
                let hidden = menu_rows::hidden(lines, active_rows, |p| self.folded.contains(&fold_key(p)));
                let head_shown = self.item_head.as_ref().is_some_and(|p| lines.iter().zip(&hidden).any(|(l, h)| !h && matches!(l, Line::Heading { path, at, .. } if menu_rows::fold_id(path, at) == *p)));
                let norec_shown = self.item_no_record.as_ref().is_some_and(|(nl, nd, na)| {
                    lines.iter().zip(&hidden).any(|(l, h)| !*h && matches!(l, Line::NoRecord { label, depth, at } if label == nl && depth == nd && at == na))
                });
                if !head_shown && !norec_shown && self.item_strip.is_none() {
                    self.item_no_record = None;
                    let first_line = lines.iter().zip(&hidden).find(|(l, h)| {
                        !*h && match l {
                            Line::Heading { .. } | Line::Row { .. } | Line::Screen { .. } => true,
                            Line::NoRecord { label, .. } => !self.is_memory_register_label(label),
                            _ => false,
                        }
                    });
                    match first_line {
                        Some((Line::Heading { path, at, .. }, _)) => {
                            self.select(None, self.group.clone(), None);
                            self.item_head = Some(menu_rows::fold_id(path, at));
                        }
                        Some((Line::Row { index, .. } | Line::Screen { index, .. }, _)) => {
                            let s = &active_rows[*index][0];
                            self.select(None, self.group.clone(), Some((s.name.as_str(), s.key.as_str())));
                        }
                        Some((Line::NoRecord { label, depth, at }, _)) => {
                            self.select(None, self.group.clone(), None);
                            self.item_no_record = Some((label.clone(), *depth, *at));
                        }
                        _ => self.select(None, self.group.clone(), None),
                    }
                }
            }
            Some(i) => {
                let mut unfolded = false;
                if let Some(at) = lines.iter().position(|l| matches!(l, Line::Row { index, .. } | Line::Screen { index, .. } if *index == i)) {
                    for p in menu_rows::headings_above(lines, active_rows, at) {
                        unfolded |= self.folded.remove(&fold_key(&p));
                    }
                } else if let Some(at) = lines.iter().position(|l| {
                    matches!(l, Line::Screen { index, .. } if menu_rows::screen_panes(&active_rows[*index][0], active_rows).iter().any(|p| p.rows.contains(&i)))
                }) {
                    for p in menu_rows::headings_above(lines, active_rows, at) {
                        unfolded |= self.folded.remove(&fold_key(&p));
                    }
                    if let Line::Screen { index, .. } = &lines[at] {
                        unfolded |= self.folded.insert(fold_key(&Self::screen_id(&active_rows[*index][0])));
                    }
                } else if let Some(at) = lines.iter().position(|l| matches!(l, Line::Screen { index, .. } if menu_rows::also_kept(&active_rows[*index][0], active_rows).contains(&i))) {
                    for p in menu_rows::headings_above(lines, active_rows, at) {
                        unfolded |= self.folded.remove(&fold_key(&p));
                    }
                    if let Line::Screen { index, .. } = &lines[at] {
                        unfolded |= self.folded.insert(fold_key(&Self::screen_id(&active_rows[*index][0])));
                        unfolded |= self.folded.insert(fold_key(&Self::also_id(&active_rows[*index][0])));
                    }
                }
                if unfolded {
                    self.remember_folds();
                }
            }
        }
    }

    /// Step Up/Down through focusable `items` when `Focus::Items` is active; returns whether selection moved.
    fn line_depth(l: &Line) -> usize {
        match l {
            Line::Heading { depth, .. } | Line::Row { depth, .. } | Line::Screen { depth, .. } | Line::NoRecord { depth, .. } => *depth,
            _ => 0,
        }
    }

    fn items_extra_stops(&self, lines: &[Line], extra_lines: &[usize], tab: &str, gname: &str, stops: &mut Vec<ItemsNavStop>) {
        let mut hidden_under: Option<usize> = None;
        for &li in extra_lines {
            let row_depth = Self::line_depth(&lines[li]);
            if hidden_under.is_some_and(|d| row_depth > d) {
                continue;
            }
            hidden_under = None;
            match &lines[li] {
                Line::Heading { depth, path, at, .. } => {
                    let id = menu_rows::fold_id(path, at);
                    if self.folded.contains(&Self::fold_key(tab, gname, &id)) {
                        hidden_under = Some(*depth);
                    }
                    stops.push(ItemsNavStop::Heading(id));
                }
                Line::Row { index, .. } | Line::Screen { index, .. } => {
                    stops.push(ItemsNavStop::Row(*index));
                }
                Line::NoRecord { label, depth, at } if !self.is_memory_register_label(label) => {
                    stops.push(ItemsNavStop::NoRecord { label: label.clone(), depth: *depth, at: *at });
                }
                _ => {}
            }
        }
    }

    fn items_enter_detail(&mut self, stops: &[ItemsNavStop], from_pos: usize, active_rows: &[Vec<Setting>]) {
        let cur = Self::pick_row(active_rows, self.item.as_ref(), self.item_key.as_ref());
        let cur_visible = cur.is_some_and(|c| {
            stops.iter().any(|st| match st {
                ItemsNavStop::Row(i) => *i == c,
                ItemsNavStop::FnTile { slots } | ItemsNavStop::CrossRow { row_indices: slots } => slots.contains(&Some(c)),
                _ => false,
            })
        });
        if !cur_visible {
            let first_row = |st: &ItemsNavStop| -> Option<(Option<usize>, usize)> {
                match st {
                    ItemsNavStop::Row(i) => Some((None, *i)),
                    ItemsNavStop::FnTile { slots } | ItemsNavStop::CrossRow { row_indices: slots } => {
                        slots.iter().enumerate().find_map(|(c, o)| o.map(|ri| (Some(c), ri)))
                    }
                    _ => None,
                }
            };
            if let Some((col_opt, ri)) = stops[from_pos..].iter().find_map(first_row).or_else(|| stops.iter().find_map(first_row)) {
                if let Some(c) = col_opt {
                    self.cross_col = c;
                }
                self.select(None, self.group.clone(), Some((&active_rows[ri][0].name, &active_rows[ri][0].key)));
            }
        }
        if self.item.is_some() {
            self.focus = Focus::Detail;
            self.item_strip = None;
            self.item_head = None;
            self.detail_cursor.set(None);
            self.detail_sub_cursor.set(None);
            self.detail_scroll_cursor.set(true);
            self.detail_pane_sub.set(false);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn menu_step_items_nav(
        &mut self,
        ui: &egui::Ui,
        tab: &str,
        gname: &str,
        clean_mode: bool,
        only_changed: bool,
        cross_mat: Option<&crate::pages::customize::CrossModeMatrix>,
        cross_id: egui::Id,
        cross_active: &mut bool,
        active_rows: &[Vec<Setting>],
        lines: &[Line],
        items: &[Item],
    ) -> bool {
        if self.focus != Focus::Items || typing(ui.ctx()) || ui.input(|i| i.modifiers.alt || i.modifiers.command || i.modifiers.ctrl) {
            if self.focus != Focus::Items {
                self.items_has_grid_row.set(false);
            }
            return false;
        }
        let horiz = std::mem::take(&mut self.items_horiz_step);
        let activate = std::mem::take(&mut self.items_activate);
        let cur = Self::pick_row(active_rows, self.item.as_ref(), self.item_key.as_ref());

        struct FnMeta {
            fold_id: Vec<String>,
            tab_state_id: egui::Id,
            count: usize,
            active_idx: usize,
        }
        struct KeyMeta {
            fold_id: Vec<String>,
            surf_id: egui::Id,
            populated: Vec<crate::pages::customize::Surface>,
            active_idx: usize,
        }

        let mut stops: Vec<ItemsNavStop> = Vec::new();
        let mut fn_metas: Vec<FnMeta> = Vec::new();
        let mut key_metas: Vec<KeyMeta> = Vec::new();
        let mut cross_populated: Vec<crate::pages::customize::Surface> = Vec::new();
        let cross_surf_id = egui::Id::new(("ck_cross_surf", tab, gname));
        let cross_diff_id = egui::Id::new(("ck_cross_diff", tab, gname));
        let mut cross_filter_count = 1usize;
        let mut cross_filter_active = 0usize;

        if cross_mat.is_some() {
            stops.push(ItemsNavStop::CrossView(2));
        }

        if let (true, Some(mat)) = (*cross_active, cross_mat) {
            cross_populated = crate::pages::customize::Surface::ALL
                .iter()
                .copied()
                .filter(|&sf| mat.rows.iter().any(|r| r.surface == sf))
                .collect();
            cross_filter_count = if cross_populated.len() >= 2 { 1 + cross_populated.len() + 1 } else { 1 };
            let mut active_surf = ui.ctx().data(|d| d.get_temp::<Option<crate::pages::customize::Surface>>(cross_surf_id)).unwrap_or(None);
            if let Some(sf) = active_surf {
                if !cross_populated.contains(&sf) {
                    active_surf = None;
                }
            }
            let diff_only = ui.ctx().data(|d| d.get_temp::<bool>(cross_diff_id)).unwrap_or(false);
            cross_filter_active = if cross_populated.len() >= 2 {
                active_surf.and_then(|sf| cross_populated.iter().position(|&p| p == sf)).map_or(0, |i| i + 1)
            } else {
                0
            };
            stops.push(ItemsNavStop::CrossFilter(cross_filter_count));
            for r in &mat.rows {
                if active_surf.is_none_or(|sf| r.surface == sf)
                    && (!diff_only || r.differs)
                    && r.cells.iter().any(|c| c.is_some())
                {
                    stops.push(ItemsNavStop::CrossRow { row_indices: r.cells.clone() });
                }
            }
        } else {
            let mut pos = 0usize;
            while pos < items.len() {
                if clean_mode && !only_changed {
                    if let Item::Line(li) = &items[pos] {
                        if let Line::Heading { path, at, .. } = &lines[*li] {
                            let fold_id = menu_rows::fold_id(path, at);
                            let closed = self.folded.contains(&Self::fold_key(tab, gname, &fold_id));
                            if let Some((end_li, grid)) = crate::pages::customize::fn_menu_grid(lines, active_rows, *li) {
                                stops.push(ItemsNavStop::Heading(fold_id.clone()));
                                if !closed && !grid.groups.is_empty() {
                                    let tab_state_id = egui::Id::new(("fn_grid_tab", tab, gname, &fold_id));
                                    let mut active_idx = ui.ctx().data(|d| d.get_temp::<usize>(tab_state_id)).unwrap_or(0);
                                    if active_idx >= grid.groups.len() {
                                        active_idx = 0;
                                    }
                                    if self.item_strip.is_none() {
                                        if let Some(cur_row) = cur {
                                            if let Some(gpos) = grid.groups.iter().position(|g| g.upper.contains(&Some(cur_row)) || g.lower.contains(&Some(cur_row))) {
                                                active_idx = gpos;
                                            }
                                        }
                                    }
                                    if grid.groups.len() >= 2 {
                                        stops.push(ItemsNavStop::FnMode { fold_id: fold_id.clone(), count: grid.groups.len() });
                                    }
                                    fn_metas.push(FnMeta { fold_id: fold_id.clone(), tab_state_id, count: grid.groups.len(), active_idx });
                                    let grp = &grid.groups[active_idx];
                                    let cols = ui.ctx().data(|d| d.get_temp::<usize>(egui::Id::new(("fn_grid_cols", tab, gname, &fold_id)))).unwrap_or(6).max(1);
                                    for chunk in grp.upper.chunks(cols) {
                                        if chunk.iter().any(|s| s.is_some()) {
                                            stops.push(ItemsNavStop::FnTile { slots: chunk.to_vec() });
                                        }
                                    }
                                    for chunk in grp.lower.chunks(cols) {
                                        if chunk.iter().any(|s| s.is_some()) {
                                            stops.push(ItemsNavStop::FnTile { slots: chunk.to_vec() });
                                        }
                                    }
                                    self.items_extra_stops(lines, &grid.extra_lines, tab, gname, &mut stops);
                                }
                                pos += 1;
                                while let Some(Item::Line(next_li)) = items.get(pos) {
                                    if *next_li < end_li { pos += 1; } else { break; }
                                }
                                continue;
                            } else if let Some((end_li, panel)) = crate::pages::customize::custom_key_panel(lines, active_rows, *li) {
                                stops.push(ItemsNavStop::Heading(fold_id.clone()));
                                if !closed {
                                    let surf_id = egui::Id::new(("ck_surface", tab, gname, &fold_id));
                                    let active_surf = ui.ctx().data(|d| d.get_temp::<Option<crate::pages::customize::Surface>>(surf_id)).unwrap_or(None);
                                    let populated: Vec<crate::pages::customize::Surface> = crate::pages::customize::Surface::ALL
                                        .iter()
                                        .copied()
                                        .filter(|&sf| panel.controls.iter().any(|c| c.surface == sf))
                                        .collect();
                                    if populated.len() >= 2 {
                                        let active_idx = active_surf.and_then(|sf| populated.iter().position(|&p| p == sf)).map_or(0, |i| i + 1);
                                        stops.push(ItemsNavStop::CustomKeySurface { fold_id: fold_id.clone(), count: 1 + populated.len() });
                                        key_metas.push(KeyMeta { fold_id: fold_id.clone(), surf_id, populated, active_idx });
                                    }
                                    for ctrl in panel.controls.iter().filter(|c| active_surf.is_none_or(|sf| c.surface == sf)) {
                                        stops.push(ItemsNavStop::Row(ctrl.row_index));
                                    }
                                    self.items_extra_stops(lines, &panel.extra_lines, tab, gname, &mut stops);
                                }
                                pos += 1;
                                while let Some(Item::Line(next_li)) = items.get(pos) {
                                    if *next_li < end_li { pos += 1; } else { break; }
                                }
                                continue;
                            }
                        }
                    }
                }
                match &items[pos] {
                    Item::Line(li) => match &lines[*li] {
                        Line::Heading { path, at, .. } => stops.push(ItemsNavStop::Heading(menu_rows::fold_id(path, at))),
                        Line::Row { index, .. } | Line::Screen { index, .. } => stops.push(ItemsNavStop::Row(*index)),
                        Line::NoRecord { label, depth, at } if !self.is_memory_register_label(label) => {
                            stops.push(ItemsNavStop::NoRecord { label: label.clone(), depth: *depth, at: *at });
                        }
                        _ => {}
                    },
                    Item::Member(i, _) => stops.push(ItemsNavStop::Row(*i)),
                    _ => {}
                }
                pos += 1;
            }
        }

        let mut at_pos = if let Some(ref strip) = self.item_strip {
            let found = stops.iter().position(|st| match (strip, st) {
                (crate::window::ItemStrip::CrossView { .. }, ItemsNavStop::CrossView(_)) => true,
                (crate::window::ItemStrip::CrossFilter { .. }, ItemsNavStop::CrossFilter(_)) => true,
                (crate::window::ItemStrip::FnMode { fold_id: f1, .. }, ItemsNavStop::FnMode { fold_id: f2, .. }) => f1 == f2,
                (crate::window::ItemStrip::CustomKeySurface { fold_id: f1, .. }, ItemsNavStop::CustomKeySurface { fold_id: f2, .. }) => f1 == f2,
                _ => false,
            });
            if found.is_none() {
                self.item_strip = None;
            }
            found
        } else if let Some(ref head) = self.item_head {
            stops.iter().position(|st| matches!(st, ItemsNavStop::Heading(id) if id == head))
        } else if let Some((ref nl, nd, na)) = self.item_no_record {
            stops.iter().position(|st| matches!(st, ItemsNavStop::NoRecord { label, depth, at } if label == nl && *depth == nd && *at == na))
        } else {
            cur.and_then(|c| {
                stops.iter().position(|st| match st {
                    ItemsNavStop::Row(i) => *i == c,
                    ItemsNavStop::FnTile { slots } | ItemsNavStop::CrossRow { row_indices: slots } => slots.contains(&Some(c)),
                    _ => false,
                })
            })
        };
        if at_pos.is_none() && self.item_strip.is_none() && self.item_head.is_none() {
            at_pos = cur.and_then(|c| {
                stops.iter().position(|st| match st {
                    ItemsNavStop::Row(i) => *i == c,
                    ItemsNavStop::FnTile { slots } | ItemsNavStop::CrossRow { row_indices: slots } => slots.contains(&Some(c)),
                    _ => false,
                })
            });
        }

        let finish_grid = |app: &App, stops: &[ItemsNavStop], active_rows: &[Vec<Setting>]| {
            let final_cur = Self::pick_row(active_rows, app.item.as_ref(), app.item_key.as_ref());
            let on_grid = app.focus == Focus::Items
                && app.item_strip.is_none()
                && app.item_head.is_none()
                && stops.iter().any(|st| match st {
                    ItemsNavStop::FnTile { slots } | ItemsNavStop::CrossRow { row_indices: slots } => {
                        final_cur.is_some_and(|c| slots.contains(&Some(c)))
                    }
                    _ => false,
                });
            app.items_has_grid_row.set(on_grid);
        };

        if let Some(strip) = self.item_strip.clone() {
            let pos = at_pos.unwrap_or(0);
            if horiz != 0 {
                match &strip {
                    crate::window::ItemStrip::CrossView { idx } => {
                        let next = *idx as i32 + horiz;
                        if next < 0 {
                            self.focus = Focus::Groups;
                            self.item_strip = None;
                        } else if next >= 2 {
                            self.items_enter_detail(&stops, pos, active_rows);
                        } else {
                            let ni = next as usize;
                            self.item_strip = Some(crate::window::ItemStrip::CrossView { idx: ni });
                            *cross_active = ni == 1;
                            ui.ctx().data_mut(|d| d.insert_temp(cross_id, *cross_active));
                        }
                        finish_grid(self, &stops, active_rows);
                        return true;
                    }
                    crate::window::ItemStrip::CrossFilter { idx } => {
                        let next = *idx as i32 + horiz;
                        if next < 0 {
                            self.focus = Focus::Groups;
                            self.item_strip = None;
                        } else if next >= cross_filter_count as i32 {
                            self.items_enter_detail(&stops, pos, active_rows);
                        } else {
                            let ni = next as usize;
                            self.item_strip = Some(crate::window::ItemStrip::CrossFilter { idx: ni });
                            if cross_populated.len() >= 2 && ni <= cross_populated.len() {
                                let sf = if ni == 0 { None } else { Some(cross_populated[ni - 1]) };
                                ui.ctx().data_mut(|d| d.insert_temp(cross_surf_id, sf));
                            }
                        }
                        finish_grid(self, &stops, active_rows);
                        return true;
                    }
                    crate::window::ItemStrip::FnMode { fold_id, idx } => {
                        if let Some(meta) = fn_metas.iter().find(|m| &m.fold_id == fold_id) {
                            let next = *idx as i32 + horiz;
                            if next < 0 {
                                self.focus = Focus::Groups;
                                self.item_strip = None;
                            } else if next >= meta.count as i32 {
                                self.items_enter_detail(&stops, pos, active_rows);
                            } else {
                                let ni = next as usize;
                                self.item_strip = Some(crate::window::ItemStrip::FnMode { fold_id: fold_id.clone(), idx: ni });
                                ui.ctx().data_mut(|d| d.insert_temp(meta.tab_state_id, ni));
                            }
                            finish_grid(self, &stops, active_rows);
                            return true;
                        }
                    }
                    crate::window::ItemStrip::CustomKeySurface { fold_id, idx } => {
                        if let Some(meta) = key_metas.iter().find(|m| &m.fold_id == fold_id) {
                            let count = 1 + meta.populated.len();
                            let next = *idx as i32 + horiz;
                            if next < 0 {
                                self.focus = Focus::Groups;
                                self.item_strip = None;
                            } else if next >= count as i32 {
                                self.items_enter_detail(&stops, pos, active_rows);
                            } else {
                                let ni = next as usize;
                                self.item_strip = Some(crate::window::ItemStrip::CustomKeySurface { fold_id: fold_id.clone(), idx: ni });
                                let sf = if ni == 0 { None } else { Some(meta.populated[ni - 1]) };
                                ui.ctx().data_mut(|d| d.insert_temp(meta.surf_id, sf));
                            }
                            finish_grid(self, &stops, active_rows);
                            return true;
                        }
                    }
                }
            }
            if activate {
                match &strip {
                    crate::window::ItemStrip::CrossView { idx } => {
                        *cross_active = *idx == 1;
                        ui.ctx().data_mut(|d| d.insert_temp(cross_id, *cross_active));
                        finish_grid(self, &stops, active_rows);
                        return true;
                    }
                    crate::window::ItemStrip::CrossFilter { idx } => {
                        let cb_idx = cross_filter_count - 1;
                        if *idx == cb_idx {
                            let cur_diff = ui.ctx().data(|d| d.get_temp::<bool>(cross_diff_id)).unwrap_or(false);
                            ui.ctx().data_mut(|d| d.insert_temp(cross_diff_id, !cur_diff));
                        } else if cross_populated.len() >= 2 && *idx <= cross_populated.len() {
                            let sf = if *idx == 0 { None } else { Some(cross_populated[*idx - 1]) };
                            ui.ctx().data_mut(|d| d.insert_temp(cross_surf_id, sf));
                        }
                        finish_grid(self, &stops, active_rows);
                        return true;
                    }
                    crate::window::ItemStrip::FnMode { .. } | crate::window::ItemStrip::CustomKeySurface { .. } => {
                        finish_grid(self, &stops, active_rows);
                        return true;
                    }
                }
            }
        } else if horiz > 0 && self.item_head.is_some() {
            if let Some(pos) = at_pos {
                match stops.get(pos + 1) {
                    Some(ItemsNavStop::CustomKeySurface { fold_id, .. }) => {
                        let idx = key_metas.iter().find(|m| &m.fold_id == fold_id).map_or(0, |m| m.active_idx);
                        self.item_strip = Some(crate::window::ItemStrip::CustomKeySurface { fold_id: fold_id.clone(), idx });
                        self.item_head = None;
                    }
                    Some(ItemsNavStop::FnMode { fold_id, .. }) => {
                        let idx = fn_metas.iter().find(|m| &m.fold_id == fold_id).map_or(0, |m| m.active_idx);
                        self.item_strip = Some(crate::window::ItemStrip::FnMode { fold_id: fold_id.clone(), idx });
                        self.item_head = None;
                    }
                    Some(ItemsNavStop::FnTile { slots }) => {
                        if let Some((c, ri)) = slots.iter().enumerate().find_map(|(c, o)| o.map(|ri| (c, ri))) {
                            self.item_head = None;
                            self.item_strip = None;
                            self.cross_col = c;
                            self.select(None, self.group.clone(), Some((&active_rows[ri][0].name, &active_rows[ri][0].key)));
                        } else {
                            self.items_enter_detail(&stops, pos, active_rows);
                        }
                    }
                    Some(ItemsNavStop::Row(ri)) => {
                        self.item_head = None;
                        self.item_strip = None;
                        self.select(None, self.group.clone(), Some((&active_rows[*ri][0].name, &active_rows[*ri][0].key)));
                    }
                    Some(ItemsNavStop::NoRecord { label, depth, at }) => {
                        self.item_strip = None;
                        self.select(None, self.group.clone(), None);
                        self.item_no_record = Some((label.clone(), *depth, *at));
                    }
                    _ => self.items_enter_detail(&stops, pos, active_rows),
                }
                finish_grid(self, &stops, active_rows);
                return true;
            }
        } else if horiz != 0 {
            if let Some(pos) = at_pos {
                if let Some(ItemsNavStop::FnTile { slots } | ItemsNavStop::CrossRow { row_indices: slots }) = stops.get(pos) {
                    let col = cur.and_then(|c| slots.iter().position(|o| *o == Some(c))).unwrap_or(0);
                    let next_slot = if horiz < 0 {
                        (0..col).rev().find_map(|c| slots[c].map(|ri| (c, ri)))
                    } else {
                        ((col + 1)..slots.len()).find_map(|c| slots[c].map(|ri| (c, ri)))
                    };
                    if let Some((nc, ri)) = next_slot {
                        self.cross_col = nc;
                        self.select(None, self.group.clone(), Some((&active_rows[ri][0].name, &active_rows[ri][0].key)));
                    } else if horiz < 0 {
                        self.focus = Focus::Groups;
                    } else {
                        self.items_enter_detail(&stops, pos, active_rows);
                    }
                    finish_grid(self, &stops, active_rows);
                    return true;
                }
            }
        }

        let pos = at_pos.unwrap_or(0);
        let (up, down) = ui.input(|i| (i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown)));
        let to = if at_pos.is_none() && (up || down) && !stops.is_empty() {
            Some(0)
        } else if down && pos + 1 < stops.len() {
            Some(pos + 1)
        } else if up && pos > 0 {
            Some(pos - 1)
        } else {
            None
        };
        let mut moved = false;
        if let Some(ti) = to {
            moved = true;
            match &stops[ti] {
                ItemsNavStop::CrossView(n) => {
                    self.item_strip = Some(crate::window::ItemStrip::CrossView {
                        idx: usize::from(*cross_active).min(n.saturating_sub(1)),
                    });
                    self.item_head = None;
                }
                ItemsNavStop::CrossFilter(n) => {
                    self.item_strip = Some(crate::window::ItemStrip::CrossFilter {
                        idx: cross_filter_active.min(n.saturating_sub(1)),
                    });
                    self.item_head = None;
                }
                ItemsNavStop::FnMode { fold_id, count } => {
                    let idx = fn_metas
                        .iter()
                        .find(|m| &m.fold_id == fold_id)
                        .map_or(0, |m| m.active_idx)
                        .min(count.saturating_sub(1));
                    self.item_strip = Some(crate::window::ItemStrip::FnMode { fold_id: fold_id.clone(), idx });
                    self.item_head = None;
                }
                ItemsNavStop::CustomKeySurface { fold_id, count } => {
                    let idx = key_metas
                        .iter()
                        .find(|m| &m.fold_id == fold_id)
                        .map_or(0, |m| m.active_idx)
                        .min(count.saturating_sub(1));
                    self.item_strip = Some(crate::window::ItemStrip::CustomKeySurface { fold_id: fold_id.clone(), idx });
                    self.item_head = None;
                }
                ItemsNavStop::Heading(id) => {
                    self.item_strip = None;
                    self.select(None, self.group.clone(), None);
                    self.item_head = Some(id.clone());
                }
                ItemsNavStop::Row(ri) => {
                    self.item_strip = None;
                    self.select(None, self.group.clone(), Some((&active_rows[*ri][0].name, &active_rows[*ri][0].key)));
                }
                ItemsNavStop::NoRecord { label, depth, at } => {
                    self.item_strip = None;
                    self.select(None, self.group.clone(), None);
                    self.item_no_record = Some((label.clone(), *depth, *at));
                }
                ItemsNavStop::FnTile { slots } | ItemsNavStop::CrossRow { row_indices: slots } => {
                    self.item_strip = None;
                    let col = self.cross_col.min(slots.len().saturating_sub(1));
                    if let Some(ri) = slots.get(col).and_then(|o| *o).or_else(|| slots.iter().copied().flatten().next()) {
                        self.select(None, self.group.clone(), Some((&active_rows[ri][0].name, &active_rows[ri][0].key)));
                    }
                }
            }
        }
        finish_grid(self, &stops, active_rows);
        moved
    }

    /// Compact shooting-mode custom hold checkbox + value matrix for Recall Camera Hold sections.
    #[allow(clippy::too_many_arguments)]
    fn menu_custom_hold_matrix_ui(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        depth: usize,
        path: &[String],
        at: &[i64],
        matrix: &CustomHoldMatrix,
        tab: &str,
        gname: &str,
        active_rows: &[Vec<Setting>],
        current: Option<usize>,
        moved: bool,
        editable: bool,
        foreign: bool,
        actions: &mut Vec<Action>,
        fold: &mut Option<Vec<String>>,
        pick_item: &mut Option<(String, String)>,
    ) {
        if !self.menu_collapsible_heading_ui(ui, label, depth, path, at, tab, gname, moved, fold) {
            return;
        }
        let short_titles = hold_short_titles(&matrix.holds);
        ui.horizontal(|ui| {
            ui.add_space(ROW_INDENT * (depth + 1) as f32);
            egui::Grid::new(("custom_hold_matrix", self.target)).num_columns(1 + matrix.holds.len()).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                ui.label(RichText::new("Setting").strong());
                for (h, title) in matrix.holds.iter().zip(&short_titles) {
                    ui.label(RichText::new(title).strong()).on_hover_text(h);
                }
                ui.end_row();
                for mr in &matrix.rows {
                    ui.label(&mr.name);
                    for cell in &mr.cells {
                        let Some(cell) = cell else {
                            ui.label(RichText::new("—").color(tone::weak(ui.visuals())));
                            continue;
                        };
                        let reg = &active_rows[cell.reg_idx][0];
                        let Some((reg_v, unreg_v)) = registered_pair(reg) else {
                            ui.label(RichText::new("—").color(tone::weak(ui.visuals())));
                            continue;
                        };
                        let cur_reg = self.doc.as_ref().and_then(|d| d.value(self.target, reg.slot()));
                        let mut checked = cur_reg == Some(reg_v);
                        let reg_ok = editable && self.shape_ok(reg) && self.locked_why(reg, self.target).is_none();
                        ui.horizontal(|ui| {
                            if ui.add_enabled(reg_ok, egui::Checkbox::without_text(&mut checked))
                                .on_hover_text("Include this setting when recalling this Custom Hold")
                                .changed()
                            {
                                let next = if checked { reg_v } else { unreg_v };
                                actions.push(Action::Set(self.target, reg.slot(), next));
                                *pick_item = Some((reg.name.clone(), reg.key.clone()));
                            }
                            if let Some(vi) = cell.val_idx {
                                let v_row = &active_rows[vi];
                                let v_s = &v_row[0];
                                let edited = v_row.iter().any(|l| self.changed(l)) || active_rows[cell.reg_idx].iter().any(|l| self.changed(l));
                                let selected = Some(vi) == current;
                                let mut txt = RichText::new(if edited { format!("{EDIT_MARK} {}", self.row_value(v_s)) } else { self.row_value(v_s) });
                                if foreign && !selected {
                                    txt = txt.weak();
                                } else if edited {
                                    txt = txt.color(tone::edit(ui.visuals())).strong();
                                } else if !checked {
                                    txt = txt.weak();
                                }
                                if ui.selectable_label(selected, txt).on_hover_text("Click to edit this hold's registered value").clicked() {
                                    *pick_item = Some((v_s.name.clone(), v_s.key.clone()));
                                    self.focus = Focus::Items;
                                }
                            }
                        });
                    }
                ui.end_row();
                }
            });
        });
        if !matrix.extra_rows.is_empty() {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_space(ROW_INDENT * (depth + 1) as f32);
                egui::CollapsingHeader::new(format!("Additional companion settings ({})", matrix.extra_rows.len()))
                    .id_salt(("hold_extra", tab, gname, self.target))
                    .default_open(false)
                    .show(ui, |ui| {
                        egui::Grid::new(("custom_hold_extra", self.target)).num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
                            for &(index, row_depth) in &matrix.extra_rows {
                                let row = &active_rows[index];
                                let s = &row[0];
                                let edited = row.iter().any(|l| self.changed(l));
                                let selected = Some(index) == current;
                                ui.horizontal(|ui| {
                                    ui.add_space(ROW_INDENT * row_depth.saturating_sub(depth + 1) as f32);
                                    let label_txt = self.setting_title(s);
                                    let mut txt = RichText::new(if edited { format!("{EDIT_MARK} {label_txt}") } else { label_txt });
                                    if foreign && !selected {
                                        txt = txt.weak();
                                    } else if edited {
                                        txt = txt.color(tone::edit(ui.visuals())).strong();
                                    }
                                    if ui.selectable_label(selected, txt).clicked() {
                                        *pick_item = Some((s.name.clone(), s.key.clone()));
                                        self.focus = Focus::Items;
                                    }
                                });
                                let mut vtxt = RichText::new(self.row_value(s));
                                if foreign && !selected {
                                    vtxt = vtxt.weak();
                                } else if edited {
                                    vtxt = vtxt.color(tone::edit(ui.visuals())).strong();
                                }
                                ui.label(vtxt);
                                ui.end_row();
                            }
                        });
                    });
            });
        }
        ui.add_space(4.0);
    }

    fn no_record_detail_ui(&self, ui: &mut egui::Ui, tab: &str, gname: &str, label: &str, open_ftp: &mut bool) {
        ui.heading(label);
        let chip = egui::Frame::new().corner_radius(8.0).inner_margin(egui::Margin::symmetric(6, 2))
            .fill(ui.visuals().widgets.inactive.bg_fill);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("{tab} > {gname}")).small().color(tone::weak(ui.visuals())));
            chip.show(ui, |ui| {
                ui.label(RichText::new(menu_rows::CAMERA_ONLY).small().color(tone::weak(ui.visuals())));
            });
        });
        ui.separator();

        let n_lbl = menu_rows::norm(label);
        let n_grp = menu_rows::norm(gname);
        let n_tab = menu_rows::norm(tab);

        if n_lbl == "version" {
            let fw = self.doc.as_ref()
                .map(|d| d.edited.firmware())
                .filter(|s| !s.is_empty())
                .or_else(|| self.schema.layouts.first().map(|l| l.firmware.clone()))
                .unwrap_or_default();
            let model = self.doc.as_ref().map(|d| d.edited.model()).unwrap_or_else(|| self.schema.model.clone());
            egui::Grid::new("norec_version").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                if !model.is_empty() {
                    ui.label(RichText::new("Body").color(tone::weak(ui.visuals())));
                    ui.label(RichText::new(model).strong());
                    ui.end_row();
                }
                if !fw.is_empty() {
                    ui.label(RichText::new("Version").color(tone::weak(ui.visuals())));
                    ui.label(RichText::new(format!("Ver. {fw}")).strong());
                    ui.end_row();
                }
            });
            ui.add_space(6.0);
            ui.add(egui::Label::new("Reported from the active camera file / loaded definition. Firmware updates run directly on the camera body.").wrap());
            return;
        }

        if n_lbl.contains("ntscpalselector") {
            let sys = self.doc.as_ref()
                .and_then(|_| self.system_in_src(Src::A, self.target))
                .unwrap_or_else(|| "Unknown".to_string());
            egui::Grid::new("norec_ntsc_pal").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                ui.label(RichText::new("Video system").color(tone::weak(ui.visuals())));
                ui.label(RichText::new(sys).strong());
                ui.end_row();
            });
            ui.add_space(6.0);
            ui.add(egui::Label::new("Shown from the open CAMSET file header. Switching between NTSC and PAL reboots the camera and requires compatible cards on the camera body.").wrap());
            return;
        }

        if n_grp.contains("ftp") || n_lbl.contains("ftp") || n_lbl.contains("serversetting") {
            ui.add(egui::Label::new("Sony stores FTP servers, usernames, passwords, and certificates in an encrypted CASE file (FTPSET.DAT) separate from CAMSET*.DAT.").wrap());
            ui.add_space(8.0);
            if ui.button("Open FTP Settings ›").clicked() {
                *open_ftp = true;
            }
            return;
        }

        let why = if n_lbl.contains("copyright") || n_lbl.contains("iptc") || n_lbl.contains("photographer") {
            "Camera-body metadata entry or display (photographer/copyright text strings are stored on the camera body outside CAMSET settings records, or edited by hand via on-screen keyboard)."
        } else if n_tab == "shooting" && n_lbl.contains("zoom") {
            "Live lens/clear-image/digital zoom control operated on the camera during shooting (only the Zoom Range selector is stored as a CAMSET setting)."
        } else if n_lbl.contains("focusmagnifier") || n_lbl.contains("focusmagnif") {
            "Live-view Focus Magnifier trigger/zoom action operated on the camera body; Focus Magnif. Time and Initial Focus Mag. are stored separately in CAMSET."
        } else if n_grp.contains("wifi") || n_grp.contains("wiredlan") || n_grp.contains("networkstreaming") || n_lbl.contains("ipaddress") || n_lbl.contains("ssid") {
            "Network identity, credentials, pairing, or connection state kept privately on the camera body (never stored in plain CAMSET*.DAT files for security)."
        } else if n_lbl.contains("serialnumber") || n_lbl.contains("deviceaddress") || n_lbl.contains("certif") {
            "Read-only hardware identity or regulatory screen displayed on the camera body."
        } else if n_lbl.contains("sensorclean") || n_lbl.contains("pixelmapping") {
            "Active hardware sensor action executed immediately on the camera body; blocked remotely for camera safety."
        } else if n_grp.contains("areadate") || n_lbl.contains("datetime") {
            "Camera clock and region setup configured directly on the camera body."
        } else {
            "The camera's menu displays this row, but CAMSET*.DAT does not hold an editable setting record for it (or it performs an immediate camera action)."
        };
        ui.add(egui::Label::new(why).wrap());
    }

    /// The camera-menu layout: groups of the tab | items of the group | the selected item.
    pub(crate) fn menu_view(&mut self, ui: &mut egui::Ui, tab: &str) -> Vec<Action> {
        let mut actions = Vec::new();
        let groups = self.tab_groups(tab);
        if groups.is_empty() {
            let mut set_flat = None;
            let mut drew_switch = false;
            ui.horizontal(|ui| {
                ui.label(RichText::new(tab).strong().color(tab_ink(ui.visuals(), &self.schema.camera, tab)));
                drew_switch = self.layout_switch_in_header(ui, &mut set_flat);
            });
            if !drew_switch {
                ui.horizontal_wrapped(|ui| self.layout_switch_ltr(ui, &mut set_flat));
            }
            ui.separator();
            ui.label("No settings match.");
            if let Some(flat) = set_flat {
                self.set_flat_list(flat);
            }
            return actions;
        }
        // keep the selection valid after a tab switch, a search or a filter
        if !self.group.as_ref().is_some_and(|g| groups.iter().any(|(n, _, _)| n == g)) {
            self.select(None, Some(groups[0].0.clone()), None);
        }
        let gi = groups.iter().position(|(n, _, _)| Some(n) == self.group.as_ref()).unwrap_or(0);
        let (gname, family, rows) = &groups[gi];
        // Clear any sub-view that no longer matches the active camera layout or (tab, group).
        let sub_matches = matches!(&self.sub_view,
            Some(GroupSubView::OptionPage { tab: t, group: g, .. })
            | Some(GroupSubView::FamilyTable { tab: t, group: g, .. }) if t == tab && g == gname);
        if !self.camera_layout() || *family || !sub_matches {
            self.sub_view = None;
        }
        let no_modal = !self.modal_open();
        if self.sub_view.is_some()
            && no_modal
            && !typing(ui.ctx())
            && !ui.ctx().memory(|m| m.any_popup_open())
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.nav_record_before_change();
            if let Some(GroupSubView::OptionPage { owner_key, owner_name, .. }) = self.sub_view.take() {
                if let Some(own) = self.find_owner_in(rows, &owner_key, &owner_name) {
                    self.select(None, Some(gname.clone()), Some((&own.name, &own.key)));
                }
            }
        }
        let group_fams = if !*family && self.camera_layout() { self.group_families(rows) } else { Vec::new() };
        let fold_key = |path: &[String]| Self::fold_key(tab, gname, path);

        // Determine whether we are in a drilled-in FamilyTable, a drilled-in OptionPage, or the resting group view.
        let mut active_sub_opt: Option<(String, String, String, Vec<DrillPage>, usize)> = None;
        let mut active_sub_rows: Option<Vec<Vec<Setting>>> = None;
        let mut active_fam_table: Option<String> = None;
        match self.sub_view.clone() {
            Some(GroupSubView::FamilyTable { family_title, .. }) if !group_fams.is_empty() => {
                active_fam_table = Some(family_title);
            }
            Some(GroupSubView::OptionPage { owner_key, owner_name, option, .. }) => {
                if let Some(own) = self.find_owner_in(rows, &owner_key, &owner_name).cloned() {
                    let drill_opts = self.drill_pages(&own);
                    if let Some(dp_idx) = drill_opts.iter().position(|d| d.option == option).or_else(|| (!drill_opts.is_empty()).then_some(0)) {
                        let chosen_opt = drill_opts[dp_idx].option.clone();
                        let sub = self.option_page_rows(rows, &own, &chosen_opt);
                        active_sub_opt = Some((own.key.clone(), own.name.clone(), chosen_opt, drill_opts, dp_idx));
                        active_sub_rows = Some(sub);
                    } else {
                        self.sub_view = None;
                    }
                } else {
                    self.sub_view = None;
                }
            }
            _ => {
                if self.sub_view.is_some() {
                    self.sub_view = None;
                }
            }
        }

        let in_table = *family || active_fam_table.is_some();
        let active_rows: &[Vec<Setting>] = active_sub_rows.as_deref().unwrap_or(rows.as_slice());
        let lines = if in_table {
            Vec::new()
        } else if active_sub_rows.is_some() {
            self.option_page_lines(active_rows)
        } else {
            self.view_lines(tab, gname, active_rows)
        };
        if !in_table {
            self.menu_sync_selection(active_rows, &lines, tab, gname, active_sub_rows.is_some());
        }
        let hidden = menu_rows::hidden(&lines, active_rows, |p| self.folded.contains(&fold_key(p)));
        let items = if in_table { Vec::new() } else { self.screen_items(&lines, &hidden, active_rows, tab, gname) };
        let clean_mode = active_sub_opt.is_none() && !self.expert_hidden_settings() && !self.prefs.flat_list;
        let only_changed = self.only_changed;
        let cross_mat = (!in_table && clean_mode && !only_changed)
            .then(|| crate::pages::customize::cross_mode_matrix(self, &lines, active_rows))
            .flatten();
        let cross_id = egui::Id::new(("ck_cross_mode", tab, gname));
        let mut cross_active = cross_mat.is_some()
            && ui.ctx().data(|d| d.get_temp::<bool>(cross_id)).unwrap_or(false);
        let moved = if in_table {
            self.items_has_grid_row.set(false);
            false
        } else {
            self.menu_step_items_nav(
                ui,
                tab,
                gname,
                clean_mode,
                only_changed,
                cross_mat.as_ref(),
                cross_id,
                &mut cross_active,
                active_rows,
                &lines,
                &items,
            )
        };
        let current = if in_table { None } else { Self::pick_row(active_rows, self.item.as_ref(), self.item_key.as_ref()) };
        let editable = self.editable();
        let foreign = self.foreign_a().is_some();

        // column 2: groups
        let mut pick_group = None;
        let mut focus_groups = false;
        self.menu_group_rail_ui(ui, tab, &groups, &mut pick_group, &mut focus_groups);
        if focus_groups {
            self.focus = Focus::Groups;
            self.item_strip = None;
            self.items_has_grid_row.set(false);
        }

        let mut open_ftp_view = false;
        if *family {
            self.menu_family_group_ui(ui, gname, rows, editable, &mut actions);
        } else if let Some(fam_title) = active_fam_table {
            self.menu_drilled_family_ui(ui, tab, gname, &group_fams, &fam_title, editable, &mut actions);
        } else {
            // column 4: the selected item
            let detail_focused = self.focus == Focus::Detail;
            let detail_id = egui::Id::new("detail");
            let (detail_def_w, detail_min_w, detail_max_w) = detail_panel_bounds(ui.available_width(), self.prefs.detail_width);
            let detail_resp = egui::SidePanel::right(detail_id)
                .resizable(true)
                .default_width(detail_def_w)
                .min_width(detail_min_w)
                .max_width(detail_max_w)
                .show_inside(ui, |ui| {
                    let drill_owner = active_sub_opt.is_none() && self.camera_layout();
                    if let Some(cur) = current.filter(|&i| drill_owner && !self.drill_pages(&active_rows[i][0]).is_empty()) {
                        self.hybrid_detail_panel(ui, tab, gname, &active_rows[cur], active_rows, editable, &mut actions);
                    } else if let Some(row) = current.map(|i| &active_rows[i]) {
                        self.detail_panel(ui, tab, gname, row, editable, &mut actions);
                    } else {
                        self.detail_sub_kind.set(DetailSubKind::None);
                        Self::with_pane_focus(ui, detail_focused, |ui| {
                            if let Some((ref label, _, _)) = self.item_no_record {
                                self.no_record_detail_ui(ui, tab, gname, label, &mut open_ftp_view);
                            } else if let Some(label) = self.item_head.as_ref().and_then(|p| lines.iter().find_map(|l| match l { Line::Heading { label, path, at, .. } if menu_rows::fold_id(path, at) == *p => Some(label.clone()), _ => None })) {
                                ui.heading(label);
                                ui.label("A row of the camera's menu that holds the settings under it. Enter or Space folds or shows them, Left folds them and Right shows them; Up and Down go on through the rows.");
                            }
                        });
                    }
                });
            if ui.ctx().read_response(detail_id.with("__resize")).is_some_and(|r| r.dragged() || r.drag_stopped()) {
                let w = detail_resp.response.rect.width().round();
                if w >= detail_min_w.floor() && self.prefs.detail_width != Some(w) {
                    self.prefs.detail_width = Some(w);
                    self.window_changed = Some(std::time::Instant::now());
                }
            }
            if let Some((f, sub)) = self.detail_next_focus.take() {
                self.focus = f;
                self.item_strip = None;
                self.detail_pane_sub.set(sub);
                if f != Focus::Detail {
                    self.detail_cursor.set(None);
                    self.detail_sub_cursor.set(None);
                }
            }
            // column 3: items and their values
            let mut pick_item = None;
            let mut pick_norec: Option<(String, usize, i64)> = None;
            let mut fold = None;
            let mut also_toggle = None;
            let mut set_flat = None;
            let mut fold_every = None;
            let mut next_sub: Option<Option<GroupSubView>> = None;
            let items_focused = self.focus == Focus::Items;
            egui::CentralPanel::default().show_inside(ui, |ui| {
                Self::with_pane_focus(ui, items_focused, |ui| {
                self.focus_items_on_click(ui);
                self.edit_nav_bar_ui(ui, tab, Some(gname));
                let has_folds = lines.iter().enumerate().any(|(li, l)| {
                    matches!(l, Line::Heading { .. })
                        || matches!(l, Line::Row { .. } if menu_rows::own_row_fold_id(&lines, active_rows, li).is_some())
                        || matches!(l, Line::Screen { .. })
                });
                let mut drew_switch = false;
                if let Some((own_key, own_name, chosen_opt, drill_opts, dp_idx)) = &active_sub_opt {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{own_name}  ›")).strong());
                        let mut next_opt = chosen_opt.clone();
                        egui::ComboBox::from_id_salt(("sub_opt_pick", tab, gname, own_key.as_str()))
                            .selected_text(chosen_opt.as_str())
                            .show_ui(ui, |ui| {
                                for dp in drill_opts {
                                    let lbl = if dp.edited > 0 {
                                        format!("{}  ({} edited)", dp.option, dp.edited)
                                    } else {
                                        dp.option.clone()
                                    };
                                    ui.selectable_value(&mut next_opt, dp.option.clone(), lbl);
                                }
                            });
                        if &next_opt != chosen_opt {
                            next_sub = Some(Some(GroupSubView::OptionPage {
                                tab: tab.to_string(),
                                group: gname.clone(),
                                owner_key: own_key.clone(),
                                owner_name: own_name.clone(),
                                option: next_opt.clone(),
                            }));
                            // Clear stale `item_key` from previous option so `pick_row` picks the matching parameter in `next_opt`.
                            self.item_key = None;
                        }
                        drew_switch = self.layout_switch_in_header(ui, &mut set_flat);
                    });
                    if !drew_switch {
                        ui.horizontal_wrapped(|ui| self.layout_switch_ltr(ui, &mut set_flat));
                    }
                    let active_fam = &drill_opts[*dp_idx].family_title;
                    ui.horizontal_wrapped(|ui| {
                        if ui.small_button("Compare all in table")
                            .on_hover_text(format!("Compare all columns side by side in {active_fam}"))
                            .clicked()
                        {
                            next_sub = Some(Some(GroupSubView::FamilyTable {
                                tab: tab.to_string(),
                                group: gname.clone(),
                                family_title: active_fam.clone(),
                            }));
                        }
                        if has_folds {
                            let ctx = ui.ctx().clone();
                            let keys = |s: &egui::KeyboardShortcut| ctx.format_shortcut(s);
                            if ui.small_button("Collapse all").on_hover_text(format!("Fold every row of the camera's menu here that holds others ({})", keys(&KEY_COLLAPSE_ALL))).clicked() { fold_every = Some(true); }
                            if ui.small_button("Expand all").on_hover_text(format!("Show every row of the camera's menu here ({})", keys(&KEY_EXPAND_ALL))).clicked() { fold_every = Some(false); }
                        }
                    });
                } else {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(gname).strong());
                        if has_folds {
                            let ctx = ui.ctx().clone();
                            let keys = |s: &egui::KeyboardShortcut| ctx.format_shortcut(s);
                            if ui.small_button("Collapse all").on_hover_text(format!("Fold every row of the camera's menu here that holds others ({})", keys(&KEY_COLLAPSE_ALL))).clicked() { fold_every = Some(true); }
                            if ui.small_button("Expand all").on_hover_text(format!("Show every row of the camera's menu here ({})", keys(&KEY_EXPAND_ALL))).clicked() { fold_every = Some(false); }
                        }
                        drew_switch = self.layout_switch_in_header(ui, &mut set_flat);
                    });
                    if !drew_switch {
                        ui.horizontal_wrapped(|ui| self.layout_switch_ltr(ui, &mut set_flat));
                    }
                }
                ui.separator();
                let has_memory_opener = lines.iter().any(|l| match l {
                    Line::NoRecord { label, .. } => self.is_memory_register_label(label),
                    Line::Row { index, .. } => active_rows.get(*index).and_then(|r| r.first()).is_some_and(|s| s.row.len() == 1 && self.is_memory_register_label(&s.row[0])),
                    _ => false,
                });
                if clean_mode && has_memory_opener && !self.dial_sets().is_empty() {
                    let mut open_memories = false;
                    let reg_menu = self.schema.camera.text.memory_register_menu.as_deref().filter(|t| !t.is_empty()).unwrap_or("Memory slots");
                    let slots: Vec<String> = self.dial_sets().iter().map(|&s| self.schema.camera.short_name(s)).collect();
                    let banner = format!("{reg_menu} ({}) holds {} settings per slot.", slots.join(", "), self.memory_rows().len());
                    egui::Frame::new()
                        .corner_radius(6.0)
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .fill(ui.visuals().faint_bg_color)
                        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(&banner).small().color(tone::weak(ui.visuals())));
                                if ui.small_button(format!("Open {}", self.memories_title()))
                                    .on_hover_text(format!("View, edit and compare all settings stored in {}", self.memories_title()))
                                    .clicked()
                                {
                                    open_memories = true;
                                }
                            });
                        });
                    ui.add_space(4.0);
                    if open_memories {
                        self.mem_bank = memories::MemBank::Dial;
                        self.view = View::Memories;
                        self.mode = Mode::Edit;
                    }
                }
                if let Some(ref mat) = cross_mat {
                    let view_strip_idx = match self.item_strip {
                        Some(crate::window::ItemStrip::CrossView { idx }) if self.focus == Focus::Items => Some(idx.min(1)),
                        _ => None,
                    };
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("View:").small().color(tone::weak(ui.visuals())));
                        let r0 = ui.selectable_label(!cross_active, "By section");
                        if view_strip_idx == Some(0) {
                            ui.painter().rect_stroke(r0.rect, 3.0_f32, egui::Stroke::new(1.5_f32, ui.visuals().selection.stroke.color), egui::StrokeKind::Inside);
                            if moved { r0.scroll_to_me(None); }
                        }
                        if r0.clicked() {
                            cross_active = false;
                            ui.ctx().data_mut(|d| d.insert_temp(cross_id, false));
                            self.focus = Focus::Items;
                            self.item_strip = Some(crate::window::ItemStrip::CrossView { idx: 0 });
                            self.item_head = None;
                        }
                        let cmp_lbl = if mat.diff_count > 0 {
                            format!("Compare across modes ({} differ)", mat.diff_count)
                        } else {
                            "Compare across modes".to_string()
                        };
                        let r1 = ui.selectable_label(cross_active, cmp_lbl)
                            .on_hover_text("Compare each button and dial side by side across shooting modes");
                        if view_strip_idx == Some(1) {
                            ui.painter().rect_stroke(r1.rect, 3.0_f32, egui::Stroke::new(1.5_f32, ui.visuals().selection.stroke.color), egui::StrokeKind::Inside);
                            if moved { r1.scroll_to_me(None); }
                        }
                        if r1.clicked() {
                            cross_active = true;
                            ui.ctx().data_mut(|d| d.insert_temp(cross_id, true));
                            self.focus = Focus::Items;
                            self.item_strip = Some(crate::window::ItemStrip::CrossView { idx: 1 });
                            self.item_head = None;
                        }
                    });
                    ui.add_space(4.0);
                }
                let def_names: Vec<String> = active_rows.iter().map(|r| self.def_of(&r[0]).name.clone()).collect();
                let hidden_clean: Vec<bool> = (0..active_rows.len()).map(|index| {
                    clean_mode
                        && self.is_internal_mode_row(&active_rows[index][0], self.target)
                        && Some(index) != current
                        && !active_rows[index].iter().any(|l| self.changed(l))
                }).collect();
                let heading_all_hidden = |start_li: usize, depth: usize| -> bool {
                    if !clean_mode {
                        return false;
                    }
                    let mut any_visible = false;
                    for l in &lines[(start_li + 1)..] {
                        match l {
                            Line::More | Line::Mode(_) => break,
                            Line::Heading { depth: d, .. } | Line::NoRecord { depth: d, .. } if *d <= depth => break,
                            Line::Row { index, depth: d } | Line::Screen { index, depth: d } if *d <= depth => break,
                            Line::Row { index, .. } => if !hidden_clean[*index] { any_visible = true; break; },
                            Line::Screen { .. } => { any_visible = true; break; }
                            _ => {}
                        }
                    }
                    !any_visible
                };
                egui::ScrollArea::vertical().id_salt(("items_scroll", active_sub_opt.as_ref().map(|x| x.2.as_str()).unwrap_or(""))).auto_shrink([false, false]).show(ui, |ui| {
                    if cross_active {
                        if let Some(ref mat) = cross_mat {
                            self.menu_cross_mode_matrix_ui(ui, mat, tab, gname, active_rows, current, moved, foreign, &mut pick_item);
                        }
                        return;
                    }
                    enum CustomBlock {
                        Hold(usize, CustomHoldMatrix),
                        FnGrid(usize, crate::pages::customize::FnMenuGrid),
                        Keys(usize, crate::pages::customize::CustomKeyPanel),
                    }
                    struct CustomEntry {
                        block: CustomBlock,
                        label: String,
                        depth: usize,
                        path: Vec<String>,
                        at: Vec<i64>,
                    }
                    let custom_at = |pos: usize| -> Option<CustomEntry> {
                        if !clean_mode || only_changed {
                            return None;
                        }
                        let Item::Line(li) = items.get(pos)? else { return None };
                        let Line::Heading { label, depth, path, at } = &lines[*li] else { return None };
                        let block = if let Some((end_li, matrix)) = custom_hold_matrix(&lines, active_rows, &def_names, *li) {
                            CustomBlock::Hold(end_li, matrix)
                        } else if let Some((end_li, grid)) = crate::pages::customize::fn_menu_grid(&lines, active_rows, *li) {
                            CustomBlock::FnGrid(end_li, grid)
                        } else if let Some((end_li, panel)) = crate::pages::customize::custom_key_panel(&lines, active_rows, *li) {
                            CustomBlock::Keys(end_li, panel)
                        } else {
                            return None;
                        };
                        Some(CustomEntry {
                            block,
                            label: label.clone(),
                            depth: *depth,
                            path: path.clone(),
                            at: at.clone(),
                        })
                    };
                    let mut pos = 0;
                    while pos < items.len() {
                        if let Some(entry) = custom_at(pos) {
                            let end_li = match entry.block {
                                CustomBlock::Hold(end_li, matrix) => {
                                    self.menu_custom_hold_matrix_ui(
                                        ui, &entry.label, entry.depth, &entry.path, &entry.at, &matrix,
                                        tab, gname, active_rows, current, moved, editable, foreign,
                                        &mut actions, &mut fold, &mut pick_item,
                                    );
                                    end_li
                                }
                                CustomBlock::FnGrid(end_li, grid) => {
                                    self.menu_fn_menu_grid_ui(
                                        ui, &entry.label, entry.depth, &entry.path, &entry.at, &lines, &grid,
                                        tab, gname, active_rows, current, moved, foreign,
                                        &mut fold, &mut pick_item,
                                    );
                                    end_li
                                }
                                CustomBlock::Keys(end_li, panel) => {
                                    self.menu_custom_key_panel_ui(
                                        ui, &entry.label, entry.depth, &entry.path, &entry.at, &lines, &panel,
                                        tab, gname, active_rows, current, moved, foreign,
                                        &mut fold, &mut pick_item,
                                    );
                                    end_li
                                }
                            };
                            pos += 1;
                            while let Some(Item::Line(next_li)) = items.get(pos) {
                                if *next_li < end_li { pos += 1; } else { break; }
                            }
                            continue;
                        }
                        let mut end_pos = pos + 1;
                        while end_pos < items.len() && custom_at(end_pos).is_none() {
                            end_pos += 1;
                        }
                        egui::Grid::new(("items", tab, gname, self.target, pos)).num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
                            for item in &items[pos..end_pos] {
                            // a screen's line draws its master's row (the rail's selection edits that record: its
                            // detail panel is the master's own edit path), and a screen's members draw as rows under it;
                            // an own row of the camera's menu with records under it draws its folding caret (`caret`)
                            let (index, depth, is_screen, caret) = match item {
                                Item::Line(li) => {
                                    let line = &lines[*li];
                                    match line {
                                        Line::Mode(mode) => {
                                            ui.label(RichText::new(menu_rows::mode_words(mode)).strong().color(tone::weak(ui.visuals())))
                                                .on_hover_text(format!("The rows below are in the camera's menu in {mode} mode only"));
                                            ui.label("");
                                            ui.end_row();
                                            continue;
                                        }
                                        Line::More => {
                                            ui.label(RichText::new(menu_rows::MORE).strong().color(tone::weak(ui.visuals())))
                                                .on_hover_text("Camset doesn't know which menu row shows these.");
                                            ui.label("");
                                            ui.end_row();
                                            continue;
                                        }
                                        Line::NoRecord { label, depth, at } => {
                                            if self.is_memory_register_label(label) {
                                                ui.horizontal(|ui| {
                                                    ui.add_space(ROW_INDENT * *depth as f32);
                                                    ui.label(RichText::new(label).strong())
                                                        .on_hover_text(format!("Opens {} side by side so you can adjust every slot item directly.", self.memories_title()));
                                                });
                                                if ui.button(format!("Open {} ›", self.memories_title()))
                                                    .on_hover_text(format!("Pull up {} and adjust every item per slot", self.memories_title()))
                                                    .clicked()
                                                {
                                                    self.mem_bank = memories::MemBank::Dial;
                                                    self.view = View::Memories;
                                                    self.mode = Mode::Edit;
                                                }
                                                ui.end_row();
                                                continue;
                                            }
                                            let selected_norec = self.item_no_record.as_ref().is_some_and(|(nl, nd, na)| nl == label && nd == depth && na == at);
                                            let r = ui.horizontal(|ui| {
                                                ui.add_space(ROW_INDENT * *depth as f32);
                                                let lbl_resp = ui.selectable_label(selected_norec, RichText::new(label).color(if selected_norec { tone::chosen_text(ui.visuals()) } else { tone::weak(ui.visuals()) }))
                                                    .on_hover_text(menu_rows::NO_RECORD_HOVER);
                                                let chip = egui::Frame::new().corner_radius(8.0).inner_margin(egui::Margin::symmetric(6, 1))
                                                    .fill(ui.visuals().widgets.inactive.bg_fill)
                                                    .show(ui, |ui| { ui.label(RichText::new(menu_rows::CAMERA_ONLY).small().color(tone::weak(ui.visuals()))); })
                                                    .response;
                                                chip.on_hover_text(menu_rows::NO_RECORD_HOVER);
                                                lbl_resp
                                            }).inner;
                                            if r.clicked() {
                                                pick_norec = Some((label.clone(), *depth, *at));
                                                self.focus = Focus::Items;
                                            }
                                            if selected_norec && moved {
                                                r.scroll_to_me(None);
                                            }
                                            ui.label("");
                                            ui.end_row();
                                            continue;
                                        }
                                        Line::Heading { label, depth, path, at } => {
                                            if heading_all_hidden(*li, *depth) {
                                                continue;
                                            }
                                            // a row of the camera's menu that holds the settings under it: its caret
                                            // folds or shows them inline, the parent rows still around them
                                            let id = menu_rows::fold_id(path, at);
                                            let closed = self.folded.contains(&fold_key(&id));
                                            ui.horizontal(|ui| {
                                                ui.add_space(ROW_INDENT * *depth as f32);
                                                let head = RichText::new(format!("{} {label}", if closed { "⏵" } else { "⏷" })).strong();
                                                // chosen by the keys (`item_head`): marked as a chosen row is
                                                let chosen = self.item_head.as_ref() == Some(&id);
                                                let head = if chosen { head.background_color(ui.visuals().selection.bg_fill) } else { head };
                                                let r = ui.add(egui::Label::new(head).sense(egui::Sense::click()))
                                                    .on_hover_text(if closed { "A row of the camera's menu that holds the settings under it: click to show them" } else { "A row of the camera's menu that holds the settings under it: click to fold them" });
                                                if r.clicked() {
                                                    fold = Some(id.clone());
                                                }
                                                if chosen && moved {
                                                    r.scroll_to_me(None);
                                                }
                                            });
                                            ui.label("");
                                            ui.end_row();
                                            continue;
                                        }
                                        Line::Row { index, depth } => (*index, *depth, false, menu_rows::own_row_fold_id(&lines, active_rows, *li)),
                                        Line::Screen { index, depth } => (*index, *depth, true, None),
                                    }
                                }
                                Item::Pane(label, depth) => {
                                    // a rail entry of the screen above: the records its pane shows are the rows under it
                                    ui.horizontal(|ui| {
                                        ui.add_space(ROW_INDENT * *depth as f32);
                                        ui.label(RichText::new(label).strong().color(tone::weak(ui.visuals())));
                                    }).response.on_hover_text("A rail entry of the screen above: choosing it on the camera shows these records in its pane");
                                    ui.label("");
                                    ui.end_row();
                                    continue;
                                }
                                Item::Also(count, depth, id) => {
                                    // the screen's also-kept section: folded until opened (the one inversion of `folded`)
                                    let key = fold_key(id);
                                    let open = self.folded.contains(&key);
                                    ui.horizontal(|ui| {
                                        ui.add_space(ROW_INDENT * *depth as f32);
                                        let head = RichText::new(format!("{} {} ({count})", if open { "⏷" } else { "⏵" }, menu_rows::ALSO_KEPT)).strong().color(tone::weak(ui.visuals()));
                                        let r = ui.add(egui::Label::new(head).sense(egui::Sense::click()))
                                            .on_hover_text(if open { "The records this screen's row keeps that no rail entry's pane shows: click to hide them" } else { "The records this screen's row keeps that no rail entry's pane shows: click to show them" });
                                        if r.clicked() {
                                            also_toggle = Some(key.clone());
                                        }
                                    });
                                    ui.label("");
                                    ui.end_row();
                                    continue;
                                }
                                Item::Member(index, depth) => (*index, *depth, false, None),
                            };
                            if hidden_clean[index] {
                                let s = &active_rows[index][0];
                                if s.row.len() == 1 && self.is_memory_register_label(&s.row[0]) {
                                    ui.horizontal(|ui| {
                                        ui.add_space(ROW_INDENT * depth as f32);
                                        ui.label(RichText::new(&s.row[0]).strong())
                                            .on_hover_text(format!("Opens {} side by side so you can adjust every slot item directly.", self.memories_title()));
                                    });
                                    if ui.button(format!("Open {} ›", self.memories_title()))
                                        .on_hover_text(format!("Pull up {} and adjust every item per slot", self.memories_title()))
                                        .clicked()
                                    {
                                        self.mem_bank = memories::MemBank::Dial;
                                        self.view = View::Memories;
                                        self.mode = Mode::Edit;
                                    }
                                    ui.end_row();
                                }
                                continue;
                            }
                            let row = &active_rows[index];
                            let s = &row[0];
                            let selected = Some(index) == current;
                            let edited = row.iter().any(|l| self.changed(l));
                            // greyed on the camera as the menu shown stands for it (`grey`): dimmed, or as usual with
                            // the words beside it
                            let grey = self.grey(s, self.target, self.menu_shown().as_deref());
                            let inactive = grey.dim;
                            // a screen's row is named as the camera names it (its row's label, its icon's words), not
                            // as the definition names its master record
                            let mut name = RichText::new(if is_screen {
                                menu_rows::with_words(s.row.last().map(String::as_str).unwrap_or(s.name.as_str()), s.row_words(s.row.len().saturating_sub(1)))
                            } else {
                                self.setting_title(s)
                            });
                            if is_screen {
                                name = name.strong();
                            }
                            let mut value = RichText::new(if edited { format!("{EDIT_MARK} {}", self.row_value(s)) } else { self.row_value(s) });
                            if foreign && !selected { value = value.weak(); }
                            if edited {
                                let c = tone::edit(ui.visuals());
                                name = name.color(c).strong();
                                value = value.color(c).strong();
                            } else if inactive {
                                // a greyed row still reads when it is the selection: the selection's own text colour,
                                // not weak grey on the blue fill (which is hard to read)
                                if selected {
                                    let c = tone::chosen_text(ui.visuals());
                                    name = name.color(c);
                                    value = value.color(c);
                                } else {
                                    name = name.weak();
                                    value = value.weak();
                                }
                            }
                            let col3_grey_note = grey.note.as_deref().filter(|n| !n.contains("HDMI device"));
                            let r1 = if caret.is_none() && !is_screen && depth == 0 && col3_grey_note.is_none() {
                                ui.selectable_label(selected, name)
                            } else {
                                ui.horizontal(|ui| {
                                    ui.add_space(ROW_INDENT * depth as f32);
                                    if is_screen {
                                        let sc_key = fold_key(&Self::screen_id(s));
                                        let open = self.folded.contains(&sc_key);
                                        let c = ui.add(egui::Label::new(RichText::new(if open { "⏷" } else { "⏵" })).sense(egui::Sense::click()))
                                            .on_hover_text(if open { "Click to hide the Focus Area panes and saved positions" } else { "Click to show the Focus Area panes and saved positions" });
                                        if c.clicked() {
                                            also_toggle = Some(sc_key);
                                        }
                                    } else if let Some(id) = &caret {
                                        // an own row of the camera's menu holding the records it stores under it
                                        // (AF Area Registration, Picture Profile): its caret folds them inline, as a
                                        // heading's does, the parent rows still around them
                                        let closed = self.folded.contains(&fold_key(id));
                                        let c = ui.add(egui::Label::new(RichText::new(if closed { "⏵" } else { "⏷" })).sense(egui::Sense::click()))
                                            .on_hover_text(if closed { "A row of the camera's menu with the records it stores under it: click to show them" } else { "A row of the camera's menu with the records it stores under it: click to fold them" });
                                        if c.clicked() {
                                            fold = Some(id.clone());
                                        }
                                    }
                                    let r = ui.selectable_label(selected, name);
                                    if let Some(note) = col3_grey_note {
                                        ui.label(RichText::new(note).small().color(tone::weak(ui.visuals())));
                                    }
                                    r
                                }).inner
                            };
                            // where it sits on the camera ("On the camera: Pre-Capture Settings > Pre-Captr. Start Trigger")
                            let r1 = match menu_rows::place_words(s) {
                                Some(w) => r1.on_hover_text(w),
                                None => r1,
                            };
                            // the value is cut short at the panel's edge (in full on hover), never under the detail panel
                            let full = value.text().to_string();
                            let room = ui.available_width() - 2.0 * ui.spacing().button_padding.x;
                            let wide = ui.fonts(|f| f.layout_no_wrap(full.clone(), egui::TextStyle::Button.resolve(ui.style()), Color32::WHITE).size().x) > room + 0.5;
                            let drill = if active_sub_opt.is_none() && self.camera_layout() { self.drill_pages(s) } else { Vec::new() };
                            let mut drill_clicked = false;
                            let r2 = ui.scope(|ui| {
                                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                                if drill.is_empty() {
                                    ui.selectable_label(selected, value)
                                } else {
                                    ui.horizontal(|ui| {
                                        let r = ui.selectable_label(selected, value);
                                        let active_opt = self.row_value(s);
                                        let target_dp = drill.iter().find(|d| d.option == active_opt).unwrap_or(&drill[0]);
                                        let edited_sum: usize = drill.iter().map(|d| d.edited).sum();
                                        let btn_lbl = if edited_sum > 0 { format!("› ({edited_sum})") } else { "›".to_string() };
                                        if ui.small_button(btn_lbl)
                                            .on_hover_text(format!("Edit {} parameters ({} settings)", target_dp.option, target_dp.count))
                                            .clicked()
                                        {
                                            drill_clicked = true;
                                        }
                                        r
                                    }).inner
                                }
                            }).inner;
                            if drill_clicked {
                                let active_opt = self.row_value(s);
                                let target_opt = drill.iter().find(|d| d.option == active_opt).unwrap_or(&drill[0]).option.clone();
                                next_sub = Some(Some(GroupSubView::OptionPage {
                                    tab: tab.to_string(),
                                    group: gname.clone(),
                                    owner_key: s.key.clone(),
                                    owner_name: s.name.clone(),
                                    option: target_opt,
                                }));
                                self.item_key = None;
                            }
                            // a number with no name yet says why on hover, after the full text when that is cut short
                            let why = self.doc.as_ref().and_then(|d| self.unnamed_why(s, d.value(self.target, s.slot())));
                            let r2 = match (wide, why) {
                                (true, Some(w)) => r2.on_hover_text(format!("{full}\n\n{w}")),
                                (true, None) => r2.on_hover_text(full),
                                (false, Some(w)) => r2.on_hover_text(w),
                                (false, None) => r2,
                            };
                            self.mymenu_context(&r1, s, &mut actions);
                            self.mymenu_context(&r2, s, &mut actions);
                            if r1.clicked() || r2.clicked() {
                                pick_item = Some((s.name.clone(), s.key.clone()));
                                self.focus = Focus::Items;
                            }
                            if selected && moved {
                                r1.scroll_to_me(None);
                            }
                            ui.end_row();
                            }
                        });
                        pos = end_pos;
                    }
                    // dead code clean: zero extra borrow issues!
                });
            });
                });
            if let Some((name, key)) = pick_item {
                self.select(None, self.group.clone(), Some((&name, &key)));
            }
            if let Some(norec) = pick_norec {
                self.select(None, self.group.clone(), None);
                self.item_no_record = Some(norec);
            }
            if open_ftp_view {
                self.item_strip = None;
                self.items_has_grid_row.set(false);
                self.view = View::Ftp;
                self.focus = Focus::Tabs;
            }
            if let Some(path) = fold {
                let key = fold_key(&path);
                if !self.folded.remove(&key) {
                    self.folded.insert(key);
                    // the row chosen goes out of sight with it: the nearest row still shown is chosen instead
                    let hidden = menu_rows::hidden(&lines, active_rows, |p| self.folded.contains(&fold_key(p)));
                    let shown: Vec<(usize, usize)> = lines.iter().enumerate().zip(&hidden).filter_map(|((at, l), h)| match l { Line::Row { index, .. } | Line::Screen { index, .. } if !h => Some((at, *index)), _ => None }).collect();
                    let at = lines.iter().position(|l| matches!(l, Line::Row { index, .. } | Line::Screen { index, .. } if Some(*index) == current));
                    if let Some(at) = at.filter(|&a| hidden[a]) {
                        let near = shown.iter().find(|(a, _)| *a > at).or(shown.iter().rev().find(|(a, _)| *a < at));
                        match near {
                            Some(&(_, i)) => self.select(None, self.group.clone(), Some((&active_rows[i][0].name, &active_rows[i][0].key))),
                            // none left shown: the row of the camera's menu just folded
                            None => {
                                self.select(None, self.group.clone(), None);
                                self.item_head = Some(path.clone());
                            }
                        }
                    }
                }
                // a fold by a click on the row: kept for the next start, as one by the keys is
                self.remember_folds();
            }
            if let Some(key) = also_toggle {
                // a screen's also-kept section: open while `folded` holds its key (the one inversion), so a click
                // takes it out to hide the rows and puts it in to show them
                if !self.folded.remove(&key) {
                    self.folded.insert(key);
                }
                self.remember_folds();
            }
            if let Some(flat) = set_flat {
                self.set_flat_list(flat);
            }
            if let Some(collapse) = fold_every {
                self.fold_all(collapse);
            }
            if let Some(sv) = next_sub {
                self.nav_record_before_change();
                self.sub_view = sv;
            }
        }
        if let Some(g) = pick_group {
            self.nav_record_before_change();
            self.sub_view = None;
            self.item_strip = None;
            self.items_has_grid_row.set(false);
            self.select(None, Some(g), None);
            self.focus = Focus::Groups;
        }
        actions
    }

    /// Collapse all (`collapse`) or expand all, by the buttons or by Cmd/Ctrl+Shift+↑ / ↓ (`KEY_COLLAPSE_ALL`,
    /// `KEY_EXPAND_ALL`), the page's alike: in Compare its tabs and groups, as its Collapse all and Expand all have always
    /// done; in a tab of Edit the camera's rows that hold others in the group shown (the group column picks one group at a
    /// time; the Menu's entries are pages, not folds), or a family group's table; on the exposure page its "What decides"
    /// sections, on the record map its records' bytes (`head_fold`), on the Memories page its groups (`mem_closed`). A row
    /// chosen that a fold hides gives way to the nearest row still shown, as a click on its heading does, or to none where
    /// every row is under a folded one. The rule: every foldable group of the view in front, as on the page.
    pub(crate) fn fold_all(&mut self, collapse: bool) {
        match (self.mode, self.view.clone()) {
            (Mode::Compare, _) if !self.compare_records => {
                if collapse {
                    let rows = self.compare_rows(self.compare_menu().as_deref(), &self.compare_key(), &self.search);
                    for (t, g, _) in rows.iter() {
                        self.matrix_closed.insert((t.clone(), String::new()));
                        if !g.is_empty() {
                            self.matrix_closed.insert((t.clone(), g.clone()));
                        }
                    }
                } else {
                    self.matrix_closed.clear();
                }
            }
            (Mode::Edit, View::Tab(tab)) => {
                let groups = self.tab_groups(&tab);
                let Some((gname, family, rows)) = groups.iter().find(|(n, _, _)| Some(n) == self.group.as_ref()).or(groups.first()) else { return };
                // a family's table (standalone in flat list, or drilled in via "Compare all in table"): its one collapsing header
                if *family || matches!(&self.sub_view, Some(GroupSubView::FamilyTable { tab: t, group: g, .. }) if t == &tab && g == gname) {
                    self.head_fold = Some(collapse);
                    return;
                }
                let sub_rows_opt = if let Some(GroupSubView::OptionPage { tab: t, group: g, owner_key, owner_name, option }) = &self.sub_view {
                    if t == &tab && g == gname {
                        self.find_owner_in(rows, owner_key, owner_name)
                            .map(|own| self.option_page_rows(rows, own, option))
                    } else {
                        None
                    }
                } else {
                    None
                };
                let active_rows: &[Vec<Setting>] = sub_rows_opt.as_deref().unwrap_or(rows.as_slice());
                let lines = if sub_rows_opt.is_some() { self.option_page_lines(active_rows) } else { self.view_lines(&tab, gname, active_rows) };
                for (li, l) in lines.iter().enumerate() {
                    // a camera row that holds others: a heading over its rows, or an own row over the records it
                    // stores under it (`own_row_fold_id`). A screen's also-kept section folds the other way round
                    // (`folded` holds it OPEN), so collapsing takes its key and expanding puts it in.
                    let (ins, rem): (Vec<Vec<String>>, Vec<Vec<String>>) = match l {
                        Line::Heading { path, at, .. } => {
                            let id = menu_rows::fold_id(path, at);
                            if collapse { (vec![id], Vec::new()) } else { (Vec::new(), vec![id]) }
                        }
                        Line::Row { .. } => {
                            let ids = menu_rows::own_row_fold_id(&lines, active_rows, li).into_iter().collect::<Vec<_>>();
                            if collapse { (ids, Vec::new()) } else { (Vec::new(), ids) }
                        }
                        Line::Screen { index, .. } => {
                            let s = &active_rows[*index][0];
                            let ids = vec![Self::screen_id(s), Self::also_id(s)];
                            if collapse { (Vec::new(), ids) } else { (ids, Vec::new()) }
                        }
                        _ => (Vec::new(), Vec::new()),
                    };
                    for id in ins {
                        self.folded.insert(Self::fold_key(&tab, gname, &id));
                    }
                    for id in rem {
                        self.folded.remove(&Self::fold_key(&tab, gname, &id));
                    }
                }
                // the whole group's folds changed at once: kept for the next start, as one by a click is
                self.remember_folds();
                let hidden = menu_rows::hidden(&lines, active_rows, |p| self.folded.contains(&Self::fold_key(&tab, gname, p)));
                let cur = Self::pick_row(active_rows, self.item.as_ref(), self.item_key.as_ref());
                if let Some(at) = lines.iter().position(|l| matches!(l, Line::Row { index, .. } | Line::Screen { index, .. } if Some(*index) == cur)).filter(|&a| hidden[a]) {
                    let shown = |a: &usize| !hidden[*a] && matches!(lines[*a], Line::Row { .. } | Line::Screen { .. });
                    let near = (0..at).rev().find(shown).or_else(|| (at..lines.len()).find(shown));
                    let row = near.and_then(|a| match lines[a] { Line::Row { index, .. } | Line::Screen { index, .. } => Some(active_rows[index][0].clone()), _ => None });
                    self.select(None, Some(gname.clone()), row.as_ref().map(|s| (s.name.as_str(), s.key.as_str())));
                    // none left shown: the row of the camera's menu, still shown, that holds it, so the keys have somewhere to be
                    if row.is_none() {
                        self.item_head = (0..at).rev().find_map(|a| match &lines[a] { Line::Heading { path, at: places, .. } if !hidden[a] => Some(menu_rows::fold_id(path, places)), _ => None });
                    }
                }
            }
            (Mode::Edit, View::Records) => self.head_fold = Some(collapse),
            // the Memories page's groups, those the search shows
            (Mode::Edit, View::Memories) => {
                if collapse {
                    let groups: Vec<String> = self.matrix_rows_shared(&self.search, None).iter().filter(|r| r.2[0].in_sets).map(|(t, g, _)| format!("{t} > {g}")).collect();
                    self.mem_closed.extend(groups);
                } else {
                    self.mem_closed.clear();
                }
            }
            (Mode::Edit, View::All) => {
                let groups = self.all_edit_groups();
                if collapse {
                    for g in &groups {
                        self.all_closed.insert((g.tab.clone(), String::new()));
                        self.all_closed.insert((g.tab.clone(), g.group.clone()));
                    }
                    if self.all_head.is_none() {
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
                } else {
                    self.all_closed.clear();
                }
            }
            _ => {}
        }
    }

    /// Edit mode's `All settings` view (`View::All`): a continuous virtualized scrollable list of every setting
    /// across all tabs under collapsible Tab and Group headings, paired with the right `Detail` inspector pane.
    pub(crate) fn all_settings_view(&mut self, ui: &mut egui::Ui) -> Vec<Action> {
        enum AllDisplayItem {
            TabHead { tab: String, count: usize, edited: usize },
            GroupHead { tab: String, group: String, count: usize, edited: usize },
            Row { gi: usize, ri: usize },
        }

        let mut actions = Vec::new();
        let groups = self.all_edit_groups();
        let group_has_edit: Vec<bool> = groups.iter().map(|g| g.group_rows.iter().flatten().any(|s| self.changed(s))).collect();
        let camera_layout = self.camera_layout();
        let row_edited: Vec<Vec<bool>> = groups
            .iter()
            .enumerate()
            .map(|(gi, g)| {
                let any_grp = group_has_edit[gi];
                let firsts: Vec<&Setting> = if any_grp && camera_layout {
                    g.group_rows.iter().map(|r| &r[0]).collect()
                } else {
                    Vec::new()
                };
                g.rows
                    .iter()
                    .map(|r| {
                        r.iter().any(|s| self.changed(s))
                            || (any_grp
                                && camera_layout
                                && menu_rows::sub_choices(&r[0], firsts.iter().copied()).into_iter().any(|(sub, _)| {
                                    g.group_rows.iter().find(|gr| gr[0].key == sub.key).into_iter().flatten().any(|s| self.changed(s))
                                }))
                    })
                    .collect()
            })
            .collect();

        let total_rows: usize = groups.iter().map(|g| g.rows.len()).sum();
        let mut tab_tally: std::collections::HashMap<String, (usize, usize)> = Default::default();
        for (gi, g) in groups.iter().enumerate() {
            let e_cnt = row_edited[gi].iter().filter(|&&e| e).count();
            let entry = tab_tally.entry(g.tab.clone()).or_default();
            entry.0 += g.rows.len();
            entry.1 += e_cnt;
        }

        let mut display = Vec::new();
        let mut last_tab = String::new();
        for (gi, g) in groups.iter().enumerate() {
            if g.tab != last_tab {
                let (tc, te) = tab_tally.get(&g.tab).copied().unwrap_or_default();
                display.push(AllDisplayItem::TabHead { tab: g.tab.clone(), count: tc, edited: te });
                last_tab = g.tab.clone();
            }
            if self.all_closed.contains(&(g.tab.clone(), String::new())) {
                continue;
            }
            let gc = g.rows.len();
            let ge = row_edited[gi].iter().filter(|&&e| e).count();
            display.push(AllDisplayItem::GroupHead { tab: g.tab.clone(), group: g.group.clone(), count: gc, edited: ge });
            if self.all_closed.contains(&(g.tab.clone(), g.group.clone())) {
                continue;
            }
            for ri in 0..g.rows.len() {
                display.push(AllDisplayItem::Row { gi, ri });
            }
        }

        let find_sel = |all_head: &Option<(String, String)>, item_key: &Option<String>, item: &Option<String>, group: &Option<String>| -> Option<usize> {
            display.iter().position(|it| match (it, all_head) {
                (AllDisplayItem::TabHead { tab, .. }, Some((ht, hg))) => hg.is_empty() && tab == ht,
                (AllDisplayItem::GroupHead { tab, group: gg, .. }, Some((ht, hg))) => tab == ht && gg == hg,
                (AllDisplayItem::Row { gi, ri }, None) => {
                    let g = &groups[*gi];
                    let s = &g.rows[*ri][0];
                    item_key.as_deref().is_some_and(|k| s.key == k)
                        || (item_key.is_none() && group.as_ref() == Some(&g.group) && item.as_ref() == Some(&s.name))
                }
                _ => false,
            })
        };

        let mut scroll_to = std::mem::take(&mut self.all_scroll_to);
        if self.all_nav_y != 0 && !display.is_empty() {
            let step = std::mem::take(&mut self.all_nav_y);
            let cur_pos = find_sel(&self.all_head, &self.item_key, &self.item, &self.group);
            let to = match step {
                i32::MIN => 0,
                i32::MAX => display.len() - 1,
                d => match cur_pos {
                    Some(p) => (p as i64 + d as i64).clamp(0, (display.len() - 1) as i64) as usize,
                    None => if d < 0 { display.len() - 1 } else { 0 },
                },
            };
            match &display[to] {
                AllDisplayItem::TabHead { tab, .. } => {
                    self.all_head = Some((tab.clone(), String::new()));
                    self.item = None;
                    self.item_key = None;
                }
                AllDisplayItem::GroupHead { tab, group, .. } => {
                    self.all_head = Some((tab.clone(), group.clone()));
                    self.item = None;
                    self.item_key = None;
                }
                AllDisplayItem::Row { gi, ri } => {
                    self.all_head = None;
                    let g = &groups[*gi];
                    let s = &g.rows[*ri][0];
                    self.select(None, Some(g.group.clone()), Some((&s.name, &s.key)));
                }
            }
            scroll_to = true;
        }

        if !display.is_empty() && find_sel(&self.all_head, &self.item_key, &self.item, &self.group).is_none() {
            if let Some(AllDisplayItem::Row { gi, ri }) = display.iter().find(|it| matches!(it, AllDisplayItem::Row { .. })) {
                self.all_head = None;
                let g = &groups[*gi];
                let s = &g.rows[*ri][0];
                self.select(None, Some(g.group.clone()), Some((&s.name, &s.key)));
            } else if let Some(first) = display.first() {
                let hk = match first {
                    AllDisplayItem::TabHead { tab, .. } => (tab.clone(), String::new()),
                    AllDisplayItem::GroupHead { tab, group, .. } => (tab.clone(), group.clone()),
                    AllDisplayItem::Row { .. } => unreachable!(),
                };
                self.all_head = Some(hk);
                self.item = None;
                self.item_key = None;
            }
        } else if display.is_empty() {
            self.all_head = None;
        }

        let selected_idx = find_sel(&self.all_head, &self.item_key, &self.item, &self.group);
        let editable = self.editable();
        let foreign = self.foreign_a().is_some();
        let detail_focused = self.focus == Focus::Detail;
        let detail_id = egui::Id::new("detail");
        let (detail_def_w, detail_min_w, detail_max_w) = detail_panel_bounds(ui.available_width(), self.prefs.detail_width);
        let detail_resp = egui::SidePanel::right(detail_id)
            .resizable(true)
            .default_width(detail_def_w)
            .min_width(detail_min_w)
            .max_width(detail_max_w)
            .show_inside(ui, |ui| {
                if let Some(AllDisplayItem::Row { gi, ri }) = selected_idx.and_then(|idx| display.get(idx)) {
                    let g = &groups[*gi];
                    let row = &g.rows[*ri];
                    if camera_layout && !self.drill_pages(&row[0]).is_empty() {
                        self.hybrid_detail_panel(ui, &g.tab, &g.group, row, &g.group_rows, editable, &mut actions);
                    } else {
                        self.detail_panel(ui, &g.tab, &g.group, row, editable, &mut actions);
                    }
                } else {
                    self.detail_sub_kind.set(DetailSubKind::None);
                    Self::with_pane_focus(ui, detail_focused, |ui| {
                        if let Some((tab, grp)) = &self.all_head {
                            let title = if grp.is_empty() { tab.as_str() } else { grp.as_str() };
                            ui.heading(title);
                            ui.label("A heading in All settings. Enter or Space folds or expands it, Left folds it and Right expands it; Up and Down move through the rows.");
                        }
                    });
                }
            });
        if ui.ctx().read_response(detail_id.with("__resize")).is_some_and(|r| r.dragged() || r.drag_stopped()) {
            let w = detail_resp.response.rect.width().round();
            if w >= detail_min_w.floor() && self.prefs.detail_width != Some(w) {
                self.prefs.detail_width = Some(w);
                self.window_changed = Some(std::time::Instant::now());
            }
        }
        if let Some((f, sub)) = self.detail_next_focus.take() {
            self.focus = f;
            self.item_strip = None;
            self.detail_pane_sub.set(sub);
            if f != Focus::Detail {
                self.detail_cursor.set(None);
                self.detail_sub_cursor.set(None);
            }
        }

        let mut set_flat: Option<bool> = None;
        let mut fold_every: Option<bool> = None;
        let mut toggle_head: Option<(String, String)> = None;
        let mut pick_row: Option<(String, String, String)> = None;
        let mut queue_drill: Option<(String, String, String)> = None;
        let items_focused = self.focus == Focus::Items;
        let head_stroke = egui::Stroke::new(
            1.5_f32,
            if items_focused { ui.visuals().selection.stroke.color } else { tone::weak(ui.visuals()) },
        );

        egui::CentralPanel::default().show_inside(ui, |ui| {
            Self::with_pane_focus(ui, items_focused, |ui| {
                self.focus_items_on_click(ui);
                self.edit_nav_bar_ui(ui, "", None);
                let mut drew_switch = false;
                ui.horizontal(|ui| {
                    ui.label(RichText::new(ALL_SETTINGS).strong());
                    ui.label(RichText::new(format!("{total_rows} settings")).small().color(tone::weak(ui.visuals())));
                    if !groups.is_empty() {
                        let ctx = ui.ctx().clone();
                        let keys = |s: &egui::KeyboardShortcut| ctx.format_shortcut(s);
                        if ui.small_button("Collapse all").on_hover_text(format!("Fold every tab and group here ({})", keys(&KEY_COLLAPSE_ALL))).clicked() {
                            fold_every = Some(true);
                        }
                        if ui.small_button("Expand all").on_hover_text(format!("Show every tab and group here ({})", keys(&KEY_EXPAND_ALL))).clicked() {
                            fold_every = Some(false);
                        }
                    }
                    drew_switch = self.layout_switch_in_header(ui, &mut set_flat);
                });
                if !drew_switch {
                    ui.horizontal_wrapped(|ui| self.layout_switch_ltr(ui, &mut set_flat));
                }
                ui.separator();

                if display.is_empty() {
                    ui.label("No settings match.");
                    return;
                }

                let body_h = ui.fonts(|f| f.row_height(&egui::TextStyle::Body.resolve(ui.style())));
                let row_h = ui.spacing().interact_size.y.max(body_h + 6.0);
                let target_menu = self.menu_shown();

                egui::ScrollArea::vertical()
                    .id_salt("all_settings_scroll")
                    .auto_shrink([false, false])
                    .show_rows(ui, row_h, display.len(), |ui, range| {
                        if scroll_to {
                            if let Some(ti) = selected_idx.filter(|ti| !range.contains(ti)) {
                                let stride = row_h + ui.spacing().item_spacing.y;
                                let list_top = ui.cursor().top() - (range.start as f32) * stride;
                                let rect = egui::Rect::from_min_size(
                                    egui::pos2(ui.cursor().left(), list_top + (ti as f32) * stride),
                                    egui::vec2(ui.available_width(), row_h),
                                );
                                ui.scroll_to_rect(rect, None);
                            }
                        }
                        for idx in range {
                            let is_sel = selected_idx == Some(idx);
                            let need_scroll = scroll_to && is_sel;
                            match &display[idx] {
                                AllDisplayItem::TabHead { tab, count, edited } => {
                                    let closed = self.all_closed.contains(&(tab.clone(), String::new()));
                                    let key = (tab.clone(), String::new());
                                    let r = ui.allocate_ui_with_layout(
                                        egui::vec2(ui.available_width(), row_h),
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            let chev = if closed { "⏵" } else { "⏷" };
                                            let head = RichText::new(format!("{chev} {tab}"))
                                                .strong()
                                                .size(15.0)
                                                .color(tab_ink(ui.visuals(), &self.schema.camera, tab));
                                            let lbl = ui.add(egui::Label::new(head).sense(egui::Sense::click()))
                                                .on_hover_text("Click to fold or expand this tab");
                                            ui.label(RichText::new(format!("({count})")).small().color(tone::weak(ui.visuals())));
                                            if *edited > 0 {
                                                Self::badge(ui, edited.to_string(), "settings edited in this tab");
                                            }
                                            lbl
                                        },
                                    );
                                    if need_scroll {
                                        r.response.scroll_to_me(None);
                                    }
                                    if is_sel {
                                        ui.painter().rect_stroke(r.response.rect, 3.0_f32, head_stroke, egui::StrokeKind::Inside);
                                    }
                                    if r.inner.clicked() {
                                        toggle_head = Some(key);
                                    }
                                }
                                AllDisplayItem::GroupHead { tab, group, count, edited } => {
                                    let closed = self.all_closed.contains(&(tab.clone(), group.clone()));
                                    let key = (tab.clone(), group.clone());
                                    let r = ui.allocate_ui_with_layout(
                                        egui::vec2(ui.available_width(), row_h),
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            ui.add_space(12.0);
                                            let chev = if closed { "⏵" } else { "⏷" };
                                            let head = RichText::new(format!("{chev} {group}"))
                                                .strong()
                                                .color(tab_ink(ui.visuals(), &self.schema.camera, tab));
                                            let lbl = ui.add(egui::Label::new(head).sense(egui::Sense::click()))
                                                .on_hover_text("Click to fold or expand this group");
                                            ui.label(RichText::new(format!("({count})")).small().color(tone::weak(ui.visuals())));
                                            if *edited > 0 {
                                                Self::badge(ui, edited.to_string(), "settings edited in this group");
                                            }
                                            lbl
                                        },
                                    );
                                    if need_scroll {
                                        r.response.scroll_to_me(None);
                                    }
                                    if is_sel {
                                        ui.painter().rect_stroke(r.response.rect, 3.0_f32, head_stroke, egui::StrokeKind::Inside);
                                    }
                                    if r.inner.clicked() {
                                        toggle_head = Some(key);
                                    }
                                }
                                AllDisplayItem::Row { gi, ri } => {
                                    let g = &groups[*gi];
                                    let row = &g.rows[*ri];
                                    let s = &row[0];
                                    let direct_edit = row.iter().any(|l| self.changed(l));
                                    let edited = direct_edit || row_edited[*gi][*ri];
                                    let grey = self.grey(s, self.target, target_menu.as_deref());
                                    let inactive = grey.dim;
                                    let mut name = RichText::new(self.setting_title(s));
                                    let val_str = self.row_value(s);
                                    let mut value = RichText::new(if direct_edit {
                                        format!("{EDIT_MARK} {val_str}")
                                    } else {
                                        val_str.clone()
                                    });
                                    if foreign && !is_sel {
                                        value = value.weak();
                                    }
                                    if edited {
                                        let c = tone::edit(ui.visuals());
                                        name = name.color(c).strong();
                                        value = value.color(c).strong();
                                    } else if inactive {
                                        if is_sel {
                                            let c = tone::chosen_text(ui.visuals());
                                            name = name.color(c);
                                            value = value.color(c);
                                        } else {
                                            name = name.weak();
                                            value = value.weak();
                                        }
                                    }
                                    let tip = {
                                        let mut parts = vec![format!("{} › {} › {}", g.tab, g.group, s.name), format!("Value: {val_str}")];
                                        if let Some(p) = menu_rows::place_words(s) {
                                            parts.push(p);
                                        }
                                        if !s.help.is_empty() {
                                            parts.push(s.help.clone());
                                        }
                                        parts.join("\n")
                                    };
                                    let drill = if camera_layout { self.drill_pages(s) } else { Vec::new() };
                                    let mut drill_clicked = false;
                                    let row_resp = ui.allocate_ui_with_layout(
                                        egui::vec2(ui.available_width(), row_h),
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            ui.add_space(24.0);
                                            let avail = ui.available_width();
                                            let drill_w = if drill.is_empty() { 0.0 } else { 42.0 };
                                            let name_w = ((avail - drill_w) * 0.54).clamp(110.0, (avail - 90.0 - drill_w).max(110.0));
                                            let r1 = ui.allocate_ui_with_layout(
                                                egui::vec2(name_w, row_h),
                                                egui::Layout::left_to_right(egui::Align::Center),
                                                |ui| {
                                                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                                                    ui.selectable_label(is_sel, name).on_hover_text(&tip)
                                                },
                                            ).inner;
                                            let r2 = ui.scope(|ui| {
                                                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                                                ui.selectable_label(is_sel, value).on_hover_text(&tip)
                                            }).inner;
                                            if !drill.is_empty() {
                                                let target_dp = drill.iter().find(|d| d.option == val_str).unwrap_or(&drill[0]);
                                                let edited_sum: usize = drill.iter().map(|d| d.edited).sum();
                                                let btn_lbl = if edited_sum > 0 { format!("› ({edited_sum})") } else { "›".to_string() };
                                                if ui.small_button(btn_lbl)
                                                    .on_hover_text(format!("Edit {} parameters ({} settings)", target_dp.option, target_dp.count))
                                                    .clicked()
                                                {
                                                    drill_clicked = true;
                                                }
                                            }
                                            r1.clicked() || r2.clicked()
                                        },
                                    );
                                    if need_scroll {
                                        row_resp.response.scroll_to_me(None);
                                    }
                                    if drill_clicked {
                                        let target_opt = drill.iter().find(|d| d.option == val_str).unwrap_or(&drill[0]).option.clone();
                                        queue_drill = Some((s.key.clone(), s.name.clone(), target_opt));
                                        pick_row = Some((g.group.clone(), s.name.clone(), s.key.clone()));
                                    } else if row_resp.inner {
                                        pick_row = Some((g.group.clone(), s.name.clone(), s.key.clone()));
                                    }
                                }
                            }
                        }
                    });
            });
        });

        if let Some(flat) = set_flat {
            self.set_flat_list(flat);
        }
        if let Some(collapse) = fold_every {
            self.fold_all(collapse);
        }
        if let Some(key) = toggle_head {
            if !self.all_closed.remove(&key) {
                self.all_closed.insert(key.clone());
            }
            self.all_head = Some(key);
            self.item = None;
            self.item_key = None;
            self.focus = Focus::Items;
        }
        if let Some((grp, name, key)) = pick_row {
            self.nav_record_before_change();
            self.all_head = None;
            self.select(None, Some(grp), Some((&name, &key)));
            self.focus = Focus::Items;
        }
        if let Some(d) = queue_drill {
            *self.open_drill.borrow_mut() = Some(d);
        }
        actions
    }

    pub(crate) fn search_view(&mut self, ui: &mut egui::Ui) -> Vec<Action> {
        let scope = self.search_scope_tab().map(str::to_string);
        let mut groups = self.search_groups_in(self.target, self.menu_shown().as_deref(), &self.search, scope.as_deref());
        if !self.expert_hidden_settings() {
            for (_, hits) in &mut groups {
                hits.retain(|(s, _)| !s.not_on_camera());
            }
            groups.retain(|(_, hits)| !hits.is_empty());
        }
        let n_hits: usize = groups.iter().map(|(_, h)| h.len()).sum();
        let memory_note = self.edit_memory_note(&self.search, self.target);
        ui.heading(format!("Search: \"{}\"", self.search.trim()));
        // the scope's switch: both of its states shown, the current one marked; "This tab" only while the window
        // showed a tab before the search (without one, the search falls back to every tab, `search_scope_tab`)
        let tab_ctx = self.search_tab_context().map(str::to_string);
        let mut want_all: Option<bool> = None;
        ui.horizontal(|ui| {
            let all = self.prefs.search_all_tabs;
            if ui.selectable_label(all, "All tabs").on_hover_text("The search lists the hits of every tab").clicked() && !all {
                want_all = Some(true);
            }
            let this = ui.add_enabled(tab_ctx.is_some(), egui::SelectableLabel::new(!all, "This tab"))
                .on_hover_text(match &tab_ctx {
                    Some(t) => format!("The search lists the hits of the {t} tab shown before it"),
                    None => "Show a tab first: the search then lists its hits only".to_string(),
                });
            if this.clicked() && all && tab_ctx.is_some() {
                want_all = Some(false);
            }
            if let (false, Some(t)) = (all, &scope) {
                ui.label(RichText::new(format!("({t})")).small().color(tone::weak(ui.visuals())));
            }
        });
        if let Some(all) = want_all {
            self.set_search_all_tabs(all);
        }
        if n_hits == 0 {
            ui.label(match &scope {
                Some(t) => format!("Nothing matches in the {t} tab. The search looks at setting names, groups, value labels and the camera's rows as drawn."),
                None => "Nothing matches. The search looks at setting names, groups, value labels and the camera's rows as drawn.".to_string(),
            });
            if let Some(note) = &memory_note {
                ui.label(RichText::new(note).small().color(tone::weak(ui.visuals())));
            }
            return Vec::new();
        }
        ui.label(RichText::new(format!("{} setting(s). Click one to open it in its menu.", n_hits)).small().color(tone::weak(ui.visuals())));
        if let Some(note) = &memory_note {
            ui.label(RichText::new(note).small().color(tone::weak(ui.visuals())));
        }
        ui.add_space(6.0);
        let mut go: Option<Setting> = None;
        let mut my_actions: Vec<Action> = Vec::new();
        let has_mymenu = self.mymenu_pages().is_some();
        // the hits grouped by their places ("Search (c)", as the page's search groups them): each group under a
        // heading of the words its old Where column repeated per row, its hits in a table of their own - each
        // column starts at its own hits' width, and a width the person drags is kept for the session (egui_extras'
        // own ui.data temp storage); the page's own scroll area scrolls them (`vscroll(false)`)
        let row_h = ui.spacing().interact_size.y;
        // a new search has hits of its own widths, so the stored ones are dropped and re-measured, as the grid
        // re-measured them every frame (the Memories page does this for its room)
        let fit = self.search.trim().to_string();
        let fit_key = egui::Id::new("search_hits_fit");
        let refit = ui.data(|d| d.get_temp::<String>(fit_key)).as_deref() != Some(fit.as_str());
        if refit { ui.data_mut(|d| d.insert_temp(fit_key, fit)); }
        for (gi, (at, hits)) in groups.iter().enumerate() {
            if gi > 0 {
                ui.add_space(10.0);
            }
            // the heading carries the Where words, in the tab's colour the column had
            let ink = tab_ink(ui.visuals(), &self.schema.camera, &hits[0].0.tab);
            ui.label(RichText::new(at).strong().color(ink));
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(18.0, 6.0);
                let t = TableBuilder::new(ui)
                    .id_salt(egui::Id::new("search_hits").with(gi))
                    .striped(true)
                    .resizable(true)
                    .vscroll(false)
                    .columns(Column::auto().resizable(true), 2);
                if refit { t.reset(); }
                t.header(row_h, |mut h| {
                    h.col(|ui| { ui.strong("Setting"); });
                    h.col(|ui| { ui.strong("Value"); });
                })
                    .body(|mut body| {
                        for (s, m) in hits {
                            body.row(row_h, |mut tr| {
                                // greyed on the camera as the menu it opens in stands for it (`grey`), as the page's search says
                                let grey = self.grey(s, self.target, m.as_deref());
                                tr.col(|ui| {
                                    let r = ui.link(&s.name).on_hover_text(if has_mymenu { format!("Click to open it in its menu; right-click to add it to {}", self.schema.camera.text.my_menu_name()) } else { "Click to open it in its menu".to_string() });
                                    if r.clicked() { go = Some(s.clone()); }
                                    self.mymenu_context(&r, s, &mut my_actions);
                                });
                                tr.col(|ui| {
                                    let v = ui.horizontal(|ui| {
                                        let value = RichText::new(self.row_value(s));
                                        let v = ui.label(if grey.dim { value.weak() } else { value });
                                        if let Some(note) = &grey.note {
                                            ui.label(RichText::new(note).small().color(tone::weak(ui.visuals())));
                                        }
                                        v
                                    }).inner;
                                    if let Some(why) = self.doc.as_ref().and_then(|d| self.unnamed_why(s, d.value(self.target, s.slot()))) { v.on_hover_text(why); }
                                });
                            });
                        }
                    });
            });
        }
        if let Some(s) = go {
            // as every jump: the camera's menu that shows it (this one if it does, else the file's, else the first)
            self.go_to(&s);
            self.search.clear();
        }
        my_actions
    }
}

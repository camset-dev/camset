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
        }
    }
    if holds.len() < 2 || param_names.len() < 2 {
        return None;
    }
    let rows_out = param_names.into_iter().map(|name| {
        let cells = (0..holds.len()).map(|hi| by_hold_param.remove(&(hi, name.clone()))).collect();
        CustomHoldRow { name, cells }
    }).collect();
    Some((end_li, CustomHoldMatrix { holds, rows: rows_out }))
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
        (live_row.is_some_and(|r| s.row[0] == r) && s.in_sets)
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
        // dark text: the amber is light in both themes
        let fill = tone::differs_mark(ui.visuals());
        let r = egui::Frame::new().fill(fill).corner_radius(8.0).inner_margin(egui::Margin::symmetric(6, 1))
            .show(ui, |ui| { ui.label(RichText::new(text).small().strong().color(Color32::BLACK)); }).response;
        r.on_hover_text(hover);
    }

    /// The camera's menus to pick one of (`menus`: two or more in the definition, the rows as on the camera), at the
    /// head of the Menu, Edit's and Compare's alike: the definition's words before them (`text.menus_label`, its hover
    /// `text.menus_hover`), then one button per menu in the definition's order, labelled from it, the menu shown
    /// pressed, each with its hover (`menu_hover`: the file's own mode says so). In Compare (`differences`) each says
    /// how many rows differ in it. A click shows that menu and changes nothing in the file (`set_menu`). Nothing
    /// without menus.
    fn menu_selector(&mut self, ui: &mut egui::Ui, differences: Option<Vec<usize>>) {
        let menus: Vec<(String, String)> = self.menus().iter().map(|m| (m.name.clone(), self.menu_hover(&m.name))).collect();
        if menus.is_empty() {
            return;
        }
        let (label, hover) = (self.schema.camera.text.menus_label().to_string(), self.schema.camera.text.menus_hover().to_string());
        ui.label(RichText::new(label).strong()).on_hover_text(&hover);
        let now = self.menu_shown();
        let mut pick = None;
        ui.horizontal_wrapped(|ui| {
            for (i, (name, tip)) in menus.iter().enumerate() {
                // named by its label, its pressed state told to screen readers (a selectable button)
                let r = ui.selectable_label(now.as_deref() == Some(name.as_str()), name).on_hover_text(if tip.is_empty() { &hover } else { tip });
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
        }
        ui.add_space(4.0);
    }

    /// One entry of the Menu (`BarEntry`), Edit's or Compare's: its colour mark (Main's in the strong text colour, none
    /// for All settings), its words `text`, chosen or not, underlined while the arrow keys move in the Menu, its hover,
    /// and its badge (Compare's `diff`: the rows that differ; Edit's: the settings edited, `badge_hover`). True when
    /// clicked.
    fn bar_entry_ui(ui: &mut egui::Ui, e: &BarEntry, text: String, (selected, underline): (bool, bool), diff: bool, badge_hover: &str) -> bool {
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
            let text = if underline { RichText::new(text).underline() } else { RichText::new(text) };
            let r = ui.selectable_label(selected, text);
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
            BarKey::Main => self.view == View::Main,
            BarKey::MyMenu => self.view == View::MyMenu,
            BarKey::Tab(t) => self.view == View::Tab(t.clone()),
            BarKey::All => false,
        }
    }

    /// Edit's Menu: the camera's menus to pick one of (`menu_selector`), then the entries of the menu shown
    /// (`edit_entries`: Main, My Menu, the tabs with how many settings each lists, Other and what the menus do not hold,
    /// each with its edits), then the pages beside them (the search's results, the memories, the exposure page, All
    /// edits, and Expert mode's).
    pub(crate) fn side_bar(&mut self, ui: &mut egui::Ui) {
        // the entry the search's "This tab" scopes to: kept while a tab's page is shown, and the search page keeps
        // the one shown before it (the search overlays that tab); any other page clears it, so the scope falls back
        // to every tab with no tab context (`search_scope_tab`)
        match &self.view {
            View::Tab(t) => self.prefs.search_tab = Some(t.clone()),
            View::Search => {}
            _ => self.prefs.search_tab = None,
        }
        // the camera's menus head the Menu, as on the page
        self.menu_selector(ui, None);
        ui.heading("Menu");
        ui.add_space(4.0);
        let menu = self.menu_shown();
        let entries = self.edit_entries(self.target, menu.as_deref(), &self.search, self.only_changed);
        let focused = self.focus == Focus::Tabs;
        let my_menu = self.schema.camera.text.my_menu_name().to_string();
        let mut go = None;
        for e in &entries {
            let selected = self.shows_entry(&e.key);
            // a tab says how many settings it lists; Main says nothing, My Menu's words say it
            let text = match (&e.key, e.count) { (BarKey::Tab(_), Some(n)) => format!("{}  ({n})", e.label), _ => e.label.clone() };
            let hover = if e.key == BarKey::MyMenu { format!("places and settings edited in {my_menu}") } else { "settings edited in this tab".to_string() };
            if Self::bar_entry_ui(ui, e, text, (selected, selected && focused), false, &hover) {
                go = Some(e.key.clone());
            }
        }
        match go {
            Some(BarKey::Main) => {
                self.sub_view = None;
                self.view = View::Main;
            }
            Some(BarKey::MyMenu) => {
                self.sub_view = None;
                self.view = View::MyMenu;
            }
            Some(BarKey::Tab(t)) => {
                self.sub_view = None;
                self.view = View::Tab(t);
                self.focus = Focus::Groups;
            }
            Some(BarKey::All) | None => {}
        }
        ui.separator();
        if !self.search.trim().is_empty() {
            let n = self.search_hits().len();
            if ui.selectable_label(self.view == View::Search, format!("🔍 Search results ({n})")).clicked() {
                self.view = View::Search;
            }
        }
        if !self.dial_sets().is_empty() && ui.selectable_label(self.view == View::Memories, self.memories_title()).on_hover_text("The memories on the mode dial beside the live settings: recall one into the live settings, or register the live settings into one").clicked() {
            self.view = View::Memories;
        }
        if let Some(ex) = &self.schema.camera.exposure {
            let title = if ex.title.is_empty() { "Exposure".to_string() } else { ex.title.clone() };
            if ui.selectable_label(self.view == View::Exposure, title).on_hover_text("Aperture, shutter speed and ISO for the live settings and each memory: who sets each in that exposure mode, and the limits on what the camera may choose").clicked() {
                self.view = View::Exposure;
            }
        }
        // the lines All edits lists, setting by setting (`edit_lines`)
        let n_changes = self.doc.as_ref().map(|d| self.edit_lines(&d.original, &d.edited).len()).unwrap_or(0);
        if ui.selectable_label(self.view == View::Changes, format!("All edits ({n_changes})")).clicked() {
            self.view = View::Changes;
        }
        if self.expert_record_pages() {
            if ui.selectable_label(self.view == View::Unmapped, "Unmapped records").clicked() {
                self.view = View::Unmapped;
            }
            if ui.selectable_label(self.view == View::Records, "Record map").on_hover_text("Every record of the set in file order, mapped or not, so an unmapped record can be read next to its neighbours").clicked() {
                self.view = View::Records;
            }
        }
        if self.expert_tech_details() {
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
        let live_modes = self.effective_compare_session() == CompareSession::LiveModes;
        let (differences, entries) = if live_modes {
            let src = self.effective_live_mode_src();
            let modes = self.active_live_modes();
            let slot = self.live_mode_slot.filter(|s| self.mode_set_options(src).iter().any(|(o, _)| *o == Some(*s)));
            (None, self.live_mode_bar(src, &modes, &self.search, slot))
        } else {
            let cols = self.cols.clone();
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
            let differences = (cols.len() >= 2 && !self.menus().is_empty()).then(|| self.menu_differences(&self.search, &differs));
            (differences, self.compare_bar(self.compare_menu().as_deref(), &self.search, &differs))
        };
        if !live_modes {
            self.menu_selector(ui, differences);
        }
        ui.heading("Menu");
        ui.add_space(4.0);
        if !entries.iter().any(|e| e.key == self.compare_key()) {
            self.compare_entry = BarKey::All;
        }
        let focused = self.focus == Focus::Tabs;
        let mut go = None;
        for e in &entries {
            let selected = e.key == self.compare_key();
            let text = format!("{}  ({})", e.label, e.count.unwrap_or_default());
            if Self::bar_entry_ui(ui, e, text, (selected, selected && focused), true, "rows that differ between the columns") {
                go = Some(e.key.clone());
            }
        }
        if let Some(k) = go {
            self.compare_entry = k;
            self.diff_cursor = None;
            self.focus = Focus::Tabs;
        }
    }

    /// Up and Down while the arrow keys move in the Menu (`Focus::Tabs`, Left from the groups in Edit, a click on an
    /// entry in Compare): the previous or next of the Menu's own entries (`bar_keys`: Main, My Menu, the tabs, Other and
    /// what the menus do not hold; in Compare All settings first), the keys taken so the columns' keys do not move too.
    /// Only plain arrows: Alt with them steps through Compare's differences.
    pub(crate) fn bar_nav(&mut self, ctx: &egui::Context) {
        if self.doc.is_none() || self.focus != Focus::Tabs || typing(ctx) || ctx.memory(|m| m.any_popup_open()) {
            return;
        }
        let menu = self.menu_shown();
        let (keys, now) = match self.mode {
            Mode::Edit => {
                let now = match &self.view {
                    View::Main => BarKey::Main,
                    View::MyMenu => BarKey::MyMenu,
                    View::Tab(t) => BarKey::Tab(t.clone()),
                    _ => return,
                };
                (self.bar_keys(false, self.target, menu.as_deref(), &self.search, self.only_changed), now)
            }
            Mode::Compare if !self.compare_records => {
                let ks = if self.effective_compare_session() == CompareSession::LiveModes {
                    let src = self.effective_live_mode_src();
                    let modes = self.active_live_modes();
                    let slot = self.live_mode_slot.filter(|s| self.mode_set_options(src).iter().any(|(o, _)| *o == Some(*s)));
                    self.live_mode_bar(src, &modes, &self.search, slot).into_iter().map(|e| e.key).collect()
                } else {
                    self.bar_keys(true, 0, menu.as_deref(), &self.search, false)
                };
                (ks, self.compare_key())
            }
            Mode::Compare => return,
        };
        // a page the bar does not list (Only edited, a search): the keys start from its first entry
        let pos = keys.iter().position(|k| *k == now);
        let arrow = |k: egui::Key| move |e: &egui::Event| matches!(e, egui::Event::Key { key, pressed: true, modifiers, .. } if *key == k && modifiers.is_none());
        let (up, down) = ctx.input_mut(|i| {
            let (up, down) = (i.events.iter().any(arrow(egui::Key::ArrowUp)), i.events.iter().any(arrow(egui::Key::ArrowDown)));
            i.events.retain(|e| !arrow(egui::Key::ArrowUp)(e) && !arrow(egui::Key::ArrowDown)(e));
            (up, down)
        });
        if up || down {
            self.keep_focus(ctx);
        }
        let step = if down { 1 } else if up { -1 } else { return };
        let next = match pos { Some(p) => step_in(keys.len(), p, step), None => (!keys.is_empty()).then_some(0) };
        let Some(key) = next.map(|i| keys[i].clone()) else { return };
        match self.mode {
            Mode::Edit => {
                let view = match key {
                    BarKey::Main => View::Main,
                    BarKey::MyMenu => View::MyMenu,
                    BarKey::Tab(t) => View::Tab(t),
                    BarKey::All => return,
                };
                self.sub_view = None;
                // the row chosen stays chosen, as after a click on the entry
                let (item, key) = (self.item.clone(), self.item_key.clone());
                self.select(Some(view), None, item.as_deref().zip(key.as_deref()));
            }
            Mode::Compare => {
                self.compare_entry = key;
                self.diff_cursor = None;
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
        let v = doc.value(target, s.slot());
        // a number shown other than as stored (`shown_as`) with the number the camera stores, when Expert mode asks
        match v.filter(|v| self.show_raw && s.shown_as.is_some() && s.label_for(*v).is_none()) {
            Some(raw) => format!("{}  [{raw}]", Self::describe(s, v)),
            None => Self::describe(s, v),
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
        let no_modal = !self.show_history && !self.show_backups && !self.show_unchecked
            && !self.show_settings && !self.show_connect && self.pending.is_none()
            && !self.show_log && !self.show_changes;
        if self.sub_view.is_some()
            && no_modal
            && !typing(ui.ctx())
            && !ui.ctx().memory(|m| m.any_popup_open())
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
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
        // the group's rows as drawn (as on the camera, with the camera's rows the file does not hold, or the flat
        // list), and the rows a folded row of the camera hides
        let lines = if in_table {
            Vec::new()
        } else if active_sub_rows.is_some() {
            self.option_page_lines(active_rows)
        } else {
            self.view_lines(active_rows)
        };
        if !in_table {
            // a sub-choice shown beside its owner's option, opened from elsewhere, opens its owner's row, its box marked
            if active_sub_rows.is_none() {
                if let Some(i) = Self::pick_row(active_rows, self.item.as_ref(), self.item_key.as_ref()).filter(|i| !menu_rows::order(&lines).contains(i)) {
                    if let Some(o) = menu_rows::beside_owner(active_rows.iter().map(|r| &r[0]), &active_rows[i][0]) {
                        self.select(None, self.group.clone(), Some((&o.name, &o.key)));
                        self.sub_focus = Some(active_rows[i][0].key.clone());
                        self.sub_scroll.set(true);
                    }
                }
            }
            match Self::pick_row(active_rows, self.item.as_ref(), self.item_key.as_ref()) {
                None => {
                    let hidden = menu_rows::hidden(&lines, active_rows, |p| self.folded.contains(&fold_key(p)));
                    // a row of the camera's menu chosen by the keys stays the choice while it is shown
                    let head_shown = self.item_head.as_ref().is_some_and(|p| lines.iter().zip(&hidden).any(|(l, h)| !h && matches!(l, Line::Heading { path, at, .. } if menu_rows::fold_id(path, at) == *p)));
                    if !head_shown {
                        // the first row a fold leaves shown (a screen's line is its master's row), or where every row is under a folded one, the first heading
                        let first = lines.iter().zip(&hidden).find_map(|(l, h)| match l { Line::Row { index, .. } | Line::Screen { index, .. } if !h => Some(&active_rows[*index][0]), _ => None });
                        self.select(None, self.group.clone(), first.map(|s| (s.name.as_str(), s.key.as_str())));
                        if first.is_none() {
                            self.item_head = lines.iter().zip(&hidden).find_map(|(l, h)| match l { Line::Heading { path, at, .. } if !h => Some(menu_rows::fold_id(path, at)), _ => None });
                        }
                    }
                }
                // a jump to a row a folded row of the camera hides unfolds it; a jump to a record a screen's
                // also-kept section holds opens the section too
                Some(i) => {
                    let mut unfolded = false;
                    if let Some(at) = lines.iter().position(|l| matches!(l, Line::Row { index, .. } | Line::Screen { index, .. } if *index == i)) {
                        for p in menu_rows::headings_above(&lines, active_rows, at) {
                            unfolded |= self.folded.remove(&fold_key(&p));
                        }
                    } else if let Some(at) = lines.iter().position(|l| matches!(l, Line::Screen { index, .. } if menu_rows::also_kept(&active_rows[*index][0], active_rows).contains(&i))) {
                        for p in menu_rows::headings_above(&lines, active_rows, at) {
                            unfolded |= self.folded.remove(&fold_key(&p));
                        }
                        if let Line::Screen { index, .. } = &lines[at] {
                            unfolded |= self.folded.insert(fold_key(&Self::also_id(&active_rows[*index][0])));
                        }
                    }
                    // a jump unfolds on the person's behalf: kept as a fold of their own would be, and only when
                    // something moved (this arm is drawn every frame)
                    if unfolded {
                        self.remember_folds();
                    }
                }
            }
        }
        let hidden = menu_rows::hidden(&lines, active_rows, |p| self.folded.contains(&fold_key(p)));
        let items = if in_table { Vec::new() } else { self.screen_items(&lines, &hidden, active_rows, tab, gname) };
        // Up/Down move through the items as drawn, like the camera's menu, stopping on its rows that hold others too
        // (Left/Right pick the column, or fold a row that holds others: see keyboard_nav), and on a screen's pane rows
        let mut moved = false;
        if !in_table && self.focus == Focus::Items && !typing(ui.ctx()) {
            let stops: Vec<usize> = (0..items.len()).filter(|&a| match &items[a] {
                Item::Line(li) => matches!(lines[*li], Line::Row { .. } | Line::Heading { .. } | Line::Screen { .. }),
                Item::Member(..) => true,
                _ => false,
            }).collect();
            let cur = Self::pick_row(active_rows, self.item.as_ref(), self.item_key.as_ref());
            let at = items.iter().position(|it| match it {
                Item::Line(li) => match &lines[*li] {
                    Line::Heading { path, at, .. } => self.item_head.as_ref() == Some(&menu_rows::fold_id(path, at)),
                    Line::Row { index, .. } | Line::Screen { index, .. } => self.item_head.is_none() && Some(*index) == cur,
                    _ => false,
                },
                Item::Member(i, _) => self.item_head.is_none() && Some(*i) == cur,
                _ => false,
            });
            let pos = at.and_then(|a| stops.iter().position(|&s| s == a)).unwrap_or(0);
            let (up, down) = ui.input(|i| (i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown)));
            let to = if down && pos + 1 < stops.len() { Some(stops[pos + 1]) } else if up && pos > 0 { Some(stops[pos - 1]) } else { None };
            match to.map(|a| &items[a]) {
                Some(Item::Line(li)) => match &lines[*li] {
                    Line::Row { index, .. } | Line::Screen { index, .. } => {
                        self.select(None, self.group.clone(), Some((&active_rows[*index][0].name, &active_rows[*index][0].key)));
                        moved = true;
                    }
                    Line::Heading { path, at, .. } => {
                        self.select(None, self.group.clone(), None);
                        self.item_head = Some(menu_rows::fold_id(path, at));
                        moved = true;
                    }
                    _ => {}
                },
                Some(Item::Member(i, _)) => {
                    self.select(None, self.group.clone(), Some((&active_rows[*i][0].name, &active_rows[*i][0].key)));
                    moved = true;
                }
                _ => {}
            }
        }
        let current = if in_table { None } else { Self::pick_row(active_rows, self.item.as_ref(), self.item_key.as_ref()) };
        let editable = self.editable();
        let foreign = self.foreign_a().is_some();

        // column 2: groups
        let mut pick_group = None;
        let group_focused = self.focus == Focus::Groups;
        egui::SidePanel::left("groups").resizable(true).default_width(220.0).show_inside(ui, |ui| {
            ui.label(RichText::new(tab).strong().color(tab_ink(ui.visuals(), &self.schema.camera, tab)));
            ui.separator();
            egui::ScrollArea::vertical().id_salt("groups_scroll").auto_shrink([false, false]).show(ui, |ui| {
                for (name, family, rows) in &groups {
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
                    let mut text = RichText::new(if page { format!("› {name}  ({n})") } else { format!("{name}  ({n})") });
                    if selected && group_focused {
                        text = text.underline();
                    }
                    ui.horizontal(|ui| {
                        if page {
                            ui.add_space(12.0);
                        }
                        let resp = ui.selectable_label(selected, text);
                        let resp = if page { resp.on_hover_text("A page of settings an option opens on the camera (Right on it)") } else { resp };
                        if resp.clicked() {
                            pick_group = Some(name.clone());
                        }
                        if edited > 0 {
                            Self::badge(ui, edited.to_string(), "settings edited in this group");
                        }
                    });
                }
            });
        });

        if *family {
            let mut fold_every = None;
            let mut set_flat = None;
            egui::CentralPanel::default().show_inside(ui, |ui| {
                // the family's table folded or open (`fold_all`), with its keys, as on the page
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
                // a button's request acts in this same drawing, the table being drawn below it
                if let Some(collapse) = fold_every.take() {
                    self.fold_all(collapse);
                }
                egui::ScrollArea::both().id_salt("family_scroll").auto_shrink([false, false]).show(ui, |ui| {
                    self.pp_table(ui, gname, &rows[0], editable, &mut actions);
                });
            });
            if let Some(flat) = set_flat {
                self.set_flat_list(flat);
            }
        } else if let Some(fam_title) = active_fam_table {
            let fam_idx = group_fams.iter().position(|(t, _)| *t == fam_title).unwrap_or(0);
            let (active_title, active_settings) = &group_fams[fam_idx];
            let mut fold_every = None;
            let mut set_flat = None;
            let mut next_sub: Option<Option<GroupSubView>> = None;
            egui::CentralPanel::default().show_inside(ui, |ui| {
                let mut drew_switch = false;
                ui.horizontal(|ui| {
                    if ui.small_button(format!("← {gname}")).on_hover_text(format!("Back to {gname} (Esc)")).clicked() {
                        next_sub = Some(None);
                    }
                    ui.label(RichText::new(active_title).strong());
                    drew_switch = self.layout_switch_in_header(ui, &mut set_flat);
                });
                if !drew_switch {
                    ui.horizontal_wrapped(|ui| self.layout_switch_ltr(ui, &mut set_flat));
                }
                ui.horizontal_wrapped(|ui| {
                    if group_fams.len() > 1 {
                        for (title, _) in &group_fams {
                            let on = title == active_title;
                            if ui.selectable_label(on, title).clicked() && !on {
                                next_sub = Some(Some(GroupSubView::FamilyTable {
                                    tab: tab.to_string(),
                                    group: gname.clone(),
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
                    self.pp_table(ui, active_title, active_settings, editable, &mut actions);
                });
            });
            if let Some(sv) = next_sub {
                self.sub_view = sv;
            }
            if let Some(flat) = set_flat {
                self.set_flat_list(flat);
            }
        } else {
            // column 4: the selected item
            egui::SidePanel::right("detail").resizable(true).default_width(330.0).show_inside(ui, |ui| {
                let drill_owner = active_sub_opt.is_none() && self.camera_layout();
                if let Some(cur) = current.filter(|&i| drill_owner && !self.drill_pages(&active_rows[i][0]).is_empty()) {
                    self.hybrid_detail_panel(ui, tab, gname, &active_rows[cur], active_rows, editable, &mut actions);
                } else {
                    egui::ScrollArea::vertical().id_salt("detail_scroll").auto_shrink([false, false]).show(ui, |ui| {
                        if let Some(row) = current.map(|i| &active_rows[i]) {
                            self.detail_panel(ui, tab, gname, row, editable, &mut actions);
                        } else if let Some(label) = self.item_head.as_ref().and_then(|p| lines.iter().find_map(|l| match l { Line::Heading { label, path, at, .. } if menu_rows::fold_id(path, at) == *p => Some(label.clone()), _ => None })) {
                            ui.heading(label);
                            ui.label("A row of the camera's menu that holds the settings under it. Enter or Space folds or shows them, Left folds them and Right shows them; Up and Down go on through the rows.");
                        }
                    });
                }
            });
            // column 3: items and their values
            let mut pick_item = None;
            let mut fold = None;
            let mut also_toggle = None;
            let mut set_flat = None;
            let mut fold_every = None;
            let mut next_sub: Option<Option<GroupSubView>> = None;
            let mut back_owner: Option<(String, String)> = None;
            egui::CentralPanel::default().show_inside(ui, |ui| {
                let has_folds = lines.iter().enumerate().any(|(li, l)| {
                    matches!(l, Line::Heading { .. })
                        || matches!(l, Line::Row { .. } if menu_rows::own_row_fold_id(&lines, active_rows, li).is_some())
                        || matches!(l, Line::Screen { index, .. } if !menu_rows::also_kept(&active_rows[*index][0], active_rows).is_empty())
                });
                let mut drew_switch = false;
                if let Some((own_key, own_name, chosen_opt, drill_opts, dp_idx)) = &active_sub_opt {
                    ui.horizontal(|ui| {
                        if ui.small_button(format!("← {gname}")).on_hover_text(format!("Back to {gname} (Esc)")).clicked() {
                            next_sub = Some(None);
                            back_owner = Some((own_name.clone(), own_key.clone()));
                        }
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
                if active_sub_opt.is_none() && !group_fams.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Compare in table:").small().color(tone::weak(ui.visuals())));
                        for (title, fam_rows) in &group_fams {
                            let ed = fam_rows.iter().filter(|s| self.changed(s)).count();
                            let lbl = if ed > 0 { format!("{title}  ({ed})") } else { title.clone() };
                            if ui.small_button(lbl).on_hover_text(format!("View and edit all columns of {title} side by side")).clicked() {
                                next_sub = Some(Some(GroupSubView::FamilyTable {
                                    tab: tab.to_string(),
                                    group: gname.clone(),
                                    family_title: title.clone(),
                                }));
                            }
                        }
                    });
                    ui.add_space(4.0);
                }
                let clean_mode = active_sub_opt.is_none() && !self.expert_hidden_settings() && !self.prefs.flat_list;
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
                let only_changed = self.only_changed;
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
                    type CustomHoldEntry<'a> = (usize, &'a str, usize, &'a [String], &'a [i64], CustomHoldMatrix);
                    let matrix_at = |pos: usize| -> Option<CustomHoldEntry<'_>> {
                        if !clean_mode || only_changed {
                            return None;
                        }
                        let Item::Line(li) = items.get(pos)? else { return None };
                        let Line::Heading { label, depth, path, at } = &lines[*li] else { return None };
                        let (end_li, matrix) = custom_hold_matrix(&lines, active_rows, &def_names, *li)?;
                        Some((end_li, label.as_str(), *depth, path.as_slice(), at.as_slice(), matrix))
                    };
                    let mut pos = 0;
                    while pos < items.len() {
                        if let Some((end_li, label, depth, path, at, matrix)) = matrix_at(pos) {
                            let id = menu_rows::fold_id(path, at);
                            let closed = self.folded.contains(&fold_key(&id));
                            ui.horizontal(|ui| {
                                ui.add_space(ROW_INDENT * depth as f32);
                                let head = RichText::new(format!("{} {label}", if closed { "⏵" } else { "⏷" })).strong();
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
                            if !closed {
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
                                                        pick_item = Some((reg.name.clone(), reg.key.clone()));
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
                                                            pick_item = Some((v_s.name.clone(), v_s.key.clone()));
                                                            self.focus = Focus::Items;
                                                        }
                                                    }
                                                });
                                            }
                                            ui.end_row();
                                        }
                                    });
                                });
                                ui.add_space(4.0);
                            }
                            pos += 1;
                            while let Some(Item::Line(next_li)) = items.get(pos) {
                                if *next_li < end_li { pos += 1; } else { break; }
                            }
                            continue;
                        }
                        let mut end_pos = pos + 1;
                        while end_pos < items.len() && matrix_at(end_pos).is_none() {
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
                                        Line::NoRecord { label, depth, .. } => {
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
                                            // a row of the camera's menu a settings file does not hold: dimmed static
                                            // text with its chip — no value cell, nothing to choose, fold or compare
                                            ui.horizontal(|ui| {
                                                ui.add_space(ROW_INDENT * *depth as f32);
                                                ui.label(RichText::new(label).color(tone::weak(ui.visuals())))
                                                    .on_hover_text(menu_rows::NO_RECORD_HOVER);
                                                let chip = egui::Frame::new().corner_radius(8.0).inner_margin(egui::Margin::symmetric(6, 1))
                                                    .fill(ui.visuals().widgets.inactive.bg_fill)
                                                    .show(ui, |ui| { ui.label(RichText::new(menu_rows::CAMERA_ONLY).small().color(tone::weak(ui.visuals()))); })
                                                    .response;
                                                chip.on_hover_text(menu_rows::NO_RECORD_HOVER);
                                            });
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
                            let r1 = if caret.is_none() && depth == 0 && grey.note.is_none() {
                                ui.selectable_label(selected, name)
                            } else {
                                ui.horizontal(|ui| {
                                    ui.add_space(ROW_INDENT * depth as f32);
                                    if let Some(id) = &caret {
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
                                    if let Some(note) = &grey.note {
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
            if let Some((name, key)) = pick_item {
                self.select(None, self.group.clone(), Some((&name, &key)));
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
                self.sub_view = sv;
                if let Some((own_name, own_key)) = back_owner {
                    self.select(None, Some(gname.clone()), Some((&own_name, &own_key)));
                }
            }
        }
        if let Some(g) = pick_group {
            self.sub_view = None;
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
                let lines = if sub_rows_opt.is_some() { self.option_page_lines(active_rows) } else { self.view_lines(active_rows) };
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
                            let ids = vec![Self::also_id(&active_rows[*index][0])];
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
            (Mode::Edit, View::Exposure | View::Records) => self.head_fold = Some(collapse),
            // the Memories page's groups, those the search shows
            (Mode::Edit, View::Memories) => {
                if collapse {
                    let groups: Vec<String> = self.matrix_rows_shared(&self.search, None).iter().filter(|r| r.2[0].in_sets).map(|(t, g, _)| format!("{t} > {g}")).collect();
                    self.mem_closed.extend(groups);
                } else {
                    self.mem_closed.clear();
                }
            }
            _ => {}
        }
    }

    pub(crate) fn search_view(&mut self, ui: &mut egui::Ui) -> Vec<Action> {
        let scope = self.search_scope_tab().map(str::to_string);
        let groups = self.search_groups_in(self.target, self.menu_shown().as_deref(), &self.search, scope.as_deref());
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

/// The camera's menus in the window (the definition's `camera.menus`, stubbed onto the sample's in memory): the
/// selector, the Menu's entries in Edit and in Compare, Compare's rows per menu, the "Editing:" row, the Main page's
/// tiles, the detail panel's name, the jumps and the arrow keys in the Menu; and without menus, the window as before.
#[cfg(test)]
mod menus_window_tests {
    use super::*;
    use crate::test_support::{done, sample_app, strip_menus, stub_menus, stub_menus_and_a_place, texts, SAMPLE_BYTES};
    use eframe::App as _;
    use egui::accesskit::{Action as Ak, ActionRequest, NodeId, Role, Toggled};

    /// What a screen reader is told of each control and label: its node, role, name (a label's words) and pressed
    /// state.
    type Said = Vec<(NodeId, Role, String, Option<Toggled>)>;

    /// The window run frame by frame, as a screen reader is told it.
    struct Window {
        ctx: egui::Context,
        frame: eframe::Frame,
    }

    impl Window {
        fn new() -> Self {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            Window { ctx, frame: eframe::Frame::_new_kittest() }
        }

        /// One frame with `events`: the texts it draws and what it tells a screen reader.
        fn run(&mut self, app: &mut App, events: Vec<egui::Event>) -> (Vec<String>, Said) {
            let frame = &mut self.frame;
            let out = self.ctx.run(egui::RawInput { events, ..Default::default() }, |ctx| app.update(ctx, frame));
            let said = out.platform_output.accesskit_update
                .map(|t| t.nodes.iter().filter_map(|(id, n)| n.label().or(n.value()).map(|l| (*id, n.role(), l.to_string(), n.toggled()))).collect())
                .unwrap_or_default();
            (texts(&out.shapes), said)
        }

        /// Two frames, the window settled: the second's.
        fn settle(&mut self, app: &mut App) -> (Vec<String>, Said) {
            let _ = self.run(app, vec![]);
            self.run(app, vec![])
        }

        /// A screen reader's click on the one control of `role` named `name`, then the window settled.
        fn click(&mut self, app: &mut App, said: &Said, role: Role, name: &str) -> (Vec<String>, Said) {
            let hit: Vec<NodeId> = said.iter().filter(|(_, r, l, _)| *r == role && l == name).map(|(id, ..)| *id).collect();
            assert_eq!(hit.len(), 1, "{name}: {said:?}");
            let _ = self.run(app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target: hit[0], data: None })]);
            self.settle(app)
        }

        /// An arrow key, plain or with Alt, then a frame more.
        fn key(&mut self, app: &mut App, key: egui::Key, alt: bool) {
            let modifiers = if alt { egui::Modifiers::ALT } else { egui::Modifiers::NONE };
            let _ = self.run(app, vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]);
            let _ = self.run(app, vec![]);
        }
    }

    /// The pressed state of each button named `name`.
    fn buttons(said: &Said, name: &str) -> Vec<Option<Toggled>> {
        said.iter().filter(|(_, r, l, _)| *r == Role::Button && l == name).map(|(.., t)| *t).collect()
    }

    /// Whether `got` holds `want` in that order, other texts between them.
    fn in_order(got: &[String], want: &[String]) -> bool {
        let mut at = 0;
        want.iter().all(|w| match got[at..].iter().position(|g| g == w) {
            Some(p) => {
                at += p + 1;
                true
            }
            None => false,
        })
    }

    /// Setting `s` given another value than file A's live settings hold, in file `c`'s.
    fn other_value(app: &App, c: &mut CamSet, s: &Setting) {
        let cur = app.col_value(Col::a(0), s).unwrap();
        let v = s.values.iter().map(|(v, _)| *v).find(|v| *v != cur).or_else(|| s.range.map(|(lo, hi)| if cur < hi { cur + 1 } else { lo })).unwrap();
        c.sections[0].get_mut(s.id).unwrap().put(s.index, v).unwrap();
    }

    /// A row's names: its entry, group and records' keys.
    fn names(rows: &[Row]) -> Vec<(String, String, Vec<String>)> {
        rows.iter().map(|r| (r.0.clone(), r.1.clone(), r.2.iter().map(|s| s.key.clone()).collect())).collect()
    }

    /// The live record of the shooting mode a file was saved in, and the number it holds for a mode of menu `menu`.
    fn saved_in(app: &App, menu: &str) -> (Setting, i64) {
        let lm = app.schema.camera.live_mode.clone().unwrap();
        let modes = app.menu_named(menu).unwrap().modes.clone();
        let code = lm.modes.iter().find(|(_, m)| modes.contains(m)).map(|(c, _)| c.parse::<i64>().unwrap()).unwrap();
        (app.schema.settings.iter().find(|s| s.key == lm.key).unwrap().clone(), code)
    }

    /// The ISO setting, which the camera keeps a copy of per shooting mode, the menu the sample opens on, another menu
    /// whose rows show its copy, and that copy.
    fn iso_and_its_copy(app: &App) -> (Setting, String, String, Setting) {
        let iso = app.schema.settings.iter().find(|s| s.key == "global:0x0334").unwrap().clone();
        let own = app.menu_shown().unwrap();
        let other = app.menus().iter().map(|m| m.name.clone()).find(|m| *m != own && app.copy_for_menu(&iso, m).is_some()).unwrap();
        let copy = app.copy_for_menu(&iso, &other).unwrap().clone();
        (iso, own, other, copy)
    }

    /// Without menus in the definition the window is as before: no selector, Edit's Menu the same entries with the same
    /// words, Compare's rows the ones it always had (All settings) and no list of tabs, its left bar's entries Edit's
    /// with All settings first, a tab's rows those of All settings Edit lists under it.
    #[test]
    fn without_menus_the_window_is_as_before() {
        let (mut app, dir, user) = sample_app("e2_none", Some(strip_menus));
        assert!(app.menus().is_empty() && app.menu_shown().is_none());
        app.view = View::Tab(app.menu_tabs()[0].clone());
        let mut w = Window::new();
        let (drawn, _) = w.settle(&mut app);
        let label = app.schema.camera.text.menus_label().to_string();
        assert!(!drawn.contains(&label), "no selector");
        // the Menu's words as before: Main, My Menu, then each tab with how many settings it lists
        let mut want = vec![app.schema.camera.text.main_title().to_string(), app.mymenu_entry_words().0];
        want.extend(app.menu_tabs().into_iter().filter(|t| app.side_bar_lists(t)).map(|t| format!("{t}  ({})", app.visible_count(Some(&t)))));
        assert!(in_order(&drawn, &want), "{want:?} in {drawn:?}");
        let edit = app.bar_keys(false, 0, None, "", false);
        // Compare: file B with one value changed, two columns
        let rows = app.build_matrix_rows("", None, false);
        let changed = rows.iter().map(|r| r.2[0].clone()).find(|s| s.scalar && s.values.len() >= 2 && app.col_value(Col::a(0), s).is_some()).unwrap();
        let mut b = app.doc.as_ref().unwrap().original.clone();
        other_value(&app, &mut b, &changed);
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        (app.mode, app.cols, app.matrix_only_diff) = (Mode::Compare, vec![Col::a(0), Col::b(0)], false);
        let (drawn, said) = w.settle(&mut app);
        assert!(!drawn.contains(&label), "no selector");
        assert!(!said.iter().any(|(_, r, l, _)| *r == Role::ComboBox || l == "Tab compared"), "no list of tabs: the Menu picks");
        // All settings: the rows Compare always had, and the records a Main tile shows that those leave out (`tile_records`),
        // each a row beside its group: with no memory among these columns (A's and B's live settings) those the live
        // settings hold; a memory's own (a fraction's Expert-only parts too) wait for a memory column
        let every: Vec<Setting> = app.tile_records("");
        assert!(!every.is_empty());
        let tiles: Vec<String> = every.iter().filter(|s| s.area != "set").map(|s| s.key.clone()).collect();
        let shown = names(&app.matrix_rows());
        assert_eq!(shown.iter().filter(|r| !tiles.contains(&r.2[0])).cloned().collect::<Vec<_>>(), names(&rows), "All settings: the rows Compare always had");
        assert_eq!(shown.iter().filter(|r| tiles.contains(&r.2[0])).count(), tiles.len(), "and each tile record the live settings hold once");
        assert!(every.iter().filter(|s| s.area == "set").all(|s| !shown.iter().any(|r| r.2[0] == s.key)), "a memory's own records wait for a memory column");
        assert_eq!(names(&app.matrix_rows_for("", None)), names(&rows), "the Memories page's and a recall's rows without them");
        // and those are the definition's live settings outside Expert mode, and My Menu's places as its page shows them
        // (Compare's left bar is Edit's for every definition: All holds My Menu's places too), each record in one row
        let mut records: Vec<String> = rows.iter().flat_map(|r| r.2.iter().map(|s| s.key.clone())).collect();
        let n = records.len();
        records.sort();
        records.dedup();
        let mut want: Vec<String> = app.schema.settings.iter().filter(|s| s.area == "global" && (!App::expert_only(s) || app.is_mymenu_place(s))).map(|s| s.key.clone()).collect();
        want.sort();
        assert_eq!((n, &records), (want.len(), &want), "every live setting once");
        assert_eq!(app.mm_rows.len(), rows.len() + tiles.len());
        let cols = app.cols.clone();
        let entries = app.compare_bar(None, "", &|s| app.row_differs(&cols, s));
        assert_eq!(entries.iter().map(|e| e.key.clone()).collect::<Vec<_>>(), [vec![BarKey::All], edit.clone()].concat(), "Edit's entries, All settings first");
        assert!(drawn.contains(&format!("{ALL_SETTINGS}  ({})", rows.len() + tiles.len())), "{drawn:?}");
        assert!(entries[0].badge >= 1, "the row that differs");
        // a tab's rows: those of All settings Edit lists under it, under its name; each of them under one entry only
        let all: Vec<String> = app.matrix_rows().iter().map(|r| r.2[0].key.clone()).collect();
        let mut seen = std::collections::HashSet::new();
        for k in &edit {
            let BarKey::Tab(t) = k else { continue };
            let mut got: Vec<String> = Vec::new();
            for r in app.compare_rows(None, k, "").iter() {
                assert!(r.0 == *t && all.contains(&r.2[0].key) && seen.insert(r.2[0].key.clone()), "{t}: {}", r.2[0].name);
                got.extend(r.2.iter().map(|s| s.key.clone()));
            }
            // the records of the rows Edit's own page lists under that tab (`tab_groups`), not Compare's code, and the
            // records a Main tile shows that it shows (`tile_records`), but a memory's own, which wait for a memory column
            // (these columns are A's and B's live settings)
            let mut want: Vec<String> = app.tab_groups(t).into_iter().flat_map(|(_, _, rows)| rows.into_iter().flatten().map(|s| s.key)).collect();
            want.extend(app.tile_records("").into_iter().filter(|s| app.entry_of(s) == *t && s.area != "set").map(|s| s.key));
            got.sort();
            want.sort();
            want.dedup();
            assert_eq!(got, want, "{t}: the records Edit lists under it");
        }
        done(&dir, &user);
    }

    fn two_menus(v: &mut serde_json::Value) {
        stub_menus(v);
        v["camera"]["menus"] = serde_json::json!([{ "name": "Photo", "modes": ["Stills"] }, { "name": "Video", "modes": ["Movie", "S&Q", "Time-lapse"] }]);
        v["camera"]["text"]["menus_label"] = serde_json::json!("Shooting mode:");
    }

    fn four_menus(v: &mut serde_json::Value) {
        stub_menus(v);
        v["camera"]["menus"] = serde_json::json!([
            { "name": "Still", "modes": ["Stills"] }, { "name": "Movie", "modes": ["Movie"] },
            { "name": "S&Q", "modes": ["S&Q"] }, { "name": "Interval", "modes": ["Time-lapse"] },
        ]);
    }

    /// Two menus and four draw two and four buttons, in the definition's order and labelled from it, after the
    /// definition's words (or the editor's own), in Edit and in Compare; each a button named by its label and telling
    /// a screen reader whether it is pressed, the menu shown alone pressed.
    #[test]
    fn two_and_four_menus_draw_a_button_each() {
        // (the test's tag, the menus stubbed on, their names, the words before their buttons)
        type Case<'a> = (&'a str, fn(&mut serde_json::Value), &'a [&'a str], &'a str);
        let cases: [Case; 2] = [
            ("e2_two", two_menus, &["Photo", "Video"], "Shooting mode:"),
            ("e2_four", four_menus, &["Still", "Movie", "S&Q", "Interval"], "Camera menu:"),
        ];
        for (tag, stub, want, label) in cases {
            let (mut app, dir, user) = sample_app(tag, Some(stub));
            assert_eq!(app.menus().iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), want);
            app.view = View::Tab(app.menu_tabs()[0].clone());
            let mut w = Window::new();
            for mode in [Mode::Edit, Mode::Compare] {
                app.mode = mode;
                let (drawn, said) = w.settle(&mut app);
                let section = if mode == Mode::Edit { "Edit" } else { "Compare" };
                assert!(said.iter().any(|(_, r, l, _)| *r == Role::Label && l == label), "{section}: the words before the buttons: {said:?}");
                let shown = app.menu_shown().unwrap();
                for n in want {
                    let pressed = if *n == shown { Toggled::True } else { Toggled::False };
                    assert_eq!(buttons(&said, n), vec![Some(pressed)], "{section}: {n}: {said:?}");
                }
                let order: Vec<String> = std::iter::once(label).chain(want.iter().copied()).map(str::to_string).collect();
                assert!(in_order(&drawn, &order), "{section}: {order:?} in {drawn:?}");
            }
            done(&dir, &user);
        }
    }

    /// The selector opens on the menu of the mode the file was saved in, whose button says so on hover; a click shows
    /// another menu, in Edit and in Compare, and changes no byte of the file; a file saved in another mode opens on
    /// that mode's menu.
    #[test]
    fn the_menu_opens_on_the_files_mode_and_a_click_changes_no_byte() {
        let (mut app, dir, user) = sample_app("e2_open", Some(stub_menus));
        let mode = app.set_mode(0).expect("the sample says the mode it was saved in");
        let own = app.menus().iter().find(|m| m.modes.contains(&mode)).unwrap().name.clone();
        let other = app.menus().iter().map(|m| m.name.clone()).find(|m| *m != own).unwrap();
        assert_eq!(app.menu_shown().as_deref(), Some(own.as_str()));
        assert!(app.menu_hover(&own).contains(&format!("This file was saved in {mode} mode.")), "{}", app.menu_hover(&own));
        assert!(!app.menu_hover(&other).contains("This file was saved in"));
        let before = app.doc.as_ref().unwrap().edited.to_bytes();
        let mut w = Window::new();
        let (_, said) = w.settle(&mut app);
        assert_eq!(buttons(&said, &own), vec![Some(Toggled::True)]);
        let (_, said) = w.click(&mut app, &said, Role::Button, &other);
        assert_eq!(app.menu_shown().as_deref(), Some(other.as_str()));
        assert_eq!((buttons(&said, &other), buttons(&said, &own)), (vec![Some(Toggled::True)], vec![Some(Toggled::False)]));
        // the same in Compare, one choice for both
        app.mode = Mode::Compare;
        let (_, said) = w.settle(&mut app);
        assert_eq!(buttons(&said, &other), vec![Some(Toggled::True)], "Compare follows the menu chosen");
        let _ = w.click(&mut app, &said, Role::Button, &own);
        assert_eq!(app.menu_shown().as_deref(), Some(own.as_str()));
        let doc = app.doc.as_ref().unwrap();
        assert!(doc.edited.to_bytes() == before && doc.changes().is_empty() && app.undo.is_empty(), "a menu picked changes no byte of the file");
        // a file saved in the other menu's mode opens on that menu
        let (rec, code) = saved_in(&app, &other);
        let mut c = test_parse(SAMPLE_BYTES).unwrap();
        c.sections[0].get_mut(rec.id).unwrap().put(rec.index, code).unwrap();
        let f = dir.join("CAMSET02.DAT");
        std::fs::write(&f, c.to_bytes()).unwrap();
        app.mode = Mode::Edit;
        app.open(f);
        let (_, said) = w.settle(&mut app);
        assert_eq!(app.menu_shown().as_deref(), Some(other.as_str()));
        assert_eq!(buttons(&said, &other), vec![Some(Toggled::True)]);
        done(&dir, &user);
    }

    /// Compare's left bar is Edit's: All settings, then Edit's entries in the menu shown, each with how many rows it
    /// lists and, as its badge, how many of them differ; the menu's button counts its differences too. A click on an
    /// entry shows its rows alone, in the camera's layout of that menu; each menu lists the rows its own layout has.
    #[test]
    fn compare_has_edits_entries_with_the_rows_that_differ() {
        let (mut app, dir, user) = sample_app("e2_cmp", Some(stub_menus_and_a_place));
        let menu = app.menu_shown().unwrap();
        let edit = app.bar_keys(false, 0, Some(&menu), "", false);
        let tab = edit.iter().find(|k| matches!(k, BarKey::Tab(_))).unwrap().clone();
        // file B: one value changed, of a row of the first tab Compare lists in this menu
        let first = app.compare_rows(Some(&menu), &tab, "").iter().map(|r| r.2[0].clone()).find(|s| s.scalar && s.values.len() >= 2 && app.col_value(Col::a(0), s).is_some()).unwrap();
        let mut b = app.doc.as_ref().unwrap().original.clone();
        other_value(&app, &mut b, &first);
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        (app.mode, app.cols, app.matrix_only_diff) = (Mode::Compare, vec![Col::a(0), Col::b(0)], false);
        let mut w = Window::new();
        let (drawn, said) = w.settle(&mut app);
        let cols = app.cols.clone();
        let label = {
            let differs = |s: &Setting| app.row_differs(&cols, s);
            let entries = app.compare_bar(Some(&menu), "", &differs);
            assert_eq!(entries.iter().map(|e| e.key.clone()).collect::<Vec<_>>(), [vec![BarKey::All], edit.clone()].concat(), "Edit's entries, All settings first");
            for e in &entries {
                let rows = app.compare_rows(Some(&menu), &e.key, "");
                assert_eq!((e.count, e.badge), (Some(rows.len()), rows.iter().filter(|r| differs(&r.2[0])).count()), "{}", e.label);
                assert!(drawn.contains(&format!("{}  ({})", e.label, rows.len())), "{} drawn: {drawn:?}", e.label);
            }
            let badge = |k: &BarKey| entries.iter().find(|e| e.key == *k).unwrap().badge;
            assert!(badge(&BarKey::All) >= 1 && badge(&tab) >= 1, "the row that differs counts on All settings and on its tab");
            let at = app.menus().iter().position(|m| m.name == menu).unwrap();
            assert!(app.menu_differences("", &differs)[at] >= 1, "and on its menu's button");
            entries.iter().find(|e| e.key == tab).map(|e| format!("{}  ({})", e.label, e.count.unwrap())).unwrap()
        };
        // a click on the tab: its rows alone, as the camera's layout of this menu has them
        let _ = w.click(&mut app, &said, Role::Button, &label);
        assert_eq!(app.compare_key(), tab);
        let BarKey::Tab(t) = &tab else { unreachable!() };
        let rows = app.compare_rows(Some(&menu), &tab, "");
        assert_eq!(names(&app.matrix_rows()), names(&rows));
        assert!(rows.iter().all(|r| r.0 == *t) && app.mm_rows.len() == rows.len());
        // each menu its own rows: a row of Movie mode's menus only, placed in S&Q's otherwise than in Movie's
        let lists = |m: &str| app.compare_rows(Some(m), &BarKey::All, "").iter().any(|r| r.2.iter().any(|s| s.key == "global:0x02e9"));
        let modes_menus: Vec<String> = app.menus().iter().map(|m| m.name.clone()).collect();
        assert_eq!(modes_menus.iter().map(|m| lists(m)).collect::<Vec<_>>(), [false, true, true], "{modes_menus:?}");
        // an entry the menu shown no longer lists gives way to All settings
        app.compare_entry = BarKey::Tab("A tab of no menu".into());
        let _ = w.settle(&mut app);
        assert_eq!(app.compare_key(), BarKey::All);
        done(&dir, &user);
    }

    /// Two files saved in different modes compare by the mode the open file was saved in (the design of 2026-11-24,
    /// "option a"): a row of a setting the camera keeps a copy of per mode is read, in both columns and in every
    /// menu, from the copy of file A's saved mode - never from the menu shown's own mode's, and never from file B's.
    #[test]
    fn files_saved_in_different_modes_compare_like_for_like() {
        let (mut app, dir, user) = sample_app("e2_like", Some(stub_menus));
        let (iso, own, other, copy) = iso_and_its_copy(&app);
        // file B saved in the other menu's mode, its ISO other than file A's, its copy for that menu as file A's
        let (rec, code) = saved_in(&app, &other);
        let mut b = app.doc.as_ref().unwrap().original.clone();
        b.sections[0].get_mut(rec.id).unwrap().put(rec.index, code).unwrap();
        other_value(&app, &mut b, &iso);
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b.clone()));
        let cols = vec![Col::a(0), Col::b(0)];
        // the copy of the mode file A was saved in (Stills, whose menu it opens on is `own`)
        let saved_copy = app.copy_for_menu(&iso, &own).cloned().unwrap();
        let row_of = |app: &App, m: &str| -> Row {
            let bound = app.compare_record(&iso, m).map_or_else(|| iso.key.clone(), |x| x.key);
            app.compare_rows(Some(m), &BarKey::All, "").iter().find(|r| r.2[0].key == bound).cloned().unwrap()
        };
        // in every menu both columns are read from file A's saved mode's copy: the files agree there, however they
        // were saved
        for m in [&own, &other] {
            let r = row_of(&app, m);
            assert_eq!(r.2[0].key, saved_copy.key, "{m}: the copy of the mode file A was saved in");
            assert!(!app.row_differs(&cols, &r.2[0]), "{m}: the columns agree on {}", r.2[0].name);
        }
        // neither the setting itself nor the other menu's mode's copy is a row there: file B's live record, other
        // than file A's, is not what the columns read
        assert!(!app.compare_rows(Some(&other), &BarKey::All, "").iter().any(|r| r.2[0].key == iso.key || r.2[0].key == copy.key), "the setting itself and the other mode's copy are no rows there");
        // the copy the columns read changed in file B: they differ now, in every menu
        other_value(&app, &mut b, &saved_copy);
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        for m in [&own, &other] {
            assert!(app.row_differs(&cols, &row_of(&app, m).2[0]), "{m}: the columns differ on it now");
        }
        // the window draws that menu's rows so: the copy's row, in both columns
        (app.mode, app.cols, app.matrix_only_diff) = (Mode::Compare, cols, true);
        app.set_menu(&other);
        let mut w = Window::new();
        let _ = w.settle(&mut app);
        assert!(app.matrix_rows().iter().any(|r| r.2[0].key == saved_copy.key));
        done(&dir, &user);
    }

    /// The "Editing:" row offers the live settings and the memory sets of the menu shown, outside Expert mode: Movie's
    /// memories in the Movie menu, not the dial's; the set edited stays offered in another menu; Expert mode and a
    /// definition without menus as before.
    #[test]
    fn the_menus_memory_sets_are_offered_outside_expert() {
        let (mut app, dir, user) = sample_app("e2_sets", Some(stub_menus));
        assert!(!app.prefs.expert);
        let movie: Vec<usize> = (1..app.n_sections()).filter(|&s| app.schema.camera.memory_mode(s) == Some("Movie")).collect();
        assert!(!movie.is_empty());
        app.set_menu("Movie");
        assert_eq!(app.editing_sets(), [vec![0], movie.clone()].concat());
        let mut w = Window::new();
        let (_, said) = w.settle(&mut app);
        for &s in &movie {
            assert_eq!(buttons(&said, &app.schema.camera.target_name(s)).len(), 1, "{}: {said:?}", app.schema.camera.target_name(s));
        }
        for s in app.dial_sets() {
            assert!(buttons(&said, &app.schema.camera.target_name(s)).is_empty(), "not in the Movie menu: {}", app.schema.camera.target_name(s));
        }
        let name = app.schema.camera.target_name(movie[0]);
        let _ = w.click(&mut app, &said, Role::Button, &name);
        assert_eq!((app.target, app.menu_shown().as_deref()), (movie[0], Some("Movie")));
        // another menu while a Movie memory is edited: its sets, and the one edited
        app.set_menu("Still");
        let offered = app.editing_sets();
        assert!(offered.contains(&movie[0]) && app.menu_sets(Some("Still")).iter().all(|s| offered.contains(s)), "{offered:?}");
        // Expert mode: the live settings and the dial's memories as buttons, the others in their list, as before
        app.prefs.expert = true;
        assert_eq!(app.editing_sets(), [vec![0], app.dial_sets()].concat());
        done(&dir, &user);
        let (app, dir, user) = sample_app("e2_sets_none", None);
        assert_eq!(app.editing_sets(), [vec![0], app.dial_sets()].concat(), "without menus as before");
        done(&dir, &user);
    }

    /// The Main page shows the tiles of the menu shown, where the definition ties a tile set to it, without its own
    /// buttons to pick a set; without menus, its buttons as before.
    #[test]
    fn main_shows_the_tiles_of_the_menu_shown() {
        let (mut app, dir, user) = sample_app("e2_main", Some(stub_menus));
        let sets = app.schema.camera.main_tiles.clone().unwrap().0;
        app.view = View::Main;
        let mut w = Window::new();
        for m in app.menus().to_vec() {
            app.set_menu(&m.name);
            let at = sets.iter().position(|s| Some(&s.name) == m.main_tiles.as_ref()).unwrap();
            assert_eq!(app.main_tile_set(), (at, false));
            let (_, said) = w.settle(&mut app);
            assert!(buttons(&said, &sets[0].name).is_empty(), "{}: no buttons of the Main page's own: {said:?}", m.name);
            // a tile only this set has
            let only = sets[at].tiles.iter().map(|t| t.caption.clone()).find(|c| sets.iter().enumerate().all(|(i, s)| i == at || s.tiles.iter().all(|t| t.caption != *c)));
            if let Some(c) = only {
                assert!(said.iter().any(|(_, r, l, _)| *r == Role::Button && l.starts_with(&format!("{c}: "))), "{}: {c}: {said:?}", m.name);
            }
        }
        done(&dir, &user);
        let (mut app, dir, user) = sample_app("e2_main_none", Some(strip_menus));
        app.view = View::Main;
        assert_eq!(app.main_tile_set(), (0, true));
        let (_, said) = Window::new().settle(&mut app);
        assert_eq!(buttons(&said, &sets[0].name).len(), 1, "without menus, the Main page's own buttons");
        done(&dir, &user);
    }

    /// Where a menu titles a row as the camera draws it, the detail panel names the setting in full.
    #[test]
    fn the_detail_panel_names_the_setting_in_full() {
        let (mut app, dir, user) = sample_app("e2_detail", Some(stub_menus));
        let (_, _, other, copy) = iso_and_its_copy(&app);
        app.set_menu(&other);
        // the record that menu's ISO row shows (a jump to the setting itself opens the file's mode's menu)
        app.go_to(&copy);
        assert_eq!(app.menu_shown(), Some(other));
        let title = app.item.clone().unwrap();
        assert!(title != copy.name, "the row titled as the camera draws it: {title}");
        let (drawn, _) = Window::new().settle(&mut app);
        assert!(drawn.contains(&title) && drawn.contains(&copy.name), "{title} and {} in {drawn:?}", copy.name);
        done(&dir, &user);
    }

    /// Compare's Open in Edit opens the setting in the menu Compare shows, and ← Back to Compare comes back to its row;
    /// a search's result opens the menu that shows it.
    #[test]
    fn jumps_open_the_menu_that_shows_the_setting() {
        let (mut app, dir, user) = sample_app("e2_jumps", Some(stub_menus));
        let (iso, _, other, copy) = iso_and_its_copy(&app);
        (app.mode, app.cols, app.matrix_only_diff) = (Mode::Compare, vec![Col::a(0), Col::a(1)], false);
        app.set_menu(&other);
        // the Compare row, bound under the design of 2026-11-24 to the copy of the mode the sample was saved in
        // (Stills), whichever menu is shown - where the `other` menu's own Edit row shows its own mode's copy
        let row = app.compare_rows(Some(&other), &BarKey::All, "").iter()
            .find(|r| r.2.iter().any(|s| s.key == iso.key || s.copy_of.as_deref() == Some(iso.key.as_str())))
            .cloned().unwrap();
        let bound = row.2[0].clone();
        assert_ne!(bound.key, copy.key, "the file's saved mode's copy, not the menu's own");
        app.open_in_edit_from_compare(&bound, 0);
        assert!(app.mode == Mode::Edit);
        assert_eq!((app.menu_shown().as_deref(), app.item_key.as_deref()), (Some(other.as_str()), Some(copy.key.as_str())));
        assert_eq!(app.from_compare.as_ref().map(|f| f.row.clone()), Some((row.0.clone(), bound.key.clone())));
        let mut w = Window::new();
        let _ = w.settle(&mut app);
        assert!(app.from_compare.is_some(), "Edit shows the setting it was given");
        app.back_to_compare();
        let _ = w.settle(&mut app);
        let at = app.compare_rows(Some(&other), &BarKey::All, "").iter().position(|r| r.2[0].key == bound.key);
        assert!(app.mode == Mode::Compare && app.diff_cursor == at, "back on its row");
        // the search: a setting only Movie mode's menus list, from Still's, opens the menu of the file's mode or the
        // first that lists it
        app.mode = Mode::Edit;
        app.set_menu("Still");
        let tc = app.schema.settings.iter().filter(|s| s.group == "TC/UB" && s.placed() && s.area == "global" && !s.expert)
            .find(|s| app.search_hits_in(0, Some("Still"), &s.name, None).iter().filter(|(h, _)| h.name == s.name).count() == 1).unwrap().clone();
        let to = app.search_hits_in(0, Some("Still"), &tc.name, None).into_iter().find(|(h, _)| h.key == tc.key).and_then(|(_, m)| m).unwrap();
        assert_ne!(to, "Still");
        (app.search, app.view) = (tc.name.clone(), View::Search);
        let (_, said) = w.settle(&mut app);
        // (egui tells a screen reader its link as the label it lays out)
        let _ = w.click(&mut app, &said, Role::Label, &tc.name);
        assert_eq!(app.menu_shown(), Some(to));
        assert!(app.search.is_empty() && matches!(app.view, View::Tab(_)));
        done(&dir, &user);
    }

    /// The search page ("Search (c)"): the hits grouped by their places - each place's words drawn once as its
    /// group's heading, its rows under it, no Where column of repeated words - and the scope switch of two state
    /// labels, "All tabs" (the default) and "This tab", which restricts the hits to the entry the window showed
    /// before the search (the tab the search overlays); a page that is no tab leaves the scope without its entry,
    /// and the search falls back to every tab.
    #[test]
    fn the_search_groups_its_hits_and_scopes_to_the_tab_shown() {
        let (mut app, dir, user) = sample_app("e2_search_groups", Some(stub_menus));
        let mut w = Window::new();
        // the entry shown while the search opens: the one "This tab" means
        app.view = View::Tab("Shooting".into());
        let _ = w.settle(&mut app);
        assert_eq!(app.prefs.search_tab.as_deref(), Some("Shooting"), "the entry shown is kept for the scope");
        (app.search, app.view) = ("audio".into(), View::Search);
        let (drawn, said) = w.settle(&mut app);
        // the switch: both states drawn, the current one marked
        assert_eq!(buttons(&said, "All tabs"), vec![Some(Toggled::True)]);
        assert_eq!(buttons(&said, "This tab"), vec![Some(Toggled::False)]);
        // the grouping: each place's words one heading drawn once, its rows under it, no Where column
        assert!(!drawn.iter().any(|t| t == "Where"), "the Where column is gone");
        let groups = app.search_groups_in(0, app.menu_shown().as_deref(), "audio", None);
        assert!(groups.len() > 1 && groups.iter().any(|(_, h)| h.len() > 1), "the case: several places, one of several hits");
        let mut last = 0;
        for (at, hits) in &groups {
            assert_eq!(drawn.iter().filter(|t| *t == at).count(), 1, "{at}: the place's words drawn once, as its group's heading");
            let head = drawn.iter().position(|t| t == at).unwrap();
            assert!(head >= last, "{at}: the groups in the hits' order");
            let first = hits.first().map(|(s, _)| s.name.as_str());
            let at_row = drawn.iter().position(|t| Some(t.as_str()) == first).unwrap_or_else(|| panic!("{at}: its first hit drawn"));
            assert!(at_row > head, "{at}: its rows under their heading");
            last = head;
        }
        // "This tab": the Shooting entry's hits alone
        let (_, said) = w.click(&mut app, &said, Role::Button, "This tab");
        assert!(!app.prefs.search_all_tabs, "the switch is kept in the preferences");
        assert_eq!(app.search_scope_tab(), Some("Shooting"));
        assert_eq!(buttons(&said, "This tab"), vec![Some(Toggled::True)]);
        let (scoped, _) = w.settle(&mut app);
        let want = app.search_hits_in(0, app.menu_shown().as_deref(), "audio", Some("Shooting"));
        let all = app.search_hits_in(0, app.menu_shown().as_deref(), "audio", None);
        assert!(!want.is_empty() && want.len() < all.len(), "the case: the scope leaves hits out");
        for (s, _) in &want {
            assert!(scoped.iter().any(|t| t == &s.name), "{}: a scoped hit drawn", s.name);
        }
        for (s, _) in all.iter().filter(|(s, _)| !want.iter().any(|(w, _)| w.key == s.key)) {
            assert!(!scoped.iter().any(|t| t == &s.name), "{}: a hit of another entry is not drawn", s.name);
        }
        // and back to "All tabs"
        let _ = w.click(&mut app, &said, Role::Button, "All tabs");
        assert!(app.prefs.search_all_tabs);
        // a page that is no tab leaves the scope without its entry: every tab, as "All tabs"
        app.view = View::Main;
        let _ = w.settle(&mut app);
        assert_eq!(app.prefs.search_tab, None, "another page clears the entry kept for the scope");
        app.prefs.search_all_tabs = false;
        app.view = View::Search;
        assert_eq!(app.search_scope_tab(), None, "no tab shown: the search falls back to every tab");
        done(&dir, &user);
    }

    /// Up and Down, while the arrow keys move in the Menu, step through its own entries: Main, My Menu, every tab,
    /// Other and what the menus do not hold, with menus or without; in Compare All settings first, the arrows with Alt
    /// left to the differences.
    #[test]
    fn up_and_down_step_through_the_bars_own_entries() {
        for (tag, stub) in [("e2_keys", None), ("e2_keys_menus", Some(stub_menus as fn(&mut serde_json::Value)))] {
            let (mut app, dir, user) = sample_app(tag, stub);
            let menu = app.menu_shown();
            let keys = app.bar_keys(false, 0, menu.as_deref(), "", false);
            let off = BarKey::Tab(app.schema.camera.text.off_menu_name().to_string());
            assert!(keys[0] == BarKey::Main && keys[1] == BarKey::MyMenu && keys.last() == Some(&off), "{tag}: {keys:?}");
            let entry = |app: &App| match &app.view {
                View::Main => BarKey::Main,
                View::MyMenu => BarKey::MyMenu,
                View::Tab(t) => BarKey::Tab(t.clone()),
                _ => BarKey::All,
            };
            (app.view, app.focus) = (View::Main, Focus::Tabs);
            let mut w = Window::new();
            let _ = w.settle(&mut app);
            for k in &keys[1..] {
                w.key(&mut app, egui::Key::ArrowDown, false);
                assert_eq!(entry(&app), *k, "{tag}");
            }
            w.key(&mut app, egui::Key::ArrowDown, false);
            assert_eq!(entry(&app), off, "{tag}: the last stays");
            for k in keys[..keys.len() - 1].iter().rev() {
                w.key(&mut app, egui::Key::ArrowUp, false);
                assert_eq!(entry(&app), *k, "{tag}");
            }
            assert!(app.focus == Focus::Tabs);
            // Compare: a click on an entry, then the arrows
            (app.mode, app.cols) = (Mode::Compare, vec![Col::a(0), Col::a(1)]);
            let (_, said) = w.settle(&mut app);
            let ckeys = app.bar_keys(true, 0, menu.as_deref(), "", false);
            let all = format!("{ALL_SETTINGS}  ({})", app.compare_rows(menu.as_deref(), &BarKey::All, "").len());
            let _ = w.click(&mut app, &said, Role::Button, &all);
            assert!(app.compare_key() == BarKey::All && app.focus == Focus::Tabs);
            w.key(&mut app, egui::Key::ArrowDown, false);
            assert_eq!(app.compare_key(), ckeys[1], "{tag}");
            w.key(&mut app, egui::Key::ArrowDown, true);
            assert_eq!(app.compare_key(), ckeys[1], "{tag}: Alt+Down is the next difference");
            w.key(&mut app, egui::Key::ArrowUp, false);
            assert_eq!(app.compare_key(), BarKey::All, "{tag}");
            done(&dir, &user);
        }
    }

    #[test]
    fn shooting_mode_custom_hold_matrix_and_polarity() {
        let (app, dir, user) = sample_app("mv_custom_hold", None);
        let groups = app.tab_groups("Shooting");
        let (_, family, rows) = groups.iter().find(|(n, _, _)| n == "Shooting Mode").expect("Shooting Mode group");
        assert!(!family);
        let lines = app.view_lines(rows);
        let start = lines.iter().position(|l| matches!(l, Line::Heading { label, .. } if label == "Reg. Custom Shoot Set"))
            .expect("Reg. Custom Shoot Set heading");
        let def_names: Vec<String> = rows.iter().map(|r| app.def_of(&r[0]).name.clone()).collect();
        let (_, matrix) = custom_hold_matrix(&lines, rows, &def_names, start).expect("3-hold custom matrix");
        assert_eq!(matrix.holds, vec!["Recall Custom hold 1", "Recall Custom hold 2", "Recall Custom hold 3"]);
        assert_eq!(matrix.rows.len(), 13, "all 13 custom hold parameters paired across 3 holds");
        assert!(matrix.rows.iter().all(|r| r.name != "Continuous speed (remembered)"),
            "auxiliary Continuous speed (remembered) is omitted from clean matrix");
        assert_eq!(hold_short_titles(&matrix.holds), vec!["Hold 1", "Hold 2", "Hold 3"]);
        for mr in &matrix.rows {
            for cell in &mr.cells {
                let c = cell.as_ref().expect("every hold has every param");
                let reg = &rows[c.reg_idx][0];
                assert_eq!(registered_pair(reg), Some((0, 1)), "inverted polarity (0 = Registered, 1 = Not registered) for {}", reg.key);
                assert!(c.val_idx.is_some(), "paired value row present for {}", mr.name);
            }
        }
        let mem_s = app.schema.settings.iter().find(|s| s.group == "Shooting Mode" && s.row == ["Camera Set. Memory"] && !s.in_sets).unwrap();
        assert!(app.is_internal_mode_row(mem_s, 0));
        assert!(!app.is_internal_mode_row(mem_s, 1));
        for s in app.schema.settings.iter().filter(|s| s.group == "Shooting Mode" && s.row == ["Shoot Mode"] && s.in_sets) {
            assert!(app.is_internal_mode_row(s, 0));
            assert!(app.is_internal_mode_row(s, 1));
        }
        done(&dir, &user);
    }

    #[test]
    fn flat_list_can_always_switch_back_to_as_on_the_camera() {
        let (mut app, dir, user) = sample_app("mv_flat_back", None);
        // Select a setting in the first tab so `item_key` points outside the family tab.
        let first_tab = app.menu_tabs()[0].clone();
        let (g0, _, rows0) = app.tab_groups(&first_tab).into_iter().find(|(_, fam, _)| !*fam).unwrap();
        let s0 = rows0[0][0].clone();
        app.select(Some(View::Tab(first_tab)), Some(g0), Some((&s0.name, &s0.key)));

        // Locate a tab with a standalone family table in Flat list mode.
        app.prefs.flat_list = true;
        let (fam_tab, fam_title, expected_home) = app.menu_tabs().into_iter().find_map(|t| {
            let (title, _, _) = app.tab_groups(&t).into_iter().find(|(_, fam, _)| *fam)?;
            let f = app.schema.camera.families.iter().find(|f| !f.prefix.is_empty() && f.title == title)?;
            let home = app.family_home(&f.prefix, app.schema.settings.iter())?.to_string();
            Some((t, title, home))
        }).expect("standalone family table in flat list");

        // 1. Standalone family table screen in Flat list offers "As on the camera" and lands on its home group.
        app.view = View::Tab(fam_tab.clone());
        app.group = Some(fam_title.clone());
        let mut w = Window::new();
        let (_, said) = w.settle(&mut app);
        assert_eq!(buttons(&said, "As on the camera").len(), 1, "family table offers layout switch: {said:?}");
        assert_eq!(buttons(&said, "Flat list").len(), 1);
        let _ = w.click(&mut app, &said, Role::Button, "As on the camera");
        assert!(!app.prefs.flat_list, "clicked back to As on the camera from standalone family table");
        assert_eq!(app.view, View::Tab(fam_tab.clone()));
        assert_eq!(app.group.as_deref(), Some(expected_home.as_str()));

        // 2. Empty tab (`groups.is_empty()`) still renders the layout switch so user can exit Flat list.
        app.prefs.flat_list = true;
        app.only_changed = true;
        let (_, said) = w.settle(&mut app);
        assert_eq!(buttons(&said, "As on the camera").len(), 1, "empty tab offers layout switch: {said:?}");
        let _ = w.click(&mut app, &said, Role::Button, "As on the camera");
        assert!(!app.prefs.flat_list, "clicked back to As on the camera from empty tab");
        app.only_changed = false;

        // 3. Drilled-in FamilyTable sub-view exposes the layout switch and can toggle back to Flat list.
        app.group = Some(expected_home.clone());
        app.sub_view = Some(GroupSubView::FamilyTable {
            tab: fam_tab.clone(),
            group: expected_home.clone(),
            family_title: fam_title,
        });
        let (_, said) = w.settle(&mut app);
        assert_eq!(buttons(&said, "As on the camera").len(), 1);
        assert_eq!(buttons(&said, "Flat list").len(), 1);
        let _ = w.click(&mut app, &said, Role::Button, "Flat list");
        assert!(app.prefs.flat_list, "drilled-in family table can switch to Flat list");

        // 4. Narrow viewport wraps the switch below the header cleanly so "As on the camera" never clips.
        app.group = Some(expected_home);
        let run_narrow = |w: &mut Window, app: &mut App, events: Vec<egui::Event>| -> Said {
            let frame = &mut w.frame;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(640.0, 600.0))),
                events,
                ..Default::default()
            };
            let out = w.ctx.run(input, |ctx| app.update(ctx, frame));
            out.platform_output.accesskit_update
                .map(|t| t.nodes.iter().filter_map(|(id, n)| n.label().or(n.value()).map(|l| (*id, n.role(), l.to_string(), n.toggled()))).collect())
                .unwrap_or_default()
        };
        let _ = run_narrow(&mut w, &mut app, vec![]);
        let said_narrow = run_narrow(&mut w, &mut app, vec![]);
        let hits: Vec<NodeId> = said_narrow.iter()
            .filter(|(_, r, l, _)| *r == Role::Button && l == "As on the camera")
            .map(|(id, ..)| *id)
            .collect();
        assert_eq!(hits.len(), 1, "narrow viewport still exposes As on the camera: {said_narrow:?}");
        let _ = run_narrow(&mut w, &mut app, vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target: hits[0], data: None })]);
        let _ = run_narrow(&mut w, &mut app, vec![]);
        assert!(!app.prefs.flat_list, "narrow viewport button switches back to As on the camera");

        done(&dir, &user);
    }

    #[test]
    fn hybrid_right_pane_edits_profile_and_look_parameters_inline() {
        let (mut app, dir, user) = sample_app("mv_hybrid", None);
        let tab = "Exposure/Color";
        let group = "Color/Tone";
        let rows = app.tab_groups(tab).into_iter().find(|(n, _, _)| n == group).unwrap().2;
        let pp = rows.iter().find(|r| r[0].key == "global:0x0053").unwrap()[0].clone();
        app.select(Some(View::Tab(tab.into())), Some(group.into()), Some((&pp.name, &pp.key)));

        let mut w = Window::new();
        let run_sized = |w: &mut Window, app: &mut App, events: Vec<egui::Event>| -> (Vec<String>, Said, Option<egui::Rect>) {
            let frame = &mut w.frame;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0))),
                events,
                ..Default::default()
            };
            let out = w.ctx.run(input, |ctx| app.update(ctx, frame));
            let mut expand_rect = None;
            let said: Said = out.platform_output.accesskit_update
                .map(|t| t.nodes.iter().filter_map(|(id, n)| {
                    let lbl = n.label().or(n.value())?;
                    if n.role() == Role::Button && lbl == "Expand ⤢" {
                        expand_rect = n.bounds().map(|b| egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32)));
                    }
                    Some((*id, n.role(), lbl.to_string(), n.toggled()))
                }).collect())
                .unwrap_or_default();
            (texts(&out.shapes), said, expand_rect)
        };
        let _ = run_sized(&mut w, &mut app, vec![]);
        let (drawn, said, expand_before) = run_sized(&mut w, &mut app, vec![]);
        assert!(drawn.iter().any(|t| t == "Parameters:"), "hybrid inspector shows Parameters bar: {drawn:?}");
        assert!(drawn.iter().any(|t| t == "Black Level"), "hybrid inspector renders PP parameters inline at rest: {drawn:?}");
        assert_eq!(buttons(&said, "Expand ⤢").len(), 1);
        assert_eq!(buttons(&said, "Compare all").len(), 1);

        // Dragging the resizable divider bar between the top and bottom inspector sections moves the split cleanly.
        let r0 = expand_before.expect("Expand button bounds");
        let bar_pos = egui::pos2(r0.center().x, r0.top() - 6.0);
        let drag_to = egui::pos2(bar_pos.x, bar_pos.y + 60.0);
        let _ = run_sized(&mut w, &mut app, vec![
            egui::Event::PointerMoved(bar_pos),
            egui::Event::PointerButton { pos: bar_pos, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE },
        ]);
        let _ = run_sized(&mut w, &mut app, vec![egui::Event::PointerMoved(drag_to)]);
        let _ = run_sized(&mut w, &mut app, vec![
            egui::Event::PointerButton { pos: drag_to, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE },
        ]);
        let (_, _, expand_after) = run_sized(&mut w, &mut app, vec![]);
        let r1 = expand_after.expect("Expand button bounds after resize");
        assert!(r1.top() > r0.top() + 20.0, "dragging split bar downward increases top pane height: before={}, after={}", r0.top(), r1.top());

        // Clicking Expand opens the center OptionPage sub-view.
        let (_, said) = w.settle(&mut app);
        let _ = w.click(&mut app, &said, Role::Button, "Expand ⤢");
        assert!(matches!(app.sub_view, Some(GroupSubView::OptionPage { ref owner_key, .. }) if owner_key == "global:0x0053"));

        // Selecting Creative Look shows all 8 parameter labels in full without truncation.
        app.sub_view = None;
        let cl = rows.iter().find(|r| r[0].key == "global:0x0371").unwrap()[0].clone();
        app.select(None, Some(group.into()), Some((&cl.name, &cl.key)));
        let _ = run_sized(&mut w, &mut app, vec![]);
        let (drawn_cl, said_cl, _) = run_sized(&mut w, &mut app, vec![]);
        for full_label in ["Clarity", "Contrast", "Fade", "Highlights", "Saturation", "Shadows", "Sharpness", "Sharpness Range"] {
            assert!(drawn_cl.iter().any(|t| t == full_label), "Creative Look label '{full_label}' must appear in full without truncation: {drawn_cl:?}");
        }
        assert!(!drawn_cl.iter().any(|t| (t.contains('…') || t.ends_with("...")) && t != "Open…" && t != "Save As…"), "no truncated inline labels at 1200x800: {drawn_cl:?}");
        assert_eq!(buttons(&said_cl, "Expand ⤢").len(), 1);
        assert_eq!(buttons(&said_cl, "Compare all").len(), 1);

        done(&dir, &user);
    }
}

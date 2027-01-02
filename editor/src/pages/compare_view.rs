//! Compare's view: the matrix of columns, its picker, the change map beside it, and the record map of every record.

use crate::*;
use egui_extras::{Column, TableBuilder};

/// The narrowest a text column of the record map may be dragged: a sliver that still shows its grip and a little text
/// (with an ellipsis). The settings matrix keeps its own floors (its name column and its copy-arrow gap column).
const TEXT_MIN: f32 = 24.0;

/// One navigable stop in the Compare matrix's vertical outline: a tab heading, a group heading, a sub-section heading, or a shown row.
#[derive(Clone, Debug, PartialEq, Eq)]
enum CmpStop {
    Tab(String),
    Group(String, String),
    SubGroup(String, String, String),
    Row(usize),
}

impl CmpStop {
    fn head_key(&self) -> Option<(String, String)> {
        match self {
            CmpStop::Tab(t) => Some((t.clone(), String::new())),
            CmpStop::Group(t, g) => Some((t.clone(), g.clone())),
            CmpStop::SubGroup(t, g, sub) => Some((t.clone(), format!("{g}\0{sub}"))),
            CmpStop::Row(_) => None,
        }
    }
}

impl App {
    pub(crate) fn copy_all_tip(&self) -> String {
        let modes = self.schema.camera.mode_names();
        let modes_part = if modes.is_empty() { String::new() } else { format!(" ({})", modes.join(", ")) };
        let mm_part = if self.has_mymenu_page() {
            format!(" and whole {}", self.schema.camera.text.my_menu_name())
        } else {
            String::new()
        };
        format!("Copy every setting across all menus{modes_part}{mm_part}")
    }
    fn unpinned_live_menu_idx(&self) -> Option<usize> {
        let menus = self.menus();
        if menus.len() < 2 {
            return None;
        }
        self.compare_menu()
            .as_deref()
            .and_then(|name| self.mode_index(name))
            .or(Some(0))
    }

    fn open_compare_sources(&self) -> Vec<Src> {
        let mut out = Vec::new();
        if self.base.is_some() { out.push(Src::Base); }
        if self.doc.is_some() { out.push(Src::A); }
        if self.compare.is_some() { out.push(Src::B); }
        out
    }

    fn src_order_rank(src: Src) -> usize {
        match src {
            Src::Base => 0,
            Src::A => 1,
            Src::B => 2,
        }
    }

    fn available_cmp_scopes(&self) -> Vec<(CmpScope, &'static str, Vec<Src>)> {
        let has_base = self.base.is_some();
        let has_a = self.doc.is_some();
        let has_b = self.compare.is_some();
        let mut out = Vec::new();
        if has_a { out.push((CmpScope::A, "A", vec![Src::A])); }
        if has_b { out.push((CmpScope::B, "B", vec![Src::B])); }
        if has_a && has_b { out.push((CmpScope::AB, "A ↔ B", vec![Src::A, Src::B])); }
        if has_base && has_a { out.push((CmpScope::BaseA, "Base ↔ A", vec![Src::Base, Src::A])); }
        if has_base && has_b { out.push((CmpScope::BaseB, "Base ↔ B", vec![Src::Base, Src::B])); }
        if has_base && has_a && has_b { out.push((CmpScope::BaseAB, "Base ↔ A ↔ B", vec![Src::Base, Src::A, Src::B])); }
        out
    }

    fn effective_cmp_scope(&self) -> (CmpScope, Vec<Src>) {
        let open = self.open_compare_sources();
        if open.len() <= 1 {
            return (CmpScope::Auto, open);
        }
        let scopes = self.available_cmp_scopes();
        if let Some((sc, _, srcs)) = scopes.iter().find(|(sc, _, _)| *sc == self.cmp_mem.cmp_scope) {
            return (*sc, srcs.clone());
        }
        for want in [CmpScope::BaseAB, CmpScope::AB, CmpScope::BaseA, CmpScope::BaseB] {
            if let Some((sc, _, srcs)) = scopes.iter().find(|(sc, _, _)| *sc == want) {
                return (*sc, srcs.clone());
            }
        }
        (CmpScope::Auto, open)
    }

    fn canonical_slot_order(&self, all_secs: &[usize], per_mode_live: bool) -> Vec<(usize, Option<usize>)> {
        let (standalone_live, groups) = self.schema.camera.compare_mode_groups(all_secs, self.menus(), per_mode_live);
        let mut out = Vec::new();
        if standalone_live && all_secs.contains(&0) {
            out.push((0, None));
        }
        for g in groups {
            if let Some((mi, _)) = g.live_menu {
                out.push((0, Some(mi)));
            }
            for (sec, _) in g.sections {
                out.push((sec, None));
            }
        }
        out
    }

    fn order_compare_cols(
        &self,
        raw: Vec<Col>,
        all_secs: &[usize],
        per_mode_live: bool,
        pair_by_slot: bool,
    ) -> Vec<Col> {
        let open = self.open_compare_sources();
        let has_mode_live = raw.iter().any(|c| c.section == 0 && c.mode.is_some());
        let def_umi = self.unpinned_live_menu_idx();
        let has_cross_mode_mem = def_umi.is_some_and(|umi| {
            let def_name = self.menus().get(umi).map(|m| m.name.as_str());
            raw.iter().any(|c| c.section > 0 && self.col_effective_menu(*c).is_some_and(|m| Some(m) != def_name))
        });
        let unpinned_mi = if has_mode_live || has_cross_mode_mem { def_umi } else { None };
        let mut cols: Vec<Col> = Vec::new();
        for mut c in raw {
            if !open.contains(&c.src) || c.section >= self.n_sections_for(c.src) || !self.src_has_section(c.src, c.section) {
                continue;
            }
            if c.section == 0 && c.mode.is_none() {
                if let Some(umi) = unpinned_mi {
                    c.mode = Some(umi);
                }
            }
            if !cols.contains(&c) {
                cols.push(c);
            }
        }
        let order = self.canonical_slot_order(all_secs, per_mode_live);
        let slot_rank = |c: Col| -> usize {
            order
                .iter()
                .position(|&(s, m)| s == c.section && m == c.mode)
                .unwrap_or_else(|| {
                    order
                        .iter()
                        .position(|&(s, _)| s == c.section)
                        .unwrap_or(order.len() + c.section)
                })
        };
        if pair_by_slot {
            cols.sort_by_key(|&c| (slot_rank(c), Self::src_order_rank(c.src)));
        } else {
            cols.sort_by_key(|&c| (Self::src_order_rank(c.src), slot_rank(c)));
        }
        cols.truncate(64);
        cols
    }

    fn expand_slots_for_sources(
        &self,
        sources: &[Src],
        slots: &[(usize, Option<usize>)],
        all_secs: &[usize],
        per_mode_live: bool,
    ) -> Vec<Col> {
        let mut raw = Vec::new();
        for &src in sources {
            let max_sec = self.n_sections_for(src);
            for &(sec, mode) in slots {
                if sec < max_sec && self.src_has_section(src, sec) {
                    raw.push(Col::with_mode(src, sec, mode));
                }
            }
        }
        self.order_compare_cols(raw, all_secs, per_mode_live, self.cmp_mem.cmp_pair_by_slot)
    }

    fn col_to_saved(&self, c: Col) -> SavedCompareCol {
        let src = match c.src {
            Src::A => "a",
            Src::B => "b",
            Src::Base => "base",
        };
        SavedCompareCol {
            src: src.to_string(),
            section: c.section,
            mode: self.col_mode_name(c).map(str::to_string),
        }
    }

    fn resolve_saved_preset(&self, p: &SavedComparePreset) -> Vec<Col> {
        let mut out = Vec::new();
        for sc in &p.cols {
            let src = match sc.src.as_str() {
                "a" => Src::A,
                "b" => Src::B,
                "base" => Src::Base,
                _ => continue,
            };
            if self.set_for(src).is_none() || sc.section >= self.n_sections_for(src) || !self.src_has_section(src, sc.section) {
                continue;
            }
            let mode = match sc.mode.as_deref() {
                None => None,
                Some(name) => match self.mode_index(name) {
                    Some(mi) => Some(mi),
                    None => continue,
                },
            };
            let c = Col::with_mode(src, sc.section, mode);
            if !out.contains(&c) {
                out.push(c);
            }
        }
        out
    }

    fn all_modes_and_memories_cols(&self, all_secs: &[usize], sources: &[Src]) -> Vec<Col> {
        let per_mode_live = !self.cmp_mem.compare_records;
        let slots = self.canonical_slot_order(all_secs, per_mode_live);
        self.expand_slots_for_sources(sources, &slots, all_secs, per_mode_live)
    }

    fn apply_compare_cols(&mut self, next: Vec<Col>) {
        self.cols = next;
        self.cmp_mem.diff_cursor = None;
        self.cmp_mem.cmp_head = None;
        if !self.any_mode_col(&self.cols) && !self.cols.is_empty() {
            let mut uniq: Option<String> = None;
            let mut all_scoped = true;
            for c in &self.cols {
                match self.col_effective_menu(*c) {
                    Some(m) => {
                        if let Some(ref prev) = uniq {
                            if prev != m {
                                all_scoped = false;
                                break;
                            }
                        } else {
                            uniq = Some(m.to_string());
                        }
                    }
                    None => {
                        all_scoped = false;
                        break;
                    }
                }
            }
            if all_scoped {
                if let Some(m) = uniq {
                    if self.menu_shown().as_deref() != Some(m.as_str()) {
                        self.set_menu(&m);
                    }
                }
            }
        }
    }

    fn apply_slot_toggle(
        &mut self,
        sources: &[Src],
        slots: &[(usize, Option<usize>)],
        all_secs: &[usize],
        per_mode_live: bool,
        solo: bool,
        multi_file_op: bool,
    ) {
        let has_mode = slots.iter().any(|&(sec, m)| sec == 0 && m.is_some());
        let def_umi = self.unpinned_live_menu_idx();
        let has_cross_mode_mem = def_umi.is_some_and(|umi| {
            let def_name = self.menus().get(umi).map(|m| m.name.as_str());
            slots.iter().any(|&(sec, m)| sec > 0 && self.col_effective_menu(Col::with_mode(sources[0], sec, m)).is_some_and(|em| Some(em) != def_name))
        });
        let unpinned_mi = if has_mode || has_cross_mode_mem { def_umi } else { None };
        let matches_slot = |col: Col, sec: usize, mode: Option<usize>| -> bool {
            if col.section == sec && col.mode == mode {
                return true;
            }
            sec == 0 && col.section == 0 && col.mode.is_none() && unpinned_mi == mode && mode.is_some()
        };
        let mut target_cols: Vec<Col> = Vec::new();
        for &src in sources {
            let max_sec = self.n_sections_for(src);
            for &(sec, mode) in slots {
                if sec < max_sec && self.src_has_section(src, sec) {
                    target_cols.push(Col::with_mode(src, sec, mode));
                }
            }
        }
        if target_cols.is_empty() {
            return;
        }
        if solo {
            let next = if multi_file_op {
                self.order_compare_cols(target_cols, all_secs, per_mode_live, self.cmp_mem.cmp_pair_by_slot)
            } else {
                target_cols
            };
            self.apply_compare_cols(next);
            return;
        }
        let all_on = target_cols.iter().all(|t| self.cols.iter().any(|&c| c.src == t.src && matches_slot(c, t.section, t.mode)));
        if all_on {
            let next: Vec<Col> = self
                .cols
                .iter()
                .copied()
                .filter(|&c| !target_cols.iter().any(|t| c.src == t.src && matches_slot(c, t.section, t.mode)))
                .collect();
            self.apply_compare_cols(next);
        } else {
            let mut next = self.cols.clone();
            if let Some(umi) = unpinned_mi {
                for col in &mut next {
                    if col.section == 0 && col.mode.is_none() {
                        col.mode = Some(umi);
                    }
                }
            }
            for t in target_cols {
                if !next.contains(&t) {
                    next.push(t);
                }
            }
            if multi_file_op {
                next = self.order_compare_cols(next, all_secs, per_mode_live, self.cmp_mem.cmp_pair_by_slot);
            } else {
                let mut seen = Vec::new();
                next.retain(|col| {
                    let keep = !seen.contains(col);
                    if keep { seen.push(*col); }
                    keep
                });
            }
            self.apply_compare_cols(next);
        }
    }

    fn register_cmp_bar_slot(&self, ui: &egui::Ui, row_idx: usize, resp: &egui::Response) -> bool {
        let col_idx = {
            let mut rows = self.cmp_mem.cmp_bar_rows.borrow_mut();
            while rows.len() <= row_idx {
                rows.push(Vec::new());
            }
            let idx = rows[row_idx].len();
            rows[row_idx].push(resp.id);
            idx
        };
        if self.workspace_pane_focused(ui.ctx(), Focus::Items) && self.cmp_mem.cmp_bar_focus == Some((row_idx, col_idx)) {
            crate::window::widgets::paint_focus_ring(ui, resp);
            resp.scroll_to_me(None);
        }
        if self.cmp_mem.cmp_bar_activate.get() == Some(resp.id) {
            self.cmp_mem.cmp_bar_activate.set(None);
            return true;
        }
        false
    }

    #[allow(clippy::too_many_arguments)]
    fn picker_section_toggle(
        &mut self,
        ui: &mut egui::Ui,
        row_idx: usize,
        src: Src,
        section: usize,
        short_lbl: &str,
        open_sources: &[Src],
        all_secs: &[usize],
        per_mode_live: bool,
    ) {
        let c = Col::with_mode(src, section, None);
        let on = self.cols.contains(&c);
        let is_empty = self.section_memory_empty(src, section);
        let tip = format!("{}\nAlt-click (or Solo): show only this · Shift-click: all open files", self.col_hover(c));
        let full_short = self.schema.camera.short_name(section);
        let a11y = format!("{} {full_short}", src.letter());
        let btn_lbl = if is_empty && !on {
            RichText::new(short_lbl).color(tone::weak(ui.visuals()))
        } else {
            RichText::new(short_lbl)
        };
        let r = named(crate::window::widgets::toolbar_toggle_button(ui, on, btn_lbl, None), &a11y).on_hover_text(tip);
        let act = self.register_cmp_bar_slot(ui, row_idx, &r);
        if r.clicked() || act {
            let (alt, shift) = ui.input(|i| (i.modifiers.alt, i.modifiers.shift));
            let solo = alt || self.cmp_mem.cmp_solo;
            let targets = if shift && open_sources.len() >= 2 { open_sources } else { std::slice::from_ref(&src) };
            self.apply_slot_toggle(targets, &[(section, None)], all_secs, per_mode_live, solo, shift && open_sources.len() >= 2);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn picker_live_mode_toggle(
        &mut self,
        ui: &mut egui::Ui,
        row_idx: usize,
        src: Src,
        menu_idx: usize,
        menu_name: &str,
        unpinned_mi: Option<usize>,
        open_sources: &[Src],
        all_secs: &[usize],
        per_mode_live: bool,
    ) {
        let c = Col::with_mode(src, 0, Some(menu_idx));
        let unpinned = Col::with_mode(src, 0, None);
        let unpinned_match = unpinned_mi == Some(menu_idx);
        let on = self.cols.contains(&c) || (unpinned_match && self.cols.contains(&unpinned));
        let tip = format!("{}\nAlt-click (or Solo): show only this · Shift-click: all open files", self.col_hover(c));
        let live_short = self.schema.camera.short_name(0);
        let a11y = format!("{} {menu_name} {live_short}", src.letter());
        let r = named(crate::window::widgets::toolbar_toggle_button(ui, on, &live_short, None), &a11y).on_hover_text(tip);
        let act = self.register_cmp_bar_slot(ui, row_idx, &r);
        if r.clicked() || act {
            let (alt, shift) = ui.input(|i| (i.modifiers.alt, i.modifiers.shift));
            let solo = alt || self.cmp_mem.cmp_solo;
            let targets = if shift && open_sources.len() >= 2 { open_sources } else { std::slice::from_ref(&src) };
            self.apply_slot_toggle(targets, &[(0, Some(menu_idx))], all_secs, per_mode_live, solo, shift && open_sources.len() >= 2);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn picker_mode_group_toggle(
        &mut self,
        ui: &mut egui::Ui,
        row_idx: usize,
        prefix: &str,
        mode: &str,
        slots: &[(usize, Option<usize>)],
        sources: &[Src],
        open_sources: &[Src],
        all_secs: &[usize],
        per_mode_live: bool,
        all_row: bool,
    ) {
        let unpinned_mi = if slots.iter().any(|&(sec, m)| sec == 0 && m.is_some()) {
            self.unpinned_live_menu_idx()
        } else {
            None
        };
        let grp_on = !slots.is_empty()
            && sources.iter().all(|&src| {
                let max_sec = self.n_sections_for(src);
                let avail_slots: Vec<_> = slots.iter().copied().filter(|&(sec, _)| sec < max_sec && self.src_has_section(src, sec)).collect();
                !avail_slots.is_empty()
                    && avail_slots.iter().all(|&(sec, mode_i)| {
                        self.cols.contains(&Col::with_mode(src, sec, mode_i))
                            || (sec == 0 && mode_i.is_some() && unpinned_mi == mode_i && self.cols.contains(&Col::with_mode(src, 0, None)))
                    })
            });
        let tip = if all_row {
            format!("Toggle all {mode} columns across all open files\nAlt-click (or Solo): show only these")
        } else {
            format!("Toggle all {mode} columns for {prefix}\nAlt-click (or Solo): show only these · Shift-click: all open files")
        };
        let a11y = format!("{prefix} {mode} group");
        let r = named(crate::window::widgets::toolbar_toggle_button(ui, grp_on, RichText::new(format!("{mode}:")).small(), None), &a11y)
            .on_hover_text(tip);
        let act = self.register_cmp_bar_slot(ui, row_idx, &r);
        if r.clicked() || act {
            let (alt, shift) = ui.input(|i| (i.modifiers.alt, i.modifiers.shift));
            let solo = alt || self.cmp_mem.cmp_solo;
            let targets = if all_row || (shift && open_sources.len() >= 2) { open_sources } else { sources };
            self.apply_slot_toggle(targets, slots, all_secs, per_mode_live, solo, all_row || (shift && open_sources.len() >= 2));
        }
    }

    /// Unified column picker: optional aligned `All files:` matrix row (when 2+ files are open), clickable mode labels,
    /// per-mode Live toggles and memory sections grouped by shooting mode per open file, plus removable chips for extras.
    fn column_picker(&mut self, ui: &mut egui::Ui) {
        self.prune_cols();
        let sections = self.all_compare_sections();
        let sources = self.open_compare_sources();
        if sources.is_empty() {
            return;
        }
        let show_all_row = sources.len() >= 2;
        let live_lbl = self.schema.camera.short_name(0);
        let menus = self.menus().to_vec();
        let per_mode_live = !self.cmp_mem.compare_records;
        let src_labels: Vec<(Src, String)> = sources
            .iter()
            .map(|&src| (src, format!("{} {}:", src.letter(), self.file_name_of(src))))
            .collect();
        let max_label_cap = (ui.available_width() * 0.32).clamp(110.0, 280.0);
        let measure = |lbl: &str| {
            egui::WidgetText::from(RichText::new(lbl).strong())
                .into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body)
                .size()
                .x
        };
        let label_w = src_labels
            .iter()
            .map(|(_, lbl)| measure(lbl))
            .chain(show_all_row.then(|| measure("All files:")))
            .fold(0.0_f32, f32::max)
            .ceil()
            .min(max_label_cap);
        let row_h = ui.spacing().interact_size.y;

        let mut cur_bar_row = self.cmp_mem.cmp_bar_rows.borrow().len();
        if show_all_row {
            let row_idx = cur_bar_row;
            cur_bar_row += 1;
            let (standalone_live, groups) = self.schema.camera.compare_mode_groups(&sections, &menus, per_mode_live);
            let unpinned_mi = if standalone_live { None } else { self.unpinned_live_menu_idx() };
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(label_w, row_h),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_width(label_w);
                        ui.set_max_width(label_w);
                        ui.add(egui::Label::new(RichText::new("All files:").strong().color(tone::weak(ui.visuals()))).truncate())
                            .on_hover_text("Toggle a slot or mode across every open file");
                    },
                );
                ui.horizontal_wrapped(|ui| {
                    if standalone_live {
                        let on = sources.iter().all(|&s| self.cols.contains(&Col::with_mode(s, 0, None)));
                        let a11y = format!("All files {live_lbl}");
                        let r = named(crate::window::widgets::toolbar_toggle_button(ui, on, &live_lbl, None), &a11y)
                            .on_hover_text("Toggle Live across all open files\nAlt-click (or Solo): show only these");
                        let act = self.register_cmp_bar_slot(ui, row_idx, &r);
                        if r.clicked() || act {
                            let solo = ui.input(|i| i.modifiers.alt) || self.cmp_mem.cmp_solo;
                            self.apply_slot_toggle(&sources, &[(0, None)], &sections, per_mode_live, solo, true);
                        }
                    }
                    for g in &groups {
                        match &g.label {
                            Some(mode) => {
                                let mut grp_slots: Vec<(usize, Option<usize>)> = Vec::new();
                                if let Some((mi, _)) = &g.live_menu {
                                    grp_slots.push((0, Some(*mi)));
                                }
                                for (sec, _) in &g.sections {
                                    grp_slots.push((*sec, None));
                                }
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 3.0;
                                    ui.label(RichText::new("│").small().color(tone::weak(ui.visuals())));
                                    self.picker_mode_group_toggle(ui, row_idx, "All files", mode, &grp_slots, &sources, &sources, &sections, per_mode_live, true);
                                    if let Some((mi, m_name)) = &g.live_menu {
                                        let on = sources.iter().all(|&s| {
                                            self.cols.contains(&Col::with_mode(s, 0, Some(*mi)))
                                                || (unpinned_mi == Some(*mi) && self.cols.contains(&Col::with_mode(s, 0, None)))
                                        });
                                        let a11y = format!("All files {m_name} {live_lbl}");
                                        let r = named(crate::window::widgets::toolbar_toggle_button(ui, on, &live_lbl, None), &a11y)
                                            .on_hover_text(format!("Toggle {m_name} {live_lbl} across all open files\nAlt-click (or Solo): show only these"));
                                        let act = self.register_cmp_bar_slot(ui, row_idx, &r);
                                        if r.clicked() || act {
                                            let solo = ui.input(|i| i.modifiers.alt) || self.cmp_mem.cmp_solo;
                                            self.apply_slot_toggle(&sources, &[(0, Some(*mi))], &sections, per_mode_live, solo, true);
                                        }
                                    }
                                    for (section, slot_lbl) in &g.sections {
                                        let full_short = self.schema.camera.short_name(*section);
                                        let avail_srcs: Vec<Src> = sources.iter().copied().filter(|&s| self.src_has_section(s, *section)).collect();
                                        let on = !avail_srcs.is_empty() && avail_srcs.iter().all(|&s| self.cols.contains(&Col::with_mode(s, *section, None)));
                                        let all_empty = !avail_srcs.is_empty() && avail_srcs.iter().all(|&s| self.section_memory_empty(s, *section));
                                        let a11y = format!("All files {full_short}");
                                        let btn_lbl = if all_empty && !on {
                                            RichText::new(slot_lbl).color(tone::weak(ui.visuals()))
                                        } else {
                                            RichText::new(slot_lbl)
                                        };
                                        let mut tip = format!("Toggle {full_short} across all open files\nAlt-click (or Solo): show only these");
                                        if all_empty {
                                            tip.push_str(&format!("\n\n{}", self.empty_memory_slot_tip()));
                                        }
                                        let r = named(crate::window::widgets::toolbar_toggle_button(ui, on, btn_lbl, None), &a11y)
                                            .on_hover_text(tip);
                                        let act = self.register_cmp_bar_slot(ui, row_idx, &r);
                                        if r.clicked() || act {
                                            let solo = ui.input(|i| i.modifiers.alt) || self.cmp_mem.cmp_solo;
                                            self.apply_slot_toggle(&sources, &[(*section, None)], &sections, per_mode_live, solo, true);
                                        }
                                    }
                                });
                            }
                            None => {
                                for (section, short) in &g.sections {
                                    let full_short = self.schema.camera.short_name(*section);
                                    let on = sources.iter().filter(|&&s| self.src_has_section(s, *section)).all(|&s| self.cols.contains(&Col::with_mode(s, *section, None)));
                                    let a11y = format!("All files {full_short}");
                                    let r = named(crate::window::widgets::toolbar_toggle_button(ui, on, short, None), &a11y)
                                        .on_hover_text(format!("Toggle {full_short} across all open files\nAlt-click (or Solo): show only these"));
                                    let act = self.register_cmp_bar_slot(ui, row_idx, &r);
                                    if r.clicked() || act {
                                        let solo = ui.input(|i| i.modifiers.alt) || self.cmp_mem.cmp_solo;
                                        self.apply_slot_toggle(&sources, &[(*section, None)], &sections, per_mode_live, solo, true);
                                    }
                                }
                            }
                        }
                    }
                });
            });
        }

        for (src, full_label) in src_labels {
            let row_idx = cur_bar_row;
            cur_bar_row += 1;
            let avail: Vec<usize> = sections.iter().copied().filter(|&s| self.src_has_section(src, s)).collect();
            let (standalone_live, groups) = self.schema.camera.compare_mode_groups(&avail, &menus, per_mode_live);
            let unpinned_mi = if standalone_live { None } else { self.unpinned_live_menu_idx() };
            let represented_menus: Vec<usize> = groups.iter().filter_map(|g| g.live_menu.as_ref().map(|(i, _)| *i)).collect();
            let represented_secs: Vec<usize> = groups.iter().flat_map(|g| g.sections.iter().map(|(s, _)| *s)).collect();
            let is_represented = |c: Col| -> bool {
                if c.section == 0 {
                    match c.mode {
                        None => standalone_live || unpinned_mi.is_some_and(|u| represented_menus.contains(&u)),
                        Some(mi) => !standalone_live && represented_menus.contains(&mi),
                    }
                } else {
                    c.mode.is_none() && represented_secs.contains(&c.section)
                }
            };
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(label_w, row_h),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_width(label_w);
                        ui.set_max_width(label_w);
                        ui.add(
                            egui::Label::new(RichText::new(&full_label).strong().color(src.tone(ui.visuals())))
                                .truncate(),
                        )
                        .on_hover_text(&full_label);
                    },
                );
                ui.horizontal_wrapped(|ui| {
                    if standalone_live {
                        self.picker_section_toggle(ui, row_idx, src, 0, &live_lbl, &sources, &sections, per_mode_live);
                    }
                    for g in &groups {
                        match &g.label {
                            Some(mode) => {
                                let mut grp_slots: Vec<(usize, Option<usize>)> = Vec::new();
                                if let Some((mi, _)) = &g.live_menu {
                                    grp_slots.push((0, Some(*mi)));
                                }
                                for (sec, _) in &g.sections {
                                    grp_slots.push((*sec, None));
                                }
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 3.0;
                                    ui.label(RichText::new("│").small().color(tone::weak(ui.visuals())));
                                    self.picker_mode_group_toggle(ui, row_idx, src.letter(), mode, &grp_slots, std::slice::from_ref(&src), &sources, &sections, per_mode_live, false);
                                    if let Some((mi, m_name)) = &g.live_menu {
                                        self.picker_live_mode_toggle(ui, row_idx, src, *mi, m_name, unpinned_mi, &sources, &sections, per_mode_live);
                                    }
                                    for (section, slot_lbl) in &g.sections {
                                        self.picker_section_toggle(ui, row_idx, src, *section, slot_lbl, &sources, &sections, per_mode_live);
                                    }
                                });
                            }
                            None => {
                                for (section, short) in &g.sections {
                                    self.picker_section_toggle(ui, row_idx, src, *section, short, &sources, &sections, per_mode_live);
                                }
                            }
                        }
                    }
                    let extra: Vec<Col> = self.cols.iter().copied()
                        .filter(|c| c.src == src && !is_represented(*c))
                        .collect();
                    for ec in extra {
                        let lbl = self.col_name(ec);
                        let r = crate::window::widgets::toolbar_toggle_button(ui, true, RichText::new(format!("{lbl} ×")).small(), None)
                            .on_hover_text("Click to remove column");
                        let act = self.register_cmp_bar_slot(ui, row_idx, &r);
                        if r.clicked() || act {
                            self.cols.retain(|x| *x != ec);
                            self.cmp_mem.diff_cursor = None;
                            self.cmp_mem.cmp_head = None;
                        }
                    }
                });
            });
        }
    }

    /// Compare mode's record map: every record of the baseline column's section in file order, one
    /// column per selected file/section, mapped or not, differences from the baseline highlighted.
    pub(crate) fn records_matrix(&mut self, ui: &mut egui::Ui) -> Vec<Action> {
        let actions = Vec::new();
        if self.primary_doc().is_none() {
            ui.label("No file open.");
            return actions;
        }
        self.cmp_mem.cmp_bar_rows.borrow_mut().clear();
        // the same column picker as the settings matrix
        self.column_picker(ui);
        ui.label(RichText::new("Records in file order of the first column (the baseline); cells that differ from it are highlighted; unmapped records in amber. Click a setting to open it.").small().color(tone::weak(ui.visuals())));
        ui.separator();
        if self.cols.is_empty() {
            ui.label("Pick at least one column.");
            return actions;
        }
        let cols = self.cols.clone();
        let base = cols[0];
        let set_of = |c: Col| -> Option<&CamSet> { self.set_for(c.src) };
        let Some(base_set) = set_of(base) else { return actions };
        let Some(base_sec) = base_set.sections.get(base.section) else { return actions };
        // where each record starts, by the framing of the file's container block
        let offsets = base_set.record_offsets(base.section);
        let in_set = base.section != 0;
        let q = self.search.to_lowercase();
        let diff_filter = self.diff_filter();
        let mut jump: Option<Setting> = None;
        let diff_fill = tone::differs(ui.visuals());
        // a table with drag-resizable columns, as the settings matrix (which says how the widths are kept)
        let row_h = ui.spacing().interact_size.y;
        let amber = tone::unnamed(ui.visuals());
        let sec = base.section;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(14.0, 3.0);
            let mut t = TableBuilder::new(ui)
                .id_salt(("record_matrix", sec))
                .striped(true)
                .resizable(true)
                .vscroll(false)
                .column(Column::initial(60.0).clip(true).at_least(TEXT_MIN))   // Offset
                .column(Column::initial(62.0).clip(true).at_least(TEXT_MIN))   // Record
                .column(Column::initial(56.0).clip(true).at_least(TEXT_MIN))   // Shape
                .column(Column::initial(200.0).clip(true).at_least(TEXT_MIN)); // Setting
            for _ in &cols {
                t = t.column(Column::initial(220.0).clip(true).at_least(TEXT_MIN));
            }
            t.header(row_h, |mut h| {
                h.col(|ui| { ui.strong("Offset"); });
                h.col(|ui| { ui.strong("Record"); });
                h.col(|ui| { ui.strong("Shape"); });
                h.col(|ui| { ui.strong("Setting"); });
                for c in &cols {
                    h.col(|ui| { self.col_title(ui, *c); });
                }
            })
                .body(|mut body| {
                    let clip = body.ui_mut().clip_rect();
                    for (ri, r) in base_sec.records().iter().enumerate() {
                        let off = offsets.get(ri).copied().unwrap_or_default();
                        let setting = self.setting_at(in_set, r.id);
                        let raw_differs = cols.iter().any(|c| {
                            set_of(*c)
                                .and_then(|s| s.sections.get(c.section))
                                .and_then(|s| s.get(r.id))
                                .is_some_and(|x| x.value != r.value)
                        });
                        if !diff_filter.keeps(raw_differs) {
                            continue;
                        }
                        let id = format!("0x{:04x}", r.id);
                        if !q.is_empty()
                            && !id.contains(&q)
                            && !setting.as_ref().is_some_and(|s| s.name.to_lowercase().contains(&q) || s.group.to_lowercase().contains(&q))
                        {
                            let cell = |rec: Option<&camset_editor::camset::Record>| -> String {
                                match rec {
                                    None => "—".into(),
                                    Some(rec) => match &setting {
                                        Some(s) if s.text.is_some() => rec.text().unwrap_or_default(),
                                        Some(s) if s.scalar && s.index.is_none() => if self.show_raw { format!("{} [{}]", Self::describe(s, rec.as_int()), rec.display_value()) } else { Self::describe(s, rec.as_int()) },
                                        Some(s) if !s.scalar && s.index.is_none() => match Self::describe_record_elements(s, rec) {
                                            Some(desc) if self.show_raw => format!("{desc} [{}]", rec.display_value()),
                                            Some(desc) => desc,
                                            None => rec.display_value(),
                                        },
                                        _ => rec.display_value(),
                                    },
                                }
                            };
                            let matches_val = cols.iter().any(|c| {
                                let rec = set_of(*c).and_then(|s| s.sections.get(c.section)).and_then(|s| s.get(r.id));
                                cell(rec).to_lowercase().contains(&q)
                            });
                            if !matches_val {
                                continue;
                            }
                        }
                        let top = body.ui_mut().cursor().top();
                        let on_screen = top <= clip.bottom() + row_h * 4.0 && top + row_h >= clip.top() - row_h * 4.0;
                        if !on_screen {
                            body.row(row_h, |mut tr| {
                                for _ in 0..(4 + cols.len()) {
                                    tr.col(|_| {});
                                }
                            });
                            continue;
                        }
                        let cell = |rec: Option<&camset_editor::camset::Record>| -> String {
                            match rec {
                                None => "—".into(),
                                Some(rec) => match &setting {
                                    Some(s) if s.text.is_some() => rec.text().unwrap_or_default(),
                                    Some(s) if s.scalar && s.index.is_none() => if self.show_raw { format!("{} [{}]", Self::describe(s, rec.as_int()), rec.display_value()) } else { Self::describe(s, rec.as_int()) },
                                    Some(s) if !s.scalar && s.index.is_none() => match Self::describe_record_elements(s, rec) {
                                        Some(desc) if self.show_raw => format!("{desc} [{}]", rec.display_value()),
                                        Some(desc) => desc,
                                        None => rec.display_value(),
                                    },
                                    _ => rec.display_value(),
                                },
                            }
                        };
                        let values: Vec<(String, bool)> = cols.iter().map(|c| {
                            let rec = set_of(*c).and_then(|s| s.sections.get(c.section)).and_then(|s| s.get(r.id));
                            (cell(rec), rec.is_some_and(|x| x.value != r.value))
                        }).collect();
                        body.row(row_h, |mut tr| {
                            let mono = |t: String| if setting.is_none() { RichText::new(t).monospace().color(amber) } else { RichText::new(t).monospace() };
                            tr.col(|ui| { ui.label(mono(format!("{off:06x}"))); });
                            tr.col(|ui| { ui.label(mono(id.clone())); });
                            tr.col(|ui| { ui.label(mono(format!("{}×{}", r.elem_size, r.count))); });
                            tr.col(|ui| {
                                match setting {
                                    Some(s) => {
                                        if ui.add(egui::Label::new(&s.name).sense(egui::Sense::click()).truncate()).on_hover_text(format!("{} > {}\n{}", s.tab, s.group, s.note_shown(self.expert_tech_details())).trim_end().to_string()).clicked() {
                                            jump = Some(s.clone());
                                        }
                                    }
                                    None => { ui.label(RichText::new("— unmapped —").color(amber)).on_hover_text(camset_editor::schema::UNMAPPED_WORDS); }
                                }
                            });
                            for (i, (v, d)) in values.iter().enumerate() {
                                tr.col(|ui| {
                                    let short: String = if v.chars().count() > 28 { format!("{}…", v.chars().take(28).collect::<String>()) } else { v.clone() };
                                    let fill = if i > 0 && *d { diff_fill } else { Color32::TRANSPARENT };
                                    let resp = egui::Frame::new().fill(fill).inner_margin(egui::Margin::symmetric(4, 1)).corner_radius(2.0)
                                        .show(ui, |ui| { ui.label(RichText::new(short).monospace()); }).response;
                                    if v.chars().count() > 28 { resp.on_hover_text(v.clone()); }
                                });
                            }
                        });
                    }
                });
        });
        if let Some(s) = jump {
            // as every jump: in the camera's menu Compare shows where it lists the setting (`go_to`)
            let menu = self.compare_menu();
            self.mode = Mode::Edit;
            self.target = base.section;
            if let Some(m) = &menu {
                self.set_menu(m);
            }
            self.go_to(&s);
        }
        actions
    }

    /// A compare column's name as a header, in its file's colour; empty memory slots carry an Empty badge, and Base / view-only files carry a lock.
    pub(crate) fn col_title(&self, ui: &mut egui::Ui, c: Col) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(self.col_name(c)).strong().color(c.src.tone(ui.visuals())))
                .on_hover_text(self.col_hover_with_doc(c));
            if self.section_memory_empty(c.src, c.section) {
                let v = ui.visuals();
                let stroke = egui::Stroke::new(1.0_f32, v.widgets.noninteractive.bg_stroke.color);
                egui::Frame::new()
                    .fill(tone::boxed(v))
                    .stroke(stroke)
                    .corner_radius(2.0)
                    .inner_margin(egui::Margin::symmetric(5, 1))
                    .show(ui, |ui| {
                        ui.label(RichText::new("Not set up").small().color(tone::weak(ui.visuals())));
                    })
                    .response
                    .on_hover_text(self.empty_memory_slot_tip());
            }
            if self.video_systems_note().is_some() {
                if let Some(sys) = self.set_for(c.src).and_then(|d| d.video_system().and_then(|(_, n)| n)) {
                    ui.label(RichText::new(sys).small().color(tone::note(ui.visuals())))
                        .on_hover_text("Video system this file was saved under");
                }
            }
            if c.src == Src::Base {
                ui.label(RichText::new("🔒").small().color(tone::weak(ui.visuals()))).on_hover_text("Base file is read-only");
            } else if !self.editable_src(c.src) {
                ui.label(RichText::new("🔒").small().color(tone::weak(ui.visuals()))).on_hover_text("View-only file");
            }
        });
    }

    /// Width of a dedicated transfer gutter (`⇄`) between two columns, based on which adjacent columns can take values.
    pub(crate) fn transfer_gutter_w(left_edit: bool, right_edit: bool) -> f32 {
        match (left_edit, right_edit) {
            (true, true) => 2.0 * Self::ARROW.x + Self::ARROW_GAP + 6.0,
            (true, false) | (false, true) => Self::ARROW.x + 6.0,
            (false, false) => 0.0,
        }
    }

    /// Header label of a dedicated transfer gutter (`⇄` or `L⇄1`) with hover explanation.
    pub(crate) fn transfer_gutter_header(ui: &mut egui::Ui, label: &str, hover: &str) {
        ui.vertical_centered(|ui| {
            ui.add_space(2.0);
            ui.label(RichText::new(label).small().color(tone::weak(ui.visuals()))).on_hover_text(hover);
        });
    }

    /// Subtle lane fill behind a transfer gutter column so its buttons read as a dedicated transfer lane.
    pub(crate) fn transfer_gutter_bg(ui: &mut egui::Ui) {
        let v = ui.visuals();
        let lane = tone::mix(v.panel_fill, v.text_color(), if v.dark_mode { 0.045 } else { 0.035 });
        ui.painter().rect_filled(ui.max_rect(), 0.0, lane);
    }

    /// A styled 20×20 transfer arrow button (`←` or `→`), colored on hover by its destination column.
    pub(crate) fn transfer_arrow_button(ui: &mut egui::Ui, glyph: &str, hover: &str, dest_color: Color32) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(Self::ARROW, egui::Sense::click());
        let resp = as_button(resp, hover);
        let v = ui.visuals();
        let active = resp.hovered() || resp.has_focus();
        if active {
            let fill = dest_color.gamma_multiply(if v.dark_mode { 0.22 } else { 0.16 });
            let stroke = egui::Stroke::new(1.0_f32, dest_color.gamma_multiply(0.75));
            ui.painter().rect(rect, 4.0, fill, stroke, egui::StrokeKind::Inside);
        } else {
            let border = v.widgets.noninteractive.bg_stroke.color.gamma_multiply(0.45);
            ui.painter().rect_stroke(rect, 2.0, egui::Stroke::new(1.0_f32, border), egui::StrokeKind::Inside);
        }
        let color = if active { dest_color } else { tone::weak(v) };
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, glyph, egui::FontId::proportional(13.0), color);
        resp.on_hover_text(hover).on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    /// The narrow cell between two compare columns: arrows into whichever adjacent column (A or B) can take
    /// the other column's value in this row. Each side keeps its slot so arrows align down the table.
    fn gap_cell(&self, ui: &mut egui::Ui, linked: &[Setting], left: Col, right: Col) -> Vec<Action> {
        let mut out = Vec::new();
        Self::transfer_gutter_bg(ui);
        let (into_l, into_r) = self.arrows_between(left, right, &linked[0]);
        let l_edit = left.editable() && self.editable_src(left.src);
        let r_edit = right.editable() && self.editable_src(right.src);
        let slots = usize::from(l_edit) + usize::from(r_edit);
        if slots == 0 {
            return out;
        }
        let need_w = slots as f32 * Self::ARROW.x + (slots.saturating_sub(1)) as f32 * Self::ARROW_GAP;
        let pad_x = ((ui.available_width() - need_w) * 0.5).max(0.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = Self::ARROW_GAP;
            if pad_x > 0.0 {
                ui.add_space(pad_x - Self::ARROW_GAP.min(pad_x));
            }
            for (slot, on, glyph, from, to) in [(l_edit, into_l, "←", right, left), (r_edit, into_r, "→", left, right)] {
                if !slot {
                    continue;
                }
                if !on {
                    let slot_r = ui.allocate_exact_size(Self::ARROW, egui::Sense::hover()).1;
                    if !self.expert_unlock_edits()
                        && self.is_mymenu_place(self.def_of(&linked[0]))
                        && from.section == 0
                        && to.section == 0
                        && from.src != to.src
                    {
                        if let Err(why) = self.mymenu_copy_item_plan(from, to, &linked[0]) {
                            slot_r.on_hover_text(why);
                        }
                    }
                } else {
                    let mut hover_parts = Vec::new();
                    if !self.expert_unlock_edits()
                        && self.is_mymenu_place(self.def_of(&linked[0]))
                        && from.section == 0
                        && to.section == 0
                        && from.src != to.src
                    {
                        if let Ok((_, _, _, slot_idx, _)) = self.mymenu_copy_item_plan(from, to, &linked[0]) {
                            hover_parts.push(format!(
                                "Append to bottom of {} in {} (item {})",
                                self.schema.camera.text.my_menu_name(),
                                self.col_name(to),
                                slot_idx + 1
                            ));
                        }
                    } else {
                        hover_parts.push(Self::arrow_words(&self.col_name(from), &self.col_name(to)));
                    }
                    if let Some(fw) = self.fraction_words(&linked[0]) {
                        hover_parts.push(fw);
                    }
                    let hover = hover_parts.join("\n\n");
                    let dest_color = to.src.tone(ui.visuals());
                    if Self::transfer_arrow_button(ui, glyph, &hover, dest_color).clicked() {
                        out.extend(self.copy_row(linked, from, to));
                    }
                }
            }
        });
        out
    }

    /// Size of a copy arrow button inside a dedicated transfer gutter (`20×20` px with `4` px gap).
    pub(crate) const ARROW: egui::Vec2 = egui::Vec2::new(20.0, 20.0);
    pub(crate) const ARROW_GAP: f32 = 4.0;

    /// The change minimap beside the compare matrix: one tick per row shown, differences and edits
    /// coloured, the rows on screen framed, the difference cursor marked. Click to jump.
    pub(crate) fn minimap(&mut self, ui: &mut egui::Ui) {
        let n = self.cmp_mem.mm_rows.len();
        let (resp, painter) = ui.allocate_painter(egui::vec2(ui.available_width(), ui.available_height()), egui::Sense::click_and_drag());
        let resp = as_button(resp, "Map of the differences: click to go to a row (F3 and Shift+F3 step through them)");
        let rect = resp.rect;
        let v = ui.visuals().clone();
        painter.rect_filled(rect, 2.0, tone::track(&v));
        if n == 0 {
            return;
        }
        let row_h = (rect.height() / n as f32).max(1.0);
        let y = |i: usize| rect.top() + rect.height() * i as f32 / n as f32;
        for (i, m) in self.cmp_mem.mm_rows.iter().enumerate() {
            let color = match m {
                RowMark::Same => continue,
                RowMark::Differs => tone::differs_mark(&v),
                RowMark::Edited => tone::edit(&v),
                RowMark::Conflict => tone::bad(&v),
            };
            painter.rect_filled(egui::Rect::from_min_size(egui::pos2(rect.left(), y(i)), egui::vec2(rect.width(), row_h)), 0.0, color);
        }
        if let Some((a, b)) = self.cmp_mem.mm_visible {
            let r = egui::Rect::from_min_max(egui::pos2(rect.left(), y(a)), egui::pos2(rect.right(), y(b + 1).min(rect.bottom())));
            let t = v.strong_text_color();
            painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(t.r(), t.g(), t.b(), 28));
            painter.rect_stroke(r, 0.0, egui::Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(t.r(), t.g(), t.b(), 140)), egui::StrokeKind::Inside);
        }
        if let Some(c) = self.cmp_mem.diff_cursor.filter(|c| *c < n) {
            painter.rect_filled(egui::Rect::from_min_size(egui::pos2(rect.left() - 2.0, y(c)), egui::vec2(rect.width() + 4.0, row_h.max(2.0))), 0.0, v.strong_text_color());
        }
        if resp.clicked() || resp.dragged() {
            if let Some(p) = resp.interact_pointer_pos() {
                let i = (((p.y - rect.top()) / rect.height()) * n as f32).floor().clamp(0.0, (n - 1) as f32) as usize;
                self.cmp_mem.scroll_to_row = Some(i);
                self.cmp_mem.diff_cursor = Some(i);
                self.cmp_mem.cmp_head = None;
            }
        }
        resp.on_hover_text("Change map: every row of the comparison, differences in pale amber, your edits orange, changes that clash red. Click to jump.");
    }

    /// "← Back to Compare" at the head of Edit's row, while Edit still shows the setting Compare opened; once the
    /// person goes elsewhere on their own (another setting, group, page or set) it is gone for good.
    pub(crate) fn back_to_compare_ui(&mut self, ui: &mut egui::Ui) {
        let Some(f) = &self.cmp_mem.from_compare else { return };
        if self.mode != Mode::Edit || self.view != f.view || self.group != f.group || self.item != f.item || self.target != f.target {
            self.cmp_mem.from_compare = None;
            return;
        }
        let r = ui.button("← Back to Compare").on_hover_text("Return to Compare, on the row this setting was opened from");
        let kbd_act = self.register_top_bar_slot(ui, TopBarRow::Row2, &r);
        if r.clicked() || kbd_act {
            self.exit_top_bar(ui.ctx());
            self.focus = Focus::Items;
            self.back_to_compare();
        }
        ui.separator();
    }

    #[allow(clippy::too_many_arguments)]
    fn col_header_menu(
        &mut self,
        ui: &mut egui::Ui,
        c: Col,
        i: usize,
        cols: &[Col],
        editable_cols: &[bool],
        shown: &[&Row],
        has_copy_all: bool,
        actions: &mut Vec<Action>,
    ) {
        if i > 0 && ui.button("Make baseline").on_hover_text("Compare the other columns with this column").clicked() {
            self.cols.swap(0, i);
            self.cmp_mem.diff_cursor = None;
            self.cmp_mem.cmp_head = None;
            ui.close();
        }
        if i > 0 && ui.button("Move left").on_hover_text("Move this column one position to the left").clicked() {
            self.reorder_col(i, -1);
            ui.close();
        }
        if i + 1 < cols.len() && ui.button("Move right").on_hover_text("Move this column one position to the right").clicked() {
            self.reorder_col(i, 1);
            ui.close();
        }
        if has_copy_all && cols.len() >= 2 {
            let targets: Vec<Col> = cols.iter().copied().enumerate().filter(|&(ti, to)| editable_cols[ti] && to != c).map(|(_, to)| to).collect();
            if !targets.is_empty() {
                ui.separator();
                let fnm = self.col_name(c);
                if targets.len() == 1 {
                    let to = targets[0];
                    let tnm = self.col_name(to);
                    if ui.button(format!("Copy shown rows to {tnm} ({})", shown.len())).clicked() {
                        let copied = self.copy_group_rows(shown, c, to, actions);
                        let mut msg = format!("{copied} row(s) copied from {fnm} into {tnm}");
                        if let Some(rem) = self.empty_dest_reminder(to) { msg.push(' '); msg.push_str(&rem); }
                        self.status = msg;
                        ui.close();
                    }
                    if ui.button(format!("Copy ALL settings to {tnm}")).clicked() {
                        let (acts, copied_n, skipped_pb) = self.copy_all_across_menus(c, to, self.cmp_mem.include_per_body_copy);
                        actions.extend(acts);
                        let mut msg = format!("{copied_n} row(s) copied from {fnm} into {tnm} across all menus");
                        if skipped_pb > 0 { msg.push_str(&format!(" ({skipped_pb} per-body ID/calibration setting(s) kept)")); }
                        if let Some(rem) = self.empty_dest_reminder(to) { msg.push(' '); msg.push_str(&rem); }
                        self.status = msg;
                        ui.close();
                    }
                } else {
                    crate::window::widgets::focused_submenu_button(ui, &format!("Copy shown rows ({}) to", shown.len()), |ui, close| {
                        crate::window::widgets::popup_scroll_area(ui, ("col_copy_shown", i), 250.0, |ui| {
                            for &to in &targets {
                                let tnm = self.col_name(to);
                                if ui.button(&tnm).clicked() {
                                    let copied = self.copy_group_rows(shown, c, to, actions);
                                    let mut msg = format!("{copied} row(s) copied from {fnm} into {tnm}");
                                    if let Some(rem) = self.empty_dest_reminder(to) { msg.push(' '); msg.push_str(&rem); }
                                    self.status = msg;
                                    *close = true;
                                }
                            }
                            ui.separator();
                            if ui.button(format!("All editable columns ({})", targets.len())).clicked() {
                                let mut total = 0usize;
                                for &to in &targets {
                                    total += self.copy_group_rows(shown, c, to, actions);
                                }
                                self.status = format!("{total} row(s) copied from {fnm} into {} columns", targets.len());
                                *close = true;
                            }
                        });
                    });
                    crate::window::widgets::focused_submenu_button(ui, "Copy ALL settings to", |ui, close| {
                        crate::window::widgets::popup_scroll_area(ui, ("col_copy_all", i), 250.0, |ui| {
                            for &to in &targets {
                                let tnm = self.col_name(to);
                                if ui.button(&tnm).on_hover_text(self.copy_all_tip()).clicked() {
                                    let (acts, copied_n, skipped_pb) = self.copy_all_across_menus(c, to, self.cmp_mem.include_per_body_copy);
                                    actions.extend(acts);
                                    let mut msg = format!("{copied_n} row(s) copied from {fnm} into {tnm} across all menus");
                                    if skipped_pb > 0 { msg.push_str(&format!(" ({skipped_pb} per-body ID/calibration setting(s) kept)")); }
                                    if let Some(rem) = self.empty_dest_reminder(to) { msg.push(' '); msg.push_str(&rem); }
                                    self.status = msg;
                                    *close = true;
                                }
                            }
                            ui.separator();
                            if ui.button(format!("All editable columns ({})", targets.len())).on_hover_text(self.copy_all_tip()).clicked() {
                                let mut total = 0usize;
                                for &to in &targets {
                                    let (acts, copied_n, _) = self.copy_all_across_menus(c, to, self.cmp_mem.include_per_body_copy);
                                    actions.extend(acts);
                                    total += copied_n;
                                }
                                self.status = format!("{total} row(s) copied from {fnm} into {} columns across all menus", targets.len());
                                *close = true;
                            }
                        });
                    });
                }
            }
        }
        ui.separator();
        if ui.button("Remove column").clicked() {
            self.cols.retain(|x| x != &c);
            self.cmp_mem.diff_cursor = None;
            self.cmp_mem.cmp_head = None;
            ui.close();
        }
    }

    /// Two-axis `Files:` × `Presets:` bar with `Order:` (`Pair by slot` / `Group by file`), saved custom presets,
    /// `Solo` latch toggle, and `Clear`.
    fn compare_presets_bar(&mut self, ui: &mut egui::Ui) {
        let open_sources = self.open_compare_sources();
        if open_sources.is_empty() {
            return;
        }
        let all_secs = self.all_compare_sections();
        let per_mode_live = !self.cmp_mem.compare_records;
        let max_scope_sec = open_sources.iter().map(|&s| self.n_sections_for(s)).max().unwrap_or(0);
        let menus: Vec<String> = self.menus().iter().map(|m| m.name.clone()).collect();
        let dial_secs: Vec<usize> = self.dial_sets().into_iter().filter(|&s| s < max_scope_sec).collect();
        let has_modes = menus.len() >= 2;
        let has_all = all_secs.len() > dial_secs.len() + 1 || (has_modes && all_secs.len() > 1);
        let (active_scope, scope_sources) = self.effective_cmp_scope();
        let (standalone_live, mode_groups) = self.schema.camera.compare_mode_groups(&all_secs, self.menus(), per_mode_live);
        let groups_with_secs = mode_groups.iter().filter(|g| !g.sections.is_empty()).count();
        let has_per_mode_all = !standalone_live && groups_with_secs >= 2;
        let cur_cols = self.cols.clone();
        let has_explicit_mode = cur_cols.iter().any(|c| c.section == 0 && c.mode.is_some());
        let def_umi = if per_mode_live && !has_explicit_mode { self.unpinned_live_menu_idx() } else { None };
        let cols_match = |target: &[Col]| -> bool {
            if cur_cols == target {
                return true;
            }
            if let Some(umi) = def_umi {
                return cur_cols.len() == target.len()
                    && cur_cols.iter().zip(target.iter()).all(|(&c, &t)| {
                        let norm = if c.section == 0 && c.mode.is_none() { Col::with_mode(c.src, 0, Some(umi)) } else { c };
                        norm == t
                    });
            }
            false
        };

        let mut next_row = 0usize;
        if open_sources.len() >= 2 {
            let row_idx = next_row;
            next_row += 1;
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Files:").strong());
                for (sc, label, srcs) in self.available_cmp_scopes() {
                    let r = crate::window::widgets::toolbar_toggle_button(ui, active_scope == sc, label, None)
                        .on_hover_text("Apply presets across these open files (also re-projects the currently selected slots)");
                    let act = self.register_cmp_bar_slot(ui, row_idx, &r);
                    if r.clicked() || act {
                        self.cmp_mem.cmp_scope = sc;
                        let mut slots: Vec<(usize, Option<usize>)> = Vec::new();
                        for &c in &self.cols {
                            let s = (c.section, c.mode);
                            if !slots.contains(&s) {
                                slots.push(s);
                            }
                        }
                        if slots.is_empty() {
                            slots.push((0, None));
                        }
                        let next = self.expand_slots_for_sources(&srcs, &slots, &all_secs, per_mode_live);
                        self.apply_compare_cols(next);
                    }
                }
                ui.separator();
                ui.label(RichText::new("Order:").small().strong().color(tone::weak(ui.visuals())));
                let pr = crate::window::widgets::toolbar_toggle_button(ui, self.cmp_mem.cmp_pair_by_slot, "Pair by slot", None)
                    .on_hover_text("Place matching slots side by side across files (A 1 │ B 1) so copy arrows connect them directly");
                let pact = self.register_cmp_bar_slot(ui, row_idx, &pr);
                if pr.clicked() || pact {
                    self.cmp_mem.cmp_pair_by_slot = true;
                    if self.cols.len() >= 2 {
                        let next = self.order_compare_cols(self.cols.clone(), &all_secs, per_mode_live, true);
                        self.apply_compare_cols(next);
                    }
                }
                let gr = crate::window::widgets::toolbar_toggle_button(ui, !self.cmp_mem.cmp_pair_by_slot, "Group by file", None)
                    .on_hover_text("Keep all columns of each file grouped together (A 1, A 2 │ B 1, B 2)");
                let gact = self.register_cmp_bar_slot(ui, row_idx, &gr);
                if gr.clicked() || gact {
                    self.cmp_mem.cmp_pair_by_slot = false;
                    if self.cols.len() >= 2 {
                        let next = self.order_compare_cols(self.cols.clone(), &all_secs, per_mode_live, false);
                        self.apply_compare_cols(next);
                    }
                }
            });
        }

        let presets_row = next_row;
        self.cmp_mem.cmp_presets_row_idx.set(presets_row);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Presets:").strong());
            if scope_sources.len() >= 2 {
                let target = self.expand_slots_for_sources(&scope_sources, &[(0, None)], &all_secs, per_mode_live);
                let r = crate::window::widgets::toolbar_toggle_button(ui, cols_match(&target), "Live", None)
                    .on_hover_text("Compare Live settings across the scoped files");
                let act = self.register_cmp_bar_slot(ui, presets_row, &r);
                if r.clicked() || act {
                    self.apply_compare_cols(target);
                }
            }
            if !dial_secs.is_empty() {
                let has_mode_dial = !self.schema.camera.dial().is_empty();
                let dial_range = if dial_secs.len() >= 2 {
                    Some(format!("{}–{}", dial_secs[0], dial_secs[dial_secs.len() - 1]))
                } else {
                    None
                };
                if !has_per_mode_all {
                    let slots: Vec<(usize, Option<usize>)> = std::iter::once((0, None))
                        .chain(dial_secs.iter().map(|&s| (s, None)))
                        .collect();
                    let target = self.expand_slots_for_sources(&scope_sources, &slots, &all_secs, per_mode_live);
                    let (lvd_lbl, lvd_tip) = if has_mode_dial {
                        ("Live vs Dial".to_string(), "Compare Live settings against the Dial memories")
                    } else if let Some(ref rng) = dial_range {
                        (format!("Live vs {rng}"), "Compare Live settings against the saved memory slots")
                    } else {
                        ("Live vs Memories".to_string(), "Compare Live settings against the saved memory slots")
                    };
                    let r = crate::window::widgets::toolbar_toggle_button(ui, cols_match(&target), lvd_lbl, None)
                        .on_hover_text(lvd_tip);
                    let act = self.register_cmp_bar_slot(ui, presets_row, &r);
                    if r.clicked() || act {
                        self.apply_compare_cols(target);
                    }
                }
                let dial_slots: Vec<(usize, Option<usize>)> = dial_secs.iter().map(|&s| (s, None)).collect();
                let dial_target = self.expand_slots_for_sources(&scope_sources, &dial_slots, &all_secs, per_mode_live);
                if dial_target.len() >= 2 {
                    let (dial_lbl, dial_tip) = if has_mode_dial {
                        (
                            dial_range.as_deref().map_or_else(|| "Dial only".to_string(), |rng| format!("Dial {rng}")),
                            "Compare the Dial memories without Live",
                        )
                    } else {
                        (
                            dial_range.as_deref().map_or_else(|| "Memories only".to_string(), |rng| format!("Memories {rng}")),
                            "Compare the saved memory slots without Live",
                        )
                    };
                    let r = crate::window::widgets::toolbar_toggle_button(ui, cols_match(&dial_target), dial_lbl, None)
                        .on_hover_text(dial_tip);
                    let act = self.register_cmp_bar_slot(ui, presets_row, &r);
                    if r.clicked() || act {
                        self.apply_compare_cols(dial_target);
                    }
                }
            }
            if has_modes {
                let label = menus.join(" · ");
                let slots: Vec<(usize, Option<usize>)> = (0..menus.len()).map(|mi| (0, Some(mi))).collect();
                let target = self.expand_slots_for_sources(&scope_sources, &slots, &all_secs, per_mode_live);
                let r = crate::window::widgets::toolbar_toggle_button(ui, cols_match(&target), format!("Live modes ({label})"), None)
                    .on_hover_text("Compare live non-memory settings across shooting modes side by side");
                let act = self.register_cmp_bar_slot(ui, presets_row, &r);
                if r.clicked() || act {
                    self.apply_compare_cols(target);
                }
            }
            if has_per_mode_all {
                for g in &mode_groups {
                    if let (Some(mode_lbl), Some((mi, _))) = (&g.label, &g.live_menu) {
                        if g.sections.is_empty() { continue; }
                        let mut slots = vec![(0, Some(*mi))];
                        for (sec, _) in &g.sections {
                            slots.push((*sec, None));
                        }
                        let target = self.expand_slots_for_sources(&scope_sources, &slots, &all_secs, per_mode_live);
                        if target.len() >= 2 {
                            let r = crate::window::widgets::toolbar_toggle_button(ui, cols_match(&target), format!("{mode_lbl} all"), None)
                                .on_hover_text(format!("Compare all {mode_lbl} Live and memory columns"));
                            let act = self.register_cmp_bar_slot(ui, presets_row, &r);
                            if r.clicked() || act {
                                self.apply_compare_cols(target);
                            }
                        }
                    }
                }
            }
            if has_all {
                let (label, tip) = if has_modes {
                    ("All modes & memories", "Compare every shooting mode's Live settings and all memory banks")
                } else {
                    ("All memories", "Compare Live settings and every memory bank")
                };
                let target = self.all_modes_and_memories_cols(&all_secs, &scope_sources);
                let r = crate::window::widgets::toolbar_toggle_button(ui, cols_match(&target), label, None)
                    .on_hover_text(tip);
                let act = self.register_cmp_bar_slot(ui, presets_row, &r);
                if r.clicked() || act {
                    self.apply_compare_cols(target);
                }
            }

            let saved = self.prefs.compare_presets.clone();
            let mut delete_name: Option<String> = None;
            for preset in saved {
                let resolved = self.resolve_saved_preset(&preset);
                let ok = resolved.len() >= 2;
                let active = ok && self.cols == resolved;
                let hover = if ok {
                    format!("Saved preset: {} column(s)", resolved.len())
                } else {
                    "Open the missing file(s) (e.g. File B or Base) to apply this saved preset".to_string()
                };
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 1.0;
                    let pr = ui.add_enabled_ui(ok, |ui| crate::window::widgets::toolbar_toggle_button(ui, active, format!("★ {}", preset.name), None)).inner
                        .on_hover_text(hover);
                    let pact = ok && self.register_cmp_bar_slot(ui, presets_row, &pr);
                    if pr.clicked() || pact {
                        self.apply_compare_cols(resolved);
                    }
                    let dr = named(ui.small_button("×"), &format!("Delete saved preset {}", preset.name))
                        .on_hover_text(format!("Delete saved preset \"{}\"", preset.name));
                    let dact = self.register_cmp_bar_slot(ui, presets_row, &dr);
                    if dr.clicked() || dact {
                        delete_name = Some(preset.name);
                    }
                });
            }
            if let Some(name) = delete_name {
                if self.prefs.delete_compare_preset(&name) {
                    self.prefs.save();
                    self.status = format!("Deleted saved Compare preset \"{name}\"");
                }
            }

            if self.cmp_mem.cmp_preset_save_open {
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.cmp_mem.cmp_preset_name)
                        .desired_width(130.0)
                        .hint_text("Preset name"),
                );
                let focus_save_id = egui::Id::unique("cmp_preset_save_focus_once");
                if ui.ctx().data_mut(|d| d.remove_temp::<bool>(focus_save_id)).unwrap_or(false) {
                    resp.request_focus();
                }
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
                let save_r = ui.small_button("Save");
                let save_act = self.register_cmp_bar_slot(ui, presets_row, &save_r);
                let cancel_r = ui.small_button("Cancel");
                let cancel_act = self.register_cmp_bar_slot(ui, presets_row, &cancel_r);
                let save_clicked = save_r.clicked() || save_act;
                let cancel_clicked = cancel_r.clicked() || cancel_act;
                if enter || save_clicked {
                    let saved_cols: Vec<SavedCompareCol> = self.cols.iter().copied().map(|c| self.col_to_saved(c)).collect();
                    let name = self.cmp_mem.cmp_preset_name.clone();
                    match self.prefs.save_compare_preset(&name, saved_cols) {
                        Ok(kept) => {
                            self.prefs.save();
                            self.cmp_mem.cmp_preset_save_open = false;
                            self.cmp_mem.cmp_preset_name.clear();
                            self.status = format!("Saved Compare preset \"{kept}\"");
                        }
                        Err(why) => {
                            self.status = why;
                        }
                    }
                } else if esc || cancel_clicked {
                    self.cmp_mem.cmp_preset_save_open = false;
                    self.cmp_mem.cmp_preset_name.clear();
                }
            } else {
                let can_save = self.cols.len() >= 2;
                let sr = ui.add_enabled(can_save, egui::Button::new("+ Save preset…"))
                    .on_hover_text("Save the current Compare columns and order as a reusable 1-click preset");
                let sact = can_save && self.register_cmp_bar_slot(ui, presets_row, &sr);
                if sr.clicked() || sact {
                    self.cmp_mem.cmp_preset_save_open = true;
                    self.cmp_mem.cmp_preset_name.clear();
                    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("cmp_preset_save_focus_once"), true));
                }
            }

            ui.separator();
            let solo_r = crate::window::widgets::toolbar_toggle_button(ui, self.cmp_mem.cmp_solo, "Solo", None)
                .on_hover_text("When on, clicking any slot or mode isolates only that selection (same as Alt-click)");
            let solo_act = self.register_cmp_bar_slot(ui, presets_row, &solo_r);
            if solo_r.clicked() || solo_act {
                self.cmp_mem.cmp_solo = !self.cmp_mem.cmp_solo;
            }
            let can_clear = !self.cols.is_empty();
            let clr_r = ui.add_enabled(can_clear, egui::Button::new("Clear"))
                .on_hover_text("Clear all selected Compare columns");
            let clr_act = can_clear && self.register_cmp_bar_slot(ui, presets_row, &clr_r);
            if clr_r.clicked() || clr_act {
                self.apply_compare_cols(Vec::new());
            }
        });
        ui.add_space(2.0);
    }

    /// Keep `cmp_bar_focus` anchored to `cmp_bar_focus_id` across dynamic inserts/removals/disables
    /// (`Clear`, `Solo`, saved preset `×`, extra column `×`), clamping immediately so the focus ring never vanishes.
    fn reconcile_cmp_bar_focus(&mut self) {
        let Some((cur_r, cur_c)) = self.cmp_mem.cmp_bar_focus else {
            self.cmp_mem.cmp_bar_focus_id = None;
            return;
        };
        let rows = self.cmp_mem.cmp_bar_rows.borrow();
        if let Some(aid) = self.cmp_mem.cmp_bar_focus_id {
            for (ri, row) in rows.iter().enumerate() {
                if let Some(ci) = row.iter().position(|&id| id == aid) {
                    self.cmp_mem.cmp_bar_focus = Some((ri, ci));
                    return;
                }
            }
        }
        let non_empty: Vec<usize> = rows.iter().enumerate().filter_map(|(i, v)| (!v.is_empty()).then_some(i)).collect();
        let Some(&best_r) = non_empty.iter().min_by_key(|&&ri| ri.abs_diff(cur_r)) else {
            self.cmp_mem.cmp_bar_focus = None;
            self.cmp_mem.cmp_bar_focus_id = None;
            return;
        };
        let best_c = cur_c.min(rows[best_r].len().saturating_sub(1));
        self.cmp_mem.cmp_bar_focus = Some((best_r, best_c));
        self.cmp_mem.cmp_bar_focus_id = rows[best_r].get(best_c).copied();
    }

    /// Ordered vertical keyboard stops in the Compare matrix, matching visible headings and unfolded rows.
    fn compare_nav_stops(&self, shown: &[&Row], shown_subs: &[Option<String>]) -> Vec<CmpStop> {
        let mut stops = Vec::new();
        let mut last_tab = String::new();
        let mut last_group = String::new();
        let mut last_sub = String::new();
        for (ri, ((tab, group, _), sub_opt)) in shown.iter().zip(shown_subs).enumerate() {
            if *tab != last_tab {
                stops.push(CmpStop::Tab(tab.clone()));
                last_tab = tab.clone();
                last_group.clear();
                last_sub.clear();
            }
            if self.cmp_mem.matrix_closed.contains(&(tab.clone(), String::new())) {
                continue;
            }
            if *group != last_group {
                stops.push(CmpStop::Group(tab.clone(), group.clone()));
                last_group = group.clone();
                last_sub.clear();
            }
            if self.cmp_mem.matrix_closed.contains(&(tab.clone(), group.clone())) {
                continue;
            }
            if let Some(sub) = sub_opt.as_deref() {
                if sub != last_sub {
                    stops.push(CmpStop::SubGroup(tab.clone(), group.clone(), sub.to_string()));
                    last_sub = sub.to_string();
                }
                if self.cmp_mem.matrix_closed.contains(&(tab.clone(), format!("{group}\0{sub}"))) {
                    continue;
                }
            } else {
                last_sub.clear();
            }
            stops.push(CmpStop::Row(ri));
        }
        stops
    }

    /// Resolve this frame's matrix entry or vertical keyboard step across visible Compare headings and rows.
    fn apply_compare_nav(&mut self, shown: &[&Row], shown_subs: &[Option<String>], ncols: usize) {
        self.cmp_mem.cmp_col = self.cmp_mem.cmp_col.min(ncols.saturating_sub(1));
        let stops = self.compare_nav_stops(shown, shown_subs);
        self.cmp_mem.cmp_matrix_has_rows.set(!stops.is_empty());
        if let Some(hk) = &self.cmp_mem.cmp_head {
            if !stops.iter().any(|st| st.head_key().as_ref() == Some(hk)) {
                self.cmp_mem.cmp_head = None;
            }
        }
        let find_pos = |app: &App| {
            if let Some(hk) = &app.cmp_mem.cmp_head {
                stops.iter().position(|st| st.head_key().as_ref() == Some(hk))
            } else {
                app.cmp_mem.diff_cursor.and_then(|ri| stops.iter().position(|st| matches!(st, CmpStop::Row(r) if *r == ri)))
            }
        };
        if stops.is_empty() {
            self.cmp_mem.cmp_enter_matrix = false;
            self.cmp_mem.cmp_nav_y = 0;
            self.cmp_mem.cmp_at_top_stop.set(false);
            return;
        }
        if !self.cmp_mem.cmp_enter_matrix && self.cmp_mem.cmp_nav_y == 0 && self.cmp_mem.cmp_head.is_none() {
            self.cmp_mem.cmp_at_top_stop.set(find_pos(self) == Some(0));
            return;
        }
        if self.cmp_mem.cmp_enter_matrix {
            self.cmp_mem.cmp_enter_matrix = false;
            if find_pos(self).is_none() {
                let first = stops.iter().position(|st| matches!(st, CmpStop::Row(_))).unwrap_or(0);
                match &stops[first] {
                    CmpStop::Tab(t) => self.cmp_mem.cmp_head = Some((t.clone(), String::new())),
                    CmpStop::Group(t, g) => self.cmp_mem.cmp_head = Some((t.clone(), g.clone())),
                    CmpStop::SubGroup(t, g, sub) => self.cmp_mem.cmp_head = Some((t.clone(), format!("{g}\0{sub}"))),
                    CmpStop::Row(ri) => {
                        self.cmp_mem.cmp_head = None;
                        self.cmp_mem.diff_cursor = Some(*ri);
                        self.cmp_mem.scroll_to_row = Some(*ri);
                    }
                }
            } else if self.cmp_mem.cmp_head.is_none() {
                self.cmp_mem.scroll_to_row = self.cmp_mem.diff_cursor;
            }
            self.cmp_mem.cmp_scroll_soft = true;
        }
        if self.cmp_mem.cmp_nav_y != 0 {
            let step = std::mem::take(&mut self.cmp_mem.cmp_nav_y);
            let pos = find_pos(self);
            let to = match step {
                i32::MIN => 0,
                i32::MAX => stops.len() - 1,
                d => match pos {
                    Some(p) => crate::window::keys::step_in(stops.len(), p, d).unwrap_or(0),
                    None if d > 0 => 0,
                    None => stops.len() - 1,
                },
            };
            match &stops[to] {
                CmpStop::Tab(t) => self.cmp_mem.cmp_head = Some((t.clone(), String::new())),
                CmpStop::Group(t, g) => self.cmp_mem.cmp_head = Some((t.clone(), g.clone())),
                CmpStop::SubGroup(t, g, sub) => self.cmp_mem.cmp_head = Some((t.clone(), format!("{g}\0{sub}"))),
                CmpStop::Row(ri) => {
                    self.cmp_mem.cmp_head = None;
                    self.cmp_mem.diff_cursor = Some(*ri);
                    self.cmp_mem.scroll_to_row = Some(*ri);
                }
            }
            self.cmp_mem.cmp_scroll_soft = true;
        }
        self.cmp_mem.cmp_at_top_stop.set(find_pos(self) == Some(0));
    }

    /// Plain-language status message when the user presses Enter on a read-only or absent Compare cell.
    fn readonly_cell_why(&self, c: Col, s: &Setting, stored: bool) -> String {
        if !stored {
            return match self.col_mode_name(c) {
                Some(m) => format!("Not kept in {m} / {}", self.schema.camera.target_name(c.section)),
                None => format!("Not kept in {}", self.schema.camera.target_name(c.section)),
            };
        }
        if c.src == Src::Base {
            return "Base file is read-only.".into();
        }
        if !c.editable() || !self.editable_src(c.src) {
            return self.with_active_ref_why(c.src);
        }
        if let Some((why, _)) = self.locked_why_for(c.src, s, c.section) {
            return why;
        }
        if let Some(why) = self.compare_why(s) {
            return why;
        }
        if let Some(why) = self.fraction_words(s) {
            return why;
        }
        format!("{} is view only here.", s.name)
    }

    /// Pick an adjacent column copy pair (`from`, `to`) for `Alt+←`/`Alt+→`, preferring gutters touching `cmp_col`.
    fn adjacent_copy_pair(&self, cols: &[Col], s: &Setting, left_dir: bool) -> Option<(Col, Col)> {
        let can = |wi: usize| {
            let (l, r) = (cols[wi], cols[wi + 1]);
            let (into_l, into_r) = self.arrows_between_cols(cols, l, r, s);
            if left_dir { into_l.then_some((r, l)) } else { into_r.then_some((l, r)) }
        };
        let n_pairs = cols.len().saturating_sub(1);
        [self.cmp_mem.cmp_col.checked_sub(1), Some(self.cmp_mem.cmp_col)]
            .into_iter()
            .flatten()
            .filter(|&wi| wi < n_pairs)
            .chain(0..n_pairs)
            .find_map(can)
    }

    /// Advance `diff_cursor` and `scroll_to_row` by `diff_step` over `diff_rows`, clearing out-of-range cursors.
    fn step_diff_cursor(&mut self, shown_len: usize, diff_rows: &[usize]) {
        if self.cmp_mem.diff_step != 0 && !diff_rows.is_empty() {
            let pos = match (self.cmp_mem.diff_cursor, self.cmp_mem.diff_step) {
                (Some(c), 1) => diff_rows.iter().position(|i| *i > c).unwrap_or(0),
                (Some(c), _) => diff_rows.iter().rposition(|i| *i < c).unwrap_or(diff_rows.len() - 1),
                (None, 1) => 0,
                (None, _) => diff_rows.len() - 1,
            };
            self.cmp_mem.diff_cursor = Some(diff_rows[pos]);
            self.cmp_mem.cmp_head = None;
            self.cmp_mem.scroll_to_row = self.cmp_mem.diff_cursor;
        }
        self.cmp_mem.diff_step = 0;
        if self.cmp_mem.diff_cursor.is_some_and(|c| c >= shown_len) {
            self.cmp_mem.diff_cursor = None;
            self.cmp_mem.cmp_head = None;
        }
    }

    /// Format a Compare cell's value string across fraction, text, enum/scalar, and raw-number display.
    pub(crate) fn format_compare_cell(
        &self,
        cols: &[Col],
        c: Col,
        cell_s: &Setting,
        v: Option<i64>,
        stored: bool,
        frac: Option<&(Setting, Setting, String)>,
    ) -> String {
        if !stored {
            return "—".into();
        }
        let shown = if let Some((n, d, _)) = frac {
            let nr = self.col_record(cols, c, n);
            let dr = self.col_record(cols, c, d);
            Self::format_fraction(self.col_value(c, nr), self.col_value(c, dr))
        } else if cell_s.text.is_some() {
            self.col_text(c, cell_s).unwrap_or_default()
        } else {
            Self::describe(cell_s, v)
        };
        if self.show_raw && cell_s.text.is_none() && frac.is_none() {
            if let Some(rv) = v {
                return format!("{shown}  [{rv}]");
            }
        }
        shown
    }

    /// Previous/Next difference navigation buttons shared between matrix views.
    fn diff_nav_buttons_ui(&mut self, ui: &mut egui::Ui, diff_rows: &[usize]) {
        ui.separator();
        let is_mac = is_mac_os(ui.ctx());
        let (prev_tip, next_tip) = if is_mac {
            ("Previous difference (⇧F3 or ⌥↑)", "Next difference (F3 or ⌥↓)")
        } else {
            ("Previous difference (Shift+F3 or Alt+↑)", "Next difference (F3 or Alt+↓)")
        };
        let at = self.cmp_mem.diff_cursor.and_then(|c| diff_rows.iter().position(|i| *i == c));
        if ui.add_enabled(!diff_rows.is_empty(), egui::Button::new("⏶ Previous")).on_hover_text(prev_tip).clicked() {
            self.cmp_mem.diff_step = -1;
        }
        if ui.add_enabled(!diff_rows.is_empty(), egui::Button::new("⏷ Next")).on_hover_text(next_tip).clicked() {
            self.cmp_mem.diff_step = 1;
        }
        let diff_txt = match at {
            Some(k) => format!("difference {} of {}", k + 1, diff_rows.len()),
            None => format!("{} differences", diff_rows.len()),
        };
        ui.add(egui::Label::new(diff_txt).extend());
    }

    /// Unfold the tab, group, and optional sub-section holding `scroll_to_row`, if any.
    fn unfold_scroll_target(&mut self, tab: &str, group: &str, sub: Option<&str>) {
        self.cmp_mem.matrix_closed.remove(&(tab.to_string(), String::new()));
        self.cmp_mem.matrix_closed.remove(&(tab.to_string(), group.to_string()));
        if let Some(sub) = sub {
            self.cmp_mem.matrix_closed.remove(&(tab.to_string(), format!("{group}\0{sub}")));
        }
    }

    /// Accumulate shown and differing row counts per tab and per (tab, group) heading.
    fn build_matrix_tally<'a>(
        items: impl IntoIterator<Item = (&'a str, &'a str, bool)>,
    ) -> std::collections::HashMap<(String, String), (usize, usize)> {
        let mut tally: std::collections::HashMap<(String, String), (usize, usize)> = Default::default();
        for (tab, group, differs) in items {
            let d = usize::from(differs);
            for k in [(tab.to_string(), String::new()), (tab.to_string(), group.to_string())] {
                let e = tally.entry(k).or_default();
                e.0 += 1;
                e.1 += d;
            }
        }
        tally
    }

    /// Three-way summary counts, class filter, and merge/conflict buttons.
    fn three_way_bar_ui(
        &mut self,
        ui: &mut egui::Ui,
        rows: &[Row],
        info: &[RowInfo],
        tc: (Col, Col, Col),
        editable: (bool, bool),
        actions: &mut Vec<Action>,
    ) {
        let (editable_a, editable_b) = editable;
        let (tb, ta, tbb) = tc;
        let count = |k: Three| info.iter().filter(|x| x.class == Some(k)).count();
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Three-way:").strong().color(Src::Base.tone(ui.visuals())));
            ui.label(format!("{} changed in A, {} in B, {} the same change, {} conflicts", count(Three::AOnly), count(Three::BOnly), count(Three::Both), count(Three::Conflict)))
                .on_hover_text(format!("{} against {} and {}", self.col_name(tb), self.col_name(ta), self.col_name(tbb)));
            let r = egui::ComboBox::from_id_salt("three_filter").selected_text(self.cmp_mem.three_filter.label()).show_ui(ui, |ui| {
                full_width_combo_menu(ui, |ui| {
                    for f in [ThreeFilter::All, ThreeFilter::AOnly, ThreeFilter::BOnly, ThreeFilter::Both, ThreeFilter::Conflicts] {
                        if ui.selectable_value(&mut self.cmp_mem.three_filter, f, f.label()).changed() { self.cmp_mem.diff_cursor = None; self.cmp_mem.cmp_head = None; self.cmp_mem.cmp_kept = None; }
                    }
                });
            });
            named(r.response, "Rows shown in the three-way compare");
            if editable_a || editable_b {
                let merge_b_to_a = count(Three::BOnly);
                let merge_a_to_b = count(Three::AOnly);
                let conflicts = count(Three::Conflict);
                if editable_a && ui.add_enabled(merge_b_to_a > 0, egui::Button::new(format!("Merge B into A ({merge_b_to_a})"))).on_hover_text("Take every change B made where A kept the base value. Conflicts are left alone.").clicked() {
                    actions.extend(self.merge_rows_into(rows, tc, Three::BOnly, tbb, ta).0);
                    self.status = format!("{merge_b_to_a} of B's changes merged into A; save file A to keep them");
                }
                if editable_b && ui.add_enabled(merge_a_to_b > 0, egui::Button::new(format!("Merge A into B ({merge_a_to_b})"))).on_hover_text("Take every change A made where B kept the base value. Conflicts are left alone.").clicked() {
                    actions.extend(self.merge_rows_into(rows, tc, Three::AOnly, ta, tbb).0);
                    self.status = format!("{merge_a_to_b} of A's changes merged into B; save file B to keep them");
                }
                if editable_a && ui.add_enabled(conflicts > 0, egui::Button::new("Conflicts: take B")).on_hover_text("Where A and B changed a setting differently, use B's value in A").clicked() {
                    actions.extend(self.merge_rows_into(rows, tc, Three::Conflict, tbb, ta).0);
                    self.status = format!("{conflicts} conflicts resolved in A with B's values");
                }
                if editable_b && ui.add_enabled(conflicts > 0, egui::Button::new("Conflicts → B: take A")).on_hover_text("Where A and B changed a setting differently, use A's value in B").clicked() {
                    actions.extend(self.merge_rows_into(rows, tc, Three::Conflict, ta, tbb).0);
                    self.status = format!("{conflicts} conflicts resolved in B with A's values");
                }
                if editable_a && ui.add_enabled(conflicts > 0, egui::Button::new("Conflicts: take Base")).on_hover_text("Where A and B changed a setting differently, reset A to the base value").clicked() {
                    actions.extend(self.merge_rows_into(rows, tc, Three::Conflict, tb, ta).0);
                    self.status = format!("{conflicts} conflicts in A reset to the base values");
                }
                if editable_b && ui.add_enabled(conflicts > 0, egui::Button::new("Conflicts → B: take Base")).on_hover_text("Where A and B changed a setting differently, reset B to the base value").clicked() {
                    actions.extend(self.merge_rows_into(rows, tc, Three::Conflict, tb, tbb).0);
                    self.status = format!("{conflicts} conflicts in B reset to the base values");
                }
            }
        });
    }

    /// Shared O(N) pair picker for `Copy tab ▾`, `Copy group ▾`, and `Copy section ▾` headers in Compare.
    #[allow(clippy::too_many_arguments)]
    fn compare_scope_copy_menu_ui(
        &mut self,
        ui: &mut egui::Ui,
        id_salt: impl std::hash::Hash + std::fmt::Debug + Copy,
        cols: &[Col],
        editable_cols: &[bool],
        scope_rows: &[&Row],
        scope_label: &str,
        is_mymenu_tab: bool,
        actions: &mut Vec<Action>,
    ) {
        let col_specs: Vec<(String, bool)> = cols
            .iter()
            .enumerate()
            .map(|(i, c)| (self.col_name(*c), editable_cols[i]))
            .collect();
        let is_whole_mm = |fi: usize, ti: usize| -> bool {
            is_mymenu_tab
                && self.has_mymenu_page()
                && cols[fi].src != cols[ti].src
                && cols[fi].section == 0
                && cols[ti].section == 0
        };
        let chosen = crate::window::widgets::copy_pair_menu_ui(ui, id_salt, &col_specs, |fi, ti| {
            if is_whole_mm(fi, ti) {
                if cols.len() <= 2 {
                    Some(format!("Copy entire {scope_label}: {} → {}", col_specs[fi].0, col_specs[ti].0))
                } else {
                    Some(format!("→ {} (entire {scope_label})", col_specs[ti].0))
                }
            } else {
                None
            }
        });
        if let Some((fi, tis)) = chosen {
            let from = cols[fi];
            let fnm = &col_specs[fi].0;
            if tis.len() == 1 && is_whole_mm(fi, tis[0]) {
                let to = cols[tis[0]];
                let tnm = &col_specs[tis[0]].0;
                let mm_acts = self.copy_whole_mymenu(from, to);
                let cnt = mm_acts.len();
                actions.extend(mm_acts);
                self.status = format!("{scope_label} updated ({cnt} place(s) changed from {fnm} into {tnm})");
            } else {
                let mut total = 0usize;
                for &ti in &tis {
                    if is_whole_mm(fi, ti) {
                        let mm_acts = self.copy_whole_mymenu(from, cols[ti]);
                        total += mm_acts.len();
                        actions.extend(mm_acts);
                    } else {
                        total += self.copy_group_rows(scope_rows, from, cols[ti], actions);
                    }
                }
                self.status = if tis.len() == 1 {
                    format!("{total} row(s) in {scope_label} copied from {fnm} into {}", col_specs[tis[0]].0)
                } else {
                    format!("{total} row(s) in {scope_label} copied from {fnm} into {} columns", tis.len())
                };
            }
        }
    }

    /// Copy-all menu for standard column matrix view (columns).
    fn copy_all_menu_ui(
        &mut self,
        ui: &mut egui::Ui,
        cols: &[Col],
        editable_cols: &[bool],
        shown: &[&Row],
        actions: &mut Vec<Action>,
    ) {
        focused_menu_button(ui, "Copy all ▾", |ui| {
            let menu_id = ui.layer_id().id;
            ui.set_min_width(260.0);
            let has_cross_file = cols.iter().any(|a| cols.iter().enumerate().any(|(ti, b)| editable_cols[ti] && a.src != b.src));
            if cols.len() <= 2 {
                for from in cols {
                    for (ti, to) in cols.iter().enumerate() {
                        if !editable_cols[ti] || from == to {
                            continue;
                        }
                        let (fnm, tnm) = (self.col_name(*from), self.col_name(*to));
                        let lbl = format!("Copy shown rows ({}): {fnm} → {tnm}", shown.len());
                        let br = ui.button(lbl);
                        crate::window::widgets::focus_first_on_open(ui, menu_id, &br);
                        if br.clicked() {
                            let copied_n = self.copy_group_rows(shown, *from, *to, actions);
                            let mut msg = format!("{copied_n} row(s) copied from {fnm} into {tnm}");
                            if let Some(rem) = self.empty_dest_reminder(*to) {
                                msg.push(' ');
                                msg.push_str(&rem);
                            }
                            self.status = msg;
                            ui.close();
                        }
                        if ui.button(format!("Copy ALL settings: {fnm} → {tnm}")).on_hover_text(self.copy_all_tip()).clicked() {
                            let (acts, copied_n, skipped_pb) = self.copy_all_across_menus(*from, *to, self.cmp_mem.include_per_body_copy);
                            actions.extend(acts);
                            let mut msg = format!("{copied_n} row(s) copied from {fnm} into {tnm} across all menus");
                            if skipped_pb > 0 {
                                msg.push_str(&format!(" ({skipped_pb} per-body ID/calibration setting(s) preserved)"));
                            }
                            if let Some(rem) = self.empty_dest_reminder(*to) {
                                msg.push(' ');
                                msg.push_str(&rem);
                            }
                            self.status = msg;
                            ui.close();
                        }
                        if from.src != to.src && from.section == 0 && to.section == 0 && self.has_mymenu_page()
                            && ui.button(format!("Copy entire {}: {fnm} → {tnm}", self.schema.camera.text.my_menu_name())).clicked()
                        {
                            let mm_acts = self.copy_whole_mymenu(*from, *to);
                            let n = mm_acts.len();
                            actions.extend(mm_acts);
                            self.status = format!("{} updated ({n} place(s) changed from {fnm} into {tnm})", self.schema.camera.text.my_menu_name());
                            ui.close();
                        }
                    }
                }
            } else {
                let scope_id = ui.make_persistent_id("cmp_copy_all_scope_is_all");
                let mut copy_every_menu = ui.ctx().data(|d| d.get_temp::<bool>(scope_id)).unwrap_or(false);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Scope:").small().color(tone::weak(ui.visuals())));
                    if crate::window::widgets::toolbar_toggle_button(
                        ui,
                        !copy_every_menu,
                        format!("Shown rows ({})", shown.len()),
                        None,
                    )
                    .clicked()
                    {
                        copy_every_menu = false;
                        ui.ctx().data_mut(|d| d.insert_temp(scope_id, false));
                    }
                    if crate::window::widgets::toolbar_toggle_button(ui, copy_every_menu, "ALL settings", None)
                        .on_hover_text(self.copy_all_tip())
                        .clicked()
                    {
                        copy_every_menu = true;
                        ui.ctx().data_mut(|d| d.insert_temp(scope_id, true));
                    }
                });
                ui.separator();
                let col_specs: Vec<(String, bool)> = cols
                    .iter()
                    .enumerate()
                    .map(|(i, c)| (self.col_name(*c), editable_cols[i]))
                    .collect();
                if let Some((fi, tis)) = crate::window::widgets::copy_pair_menu_ui(ui, "cmp_copy_all_split", &col_specs, |_, _| None) {
                    let from = cols[fi];
                    let fnm = &col_specs[fi].0;
                    if copy_every_menu {
                        let mut total_copied = 0usize;
                        let mut skipped_total = 0usize;
                        let mut reminder: Option<String> = None;
                        for &ti in &tis {
                            let to = cols[ti];
                            let (acts, copied_n, skipped_pb) = self.copy_all_across_menus(from, to, self.cmp_mem.include_per_body_copy);
                            actions.extend(acts);
                            total_copied += copied_n;
                            skipped_total = skipped_total.max(skipped_pb);
                            if reminder.is_none() {
                                reminder = self.empty_dest_reminder(to);
                            }
                        }
                        let mut msg = if tis.len() == 1 {
                            format!("{total_copied} row(s) copied from {fnm} into {} across all menus", col_specs[tis[0]].0)
                        } else {
                            format!("{total_copied} row(s) copied from {fnm} into {} columns across all menus", tis.len())
                        };
                        if skipped_total > 0 {
                            msg.push_str(&format!(" ({skipped_total} per-body ID/calibration setting(s) preserved)"));
                        }
                        if let Some(rem) = reminder {
                            msg.push(' ');
                            msg.push_str(&rem);
                        }
                        self.status = msg;
                    } else {
                        let mut total_copied = 0usize;
                        let mut reminder: Option<String> = None;
                        for &ti in &tis {
                            let to = cols[ti];
                            total_copied += self.copy_group_rows(shown, from, to, actions);
                            if reminder.is_none() {
                                reminder = self.empty_dest_reminder(to);
                            }
                        }
                        let mut msg = if tis.len() == 1 {
                            format!("{total_copied} row(s) copied from {fnm} into {}", col_specs[tis[0]].0)
                        } else {
                            format!("{total_copied} row(s) copied from {fnm} into {} columns", tis.len())
                        };
                        if let Some(rem) = reminder {
                            msg.push(' ');
                            msg.push_str(&rem);
                        }
                        self.status = msg;
                    }
                }
            }
            if has_cross_file {
                ui.separator();
                let ui_ref = self.schema.camera.ui.as_ref();
                let pb_lbl = ui_ref.and_then(|u| u.per_body_label.as_deref()).unwrap_or("Include file name prefix & meter calibration");
                let pb_hover = ui_ref.and_then(|u| u.per_body_hover.as_deref()).unwrap_or("When off, Copy ALL settings preserves per-body identity and meter calibration settings on the destination file.");
                ui.checkbox(&mut self.cmp_mem.include_per_body_copy, pb_lbl)
                    .on_hover_text(pb_hover);
            }
            // Whole-set Recall / Register actions for all memory slots (dial & non-dial banks) in File A.
            if self.editable_src(Src::A)
                && self.src_has_section(Src::A, 0)
                && (1..self.n_sections_for(Src::A)).any(|s| self.src_has_section(Src::A, s))
            {
                ui.separator();
                let whole_title = if self.letters_in_use() { "Whole memory sets (File A)" } else { "Whole memory sets" };
                crate::window::widgets::focused_submenu_button(ui, whole_title, |ui, close| {
                    let max_s = self.n_sections_for(Src::A);
                    let present_a: Vec<usize> = (1..max_s).filter(|&s| self.src_has_section(Src::A, s)).collect();
                    let empty_tip = self.empty_memory_slot_tip();
                    crate::window::widgets::popup_scroll_area(ui, "cmp_whole_mem_sets", 260.0, |ui| {
                        for sec in present_a {
                            let (recall_lbl, recall_tip, recall_said) = self.recall_words(sec, "", "");
                            let (reg_lbl, reg_tip, reg_said) = self.register_words(sec, "", "");
                            let empty_unedited = self.col_is_unedited_empty(Col::a(sec));
                            if ui.add_enabled(!empty_unedited, egui::Button::new(recall_lbl))
                                .on_hover_text(if empty_unedited { empty_tip.as_str() } else { &recall_tip })
                                .clicked()
                            {
                                let mem_rows = self.memory_rows();
                                self.copying_over(mem_rows.iter());
                                for r in &mem_rows {
                                    actions.extend(self.copy_row(&r.2, Col::a(sec), Col::a(0)));
                                }
                                actions.extend(self.copy_memory_shoot_mode_actions(sec, 0, None));
                                self.pin_families(Some(sec), 0, actions);
                                self.status = recall_said;
                                *close = true;
                            }
                            if ui.button(reg_lbl).on_hover_text(reg_tip).clicked() {
                                let mem_rows = self.memory_rows();
                                self.copying_over(mem_rows.iter());
                                for r in &mem_rows {
                                    actions.extend(self.copy_row(&r.2, Col::a(0), Col::a(sec)));
                                }
                                actions.extend(self.copy_memory_shoot_mode_actions(0, sec, None));
                                self.pin_families(Some(0), sec, actions);
                                let mut msg = reg_said;
                                if let Some(rem) = self.empty_dest_reminder(Col::a(sec)) {
                                    msg.push(' ');
                                    msg.push_str(&rem);
                                }
                                self.status = msg;
                                *close = true;
                            }
                        }
                    });
                });
            }
        }).response.on_hover_text("Copy shown rows, all menus, whole My Menu, or memory sets between Compare columns");
    }

    pub(crate) fn matrix_view(&mut self, ui: &mut egui::Ui) -> Vec<Action> {
        let mut actions = Vec::new();
        // Compare is shown: an "Open in Edit" from before is over, whether ← Back to Compare or the Compare button came here
        self.cmp_mem.from_compare = None;
        if self.primary_doc().is_none() {
            ui.label("No file open.");
            self.cmp_mem.mm_rows.clear();
            return actions;
        }
        self.cmp_mem.cmp_bar_rows.borrow_mut().clear();
        self.cmp_mem.cmp_matrix_has_rows.set(false);
        self.cmp_mem.cmp_at_top_stop.set(false);
        self.compare_presets_bar(ui);
        self.column_picker(ui);
        self.reconcile_cmp_bar_focus();
        ui.label(RichText::new("The other columns are compared with the first: values that differ from it are shaded, edits are orange with a pencil, and — means that setting is not kept in that column. Arrows between columns copy values in the direction they point; click an editable value to change it; drag column headers (or use the ▾ menu / right-click) to reorder or remove columns.").small().color(tone::weak(ui.visuals())));
        ui.separator();
        if self.cols.len() < 2 {
            ui.label("Pick at least two columns.");
            self.cmp_mem.cmp_drag_col = None;
            self.cmp_mem.mm_rows.clear();
            return actions;
        }
        let cols = self.cols.clone();
        let any_mode = self.any_mode_col(&cols);
        let cmp_menu = (!any_mode).then(|| self.compare_menu()).flatten();
        // the rows of the Menu's entry chosen, in the camera's menu shown, each bound to the record for that menu
        let rows = self.compare_rows(cmp_menu.as_deref(), &self.compare_key(), &self.search);
        let editable_a = self.editable_src(Src::A);
        let editable_b = self.editable_src(Src::B);
        let three = self.three_cols();
        let diff_filter = self.diff_filter();
        let body_font = egui::TextStyle::Body.resolve(ui.style());
        let metrics_key = crate::MatrixMetricsKey {
            schema_gen: self.schema_gen,
            settings_len: self.schema.settings.len(),
            rows_ptr: std::rc::Rc::as_ptr(&rows) as usize,
            rows_len: rows.len(),
            doc_a: self.doc.as_ref().map(|d| (d.opened, d.rev)),
            doc_b: self.compare.as_ref().map(|d| (d.opened, d.rev)),
            base_sig: self.base.as_ref().map(|(_, c)| self.cached_base_signature(c)),
            cols: cols.clone(),
            cmp_menu: cmp_menu.clone(),
            search: self.search.clone(),
            diff_filter,
            three_filter: self.cmp_mem.three_filter,
            flags: (
                self.expert_mode_copies(),
                self.expert_hidden_settings(),
                self.allow_raw_edits,
                self.camera_layout(),
            ),
            cmp_kept: self.cmp_mem.cmp_kept.clone(),
            body_size_bits: body_font.size.to_bits(),
            applied_font: self.applied_font.clone(),
            files_key: self.rows_files_key(&self.search),
        };
        let (info, counts, name_w) = {
            let cached = self.caches.matrix_metrics_cache.borrow();
            if let Some((ref k, ref info, ref counts, nw)) = *cached {
                if *k == metrics_key {
                    (std::rc::Rc::clone(info), std::rc::Rc::clone(counts), nw)
                } else {
                    drop(cached);
                    let info = std::rc::Rc::new(rows.iter().map(|r| self.row_info(&cols, three, &r.2[0])).collect::<Vec<_>>());
                    let counts = std::rc::Rc::new((0..cols.len()).map(|i| info.iter().filter(|x| x.differs_at(i)).count()).collect::<Vec<_>>());
                    let nw = ui.fonts_mut(|f| {
                        rows.iter().enumerate()
                            .filter(|&(k, r)| {
                                let kept_k = self.cmp_mem.cmp_kept.as_ref().is_some_and(|(t, n)| r.0 == *t && r.2[0].key == *n);
                                let edited_k = diff_filter == DiffFilter::Diffs && info[k].edited.iter().any(|&e| e);
                                (diff_filter.keeps(info[k].differs) || edited_k || kept_k)
                                    && (info[k].class.is_none_or(|c| self.cmp_mem.three_filter.keeps(c)) || kept_k)
                            })
                            .map(|(_, r)| f.layout_no_wrap(self.compare_title(r), body_font.clone(), Color32::WHITE).size().x)
                            .fold(130.0_f32, f32::max)
                    }).min(460.0) + 2.0;
                    *self.caches.matrix_metrics_cache.borrow_mut() = Some((metrics_key, std::rc::Rc::clone(&info), std::rc::Rc::clone(&counts), nw));
                    (info, counts, nw)
                }
            } else {
                drop(cached);
                let info = std::rc::Rc::new(rows.iter().map(|r| self.row_info(&cols, three, &r.2[0])).collect::<Vec<_>>());
                let counts = std::rc::Rc::new((0..cols.len()).map(|i| info.iter().filter(|x| x.differs_at(i)).count()).collect::<Vec<_>>());
                let nw = ui.fonts_mut(|f| {
                    rows.iter().enumerate()
                        .filter(|&(k, r)| {
                            let kept_k = self.cmp_mem.cmp_kept.as_ref().is_some_and(|(t, n)| r.0 == *t && r.2[0].key == *n);
                            let edited_k = diff_filter == DiffFilter::Diffs && info[k].edited.iter().any(|&e| e);
                            (diff_filter.keeps(info[k].differs) || edited_k || kept_k)
                                && (info[k].class.is_none_or(|c| self.cmp_mem.three_filter.keeps(c)) || kept_k)
                        })
                        .map(|(_, r)| f.layout_no_wrap(self.compare_title(r), body_font.clone(), Color32::WHITE).size().x)
                        .fold(130.0_f32, f32::max)
                }).min(460.0) + 2.0;
                *self.caches.matrix_metrics_cache.borrow_mut() = Some((metrics_key, std::rc::Rc::clone(&info), std::rc::Rc::clone(&counts), nw));
                (info, counts, nw)
            }
        };
        // a row changed with Compare's picker stays shown until a filter changes (`cmp_kept`)
        let row_subs = Self::resolve_rows_sub_sections(&rows, self.schema.camera.ui.as_ref());
        let kept = |k: usize| self.cmp_mem.cmp_kept.as_ref().is_some_and(|(t, n)| rows[k].0 == *t && rows[k].2[0].key == *n);
        let picked: Vec<usize> = (0..rows.len())
            .filter(|&k| {
                let edited_k = diff_filter == DiffFilter::Diffs && info[k].edited.iter().any(|&e| e);
                diff_filter.keeps(info[k].differs) || edited_k || kept(k)
            })
            .filter(|&k| info[k].class.is_none_or(|c| self.cmp_mem.three_filter.keeps(c)) || kept(k))
            .collect();
        let shown: Vec<&Row> = picked.iter().map(|&k| &rows[k]).collect();
        let shown_info: Vec<&RowInfo> = picked.iter().map(|&k| &info[k]).collect();
        let shown_subs: Vec<Option<String>> = picked.iter().map(|&k| row_subs[k].clone()).collect();
        // back from Edit (← Back to Compare): the row the setting was opened from, under the cursor and in view
        if let Some((tab, key)) = self.cmp_mem.compare_row_to.take() {
            if let Some(i) = shown.iter().position(|r| r.0 == tab && r.2[0].key == key) {
                self.cmp_mem.diff_cursor = Some(i);
                self.cmp_mem.scroll_to_row = Some(i);
            }
        }
        // three-way summary, filter and merge buttons
        if let Some(tc) = three {
            self.three_way_bar_ui(ui, &rows, &info, tc, (editable_a, editable_b), &mut actions);
        }
        // difference cursor: Next / Previous over the rows shown that differ from the baseline, plus 2D matrix keyboard nav
        let diff_rows: Vec<usize> = shown_info.iter().enumerate().filter(|(_, x)| x.differs).map(|(i, _)| i).collect();
        self.step_diff_cursor(shown.len(), &diff_rows);
        self.apply_compare_nav(&shown, &shown_subs, cols.len());
        let editable_cols: Vec<bool> = cols.iter().map(|c| c.editable() && self.editable_src(c.src)).collect();
        let _ = diff_filter;
        let has_copy_all = editable_cols.iter().any(|&e| e);
        let bc_cursor = self.cmp_mem.diff_cursor.filter(|&i| i < shown.len());
        let bc_left = bc_cursor.and_then(|ri| self.adjacent_copy_pair(&cols, &shown[ri].2[0], true));
        let bc_right = bc_cursor.and_then(|ri| self.adjacent_copy_pair(&cols, &shown[ri].2[0], false));
        if self.cmp_mem.cmp_key_copy < 0 {
            if let (Some(ri), Some((from, to))) = (bc_cursor, bc_left) {
                actions.extend(self.copy_row(&shown[ri].2, from, to));
            }
        } else if self.cmp_mem.cmp_key_copy > 0 {
            if let (Some(ri), Some((from, to))) = (bc_cursor, bc_right) {
                actions.extend(self.copy_row(&shown[ri].2, from, to));
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::Label::new(format!("{} of {} settings shown", shown.len(), rows.len())).extend());
            // a search that finds settings only the memories keep with no memory of the menu among the columns: why none is shown
            if let Some(note) = self.compare_memory_note(cmp_menu.as_deref(), &self.search, &cols) {
                ui.label(RichText::new(note).small().color(tone::weak(ui.visuals())));
            }
            // the same as Cmd/Ctrl+Shift+↑ / ↓ (`fold_all`)
            let ctx = ui.ctx().clone();
            let keys = |s: &egui::KeyboardShortcut| format_shortcut(&ctx, s);
            if ui.button("Collapse all").on_hover_text(format!("Fold every tab and group; click a tab or group heading to open it ({})", keys(&KEY_COLLAPSE_ALL))).clicked() {
                self.fold_all(true);
            }
            if ui.button("Expand all").on_hover_text(format!("Open every tab and group ({})", keys(&KEY_EXPAND_ALL))).clicked() { self.fold_all(false); }
            if has_copy_all {
                self.copy_all_menu_ui(ui, &cols, &editable_cols, &shown, &mut actions);
            }
            let is_mac = is_mac_os(ui.ctx());
            let (left_sc, right_sc) = if is_mac { ("⌥←", "⌥→") } else { ("Alt+←", "Alt+→") };
            let left_tip = bc_left.map_or_else(
                || format!("Select a row with an editable left column to copy left ({left_sc})"),
                |(from, to)| format!("Copy selected row: {} → {} ({left_sc})", self.col_name(from), self.col_name(to)),
            );
            if ui.add_enabled(bc_left.is_some(), egui::Button::new("← Copy Left"))
                .on_hover_text(&left_tip)
                .on_disabled_hover_text(&left_tip)
                .clicked()
            {
                if let (Some(ri), Some((from, to))) = (bc_cursor, bc_left) {
                    actions.extend(self.copy_row(&shown[ri].2, from, to));
                }
            }
            let right_tip = bc_right.map_or_else(
                || format!("Select a row with an editable right column to copy right ({right_sc})"),
                |(from, to)| format!("Copy selected row: {} → {} ({right_sc})", self.col_name(from), self.col_name(to)),
            );
            if ui.add_enabled(bc_right.is_some(), egui::Button::new("Copy Right →"))
                .on_hover_text(&right_tip)
                .on_disabled_hover_text(&right_tip)
                .clicked()
            {
                if let (Some(ri), Some((from, to))) = (bc_cursor, bc_right) {
                    actions.extend(self.copy_row(&shown[ri].2, from, to));
                }
            }
            self.diff_nav_buttons_ui(ui, &diff_rows);
        });
        if self.cmp_mem.diff_step != 0 { ui.ctx().request_repaint(); }
        let matrix_focused = self.workspace_pane_focused(ui.ctx(), Focus::Items) && self.cmp_mem.cmp_bar_focus.is_none();
        let head_stroke = egui::Stroke::new(1.5_f32, if matrix_focused { tone::focus(ui.visuals()) } else { tone::weak(ui.visuals()) });
        let soft_scroll = self.cmp_mem.cmp_scroll_soft;
        if let Some(i) = self.cmp_mem.scroll_to_row {
            if let Some((t, g, _)) = shown.get(i).copied() {
                let sub = shown_subs.get(i).and_then(|s| s.as_deref());
                self.unfold_scroll_target(t, g, sub);
            }
        }
        let mut scroll_to = self.cmp_mem.scroll_to_row.take();
        if self.cmp_mem.cmp_nav_activate && self.cmp_mem.cmp_head.is_none() {
            if let Some(ri) = self.cmp_mem.diff_cursor {
                scroll_to = scroll_to.or(Some(ri));
            }
        }
        let cursor = self.cmp_mem.diff_cursor;
        // each tab's and group's settings shown, and how many of them differ, for the headings
        let tally = Self::build_matrix_tally(shown.iter().zip(&shown_info).map(|((t, g, _), x)| (t.as_str(), g.as_str(), x.differs)));
        // the change map's marks: every row shown, folded or not
        let marks: Vec<RowMark> = shown_info.iter().map(|x| x.mark).collect();
        let mut visible: Option<(usize, usize)> = None;
        // the setting, the 3-way tag, then the columns with a narrow gap between each two for the copy arrows
        let ncols = 2 * cols.len() + usize::from(three.is_some());
        // fixed column widths, so the columns stay put while rows off screen are skipped: the setting names' widest,
        // and one width for every value column (a longer value is cut short, in full on hover)
        let cell_w = 210.0;
        let (body_h, small_h, button_h) = ui.fonts_mut(|f| (
            f.row_height(&egui::TextStyle::Body.resolve(ui.style())),
            f.row_height(&egui::TextStyle::Small.resolve(ui.style())),
            f.row_height(&egui::TextStyle::Button.resolve(ui.style())),
        ));
        let stroke_pad = (ui.visuals().widgets.hovered.expansion + ui.visuals().widgets.hovered.bg_stroke.width).max(2.0);
        let btn_h = button_h + 2.0 * ui.spacing().button_padding.y + 2.0 * stroke_pad;
        let head_h = btn_h.max(body_h) + small_h + 10.0;
        let full_h = ui.spacing().interact_size.y.max(body_h + 4.0).max(Self::ARROW.y + 2.0);
        let group_h = full_h.max(btn_h);
        // a row's height as last drawn (at least `full_h`), for the rows off screen, which only keep their place
        let row_h = self.caches.matrix_row_h.get().max(full_h);
        let mut drawn_h = 0.0_f32;
        // a setting to open in Edit (its name clicked, or Open in Edit on a value of file A), in its mode & section
        let mut open_edit: Option<(Setting, Option<String>, usize)> = None;

        // a table with drag-resizable columns: the names' column starts at the widest name shown (as the grid
        // sized it) and every value column at one width; a dragged width is kept for the session (egui_extras' own
        // ui.data temp storage), and each column takes a drag down to a sliver, so the matrix stays usable in a
        // narrow window
        // the narrow column between two values holds their copy arrows: its width is what they allocate, and it is
        // layout, not data, so it never resizes
        let gap_w = |i: usize| Self::transfer_gutter_w(editable_cols[i - 1], editable_cols[i]);
        let mut col_rects: Vec<egui::Rect> = Vec::with_capacity(cols.len());
        let mut drag_start: Option<usize> = None;
        let active_drag = self.cmp_mem.cmp_drag_col.filter(|&i| i < cols.len());
        egui::ScrollArea::both().id_salt("cmp_matrix_scroll").auto_shrink([false, false]).show(ui, |ui| {
        let clip = ui.clip_rect();
        ui.scope(|ui| {
            let row_wash = tone::row_wash(ui.visuals(), matrix_focused);
            let normal_ink = ui.visuals().text_color();
            ui.visuals_mut().selection.bg_fill = row_wash;
            ui.visuals_mut().selection.stroke.color = normal_ink;
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 4.0);
            let mut t = TableBuilder::new(ui)
                .id_salt("matrix")
                .striped(true)
                .resizable(true)
                .vscroll(false)
                .column(Column::initial(name_w).clip(true).at_least(80.0));
            if three.is_some() {
                t = t.column(Column::initial(56.0).clip(true));
            }
            for i in 0..cols.len() {
                if i > 0 {
                    t = t.column(Column::exact(gap_w(i)).resizable(false));
                }
                t = t.column(Column::initial(cell_w + 8.0).clip(true).at_least(40.0));
            }
            t.header(head_h, |mut h| {
                h.col(|ui| { ui.horizontal(|ui| { ui.set_width(ui.max_rect().width()); ui.strong("Setting"); }); });
                if three.is_some() {
                    h.col(|ui| { ui.strong("Changes").on_hover_text("Against the base file. A: changed in A only; B: changed in B only; A=B: the same change in both; !: changed differently in each"); });
                }
                for (i, c) in cols.iter().enumerate() {
                    if i > 0 {
                        h.col(|ui| {
                            if gap_w(i) > 0.0 {
                                Self::transfer_gutter_bg(ui);
                                Self::transfer_gutter_header(ui, "⇄", "Transfer column: click ← or → to copy a setting between the adjacent columns");
                            }
                        });
                    }
                    h.col(|ui| {
                        col_rects.push(ui.max_rect());
                        let head = if i == 0 { "the others are compared with it".to_string() } else { format!("{} differ", counts[i]) };
                        let r = ui.vertical(|ui| {
                            ui.set_width(ui.max_rect().width());
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                let title_resp = ui.horizontal(|ui| {
                                    self.col_title(ui, *c);
                                }).response;
                                let drag = ui.interact(title_resp.rect, ui.make_persistent_id(("cmp_col_drag", i)), egui::Sense::drag())
                                    .on_hover_text(format!("{}\nDrag header to reorder; right-click for menu", self.col_hover_with_doc(*c)))
                                    .on_hover_cursor(if active_drag == Some(i) { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
                                if drag.drag_started() && cols.len() >= 2 {
                                    drag_start = Some(i);
                                }
                                focused_context_menu(&drag, |ui| self.col_header_menu(ui, *c, i, &cols, &editable_cols, &shown, has_copy_all, &mut actions));
                                focused_menu_button(ui, "▾", |ui| self.col_header_menu(ui, *c, i, &cols, &editable_cols, &shown, has_copy_all, &mut actions)).response
                                    .on_hover_text("Column actions: make baseline, move left/right, copy column, or remove");
                            });
                            ui.label(RichText::new(head).small().color(tone::weak(ui.visuals())));
                        }).response;
                        focused_context_menu(&r, |ui| self.col_header_menu(ui, *c, i, &cols, &editable_cols, &shown, has_copy_all, &mut actions));
                    });
                }
            })
                .body(|mut body| {
                    // Pre-group shown rows once in O(N) so each group/sub-section header's Copy action list avoids O(G * N) scans.
                    let mut by_tab: std::collections::HashMap<&str, Vec<&Row>> = Default::default();
                    let mut by_group: std::collections::HashMap<(&str, &str), Vec<&Row>> = Default::default();
                    let mut by_sub: std::collections::HashMap<(&str, &str, &str), Vec<&Row>> = Default::default();
                    let mut sub_tally: std::collections::HashMap<(&str, &str, &str), (usize, usize)> = Default::default();
                    for ((&r, x), sub_opt) in shown.iter().zip(&shown_info).zip(&shown_subs) {
                        by_tab.entry(r.0.as_str()).or_default().push(r);
                        by_group.entry((r.0.as_str(), r.1.as_str())).or_default().push(r);
                        if let Some(sub) = sub_opt.as_deref() {
                            by_sub.entry((r.0.as_str(), r.1.as_str(), sub)).or_default().push(r);
                            let e = sub_tally.entry((r.0.as_str(), r.1.as_str(), sub)).or_default();
                            e.0 += 1;
                            e.1 += usize::from(x.differs);
                        }
                    }
                    // tab, group and sub-section headings fold what is under them (a click opens or closes one)
                    let mut last_group = (String::new(), String::new());
                    let mut last_sub = String::new();
                    for (ri, (((tab, group, linked), x), sub_opt)) in shown.iter().zip(&shown_info).zip(&shown_subs).enumerate() {
                        let tab_key = (tab.clone(), String::new());
                        if *tab != last_group.0 {
                            let closed = self.cmp_mem.matrix_closed.contains(&tab_key);
                            let (n, d) = tally.get(&tab_key).copied().unwrap_or_default();
                            let on_head = self.cmp_mem.cmp_head.as_ref() == Some(&tab_key);
                            let mut head_rect: Option<egui::Rect> = None;
                            body.row(group_h, |mut tr| {
                                tr.col(|ui| {
                                    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), group_h), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                        let head = RichText::new(format!("{} {tab}", if closed { "⏵" } else { "⏷" })).strong().size(15.0).color(tab_ink(ui.visuals(), &self.schema.camera, tab));
                                        let r = ui.add(egui::Label::new(head).sense(egui::Sense::click())).on_hover_text("Click to fold or open the tab");
                                        head_rect = Some(r.rect);
                                        if soft_scroll && on_head {
                                            r.scroll_to_me(None);
                                        }
                                        if r.clicked() {
                                            if closed { self.cmp_mem.matrix_closed.remove(&tab_key); } else { self.cmp_mem.matrix_closed.insert(tab_key.clone()); }
                                            self.focus = Focus::Items;
                                            self.cmp_mem.cmp_head = Some(tab_key.clone());
                                        }
                                    });
                                });
                                if three.is_some() { tr.col(|_| {}); }
                                tr.col(|ui| {
                                    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), group_h), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                        ui.label(RichText::new(format!("{n} settings · {d} differ")).small().color(tone::weak(ui.visuals())));
                                        let tab_rows = by_tab.get(tab.as_str()).map(Vec::as_slice).unwrap_or(&[]);
                                        if has_copy_all && !tab_rows.is_empty() {
                                            let is_mm_tab = tab == self.schema.camera.text.my_menu_name();
                                            focused_menu_button(ui, "Copy tab ▾", |ui| {
                                                self.compare_scope_copy_menu_ui(
                                                    ui,
                                                    ("cmp_copy_tab", tab.as_str()),
                                                    &cols,
                                                    &editable_cols,
                                                    tab_rows,
                                                    tab,
                                                    is_mm_tab,
                                                    &mut actions,
                                                );
                                            }).response.on_hover_text(format!("Copy all shown rows in {tab} from one column to another"));
                                        }
                                    });
                                });
                                for _ in 0..ncols.saturating_sub(2 + usize::from(three.is_some())) { tr.col(|_| {}); }
                            });
                            if on_head && matrix_focused {
                                if let Some(hr) = head_rect {
                                    let ui = body.ui_mut();
                                    let clip = ui.clip_rect().shrink(0.5);
                                    let row = egui::Rect::from_min_max(
                                        egui::pos2((hr.left() - 4.0).max(clip.left()), (hr.top() - 2.0).max(clip.top())),
                                        egui::pos2(ui.max_rect().right().min(clip.right()), (hr.bottom() + 2.0).min(clip.bottom())),
                                    );
                                    if row.width() > 2.0 && row.height() > 2.0 {
                                        ui.painter().rect_stroke(row, 2.0, head_stroke, egui::StrokeKind::Inside);
                                    }
                                }
                            }
                            last_group = (tab.clone(), String::new());
                            last_sub.clear();
                        }
                        let tab_closed = self.cmp_mem.matrix_closed.contains(&tab_key);
                        let group_key = (tab.clone(), group.clone());
                        if !tab_closed && *group != last_group.1 {
                            let closed = self.cmp_mem.matrix_closed.contains(&group_key);
                            let (n, d) = tally.get(&group_key).copied().unwrap_or_default();
                            let grp_rows = by_group.get(&(tab.as_str(), group.as_str())).map(Vec::as_slice).unwrap_or(&[]);
                            let on_head = self.cmp_mem.cmp_head.as_ref() == Some(&group_key);
                            let mut head_rect: Option<egui::Rect> = None;
                            body.row(group_h, |mut tr| {
                                tr.col(|ui| {
                                    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), group_h), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                        let head = RichText::new(format!("   {} {group}", if closed { "⏵" } else { "⏷" })).strong().color(tab_ink(ui.visuals(), &self.schema.camera, tab));
                                        let r = ui.add(egui::Label::new(head).sense(egui::Sense::click())).on_hover_text("Click to fold or open the group");
                                        head_rect = Some(r.rect);
                                        if soft_scroll && on_head {
                                            r.scroll_to_me(None);
                                        }
                                        if r.clicked() {
                                            if closed { self.cmp_mem.matrix_closed.remove(&group_key); } else { self.cmp_mem.matrix_closed.insert(group_key.clone()); }
                                            self.focus = Focus::Items;
                                            self.cmp_mem.cmp_head = Some(group_key.clone());
                                        }
                                    });
                                });
                                if three.is_some() { tr.col(|_| {}); }
                                tr.col(|ui| {
                                    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), group_h), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                        ui.label(RichText::new(format!("{n} · {d} differ")).small().color(tone::weak(ui.visuals())));
                                        if has_copy_all && !grp_rows.is_empty() {
                                            focused_menu_button(ui, "Copy group ▾", |ui| {
                                                self.compare_scope_copy_menu_ui(
                                                    ui,
                                                    ("cmp_copy_grp", tab.as_str(), group.as_str()),
                                                    &cols,
                                                    &editable_cols,
                                                    grp_rows,
                                                    group,
                                                    false,
                                                    &mut actions,
                                                );
                                            }).response.on_hover_text(format!("Copy all shown rows in {group} from one column to another"));
                                        }
                                    });
                                });
                                for _ in 0..ncols.saturating_sub(2 + usize::from(three.is_some())) { tr.col(|_| {}); }
                            });
                            if on_head && matrix_focused {
                                if let Some(hr) = head_rect {
                                    let ui = body.ui_mut();
                                    let clip = ui.clip_rect().shrink(0.5);
                                    let row = egui::Rect::from_min_max(
                                        egui::pos2((hr.left() - 4.0).max(clip.left()), (hr.top() - 2.0).max(clip.top())),
                                        egui::pos2(ui.max_rect().right().min(clip.right()), (hr.bottom() + 2.0).min(clip.bottom())),
                                    );
                                    if row.width() > 2.0 && row.height() > 2.0 {
                                        ui.painter().rect_stroke(row, 2.0, head_stroke, egui::StrokeKind::Inside);
                                    }
                                }
                            }
                            last_group.1 = group.clone();
                            last_sub.clear();
                        }
                        let group_closed = self.cmp_mem.matrix_closed.contains(&group_key);
                        let mut sub_closed = false;
                        if !tab_closed && !group_closed {
                            if let Some(sub) = sub_opt.as_deref() {
                                let sub_key = (tab.clone(), format!("{group}\0{sub}"));
                                sub_closed = self.cmp_mem.matrix_closed.contains(&sub_key);
                                if sub != last_sub {
                                    let (sn, sd) = sub_tally.get(&(tab.as_str(), group.as_str(), sub)).copied().unwrap_or_default();
                                    let sub_rows = by_sub.get(&(tab.as_str(), group.as_str(), sub)).map(Vec::as_slice).unwrap_or(&[]);
                                    let on_head = self.cmp_mem.cmp_head.as_ref() == Some(&sub_key);
                                    let mut head_rect: Option<egui::Rect> = None;
                                    body.row(group_h, |mut tr| {
                                        tr.col(|ui| {
                                            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), group_h), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                                let head = RichText::new(format!("      {} {sub}", if sub_closed { "⏵" } else { "⏷" })).strong().color(tab_ink(ui.visuals(), &self.schema.camera, tab));
                                                let r = ui.add(egui::Label::new(head).sense(egui::Sense::click())).on_hover_text("Click to fold or open this section");
                                                head_rect = Some(r.rect);
                                                if soft_scroll && on_head {
                                                    r.scroll_to_me(None);
                                                }
                                                if r.clicked() {
                                                    if sub_closed { self.cmp_mem.matrix_closed.remove(&sub_key); } else { self.cmp_mem.matrix_closed.insert(sub_key.clone()); }
                                                    self.focus = Focus::Items;
                                                    self.cmp_mem.cmp_head = Some(sub_key.clone());
                                                }
                                            });
                                        });
                                        if three.is_some() { tr.col(|_| {}); }
                                        tr.col(|ui| {
                                            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), group_h), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                                ui.label(RichText::new(format!("{sn} · {sd} differ")).small().color(tone::weak(ui.visuals())));
                                                if has_copy_all && !sub_rows.is_empty() {
                                                    focused_menu_button(ui, "Copy section ▾", |ui| {
                                                        self.compare_scope_copy_menu_ui(
                                                            ui,
                                                            ("cmp_copy_sub", tab.as_str(), group.as_str(), sub),
                                                            &cols,
                                                            &editable_cols,
                                                            sub_rows,
                                                            sub,
                                                            false,
                                                            &mut actions,
                                                        );
                                                    }).response.on_hover_text(format!("Copy all shown rows in {sub} from one column to another"));
                                                }
                                            });
                                        });
                                        for _ in 0..ncols.saturating_sub(2 + usize::from(three.is_some())) { tr.col(|_| {}); }
                                    });
                                    if on_head && matrix_focused {
                                        if let Some(hr) = head_rect {
                                            let ui = body.ui_mut();
                                            let clip = ui.clip_rect().shrink(0.5);
                                            let row = egui::Rect::from_min_max(
                                                egui::pos2((hr.left() - 4.0).max(clip.left()), (hr.top() - 2.0).max(clip.top())),
                                                egui::pos2(ui.max_rect().right().min(clip.right()), (hr.bottom() + 2.0).min(clip.bottom())),
                                            );
                                            if row.width() > 2.0 && row.height() > 2.0 {
                                                ui.painter().rect_stroke(row, 2.0, head_stroke, egui::StrokeKind::Inside);
                                            }
                                        }
                                    }
                                    last_sub = sub.to_string();
                                }
                            } else {
                                last_sub.clear();
                            }
                        }
                        let s = &linked[0];
                        // a folded row is not drawn; its mark stays, so the change map and the difference cursor still count it
                        if tab_closed || group_closed || sub_closed {
                            continue;
                        }
                        // a row off screen only keeps its place (its height as last drawn), unless scrolled to or holding the active picker
                        let top = body.ui_mut().cursor().top();
                        let on_screen = top <= clip.bottom() + row_h && top + row_h >= clip.top() - row_h;
                        let row_has_picker = self.cmp_mem.cmp_picker_id.get().is_some_and(|pid| {
                            cursor == Some(ri) || cols.iter().any(|c| Self::picker_id(self.col_record(&cols, *c, s), *c) == pid)
                        });
                        if !on_screen && scroll_to != Some(ri) && !row_has_picker {
                            body.row(row_h, |mut tr| { for _ in 0..ncols { tr.col(|_| {}); } });
                            continue;
                        }
                        let on_cursor = cursor == Some(ri) && self.cmp_mem.cmp_head.is_none();
                        let title = self.compare_title(shown[ri]);
                        let mode_chip = (!any_mode).then(|| self.compare_mode_label(s, cmp_menu.as_deref())).flatten();
                        let name = if on_cursor { RichText::new(title).strong().color(body.ui_mut().visuals().strong_text_color()) } else { RichText::new(title) };
                        // the name is a link, underlined under the pointer: a click opens the setting in Edit, in the first
                        // column of file A that keeps it (else the live settings)
                        let first_a = cols.iter().find(|c| c.src == Src::A && self.col_present(&cols, **c, s)).copied()
                            .or_else(|| cols.iter().find(|c| c.editable() && self.col_present(&cols, **c, s)).copied());
                        let a_sec = first_a.map_or(0, |c| c.section);
                        let a_mode = first_a.and_then(|c| self.col_effective_menu(c).map(str::to_string));
                        body.row(full_h, |mut tr| {
                            tr.set_selected(on_cursor);
                            tr.col(|ui| {
                                if on_cursor {
                                    tone::paint_row_left_bar(ui, ui.clip_rect(), matrix_focused);
                                }
                                let name_r = ui.horizontal(|ui| {
                                    ui.set_width(ui.max_rect().width());
                                    ui.add_space(5.0);
                                    if let Some(ref m) = mode_chip {
                                        ui.label(RichText::new(format!("[{m}]")).small().color(tone::weak(ui.visuals())))
                                            .on_hover_text("Which shooting mode's copy this row shows");
                                    }
                                    let r = ui.add(egui::Label::new(name).truncate().selectable(false).sense(egui::Sense::click()));
                                    if r.hovered() {
                                        ui.painter().hline(r.rect.x_range(), r.rect.bottom(), egui::Stroke::new(1.0_f32, ui.visuals().text_color()));
                                    }
                                    let mut tip = String::new();
                                    let help_tip = self.setting_hover_help(s);
                                    if !help_tip.is_empty() {
                                        tip.push_str(&help_tip);
                                        tip.push_str("\n\n");
                                    }
                                    tip.push_str(&format!("{}\nClick to open it in Edit ({})", self.where_kept(s), self.schema.camera.target_name(a_sec)));
                                    as_button(r, &format!("Open {} in Edit", s.name))
                                        .on_hover_text(tip)
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                }).inner;
                                if name_r.clicked() {
                                    let open_rec = first_a.map(|fc| self.col_record(&cols, fc, s)).unwrap_or(s);
                                    open_edit = Some((open_rec.clone(), a_mode.clone(), a_sec));
                                }
                                drawn_h = drawn_h.max(name_r.rect.height());
                                if scroll_to == Some(ri) {
                                    name_r.scroll_to_me((!soft_scroll).then_some(egui::Align::Center));
                                }
                                if name_r.rect.intersects(clip) {
                                    visible = Some(match visible { None => (ri, ri), Some((a, _)) => (a, ri) });
                                }
                            });
                            if three.is_some() {
                                tr.col(|ui| {
                                    if let Some(c3) = x.class {
                                        let (tag, hover) = c3.tag();
                                        ui.label(RichText::new(tag).strong().color(c3.tone(ui.visuals()))).on_hover_text(hover);
                                    }
                                });
                            }
                            for (i, c) in cols.iter().enumerate() {
                                if i > 0 {
                                    tr.col(|ui| { actions.extend(self.gap_cell(ui, linked, cols[i - 1], *c)); });
                                }
                                tr.col(|ui| {
                                    let (v, stored, edited) = (x.vals[i], x.stored[i], x.edited[i]);
                                    let cell_s_owned = self.col_record(&cols, *c, s).clone();
                                    let cell_s = &cell_s_owned;
                                    let cell_linked_owned: Vec<Setting>;
                                    let cell_linked: &[Setting] = if any_mode {
                                        cell_linked_owned = linked.iter().map(|l| self.col_record(&cols, *c, l).clone()).collect();
                                        &cell_linked_owned
                                    } else {
                                        linked
                                    };
                                    let frac = self.combined_fraction(s);
                                    let shown_text = self.format_compare_cell(&cols, *c, cell_s, v, stored, frac.as_ref());
                                    let inactive_why = if stored && !edited {
                                        self.cell_inactive_why(&cols, *c, cell_s, cmp_menu.as_deref())
                                    } else {
                                        None
                                    };
                                    let is_inactive = inactive_why.is_some();
                                    let differs_here = x.differs_at(i) && !is_inactive;
                                    let text = if !stored {
                                        RichText::new("—").color(tone::weak(ui.visuals()))
                                    } else if is_inactive {
                                        RichText::new(shown_text).color(tone::weak(ui.visuals()))
                                    } else {
                                        RichText::new(shown_text)
                                    };
                                    // one line per cell: long values are cut short, the full text is on hover
                                    let w = ui.max_rect().width();
                                    let r = Self::value_cell_w(ui, text, differs_here, edited, Some(w)).interact(egui::Sense::click());
                                    if r.clicked() {
                                        self.focus = Focus::Items;
                                        self.cmp_mem.cmp_bar_focus = None;
                                        self.cmp_mem.cmp_bar_focus_id = None;
                                        self.cmp_mem.cmp_saved_bar = None;
                                        self.cmp_mem.cmp_head = None;
                                        self.cmp_mem.diff_cursor = Some(ri);
                                        self.cmp_mem.cmp_col = i;
                                    }
                                    if on_cursor && i == self.cmp_mem.cmp_col {
                                        let cell_stroke = if matrix_focused {
                                            egui::Stroke::new(1.5_f32, tone::focus(ui.visuals()))
                                        } else {
                                            egui::Stroke::new(1.0_f32, tone::weak(ui.visuals()))
                                        };
                                        let ring = r.rect.intersect(ui.clip_rect().shrink(0.5));
                                        if ring.width() > 1.0 && ring.height() > 1.0 {
                                            ui.painter().rect_stroke(ring, 2.0, cell_stroke, egui::StrokeKind::Inside);
                                        }
                                    }
                                    drawn_h = drawn_h.max(r.rect.height());
                                    if !stored {
                                        if on_cursor && i == self.cmp_mem.cmp_col && self.cmp_mem.cmp_nav_activate {
                                            self.cmp_mem.cmp_nav_activate = false;
                                            self.status = self.readonly_cell_why(*c, cell_s, false);
                                        }
                                        if r.hovered() {
                                            if let Some(m) = self.col_effective_menu(*c) {
                                                r.on_hover_text(format!("Not kept in {m} / {}", self.schema.camera.target_name(c.section)));
                                            }
                                        }
                                        return;
                                    }
                                    let col_editable = c.editable() && self.editable_src(c.src);
                                    let changeable = self.cell_editable(*c, cell_linked);
                                    let pick_id = Self::picker_id(cell_s, *c);
                                    let mut r = if changeable { r.on_hover_cursor(egui::CursorIcon::PointingHand) } else { r };
                                    if r.hovered() {
                                        let mut hover_parts: Vec<String> = Vec::new();
                                        let other_sys = if self.video_systems_note().is_some() {
                                            v.and_then(|vv| self.set_for(c.src)?.video_system()?.1.as_deref().and_then(|sys| cell_s.other_system(vv, Some(sys))))
                                        } else {
                                            None
                                        };
                                        if let Some(osys) = other_sys {
                                            hover_parts.push(format!("This value is offered under {osys}, not this file's video system"));
                                        }
                                        if let Some(why) = self.unnamed_why(cell_s, v) {
                                            hover_parts.push(why);
                                        }
                                        if let Some(ref why) = inactive_why {
                                            hover_parts.push(why.clone());
                                        }
                                        if edited {
                                            hover_parts.push(format!("was {}", self.col_was(*c, cell_s)));
                                        }
                                        if any_mode {
                                            let shared_cols: Vec<String> = cols.iter().enumerate()
                                                .filter(|&(j, oc)| j != i && self.col_present(&cols, *oc, s) && self.same_storage(&cols, *c, *oc, s))
                                                .map(|(_, oc)| self.col_name(*oc))
                                                .collect();
                                            if !shared_cols.is_empty() {
                                                hover_parts.push(format!("Uses the same camera record as {}", shared_cols.join(", ")));
                                            }
                                        }
                                        if c.editable() {
                                            if let Some((why, _)) = self.locked_why_for(c.src, cell_s, c.section) {
                                                hover_parts.push(why);
                                            }
                                            if let Some(why) = self.compare_why(cell_s) {
                                                hover_parts.push(why);
                                            }
                                            if let Some(why) = self.fraction_words(cell_s) {
                                                hover_parts.push(why);
                                            }
                                            if let Some((note, _)) = self.copy_note_bound_for(c.src, cell_s, c.section, &Bind::Menu) {
                                                hover_parts.push(note);
                                            }
                                        }
                                        if changeable {
                                            hover_parts.push("Click to change this value".into());
                                        }
                                        if !hover_parts.is_empty() {
                                            r = r.on_hover_text(hover_parts.join("\n"));
                                        }
                                    }
                                    let pending = changeable && ui.data_mut(|d| d.remove_temp::<bool>(pick_id.with("pending"))).is_some();
                                    let key_open = on_cursor && i == self.cmp_mem.cmp_col && self.cmp_mem.cmp_nav_activate;
                                    if key_open {
                                        self.cmp_mem.cmp_nav_activate = false;
                                    }
                                    if changeable && (r.clicked() || pending || key_open) {
                                        Self::open_compare_picker(ui, pick_id, r.clicked());
                                        self.cmp_mem.cmp_picker_id.set(Some(pick_id));
                                        self.detail_nav.detail_cursor.set(None);
                                        self.detail_nav.detail_scroll_cursor.set(true);
                                        ui.data_mut(|d| d.insert_temp(pick_id.with("focus_input"), true));
                                    } else if key_open && !changeable {
                                        self.status = self.readonly_cell_why(*c, cell_s, stored);
                                    }
                                    if changeable && self.compare_picker(ui, pick_id, &r, *c, cell_linked, &mut actions) {
                                        self.cmp_mem.cmp_kept = Some((tab.clone(), s.key.clone()));
                                    }
                                    let targets = self.copy_targets(*c, s);
                                    let can_copy = !targets.is_empty();
                                    let open_here = c.src == Src::A;
                                    let sw_opt = any_mode
                                        .then(|| self.share_switch_of_for(c.src, cell_s, c.section))
                                        .flatten()
                                        .filter(|sw| sw.editable);
                                    if !can_copy && !changeable && !edited && !open_here && !c.editable() && sw_opt.is_none() { return; }
                                    let r = if can_copy { r.on_hover_text_at_pointer("Right-click to put this value into another column") } else { r };
                                    focused_context_menu(&r, |ui| {
                                        if can_copy {
                                            ui.label(RichText::new(format!("Copy {} from {}", s.name, self.col_name(*c))).color(tone::weak(ui.visuals())).small());
                                            if let Some(w) = self.fraction_words(s) {
                                                ui.label(RichText::new(w).color(tone::weak(ui.visuals())).small());
                                            }
                                            crate::window::widgets::popup_scroll_area(ui, ("cmp_cell_copy", &s.key, i), 210.0, |ui| {
                                                for tg in &targets {
                                                    let arrow = if cols.iter().position(|px| px == tg).is_some_and(|p| p < i) { "◀" } else { "▶" };
                                                    let name = self.col_name(*tg);
                                                    if ui.button(format!("{arrow} {name}")).on_hover_text(format!("Put this value into {name}")).clicked() {
                                                        actions.extend(self.copy_row(linked, *c, *tg)); ui.close();
                                                    }
                                                }
                                            });
                                            if targets.len() > 1 {
                                                let names = targets.iter().map(|tg| self.col_name(*tg)).collect::<Vec<_>>().join(", ");
                                                if ui.button(format!("Copy to all ({} columns)", targets.len())).on_hover_text(format!("Put this value into {names}")).clicked() {
                                                    for tg in &targets { actions.extend(self.copy_row(linked, *c, *tg)); }
                                                    ui.close();
                                                }
                                            }
                                            ui.separator();
                                        }
                                        if changeable && ui.button("Change…").on_hover_text("Choose another value here, as in Edit").clicked() {
                                            ui.data_mut(|d| d.insert_temp(pick_id.with("pending"), true));
                                            ui.ctx().request_repaint();
                                            ui.close();
                                        }
                                        if open_here && ui.button(format!("Open in Edit: {}", self.col_name(*c))).on_hover_text("Open this setting in Edit, in this column's set").clicked() {
                                            open_edit = Some((cell_s.clone(), self.col_effective_menu(*c).map(str::to_string), c.section));
                                            ui.close();
                                        }
                                        if edited {
                                            let (words, acts) = self.cell_revert_for(cell_linked, *c);
                                            if ui.button(words).clicked() {
                                                actions.extend(acts);
                                                ui.close();
                                            }
                                        }
                                        if col_editable {
                                            if let Some((words, fix)) = self.put_back_choice_for(cell_linked, *c) {
                                                if ui.button(words).clicked() { actions.extend(fix); ui.close(); }
                                            }
                                        }
                                        if let Some(sw) = &sw_opt {
                                            ui.separator();
                                            let next_v = if sw.separate { sw.shared_val } else { sw.separate_val };
                                            if ui.button(format!("Switch {} to {}", sw.name, sw.next_label)).clicked() {
                                                let act = Action::Set(c.section, sw.slot, next_v);
                                                actions.push(if c.src == Src::B { Action::For(Src::B, Box::new(act)) } else { act });
                                                ui.close();
                                            }
                                        }
                                        if c.editable() && !col_editable {
                                            ui.label(self.with_active_ref_why(c.src));
                                        }
                                    });
                                });
                            }
                        });
                    }
                });
        });
        });
        if let Some(i) = drag_start {
            self.cmp_mem.cmp_drag_col = Some(i);
        }
        if ui.input(|inp| inp.key_pressed(egui::Key::Escape)) {
            self.cmp_mem.cmp_drag_col = None;
        }
        if let Some(from) = self.cmp_mem.cmp_drag_col {
            if from < cols.len() && col_rects.len() == cols.len() {
                let ctx = ui.ctx().clone();
                let pos = ctx.pointer_interact_pos().or_else(|| ctx.pointer_latest_pos());
                let target = pos.map_or(from, |p| {
                    col_rects.iter().position(|r| r.x_range().contains(p.x)).unwrap_or_else(|| {
                        if p.x < col_rects[0].left() { 0 } else { cols.len() - 1 }
                    })
                });
                let layer = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("cmp_col_drag_overlay")));
                let v = ui.visuals().clone();
                layer.rect_filled(col_rects[from], 2.0, v.selection.bg_fill.gamma_multiply(0.35));
                if target != from {
                    let line_x = if target < from { col_rects[target].left() } else { col_rects[target].right() };
                    let y_range = col_rects[target].y_range();
                    layer.line_segment(
                        [egui::pos2(line_x, y_range.min), egui::pos2(line_x, y_range.max)],
                        egui::Stroke::new(3.0_f32, v.selection.stroke.color),
                    );
                }
                if let Some(p) = pos {
                    let label = self.col_name(cols[from]);
                    let font_id = egui::TextStyle::Body.resolve(ui.style());
                    let galley = ctx.fonts_mut(|f| f.layout_no_wrap(label, font_id, v.strong_text_color()));
                    let pill = egui::Rect::from_min_size(p + egui::vec2(12.0, -14.0), galley.size() + egui::vec2(14.0, 8.0));
                    layer.rect(pill, 4.0, tone::boxed(&v), egui::Stroke::new(1.0_f32, v.selection.stroke.color), egui::StrokeKind::Outside);
                    layer.galley(pill.min + egui::vec2(7.0, 4.0), galley, v.strong_text_color());
                }
                if !ctx.input(|inp| inp.pointer.primary_down()) {
                    if target != from {
                        self.move_col(from, target);
                    }
                    self.cmp_mem.cmp_drag_col = None;
                }
            } else {
                self.cmp_mem.cmp_drag_col = None;
            }
        }
        if drawn_h > 0.0 { self.caches.matrix_row_h.set(drawn_h); }
        self.cmp_mem.mm_rows = marks;
        self.cmp_mem.mm_visible = visible;
        if let Some((s, mode_opt, section)) = open_edit {
            let ret_tab = self.cmp_mem.diff_cursor.and_then(|i| shown.get(i)).map(|r| r.0.clone());
            if let Some(m) = mode_opt {
                self.set_menu(&m);
            }
            self.open_in_edit_from_compare(&s, section);
            if let (Some(t), Some(fc)) = (ret_tab, self.cmp_mem.from_compare.as_mut()) {
                fc.row.0 = t;
            }
        }
        actions
    }

    fn with_active_ref_why(&self, src: Src) -> String {
        if src == Src::A { return self.view_only_why(false); }
        let Some(d) = self.doc_for(src) else { return "No file is open.".into() };
        format!("View only: firmware {} has not been checked yet. \"Edit anyway…\" next to {} turns it on.", d.edited.firmware(), src.letter())
    }

    /// The popup of Compare's picker for setting `s`'s row in column `c` (`c.src`, `c.section`, `c.mode`): one per
    /// cell, the same from frame to frame wherever the row is drawn.
    pub(crate) fn picker_id(s: &Setting, c: Col) -> egui::Id {
        egui::Id::unique(("cmp_pick", s.key.as_str(), c.src, c.section, c.mode))
    }

    /// Open Compare's picker `id` (`toggle`: a click on its cell opens or closes it), the number or text typed in it
    /// before forgotten.
    pub(crate) fn open_compare_picker(ui: &mut egui::Ui, id: egui::Id, toggle: bool) {
        ui.data_mut(|d| {
            d.remove::<(Option<i64>, i64)>(id.with("num"));
            d.remove::<(String, String)>(id.with("text"));
        });
        if toggle { egui::Popup::toggle_id(ui.ctx(), id); } else { egui::Popup::open_id(ui.ctx(), id); }
    }

    /// Compare's picker for a value of file A or file B, under its cell (`cell` clicked, or its menu's "Change…").
    pub(crate) fn compare_picker(&self, ui: &mut egui::Ui, id: egui::Id, cell: &egui::Response, c: Col, linked: &[Setting], actions: &mut Vec<Action>) -> bool {
        let (Some(doc), Some(s)) = (self.doc_for(c.src), linked.first()) else { return false };
        let section = c.section;
        let wrap = |a: Action| if c.src == Src::B { Action::For(Src::B, Box::new(a)) } else { a };
        let n = actions.len();
        let (cur, orig) = (doc.value(section, s.slot()), doc.original_value(section, s.slot()));
        if egui::Popup::is_id_open(ui.ctx(), id) {
            self.cmp_mem.cmp_picker_id.set(Some(id));
        } else if self.cmp_mem.cmp_picker_id.get() == Some(id) {
            self.cmp_mem.cmp_picker_id.set(None);
        }
        let mut close = false;
        popup_below_widget(ui, id, cell, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
            let want_focus = ui.data_mut(|d| d.remove_temp::<bool>(id.with("focus_input"))).is_some();
            let is_cat = s.text.is_none()
                && self.edit_range_for(c.src, section, s).is_none()
                && s.values.len() >= 2
                && self.has_categorized_picker(c.src, section, s, cur);
            ui.set_min_width(if is_cat { 480.0 } else { 240.0 });
            ui.set_max_width(if is_cat { 580.0 } else { 420.0 });
            ui.label(RichText::new(&s.name).strong());
            ui.label(RichText::new(format!("{} · {}", c.src.letter(), self.schema.camera.target_name(section))).small().color(tone::weak(ui.visuals())));
            self.unnamed_line(ui, s, cur);
            let changed;
            if let Some(rule) = &s.text {
                let text_of = |cs: &CamSet| cs.sections.get(section).and_then(|sec| sec.get(s.id)).and_then(|r| r.text()).unwrap_or_default();
                let (now, was) = (text_of(&doc.edited), text_of(&doc.original));
                changed = now != was;
                // what is typed belongs to the text it was typed over: an undo or an edit elsewhere starts it afresh
                let key = id.with("text");
                let mut buf = ui.data(|d| d.get_temp::<(String, String)>(key)).filter(|(over, _)| *over == now).map_or_else(|| now.clone(), |(_, b)| b);
                let mut apply = false;
                ui.horizontal(|ui| {
                    let resp = named(ui.add(egui::TextEdit::singleline(&mut buf).desired_width(180.0).char_limit(rule.max_len)), &s.name);
                    if want_focus {
                        resp.request_focus();
                    }
                    if rule.uppercase {
                        buf = buf.to_uppercase();
                    }
                    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let ok = rule.check(&buf).is_ok() && buf != now;
                    apply = ui.add_enabled(ok, egui::Button::new("Apply")).clicked() || (ok && resp.lost_focus() && enter);
                    if !ok && buf == now && resp.lost_focus() && enter {
                        close = true;
                    }
                });
                if let Err(e) = rule.check(&buf) {
                    ui.label(RichText::new(e).small().color(tone::bad(ui.visuals())));
                }
                if apply {
                    actions.push(wrap(Action::SetText(section, s.id, buf.clone())));
                    close = true;
                }
                ui.data_mut(|d| d.insert_temp(key, (now, buf)));
                if changed {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("was {was}")).small().color(tone::weak(ui.visuals())));
                        if ui.small_button("Revert").clicked() {
                            actions.push(wrap(Action::Revert(section, (s.id, None))));
                            close = true;
                        }
                    });
                }
                return;
            }
            changed = cur != orig;
            if let (Some((lo, hi)), Some(now)) = (self.edit_range_for(c.src, section, s), cur) {
                let step = s.step.unwrap_or(1).max(1);
                let key = id.with("num");
                let mut v = ui.data(|d| d.get_temp::<(Option<i64>, i64)>(key)).filter(|(over, _)| *over == cur).map_or(now, |(_, v)| v);
                if !typing(ui.ctx()) {
                    let d = self.detail_nav.detail_key_step.replace(0);
                    let dx = self.cmp_mem.cmp_picker_x_step.replace(0);
                    let delta = (-d) + dx;
                    if delta != 0 {
                        let next = (v as i128).saturating_add((delta as i128) * (step as i128));
                        v = next.clamp(lo as i128, hi as i128) as i64;
                    }
                }
                let mut apply = false;
                let h = ui.spacing().interact_size.y
                    .max(ui.text_style_height(&egui::TextStyle::Button) + 2.0 * ui.spacing().button_padding.y);
                ui.scope(|ui| {
                    ui.spacing_mut().interact_size.y = h;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.set_min_height(h);
                        if named(ui.add_enabled(v.saturating_sub(step) >= lo, egui::Button::new(" − ").min_size(egui::vec2(h, h))), &format!("{}: one step down", s.name)).clicked() {
                            v = v.saturating_sub(step);
                        }
                        let resp = named(ui.add(number_box(s, &mut v, lo, hi, step)), &s.name);
                        if named(ui.add_enabled(v.saturating_add(step) <= hi, egui::Button::new(" + ").min_size(egui::vec2(h, h))), &format!("{}: one step up", s.name)).clicked() {
                            v = v.saturating_add(step);
                        }
                        apply = ui.button("OK").clicked() || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                    });
                });
                if !typing(ui.ctx()) && self.detail_nav.detail_key_activate.replace(false) {
                    apply = true;
                }
                ui.label(RichText::new(range_words(s, lo, hi, step)).small().color(tone::weak(ui.visuals())));
                let snapped = snap_to_step(v, lo, hi, step);
                if apply {
                    if snapped != now {
                        actions.push(wrap(Action::Set(section, s.slot(), snapped)));
                    }
                    close = true;
                }
                ui.data_mut(|d| d.insert_temp(key, (cur, v)));
            } else if s.values.len() >= 2 {
                let hidden = s.hidden_unproved(self.allow_unobserved);
                if hidden > 0 && self.expert_tech_details() {
                    ui.label(RichText::new(super::detail::hidden_words(hidden)).small().color(tone::weak(ui.visuals())));
                }
                self.not_offered_ui(ui, s);
                if is_cat {
                    if let Some((v, last)) = self.option_choice_ui_for(ui, c.src, section, s, crate::pages::detail::ChoiceOpts { cur, orig, can_edit: true, weak: false }) {
                        if Some(v) != cur {
                            actions.push(wrap(Action::Set(section, s.slot(), v)));
                        }
                        close = last;
                    }
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt(id.with("list"))
                        .max_height(360.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            if let Some((v, last)) = self.option_choice_ui_for(ui, c.src, section, s, crate::pages::detail::ChoiceOpts { cur, orig, can_edit: true, weak: false }) {
                                if Some(v) != cur {
                                    actions.push(wrap(Action::Set(section, s.slot(), v)));
                                }
                                close = last;
                            }
                        });
                }
            }
            if changed {
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("was {}", Self::describe(s, orig))).small().color(tone::weak(ui.visuals())));
                    if ui.small_button("Revert").clicked() {
                        actions.push(wrap(Action::Revert(section, s.slot())));
                        close = true;
                    }
                });
                if let Some(reason) = cur.and_then(|v| s.acceptance(v)) {
                    ui.label(RichText::new(format!("⚠ {reason}")).small().color(tone::caution(ui.visuals())));
                }
            }
            if linked.len() > 1 && self.expert_tech_details() {
                ui.label(RichText::new("The camera keeps this setting in more than one place; changing it here changes them all together.").small().color(tone::weak(ui.visuals())));
            }
        });
        if close {
            egui::Popup::close_all(ui.ctx());
            self.cmp_mem.cmp_picker_id.set(None);
            self.detail_nav.detail_cursor.set(None);
        }
        actions.len() > n
    }
}

#[cfg(test)]
pub(crate) mod screen_reader_tests {
    use super::*;
    use egui::accesskit::Role;

    /// What a screen reader is told about the window once it has settled (two frames): each named control's role and
    /// name.
    fn spoken(app: &mut App) -> Vec<(Role, String)> {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| app.run_root_ui(ui));
        let out = ctx.run_ui(egui::RawInput::default(), |ui| app.run_root_ui(ui));
        let tree = out.platform_output.accesskit_update.expect("the window tells screen readers what it shows");
        tree.nodes.iter().filter_map(|(_, n)| n.label().map(|l| (n.role(), l.to_string()))).collect()
    }

    fn has(said: &[(Role, String)], role: Role, name: &str) -> bool {
        said.iter().any(|(r, l)| *r == role && l == name)
    }

    /// The window's controls are named for screen readers where egui names none: the welcome cards, the search box,
    /// the Main page's tiles, Settings' symbol buttons.
    #[test]
    fn controls_are_named_for_screen_readers() {
        let mut app = App::new(vec![], Prefs::default());
        let said = spoken(&mut app);
        assert!(has(&said, Role::Button, "Explore a sample") && has(&said, Role::Button, "Open a settings file"), "{said:?}");
        app.open_sample_now();
        app.view = View::Main;
        let said = spoken(&mut app);
        assert!(has(&said, Role::TextInput, "Search settings, groups or values"), "{said:?}");
        let tile = app.schema.camera.main_tiles.as_ref().and_then(|t| t.0.first()).and_then(|s| s.tiles.first()).map(|t| t.caption.clone()).unwrap();
        assert!(said.iter().any(|(r, l)| *r == Role::Button && l.starts_with(&format!("{tile}: "))), "a Main tile: {said:?}");
        // Settings: the text size's − and + by what they do
        app.show_settings = true;
        let said = spoken(&mut app);
        assert!(has(&said, Role::Button, "Smaller text") && has(&said, Role::Button, "Larger text"), "{said:?}");
        assert!(said.iter().all(|(_, l)| !l.trim().is_empty()));
        // the camera's menus, where the definition lists them: a button per menu by its name, in Edit and in Compare
        // (their pressed state: `menus_window_tests`)
        let (mut app, dir, user) = crate::test_support::sample_app("named_menus", Some(crate::test_support::stub_menus));
        for mode in [Mode::Edit, Mode::Compare] {
            app.mode = mode;
            let said = spoken(&mut app);
            for m in app.menus().to_vec() {
                assert!(has(&said, Role::Button, &m.name), "{}: {said:?}", m.name);
            }
        }
        crate::test_support::done(&dir, &user);
    }

    #[test]
    fn welcome_samples_panel_toggles_inline_beside_recent_files() {
        use egui::accesskit::{Action as Ak, ActionRequest, NodeId};
        let mut prefs = Prefs::default();
        prefs.recent.push("/tmp/CAMSET01.DAT".into());
        let mut app = App::new(vec![], prefs);
        let (verified, mixed, draft) = app.sample_groups_by_tier();
        assert!(!verified.is_empty() && !mixed.is_empty() && !draft.is_empty(), "shipped verified, partly verified, and draft samples present");
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let run = |app: &mut App, events: Vec<egui::Event>| {
            let out = ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| app.run_root_ui(ui));
            out.platform_output.accesskit_update
                .map(|t| t.nodes.iter().filter_map(|(id, n)| n.label().or(n.value()).map(|l| (*id, n.role(), l.to_string()))).collect::<Vec<_>>())
                .unwrap_or_default()
        };
        let click = |target: NodeId| vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: target, data: None })];
        let esc = || vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }];

        let _ = run(&mut app, vec![]);
        let said = run(&mut app, vec![]);
        assert!(said.iter().any(|(_, _, l)| l == "Recent files"), "Recent files shown on welcome page: {said:?}");
        assert!(!said.iter().any(|(_, _, l)| l == "Explore a sample camera" || l == "Sample cameras" || l == "Draft — view-only"),
            "welcome page omits sample list until toggled: {said:?}");
        let sample_card = said.iter().find(|(_, r, l)| *r == Role::Button && l == "Explore a sample")
            .expect("Explore a sample welcome card").0;

        let _ = run(&mut app, click(sample_card));
        assert!(app.show_samples && app.doc.is_none() && app.on_welcome() && !app.modal_open(),
            "clicking card expands inline Sample cameras links without opening a modal");
        let said = run(&mut app, vec![]);
        assert!(said.iter().any(|(_, _, l)| l == "Recent files"), "Recent files remains beside Sample cameras");
        assert!(said.iter().any(|(_, _, l)| l == "Sample cameras"), "inline Sample cameras heading shown");
        assert!(!said.iter().any(|(_, r, l)| *r == Role::Window && l == "Sample cameras"),
            "no floating Sample cameras popup window opens on welcome page: {said:?}");
        assert!(!said.iter().any(|(_, r, l)| *r == Role::Button && l == "Open"),
            "inline Sample cameras renders links like Recent files, not Open buttons: {said:?}");
        let v = &verified[0];
        let m = &mixed[0];
        let d = &draft[0];
        let vlabel = format!("{} (fw {})", v.words, v.firmware);
        let mlabel = format!("{} (fw {})", m.words, m.firmware);
        let dlabel = format!("{} (fw {})", d.words, d.firmware);
        assert!(said.iter().any(|(_, r, l)| *r == Role::Link && *l == vlabel), "missing verified sample link {}: {said:?}", v.model);
        assert!(said.iter().any(|(_, r, l)| *r == Role::Link && *l == mlabel), "missing partly verified sample link {}: {said:?}", m.model);
        assert!(said.iter().any(|(_, r, l)| *r == Role::Link && *l == dlabel), "missing draft sample link {}: {said:?}", d.model);

        let sample_card = said.iter().find(|(_, r, l)| *r == Role::Button && l == "Explore a sample").unwrap().0;
        let _ = run(&mut app, click(sample_card));
        assert!(!app.show_samples, "clicking Explore a sample again collapses inline links");

        app.show_samples = true;
        let _ = run(&mut app, vec![]);
        let _ = run(&mut app, esc());
        assert!(!app.show_samples, "Escape closes inline Sample cameras links");

        app.show_samples = true;
        let said = run(&mut app, vec![]);
        let open_verified = said.iter().find(|(_, r, l)| *r == Role::Link && *l == vlabel).unwrap().0;
        let _ = run(&mut app, click(open_verified));
        assert!(!app.show_samples, "opening a sample closes Sample cameras links");
        let doc = app.doc.as_ref().expect("sample opened");
        assert_eq!(doc.original.model(), v.model.as_str());
    }

    /// The status bar names the editor and its short version at its right end, on the welcome page (the only version
    /// there) and with a file open. It is the one version that can be clicked, wherever the window is (the welcome page,
    /// a file open, any Settings tab, Changes open), and a click opens Settings on its last tab, About, whether Settings
    /// was closed or open on another tab. About gives the version (and the build, when there is one), the system, the cameras it works with by
    /// firmware, the camera link program, the licence, the project's pages as links, and the ways to the changes, the
    /// licences and a copy of the details. There is no About window and no other way in: Settings' foot names where the
    /// settings are kept, and none of About's lines or buttons.
    #[test]
    fn the_status_bar_version_opens_about() {
        use egui::accesskit::{Action as Ak, ActionRequest, NodeId};
        let label = format!("Camset Editor {}", version_short());
        let mut app = App::new(vec![], Prefs::default());
        let said = spoken(&mut app);
        assert!(has(&said, Role::Button, &label), "on the welcome page: {said:?}");
        // the window run frame by frame; a label's words are its value, a control's its name
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        // what the window asked the system for: a page opened in the browser, a text put on the clipboard
        let (opened, copied) = (std::cell::RefCell::new(Vec::new()), std::cell::RefCell::new(Vec::new()));
        let run = |app: &mut App, events: Vec<egui::Event>| {
            let out = ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| app.run_root_ui(ui));
            for c in &out.platform_output.commands {
                match c {
                    egui::OutputCommand::OpenUrl(o) => opened.borrow_mut().push(o.url.clone()),
                    egui::OutputCommand::CopyText(t) => copied.borrow_mut().push(t.clone()),
                    _ => {}
                }
            }
            out.platform_output.accesskit_update.map(|t| t.nodes.iter().filter_map(|(id, n)| n.label().or(n.value()).map(|l| (*id, n.role(), l.to_string()))).collect::<Vec<_>>()).unwrap_or_default()
        };
        let click = |target: NodeId| vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: target, data: None })];
        // what can be clicked and names the version: a button or a link whose words hold it
        let versions = |said: &[(NodeId, Role, String)]| said.iter().filter(|(_, r, l)| matches!(r, Role::Button | Role::Link) && l.contains(version_short())).map(|(id, _, l)| (*id, l.clone())).collect::<Vec<_>>();
        let only_the_bar = |v: &[(NodeId, String)]| v.len() == 1 && v[0].1 == label;
        let _ = run(&mut app, vec![]);
        let said = run(&mut app, vec![]);
        // on the welcome page the status bar's version is the only one: no line of its own in the middle
        assert!(!said.iter().any(|(_, _, l)| l.contains(version_short()) && *l != label), "on the welcome page: {said:?}");
        assert!(!said.iter().any(|(_, _, l)| l.contains("Works with:")), "Welcome omits Works with wall: {said:?}");
        assert!(only_the_bar(&versions(&said)), "on the welcome page: {said:?}");
        app.open_sample_now();
        let _ = run(&mut app, vec![]);
        let said = run(&mut app, vec![]);
        let hit = versions(&said);
        assert!(only_the_bar(&hit), "with a file open, one version, the status bar's: {said:?}");
        // the window's own Changes buttons (a page of the menu is named so), told apart from About's below
        let changes_elsewhere: Vec<NodeId> = said.iter().filter(|(_, r, l)| *r == Role::Button && l == "Changes").map(|(id, _, _)| *id).collect();
        assert!(!app.show_settings);
        let _ = run(&mut app, click(hit[0].0));
        assert!(app.show_settings && app.settings_tab == SettingsTab::About, "a click on the version opens Settings on About");
        let _ = run(&mut app, vec![]);
        let said = run(&mut app, vec![]);
        let shows = |name: &str| said.iter().any(|(_, _, l)| l == name);
        assert!(shows(SettingsTab::About.label()) && shows(SettingsTab::About.subtitle()), "{said:?}");
        assert!(shows("Camset Editor") && shows(&format!("Version {}", version_short())) && shows(NOT_SONY), "{said:?}");
        assert_eq!(build_hash().is_some_and(|h| shows(&format!("Build {h}"))), build_hash().is_some(), "{said:?}");
        assert!(shows(&format!("System: {}", system_words())) && system_words().contains(std::env::consts::ARCH), "{said:?}");
        let models = app.defs.works_with();
        assert!(!models.is_empty() && models.iter().all(|m| m.contains("(firmware ")), "the cameras by model and firmware: {models:?}");
        assert!(shows(&format!("Supported cameras: {}", app.defs.support_summary())), "{said:?}");
        assert!(shows("Supported camera list"), "{said:?}");
        assert!(!said.iter().any(|(_, _, l)| l.starts_with("Works with:")), "About uses summary + collapsible list instead of Works with wall: {said:?}");
        let view_cams = said.iter().find(|(_, r, l)| l == "View supported cameras…" && *r == Role::Button).unwrap().0;
        assert!(shows(app.helper_words()) && app.helper_words().starts_with("Camera link program: "), "{said:?}");
        assert!(shows(&licence_words()) && licence_words().starts_with("MIT licence. Copyright (c) "), "{said:?}");
        for b in ["Changes", "Copy details"] {
            assert!(said.iter().any(|(_, r, l)| l == b && *r == Role::Button), "{b}: {said:?}");
        }
        assert!(!shows("Copy version") && !shows("About Camset Editor") && !shows("About Camset Editor…"), "one copy button, no About window or button: {said:?}");
        assert!(said.iter().any(|(_, r, l)| l.starts_with("Third-party licences") && *r == Role::Button), "{said:?}");
        // the project's pages, links a screen reader names as links; one clicked asks for it in the browser
        for (words, _, _) in ABOUT_LINKS {
            assert!(said.iter().any(|(_, r, l)| l == words && *r == Role::Link), "{words}: {said:?}");
        }
        let report = said.iter().find(|(_, r, l)| l == "Report a problem" && *r == Role::Link).unwrap().0;
        let _ = run(&mut app, click(report));
        assert_eq!(opened.borrow().as_slice(), [ISSUES_URL.to_string()]);
        // Copy details copies the details and says so
        let copy = said.iter().find(|(_, r, l)| l == "Copy details" && *r == Role::Button).unwrap().0;
        let _ = run(&mut app, click(copy));
        assert!(app.status.starts_with("About's details copied"), "{}", app.status);
        assert_eq!(copied.borrow().as_slice(), [app.about_details()]);
        // About's Changes opens the changelog, over Settings, whose version line is words only
        let changes: Vec<_> = said.iter().filter(|(id, r, l)| l == "Changes" && *r == Role::Button && !changes_elsewhere.contains(id)).collect();
        assert_eq!(changes.len(), 1, "{said:?}");
        let _ = run(&mut app, click(changes[0].0));
        assert!(app.show_changes && app.show_settings && app.settings_tab == SettingsTab::About);
        let _ = run(&mut app, vec![]);
        let said = run(&mut app, vec![]);
        assert!(said.iter().any(|(_, r, l)| *r == Role::Label && *l == format!("Camset Editor {}", version_words())), "Changes names the version: {said:?}");
        assert!(only_the_bar(&versions(&said)), "with Changes open: {said:?}");
        // every tab: the status bar's version is still the one that can be clicked, and it turns Settings to About; the
        // foot says where the settings are kept, and nothing of About's is outside the About tab
        app.show_changes = false;
        for tab in SettingsTab::ALL {
            (app.show_settings, app.settings_tab) = (true, tab);
            let _ = run(&mut app, vec![]);
            let said = run(&mut app, vec![]);
            let hit = versions(&said);
            assert!(only_the_bar(&hit), "{tab:?}: {said:?}");
            assert!(said.iter().any(|(_, r, l)| *r == Role::Label && l == "⚙ Settings are kept on this computer"), "{tab:?}: the foot: {said:?}");
            assert!(!said.iter().any(|(_, _, l)| l.starts_with("About Camset Editor")), "{tab:?}: no About button or window: {said:?}");
            let about = tab == SettingsTab::About;
            let changes = said.iter().filter(|(id, r, l)| l == "Changes" && *r == Role::Button && !changes_elsewhere.contains(id)).count();
            assert_eq!(changes, usize::from(about), "{tab:?}: Changes is About's alone: {said:?}");
            for only in [NOT_SONY, "Copy details", "Report a problem"] {
                assert_eq!(said.iter().any(|(_, _, l)| l == only), about, "{tab:?}: {only}: {said:?}");
            }
            assert_eq!(said.iter().any(|(_, _, l)| l.starts_with("Third-party licences")), about, "{tab:?}: {said:?}");
            assert!(!said.iter().any(|(_, r, l)| *r == Role::Label && *l == format!("Camset Editor {}", version_words())), "{tab:?}: no version in the foot: {said:?}");
            let _ = run(&mut app, click(hit[0].0));
            assert!(app.show_settings && app.settings_tab == SettingsTab::About, "{tab:?}: the version turns Settings to About");
        }
        // View supported cameras… in About switches to Settings > Camera support & web page
        let _ = run(&mut app, vec![]);
        let _ = run(&mut app, click(view_cams));
        assert!(app.show_settings && app.settings_tab == SettingsTab::Definitions, "View supported cameras… opens Definitions tab");
    }

    /// Settings > About > Changes is the window on top of Settings: Esc closes it first, then Settings. The status bar's
    /// version brings Settings, open already, over the other windows (Changes among them, which Esc then leaves for
    /// the next press) and unfolds it when its title bar folded it.
    #[test]
    fn esc_closes_changes_first_and_the_version_raises_settings() {
        use egui::accesskit::{Action as Ak, ActionRequest};
        use egui::collapsing_header::CollapsingState;
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample_now();
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let run = |app: &mut App, events: Vec<egui::Event>| {
            let out = ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| app.run_root_ui(ui));
            out.platform_output.accesskit_update.map(|t| t.nodes.iter().filter_map(|(id, n)| n.label().map(|l| (*id, n.role(), l.to_string()))).collect::<Vec<_>>()).unwrap_or_default()
        };
        let esc = || vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }];
        (app.show_settings, app.settings_tab, app.show_changes) = (true, SettingsTab::About, true);
        let _ = run(&mut app, vec![]);
        let _ = run(&mut app, esc());
        assert!(!app.show_changes && app.show_settings, "Esc closes Changes, over Settings, first");
        let _ = run(&mut app, esc());
        assert!(!app.show_settings, "then Settings");
        // Settings > About > Changes, then the version: Settings over Changes, so Esc closes Settings first
        let click = |target| vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: target, data: None })];
        let version = |said: &[(egui::accesskit::NodeId, Role, String)]| said.iter().find(|(_, r, l)| *r == Role::Button && *l == format!("Camset Editor {}", version_short())).expect("the status bar's version").0;
        (app.show_settings, app.settings_tab, app.show_changes) = (true, SettingsTab::About, true);
        let _ = run(&mut app, vec![]);
        let said = run(&mut app, vec![]);
        assert!(!settings_over_changes(&ctx), "Changes opens over Settings");
        let _ = run(&mut app, click(version(&said)));
        let _ = run(&mut app, vec![]);
        assert!(settings_over_changes(&ctx), "the version brings Settings over Changes");
        let _ = run(&mut app, esc());
        assert!(!app.show_settings && app.show_changes, "Esc closes Settings, on top, and leaves Changes");
        let _ = run(&mut app, esc());
        assert!(!app.show_changes, "then Changes");
        // Settings open on another tab, the Messages window over it, then folded by its title bar
        let settings = egui::LayerId::new(egui::Order::Middle, settings_window_id());
        let messages = egui::LayerId::new(egui::Order::Middle, egui::Id::unique("Messages"));
        (app.show_settings, app.settings_tab, app.show_log) = (true, SettingsTab::Appearance, true);
        let _ = run(&mut app, vec![]);
        ctx.move_to_top(messages);
        let _ = run(&mut app, vec![]);
        assert_eq!(ctx.top_layer_id(), Some(messages), "Messages over Settings");
        let fold = settings_window_id().with("collapsing");
        let mut folded = CollapsingState::load_with_default_open(&ctx, fold, true);
        folded.set_open(false);
        folded.store(&ctx);
        let said = run(&mut app, vec![]);
        assert!(CollapsingState::load(&ctx, fold).is_some_and(|s| !s.is_open()), "Settings folded");
        let _ = run(&mut app, click(version(&said)));
        let _ = run(&mut app, vec![]);
        assert!(app.show_settings && app.show_log && app.settings_tab == SettingsTab::About);
        assert_eq!(ctx.top_layer_id(), Some(settings), "Settings over Messages");
        assert!(CollapsingState::load(&ctx, fold).is_some_and(|s| s.is_open()), "Settings unfolded");
        assert!(!app.raise_settings, "once");
    }

    /// About's Copy details is a short plain block for a message about a problem: the version and build, the system,
    /// the cameras by model and firmware, the camera link program; no file, folder, user name, e-mail or network
    /// address, even with a file open and a camera address and login set.
    #[test]
    fn about_copies_details_and_nothing_personal() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample_now();
        app.prefs.camera_ip = "192.168.1.20".into();
        app.prefs.camera_mac = "AA:BB:CC:DD:EE:FF".into();
        app.link_ui.net_user = "someone@example.com".into();
        let d = app.about_details();
        let lines: Vec<&str> = d.lines().collect();
        assert_eq!(lines.len(), 4, "{d}");
        assert_eq!(lines[0], format!("Camset Editor {}", version_words()));
        assert_eq!(lines[1], format!("System: {}", system_words()));
        assert_eq!(lines[2], format!("Works with: {}", app.defs.works_with().join(", ")));
        assert!(lines[2].contains("(firmware "), "{d}");
        assert_eq!(lines[3], app.helper_words());
        for sep in ['/', '\\'] {
            for home in ["Users", "home"] {
                assert!(!d.contains(&format!("{sep}{home}")), "{d}");
            }
        }
        assert!(!d.contains('@') && !d.contains(".DAT") && !d.contains("EE:FF"), "{d}");
        // the home folder, when it is one ("/" or none would be found in any line with a slash, "Debian GNU/Linux")
        let home = home_folder().display().to_string();
        assert!(home.len() <= 1 || !d.contains(&home), "{d}");
        // nothing like an IPv4 address: four numbers joined by dots
        let ip_like = d.split(|c: char| !(c.is_ascii_digit() || c == '.')).any(|w| {
            let parts: Vec<&str> = w.split('.').collect();
            parts.len() == 4 && parts.iter().all(|p| !p.is_empty() && p.parse::<u8>().is_ok())
        });
        assert!(!ip_like, "{d}");
        // the web page's About copies the same block, and has the window's lines and links
        let about = app.web_state(0)["about"].clone();
        assert_eq!(about["details"], d.as_str());
        assert_eq!(about["system"], format!("System: {}", system_words()).as_str());
        assert_eq!((about["helper"].as_str(), about["licence"].as_str()), (Some(app.helper_words()), Some(licence_words().as_str())));
        let links: Vec<(String, String)> = about["links"].as_array().unwrap().iter().map(|l| (l["text"].as_str().unwrap().into(), l["url"].as_str().unwrap().into())).collect();
        assert_eq!(links, ABOUT_LINKS.iter().map(|(w, u, _)| (w.to_string(), u.to_string())).collect::<Vec<_>>());
    }

    /// Compare's setting names are links, "Open … in Edit": Edit then shows that setting in file A's set (the live
    /// settings for one the memories do not keep; a family's member in its family's table) with "← Back to Compare",
    /// which returns to Compare with that row under the difference cursor. Once the person goes elsewhere it is gone.
    #[test]
    fn compare_opens_a_setting_in_edit_and_comes_back() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample_now();
        app.mode = Mode::Compare;
        app.cols = vec![Col::a(0), Col::a(1)];
        app.cmp_mem.matrix_only_diff = false;
        let rows = app.matrix_rows();
        let at = rows.iter().position(|r| r.2[0].in_sets && app.schema.camera.families.iter().all(|f| f.prefix.is_empty() || !r.1.starts_with(&f.prefix))).unwrap();
        let s = rows[at].2[0].clone();
        let said = spoken(&mut app);
        assert!(has(&said, Role::Button, &format!("Open {} in Edit", rows[0].2[0].name)), "{said:?}");
        // Open in Edit (the name, or a value of A · Memory 1): that setting, in that set
        app.only_changed = true;
        app.open_in_edit_from_compare(&s, 1);
        assert!(app.mode == Mode::Edit && app.target == 1 && app.view == View::Tab(s.tab.clone()) && !app.only_changed);
        assert_eq!((app.group.as_deref(), app.item.as_deref()), (Some(s.group.as_str()), Some(s.name.as_str())));
        let said = spoken(&mut app);
        assert!(has(&said, Role::Button, "← Back to Compare"), "{said:?}");
        assert!(app.cmp_mem.from_compare.is_some() && app.item.as_deref() == Some(s.name.as_str()), "Edit kept the setting it was given");
        // back: Compare, with the row under the cursor
        app.back_to_compare();
        let _ = spoken(&mut app);
        assert!(app.mode == Mode::Compare && app.cmp_mem.from_compare.is_none() && app.cmp_mem.compare_row_to.is_none());
        assert_eq!(app.cmp_mem.diff_cursor, Some(at));
        // gone once the person goes elsewhere on their own, and not back when they return
        app.open_in_edit_from_compare(&s, 0);
        let other = rows.iter().find(|r| r.0 == s.tab && r.1 == s.group && r.2[0].name != s.name).map(|r| r.2[0].name.clone());
        if let Some(other) = other {
            app.item = Some(other);
            let _ = spoken(&mut app);
            assert!(app.cmp_mem.from_compare.is_none());
            app.item = Some(s.name.clone());
            let said = spoken(&mut app);
            assert!(!has(&said, Role::Button, "← Back to Compare"));
        }
        // a setting the memories do not keep opens in the live settings
        let live = rows.iter().find(|r| !r.2[0].in_sets).map(|r| r.2[0].clone()).unwrap();
        app.open_in_edit_from_compare(&live, 1);
        assert_eq!(app.target, 0);
        // a family's member opens its family's table, by the family's title; as on the camera one on the page an
        // option opens (a profile's parameter) opens that page
        if let Some((f, m)) = app.schema.camera.families.iter().filter(|f| !f.prefix.is_empty())
            .find_map(|f| rows.iter().find(|r| r.1.starts_with(&f.prefix)).map(|r| (f.title.clone(), r.2[0].clone()))) {
            let f = if app.camera_layout() && m.on_page() { m.group.clone() } else { f };
            app.open_in_edit_from_compare(&m, 0);
            assert_eq!(app.group.as_deref(), Some(f.as_str()));
            let _ = spoken(&mut app);
            assert!(app.cmp_mem.from_compare.is_some() && app.group.as_deref() == Some(f.as_str()), "Edit shows the family's table");
        }
    }

    /// Compare changes a value of file A in place: its picker (a click on the cell, or "Change…") lists the values the
    /// detail panel offers, and the one chosen goes through the same actions as Edit's: every linked record of the row
    /// set, marked as an edit, undone and redone, and put back with the picker's Revert. The row stays shown, and
    /// where it was, once it no longer differs. The base never takes a value.
    #[test]
    fn compare_changes_a_value_of_file_a_in_place() {
        use egui::accesskit::{Action as Ak, ActionRequest};
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample_now();
        let b = app.doc.as_ref().unwrap().edited.clone();
        app.compare = Some(Doc::for_compare(PathBuf::from("B.DAT"), b));
        app.mode = Mode::Compare;
        app.cols = vec![Col::a(0), Col::b(0)];
        app.cmp_mem.matrix_only_diff = false;
        let rows = app.matrix_rows();
        // a row of named values with no option tree, among the first on screen, kept in several records when one is
        let fits = |r: &&(String, String, Vec<Setting>)| {
            let s = &r.2[0];
            app.cell_editable(Col::a(0), &r.2) && s.range.is_none() && s.text.is_none() && s.option_tree().is_none() && s.offered(false).len() >= 2
        };
        let row = rows.iter().take(150).filter(fits).find(|r| r.2.len() > 1).or_else(|| rows.iter().find(fits)).cloned().expect("a row of named values");
        let (tab, linked) = (row.0.clone(), row.2.clone());
        let s = linked[0].clone();
        assert!(app.cell_editable(Col::b(0), &linked), "file B is editable too");
        assert!(!app.cell_editable(Col::base(0), &linked), "the base is read-only");
        let was = app.doc.as_ref().unwrap().value(0, s.slot());
        let (other, label) = s.offered(false).into_iter().find(|(v, _)| Some(*v) != was).unwrap();
        // the window run frame by frame, the picker open, a screen reader's click on an option
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let run = |app: &mut App, events: Vec<egui::Event>| {
            let out = ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| app.run_root_ui(ui));
            out.platform_output.accesskit_update.map(|t| t.nodes.iter().filter_map(|(id, n)| n.label().map(|l| (*id, n.role(), l.to_string()))).collect::<Vec<_>>()).unwrap_or_default()
        };
        let click = |said: &[(egui::accesskit::NodeId, Role, String)], name: &str| {
            let hit: Vec<_> = said.iter().filter(|(_, r, l)| l == name && *r != Role::Label).collect();
            assert_eq!(hit.len(), 1, "{name}: {said:?}");
            vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target_tree: egui::accesskit::TreeId::ROOT, target_node: hit[0].0, data: None })]
        };
        let id = App::picker_id(&s, Col::a(0));
        let _ = run(&mut app, vec![]);
        egui::Popup::open_id(&ctx, id);
        let _ = run(&mut app, vec![]);
        let said = run(&mut app, vec![]);
        assert!(said.iter().any(|(_, _, l)| *l == label), "the picker offers {label} for {}: {said:?}", s.name);
        let _ = run(&mut app, click(&said, &label));
        let _ = run(&mut app, vec![]);
        let doc = app.doc.as_ref().unwrap();
        assert_eq!(doc.value(0, s.slot()), Some(other), "{}", app.status);
        for l in &linked {
            if let Some(v) = linked[0].twin_value(other, l) { assert_eq!(doc.value(0, l.slot()), Some(v), "every linked record set together"); }
        }
        assert!(app.row_info(&app.cols.clone(), None, &s).edited[0], "marked as an edit");
        assert_eq!(app.col_value(Col::b(0), &s), was, "file B unchanged");
        assert!(!egui::Popup::is_id_open(&ctx, id), "a final choice closes the picker");
        assert_eq!(app.cmp_mem.cmp_kept, Some((tab.clone(), s.key.clone())));
        // undone and redone as any edit
        app.undo();
        assert_eq!(app.doc.as_ref().unwrap().value(0, s.slot()), was);
        app.redo();
        assert_eq!(app.doc.as_ref().unwrap().value(0, s.slot()), Some(other));
        // only the rows that differ: this one, then still this one once Revert in the picker puts it back
        app.cmp_mem.matrix_only_diff = true;
        let _ = run(&mut app, vec![]);
        assert_eq!(app.cmp_mem.mm_rows.len(), 1);
        egui::Popup::open_id(&ctx, id);
        let _ = run(&mut app, vec![]);
        let said = run(&mut app, vec![]);
        let _ = run(&mut app, click(&said, "Revert"));
        let _ = run(&mut app, vec![]);
        assert!(linked.iter().all(|l| { let d = app.doc.as_ref().unwrap(); d.value(0, l.slot()) == d.original_value(0, l.slot()) }), "reverted");
        assert_eq!(app.cmp_mem.mm_rows.len(), 1, "the row changed in Compare stays where it was");
        app.cmp_mem.cmp_kept = None;
        let _ = run(&mut app, vec![]);
        assert!(app.cmp_mem.mm_rows.is_empty(), "it was kept for that");
        // a column of file B draws the picker and changes file B in place; a view-only file B never does
        app.cols = vec![Col::b(0), Col::a(1)];
        app.cmp_mem.matrix_only_diff = false;
        let id_b = App::picker_id(&s, Col::b(0));
        let _ = run(&mut app, vec![]);
        egui::Popup::open_id(&ctx, id_b);
        let _ = run(&mut app, vec![]);
        let said = run(&mut app, vec![]);
        assert!(said.iter().any(|(_, _, l)| *l == label), "file B picker offers {label}: {said:?}");
        let _ = run(&mut app, click(&said, &label));
        let _ = run(&mut app, vec![]);
        assert_eq!(app.col_value(Col::b(0), &s), Some(other), "file B updated");
        app.doc_for_mut(Src::B).unwrap().signature = "deadbeef".into();
        assert!(!app.cell_editable(Col::b(0), &linked));
        let _ = run(&mut app, vec![]);
        egui::Popup::open_id(&ctx, id_b);
        let _ = run(&mut app, vec![]);
        let said = run(&mut app, vec![]);
        assert!(!said.iter().any(|(_, _, l)| *l == label), "view-only file B draws no picker: {said:?}");
    }
}

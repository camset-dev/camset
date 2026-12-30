//! Camera-style checklists, DISP cycle cards, 5-star rating toggles, and Playback Filter Condition panels.
//!
//! All detection relies strictly on definition setting labels, row paths, and option shapes (decision 20).

use crate::*;

use crate::pages::menu_view::{heading_span, ROW_INDENT as INDENT};

fn leading_rows_span(lines: &[Line], start_li: usize) -> Option<usize> {
    let Line::Heading { depth: head_depth, .. } = lines.get(start_li)? else {
        return None;
    };
    let mut end_li = start_li + 1;
    while end_li < lines.len() {
        match &lines[end_li] {
            Line::Row { depth, .. } if *depth > *head_depth => end_li += 1,
            _ => break,
        }
    }
    Some(end_li)
}

#[derive(Clone)]
pub(crate) struct StarRatingItem {
    pub(crate) row_idx: usize,
    pub(crate) tag: String,
    pub(crate) on_val: i64,
    pub(crate) off_val: i64,
}

pub(crate) struct StarRatingBlock {
    pub(crate) caption: Option<String>,
    pub(crate) items: Vec<StarRatingItem>,
    pub(crate) extra_lines: Vec<usize>,
}

pub(crate) enum CopyFormRow {
    Selector { row_idx: usize, label: String },
    StarBar(Vec<StarRatingItem>),
}

pub(crate) struct CopyFormBlock {
    pub(crate) summary_row: Option<usize>,
    pub(crate) caption: Option<String>,
    pub(crate) gate_key: Option<String>,
    pub(crate) gate_values: Vec<i64>,
    pub(crate) entries: Vec<CopyFormRow>,
}

impl CopyFormBlock {
    pub(crate) fn contains_row(&self, row_idx: usize) -> bool {
        self.entries.iter().any(|entry| match entry {
            CopyFormRow::Selector { row_idx: ri, .. } => *ri == row_idx,
            CopyFormRow::StarBar(items) => items.iter().any(|it| it.row_idx == row_idx),
        })
    }

    #[cfg(test)]
    pub(crate) fn visible_rows(&self) -> Vec<usize> {
        let mut out = Vec::new();
        for entry in &self.entries {
            match entry {
                CopyFormRow::Selector { row_idx, .. } => out.push(*row_idx),
                CopyFormRow::StarBar(items) => {
                    for it in items {
                        out.push(it.row_idx);
                    }
                }
            }
        }
        out
    }
}

fn clean_copy_row_label(s: &Setting) -> String {
    let clean = s.name.strip_prefix("Copy:").map(str::trim).unwrap_or(s.name.trim());
    if clean.is_empty() { s.name.clone() } else { clean.to_string() }
}

pub(crate) fn copy_form_block(
    lines: &[Line],
    rows: &[Vec<Setting>],
    start_li: usize,
    ui_spec: Option<&camset_editor::schema::CameraUi>,
) -> Option<(usize, CopyFormBlock)> {
    let Line::Heading { label, .. } = lines.get(start_li)? else {
        return None;
    };
    let panel = ui_spec?.panels.iter().find(|p| {
        p.kind == "copy_form" && p.heading.last().is_some_and(|h| h == label)
    })?;
    let slot_by_key: std::collections::HashMap<&str, &camset_editor::schema::UiPanelSlotSpec> =
        panel.slots.iter().map(|sl| (sl.key.as_str(), sl)).collect();
    let end_li = heading_span(lines, start_li)?;
    let mut entries: Vec<CopyFormRow> = Vec::new();
    let mut star_pos: Option<usize> = None;
    let mut summary_row: Option<usize> = None;
    let mut selectors = 0usize;
    let mut star_count_total = 0usize;

    // Preserve exact `lines` (`row_at`) order per ADR 30.
    for l in &lines[start_li + 1..end_li] {
        let Line::Row { index, .. } = l else { continue };
        let s = &rows[*index][0];
        let Some(sl) = slot_by_key.get(s.key.as_str()).copied() else { continue };
        if sl.role.as_deref() == Some("star") {
            let (Some(on_val), Some(off_val)) = (sl.on_value, sl.off_value) else { continue };
            let tag = sl.tag.clone().unwrap_or_default();
            star_count_total += 1;
            let item = StarRatingItem { row_idx: *index, tag, on_val, off_val };
            if let Some(pos) = star_pos {
                if let CopyFormRow::StarBar(items) = &mut entries[pos] {
                    items.push(item);
                }
            } else {
                star_pos = Some(entries.len());
                entries.push(CopyFormRow::StarBar(vec![item]));
            }
        } else {
            selectors += 1;
            if sl.group.as_deref() == Some("summary") || summary_row.is_none() {
                summary_row = Some(*index);
            }
            let lbl = if sl.label.is_empty() { clean_copy_row_label(s) } else { sl.label.clone() };
            entries.push(CopyFormRow::Selector { row_idx: *index, label: lbl });
        }
    }
    if selectors == 0 || star_count_total == 0 {
        return None;
    }
    Some((
        end_li,
        CopyFormBlock {
            summary_row,
            caption: panel.caption.clone(),
            gate_key: panel.gate_key.clone(),
            gate_values: panel.gate_values.clone(),
            entries,
        },
    ))
}

pub(crate) fn star_rating_block(
    lines: &[Line],
    rows: &[Vec<Setting>],
    start_li: usize,
    ui_spec: Option<&camset_editor::schema::CameraUi>,
) -> Option<(usize, StarRatingBlock)> {
    let Line::Heading { label, .. } = lines.get(start_li)? else {
        return None;
    };
    let panel = ui_spec?.panels.iter().find(|p| {
        p.kind == "star_rating" && p.heading.last().is_some_and(|h| h == label)
    })?;
    let slot_by_key: std::collections::HashMap<&str, &camset_editor::schema::UiPanelSlotSpec> =
        panel.slots.iter().map(|sl| (sl.key.as_str(), sl)).collect();
    let end_li = heading_span(lines, start_li)?;
    let mut items = Vec::new();
    let mut extra_lines = Vec::new();
    for (li, l) in lines.iter().enumerate().take(end_li).skip(start_li + 1) {
        if let Line::Row { index, .. } = l {
            let s = &rows[*index][0];
            if let Some(sl) = slot_by_key.get(s.key.as_str()) {
                if let (Some(on_val), Some(off_val)) = (sl.on_value, sl.off_value) {
                    items.push(StarRatingItem {
                        row_idx: *index,
                        tag: sl.tag.clone().unwrap_or_default(),
                        on_val,
                        off_val,
                    });
                    continue;
                }
            }
        }
        extra_lines.push(li);
    }
    if items.is_empty() {
        return None;
    }
    Some((end_li, StarRatingBlock { caption: panel.caption.clone(), items, extra_lines }))
}

pub(crate) struct ChecklistItem {
    pub(crate) row_idx: usize,
    pub(crate) line_idx: usize,
    pub(crate) label: String,
    pub(crate) on_val: i64,
    pub(crate) off_val: i64,
}

pub(crate) struct ChecklistBlock {
    pub(crate) summary_word: String,
    pub(crate) caption: Option<String>,
    pub(crate) items: Vec<ChecklistItem>,
    pub(crate) extra_lines: Vec<usize>,
}

pub(crate) fn checklist_block(
    lines: &[Line],
    rows: &[Vec<Setting>],
    start_li: usize,
    ui_spec: Option<&camset_editor::schema::CameraUi>,
) -> Option<(usize, ChecklistBlock)> {
    let Line::Heading { label, path, .. } = lines.get(start_li)? else {
        return None;
    };
    let panel = ui_spec?.panels.iter().find(|p| {
        p.kind == "checklist"
            && p.heading.last().is_some_and(|h| h == label)
            && (p.heading.len() < 2 || p.heading.first().is_none_or(|h0| path.first().is_none_or(|p0| h0 == p0)))
    })?;
    let end_li = if panel.leading_only {
        leading_rows_span(lines, start_li)?
    } else {
        heading_span(lines, start_li)?
    };
    let slot_by_key: std::collections::HashMap<&str, &camset_editor::schema::UiPanelSlotSpec> =
        panel.slots.iter().map(|sl| (sl.key.as_str(), sl)).collect();
    let mut items = Vec::new();
    let mut extra_lines = Vec::new();
    for (li, l) in lines.iter().enumerate().take(end_li).skip(start_li + 1) {
        if let Line::Row { index, .. } = l {
            let s = &rows[*index][0];
            if let Some(sl) = slot_by_key.get(s.key.as_str()) {
                if let (Some(on_val), Some(off_val)) = (sl.on_value, sl.off_value) {
                    items.push(ChecklistItem {
                        row_idx: *index,
                        line_idx: li,
                        label: if sl.label.is_empty() { s.name.clone() } else { sl.label.clone() },
                        on_val,
                        off_val,
                    });
                    continue;
                }
            }
        }
        extra_lines.push(li);
    }
    if items.len() < 2 {
        return None;
    }
    Some((
        end_li,
        ChecklistBlock {
            summary_word: panel.summary_word.clone().unwrap_or_else(|| "enabled".to_string()),
            caption: panel.caption.clone(),
            items,
            extra_lines,
        },
    ))
}

pub(crate) struct DispEntry {
    pub(crate) row_idx: usize,
    pub(crate) label: String,
    pub(crate) scope: String,
    pub(crate) on_val: i64,
    pub(crate) off_val: i64,
    pub(crate) timeout_row: Option<(usize, i64, i64)>,
    pub(crate) custom_toggles: Vec<(usize, String, i64, i64)>,
}

pub(crate) struct DispBlock {
    pub(crate) active_selectors: Vec<usize>,
    pub(crate) entries: Vec<DispEntry>,
    pub(crate) multi_scope: bool,
    pub(crate) extra_lines: Vec<usize>,
}

pub(crate) fn disp_block(
    lines: &[Line],
    rows: &[Vec<Setting>],
    start_li: usize,
    ui_spec: Option<&camset_editor::schema::CameraUi>,
) -> Option<(usize, DispBlock)> {
    let Line::Heading { label, path, .. } = lines.get(start_li)? else {
        return None;
    };
    let panel = ui_spec?.panels.iter().find(|p| {
        p.kind == "disp_cycle"
            && p.heading.last().is_some_and(|h| h == label)
            && p.heading.first().is_none_or(|h0| path.first().is_none_or(|p0| h0 == p0))
    })?;
    let end_li = heading_span(lines, start_li)?;
    let mut row_by_key: std::collections::HashMap<&str, usize> = Default::default();
    let mut consumed_keys: std::collections::HashSet<&str> = Default::default();
    for k in &panel.keys {
        consumed_keys.insert(k.as_str());
    }
    for sl in &panel.slots {
        consumed_keys.insert(sl.key.as_str());
        if let Some(tk) = sl.timeout_key.as_deref() {
            consumed_keys.insert(tk);
        }
        for st in &sl.sub_toggles {
            consumed_keys.insert(st.key.as_str());
        }
    }
    let mut extra_lines = Vec::new();
    for (li, l) in lines.iter().enumerate().take(end_li).skip(start_li + 1) {
        if let Line::Row { index, .. } = l {
            let k = rows[*index][0].key.as_str();
            if consumed_keys.contains(k) {
                row_by_key.insert(k, *index);
                continue;
            }
        }
        extra_lines.push(li);
    }

    let active_selectors: Vec<usize> = panel.keys.iter().filter_map(|k| row_by_key.get(k.as_str()).copied()).collect();
    let mut entries = Vec::new();
    let mut scopes_seen = std::collections::HashSet::new();
    for sl in &panel.slots {
        let Some(&row_idx) = row_by_key.get(sl.key.as_str()) else { continue };
        let (Some(on_val), Some(off_val)) = (sl.on_value, sl.off_value) else { continue };
        let scope = sl.tag.clone().unwrap_or_default();
        scopes_seen.insert(scope.clone());
        let timeout_row = sl.timeout_key.as_deref()
            .and_then(|tk| row_by_key.get(tk).copied())
            .zip(sl.timeout_on)
            .zip(sl.timeout_off)
            .map(|((ti, ov), tv)| (ti, ov, tv));
        let custom_toggles = sl.sub_toggles.iter().filter_map(|st| {
            let &si = row_by_key.get(st.key.as_str())?;
            Some((si, st.label.clone(), st.on_value, st.off_value))
        }).collect();
        entries.push(DispEntry {
            row_idx,
            label: sl.label.clone(),
            scope,
            on_val,
            off_val,
            timeout_row,
            custom_toggles,
        });
    }
    if entries.is_empty() {
        return None;
    }
    let multi_scope = scopes_seen.len() > 1;
    Some((
        end_li,
        DispBlock {
            active_selectors,
            entries,
            multi_scope,
            extra_lines,
        },
    ))
}

pub(crate) struct FilterCriterion {
    pub(crate) label: String,
    pub(crate) enable: Option<(usize, i64, i64)>,
    pub(crate) value_rows: Vec<usize>,
    pub(crate) star_items: Vec<StarRatingItem>,
    pub(crate) card_array_idx: Option<usize>,
}

pub(crate) struct PlaybackFilterBlock {
    pub(crate) criteria: Vec<FilterCriterion>,
    pub(crate) internal_flags: Vec<usize>,
    pub(crate) extra_rows: Vec<usize>,
}

pub(crate) fn playback_filter_block(
    lines: &[Line],
    rows: &[Vec<Setting>],
    start_li: usize,
    ui_spec: Option<&camset_editor::schema::CameraUi>,
) -> Option<(usize, PlaybackFilterBlock)> {
    let Line::Heading { label, depth, .. } = lines.get(start_li)? else {
        return None;
    };
    let panel = ui_spec?.panels.iter().find(|p| {
        p.kind == "playback_filter" && p.heading.last().is_some_and(|h| h == label)
    })?;
    if *depth != 0 {
        return None;
    }
    let end_li = heading_span(lines, start_li)?;
    let slot_by_key: std::collections::HashMap<&str, &camset_editor::schema::UiPanelSlotSpec> =
        panel.slots.iter().map(|sl| (sl.key.as_str(), sl)).collect();

    let mut internal_flags = Vec::new();
    let mut extra_rows = Vec::new();
    let mut criteria: Vec<FilterCriterion> = Vec::new();
    let find_or_push = |list: &mut Vec<FilterCriterion>, group_lbl: &str| -> usize {
        if let Some(pos) = list.iter().position(|c| c.label == group_lbl) {
            pos
        } else {
            list.push(FilterCriterion {
                label: group_lbl.to_string(),
                enable: None,
                value_rows: Vec::new(),
                star_items: Vec::new(),
                card_array_idx: None,
            });
            list.len() - 1
        }
    };

    for l in &lines[(start_li + 1)..end_li] {
        let Line::Row { index, .. } = l else { continue };
        let s = &rows[*index][0];
        let Some(sl) = slot_by_key.get(s.key.as_str()).copied() else {
            extra_rows.push(*index);
            continue;
        };
        let role = sl.role.as_deref().unwrap_or("");
        if role == "internal" {
            internal_flags.push(*index);
            continue;
        }
        let Some(grp_lbl) = sl.group.as_deref().filter(|g| !g.is_empty()) else {
            extra_rows.push(*index);
            continue;
        };
        let pos = find_or_push(&mut criteria, grp_lbl);
        let crit = &mut criteria[pos];
        match role {
            "enable" => {
                if let (Some(on_v), Some(off_v)) = (sl.on_value, sl.off_value) {
                    if crit.enable.is_none() {
                        crit.enable = Some((*index, on_v, off_v));
                    }
                }
            }
            "star" => {
                if let (Some(on_val), Some(off_val)) = (sl.on_value, sl.off_value) {
                    let tag = sl.tag.clone().unwrap_or_default();
                    if !crit.star_items.iter().any(|it| it.tag == tag) {
                        crit.star_items.push(StarRatingItem { row_idx: *index, tag, on_val, off_val });
                    }
                }
            }
            "card_array" => {
                if crit.card_array_idx.is_none() {
                    crit.card_array_idx = Some(*index);
                }
            }
            _ => {
                crit.value_rows.push(*index);
            }
        }
    }

    criteria.retain(|c| c.enable.is_some() || !c.value_rows.is_empty() || !c.star_items.is_empty() || c.card_array_idx.is_some());
    if criteria.is_empty() {
        return None;
    }
    Some((
        end_li,
        PlaybackFilterBlock {
            criteria,
            internal_flags,
            extra_rows,
        },
    ))
}

struct CheckboxCell<'a> {
    row_idx: usize,
    line_idx: Option<usize>,
    label: &'a str,
    on_val: i64,
    off_val: i64,
    editable_override: Option<bool>,
    foreign_override: Option<bool>,
    force_disabled_title: Option<&'a str>,
}

impl<'a> CheckboxCell<'a> {
    fn new(row_idx: usize, label: &'a str, on_val: i64, off_val: i64) -> Self {
        Self { row_idx, line_idx: None, label, on_val, off_val, editable_override: None, foreign_override: None, force_disabled_title: None }
    }
    fn at_line(mut self, li: usize) -> Self {
        self.line_idx = Some(li);
        self
    }
    fn access(mut self, editable: bool, foreign: bool) -> Self {
        self.editable_override = Some(editable);
        self.foreign_override = Some(foreign);
        self
    }
    fn disabled_title(mut self, title: Option<&'a str>) -> Self {
        self.force_disabled_title = title;
        self
    }
}

impl App {
    fn draw_checkbox_cell(
        &mut self,
        ui: &mut egui::Ui,
        cell: CheckboxCell<'_>,
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let CheckboxCell { row_idx, line_idx, label, on_val, off_val, editable_override, foreign_override, force_disabled_title } = cell;
        let editable = editable_override.unwrap_or(ctx.editable);
        let foreign = foreign_override.unwrap_or(ctx.foreign);
        let MenuPanelCtx { tab, current, active_line, moved, active_rows, actions, pick_item, pick_line, .. } = &mut *ctx;
        let in_detail = tab.starts_with("__detail");
        let (current, active_line, moved) = (*current, *active_line, *moved);
        let actions: &mut Vec<Action> = actions;
        let pick_item: &mut Option<(String, String)> = pick_item;
        let pick_line: &mut Option<usize> = pick_line;
        let row = &active_rows[row_idx];
        let s = &row[0];
        let cur = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
        let mut checked = cur == Some(on_val);
        let locked = !editable || !self.shape_ok(s) || self.locked_why(s, self.target).is_some();
        let lock_tip = self.inline_lock_hover(s, editable);
        let can_edit = !locked && !(checked && force_disabled_title.is_some());
        let edited = row.iter().any(|l| self.changed(l));
        let selected = current == Some(row_idx) && match (line_idx, active_line) {
            (Some(li), Some(al)) => li == al,
            _ => true,
        };
        let v = ui.visuals().clone();
        ui.horizontal(|ui| {
            let mut cb = ui.add_enabled(can_edit, egui::Checkbox::without_text(&mut checked));
            if let Some(tip) = force_disabled_title.filter(|_| cur == Some(on_val)) {
                cb = cb.on_disabled_hover_text(tip);
            } else if let Some(tip) = lock_tip.as_deref() {
                cb = cb.on_disabled_hover_text(tip);
            }
            crate::window::widgets::record_detail_custom_widget(ui, in_detail, &cb);
            if cb.changed() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, cb.id) {
                if !cb.changed() {
                    checked = !checked;
                }
                actions.push(Action::Set(self.target, s.slot(), if checked { on_val } else { off_val }));
                *pick_item = Some((s.name.clone(), s.key.clone()));
                *pick_line = line_idx;
            }
            let text = if edited { format!("{EDIT_MARK} {label}") } else { label.to_string() };
            let mut rt = RichText::new(text);
            if edited {
                rt = rt.color(tone::edit(&v)).strong();
            } else if (!checked || foreign) && !selected {
                rt = rt.weak();
            }
            let r = ui.selectable_label(selected, rt).on_hover_text(&s.name);
            if !can_edit {
                crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
            }
            if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id) {
                *pick_item = Some((s.name.clone(), s.key.clone()));
                *pick_line = line_idx;
                if !in_detail {
                    self.focus = Focus::Items;
                }
            }
            if selected && moved {
                r.scroll_to_me(None);
            }
        });
    }

    fn draw_compact_row_control(
        &mut self,
        ui: &mut egui::Ui,
        id_tag: (&str, usize),
        row_idx: usize,
        dimmed: bool,
        ctx: &mut MenuPanelCtx<'_>,
    ) -> bool {
        let MenuPanelCtx { tab, editable, active_rows, actions, pick_item, current, moved, .. } = &mut *ctx;
        let in_detail = tab.starts_with("__detail");
        let (editable, current, moved) = (*editable, *current, *moved);
        let actions: &mut Vec<Action> = actions;
        let pick_item: &mut Option<(String, String)> = pick_item;
        let is_sel = current == Some(row_idx);
        let s = &active_rows[row_idx][0];
        let cur = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
        let can_edit = !dimmed && editable && self.shape_ok(s) && self.locked_why(s, self.target).is_none();
        let lock_tip = if dimmed && editable && self.shape_ok(s) && self.locked_why(s, self.target).is_none() {
            Some("Enable the parent checkbox to change this setting".to_string())
        } else {
            self.inline_lock_hover(s, editable)
        };
        let edited = active_rows[row_idx].iter().any(|l| self.changed(l));
        let v = ui.visuals().clone();
        let cur_lbl = Self::describe(s, cur);
        let row_h = ui.spacing().interact_size.y;
        if s.scalar && s.values.len() >= 2 {
            let offered = self.offered_values(s, self.target);
            let mut next = cur;
            let txt = if edited { format!("{EDIT_MARK} {cur_lbl}") } else { cur_lbl.clone() };
            let mut rt = RichText::new(txt).small();
            if edited {
                rt = rt.color(tone::edit(&v)).strong();
            } else if dimmed {
                rt = rt.weak();
            }
            ui.horizontal(|ui| {
                ui.set_min_height(row_h);
                ui.push_id((id_tag.0, id_tag.1, &s.key), |ui| {
                    ui.add_enabled_ui(can_edit, |ui| {
                        let cb = egui::ComboBox::from_id_salt((id_tag.0, id_tag.1, &s.key, self.target))
                            .selected_text(rt)
                            .show_ui(ui, |ui| {
                                full_width_combo_menu(ui, |ui| {
                                    for &(val, ref ol) in &offered {
                                        let opt_t = if self.show_raw { format!("{ol}  [{val}]") } else { ol.clone() };
                                        ui.selectable_value(&mut next, Some(val), opt_t);
                                    }
                                });
                            });
                        let mut r = cb.response;
                        if let Some(tip) = lock_tip.as_deref() {
                            r = r.on_disabled_hover_text(tip);
                        }
                        crate::window::widgets::record_detail_custom_combo(ui, in_detail, &r);
                        if is_sel && !in_detail && self.workspace_pane_focused(ui.ctx(), Focus::Items) {
                            paint_focus_ring(ui, &r);
                            if moved {
                                r.scroll_to_me(None);
                            }
                        }
                    });
                });
            });
            if next != cur {
                if let Some(val) = next {
                    actions.push(Action::Set(self.target, s.slot(), val));
                    *pick_item = Some((s.name.clone(), s.key.clone()));
                }
            }
            can_edit
        } else {
            let mut rt = RichText::new(cur_lbl).small();
            if dimmed {
                rt = rt.weak();
            }
            if !dimmed {
                let r = ui.selectable_label(false, rt).on_hover_text(&s.name);
                crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
                if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id) {
                    *pick_item = Some((s.name.clone(), s.key.clone()));
                    if !in_detail {
                        self.focus = Focus::Items;
                    }
                }
                true
            } else {
                ui.add_enabled(false, egui::Label::new(rt)).on_disabled_hover_text("Enable the parent checkbox to change this setting");
                false
            }
        }
    }

    fn draw_star_bar_inline(
        &mut self,
        ui: &mut egui::Ui,
        items: &[StarRatingItem],
        dimmed: bool,
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let MenuPanelCtx { tab, editable, active_rows, actions, pick_item, current, moved, .. } = &mut *ctx;
        let in_detail = tab.starts_with("__detail");
        let (editable, current, moved) = (*editable, *current, *moved);
        let actions: &mut Vec<Action> = actions;
        let pick_item: &mut Option<(String, String)> = pick_item;
        let v = ui.visuals().clone();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for it in items {
                let row = &active_rows[it.row_idx];
                let s = &row[0];
                let cur = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
                let active = cur == Some(it.on_val);
                let is_sel = current == Some(it.row_idx);
                let edited = row.iter().any(|l| self.changed(l));
                let can_edit = !dimmed && editable && self.shape_ok(s) && self.locked_why(s, self.target).is_none();
                let lock_tip = if dimmed && editable && self.shape_ok(s) && self.locked_why(s, self.target).is_none() {
                    Some("Enable the parent checkbox to change this setting".to_string())
                } else {
                    self.inline_lock_hover(s, editable)
                };
                let mut text = if active { format!("✔ {}", it.tag) } else { it.tag.to_string() };
                if edited {
                    text = format!("{EDIT_MARK} {text}");
                }
                let mut rt = RichText::new(text).small();
                if edited {
                    rt = rt.color(tone::edit(&v)).strong();
                } else if active && !dimmed {
                    rt = rt.color(tone::chosen_text(&v)).strong();
                } else {
                    rt = rt.weak();
                }
                let mut btn = egui::Button::new(rt).selected(active && !dimmed);
                if active && !dimmed {
                    btn = btn.fill(v.selection.bg_fill);
                }
                let mut resp = ui.add_enabled(can_edit, btn).on_hover_text(&s.name);
                if let Some(tip) = lock_tip.as_deref() {
                    resp = resp.on_disabled_hover_text(tip);
                }
                crate::window::widgets::record_detail_custom_widget(ui, in_detail, &resp);
                if is_sel && !in_detail && self.workspace_pane_focused(ui.ctx(), Focus::Items) {
                    paint_focus_ring(ui, &resp);
                    if moved {
                        resp.scroll_to_me(None);
                    }
                }
                if resp.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, resp.id) {
                    actions.push(Action::Set(self.target, s.slot(), if active { it.off_val } else { it.on_val }));
                    *pick_item = Some((s.name.clone(), s.key.clone()));
                }
            }
        });
    }

    fn render_extra_lines(
        &mut self,
        ui: &mut egui::Ui,
        extra_lines: &[usize],
        lines: &[Line],
        tag: &str,
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        if extra_lines.is_empty() {
            return;
        }
        ui.add_space(2.0);
        let in_detail = ctx.tab.starts_with("__detail");
        for &li in extra_lines {
            if let Line::Row { index, .. } = lines[li] {
                let (s_name, s_key) = {
                    let s = &ctx.active_rows[index][0];
                    (s.name.clone(), s.key.clone())
                };
                ui.horizontal(|ui| {
                    let r = ui.selectable_label(ctx.current == Some(index), &s_name);
                    let clicked = r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id);
                    if clicked {
                        *ctx.pick_item = Some((s_name.clone(), s_key.clone()));
                        if !in_detail {
                            self.focus = Focus::Items;
                        }
                    }
                    let enabled = self.draw_compact_row_control(ui, (tag, index), index, false, ctx);
                    if !enabled {
                        crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
                    }
                });
            }
        }
    }

    pub(crate) fn menu_star_rating_ui(
        &mut self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        block: &StarRatingBlock,
        lines: &[Line],
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let HeadingSpec { depth, .. } = heading;
        let on_cnt = block.items.iter().filter(|it| {
            let s = &ctx.active_rows[it.row_idx][0];
            self.doc.as_ref().and_then(|d| d.value(self.target, s.slot())) == Some(it.on_val)
        }).count();
        let summary = format!("{on_cnt} of {} active", block.items.len());
        if !self.menu_collapsible_heading_with_summary_ui(ui, heading, Some((&summary, on_cnt > 0)), ctx) {
            return;
        }
        let indent = INDENT * (depth + 1) as f32;
        let in_detail = ctx.tab.starts_with("__detail");
        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 2, bottom: 4 })
            .show(ui, |ui| {
                if let Some(ref bar_lbl) = block.caption {
                    ui.label(RichText::new(bar_lbl).small().weak());
                }
                self.draw_star_bar_inline(ui, &block.items, false, ctx);
                if in_detail && !block.items.iter().any(|it| {
                    let s = &ctx.active_rows[it.row_idx][0];
                    ctx.editable && self.shape_ok(s) && self.locked_why(s, self.target).is_none()
                }) {
                    if let Some(first) = block.items.first() {
                        let s = &ctx.active_rows[first.row_idx][0];
                        let r = ui.selectable_label(false, RichText::new("Inspect star rating details").small().weak());
                        crate::window::widgets::record_detail_custom_widget(ui, true, &r);
                        if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, true, r.id) {
                            *ctx.pick_item = Some((s.name.clone(), s.key.clone()));
                        }
                    }
                }
                self.render_extra_lines(ui, &block.extra_lines, lines, "star_ext", ctx);
            });
    }

    pub(crate) fn menu_checklist_ui(
        &mut self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        block: &ChecklistBlock,
        lines: &[Line],
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let HeadingSpec { depth, path, at, .. } = heading;
        let on_cnt = block.items.iter().filter(|it| {
            let s = &ctx.active_rows[it.row_idx][0];
            self.doc.as_ref().and_then(|d| d.value(self.target, s.slot())) == Some(it.on_val)
        }).count();
        let summary = format!("{on_cnt} of {} {}", block.items.len(), block.summary_word);
        if !self.menu_collapsible_heading_with_summary_ui(ui, heading, Some((&summary, false)), ctx) {
            return;
        }
        let (tab, gname) = (ctx.tab, ctx.gname);
        let fold_id = menu_rows::fold_id(path, at);
        let indent = INDENT * (depth + 1) as f32;
        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 0, bottom: 0 })
            .show(ui, |ui| {
                if let Some(ref cap) = block.caption {
                    ui.label(RichText::new(cap).small().color(tone::weak(ui.visuals())));
                }
                let mid = block.items.len().div_ceil(2);
                egui::Grid::new(("menu_chk_grid", tab, gname, &fold_id, self.target))
                    .num_columns(2)
                    .striped(true)
                    .spacing([24.0, 4.0])
                    .show(ui, |ui| {
                        for ri in 0..mid {
                            let left = &block.items[ri];
                            self.draw_checkbox_cell(ui, CheckboxCell::new(left.row_idx, &left.label, left.on_val, left.off_val).at_line(left.line_idx), ctx);
                            if let Some(right) = block.items.get(ri + mid) {
                                self.draw_checkbox_cell(ui, CheckboxCell::new(right.row_idx, &right.label, right.on_val, right.off_val).at_line(right.line_idx), ctx);
                            } else {
                                ui.label("");
                            }
                            ui.end_row();
                        }
                    });
                self.render_extra_lines(ui, &block.extra_lines, lines, "chk_ext", ctx);
            });
        ui.add_space(4.0);
    }

    pub(crate) fn menu_disp_block_ui(
        &mut self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        block: &DispBlock,
        lines: &[Line],
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let HeadingSpec { depth, path, at, .. } = heading;
        let on_cnt = block.entries.iter().filter(|e| {
            let s = &ctx.active_rows[e.row_idx][0];
            self.doc.as_ref().and_then(|d| d.value(self.target, s.slot())) == Some(e.on_val)
        }).count();
        let summary = format!("{on_cnt} of {} screens", block.entries.len());
        if !self.menu_collapsible_heading_with_summary_ui(ui, heading, Some((&summary, false)), ctx) {
            return;
        }
        let (tab, gname, active_rows, editable, foreign) = (ctx.tab, ctx.gname, ctx.active_rows, ctx.editable, ctx.foreign);
        let fold_id = menu_rows::fold_id(path, at);
        let indent = INDENT * (depth + 1) as f32;
        let mut scope_counts: std::collections::HashMap<&str, usize> = Default::default();
        for e in &block.entries {
            let s = &active_rows[e.row_idx][0];
            if self.doc.as_ref().and_then(|d| d.value(self.target, s.slot())) == Some(e.on_val) {
                *scope_counts.entry(e.scope.as_str()).or_default() += 1;
            }
        }
        let guard_tip = "At least one DISP screen must remain enabled on the camera";
        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 0, bottom: 0 })
            .show(ui, |ui| {
                for &sel_idx in &block.active_selectors {
                    let s = &active_rows[sel_idx][0];
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(if block.multi_scope { s.name.as_str() } else { "Active screen:" }).small().strong());
                        self.draw_compact_row_control(ui, ("disp_act", sel_idx), sel_idx, false, ctx);
                    });
                }
                egui::Grid::new(("menu_disp_grid", tab, gname, &fold_id, self.target))
                    .num_columns(2)
                    .striped(true)
                    .spacing([18.0, 4.0])
                    .show(ui, |ui| {
                        for e in &block.entries {
                            let s = &active_rows[e.row_idx][0];
                            let is_checked = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot())) == Some(e.on_val);
                            let sc_cnt = scope_counts.get(e.scope.as_str()).copied().unwrap_or(0);
                            let lock_last = if sc_cnt <= 1 { Some(guard_tip) } else { None };
                            self.draw_checkbox_cell(ui, CheckboxCell::new(e.row_idx, &e.label, e.on_val, e.off_val).disabled_title(lock_last), ctx);
                            if e.timeout_row.is_none() && e.custom_toggles.is_empty() {
                                ui.label("");
                            } else {
                                ui.horizontal_wrapped(|ui| {
                                    if let Some((ti, _, _)) = e.timeout_row {
                                        self.draw_compact_row_control(ui, ("disp_to", e.row_idx), ti, !is_checked, ctx);
                                    }
                                    for &(si, ref part, ov, fv) in &e.custom_toggles {
                                        self.draw_checkbox_cell(ui, CheckboxCell::new(si, part, ov, fv).access(editable && is_checked, foreign || !is_checked), ctx);
                                    }
                                });
                            }
                            ui.end_row();
                        }
                    });
                self.render_extra_lines(ui, &block.extra_lines, lines, "disp_ext", ctx);
            });
        ui.add_space(4.0);
    }

    pub(crate) fn menu_playback_filter_ui(
        &mut self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        block: &PlaybackFilterBlock,
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let HeadingSpec { depth, path, at, .. } = heading;
        let active_cnt = block.criteria.iter().filter(|c| {
            c.enable.is_some_and(|(ri, on_v, _)| {
                let s = &ctx.active_rows[ri][0];
                self.doc.as_ref().and_then(|d| d.value(self.target, s.slot())) == Some(on_v)
            })
        }).count();
        let summary = if active_cnt == 0 {
            "No filters active".to_string()
        } else {
            format!("{active_cnt} active")
        };
        if !self.menu_collapsible_heading_with_summary_ui(ui, heading, Some((&summary, active_cnt > 0)), ctx) {
            return;
        }
        let (tab, gname, active_rows) = (ctx.tab, ctx.gname, ctx.active_rows);
        let fold_id = menu_rows::fold_id(path, at);
        let indent = INDENT * (depth + 1) as f32;
        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 0, bottom: 0 })
            .show(ui, |ui| {
                egui::Grid::new(("menu_pfc_grid", tab, gname, &fold_id, self.target))
                    .num_columns(2)
                    .striped(true)
                    .spacing([18.0, 4.0])
                    .show(ui, |ui| {
                        for (ci, c) in block.criteria.iter().enumerate() {
                            let enabled_crit = match c.enable {
                                Some((ri, on_v, off_v)) => {
                                    let s = &active_rows[ri][0];
                                    let on = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot())) == Some(on_v);
                                    self.draw_checkbox_cell(ui, CheckboxCell::new(ri, &c.label, on_v, off_v), ctx);
                                    on
                                }
                                None => {
                                    ui.label(RichText::new(&c.label));
                                    true
                                }
                            };
                            if !c.star_items.is_empty() {
                                self.draw_star_bar_inline(ui, &c.star_items, !enabled_crit, ctx);
                            } else if !c.value_rows.is_empty() {
                                ui.horizontal_wrapped(|ui| {
                                    for &vi in &c.value_rows {
                                        self.draw_compact_row_control(ui, ("pfc_val", ci * 100 + vi), vi, !enabled_crit, ctx);
                                    }
                                });
                            } else if let Some(arr_idx) = c.card_array_idx {
                                let in_detail = ctx.tab.starts_with("__detail");
                                let s = &active_rows[arr_idx][0];
                                let r = ui.selectable_label(ctx.current == Some(arr_idx), RichText::new("Selected on camera card").small().weak())
                                    .on_hover_text("Camera-selected card dates/folders; click to inspect raw slots");
                                crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
                                if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id) {
                                    *ctx.pick_item = Some((s.name.clone(), s.key.clone()));
                                    if !in_detail {
                                        self.focus = Focus::Items;
                                    }
                                }
                            } else {
                                ui.label("");
                            }
                            ui.end_row();
                        }
                    });
                let edited_flags: Vec<usize> = block
                    .internal_flags
                    .iter()
                    .chain(&block.extra_rows)
                    .copied()
                    .filter(|&ri| active_rows[ri].iter().any(|l| self.changed(l)))
                    .collect();
                if !edited_flags.is_empty() {
                    ui.add_space(4.0);
                    egui::CollapsingHeader::new(RichText::new(format!("Additional edited filter records ({})", edited_flags.len())).small())
                        .id_salt(("pfc_extra", tab, gname, self.target))
                        .open(if tab.starts_with("__detail") { self.detail_nav.inline_fold_cmd.get() } else { None })
                        .show(ui, |ui| {
                            for ri in edited_flags {
                                let in_detail = tab.starts_with("__detail");
                                let s = &active_rows[ri][0];
                                ui.horizontal(|ui| {
                                    let r = ui.selectable_label(ctx.current == Some(ri), RichText::new(&s.name).small());
                                    if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id) {
                                        *ctx.pick_item = Some((s.name.clone(), s.key.clone()));
                                        if !in_detail {
                                            self.focus = Focus::Items;
                                        }
                                    }
                                    let enabled = self.draw_compact_row_control(ui, ("pfc_ext", ri), ri, false, ctx);
                                    if !enabled {
                                        crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
                                    }
                                });
                            }
                        });
                }
            });
        ui.add_space(4.0);
    }

    pub(crate) fn menu_copy_form_ui(
        &mut self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        block: &CopyFormBlock,
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let HeadingSpec { depth, path, at, .. } = heading;
        let summary = block.summary_row.map(|ri| {
            let s = &ctx.active_rows[ri][0];
            let v = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
            Self::describe(s, v)
        });
        let sum_ref = summary.as_deref().map(|t| (t, false));
        if !self.menu_collapsible_heading_with_summary_ui(ui, heading, sum_ref, ctx) {
            return;
        }
        let (tab, gname, active_rows) = (ctx.tab, ctx.gname, ctx.active_rows);
        let fold_id = menu_rows::fold_id(path, at);
        let indent = INDENT * (depth + 1) as f32;
        let draw_sel_row = |app: &mut Self, ui: &mut egui::Ui, salt: usize, lbl: &str, ri: usize, ctx: &mut MenuPanelCtx<'_>| {
            let in_detail = ctx.tab.starts_with("__detail");
            let s = &active_rows[ri][0];
            let edited = active_rows[ri].iter().any(|l| app.changed(l));
            let mut rt = RichText::new(if edited { format!("{EDIT_MARK} {lbl}") } else { lbl.to_string() });
            if edited {
                rt = rt.color(tone::edit(ui.visuals())).strong();
            }
            let r = ui.scope(|ui| {
                ui.set_min_width(136.0);
                ui.selectable_label(ctx.current == Some(ri), rt).on_hover_text(&s.name)
            }).inner;
            if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id) {
                *ctx.pick_item = Some((s.name.clone(), s.key.clone()));
                if !in_detail {
                    app.focus = Focus::Items;
                }
            }
            let enabled = app.draw_compact_row_control(ui, ("copy_val", salt), ri, false, ctx);
            if !enabled {
                crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
            }
            ui.end_row();
        };
        let copy_rating_active = match block.gate_key.as_deref() {
            Some(gk) if !block.gate_values.is_empty() => block.entries.iter().find_map(|e| match e {
                CopyFormRow::Selector { row_idx, .. } => {
                    let s = &active_rows[*row_idx][0];
                    if s.key == gk {
                        let v = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
                        Some(v.is_some_and(|val| block.gate_values.contains(&val)))
                    } else {
                        None
                    }
                }
                _ => None,
            }).unwrap_or(true),
            _ => true,
        };
        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 2, bottom: 4 })
            .show(ui, |ui| {
                let mut i = 0usize;
                let mut grid_seq = 0usize;
                while i < block.entries.len() {
                    match &block.entries[i] {
                        CopyFormRow::StarBar(items) => {
                            ui.add_space(2.0);
                            let bar_lbl = block.caption.as_deref().unwrap_or("Rating");
                            let mut lbl_rt = RichText::new(bar_lbl);
                            if !copy_rating_active {
                                lbl_rt = lbl_rt.weak();
                            }
                            ui.label(lbl_rt);
                            self.draw_star_bar_inline(ui, items, !copy_rating_active, ctx);
                            ui.add_space(2.0);
                            i += 1;
                        }
                        CopyFormRow::Selector { .. } => {
                            let start = i;
                            while i < block.entries.len() && matches!(block.entries[i], CopyFormRow::Selector { .. }) {
                                i += 1;
                            }
                            egui::Grid::new(("menu_copy_grid", tab, gname, &fold_id, self.target, grid_seq))
                                .num_columns(2)
                                .striped(true)
                                .spacing([18.0, 4.0])
                                .show(ui, |ui| {
                                    for (offset, entry) in block.entries[start..i].iter().enumerate() {
                                        if let CopyFormRow::Selector { row_idx, label } = entry {
                                            draw_sel_row(self, ui, start + offset, label, *row_idx, ctx);
                                        }
                                    }
                                });
                            grid_seq += 1;
                        }
                    }
                }
            });
        ui.add_space(4.0);
    }
}

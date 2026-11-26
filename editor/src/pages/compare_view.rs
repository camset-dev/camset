//! Compare's view: the matrix of columns, its picker, the change map beside it, and the record map of every record.

use crate::*;
use egui_extras::{Column, TableBuilder};

/// The narrowest a text column of the record map may be dragged: a sliver that still shows its grip and a little text
/// (with an ellipsis). The settings matrix keeps its own floors (its name column and its copy-arrow gap column).
const TEXT_MIN: f32 = 24.0;

impl App {
    /// The column picker shared by the settings matrix and the record map: one row of section
    /// toggles per open file, the sets the camera's menu shown offers and any column chosen already (`picker_sets`, the
    /// page's too).
    fn column_picker(&mut self, ui: &mut egui::Ui) {
        self.prune_cols();
        let sections = self.picker_sets(self.compare_menu().as_deref(), &self.cols);
        let mut sources = Vec::new();
        if self.base.is_some() { sources.push(Src::Base); }
        if self.doc.is_some() { sources.push(Src::A); }
        if self.compare.is_some() { sources.push(Src::B); }
        for src in sources {
            ui.horizontal_wrapped(|ui| {
                let file = self.file_name_of(src);
                ui.label(RichText::new(format!("{} {file}:", src.letter())).strong().color(src.tone(ui.visuals())));
                for &section in &sections {
                    let c = Col { src, section };
                    let mut on = self.cols.contains(&c);
                    let short = self.schema.camera.short_name(section);
                    if ui.toggle_value(&mut on, short).on_hover_text(self.schema.camera.target_name(section)).changed() {
                        if on { self.cols.push(c) } else { self.cols.retain(|x| *x != c) }
                        self.diff_cursor = None;
                    }
                }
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
                    for (ri, r) in base_sec.records.iter().enumerate() {
                        let off = offsets.get(ri).copied().unwrap_or_default();
                        let setting = self.setting_at(in_set, r.id);
                        let cell = |rec: Option<&camset_editor::camset::Record>| -> String {
                            match rec {
                                None => "—".into(),
                                Some(rec) => match &setting {
                                    Some(s) if s.text.is_some() => rec.text().unwrap_or_default(),
                                    Some(s) if s.scalar && s.index.is_none() => if self.show_raw { format!("{} [{}]", Self::describe(s, rec.as_int()), rec.display_value()) } else { Self::describe(s, rec.as_int()) },
                                    _ => rec.display_value(),
                                },
                            }
                        };
                        let values: Vec<(String, bool)> = cols.iter().map(|c| {
                            let rec = set_of(*c).and_then(|s| s.sections.get(c.section)).and_then(|s| s.get(r.id));
                            (cell(rec), rec.is_some_and(|x| x.value != r.value))
                        }).collect();
                        let differs = values.iter().any(|(_, d)| *d);
                        if self.matrix_only_diff && !differs { continue; }
                        let id = format!("0x{:04x}", r.id);
                        if !q.is_empty() && !id.contains(&q) && !setting.as_ref().is_some_and(|s| s.name.to_lowercase().contains(&q) || s.group.to_lowercase().contains(&q)) && !values.iter().any(|(v, _)| v.to_lowercase().contains(&q)) {
                            continue;
                        }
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
                                    let resp = egui::Frame::new().fill(fill).inner_margin(egui::Margin::symmetric(4, 1)).corner_radius(3.0)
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

    /// A compare column's name as a header, in its file's colour; Base and view-only files carry a lock.
    pub(crate) fn col_title(&self, ui: &mut egui::Ui, c: Col) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(self.col_name(c)).strong().color(c.src.tone(ui.visuals())));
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
            ui.painter().rect_stroke(rect, 4.0, egui::Stroke::new(1.0_f32, border), egui::StrokeKind::Inside);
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
                    ui.allocate_exact_size(Self::ARROW, egui::Sense::hover());
                } else {
                    let hover = [Some(Self::arrow_words(&self.col_name(from), &self.col_name(to))), self.fraction_words(&linked[0])]
                        .into_iter().flatten().collect::<Vec<_>>().join("\n\n");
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
        let n = self.mm_rows.len();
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
        for (i, m) in self.mm_rows.iter().enumerate() {
            let color = match m {
                RowMark::Same => continue,
                RowMark::Differs => tone::differs_mark(&v),
                RowMark::Edited => tone::edit(&v),
                RowMark::Conflict => tone::bad(&v),
            };
            painter.rect_filled(egui::Rect::from_min_size(egui::pos2(rect.left(), y(i)), egui::vec2(rect.width(), row_h)), 0.0, color);
        }
        if let Some((a, b)) = self.mm_visible {
            let r = egui::Rect::from_min_max(egui::pos2(rect.left(), y(a)), egui::pos2(rect.right(), y(b + 1).min(rect.bottom())));
            let t = v.strong_text_color();
            painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(t.r(), t.g(), t.b(), 28));
            painter.rect_stroke(r, 0.0, egui::Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(t.r(), t.g(), t.b(), 140)), egui::StrokeKind::Inside);
        }
        if let Some(c) = self.diff_cursor.filter(|c| *c < n) {
            painter.rect_filled(egui::Rect::from_min_size(egui::pos2(rect.left() - 2.0, y(c)), egui::vec2(rect.width() + 4.0, row_h.max(2.0))), 0.0, v.strong_text_color());
        }
        if resp.clicked() || resp.dragged() {
            if let Some(p) = resp.interact_pointer_pos() {
                let i = (((p.y - rect.top()) / rect.height()) * n as f32).floor().clamp(0.0, (n - 1) as f32) as usize;
                self.scroll_to_row = Some(i);
                self.diff_cursor = Some(i);
            }
        }
        resp.on_hover_text("Change map: every row of the comparison, differences in pale amber, your edits orange, changes that clash red. Click to jump.");
    }

    /// "← Back to Compare" at the head of Edit's row, while Edit still shows the setting Compare opened; once the
    /// person goes elsewhere on their own (another setting, group, page or set) it is gone for good.
    pub(crate) fn back_to_compare_ui(&mut self, ui: &mut egui::Ui) {
        let Some(f) = &self.from_compare else { return };
        if self.mode != Mode::Edit || self.view != f.view || self.group != f.group || self.item != f.item || self.target != f.target {
            self.from_compare = None;
            return;
        }
        if ui.button("← Back to Compare").on_hover_text("Return to Compare, on the row this setting was opened from").clicked() {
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
        is_filtered: bool,
        actions: &mut Vec<Action>,
    ) {
        if i > 0 && ui.button("Make baseline").on_hover_text("Compare the other columns with this column").clicked() {
            self.cols.swap(0, i);
            self.diff_cursor = None;
            ui.close_menu();
        }
        if ui.button("Remove column").clicked() {
            self.cols.retain(|x| x != &c);
            self.diff_cursor = None;
            ui.close_menu();
        }
        for (ti, tc2) in cols.iter().enumerate().filter(|(ti, tc2)| editable_cols[*ti] && **tc2 != c) {
            let _ = ti;
            let dst_name = self.col_name(*tc2);
            if ui.button(format!("Copy all shown rows to {dst_name}")).clicked() {
                self.copying_over(shown.iter().copied());
                for (_, _, linked) in shown {
                    actions.extend(self.copy_row(linked, c, *tc2));
                }
                self.pin_families_for((c.src == tc2.src).then_some(c.section), *tc2, actions);
                ui.close_menu();
            }
            if is_filtered && ui.button(format!("Copy ALL settings to {dst_name}")).clicked() {
                let all_rows = self.compare_rows_in(self.compare_menu().as_deref(), &BarKey::All, "", cols);
                self.copying_over(all_rows.iter());
                for (_, _, linked) in all_rows.iter() {
                    actions.extend(self.copy_row(linked, c, *tc2));
                }
                self.pin_families_for((c.src == tc2.src).then_some(c.section), *tc2, actions);
                ui.close_menu();
            }
        }
    }

    /// Beyond Compare–style session switcher between Files & Memories compare and side-by-side Live Modes.
    fn compare_session_bar(&mut self, ui: &mut egui::Ui) {
        if !self.has_live_modes() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Compare:").strong());
            if ui.selectable_label(self.compare_session == CompareSession::FilesAndMemories, "Side by Side")
                .on_hover_text("Compare any open files or saved Memories side by side in any columns")
                .clicked()
            {
                self.compare_session = CompareSession::FilesAndMemories;
                self.diff_cursor = None;
            }
            if ui.selectable_label(self.compare_session == CompareSession::LiveModes, self.live_modes_tab_label())
                .on_hover_text("Compare shooting-mode menus side by side within one file (Live current settings, or a saved Memory slot)")
                .clicked()
            {
                self.compare_session = CompareSession::LiveModes;
                self.diff_cursor = None;
            }
        });
        ui.add_space(2.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn live_mode_col_header_menu(
        &mut self,
        ui: &mut egui::Ui,
        src: Src,
        slot: Option<usize>,
        mode_name: &str,
        ci: usize,
        mode_cols: &[String],
        shown_rows: &[&Row],
        editable: bool,
        is_filtered: bool,
        actions: &mut Vec<Action>,
    ) {
        if ci > 0 && ui.button("Make baseline").on_hover_text("Compare the other modes with this mode").clicked() {
            if self.live_mode_cols.is_empty() {
                self.live_mode_cols = mode_cols.to_vec();
            }
            if ci < self.live_mode_cols.len() {
                self.live_mode_cols.swap(0, ci);
            }
            self.diff_cursor = None;
            ui.close_menu();
        }
        if ui.button("Remove column").clicked() {
            if self.live_mode_cols.is_empty() {
                self.live_mode_cols = mode_cols.to_vec();
            }
            self.live_mode_cols.retain(|m| m != mode_name);
            self.diff_cursor = None;
            ui.close_menu();
        }
        if editable {
            let entry = self.compare_key();
            let q = self.search.clone();
            for other in mode_cols.iter().filter(|m| m.as_str() != mode_name) {
                if ui.button(format!("Copy all shown rows to {other}")).clicked() {
                    self.copying_over(shown_rows.iter().copied());
                    let mut n = 0;
                    for r in shown_rows {
                        let acts = self.copy_live_mode_row(src, &r.2, mode_name, other, slot);
                        if !acts.is_empty() { n += 1; }
                        actions.extend(acts);
                    }
                    self.status = format!("{n} setting(s) copied from {mode_name} into {other}");
                    ui.close_menu();
                }
                if is_filtered && ui.button(format!("Copy ALL settings to {other}")).clicked() {
                    let all_rows = self.live_mode_union_rows(&BarKey::All, &q, mode_cols, slot);
                    let _ = &entry;
                    let full_rows = if q.is_empty() {
                        all_rows
                    } else {
                        self.live_mode_union_rows(&BarKey::All, "", mode_cols, slot)
                    };
                    self.copying_over(full_rows.iter());
                    let mut n = 0;
                    for r in &full_rows {
                        let acts = self.copy_live_mode_row(src, &r.2, mode_name, other, slot);
                        if !acts.is_empty() { n += 1; }
                        actions.extend(acts);
                    }
                    self.status = format!("{n} setting(s) copied from {mode_name} into {other}");
                    ui.close_menu();
                }
            }
        }
    }

    /// Advance `diff_cursor` and `scroll_to_row` by `diff_step` over `diff_rows`, clearing out-of-range cursors.
    fn step_diff_cursor(&mut self, shown_len: usize, diff_rows: &[usize]) {
        if self.diff_step != 0 && !diff_rows.is_empty() {
            let pos = match (self.diff_cursor, self.diff_step) {
                (Some(c), 1) => diff_rows.iter().position(|i| *i > c).unwrap_or(0),
                (Some(c), _) => diff_rows.iter().rposition(|i| *i < c).unwrap_or(diff_rows.len() - 1),
                (None, 1) => 0,
                (None, _) => diff_rows.len() - 1,
            };
            self.diff_cursor = Some(diff_rows[pos]);
            self.scroll_to_row = self.diff_cursor;
        }
        self.diff_step = 0;
        if self.diff_cursor.is_some_and(|c| c >= shown_len) {
            self.diff_cursor = None;
        }
    }

    /// Previous/Next difference navigation buttons shared between matrix views.
    fn diff_nav_buttons_ui(&mut self, ui: &mut egui::Ui, diff_rows: &[usize]) {
        ui.separator();
        let at = self.diff_cursor.and_then(|c| diff_rows.iter().position(|i| *i == c));
        if ui.add_enabled(!diff_rows.is_empty(), egui::Button::new("⏶ Previous")).on_hover_text("Previous difference (Shift+F3 or Alt+Up)").clicked() {
            self.diff_step = -1;
        }
        if ui.add_enabled(!diff_rows.is_empty(), egui::Button::new("⏷ Next")).on_hover_text("Next difference (F3 or Alt+Down)").clicked() {
            self.diff_step = 1;
        }
        ui.label(match at {
            Some(k) => format!("difference {} of {}", k + 1, diff_rows.len()),
            None => format!("{} differences", diff_rows.len()),
        });
    }

    /// Unfold the tab and group holding `scroll_to_row`, if any.
    fn unfold_scroll_target(&mut self, tab: &str, group: &str) {
        self.matrix_closed.remove(&(tab.to_string(), String::new()));
        self.matrix_closed.remove(&(tab.to_string(), group.to_string()));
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

    /// Copy-all menu for Shooting Modes matrix view.
    #[allow(clippy::too_many_arguments)]
    fn live_modes_copy_all_menu_ui(
        &mut self,
        ui: &mut egui::Ui,
        src: Src,
        slot: Option<usize>,
        mode_cols: &[String],
        set_options: &[(Option<usize>, String)],
        shown_rows: &[&Row],
        is_filtered: bool,
        actions: &mut Vec<Action>,
    ) {
        ui.menu_button("Copy all ▾", |ui| {
            ui.set_min_width(240.0);
            let set_lbl = set_options.iter().find(|(o, _)| *o == slot).map(|(_, l)| l.as_str()).unwrap_or("Live");
            ui.label(RichText::new(format!("Shooting modes · {set_lbl}")).small().strong().color(tone::weak(ui.visuals())));
            for from_m in mode_cols {
                for to_m in mode_cols {
                    if from_m == to_m {
                        continue;
                    }
                    let lbl = if is_filtered {
                        format!("Copy shown rows ({}): {from_m} → {to_m}", shown_rows.len())
                    } else {
                        format!("Copy all settings ({}): {from_m} → {to_m}", shown_rows.len())
                    };
                    if ui.button(lbl).clicked() {
                        self.copying_over(shown_rows.iter().copied());
                        let mut n = 0;
                        for r in shown_rows {
                            let acts = self.copy_live_mode_row(src, &r.2, from_m, to_m, slot);
                            if !acts.is_empty() { n += 1; }
                            actions.extend(acts);
                        }
                        self.status = format!("{n} setting(s) copied from {from_m} into {to_m}");
                        ui.close_menu();
                    }
                    if is_filtered && ui.button(format!("Copy ALL settings: {from_m} → {to_m}")).clicked() {
                        let all_rows = self.live_mode_union_rows(&BarKey::All, "", mode_cols, slot);
                        self.copying_over(all_rows.iter());
                        let mut n = 0;
                        for r in &all_rows {
                            let acts = self.copy_live_mode_row(src, &r.2, from_m, to_m, slot);
                            if !acts.is_empty() { n += 1; }
                            actions.extend(acts);
                        }
                        self.status = format!("{n} setting(s) copied from {from_m} into {to_m}");
                        ui.close_menu();
                    }
                }
            }
        }).response.on_hover_text("Copy shown differences or entire mode settings between visible shooting modes");
    }

    /// Three-way summary counts, class filter, and merge/conflict buttons.
    fn three_way_bar_ui(
        &mut self,
        ui: &mut egui::Ui,
        rows: &[Row],
        tc: (Col, Col, Col),
        editable_a: bool,
        editable_b: bool,
        actions: &mut Vec<Action>,
    ) {
        let (tb, ta, tbb) = tc;
        let classes: Vec<Three> = rows.iter().map(|r| self.three_way(tc, &r.2[0])).collect();
        let count = |k: Three| classes.iter().filter(|c| **c == k).count();
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Three-way:").strong().color(Src::Base.tone(ui.visuals())));
            ui.label(format!("{} changed in A, {} in B, {} the same change, {} conflicts", count(Three::AOnly), count(Three::BOnly), count(Three::Both), count(Three::Conflict)))
                .on_hover_text(format!("{} against {} and {}", self.col_name(tb), self.col_name(ta), self.col_name(tbb)));
            let r = egui::ComboBox::from_id_salt("three_filter").selected_text(self.three_filter.label()).show_ui(ui, |ui| {
                for f in [ThreeFilter::All, ThreeFilter::AOnly, ThreeFilter::BOnly, ThreeFilter::Both, ThreeFilter::Conflicts] {
                    if ui.selectable_value(&mut self.three_filter, f, f.label()).changed() { self.diff_cursor = None; self.cmp_kept = None; }
                }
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

    /// Copy-all menu for standard column matrix view (columns and dial memories).
    #[allow(clippy::too_many_arguments)]
    fn copy_all_menu_ui(
        &mut self,
        ui: &mut egui::Ui,
        cols: &[Col],
        editable_cols: &[bool],
        shown: &[&Row],
        dial_sets: &[usize],
        is_filtered: bool,
        actions: &mut Vec<Action>,
    ) {
        ui.menu_button("Copy all ▾", |ui| {
            ui.set_min_width(240.0);
            let mut any_col = false;
            for from in cols {
                for (ti, to) in cols.iter().enumerate() {
                    if !editable_cols[ti] || from == to {
                        continue;
                    }
                    if !any_col {
                        ui.label(RichText::new("Compare columns").small().strong().color(tone::weak(ui.visuals())));
                        any_col = true;
                    }
                    let (fnm, tnm) = (self.col_name(*from), self.col_name(*to));
                    let lbl = if is_filtered {
                        format!("Copy shown rows ({}): {fnm} → {tnm}", shown.len())
                    } else {
                        format!("Copy all settings ({}): {fnm} → {tnm}", shown.len())
                    };
                    if ui.button(lbl).clicked() {
                        self.copying_over(shown.iter().copied());
                        let mut copied_n = 0;
                        for (_, _, linked) in shown {
                            let r = self.copy_row(linked, *from, *to);
                            if !r.is_empty() { copied_n += 1; }
                            actions.extend(r);
                        }
                        self.pin_families_for((from.src == to.src).then_some(from.section), *to, actions);
                        self.status = format!("{copied_n} row(s) copied from {fnm} into {tnm}");
                        ui.close_menu();
                    }
                    if is_filtered && ui.button(format!("Copy ALL settings: {fnm} → {tnm}")).clicked() {
                        let all_rows = self.compare_rows_in(self.compare_menu().as_deref(), &BarKey::All, "", cols);
                        self.copying_over(all_rows.iter());
                        let mut copied_n = 0;
                        for (_, _, linked) in all_rows.iter() {
                            let r = self.copy_row(linked, *from, *to);
                            if !r.is_empty() { copied_n += 1; }
                            actions.extend(r);
                        }
                        self.pin_families_for((from.src == to.src).then_some(from.section), *to, actions);
                        self.status = format!("{copied_n} row(s) copied from {fnm} into {tnm}");
                        ui.close_menu();
                    }
                }
            }
            if !dial_sets.is_empty() {
                if any_col {
                    ui.separator();
                }
                let heading = if self.letters_in_use() { "Dial Memories (File A)" } else { "Dial Memories" };
                ui.label(RichText::new(heading).small().strong().color(tone::weak(ui.visuals())));
                let every = self.whole_set_note(!self.search.trim().is_empty() || self.compare_entry != BarKey::All || self.compare_menu().is_some());
                for &section in dial_sets {
                    let m = Col::a(section);
                    let live = Col::a(0);
                    let (label, hover, said) = self.recall_words(section, &every, "");
                    if ui.button(label).on_hover_text(hover).clicked() {
                        for (_, _, linked) in self.memory_rows() {
                            actions.extend(self.copy_row(&linked, m, live));
                        }
                        self.pin_families(Some(section), 0, actions);
                        self.status = said;
                        ui.close_menu();
                    }
                    let (label, hover, said) = self.register_words(section, &every, "");
                    if ui.button(label).on_hover_text(hover).clicked() {
                        for (_, _, linked) in self.memory_rows() {
                            actions.extend(self.copy_row(&linked, live, m));
                        }
                        self.pin_families(Some(0), section, actions);
                        self.status = said;
                        ui.close_menu();
                    }
                }
            }
        }).response.on_hover_text("Copy shown rows, entire columns, or recall/register a Dial Memory");
    }

    fn live_modes_matrix_view(&mut self, ui: &mut egui::Ui) -> Vec<Action> {
        let mut actions = Vec::new();
        let src = self.effective_live_mode_src();
        let all_menus: Vec<String> = self.menus().iter().map(|m| m.name.clone()).collect();
        if self.live_mode_cols.is_empty() {
            self.live_mode_cols = all_menus.clone();
        }
        let set_options = self.mode_set_options(src);
        if !set_options.iter().any(|(o, _)| *o == self.live_mode_slot) {
            self.live_mode_slot = None;
        }
        let slot = self.live_mode_slot;
        if self.doc.is_some() && self.compare.is_some() {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("File:").strong());
                for s in [Src::A, Src::B] {
                    let name = self.file_name_of(s);
                    if ui.selectable_label(src == s, format!("{} · {name}", s.letter())).clicked() {
                        self.live_mode_src = s;
                        self.diff_cursor = None;
                    }
                }
            });
        }
        if set_options.len() > 1 {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Set:").strong());
                for (opt, lbl) in &set_options {
                    let tip = if opt.is_none() {
                        "Current camera settings saved in this file outside the numbered Memory slots (one set per shooting mode, not a live camera connection)".to_string()
                    } else {
                        format!("Settings saved in {lbl} for each shooting mode in this file")
                    };
                    if ui.selectable_label(slot == *opt, lbl).on_hover_text(tip).clicked() {
                        self.live_mode_slot = *opt;
                        self.diff_cursor = None;
                    }
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Modes:").strong());
            for m in &all_menus {
                let mut on = self.live_mode_cols.contains(m);
                if ui.toggle_value(&mut on, m).changed() {
                    if on {
                        if !self.live_mode_cols.contains(m) {
                            self.live_mode_cols.push(m.clone());
                        }
                    } else {
                        self.live_mode_cols.retain(|x| x != m);
                    }
                    self.diff_cursor = None;
                }
            }
        });
        ui.label(RichText::new("The first mode is the baseline; cells that differ from it are shaded, edits are orange with a pencil, and — means that setting is not in that mode's menu. Click any editable cell to change it, use ← / → to copy values between modes, or click a column header ▾ for column actions.").small().color(tone::weak(ui.visuals())));
        ui.separator();

        let mode_cols = self.active_live_modes();
        if mode_cols.len() < 2 {
            ui.label("Pick at least two modes.");
            self.mm_rows.clear();
            return actions;
        }
        let editable = src != Src::Base && self.editable_src(src);
        let rows = self.live_mode_union_rows(&self.compare_key(), &self.search, &mode_cols, slot);
        let evals: Vec<LiveModeRow> = rows.iter().map(|r| self.eval_live_mode_row(src, &mode_cols, r, slot, self.show_raw)).collect();
        let mode_only_count = evals.iter().filter(|e| e.mode_only && !e.differs).count();
        let counts: Vec<usize> = (0..mode_cols.len()).map(|ci| evals.iter().filter(|e| e.cells[ci].differs).count()).collect();
        let kept = |k: usize| self.cmp_kept.as_ref().is_some_and(|(t, n)| rows[k].0 == *t && rows[k].2[0].key == *n);
        let picked: Vec<usize> = (0..rows.len())
            .filter(|&k| !self.matrix_only_diff || evals[k].differs || (self.live_mode_include_only && evals[k].mode_only) || kept(k))
            .collect();
        let shown_rows: Vec<&Row> = picked.iter().map(|&k| &rows[k]).collect();
        let shown: Vec<&LiveModeRow> = picked.iter().map(|&k| &evals[k]).collect();

        if let Some((tab, key)) = self.compare_row_to.take() {
            if let Some(i) = shown.iter().position(|e| e.tab == tab && e.linked[0].key == key) {
                self.diff_cursor = Some(i);
                self.scroll_to_row = Some(i);
            }
        }
        let diff_rows: Vec<usize> = shown.iter().enumerate().filter(|(_, e)| e.differs).map(|(i, _)| i).collect();
        self.step_diff_cursor(shown.len(), &diff_rows);

        let is_filtered = self.matrix_only_diff || !self.search.trim().is_empty() || self.compare_key() != BarKey::All;
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{} of {} settings shown", shown.len(), evals.len()));
            if self.matrix_only_diff && mode_only_count > 0
                && ui.checkbox(&mut self.live_mode_include_only, format!("Include mode-only settings ({mode_only_count})"))
                    .on_hover_text("Also show settings that appear in only some mode menus (shown as — elsewhere)").changed()
            {
                self.diff_cursor = None;
            }
            let ctx = ui.ctx().clone();
            let keys = |s: &egui::KeyboardShortcut| ctx.format_shortcut(s);
            if ui.button("Collapse all").on_hover_text(format!("Fold every tab and group; click a tab or group heading to open it ({})", keys(&KEY_COLLAPSE_ALL))).clicked() {
                self.fold_all(true);
            }
            if ui.button("Expand all").on_hover_text(format!("Open every tab and group ({})", keys(&KEY_EXPAND_ALL))).clicked() {
                self.fold_all(false);
            }
            if editable {
                self.live_modes_copy_all_menu_ui(ui, src, slot, &mode_cols, &set_options, &shown_rows, is_filtered, &mut actions);
            }
            self.diff_nav_buttons_ui(ui, &diff_rows);
        });
        if self.diff_step != 0 {
            ui.ctx().request_repaint();
        }

        let cursor_color = ui.visuals().strong_text_color();
        if let Some((t, g)) = self.scroll_to_row.and_then(|i| shown.get(i)).map(|ev| (ev.tab.clone(), ev.group.clone())) {
            self.unfold_scroll_target(&t, &g);
        }
        let scroll_to = self.scroll_to_row.take();
        let cursor = self.diff_cursor;
        let tally = Self::build_matrix_tally(shown.iter().map(|ev| (ev.tab.as_str(), ev.group.as_str(), ev.differs)));
        let marks: Vec<RowMark> = shown.iter().map(|e| e.mark).collect();
        let mut visible: Option<(usize, usize)> = None;
        let clip = ui.clip_rect();
        let ncols = 2 * mode_cols.len();
        let body = egui::TextStyle::Body.resolve(ui.style());
        let name_w = ui.fonts(|f| shown.iter().map(|e| f.layout_no_wrap(e.title.clone(), body.clone(), Color32::WHITE).size().x)
            .fold(130.0_f32, f32::max)).min(460.0) + 2.0;
        let cell_w = 180.0;
        let row_h = self.matrix_row_h.get();
        let mut drawn_h = 0.0_f32;
        let mut open_edit: Option<(Setting, Option<String>, usize, String)> = None;
        let head_h = ui.fonts(|f| {
            f.row_height(&egui::TextStyle::Body.resolve(ui.style())) + f.row_height(&egui::TextStyle::Small.resolve(ui.style()))
        }) + 6.0;
        let full_h = ui.spacing().interact_size.y;
        let gap_w = Self::transfer_gutter_w(editable, editable);
        let dest_color = src.tone(ui.visuals());
        let mode_secs: Vec<Option<usize>> = mode_cols.iter().map(|m| self.mode_section_for(src, m, slot)).collect();

        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 4.0);
            let mut t = TableBuilder::new(ui)
                .id_salt("live_modes_matrix")
                .striped(true)
                .resizable(true)
                .vscroll(false)
                .column(Column::initial(name_w).clip(true).at_least(80.0));
            for i in 0..mode_cols.len() {
                if i > 0 {
                    t = t.column(Column::exact(gap_w).resizable(false));
                }
                t = t.column(Column::initial(cell_w + 8.0).clip(true).at_least(40.0));
            }
            t.header(head_h, |mut h| {
                h.col(|ui| { ui.horizontal(|ui| { ui.set_width(ui.max_rect().width()); ui.strong("Setting"); }); });
                for (ci, mode_name) in mode_cols.iter().enumerate() {
                    if ci > 0 {
                        h.col(|ui| {
                            if gap_w > 0.0 {
                                Self::transfer_gutter_bg(ui);
                                Self::transfer_gutter_header(ui, "⇄", "Transfer column: click ← or → to copy a setting between adjacent modes");
                            }
                        });
                    }
                    let head_title = match mode_secs[ci] {
                        Some(sec) if slot.is_some() => format!("{mode_name} · {}", self.schema.camera.short_name(sec)),
                        _ => mode_name.clone(),
                    };
                    h.col(|ui| {
                        let sub = if ci == 0 { "the others are compared with it".to_string() } else { format!("{} differ", counts[ci]) };
                        let r = ui.vertical(|ui| {
                            ui.set_width(ui.max_rect().width());
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&head_title).strong().color(dest_color));
                                if !editable {
                                    ui.label(RichText::new("🔒").small().color(tone::weak(ui.visuals()))).on_hover_text("View-only file");
                                }
                                ui.menu_button("▾", |ui| self.live_mode_col_header_menu(ui, src, slot, mode_name, ci, &mode_cols, &shown_rows, editable, is_filtered, &mut actions)).response
                                    .on_hover_text("Mode column actions: make baseline, copy rows, or remove column");
                            });
                            ui.label(RichText::new(sub).small().color(tone::weak(ui.visuals())));
                        }).response;
                        r.context_menu(|ui| self.live_mode_col_header_menu(ui, src, slot, mode_name, ci, &mode_cols, &shown_rows, editable, is_filtered, &mut actions));
                    });
                }
            })
            .body(|mut body| {
                let mut last_group = (String::new(), String::new());
                for (ri, ev) in shown.iter().enumerate() {
                    let tab_key = (ev.tab.clone(), String::new());
                    if ev.tab != last_group.0 {
                        let closed = self.matrix_closed.contains(&tab_key);
                        let (n, d) = tally.get(&tab_key).copied().unwrap_or_default();
                        body.row(full_h, |mut tr| {
                            tr.col(|ui| {
                                let head = RichText::new(format!("{} {}", if closed { "⏵" } else { "⏷" }, ev.tab)).strong().size(15.0).color(tab_ink(ui.visuals(), &self.schema.camera, &ev.tab));
                                if ui.add(egui::Label::new(head).sense(egui::Sense::click())).on_hover_text("Click to fold or open the tab").clicked() {
                                    if closed { self.matrix_closed.remove(&tab_key); } else { self.matrix_closed.insert(tab_key.clone()); }
                                }
                            });
                            tr.col(|ui| { ui.label(RichText::new(format!("{n} settings · {d} differ")).small().color(tone::weak(ui.visuals()))); });
                            for _ in 0..ncols - 2 { tr.col(|_| {}); }
                        });
                        last_group = (ev.tab.clone(), String::new());
                    }
                    let tab_closed = self.matrix_closed.contains(&tab_key);
                    let group_key = (ev.tab.clone(), ev.group.clone());
                    if !tab_closed && ev.group != last_group.1 {
                        let closed = self.matrix_closed.contains(&group_key);
                        let (n, d) = tally.get(&group_key).copied().unwrap_or_default();
                        body.row(full_h, |mut tr| {
                            tr.col(|ui| {
                                let head = RichText::new(format!("   {} {}", if closed { "⏵" } else { "⏷" }, ev.group)).strong().color(tab_ink(ui.visuals(), &self.schema.camera, &ev.tab));
                                if ui.add(egui::Label::new(head).sense(egui::Sense::click())).on_hover_text("Click to fold or open the group").clicked() {
                                    if closed { self.matrix_closed.remove(&group_key); } else { self.matrix_closed.insert(group_key.clone()); }
                                }
                            });
                            tr.col(|ui| { ui.label(RichText::new(format!("{n} · {d} differ")).small().color(tone::weak(ui.visuals()))); });
                            for _ in 0..ncols - 2 { tr.col(|_| {}); }
                        });
                        last_group.1 = ev.group.clone();
                    }
                    if tab_closed || self.matrix_closed.contains(&group_key) {
                        continue;
                    }
                    let top = body.ui_mut().cursor().top();
                    let on_screen = top <= clip.bottom() + row_h && top + row_h >= clip.top() - row_h;
                    if !on_screen && scroll_to != Some(ri) {
                        body.row(row_h, |mut tr| { for _ in 0..ncols { tr.col(|_| {}); } });
                        continue;
                    }
                    let on_cursor = cursor == Some(ri);
                    let name = if on_cursor { RichText::new(&ev.title).strong().color(cursor_color) } else { RichText::new(&ev.title) };
                    let first_present = ev.cells.iter().zip(&mode_cols).find(|(c, _)| c.present);
                    let first_mode = first_present.map(|(_, m)| m.clone());
                    let first_sec = first_present.map(|(c, _)| c.section).unwrap_or(0);
                    let first_rec = first_present.map(|(c, _)| c.record.clone()).unwrap_or_else(|| ev.linked[0].clone());
                    let sw_note = if src == Src::A {
                        self.share_switch_of(&first_rec, first_sec).map(|sw| {
                            if sw.separate {
                                format!("{}: {} (modes stored independently)", sw.name, sw.now_label)
                            } else {
                                format!("{}: {} (shared modes follow together)", sw.name, sw.now_label)
                            }
                        })
                    } else {
                        None
                    };
                    let mut name_rect: Option<egui::Rect> = None;
                    body.row(full_h, |mut tr| {
                        tr.col(|ui| {
                            let name_r = ui.horizontal(|ui| {
                                ui.set_width(ui.max_rect().width());
                                let r = if src == Src::A {
                                    ui.add(egui::Label::new(name).truncate().selectable(false).sense(egui::Sense::click()))
                                } else {
                                    ui.add(egui::Label::new(name).truncate().selectable(false))
                                };
                                if src == Src::A && r.hovered() {
                                    ui.painter().hline(r.rect.x_range(), r.rect.bottom(), egui::Stroke::new(1.0_f32, ui.visuals().text_color()));
                                }
                                let tip = [
                                    Some(self.where_kept(&first_rec)),
                                    sw_note.clone(),
                                    (src == Src::A).then(|| "Click to open in Edit".to_string()),
                                ].into_iter().flatten().collect::<Vec<_>>().join("\n");
                                if src == Src::A {
                                    as_button(r, &format!("Open {} in Edit", ev.title)).on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand)
                                } else {
                                    r.on_hover_text(tip)
                                }
                            }).inner;
                            name_rect = Some(name_r.rect);
                            if src == Src::A && name_r.clicked() {
                                open_edit = Some((first_rec.clone(), first_mode.clone(), first_sec, ev.tab.clone()));
                            }
                            drawn_h = drawn_h.max(name_r.rect.height());
                            if scroll_to == Some(ri) {
                                name_r.scroll_to_me(Some(egui::Align::Center));
                            }
                            if name_r.rect.intersects(clip) {
                                visible = Some(match visible { None => (ri, ri), Some((a, _)) => (a, ri) });
                            }
                        });
                        for (ci, mode_name) in mode_cols.iter().enumerate() {
                            if ci > 0 {
                                tr.col(|ui| {
                                    if gap_w <= 0.0 {
                                        return;
                                    }
                                    Self::transfer_gutter_bg(ui);
                                    let (into_l, into_r) = ev.arrows[ci - 1];
                                    let need_w = 2.0 * Self::ARROW.x + Self::ARROW_GAP;
                                    let pad_x = ((ui.available_width() - need_w) * 0.5).max(0.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = Self::ARROW_GAP;
                                        if pad_x > 0.0 {
                                            ui.add_space(pad_x - Self::ARROW_GAP.min(pad_x));
                                        }
                                        for (on, glyph, from_m, to_m) in [(into_l, "←", &mode_cols[ci], &mode_cols[ci - 1]), (into_r, "→", &mode_cols[ci - 1], &mode_cols[ci])] {
                                            if !on {
                                                ui.allocate_exact_size(Self::ARROW, egui::Sense::hover());
                                            } else {
                                                let hover = [Some(Self::arrow_words(from_m, to_m)), self.fraction_words(&ev.linked[0])]
                                                    .into_iter().flatten().collect::<Vec<_>>().join("\n\n");
                                                if Self::transfer_arrow_button(ui, glyph, &hover, dest_color).clicked() {
                                                    actions.extend(self.copy_live_mode_row(src, &ev.linked, from_m, to_m, slot));
                                                }
                                            }
                                        }
                                    });
                                });
                            }
                            tr.col(|ui| {
                                let cell = &ev.cells[ci];
                                let cell_col = Col { src, section: cell.section };
                                let w = ui.max_rect().width();
                                let text = if cell.present {
                                    RichText::new(&cell.text)
                                } else {
                                    RichText::new("—").weak()
                                };
                                let r = Self::value_cell_w(ui, text, ci > 0 && cell.differs, cell.edited, Some(w)).interact(egui::Sense::click());
                                drawn_h = drawn_h.max(r.rect.height());
                                if !cell.present {
                                    let tip = if mode_secs[ci].is_none() {
                                        format!("No saved Memory slot in {mode_name}")
                                    } else {
                                        format!("Not in {mode_name} menu")
                                    };
                                    r.on_hover_text(tip);
                                    return;
                                }
                                let r = if cell.text.chars().count() > 26 { r.on_hover_text(&cell.text) } else { r };
                                let r = match self.unnamed_why(&cell.record, cell.val) { Some(why) => r.on_hover_text(why), None => r };
                                let r = if cell.edited { r.on_hover_text(format!("was {}", cell.was)) } else { r };
                                let r = if !cell.shared_with.is_empty() {
                                    r.on_hover_text(format!("Uses the same camera record as {}", cell.shared_with.join(", ")))
                                } else {
                                    r
                                };
                                let r = match self.locked_why(&cell.record, cell.section) { Some((why, _)) => r.on_hover_text(why), None => r };
                                let r = match self.compare_why(&cell.record) { Some(why) => r.on_hover_text(why), None => r };
                                let r = match self.fraction_words(&cell.record) { Some(why) => r.on_hover_text(why), None => r };
                                let pick_id = egui::Id::new(("cmp_live_pick", mode_name.as_str(), cell.record.key.as_str(), src, cell.section));
                                let r = if cell.editable { r.on_hover_text("Click to change this value").on_hover_cursor(egui::CursorIcon::PointingHand) } else { r };
                                let pending = cell.editable && ui.data_mut(|d| d.remove_temp::<bool>(pick_id.with("pending"))).is_some();
                                if cell.editable && (r.clicked() || pending) {
                                    Self::open_compare_picker(ui, pick_id, r.clicked());
                                }
                                if cell.editable && self.compare_picker(ui, pick_id, &r, cell_col, &cell.linked, &mut actions) {
                                    self.cmp_kept = Some((ev.tab.clone(), ev.linked[0].key.clone()));
                                }
                                let copy_targets: Vec<(usize, &String)> = mode_cols.iter().enumerate()
                                    .filter(|&(ti, _)| {
                                        ti != ci
                                            && editable
                                            && ev.cells[ti].present
                                            && (ev.cells[ti].record.key != cell.record.key || ev.cells[ti].section != cell.section)
                                            && !self.locked(&ev.cells[ti].record, ev.cells[ti].section)
                                            && self.compare_why(&ev.cells[ti].record).is_none()
                                    })
                                    .collect();
                                let sw_opt = (src == Src::A).then(|| self.share_switch_of(&cell.record, cell.section)).flatten().filter(|sw| sw.editable);
                                if !copy_targets.is_empty() || cell.editable || cell.edited || src == Src::A || sw_opt.is_some() {
                                    r.context_menu(|ui| {
                                        if !copy_targets.is_empty() {
                                            ui.label(RichText::new(format!("Copy {} from {mode_name}", ev.title)).color(tone::weak(ui.visuals())).small());
                                            for (ti, tm) in &copy_targets {
                                                let arrow = if *ti < ci { "◀" } else { "▶" };
                                                if ui.button(format!("{arrow} {tm}")).clicked() {
                                                    actions.extend(self.copy_live_mode_row(src, &ev.linked, mode_name, tm, slot));
                                                    ui.close_menu();
                                                }
                                            }
                                            ui.separator();
                                        }
                                        if cell.editable && ui.button("Change…").clicked() {
                                            ui.data_mut(|d| d.insert_temp(pick_id.with("pending"), true));
                                            ui.ctx().request_repaint();
                                            ui.close_menu();
                                        }
                                        if src == Src::A && ui.button(format!("Open in Edit ({mode_name})")).clicked() {
                                            open_edit = Some((cell.record.clone(), Some(mode_name.clone()), cell.section, ev.tab.clone()));
                                            ui.close_menu();
                                        }
                                        if cell.edited {
                                            let (words, acts) = self.cell_revert_for(&cell.linked, cell_col);
                                            if ui.button(words).clicked() {
                                                actions.extend(acts);
                                                ui.close_menu();
                                            }
                                        }
                                        if let Some(sw) = &sw_opt {
                                            ui.separator();
                                            let next_v = if sw.separate { sw.shared_val } else { sw.separate_val };
                                            if ui.button(format!("Switch {} to {}", sw.name, sw.next_label)).clicked() {
                                                actions.push(Action::Set(cell.section, sw.slot, next_v));
                                                ui.close_menu();
                                            }
                                        }
                                    });
                                }
                            });
                        }
                    });
                    if on_cursor {
                        if let Some(nr) = name_rect {
                            let ui = body.ui_mut();
                            let row = egui::Rect::from_min_max(egui::pos2(nr.left() - 4.0, nr.top() - 2.0), egui::pos2(ui.max_rect().right(), nr.bottom() + 2.0));
                            ui.painter().rect_stroke(row, 3.0, egui::Stroke::new(1.5_f32, cursor_color), egui::StrokeKind::Outside);
                        }
                    }
                }
            });
        });

        if drawn_h > 0.0 {
            self.matrix_row_h.set(drawn_h);
        }
        self.mm_rows = marks;
        self.mm_visible = visible;
        if let Some((s, m_opt, sec, tab_name)) = open_edit {
            if let Some(m) = m_opt {
                self.set_menu(&m);
            }
            self.open_in_edit_from_compare(&s, sec);
            if let Some(fc) = &mut self.from_compare {
                fc.row.0 = tab_name;
            }
        }
        actions
    }

    pub(crate) fn matrix_view(&mut self, ui: &mut egui::Ui) -> Vec<Action> {
        let mut actions = Vec::new();
        // Compare is shown: an "Open in Edit" from before is over, whether ← Back to Compare or the Compare button came here
        self.from_compare = None;
        if self.primary_doc().is_none() {
            ui.label("No file open.");
            self.mm_rows.clear();
            return actions;
        }
        self.compare_session_bar(ui);
        if self.effective_compare_session() == CompareSession::LiveModes {
            return self.live_modes_matrix_view(ui);
        }
        self.column_picker(ui);
        ui.label(RichText::new("The other columns are compared with the first: values that differ from it are shaded, edits are orange with a pencil. Arrows between columns copy values in the direction they point; click a value of A or B to change it; click a column header ▾ for column actions, or right-click a cell for more.").small().color(tone::weak(ui.visuals())));
        ui.separator();
        if self.cols.len() < 2 {
            ui.label("Pick at least two columns.");
            self.mm_rows.clear();
            return actions;
        }
        let cols = self.cols.clone();
        // the rows of the Menu's entry chosen, in the camera's menu shown, each bound to the record for that menu
        let rows = self.compare_rows(self.compare_menu().as_deref(), &self.compare_key(), &self.search);
        let editable_a = self.editable_src(Src::A);
        let editable_b = self.editable_src(Src::B);
        let three = self.three_cols();
        // each row's values and standing, worked out once a frame for the counts, the filters, the change map and the cells
        let info: Vec<RowInfo> = rows.iter().map(|r| self.row_info(&cols, three, &r.2[0])).collect();
        // per-column difference counts for the headers
        // (against each row's baseline, the first column that keeps its setting: `RowInfo::differs_at`)
        let counts: Vec<usize> = (0..cols.len()).map(|i| info.iter().filter(|x| x.differs_at(i)).count()).collect();
        // a row changed with Compare's picker stays shown until a filter changes (`cmp_kept`)
        let kept = |k: usize| self.cmp_kept.as_ref().is_some_and(|(t, n)| rows[k].0 == *t && rows[k].2[0].key == *n);
        let picked: Vec<usize> = (0..rows.len())
            .filter(|&k| !self.matrix_only_diff || info[k].differs || kept(k))
            .filter(|&k| info[k].class.is_none_or(|c| self.three_filter.keeps(c)) || kept(k))
            .collect();
        let shown: Vec<&Row> = picked.iter().map(|&k| &rows[k]).collect();
        let shown_info: Vec<&RowInfo> = picked.iter().map(|&k| &info[k]).collect();
        // back from Edit (← Back to Compare): the row the setting was opened from, under the cursor and in view
        if let Some((tab, key)) = self.compare_row_to.take() {
            if let Some(i) = shown.iter().position(|r| r.0 == tab && r.2[0].key == key) {
                self.diff_cursor = Some(i);
                self.scroll_to_row = Some(i);
            }
        }
        // three-way summary, filter and merge buttons
        if let Some(tc) = three {
            self.three_way_bar_ui(ui, &rows, tc, editable_a, editable_b, &mut actions);
        }
        // difference cursor: Next / Previous over the rows shown that differ from the baseline
        let diff_rows: Vec<usize> = shown_info.iter().enumerate().filter(|(_, x)| x.differs).map(|(i, _)| i).collect();
        self.step_diff_cursor(shown.len(), &diff_rows);
        let editable_cols: Vec<bool> = cols.iter().map(|c| c.editable() && self.editable_src(c.src)).collect();
        let is_filtered = self.matrix_only_diff || !self.search.trim().is_empty() || self.compare_entry != BarKey::All || self.three_filter != ThreeFilter::All;
        let dial_sets = if editable_a { self.dial_sets() } else { Vec::new() };
        let has_copy_all = editable_cols.iter().any(|&e| e) || !dial_sets.is_empty();
        ui.horizontal(|ui| {
            ui.label(format!("{} of {} settings shown", shown.len(), rows.len()));
            // a search that finds settings only the memories keep with no memory of the menu among the columns: why none is shown
            if let Some(note) = self.compare_memory_note(self.compare_menu().as_deref(), &self.search, &cols) {
                ui.label(RichText::new(note).small().color(tone::weak(ui.visuals())));
            }
            // the same as Cmd/Ctrl+Shift+↑ / ↓ (`fold_all`)
            let ctx = ui.ctx().clone();
            let keys = |s: &egui::KeyboardShortcut| ctx.format_shortcut(s);
            if ui.button("Collapse all").on_hover_text(format!("Fold every tab and group; click a tab or group heading to open it ({})", keys(&KEY_COLLAPSE_ALL))).clicked() {
                self.fold_all(true);
            }
            if ui.button("Expand all").on_hover_text(format!("Open every tab and group ({})", keys(&KEY_EXPAND_ALL))).clicked() { self.fold_all(false); }
            if has_copy_all {
                self.copy_all_menu_ui(ui, &cols, &editable_cols, &shown, &dial_sets, is_filtered, &mut actions);
            }
            self.diff_nav_buttons_ui(ui, &diff_rows);
        });
        if self.diff_step != 0 { ui.ctx().request_repaint(); }
        let cursor_color = ui.visuals().strong_text_color();
        if let Some((t, g)) = self.scroll_to_row.and_then(|i| shown.get(i).copied()).map(|(t, g, _)| (t.clone(), g.clone())) {
            self.unfold_scroll_target(&t, &g);
        }
        let scroll_to = self.scroll_to_row.take();
        let cursor = self.diff_cursor;
        // each tab's and group's settings shown, and how many of them differ, for the headings
        let tally = Self::build_matrix_tally(shown.iter().zip(&shown_info).map(|((t, g, _), x)| (t.as_str(), g.as_str(), x.differs)));
        // the change map's marks: every row shown, folded or not
        let marks: Vec<RowMark> = shown_info.iter().map(|x| x.mark).collect();
        let mut visible: Option<(usize, usize)> = None;
        let clip = ui.clip_rect();
        // the setting, the 3-way tag, then the columns with a narrow gap between each two for the copy arrows
        let ncols = 2 * cols.len() + usize::from(three.is_some());
        // fixed column widths, so the columns stay put while rows off screen are skipped: the setting names' widest,
        // and one width for every value column (a longer value is cut short, in full on hover)
        let body = egui::TextStyle::Body.resolve(ui.style());
        let name_w = ui.fonts(|f| shown.iter().map(|r| f.layout_no_wrap(self.compare_title(r), body.clone(), Color32::WHITE).size().x)
            .fold(130.0_f32, f32::max)).min(460.0) + 2.0;
        let cell_w = 190.0;
        // a row's height as last drawn, for the rows off screen, which only keep their place
        let row_h = self.matrix_row_h.get();
        let mut drawn_h = 0.0_f32;
        // a setting to open in Edit (its name clicked, or Open in Edit on a value of file A), in that section
        let mut open_edit: Option<(Setting, usize)> = None;

        // a table with drag-resizable columns: the names' column starts at the widest name shown (as the grid
        // sized it) and every value column at one width; a dragged width is kept for the session (egui_extras' own
        // ui.data temp storage), and each column takes a drag down to a sliver, so the matrix stays usable in a
        // narrow window
        let head_h = ui.fonts(|f| {
            f.row_height(&egui::TextStyle::Body.resolve(ui.style())) + f.row_height(&egui::TextStyle::Small.resolve(ui.style()))
        }) + 6.0;
        let full_h = ui.spacing().interact_size.y;
        // the narrow column between two values holds their copy arrows: its width is what they allocate, and it is
        // layout, not data, so it never resizes
        let gap_w = |i: usize| Self::transfer_gutter_w(editable_cols[i - 1], editable_cols[i]);
        ui.scope(|ui| {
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
                        let head = if i == 0 { "the others are compared with it".to_string() } else { format!("{} differ", counts[i]) };
                        let r = ui.vertical(|ui| {
                            ui.set_width(ui.max_rect().width());
                            ui.horizontal(|ui| {
                                self.col_title(ui, *c);
                                ui.menu_button("▾", |ui| self.col_header_menu(ui, *c, i, &cols, &editable_cols, &shown, is_filtered, &mut actions)).response
                                    .on_hover_text("Column actions: make baseline, copy rows, or remove column");
                            });
                            ui.label(RichText::new(head).small().color(tone::weak(ui.visuals())));
                        }).response;
                        r.context_menu(|ui| self.col_header_menu(ui, *c, i, &cols, &editable_cols, &shown, is_filtered, &mut actions));
                    });
                }
            })
                .body(|mut body| {
                    // tab and group headings fold what is under them (a click opens or closes one)
                    let mut last_group = (String::new(), String::new());
                    for (ri, ((tab, group, linked), x)) in shown.iter().zip(&shown_info).enumerate() {
                        let tab_key = (tab.clone(), String::new());
                        if *tab != last_group.0 {
                            let closed = self.matrix_closed.contains(&tab_key);
                            let (n, d) = tally.get(&tab_key).copied().unwrap_or_default();
                            body.row(full_h, |mut tr| {
                                tr.col(|ui| {
                                    let head = RichText::new(format!("{} {tab}", if closed { "⏵" } else { "⏷" })).strong().size(15.0).color(tab_ink(ui.visuals(), &self.schema.camera, tab));
                                    if ui.add(egui::Label::new(head).sense(egui::Sense::click())).on_hover_text("Click to fold or open the tab").clicked() {
                                        if closed { self.matrix_closed.remove(&tab_key); } else { self.matrix_closed.insert(tab_key.clone()); }
                                    }
                                });
                                tr.col(|ui| { ui.label(RichText::new(format!("{n} settings · {d} differ")).small().color(tone::weak(ui.visuals()))); });
                                for _ in 0..ncols - 2 { tr.col(|_| {}); }
                            });
                            last_group = (tab.clone(), String::new());
                        }
                        let tab_closed = self.matrix_closed.contains(&tab_key);
                        let group_key = (tab.clone(), group.clone());
                        if !tab_closed && *group != last_group.1 {
                            let closed = self.matrix_closed.contains(&group_key);
                            let (n, d) = tally.get(&group_key).copied().unwrap_or_default();
                            body.row(full_h, |mut tr| {
                                tr.col(|ui| {
                                    let head = RichText::new(format!("   {} {group}", if closed { "⏵" } else { "⏷" })).strong().color(tab_ink(ui.visuals(), &self.schema.camera, tab));
                                    if ui.add(egui::Label::new(head).sense(egui::Sense::click())).on_hover_text("Click to fold or open the group").clicked() {
                                        if closed { self.matrix_closed.remove(&group_key); } else { self.matrix_closed.insert(group_key.clone()); }
                                    }
                                });
                                tr.col(|ui| { ui.label(RichText::new(format!("{n} · {d} differ")).small().color(tone::weak(ui.visuals()))); });
                                for _ in 0..ncols - 2 { tr.col(|_| {}); }
                            });
                            last_group.1 = group.clone();
                        }
                        let s = &linked[0];
                        // a folded row is not drawn; its mark stays, so the change map and the difference cursor still count it
                        if tab_closed || self.matrix_closed.contains(&group_key) {
                            continue;
                        }
                        // a row off screen only keeps its place (its height as last drawn), unless it is to be scrolled to
                        let top = body.ui_mut().cursor().top();
                        let on_screen = top <= clip.bottom() + row_h && top + row_h >= clip.top() - row_h;
                        if !on_screen && scroll_to != Some(ri) {
                            body.row(row_h, |mut tr| { for _ in 0..ncols { tr.col(|_| {}); } });
                            continue;
                        }
                        let on_cursor = cursor == Some(ri);
                        let title = self.compare_title(&(tab.clone(), group.clone(), linked.clone()));
                        let mode_chip = self.compare_mode_label(s, self.compare_menu().as_deref());
                        let name = if on_cursor { RichText::new(title).strong().color(cursor_color) } else { RichText::new(title) };
                        // the name is a link, underlined under the pointer: a click opens the setting in Edit, in the first
                        // column of file A that keeps it (else the live settings)
                        let a_sec = cols.iter().find(|c| c.editable() && kept_in(s, c.section)).map_or(0, |c| c.section);
                        let mut name_rect: Option<egui::Rect> = None;
                        body.row(full_h, |mut tr| {
                            tr.col(|ui| {
                                let name_r = ui.horizontal(|ui| {
                                    ui.set_width(ui.max_rect().width());
                                    if let Some(ref m) = mode_chip {
                                        ui.label(RichText::new(format!("[{m}]")).small().color(tone::weak(ui.visuals())))
                                            .on_hover_text("Which shooting mode's copy this row shows");
                                    }
                                    let r = ui.add(egui::Label::new(name).truncate().selectable(false).sense(egui::Sense::click()));
                                    if r.hovered() {
                                        ui.painter().hline(r.rect.x_range(), r.rect.bottom(), egui::Stroke::new(1.0_f32, ui.visuals().text_color()));
                                    }
                                    as_button(r, &format!("Open {} in Edit", s.name))
                                        .on_hover_text(format!("{}\nClick to open it in Edit ({})", self.where_kept(s), self.schema.camera.target_name(a_sec)))
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                }).inner;
                                name_rect = Some(name_r.rect);
                                if name_r.clicked() {
                                    open_edit = Some((s.clone(), a_sec));
                                }
                                drawn_h = drawn_h.max(name_r.rect.height());
                                if scroll_to == Some(ri) {
                                    name_r.scroll_to_me(Some(egui::Align::Center));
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
                                    let frac = self.combined_fraction(s);
                                    let shown_text = if let Some((n, d, _)) = &frac {
                                        Self::format_fraction(self.col_value(*c, n), self.col_value(*c, d))
                                    } else if s.text.is_some() {
                                        self.col_text(*c, s).unwrap_or_default()
                                    } else {
                                        Self::describe(s, v)
                                    };
                                    let mut text = if stored { RichText::new(shown_text) } else { RichText::new("—").weak() };
                                    if self.show_raw && s.text.is_none() && frac.is_none() { if let Some(v) = v { text = RichText::new(format!("{}  [{v}]", Self::describe(s, Some(v)))); } }
                                    let differs_here = x.differs_at(i);
                                    // one line per cell: long values are cut short, the full text is on hover
                                    let w = ui.max_rect().width();
                                    let r = Self::value_cell_w(ui, text, differs_here, edited, Some(w)).interact(egui::Sense::click());
                                    if r.clicked() {
                                        self.diff_cursor = Some(ri);
                                    }
                                    drawn_h = drawn_h.max(r.rect.height());
                                    if !stored { return; }
                                    let other_sys = if self.video_systems_note().is_some() {
                                        v.and_then(|vv| self.set_for(c.src)?.video_system()?.1.as_deref().and_then(|sys| s.other_system(vv, Some(sys))))
                                    } else {
                                        None
                                    };
                                    let r = if let Some(osys) = other_sys {
                                        r.on_hover_text(format!("This value is offered under {osys}, not this file's video system"))
                                    } else {
                                        r
                                    };
                                    // a number with no name yet says why on hover
                                    let r = match self.unnamed_why(s, v) { Some(why) => r.on_hover_text(why), None => r };
                                    // an edit says what it was on hover, as Edit's row does
                                    let r = if edited { r.on_hover_text(format!("was {}", self.col_was(*c, s))) } else { r };
                                    // a value of file A that is view only outside Expert mode says why it takes none (`locked_why`), and
                                    // one the camera keeps in more than one record what changing it changes (`copy_note`)
                                    let r = match self.locked_why(s, c.section).filter(|_| c.editable()) { Some((why, _)) => r.on_hover_text(why), None => r };
                                    // one of My Menu's places says where it is changed instead (`place_why`)
                                    let r = match self.compare_why(s).filter(|_| c.editable()) { Some(why) => r.on_hover_text(why), None => r };
                                    // a fraction's part says it goes with its other part (`fraction_words`)
                                    let r = match self.fraction_words(s).filter(|_| c.editable()) { Some(why) => r.on_hover_text(why), None => r };
                                    // the other menus named as Compare binds their rows (`Bind::Menu`)
                                    let r = match self.copy_note_bound(s, c.section, &Bind::Menu).filter(|_| c.editable()) { Some((note, _)) => r.on_hover_text(note), None => r };
                                    // a value of file A that can change opens Compare's picker on a click (or the menu's "Change…",
                                    // the frame after its menu closes)
                                    let col_editable = c.editable() && self.editable_src(c.src);
                                    let changeable = self.cell_editable(*c, linked);
                                    let pick_id = Self::picker_id(s, *c);
                                    let r = if changeable { r.on_hover_text("Click to change this value").on_hover_cursor(egui::CursorIcon::PointingHand) } else { r };
                                    let pending = changeable && ui.data_mut(|d| d.remove_temp::<bool>(pick_id.with("pending"))).is_some();
                                    if changeable && (r.clicked() || pending) {
                                        Self::open_compare_picker(ui, pick_id, r.clicked());
                                    }
                                    if changeable && self.compare_picker(ui, pick_id, &r, *c, linked, &mut actions) {
                                        self.cmp_kept = Some((tab.clone(), s.key.clone()));
                                    }
                                    let targets = self.copy_targets(*c, s);
                                    let can_copy = !targets.is_empty();
                                    let open_here = c.src == Src::A;
                                    if !can_copy && !changeable && !edited && !open_here && !c.editable() { return; }
                                    let r = if can_copy { r.on_hover_text_at_pointer("Right-click to put this value into another column") } else { r };
                                    r.context_menu(|ui| {
                                        if can_copy {
                                            ui.label(RichText::new(format!("Copy {} from {}", s.name, self.col_name(*c))).color(tone::weak(ui.visuals())).small());
                                            if let Some(w) = self.fraction_words(s) {
                                                ui.label(RichText::new(w).color(tone::weak(ui.visuals())).small());
                                            }
                                            for tg in &targets {
                                                let arrow = if cols.iter().position(|px| px == tg).is_some_and(|p| p < i) { "◀" } else { "▶" };
                                                let name = self.col_name(*tg);
                                                if ui.button(format!("{arrow} {name}")).on_hover_text(format!("Put this value into {name}")).clicked() {
                                                    actions.extend(self.copy_row(linked, *c, *tg)); ui.close_menu();
                                                }
                                            }
                                            if targets.len() > 1 {
                                                let names = targets.iter().map(|tg| self.col_name(*tg)).collect::<Vec<_>>().join(", ");
                                                if ui.button(format!("Copy to all ({} columns)", targets.len())).on_hover_text(format!("Put this value into {names}")).clicked() {
                                                    for tg in &targets { actions.extend(self.copy_row(linked, *c, *tg)); }
                                                    ui.close_menu();
                                                }
                                            }
                                            ui.separator();
                                        }
                                        if changeable && ui.button("Change…").on_hover_text("Choose another value here, as in Edit").clicked() {
                                            ui.data_mut(|d| d.insert_temp(pick_id.with("pending"), true));
                                            ui.ctx().request_repaint();
                                            ui.close_menu();
                                        }
                                        if open_here && ui.button(format!("Open in Edit: {}", self.col_name(*c))).on_hover_text("Open this setting in Edit, in this column's set").clicked() {
                                            open_edit = Some((s.clone(), c.section));
                                            ui.close_menu();
                                        }
                                        if edited {
                                            let (words, acts) = self.cell_revert_for(linked, *c);
                                            if ui.button(words).clicked() {
                                                actions.extend(acts);
                                                ui.close_menu();
                                            }
                                        }
                                        if col_editable {
                                            if let Some((words, fix)) = self.put_back_choice_for(linked, *c) {
                                                if ui.button(words).clicked() { actions.extend(fix); ui.close_menu(); }
                                            }
                                        }
                                        if c.editable() && !col_editable {
                                            ui.label(self.with_active_ref_why(c.src));
                                        }
                                    });
                                });
                            }
                        });
                        // the row under the difference cursor, framed
                        if on_cursor {
                            if let Some(nr) = name_rect {
                                let ui = body.ui_mut();
                                let row = egui::Rect::from_min_max(egui::pos2(nr.left() - 4.0, nr.top() - 2.0), egui::pos2(ui.max_rect().right(), nr.bottom() + 2.0));
                                ui.painter().rect_stroke(row, 3.0, egui::Stroke::new(1.5_f32, cursor_color), egui::StrokeKind::Outside);
                            }
                        }
                    }
                });
        });
        if drawn_h > 0.0 { self.matrix_row_h.set(drawn_h); }
        self.mm_rows = marks;
        self.mm_visible = visible;
        // Beyond Compare–style docked bottom Detail strip for the selected / cursor row
        let detail_idx = self.diff_cursor.filter(|&i| i < shown.len()).or_else(|| (!shown.is_empty()).then_some(0));
        if let Some(ri) = detail_idx {
            let (tab, group, linked) = shown[ri];
            let x = &shown_info[ri];
            let s = &linked[0];
            let title = self.compare_title(&(tab.clone(), group.clone(), linked.clone()));
            let mode_chip = self.compare_mode_label(s, self.compare_menu().as_deref());
            let frac = self.combined_fraction(s);
            ui.add_space(4.0);
            egui::Frame::group(ui.style()).inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.strong(&title);
                    if let Some(ref m) = mode_chip {
                        ui.label(RichText::new(format!("[{m}]")).small().color(tone::weak(ui.visuals())));
                    }
                    ui.label(RichText::new(format!("{tab} > {group}")).small().color(tone::weak(ui.visuals())));
                    if self.shows_record_ids() {
                        ui.label(RichText::new(s.record_id_hex()).small().monospace().color(tone::weak(ui.visuals())));
                    }
                });
                egui::Grid::new(("cmp_dock_detail", ri, s.key.as_str())).num_columns(3).spacing([12.0, 3.0]).show(ui, |ui| {
                    for (i, c) in cols.iter().enumerate() {
                        let (v, stored, edited) = (x.vals[i], x.stored[i], x.edited[i]);
                        let mut val_str = if !stored {
                            "—".to_string()
                        } else if let Some((n, d, _)) = &frac {
                            Self::format_fraction(self.col_value(*c, n), self.col_value(*c, d))
                        } else if s.text.is_some() {
                            self.col_text(*c, s).unwrap_or_default()
                        } else {
                            Self::describe(s, v)
                        };
                        if stored && self.show_raw && s.text.is_none() && frac.is_none() {
                            if let Some(rv) = v {
                                val_str = format!("{val_str}  [{rv}]");
                            }
                        }
                        ui.label(RichText::new(self.col_name(*c)).small().strong().color(c.src.tone(ui.visuals())));
                        let differs_here = x.differs_at(i);
                        let mut rtxt = RichText::new(&val_str);
                        if !stored {
                            rtxt = rtxt.weak();
                        } else if edited {
                            rtxt = rtxt.color(tone::edit(ui.visuals())).strong();
                        } else if differs_here {
                            rtxt = rtxt.color(tone::note(ui.visuals())).strong();
                        }
                        ui.add(egui::Label::new(rtxt).wrap().selectable(true));
                        if stored {
                            if ui.small_button("Copy").clicked() {
                                ui.ctx().copy_text(val_str);
                            }
                        } else {
                            ui.label("");
                        }
                        ui.end_row();
                    }
                });
            });
        }
        if let Some((s, section)) = open_edit {
            self.open_in_edit_from_compare(&s, section);
        }
        actions
    }

    fn with_active_ref_why(&self, src: Src) -> String {
        if src == Src::A { return self.view_only_why(false); }
        let Some(d) = self.doc_for(src) else { return "No file is open.".into() };
        format!("View only: firmware {} has not been checked yet. \"Edit anyway…\" next to {} turns it on.", d.edited.firmware(), src.letter())
    }

    /// The popup of Compare's picker for setting `s`'s row in column `c` (`c.src` and `c.section`): one per cell,
    /// the same from frame to frame wherever the row is drawn.
    pub(crate) fn picker_id(s: &Setting, c: Col) -> egui::Id {
        egui::Id::new(("cmp_pick", s.key.as_str(), c.src, c.section))
    }

    /// Open Compare's picker `id` (`toggle`: a click on its cell opens or closes it), the number or text typed in it
    /// before forgotten.
    pub(crate) fn open_compare_picker(ui: &mut egui::Ui, id: egui::Id, toggle: bool) {
        ui.data_mut(|d| {
            d.remove::<(Option<i64>, i64)>(id.with("num"));
            d.remove::<(String, String)>(id.with("text"));
        });
        ui.memory_mut(|m| if toggle { m.toggle_popup(id) } else { m.open_popup(id) });
    }

    /// Compare's picker for a value of file A or file B, under its cell (`cell` clicked, or its menu's "Change…").
    pub(crate) fn compare_picker(&self, ui: &mut egui::Ui, id: egui::Id, cell: &egui::Response, c: Col, linked: &[Setting], actions: &mut Vec<Action>) -> bool {
        let (Some(doc), Some(s)) = (self.doc_for(c.src), linked.first()) else { return false };
        let section = c.section;
        let wrap = |a: Action| if c.src == Src::B { Action::For(Src::B, Box::new(a)) } else { a };
        let n = actions.len();
        let (cur, orig) = (doc.value(section, s.slot()), doc.original_value(section, s.slot()));
        let mut close = false;
        egui::popup_below_widget(ui, id, cell, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
            ui.set_min_width(240.0);
            ui.set_max_width(420.0);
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
                    if rule.uppercase {
                        buf = buf.to_uppercase();
                    }
                    let ok = rule.check(&buf).is_ok() && buf != now;
                    apply = ui.add_enabled(ok, egui::Button::new("Apply")).clicked() || (ok && resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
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
            if let (Some((lo, hi)), Some(now)) = (self.edit_range(s), cur) {
                let step = s.step.unwrap_or(1).max(1);
                let key = id.with("num");
                let mut v = ui.data(|d| d.get_temp::<(Option<i64>, i64)>(key)).filter(|(over, _)| *over == cur).map_or(now, |(_, v)| v);
                let mut apply = false;
                ui.horizontal(|ui| {
                    if named(ui.add_enabled(v.saturating_sub(step) >= lo, egui::Button::new(" − ")), &format!("{}: one step down", s.name)).clicked() {
                        v = v.saturating_sub(step);
                    }
                    let resp = named(ui.add(number_box(s, &mut v, lo, hi, step)), &s.name);
                    if named(ui.add_enabled(v.saturating_add(step) <= hi, egui::Button::new(" + ")), &format!("{}: one step up", s.name)).clicked() {
                        v = v.saturating_add(step);
                    }
                    apply = ui.button("OK").clicked() || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                });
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
                egui::ScrollArea::vertical().id_salt(id.with("list")).max_height(360.0).show(ui, |ui| {
                    if let Some((v, last)) = self.option_choice_ui(ui, section, s, (cur, orig), true, false) {
                        if Some(v) != cur {
                            actions.push(wrap(Action::Set(section, s.slot(), v)));
                        }
                        close = last;
                    }
                });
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
            ui.memory_mut(|m| m.close_popup());
        }
        actions.len() > n
    }
}

#[cfg(test)]
pub(crate) mod screen_reader_tests {
    use super::*;
    use eframe::App as _;
    use egui::accesskit::Role;

    /// What a screen reader is told about the window once it has settled (two frames): each named control's role and
    /// name.
    fn spoken(app: &mut App) -> Vec<(Role, String)> {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut frame = eframe::Frame::_new_kittest();
        let _ = ctx.run(egui::RawInput::default(), |ctx| app.update(ctx, &mut frame));
        let out = ctx.run(egui::RawInput::default(), |ctx| app.update(ctx, &mut frame));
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
        let mut frame = eframe::Frame::_new_kittest();
        // what the window asked the system for: a page opened in the browser, a text put on the clipboard
        let (opened, copied) = (std::cell::RefCell::new(Vec::new()), std::cell::RefCell::new(Vec::new()));
        let mut run = |app: &mut App, events: Vec<egui::Event>| {
            let out = ctx.run(egui::RawInput { events, ..Default::default() }, |ctx| app.update(ctx, &mut frame));
            for c in &out.platform_output.commands {
                match c {
                    egui::OutputCommand::OpenUrl(o) => opened.borrow_mut().push(o.url.clone()),
                    egui::OutputCommand::CopyText(t) => copied.borrow_mut().push(t.clone()),
                    _ => {}
                }
            }
            out.platform_output.accesskit_update.map(|t| t.nodes.iter().filter_map(|(id, n)| n.label().or(n.value()).map(|l| (*id, n.role(), l.to_string()))).collect::<Vec<_>>()).unwrap_or_default()
        };
        let click = |target: NodeId| vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target, data: None })];
        // what can be clicked and names the version: a button or a link whose words hold it
        let versions = |said: &[(NodeId, Role, String)]| said.iter().filter(|(_, r, l)| matches!(r, Role::Button | Role::Link) && l.contains(version_short())).map(|(id, _, l)| (*id, l.clone())).collect::<Vec<_>>();
        let only_the_bar = |v: &[(NodeId, String)]| v.len() == 1 && v[0].1 == label;
        let _ = run(&mut app, vec![]);
        let said = run(&mut app, vec![]);
        // on the welcome page the status bar's version is the only one: no line of its own in the middle
        assert!(!said.iter().any(|(_, _, l)| l.contains(version_short()) && *l != label), "on the welcome page: {said:?}");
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
        assert!(shows(&format!("Works with: {}", models.join(", "))), "{said:?}");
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
        let mut frame = eframe::Frame::_new_kittest();
        let mut run = |app: &mut App, events: Vec<egui::Event>| {
            let out = ctx.run(egui::RawInput { events, ..Default::default() }, |ctx| app.update(ctx, &mut frame));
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
        let click = |target| vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target, data: None })];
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
        let messages = egui::LayerId::new(egui::Order::Middle, egui::Id::new("Messages"));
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
        app.net_user = "someone@example.com".into();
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
        app.matrix_only_diff = false;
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
        assert!(app.from_compare.is_some() && app.item.as_deref() == Some(s.name.as_str()), "Edit kept the setting it was given");
        // back: Compare, with the row under the cursor
        app.back_to_compare();
        let _ = spoken(&mut app);
        assert!(app.mode == Mode::Compare && app.from_compare.is_none() && app.compare_row_to.is_none());
        assert_eq!(app.diff_cursor, Some(at));
        // gone once the person goes elsewhere on their own, and not back when they return
        app.open_in_edit_from_compare(&s, 0);
        let other = rows.iter().find(|r| r.0 == s.tab && r.1 == s.group && r.2[0].name != s.name).map(|r| r.2[0].name.clone());
        if let Some(other) = other {
            app.item = Some(other);
            let _ = spoken(&mut app);
            assert!(app.from_compare.is_none());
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
            assert!(app.from_compare.is_some() && app.group.as_deref() == Some(f.as_str()), "Edit shows the family's table");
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
        app.matrix_only_diff = false;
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
        let mut frame = eframe::Frame::_new_kittest();
        let mut run = |app: &mut App, events: Vec<egui::Event>| {
            let out = ctx.run(egui::RawInput { events, ..Default::default() }, |ctx| app.update(ctx, &mut frame));
            out.platform_output.accesskit_update.map(|t| t.nodes.iter().filter_map(|(id, n)| n.label().map(|l| (*id, n.role(), l.to_string()))).collect::<Vec<_>>()).unwrap_or_default()
        };
        let click = |said: &[(egui::accesskit::NodeId, Role, String)], name: &str| {
            let hit: Vec<_> = said.iter().filter(|(_, r, l)| l == name && *r != Role::Label).collect();
            assert_eq!(hit.len(), 1, "{name}: {said:?}");
            vec![egui::Event::AccessKitActionRequest(ActionRequest { action: Ak::Click, target: hit[0].0, data: None })]
        };
        let id = App::picker_id(&s, Col::a(0));
        let _ = run(&mut app, vec![]);
        ctx.memory_mut(|m| m.open_popup(id));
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
        assert!(!ctx.memory(|m| m.is_popup_open(id)), "a final choice closes the picker");
        assert_eq!(app.cmp_kept, Some((tab.clone(), s.key.clone())));
        // undone and redone as any edit
        app.undo();
        assert_eq!(app.doc.as_ref().unwrap().value(0, s.slot()), was);
        app.redo();
        assert_eq!(app.doc.as_ref().unwrap().value(0, s.slot()), Some(other));
        // only the rows that differ: this one, then still this one once Revert in the picker puts it back
        app.matrix_only_diff = true;
        let _ = run(&mut app, vec![]);
        assert_eq!(app.mm_rows.len(), 1);
        ctx.memory_mut(|m| m.open_popup(id));
        let said = run(&mut app, vec![]);
        let _ = run(&mut app, click(&said, "Revert"));
        let _ = run(&mut app, vec![]);
        assert!(linked.iter().all(|l| { let d = app.doc.as_ref().unwrap(); d.value(0, l.slot()) == d.original_value(0, l.slot()) }), "reverted");
        assert_eq!(app.mm_rows.len(), 1, "the row changed in Compare stays where it was");
        app.cmp_kept = None;
        let _ = run(&mut app, vec![]);
        assert!(app.mm_rows.is_empty(), "it was kept for that");
        // a column of file B draws the picker and changes file B in place; a view-only file B never does
        app.cols = vec![Col::b(0), Col::a(1)];
        app.matrix_only_diff = false;
        let id_b = App::picker_id(&s, Col::b(0));
        let _ = run(&mut app, vec![]);
        ctx.memory_mut(|m| m.open_popup(id_b));
        let said = run(&mut app, vec![]);
        assert!(said.iter().any(|(_, _, l)| *l == label), "file B picker offers {label}: {said:?}");
        let _ = run(&mut app, click(&said, &label));
        let _ = run(&mut app, vec![]);
        assert_eq!(app.col_value(Col::b(0), &s), Some(other), "file B updated");
        app.doc_for_mut(Src::B).unwrap().signature = "deadbeef".into();
        assert!(!app.cell_editable(Col::b(0), &linked));
        let _ = run(&mut app, vec![]);
        ctx.memory_mut(|m| m.open_popup(id_b));
        let said = run(&mut app, vec![]);
        assert!(!said.iter().any(|(_, _, l)| *l == label), "view-only file B draws no picker: {said:?}");
    }
}

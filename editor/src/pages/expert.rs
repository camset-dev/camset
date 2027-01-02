//! The pages for mapping work (Expert mode): the records without a name yet, the record map, and All edits.

use crate::*;
use camset_editor::schema::{UNMAPPED_PAGE_WORDS, UNMAPPED_WORDS};
use egui_extras::{Column, TableBuilder};

/// The narrowest a text column may be dragged: a sliver that still shows its grip and a little text (with an
/// ellipsis), so a less-important column can be gotten out of the way. Columns holding a widget keep their own floor.
const TEXT_MIN: f32 = 24.0;

/// A record of the set shown, as the Record map and the Unmapped page list it, worked out once per state of the
/// file (`RecordsKey`): where it starts, its shape, the setting it holds (an index into the definition's settings),
/// its value in words and raw, and whether it was edited.
pub(crate) struct RecordRow {
    pub(crate) offset: usize,
    pub(crate) id: u16,
    pub(crate) shape: String,
    pub(crate) big: bool,
    pub(crate) setting: Option<usize>,
    pub(crate) value: String,
    pub(crate) raw: String,
    pub(crate) int: Option<i64>,
    pub(crate) edited: bool,
}

/// What the Expert pages' rows were worked out from: the file's state (`Doc::rev`), the set shown and the definition
/// (its generation).
pub(crate) type RecordsKey = (u64, usize, u64);

/// The fields the definition knows inside array records, by record: (byte offset, name, index).
type RecordFields = BTreeMap<u16, Vec<(u16, String, u16)>>;

/// The fields of a definition (its generation) for the live settings or the memory sets.
pub(crate) type FieldsEntry = ((u64, bool), std::rc::Rc<RecordFields>);

/// Each record's setting, by (memory set or not, record number): its index in the definition's settings.
pub(crate) type SettingIndex = std::collections::HashMap<(bool, u16), usize>;

impl App {
    /// A setting the definition has no name for: in words, with its record number in Expert mode.
    pub(crate) fn unnamed(&self, id: u16) -> String {
        if self.expert_tech_details() { format!("record 0x{id:04x}") } else { "a setting without a name yet (Expert mode shows it)".into() }
    }

    pub(crate) fn changes_view(&mut self, ui: &mut egui::Ui) -> Vec<Action> {
        let mut actions = Vec::new();
        let Some(doc) = &self.doc else {
            ui.label("No file open.");
            return actions;
        };
        // setting by setting, as every list of edits shows them (`edit_lines`)
        let editable = self.editable();
        let changes = self.doc_edit_lines(doc);
        if changes.is_empty() {
            ui.label("No edits yet.");
            return actions;
        }
        let cursor_id = egui::Id::unique("changes_row_cursor");
        let mut cursor = ui.ctx().data(|d| d.get_temp::<usize>(cursor_id)).unwrap_or(0).min(changes.len() - 1);
        let mut enter_jump = false;
        if self.focus == Focus::Items && !typing(ui.ctx()) && !self.modal_open() && !self.any_popup_or_menu_open(ui.ctx()) {
            let (up, down, enter) = ui.ctx().input(|i| (
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::ArrowDown),
                i.key_pressed(egui::Key::Enter),
            ));
            if up && cursor > 0 { cursor -= 1; }
            if down && cursor + 1 < changes.len() { cursor += 1; }
            if enter { enter_jump = true; }
        }
        ui.ctx().data_mut(|d| d.insert_temp(cursor_id, cursor));
        let mut revert_all = false;
        let mut jump_to: Option<(usize, Setting)> = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("{} unsaved {}", changes.len(), if changes.len() == 1 { "edit" } else { "edits" })).strong());
            if ui.add_enabled(editable, egui::Button::new("↩ Revert all edits").small())
                .on_hover_text("Put every setting in File A back to what it was when opened or last saved")
                .on_disabled_hover_text("View only: this file cannot be edited, so nothing is reverted.")
                .clicked()
            {
                revert_all = true;
            }
        });
        ui.add_space(4.0);
        // a table, not a grid: the columns keep the width the person drags them to for the session
        // (`egui_extras` keeps them in ui.data temp storage, as this file keeps `rm_expanded`); the page's own
        // scroll area scrolls it (`vscroll(false)`), as it scrolled the grid
        let row_h = table_control_row_height(ui);
        let table_focused = self.workspace_pane_focused(ui.ctx(), Focus::Items);
        ui.scope(|ui| {
            let row_wash = tone::row_wash(ui.visuals(), table_focused);
            let normal_ink = ui.visuals().text_color();
            ui.visuals_mut().selection.bg_fill = row_wash;
            ui.visuals_mut().selection.stroke.color = normal_ink;
            ui.spacing_mut().item_spacing = egui::vec2(18.0, 6.0);
            TableBuilder::new(ui)
                .id_salt("changes")
                .striped(true)
                .resizable(true)
                .vscroll(false)
                .column(Column::initial(110.0).clip(true).at_least(TEXT_MIN))   // Where
                .column(Column::initial(180.0).clip(true).at_least(TEXT_MIN))   // Setting
                .column(Column::initial(120.0).clip(true).at_least(TEXT_MIN))   // Was
                .column(Column::initial(120.0).clip(true).at_least(TEXT_MIN))   // Now
                .column(Column::initial(72.0).clip(true).at_least(72.0))        // Revert (a button: never clips away)
                .header(row_h, |mut h| {
                    h.col(|ui| { ui.strong("Where"); });
                    h.col(|ui| { ui.strong("Setting"); });
                    h.col(|ui| { ui.strong("Was"); });
                    h.col(|ui| { ui.strong("Now"); });
                    h.col(|ui| { ui.label(""); });
                })
                .body(|mut body| {
                    for (idx, l) in changes.iter().enumerate() {
                        let target_setting = l.key.as_deref().and_then(|k| self.index_of_key(k))
                            .or_else(|| self.setting_index_of(l.si > 0, l.id))
                            .map(|si| self.schema.settings[si].clone());
                        let is_cur = idx == cursor;
                        if self.focus == Focus::Items && is_cur && enter_jump {
                            if let Some(s) = &target_setting {
                                jump_to = Some((l.si, s.clone()));
                            }
                        }
                        body.row(row_h, |mut row| {
                            row.set_selected(is_cur);
                            // a cell is as wide as its column: the texts stay on one line, cut short with an ellipsis when it is dragged narrow
                            row.col(|ui| {
                                if is_cur {
                                    tone::paint_row_left_bar(ui, ui.clip_rect(), table_focused);
                                }
                                ui.horizontal(|ui| {
                                    ui.add_space(5.0);
                                    let txt = if is_cur {
                                        RichText::new(self.schema.camera.target_name(l.si)).strong().color(ui.visuals().strong_text_color())
                                    } else {
                                        RichText::new(self.schema.camera.target_name(l.si))
                                    };
                                    if ui.add(egui::Label::new(txt).truncate().sense(egui::Sense::click())).clicked() {
                                        cursor = idx;
                                        ui.ctx().data_mut(|d| d.insert_temp(cursor_id, cursor));
                                    }
                                });
                            });
                            row.col(|ui| {
                                if let Some(s) = &target_setting {
                                    let tip = format!("{} > {} — click to open in menu", s.tab, s.group);
                                    let name_col = ui.visuals().hyperlink_color;
                                    let resp = ui.add(egui::Button::new(RichText::new(&l.name).color(name_col)).frame(false).truncate())
                                        .on_hover_text(tip)
                                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                                    if resp.clicked() {
                                        cursor = idx;
                                        ui.ctx().data_mut(|d| d.insert_temp(cursor_id, cursor));
                                        jump_to = Some((l.si, s.clone()));
                                    }
                                } else {
                                    let txt = if is_cur {
                                        RichText::new(&l.name).strong().color(ui.visuals().strong_text_color())
                                    } else {
                                        RichText::new(&l.name)
                                    };
                                    if ui.add(egui::Label::new(txt).truncate().sense(egui::Sense::click())).clicked() {
                                        cursor = idx;
                                        ui.ctx().data_mut(|d| d.insert_temp(cursor_id, cursor));
                                    }
                                }
                            });
                            row.col(|ui| {
                                let txt = RichText::new(&l.before);
                                if ui.add(egui::Label::new(txt).truncate().sense(egui::Sense::click())).clicked() {
                                    cursor = idx;
                                    ui.ctx().data_mut(|d| d.insert_temp(cursor_id, cursor));
                                }
                            });
                            row.col(|ui| {
                                let after_col = tone::edit(ui.visuals());
                                if ui.add(egui::Label::new(RichText::new(&l.after).color(after_col)).truncate().sense(egui::Sense::click())).clicked() {
                                    cursor = idx;
                                    ui.ctx().data_mut(|d| d.insert_temp(cursor_id, cursor));
                                }
                            });
                            row.col(|ui| {
                                // this setting back as the file was last opened or saved, its other records with it; another setting
                                // kept in the same record keeps its edit; My Menu's line all of My Menu, and it says so
                                let r = ui.add_enabled(editable, egui::Button::new("Revert").small())
                                    .on_disabled_hover_text("View only: this file cannot be edited, so nothing is reverted.");
                                let r = match self.edit_line_revert_words(l, false) { Some(w) => r.on_hover_text(w), None => r };
                                if r.clicked() {
                                    actions.extend(l.slots.iter().map(|&slot| Action::Revert(l.si, slot)));
                                }
                            });
                        });
                    }
                });
        });
        if revert_all {
            self.revert_all_for(Src::A);
            return Vec::new();
        }
        if let Some((sec, s)) = jump_to {
            self.target = sec;
            self.go_to(&s);
        }
        actions
    }

    /// The index (into the definition's settings) of the setting a record holds, as `Schema::find` finds it: in a
    /// memory set (`in_set`) one kept in the sets only first, else one the sets keep; in the live settings a live
    /// one. Looked up in a map made once per definition.
    pub(crate) fn setting_index_of(&self, in_set: bool, id: u16) -> Option<usize> {
        let generation = self.schema_gen;
        let mut cache = self.caches.setting_index.borrow_mut();
        if cache.as_ref().map(|c| c.0) != Some(generation) {
            let mut m = std::collections::HashMap::new();
            let settings = || self.schema.settings.iter().enumerate();
            for (i, s) in settings().filter(|(_, s)| s.area == "global") { m.entry((false, s.id)).or_insert(i); }
            for (i, s) in settings().filter(|(_, s)| s.area == "set") { m.entry((true, s.id)).or_insert(i); }
            for (i, s) in settings().filter(|(_, s)| s.in_sets) { m.entry((true, s.id)).or_insert(i); }
            *cache = Some((generation, m));
        }
        cache.as_ref().and_then(|(_, m)| m.get(&(in_set, id)).copied())
    }

    /// The setting a record holds (`setting_index_of`), borrowed.
    pub(crate) fn setting_at(&self, in_set: bool, id: u16) -> Option<&Setting> {
        self.setting_index_of(in_set, id).and_then(|i| self.schema.settings.get(i))
    }

    /// The records of the set shown, as the Expert pages list them, worked out once per state of the file.
    pub(crate) fn record_rows(&self) -> std::rc::Rc<Vec<RecordRow>> {
        let Some(doc) = &self.doc else { return Default::default() };
        let key = (doc.rev, self.target, self.schema_gen);
        if let Some((k, rows)) = self.caches.records_cache.borrow().as_ref() {
            if *k == key { return rows.clone(); }
        }
        let in_set = self.target != 0;
        let offsets = doc.edited.record_offsets(self.target);
        let orig = doc.original.sections.get(self.target);
        let rows: Vec<RecordRow> = doc.edited.sections.get(self.target).map(|sec| sec.records().iter().enumerate().map(|(ri, r)| {
            let setting = self.setting_index_of(in_set, r.id);
            let value = match setting.and_then(|i| self.schema.settings.get(i)) {
                Some(s) if s.text.is_some() => r.text().unwrap_or_default(),
                Some(s) if s.scalar && s.index.is_none() => Self::describe(s, r.as_int()),
                Some(s) if !s.scalar && s.index.is_none() => Self::describe_record_elements(s, r).unwrap_or_else(|| r.display_value()),
                Some(_) => r.display_value(),
                None => String::new(),
            };
            RecordRow {
                offset: offsets.get(ri).copied().unwrap_or_default(), id: r.id, shape: format!("{}×{}", r.elem_size, r.count),
                big: r.value.len() > 8, setting, value, raw: r.display_value(), int: r.as_int(),
                edited: orig.and_then(|o| o.get(r.id)).is_some_and(|o| o.value != r.value),
            }
        }).collect()).unwrap_or_default();
        let rows = std::rc::Rc::new(rows);
        *self.caches.records_cache.borrow_mut() = Some((key, rows.clone()));
        rows
    }

    /// The fields the definition knows inside array records (16-bit fields at byte offsets), for the live settings
    /// or the memory sets (`in_set`), worked out once per definition.
    fn record_fields(&self, in_set: bool) -> std::rc::Rc<RecordFields> {
        let key = (self.schema_gen, in_set);
        if let Some((k, f)) = self.caches.fields_cache.borrow().as_ref() {
            if *k == key { return f.clone(); }
        }
        let mut fields = RecordFields::new();
        for s in &self.schema.settings {
            if let Some(ix) = s.index.filter(|ix| ix & camset_editor::camset::FIELD != 0) {
                if (in_set && s.in_sets) || (!in_set && s.area == "global") {
                    fields.entry(s.id).or_default().push((ix & !camset_editor::camset::FIELD, s.name.clone(), ix));
                }
            }
        }
        let fields = std::rc::Rc::new(fields);
        *self.caches.fields_cache.borrow_mut() = Some((key, fields.clone()));
        fields
    }

    /// How many edited values the camera may not take (`acceptance_issues`), worked out once per state of the file.
    pub(crate) fn issue_count(&self) -> usize {
        let Some(doc) = &self.doc else { return 0 };
        let key = (doc.rev, self.schema_gen);
        match self.caches.issues_count.get() {
            Some((k, n)) if k == key => n,
            _ => {
                let n = self.acceptance_issues().len();
                self.caches.issues_count.set(Some((key, n)));
                n
            }
        }
    }

    /// Cached issue count for File A or File B without clobbering File A's cache slot.
    pub(crate) fn issue_count_for(&mut self, src: Src) -> usize {
        match src {
            Src::A => self.issue_count(),
            Src::B => {
                let Some(doc) = &self.compare else { return 0 };
                let key = (doc.rev, self.schema_gen);
                match self.caches.issues_count_b.get() {
                    Some((k, n)) if k == key => n,
                    _ => {
                        let n = self.with_active_src(Src::B, |app| app.acceptance_issues().len());
                        self.caches.issues_count_b.set(Some((key, n)));
                        n
                    }
                }
            }
            Src::Base => 0,
        }
    }

    pub(crate) fn unmapped_view(&mut self, ui: &mut egui::Ui) -> Vec<Action> {
        let mut actions = Vec::new();
        ui.horizontal(|ui| {
            if ui.checkbox(&mut self.allow_raw_edits, "Allow raw edits").changed() {
                self.prefs.allow_raw_edits = self.allow_raw_edits;
                self.prefs.save();
            }
            ui.label(RichText::new(UNMAPPED_PAGE_WORDS).color(tone::caution(ui.visuals())));
        });
        ui.separator();
        if self.doc.is_none() { return actions };
        let rows = self.record_rows();
        let q = self.search.to_lowercase();
        let editable = self.editable() && self.allow_raw_edits;
        // a table with drag-resizable columns, as All edits (which says how the widths are kept)
        let row_h = table_control_row_height(ui);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(18.0, 4.0);
            TableBuilder::new(ui)
                .id_salt("unmapped")
                .striped(true)
                .resizable(true)
                .vscroll(false)
                .column(Column::initial(70.0).clip(true).at_least(TEXT_MIN))   // Record
                .column(Column::initial(70.0).clip(true).at_least(TEXT_MIN))   // Shape
                .column(Column::initial(140.0))                 // Value (a number box when editable: never clips away)
                .header(row_h, |mut h| {
                    h.col(|ui| { ui.strong("Record"); });
                    h.col(|ui| { ui.strong("Shape"); });
                    h.col(|ui| { ui.strong("Value"); });
                })
                .body(|mut body| {
                    let clip = body.ui_mut().clip_rect();
                    for r in rows.iter().filter(|r| r.setting.is_none()) {
                        let id = format!("0x{:04x}", r.id);
                        if !q.is_empty() && !id.contains(&q) {
                            continue;
                        }
                        if self.only_changed && !r.edited {
                            continue;
                        }
                        let top = body.ui_mut().cursor().top();
                        let on_screen = top <= clip.bottom() + row_h * 4.0 && top + row_h >= clip.top() - row_h * 4.0;
                        if !on_screen {
                            body.row(row_h, |mut row| {
                                for _ in 0..3 {
                                    row.col(|_| {});
                                }
                            });
                            continue;
                        }
                        body.row(row_h, |mut row| {
                            row.col(|ui| { ui.label(RichText::new(&id).monospace()); });
                            row.col(|ui| { ui.label(&r.shape); });
                            row.col(|ui| {
                                if let (true, Some(mut v)) = (editable, r.int) {
                                    if named(ui.add(egui::DragValue::new(&mut v)), &format!("Record {id}")).changed() {
                                        actions.push(Action::Set(self.target, (r.id, None), v));
                                    }
                                } else {
                                    let t = RichText::new(&r.raw).monospace();
                                    ui.add(egui::Label::new(if r.edited { t.color(tone::edit(ui.visuals())) } else { t }).extend());
                                }
                            });
                        });
                    }
                });
        });
        actions
    }

    /// The record map: every record of the section being edited, in file order, with its byte offset,
    /// shape, the setting it belongs to (if any) and its value. Unmapped records are highlighted so
    /// they can be read in the context of their mapped neighbours.
    pub(crate) fn records_view(&mut self, ui: &mut egui::Ui) -> Vec<Action> {
        let actions = Vec::new();
        if self.doc.is_none() {
            ui.label("No file open.");
            return actions;
        }
        let in_set = self.target != 0;
        let only_unmapped = ui.data(|d| d.get_temp::<bool>(egui::Id::unique("rm_unmapped"))).unwrap_or(false);
        let only_interesting = ui.data(|d| d.get_temp::<bool>(egui::Id::unique("rm_interesting"))).unwrap_or(false);
        let mut expanded: std::collections::HashSet<u16> = ui.data(|d| d.get_temp(egui::Id::unique("rm_expanded"))).unwrap_or_default();
        let mut fold_every = None;
        let (mut u, mut i) = (only_unmapped, only_interesting);
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{}: records in file order", self.schema.camera.target_name(self.target))).strong());
            ui.separator();
            ui.checkbox(&mut u, "Only unmapped");
            ui.checkbox(&mut i, "Only edited").on_hover_text("Records whose value differs from the file as it was opened");
            // every multi-byte record's bytes folded, or those listed shown (`fold_all`), with their keys
            let ctx = ui.ctx().clone();
            let keys = |s: &egui::KeyboardShortcut| format_shortcut(&ctx, s);
            if ui.small_button("Collapse all").on_hover_text(format!("Fold every record's bytes ({})", keys(&KEY_COLLAPSE_ALL))).clicked() { fold_every = Some(true); }
            if ui.small_button("Expand all").on_hover_text(format!("Show the bytes of every multi-byte record listed ({})", keys(&KEY_EXPAND_ALL))).clicked() { fold_every = Some(false); }
            ui.label(RichText::new("Search matches record ids (0x1234), setting names and values. Click a setting to open it; click the shape of a multi-byte record for its bytes.").small().color(tone::weak(ui.visuals())));
        });
        ui.data_mut(|d| { d.insert_temp(egui::Id::unique("rm_unmapped"), u); d.insert_temp(egui::Id::unique("rm_interesting"), i); });
        // Collapse all closes every record's bytes; Expand all opens those of the records listed (`head_fold`): the keys'
        // request, or a button's above, in this same drawing
        if let Some(collapse) = fold_every.take() {
            self.fold_all(collapse);
        }
        let forced = self.head_fold.take();
        if forced == Some(true) {
            expanded.clear();
        }
        // fields the schema knows inside array records, and the records as listed: worked out once, not per frame
        let fields = self.record_fields(in_set);
        let rows = self.record_rows();
        ui.separator();
        let section = self.doc.as_ref().and_then(|d| d.edited.sections.get(self.target));
        let q = self.search.to_lowercase();
        let mut jump: Option<Setting> = None;
        let mut shown = 0;
        // a table with drag-resizable columns, as All edits (which says how the widths are kept); a row's height is
        // known before it is drawn, so the stripes cover a record's open bytes too
        let row_h = ui.spacing().interact_size.y;
        let dump_font = egui::FontId::new(egui::TextStyle::Small.resolve(ui.style()).size, egui::FontFamily::Monospace);
        let dump_lh = ui.fonts_mut(|f| f.row_height(&dump_font));
        let (edit_ink, unnamed_ink) = (tone::edit(ui.visuals()), tone::unnamed(ui.visuals()));
        let target = self.target;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(16.0, 3.0);
            TableBuilder::new(ui)
                .id_salt(("record_map", target))
                .striped(true)
                .resizable(true)
                .vscroll(false)
                .column(Column::initial(60.0).clip(true).at_least(TEXT_MIN))   // Offset
                .column(Column::initial(62.0).clip(true).at_least(TEXT_MIN))   // Record
                .column(Column::initial(66.0).clip(true).at_least(TEXT_MIN))   // Shape
                .column(Column::initial(200.0).clip(true).at_least(TEXT_MIN))  // Setting
                .column(Column::initial(140.0))                // Value (holds the opened byte dump: never clips away)
                .column(Column::initial(180.0).clip(true).at_least(TEXT_MIN))  // Raw
                .header(row_h, |mut h| {
                    h.col(|ui| { ui.strong("Offset"); });
                    h.col(|ui| { ui.strong("Record"); });
                    h.col(|ui| { ui.strong("Shape"); });
                    h.col(|ui| { ui.strong("Setting"); });
                    h.col(|ui| { ui.strong("Value"); });
                    h.col(|ui| { ui.strong("Raw"); });
                })
                .body(|mut body| {
                    let clip = body.ui_mut().clip_rect();
                    for row in rows.iter() {
                        let setting = row.setting.and_then(|i| self.schema.settings.get(i));
                        let id = format!("0x{:04x}", row.id);
                        if u && setting.is_some() { continue; }
                        if i && !row.edited { continue; }
                        if !q.is_empty() && !id.contains(&q) && !setting.is_some_and(|s| s.name.to_lowercase().contains(&q) || s.group.to_lowercase().contains(&q)) && !row.value.to_lowercase().contains(&q) {
                            continue;
                        }
                        shown += 1;
                        if forced == Some(false) && row.big {
                            expanded.insert(row.id);
                        }
                        let open_rec = if row.big && expanded.contains(&row.id) {
                            section.and_then(|sec| sec.get(row.id))
                        } else {
                            None
                        };
                        let h = match open_rec {
                            Some(r) => {
                                let hex_lines = r.value.len().div_ceil(16);
                                let field_lines = fields.get(&r.id).map_or(0, |fs| 1 + fs.len());
                                (hex_lines + field_lines).max(1) as f32 * dump_lh + 2.0
                            }
                            None => row_h,
                        };
                        let top = body.ui_mut().cursor().top();
                        let on_screen = top <= clip.bottom() + h + row_h * 2.0 && top + h >= clip.top() - row_h * 2.0;
                        if !on_screen {
                            body.row(h, |mut tr| {
                                for _ in 0..6 {
                                    tr.col(|_| {});
                                }
                            });
                            continue;
                        }
                        // the bytes of a record shown open, from the file as it is now: worked out here, not in the
                        // cell, so the row's height is known before it is laid out (a click that opens the bytes
                        // shows them, and the row grows, from the next frame)
                        let dump = open_rec.map(|r| {
                            // byte dump with the known fields marked
                            let mut dump = String::new();
                            for (n, chunk) in r.value.chunks(16).enumerate() {
                                let hex: Vec<String> = chunk.iter().map(|b| format!("{b:02x}")).collect();
                                let asc: String = chunk.iter().map(|&b| if (32..127).contains(&b) { b as char } else { '.' }).collect();
                                dump += &format!("{:04x}  {:<47}  {}\n", n * 16, hex.join(" "), asc);
                            }
                            if let Some(fs) = fields.get(&r.id) {
                                dump += "fields:\n";
                                let mut fs = fs.clone(); fs.sort();
                                for (off, name, ix) in fs {
                                    let v = r.get(Some(ix)).map(|v| v.to_string()).unwrap_or_default();
                                    dump += &format!("  @{off:<4} {name} = {v}\n");
                                }
                            }
                            dump.trim_end().to_string()
                        });
                        body.row(h, |mut tr| {
                            let color = if row.edited { Some(edit_ink) } else if setting.is_none() { Some(unnamed_ink) } else { None };
                            let paint = |t: String| { let t = RichText::new(t).monospace(); if let Some(c) = color { t.color(c) } else { t } };
                            tr.col(|ui| { ui.label(paint(format!("{:06x}", row.offset))); });
                            tr.col(|ui| { ui.label(paint(id.clone())); });
                            tr.col(|ui| {
                                let big = row.big;
                                let shape = ui.add(egui::Label::new(paint(format!("{}{}", row.shape, if big { if expanded.contains(&row.id) { " ▾" } else { " ▸" } } else { "" }))).sense(if big { egui::Sense::click() } else { egui::Sense::hover() }));
                                if big && shape.on_hover_text("Click to show the bytes").clicked() && !expanded.remove(&row.id) {
                                    expanded.insert(row.id);
                                }
                            });
                            tr.col(|ui| {
                                match setting {
                                    Some(s) => {
                                        let title = match fields.get(&row.id) { Some(fs) if fs.len() > 1 => format!("{} known fields ({}, …)", fs.len(), s.name), _ => s.name.clone() };
                                        let text = RichText::new(title);
                                        let text = if let Some(c) = color { text.color(c) } else { text };
                                        if ui.add(egui::Label::new(text).sense(egui::Sense::click()).truncate()).on_hover_text(format!("{} > {}\n{}", s.tab, s.group, s.note_shown(self.expert_tech_details())).trim_end().to_string()).clicked() {
                                            jump = Some(s.clone());
                                        }
                                    }
                                    None => { ui.label(RichText::new("— unmapped —").color(unnamed_ink)).on_hover_text(UNMAPPED_WORDS); }
                                }
                            });
                            tr.col(|ui| {
                                match &dump {
                                    Some(d) => { ui.add(egui::Label::new(RichText::new(d).monospace().small()).extend()); }
                                    None => { ui.add(egui::Label::new(paint(row.value.clone())).extend()); }
                                }
                            });
                            tr.col(|ui| {
                                let raw = &row.raw;
                                let raw_short: String = if raw.chars().count() > 24 { format!("{}…", raw.chars().take(24).collect::<String>()) } else { raw.clone() };
                                ui.label(paint(raw_short)).on_hover_text(raw);
                            });
                        });
                    }
                });
        });
        if shown == 0 {
            ui.label("No records match.");
        }
        ui.data_mut(|d| d.insert_temp(egui::Id::unique("rm_expanded"), expanded));
        if let Some(s) = jump {
            // as every jump: the camera's menu, page, group and row that show it (`go_to`)
            self.go_to(&s);
        }
        actions
    }
}

#[cfg(test)]
mod column_shrink_tests {
    use super::*;

    /// Draw a one-column table whose single cell holds `text`, for two frames so the column's stored width settles,
    /// and return whether the cell's galley was elided and the text its one row actually shows. `fixed` builds the
    /// column the way the tables here now do it (`.clip(true)` with a small floor, the cell `.truncate()`); the other
    /// way is how it was before (no clip, the cell `.extend()`), which widens the column to the whole text.
    fn draw_cell(text: &str, fixed: bool) -> (bool, String) {
        let ctx = egui::Context::default();
        let mut out = None;
        for _ in 0..2 {
            out = Some(ctx.run_ui(egui::RawInput::default(), |root_ui| { egui::CentralPanel::default().show(root_ui, |ui| {
                    let mut t = TableBuilder::new(ui).id_salt("shrink").resizable(true).vscroll(false);
                    // a width far below the text's: the point is that the column accepts it
                    t = if fixed { t.column(Column::initial(60.0).clip(true).at_least(TEXT_MIN)) } else { t.column(Column::initial(60.0)) };
                    t.header(20.0, |mut h| { h.col(|ui| { ui.strong("Col"); }); }).body(|mut body| {
                        body.row(20.0, |mut row| {
                            row.col(|ui| {
                                let label = egui::Label::new(text);
                                ui.add(if fixed { label.truncate() } else { label.extend() });
                            });
                        });
                    });
                });
            }));
        }
        fn walk(s: &egui::Shape, text: &str, found: &mut Option<(bool, String)>) {
            match s {
                egui::Shape::Text(t) if t.galley.text() == text => {
                    *found = Some((t.galley.elided, t.galley.rows.iter().map(|r| r.text()).collect()));
                }
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, text, found)),
                _ => {}
            }
        }
        let mut found = None;
        out.expect("the frame ran").shapes.iter().for_each(|c| walk(&c.shape, text, &mut found));
        found.expect("the cell's text is drawn")
    }

    /// A text column dragged narrower than its text is the fix: the clipped, truncated cell keeps the narrow width
    /// (60 here, far below the text's own) and elides the overflow with an ellipsis, so a less-important column can be
    /// gotten out of the way. The unclipped, extended cell of the old tables did the opposite: it widened the column to
    /// the whole text and refused to shrink below it. Dragging the grip is not driven here; the narrow `initial` width
    /// stands in for a drag that far, which is what the column's `clip`/floor decide whether to accept.
    #[test]
    fn a_clipped_text_column_stays_narrower_than_its_text_and_elides() {
        let long = "A very long setting name that is far wider than sixty pixels";
        let (elided, shown) = draw_cell(long, true);
        assert!(elided, "the clipped, truncated cell elides, so the column stayed narrower than the text: {shown:?}");
        assert!(shown.contains('…'), "the shown text carries the ellipsis: {shown:?}");
        assert!(shown.chars().count() < long.chars().count(), "less is shown than the full text: {shown:?}");
        // the contrast that makes the pin bite: the old column widens to the text and elides nothing
        let (elided_old, shown_old) = draw_cell(long, false);
        assert!(!elided_old, "the unclipped, extended cell is not elided: the column widened to the text: {shown_old:?}");
        assert_eq!(shown_old, long, "the whole text is shown once the column widens to it");
    }
}

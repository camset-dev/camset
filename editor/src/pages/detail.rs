//! The detail panel of a row: a setting's options as the camera lays them out, its numbers and texts, the choices
//! beside an option, a family's table, and what is known about the setting.

use crate::*;
use egui_extras::{Column, TableBuilder};

/// The narrowest the family table's Parameter column may be dragged: a sliver that still shows its grip and a little
/// text (with an ellipsis). A profile's column holds a number box or a picker, so it keeps its own widget-sized floor.
const TEXT_MIN: f32 = 24.0;

/// A number put on its setting's steps counted from `lo`: the nearest step, never past `hi` (the last step at or
/// below it, when `hi - lo` is not a whole number of steps) nor below `lo`.
pub(crate) fn snap_to_step(v: i64, lo: i64, hi: i64, step: i64) -> i64 {
    let step = step.max(1);
    let top = (hi - (hi - lo).rem_euclid(step)).max(lo);
    (lo + ((v - lo) as f64 / step as f64).round() as i64 * step).clamp(lo, top)
}

/// The mark beside an edit you have not saved yet (with the edit colour, `tone::edit`).
pub(crate) const EDIT_MARK: &str = "✏";

/// The hover of an option the camera refuses (`Setting::refused`), wherever a value is chosen (`option_choice_ui`), and
/// the page's mark for it (web/mod.rs sends it with the row).
pub(crate) const REFUSED_HOVER: &str = "The camera refuses files holding this value: choosing it makes the camera reject the whole file.";

/// The hover of an option no proof on the camera established (`Setting::established`), wherever a value is chosen
/// (`option_choice_ui`), and the page's (web/mod.rs, `web_option_help`), word for word.
pub(crate) const UNPROVED_HOVER: &str = "Not checked on the camera yet: the camera may refuse a file holding this value.";

/// Expert mode's line for the values the gate holds back (`Setting::hidden_unproved`), in the detail panel and in
/// Compare's picker, pointing at the preference that lists them (`allow_unobserved`, shown in Expert mode only); the
/// page says the same.
pub(crate) fn hidden_words(n: usize) -> String {
    format!("{n} value(s) not checked on the camera yet are hidden (\"Offer values not checked on the camera yet\" in Settings > Editing & Compare lists them)")
}

/// A number box for `s`'s stored number `v` within `lo..=hi`, in steps of `step`: shown as the definition says
/// (`shown_as`, then `unit`: 7500 as "75 %"), typed in those terms and stored multiplied back (`Setting::stored_number`).
pub(crate) fn number_box<'a>(s: &'a Setting, v: &'a mut i64, lo: i64, hi: i64, step: i64) -> egui::DragValue<'a> {
    let d = egui::DragValue::new(v).range(lo..=hi).speed(0.2 * step as f64)
        .suffix(if s.unit.is_empty() { String::new() } else { format!(" {}", s.unit) });
    if s.shown_as.is_none() {
        return d;
    }
    d.custom_formatter(move |n, _| s.shown_number(n.round() as i64)).custom_parser(move |t| s.stored_number(t).map(|x| x as f64))
}

/// A number's range in words, in the terms it is shown in (`shown_as`): "0 – 100 %, in steps of 5"; the step when it
/// is more than one stored unit, or shown other than as stored ("in steps of 0.1").
pub(crate) fn range_words(s: &Setting, lo: i64, hi: i64, step: i64) -> String {
    let (a, b) = (s.shown_number(lo), s.shown_number(hi));
    let unit_part = if s.unit.is_empty() { String::new() } else { format!(" {}", s.unit) };
    if step > 1 || s.shown_as.is_some() {
        format!("{a} – {b}{unit_part}, in steps of {}", s.shown_number(step))
    } else {
        format!("{a} – {b}{unit_part}")
    }
}

/// The hover of a proved setting's proof line, the window's and the page's: what a proof is. How, when and in which run
/// each was made is the mapping's evidence, kept by whoever mapped the camera, never in the definition.
pub(crate) const PROVED_HOVER: &str = "Checked on the camera: each option chosen in the camera's own menu, the settings file downloaded and compared";

/// The hover of the proof line of a setting whose list was proved partly on another setting (`Setting::list_shared`),
/// the window's and the page's: what is true of the whole list, since the definition never says which values were
/// chosen where (docs/decisions/0025).
pub(crate) const SHARED_HOVER: &str = "Proved on the camera, partly on another setting that offers the same list (another key, slot or copy of the same kind): some of these values were chosen there, not on this setting, and are named here from that proof.";

/// A proved setting's proof-line hover (`PROVED_HOVER`, or `SHARED_HOVER` for a list proved partly elsewhere).
pub(crate) fn proved_hover(s: &Setting) -> &'static str {
    if s.list_shared() { SHARED_HOVER } else { PROVED_HOVER }
}

/// The proof line of a setting the definition marks `disputed` (Expert mode), in the window and the page.
pub(crate) const DISPUTED: &str = "Disputed: left out of the proofs until a mapper decides";

impl App {
    /// The video system file A was saved under, by the name its container block gives it (`CamSet::video_system`):
    /// what decides which of a setting's `video_system_values` are offered. None when no file is open, the block does
    /// not say where the video system is, or names none for the value the file holds: every value is offered then.
    #[cfg(test)]
    pub(crate) fn file_system(&self) -> Option<String> {
        self.doc.as_ref()?.edited.video_system()?.1
    }

    /// The video system that decides what `s` offers in set `section` of file `src` (`system_in_src`): in the live
    /// settings only.
    pub(crate) fn system_in_src(&self, src: Src, section: usize) -> Option<String> {
        if section == 0 {
            self.set_for(src)?.video_system()?.1
        } else {
            None
        }
    }

    pub(crate) fn system_in(&self, section: usize) -> Option<String> {
        self.system_in_src(Src::A, section)
    }

    /// Why `v` is not offered for `s` in set `section` of file A because of its video system, in plain words: the value
    /// is one the menus offer under another one than the file was saved under (`Setting::other_system`), in the live
    /// settings (`system_in`). None otherwise.
    pub(crate) fn other_system_words(&self, s: &Setting, v: i64, section: usize) -> Option<String> {
        let sys = self.system_in(section);
        let other = s.other_system(v, sys.as_deref())?;
        Some(format!("{} is offered only with the camera set to {other}, and this file was saved with it set to {}.", Self::describe(s, Some(v)), sys.unwrap_or_default()))
    }

    /// The values the editor offers for `s` in set `section` of file A (`Setting::offered`, with Expert mode's "Offer
    /// values…"), less those of another video system than the file's in the live settings (`system_in`).
    pub(crate) fn offered_values(&self, s: &Setting, section: usize) -> Vec<(i64, String)> {
        let sys = self.system_in(section);
        s.offered(self.allow_unobserved).into_iter().filter(|(v, _)| s.other_system(*v, sys.as_deref()).is_none()).collect()
    }

    /// The hover text of a setting's "Applies in": where the shooting modes come from (`text.modes_source`).
    pub(crate) fn modes_hover(&self) -> String {
        match self.schema.camera.text.modes_source.as_deref().filter(|s| !s.is_empty() && self.expert_tech_details()) {
            Some(src) => format!("From {src}: the shooting modes in which this menu item appears"),
            None => "The shooting modes in which this item appears in the camera's menu".into(),
        }
    }

    /// The hover of "Kept in the memories too", the window's and the page's: what registering a memory does.
    pub(crate) fn memories_hover(&self) -> String {
        let menu = self.schema.camera.text.memory_register_menu.as_deref().filter(|t| !t.is_empty()).map(|m| format!(" ({m})")).unwrap_or_default();
        format!("Registering a memory{menu} copies this setting into it. The Memories page shows them side by side.")
    }

    /// The values of a setting the camera's menus never offer (`not_offered`), one line per reason in the order first
    /// met, each with its hover: (the line, the menu whose list leaves them out). A
    /// value never offered reads "Not on the camera's list: A, B. <why>"; a held one, a factory value the camera writes
    /// itself and the editor keeps offering, "A: <why>". The window's detail panel, Compare's in-place choice and the page say them.
    pub(crate) fn not_offered_lines(&self, s: &Setting) -> Vec<(String, String)> {
        let mut groups: Vec<(bool, &str, &str, Vec<&str>)> = Vec::new();
        for n in &s.not_offered {
            match groups.iter_mut().find(|g| g.0 == n.held && g.1 == n.why && g.2 == n.menu) {
                Some(g) => g.3.push(&n.label),
                None => groups.push((n.held, &n.why, &n.menu, vec![&n.label])),
            }
        }
        groups.into_iter().map(|(held, why, menu, labels)| {
            let text = if held { format!("{}: {why}", labels.join(", ")) } else { format!("Not on the camera's list: {}. {why}", labels.join(", ")) };
            let hover = if menu.is_empty() { String::new() } else { format!("In {menu}") };
            (text.trim().to_string(), hover)
        }).collect()
    }

    /// The not-offered lines (`not_offered_lines`) under a setting, in the note colour.
    pub(crate) fn not_offered_ui(&self, ui: &mut egui::Ui, s: &Setting) {
        for (text, hover) in self.not_offered_lines(s) {
            let r = ui.add(egui::Label::new(RichText::new(text).small().color(tone::note(ui.visuals()))).wrap());
            if !hover.is_empty() {
                r.on_hover_text(hover);
            }
        }
    }

    /// The hover text of a setting's help, true to whose words it shows: the camera's own help when a help file found
    /// on this computer supplied it (`Schema::apply_help`; `src` names the file in Expert mode), else the project's
    /// own description from the definition.
    pub(crate) fn help_hover(&self, from_file: bool, src: &str) -> String {
        let definition = self.schema.origin.path().and_then(|p| p.file_name()).map(|n| format!(" {}", n.to_string_lossy())).unwrap_or_default();
        match (from_file, self.expert_tech_details()) {
            (true, true) => format!("From the camera's own help ({src})"),
            (true, false) => "From the camera's own help".into(),
            (false, true) => format!("Camset's own description, from the definition{definition} (not the camera's own help)"),
            (false, false) => "Camset's own description (not the camera's own help)".into(),
        }
    }

    /// Label of a record's value using any setting the schema has for that record.
    pub(crate) fn describe_record(schema: &Schema, id: u16, v: Option<i64>) -> String {
        match schema.settings.iter().find(|s| s.id == id && s.index.is_none()) {
            Some(s) => Self::describe(s, v),
            None => v.map(|v| v.to_string()).unwrap_or_else(|| "—".into()),
        }
    }

    /// A value in words: its label; for a setting with a range, the number and its unit; for a setting with named
    /// values, a number none of them names, marked "(no name yet)" (`unnamed_why` says why); for a setting with
    /// neither (a plain number the definition has no names for), the number.
    pub(crate) fn describe(s: &Setting, v: Option<i64>) -> String {
        match v {
            None => "—".into(),
            Some(v) if s.range.is_some() && s.label_for(v).is_none() => s.shown_value(v),
            Some(v) => match s.label_for(v) {
                Some(l) => l.to_string(),
                None if s.values.is_empty() && s.unit.is_empty() => v.to_string(),
                None if s.values.is_empty() => s.shown_value(v),
                None => format!("{v} (no name yet)"),
            },
        }
    }

    /// Why a value shows as "{v} (no name yet)" (`describe`), in plain words, for its hover and the detail panel: the
    /// setting has named values and this one is not among them. None for any other value. The record number in
    /// Expert mode only.
    pub(crate) fn unnamed_why(&self, s: &Setting, v: Option<i64>) -> Option<String> {
        let v = v?;
        if s.text.is_some() || s.range.is_some() || s.values.is_empty() || s.label_for(v).is_some() {
            return None;
        }
        if !self.expert_tech_details() {
            return Some(format!("The camera holds {v} here, a value Camset has no name for yet."));
        }
        let mut why = format!("The camera stores {v} here. This camera's definition has no name for that value: no choice on the camera wrote it when the setting was mapped (the camera's list may not offer it), so the editor shows the number.");
        why += &format!(" Record 0x{:04x}.", s.id);
        Some(why)
    }

    /// The detail panel's line for a value with no name yet (`unnamed_why`), in the note colour; nothing otherwise.
    pub(crate) fn unnamed_line(&self, ui: &mut egui::Ui, s: &Setting, v: Option<i64>) {
        if let Some(why) = self.unnamed_why(s, v) {
            ui.add(egui::Label::new(RichText::new(why).small().color(tone::note(ui.visuals()))).wrap());
            ui.add_space(4.0);
        }
    }

    /// Compact shared-settings pill (`copy_badge`) + expandable `ⓘ` full explanation + inline
    /// `Different Set for Still/Mv` toggle (`share_switch_of`) when a camera switch controls this family.
    pub(crate) fn copy_badge_ui(&self, ui: &mut egui::Ui, linked: &[Setting], editable: bool, actions: &mut Vec<Action>) {
        let Some(badge) = linked.iter().find_map(|l| self.copy_badge(l, self.target)) else {
            return;
        };
        let sw = linked.iter().find_map(|l| self.share_switch_of(l, self.target));
        if badge.kind == CopyBadgeKind::OutOfStep {
            ui.add(egui::Label::new(RichText::new(&badge.full).small().color(tone::bad(ui.visuals()))).wrap())
                .on_hover_text(&badge.hover);
            ui.add_space(4.0);
            return;
        }
        let s = &linked[0];
        let info_id = egui::Id::new(("copy_info", s.key.as_str(), self.target));
        let mut show_full = ui.data(|d| d.get_temp::<bool>(info_id)).unwrap_or(false);
        let v = ui.visuals().clone();
        let chip_color = match badge.kind {
            CopyBadgeKind::Shared | CopyBadgeKind::SplitOnCamera => tone::note(&v),
            _ => tone::weak(&v),
        };
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            egui::Frame::new()
                .fill(tone::raised(&v))
                .stroke(egui::Stroke::new(1.0_f32, chip_color.gamma_multiply(0.4)))
                .corner_radius(4.0)
                .inner_margin(egui::Margin::symmetric(6, 2))
                .show(ui, |ui| {
                    ui.label(RichText::new(&badge.short).small().color(chip_color))
                        .on_hover_text(format!("{}\n\n{}", badge.full, badge.hover));
                });
            if ui.small_button(if show_full { "ⓘ Hide" } else { "ⓘ" })
                .on_hover_text(format!("{}\n\nClick to show/hide full details", badge.full))
                .clicked()
            {
                show_full = !show_full;
                ui.data_mut(|d| d.insert_temp(info_id, show_full));
            }
            if let Some(ref sw) = sw {
                let mut separate = sw.separate;
                let tip = format!("{}: {} (click to set {})", sw.name, sw.now_label, sw.next_label);
                let cb = ui.add_enabled(editable && sw.editable, egui::Checkbox::new(&mut separate, "Separate per mode"))
                    .on_hover_text(&tip)
                    .on_disabled_hover_text(format!("{}: view only outside Expert mode", sw.name));
                if cb.changed() {
                    let next = if separate { sw.separate_val } else { sw.shared_val };
                    actions.push(Action::Set(self.target, sw.slot, next));
                }
            }
        });
        if show_full {
            ui.add(egui::Label::new(RichText::new(&badge.full).small().color(tone::note(ui.visuals()))).wrap())
                .on_hover_text(&badge.hover);
        }
        ui.add_space(4.0);
    }

    /// A one-line editor for a setting (dropdown, number box or plain value).
    pub(crate) fn compact_editor(&self, ui: &mut egui::Ui, s: &Setting, editable: bool, actions: &mut Vec<Action>) {
        self.compact_editor_in(ui, self.target, s, editable, actions);
    }

    /// A one-line editor for a setting in the set `target` (`compact_editor`), as the My Menu page edits the live
    /// settings whatever set is being edited.
    pub(crate) fn compact_editor_in(&self, ui: &mut egui::Ui, target: usize, s: &Setting, editable: bool, actions: &mut Vec<Action>) {
        self.compact_editor_width(ui, target, s, editable, 220.0, actions);
    }

    fn compact_editor_width(&self, ui: &mut egui::Ui, target: usize, s: &Setting, editable: bool, combo_width: f32, actions: &mut Vec<Action>) {
        let Some(doc) = &self.doc else { ui.label(""); return };
        let cur = doc.value(target, s.slot());
        // a setting no menu writes is view only outside Expert mode (`locked_why`): why, on hover; and one the camera
        // keeps in more than one record says what changing it changes (`copy_note`), on hover too
        let locked = self.locked_why(s, target);
        let note = self.copy_note(s, target);
        let can_edit = editable && s.scalar && cur.is_some() && self.shape_ok_in(s, target) && locked.is_none();
        let mut chosen = cur;
        let r = ui.add_enabled_ui(can_edit, |ui| {
            if let (Some((lo, hi)), Some(mut v)) = (self.edit_range(s), cur) {
                let step = s.step.unwrap_or(1).max(1);
                if combo_width < 180.0 {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if named(ui.add_enabled(v.saturating_sub(step) >= lo, egui::Button::new("−").small()), &format!("{}: one step down", s.name)).clicked() {
                            v = v.saturating_sub(step);
                        }
                        named(ui.add(number_box(s, &mut v, lo, hi, step)), &s.name);
                        if named(ui.add_enabled(v.saturating_add(step) <= hi, egui::Button::new("+").small()), &format!("{}: one step up", s.name)).clicked() {
                            v = v.saturating_add(step);
                        }
                    });
                } else {
                    named(ui.add(number_box(s, &mut v, lo, hi, step)), &s.name);
                }
                chosen = Some(snap_to_step(v, lo, hi, step));
            } else if s.values.len() >= 2 {
                let r = egui::ComboBox::from_id_salt(("main", s.key.as_str(), target, combo_width as u32)).width(combo_width)
                    .selected_text(Self::describe(s, cur))
                    .show_ui(ui, |ui| {
                        for (v, label) in self.offered_values(s, target) {
                            ui.selectable_value(&mut chosen, Some(v), label);
                        }
                    });
                let r = named(r.response, &s.name);
                if let Some(why) = self.unnamed_why(s, cur) { r.on_hover_text(why); }
            } else {
                let r = ui.label(Self::describe(s, cur));
                if let Some(why) = self.unnamed_why(s, cur) { r.on_hover_text(why); }
            }
        });
        let resp = match &locked {
            Some((why, _)) => r.response.on_disabled_hover_text(why),
            None => r.response,
        };
        if let Some((note, _)) = &note {
            resp.on_hover_text(note);
        }
        if chosen != cur {
            if let Some(v) = chosen {
                actions.push(Action::Set(target, s.slot(), v));
            }
        }
    }

    /// Picture Profile parameters as a table: one row per parameter, one column per profile.
    /// The family (`camera.families`) a table's settings belong to.
    pub(crate) fn family_of(&self, pp: &[Setting]) -> Option<&camset_editor::schema::Family> {
        let group = &pp.first()?.group;
        self.schema.camera.families.iter().find(|f| !f.prefix.is_empty() && group.starts_with(&f.prefix))
    }

    /// A family table's column title from a group's name, as its family says (`column_label`).
    pub(crate) fn family_column(&self, pp: &[Setting], group: &str) -> String {
        self.family_of(pp).map_or_else(|| group.to_string(), |f| f.column_title(group))
    }

    /// The family's line under its table ("Each column is one profile. "), or nothing.
    pub(crate) fn family_note(&self, pp: &[Setting]) -> String {
        self.family_of(pp).map(|f| f.note.trim()).filter(|n| !n.is_empty()).map(|n| format!("{n} ")).unwrap_or_default()
    }

    pub(crate) fn pp_table(&self, ui: &mut egui::Ui, title: &str, pp: &[Setting], editable: bool, actions: &mut Vec<Action>) {
        let Some(doc) = &self.doc else { return };
        let mut params: Vec<String> = Vec::new();
        for s in pp {
            if !params.contains(&s.name) {
                params.push(s.name.clone());
            }
        }
        let n_profiles = pp.iter().filter_map(|s| s.index).max().map(|m| m as usize + 1).unwrap_or(0);
        // column titles from the group names, as the family says ("Picture Profile PP3" -> "PP3" with group_suffix)
        let col_title = |i: usize| -> String {
            pp.iter().find(|s| s.index == Some(i as u16)).map(|s| self.family_column(pp, &s.group)).unwrap_or_default()
        };
        egui::CollapsingHeader::new(RichText::new(title).strong().color(tab_ink(ui.visuals(), &self.schema.camera, pp.first().map_or("", |s| s.tab.as_str()))))
            .id_salt((title, self.target))
            .default_open(true)
            // Collapse all / Expand all (`head_fold`, `fold_all`), for this one drawing
            .open(self.head_fold.map(|collapse| !collapse))
            .show(ui, |ui| {
                ui.label(RichText::new(format!("{}Values the camera never produces are not offered.", self.family_note(pp))).small().color(tone::weak(ui.visuals())));
                egui::ScrollArea::horizontal().id_salt((title, "scroll")).show(ui, |ui| {
                    // a table with drag-resizable columns: a dragged width is kept for the session (egui_extras'
                    // own ui.data temp storage), per family table and set
                    let row_h = ui.spacing().interact_size.y;
                    ui.scope(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(10.0, 4.0);
                        let mut t = TableBuilder::new(ui)
                            .id_salt((title, "grid", self.target))
                            .striped(true)
                            .resizable(true)
                            .vscroll(false)
                            .column(Column::initial(140.0).clip(true).at_least(TEXT_MIN));   // Parameter
                        for _ in 0..n_profiles {
                            // a profile's column holds a number box or a picker: it never drags narrower than those
                            t = t.column(Column::initial(124.0));
                        }
                        t.header(row_h, |mut h| {
                            h.col(|ui| { ui.strong("Parameter"); });
                            for i in 0..n_profiles {
                                h.col(|ui| { ui.strong(col_title(i)); });
                            }
                        })
                            .body(|mut body| {
                                for name in &params {
                                    body.row(row_h, |mut tr| {
                                        tr.col(|ui| { ui.add(egui::Label::new(name.as_str()).truncate()); });
                                        for i in 0..n_profiles {
                                            tr.col(|ui| {
                                                // the linked copies of this parameter for profile i
                                                let linked: Vec<&Setting> = pp.iter().filter(|s| &s.name == name && s.index == Some(i as u16)).collect();
                                                let Some(s) = linked.first() else { ui.label(""); return };
                                                let cur = doc.value(self.target, s.slot());
                                                let changed = cur != doc.original_value(self.target, s.slot());
                                                // a profile no menu writes is view only outside Expert mode (`locked_why`); a value the
                                                // camera keeps in more than one record says what changing it changes (`copy_note`)
                                                let locked = linked.iter().find_map(|l| self.locked_why(l, self.target));
                                                let note = linked.iter().find_map(|l| self.copy_note(l, self.target));
                                                let can_edit = editable && s.scalar && cur.is_some() && linked.iter().all(|l| self.shape_ok(l)) && locked.is_none();
                                                let mut chosen = cur;
                                                let spoken = format!("{} {name}", col_title(i));
                                                let cell = ui.add_enabled_ui(can_edit, |ui| {
                                                    if let (Some((lo, hi)), Some(mut v)) = (self.edit_range(s), cur) {
                                                        let step = s.step.unwrap_or(1).max(1);
                                                        named(ui.add(number_box(s, &mut v, lo, hi, step)), &spoken);
                                                        chosen = Some(snap_to_step(v, lo, hi, step));
                                                    } else {
                                                        let r = egui::ComboBox::from_id_salt((s.key.as_str(), self.target)).width(110.0)
                                                            .selected_text(Self::describe(s, cur))
                                                            .show_ui(ui, |ui| {
                                                                for (v, label) in self.offered_values(s, self.target) {
                                                                    ui.selectable_value(&mut chosen, Some(v), label);
                                                                }
                                                            });
                                                        named(r.response, &spoken);
                                                    }
                                                });
                                                let r = cell.response.rect;
                                                let radius = egui::CornerRadius::same(2);
                                                if changed {
                                                    ui.painter().rect_stroke(r, radius, egui::Stroke::new(1.5_f32, tone::edit(ui.visuals())), egui::StrokeKind::Outside);
                                                }
                                                let hover = if self.expert_tech_details() { format!("{} {name}: record 0x{:04x}[{i}]", col_title(i), s.id) } else { format!("{} {name}", col_title(i)) };
                                                let hover = match self.unnamed_why(s, cur) { Some(w) => format!("{hover}\n\n{w}"), None => hover };
                                                let hover = match &locked { Some((w, _)) => format!("{hover}\n\n{w}"), None => hover };
                                                let hover = match &note { Some((w, _)) => format!("{hover}\n\n{w}"), None => hover };
                                                cell.response.on_hover_text(hover.clone()).on_disabled_hover_text(hover);
                                                // its other records follow it, by the value of the same name (`apply`)
                                                if chosen != cur {
                                                    if let Some(v) = chosen {
                                                        actions.push(Action::Set(self.target, s.slot(), v));
                                                    }
                                                }
                                            });
                                        }
                                    });
                                }
                            });
                    });
                });
            });
    }

    /// Setting breadcrumb (`tab > group`), heading, help text, and Expert mapping note.
    fn detail_heading_ui(&self, ui: &mut egui::Ui, tab: &str, group: &str, s: &Setting, compact_help: bool) {
        ui.label(RichText::new(format!("{tab} > {group}")).small().color(tab_ink(ui.visuals(), &self.schema.camera, tab)));
        // the setting's full name, where a camera menu titles its row as the camera draws it ("SteadyShot")
        ui.heading(self.full_name(s));
        if !s.help.is_empty() {
            let lbl = if compact_help { RichText::new(&s.help).small() } else { RichText::new(&s.help) };
            ui.label(lbl).on_hover_text(self.help_hover(s.help_from_file, &self.schema.help_src));
        }
        // the note is the mapping team's words: Expert mode only
        if self.expert_tech_details() && !s.note.is_empty() {
            ui.label(RichText::new(&s.note).small().color(tone::weak(ui.visuals())));
        }
    }

    /// Foreign-model / view-only / locked notices and copy badge shared by standard and hybrid detail panels.
    #[allow(clippy::too_many_arguments)]
    fn detail_access_notices_ui(
        &self,
        ui: &mut egui::Ui,
        linked: &[Setting],
        editable: bool,
        foreign: Option<&str>,
        locked: Option<&(String, String)>,
        space_after_locked: bool,
        actions: &mut Vec<Action>,
    ) {
        if let Some(model) = foreign {
            ui.label(RichText::new(self.foreign_words(model)).color(tone::bad(ui.visuals())));
        } else if !editable {
            ui.add(egui::Label::new(RichText::new(self.view_only_why(false)).color(tone::bad(ui.visuals()))).wrap());
        }
        // a setting no menu of the camera writes: view only outside Expert mode, and why (`locked_why`)
        if let Some((why, hover)) = locked {
            ui.add(egui::Label::new(RichText::new(why).small().color(tone::note(ui.visuals()))).wrap()).on_hover_text(hover);
            if space_after_locked {
                ui.add_space(4.0);
            }
        }
        // a value the camera keeps in more than one record: compact badge + inline switch, full note on hover / ⓘ
        self.copy_badge_ui(ui, linked, editable, actions);
    }

    /// Greyed-out rule banners (`inactive_when` and `inactive_if`) rendered compactly or inside frames.
    fn detail_grey_notices_ui(&self, ui: &mut egui::Ui, s: &Setting, editable: bool, framed: bool, actions: &mut Vec<Action>) {
        if let Some((r, sec, rec, bv)) = self.inactive_when_holds(s, self.target) {
            let draw = |ui: &mut egui::Ui, actions: &mut Vec<Action>| {
                let msg = if framed {
                    format!(
                        "Greyed out on the camera while {} = {}. The value is kept and takes effect when {} changes.",
                        r.name, Self::describe_record(&self.schema, rec, bv), r.name
                    )
                } else {
                    format!("Greyed out on the camera while {} = {}.", r.name, Self::describe_record(&self.schema, rec, bv))
                };
                let lbl = RichText::new(msg);
                ui.label(if framed { lbl } else { lbl.small().color(tone::note(ui.visuals())) });
                if editable && !r.unlock_label.is_empty() {
                    let btn_lbl = format!("Activate (set {} to {})", r.name, r.unlock_label);
                    let clicked = if framed { ui.button(btn_lbl).clicked() } else { ui.small_button(btn_lbl).clicked() };
                    if clicked {
                        actions.push(Action::Set(sec, (rec, None), r.unlock));
                    }
                }
            };
            if framed {
                egui::Frame::new().fill(tone::boxed(ui.visuals())).inner_margin(8.0).corner_radius(4.0).show(ui, |ui| draw(ui, actions));
                ui.add_space(8.0);
            } else {
                draw(ui, actions);
            }
        }
        for line in self.grey_lines(s, self.target, self.menu_shown().as_deref()).into_iter().filter(|l| l.activate.is_some() || l.muted.is_some()) {
            let draw = |ui: &mut egui::Ui, actions: &mut Vec<Action>| {
                let lbl = RichText::new(&line.text);
                ui.label(if framed { lbl } else { lbl.small().color(tone::note(ui.visuals())) });
                if let Some((sec, record, unlock, name, label)) = &line.activate {
                    if editable {
                        let btn_lbl = format!("Activate (set {name} to {label})");
                        let clicked = if framed { ui.button(btn_lbl).clicked() } else { ui.small_button(btn_lbl).clicked() };
                        if clicked {
                            actions.push(Action::Set(*sec, (*record, None), *unlock));
                        }
                    }
                }
                if framed {
                    if let Some(why) = &line.muted {
                        ui.label(RichText::new(why).small().color(tone::weak(ui.visuals())));
                    }
                    if let Some(cable) = &line.cable {
                        ui.label(RichText::new(cable).small().color(tone::weak(ui.visuals())));
                    }
                }
            };
            if framed {
                egui::Frame::new().fill(tone::boxed(ui.visuals())).inner_margin(8.0).corner_radius(4.0).show(ui, |ui| draw(ui, actions));
                ui.add_space(8.0);
            } else {
                draw(ui, actions);
            }
        }
    }

    /// Expert record metadata, Show-in-record-map trigger, acceptance / video-system cautions, and raw value/bytes.
    #[allow(clippy::too_many_arguments)]
    fn detail_expert_footer_ui(
        &self,
        ui: &mut egui::Ui,
        doc: &Doc,
        linked: &[Setting],
        cur: Option<i64>,
        changed: bool,
        mention_linked: bool,
        actions: &mut Vec<Action>,
    ) {
        let s = &linked[0];
        if self.expert_tech_details() {
            let ids: Vec<String> = linked.iter().map(|l| format!("0x{:04x}", l.id)).collect();
            let linked_note = if mention_linked && linked.len() > 1 {
                " · changing this updates all linked records together"
            } else {
                ""
            };
            ui.label(RichText::new(format!(
                "{} {} ({}){linked_note}",
                if linked.len() > 1 { "Records" } else { "Record" },
                ids.join(", "),
                s.area,
            )).small().color(tone::weak(ui.visuals())));
        }
        if self.expert_record_pages() && ui.small_button("Show in record map").on_hover_text("The record and its neighbours in file order").clicked() {
            actions.push(Action::ShowInMap(s.id));
        }
        if let Some(v) = cur {
            if let Some(reason) = s.acceptance(v) {
                if changed {
                    ui.label(RichText::new(format!("⚠ {reason}")).small().color(tone::caution(ui.visuals())));
                }
            }
            if let Some(why) = self.other_system_words(s, v, self.target) {
                ui.add(egui::Label::new(RichText::new(format!("⚠ {why}")).small().color(tone::caution(ui.visuals()))).wrap());
            }
        }
        if self.show_raw {
            if s.text.is_some() {
                let bytes = doc.edited.sections.get(self.target).and_then(|sec| sec.get(s.id))
                    .map(|r| r.value.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" "))
                    .unwrap_or_default();
                ui.label(RichText::new(format!("raw bytes: {bytes}")).small().monospace().color(tone::weak(ui.visuals())));
            } else {
                ui.label(RichText::new(format!("raw value: {}", cur.map(|v| v.to_string()).unwrap_or_default())).small().monospace().color(tone::weak(ui.visuals())));
            }
        }
    }

    /// Right-pane hybrid inspector for drillable family rows (`Picture Profile`, `Creative Look`, ...):
    /// top scroll region holds the compact active-value pill grid + status notices; bottom region holds
    /// a sticky `Parameters: [option] [Expand ⤢] [Compare all]` bar above an independently scrollable inline
    /// parameter editor so parameters can be adjusted without losing place in the resting group list.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn hybrid_detail_panel(
        &self,
        ui: &mut egui::Ui,
        tab: &str,
        group: &str,
        linked: &[Setting],
        group_rows: &[Vec<Setting>],
        editable: bool,
        actions: &mut Vec<Action>,
    ) {
        let s = &linked[0];
        let drill = self.drill_pages(s);
        let Some(doc) = &self.doc else {
            egui::ScrollArea::vertical().id_salt("detail_scroll").auto_shrink([false, false]).show(ui, |ui| {
                self.detail_panel(ui, tab, group, linked, editable, actions);
            });
            return;
        };
        if drill.is_empty() {
            egui::ScrollArea::vertical().id_salt("detail_scroll").auto_shrink([false, false]).show(ui, |ui| {
                self.detail_panel(ui, tab, group, linked, editable, actions);
            });
            return;
        }
        let cur = doc.value(self.target, s.slot());
        let orig = doc.original_value(self.target, s.slot());
        let changed = cur != orig;
        let foreign = self.foreign_model(&doc.edited);
        let locked = linked.iter().find_map(|l| self.locked_why(l, self.target));
        let can_edit = editable && s.scalar && cur.is_some() && linked.iter().all(|l| self.shape_ok(l)) && locked.is_none();

        let avail = ui.available_height();
        let min_h = 80.0_f32.min((avail * 0.35).max(40.0));
        let max_h = (avail - 100.0).max(min_h);
        let def_h = (avail * 0.38).clamp(min_h, max_h.min(260.0).max(min_h));
        let mut chosen = cur;
        egui::TopBottomPanel::top("detail_split_top")
            .resizable(true)
            .default_height(def_h)
            .min_height(min_h)
            .max_height(max_h)
            .frame(egui::Frame::NONE)
            .show_inside(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(("detail_top", s.key.as_str()))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.detail_heading_ui(ui, tab, group, s, true);
                        ui.horizontal_wrapped(|ui| {
                            if !s.modes.is_empty() {
                                ui.label(RichText::new(format!("Applies in: {}", s.modes)).small().color(tone::note(ui.visuals()))).on_hover_text(self.modes_hover());
                            }
                            if let Some(words) = self.grey_in_words(s) {
                                ui.label(RichText::new(words).small().color(tone::note(ui.visuals())));
                            }
                            if s.in_sets {
                                ui.label(RichText::new("Kept in the memories too").small().color(tone::weak(ui.visuals()))).on_hover_text(self.memories_hover());
                            }
                        });
                        self.detail_access_notices_ui(ui, linked, editable, foreign.as_deref(), locked.as_ref(), false, actions);
                        self.detail_grey_notices_ui(ui, s, editable, false, actions);
                        self.not_offered_ui(ui, s);
                        self.unnamed_line(ui, s, cur);
                        ui.add_space(4.0);
                        // Compact active-value pill grid
                        let sys = self.system_in(self.target);
                        let shown = |v: i64| Some(v) == cur || (s.offerable(v) && (s.established(v) || self.allow_unobserved) && s.other_system(v, sys.as_deref()).is_none());
                        ui.horizontal_wrapped(|ui| {
                            for &(v, ref label) in &s.values {
                                if !shown(v) { continue; }
                                let never = s.never_offered(v);
                                let seen = s.established(v) && never.is_none();
                                let refused = s.refused.contains(&v);
                                let dp = drill.iter().find(|d| d.option == *label);
                                let base = match dp {
                                    Some(d) if d.edited > 0 => format!("{label} ·{}", d.edited),
                                    _ => label.clone(),
                                };
                                let shown_lbl = if self.show_raw { format!("{base} [{v}]") } else { base };
                                let mut text = RichText::new(shown_lbl);
                                if Some(v) == cur {
                                    text = text.strong().color(if changed { tone::edit(ui.visuals()) } else { ui.visuals().selection.stroke.color });
                                } else if refused {
                                    text = text.color(tone::caution(ui.visuals()));
                                } else if !seen {
                                    text = text.color(tone::weak(ui.visuals())).italics();
                                }
                                if foreign.is_some() { text = text.weak(); }
                                let mut hover = s.option_help(v)
                                    .map(|h| format!("{h}\n\n{}", self.help_hover(s.option_help_from_file.contains(&v), &self.schema.help_src)))
                                    .unwrap_or_default();
                                if !seen {
                                    let unseen = match never {
                                        Some(n) => format!("The camera's menus never offer this value: {}", n.why),
                                        None => UNPROVED_HOVER.to_string(),
                                    };
                                    hover = if hover.is_empty() { unseen } else { format!("{hover}\n\n{unseen}") };
                                }
                                if refused {
                                    hover = if hover.is_empty() { REFUSED_HOVER.to_string() } else { format!("{hover}\n\n{REFUSED_HOVER}") };
                                }
                                if let Some(d) = dp {
                                    let hint = format!("Click to set active to {label}; edit its {} parameters below", d.count);
                                    hover = if hover.is_empty() { hint } else { format!("{hover}\n\n{hint}") };
                                }
                                if ui.add_enabled(can_edit, egui::SelectableLabel::new(Some(v) == cur, text)).on_hover_text(hover).clicked() {
                                    chosen = Some(v);
                                    if dp.is_some() {
                                        self.inspect_opt.borrow_mut().insert(s.key.clone(), label.clone());
                                    }
                                }
                            }
                        });
                        if changed {
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(format!("Original: {}", Self::describe(s, orig))).small().color(tone::weak(ui.visuals())));
                                ui.add_enabled_ui(editable, |ui| {
                                    if ui.small_button("Revert")
                                        .on_hover_text(format!("Revert to {}", Self::describe(s, orig)))
                                        .on_disabled_hover_text("View only: this file cannot be edited, so nothing is reverted.")
                                        .clicked()
                                    {
                                        actions.extend(self.revert_actions(std::slice::from_ref(s), self.target));
                                    }
                                });
                            });
                        }
                        if let Some((words, fix)) = self.put_back_choice(linked, self.target) {
                            let hover = Self::put_back_hover(&words);
                            ui.add_enabled_ui(editable, |ui| {
                                if ui.small_button(words).on_hover_text(hover).clicked() {
                                    actions.extend(fix);
                                }
                            });
                        }
                        ui.add_space(4.0);
                    });
            });
        if chosen != cur {
            if let Some(v) = chosen {
                actions.push(Action::Set(self.target, s.slot(), v));
            }
        }

        let mut inspected_opt = self.inspect_opt.borrow().get(&s.key).cloned()
            .filter(|opt| drill.iter().any(|d| d.option == *opt))
            .or_else(|| cur.and_then(|v| s.label_for(v)).filter(|lbl| drill.iter().any(|d| d.option == *lbl)).map(str::to_string))
            .unwrap_or_else(|| drill[0].option.clone());
        let fam_title = drill[0].family_title.clone();

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show_inside(ui, |ui| {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Parameters:").strong());
                    let mut picked_opt = inspected_opt.clone();
                    egui::ComboBox::from_id_salt(("inline_drill_opt", s.key.as_str(), self.target))
                        .width(120.0)
                        .selected_text(inspected_opt.as_str())
                        .show_ui(ui, |ui| {
                            for d in &drill {
                                let lbl = if d.edited > 0 {
                                    format!("{} ({} edited)", d.option, d.edited)
                                } else {
                                    d.option.clone()
                                };
                                ui.selectable_value(&mut picked_opt, d.option.clone(), lbl);
                            }
                        });
                    if picked_opt != inspected_opt {
                        inspected_opt = picked_opt.clone();
                        self.inspect_opt.borrow_mut().insert(s.key.clone(), picked_opt);
                    }
                    if ui.small_button("Expand ⤢").on_hover_text("Open all parameters in the main list with full help text").clicked() {
                        *self.open_drill.borrow_mut() = Some((s.key.clone(), s.name.clone(), inspected_opt.clone()));
                    }
                    if ui.small_button("Compare all").on_hover_text(format!("Compare all columns side by side in {fam_title}")).clicked() {
                        *self.open_table.borrow_mut() = Some(fam_title);
                    }
                });
                ui.add_space(4.0);

                let sub_rows = self.option_page_rows(group_rows, s, &inspected_opt);
                let sub_lines = self.option_page_lines(&sub_rows);
                egui::ScrollArea::vertical()
                    .id_salt(("detail_params", s.key.as_str(), inspected_opt.as_str()))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if sub_rows.is_empty() {
                            ui.label(RichText::new("No parameters stored for this option.").small().color(tone::weak(ui.visuals())));
                        } else {
                            self.inline_param_lines(ui, doc, &s.key, &inspected_opt, &sub_rows, &sub_lines, editable, actions);
                        }
                        if self.expert_tech_details() || self.expert_record_pages() || self.show_raw || cur.is_some_and(|v| (changed && s.acceptance(v).is_some()) || self.other_system_words(s, v, self.target).is_some()) {
                            ui.add_space(8.0);
                            ui.separator();
                            self.detail_expert_footer_ui(ui, doc, linked, cur, changed, false, actions);
                        }
                    });
            });
    }

    fn inline_param_row(
        &self,
        ui: &mut egui::Ui,
        doc: &Doc,
        row: &[Setting],
        label_w: f32,
        editable: bool,
        actions: &mut Vec<Action>,
    ) {
        let p = &row[0];
        let edited = row.iter().any(|l| self.changed(l));
        let orig_val = doc.original_value(self.target, p.slot());
        let mut lbl = RichText::new(self.setting_title(p));
        if edited {
            lbl = lbl.strong().color(tone::edit(ui.visuals()));
        }
        let mut hover_parts: Vec<String> = vec![p.name.clone()];
        if !p.help.is_empty() {
            hover_parts.push(p.help.clone());
        }
        if edited {
            hover_parts.push(format!("Original: {}", Self::describe(p, orig_val)));
        }
        if let Some((why, _)) = self.locked_why(p, self.target) {
            hover_parts.push(why);
        }
        ui.allocate_ui_with_layout(
            egui::vec2(label_w, ui.spacing().interact_size.y),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_width(label_w);
                ui.add(egui::Label::new(lbl).wrap()).on_hover_text(hover_parts.join("\n\n"));
            },
        );
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            self.compact_editor_width(ui, self.target, p, editable, 120.0, actions);
            if edited {
                ui.add_enabled_ui(editable, |ui| {
                    if ui.small_button("↺")
                        .on_hover_text(format!("Revert to {}", Self::describe(p, orig_val)))
                        .on_disabled_hover_text("View only: this file cannot be edited.")
                        .clicked()
                    {
                        actions.extend(self.revert_actions(row, self.target));
                    }
                });
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn inline_param_lines(
        &self,
        ui: &mut egui::Ui,
        doc: &Doc,
        owner_key: &str,
        option: &str,
        sub_rows: &[Vec<Setting>],
        sub_lines: &[Line],
        editable: bool,
        actions: &mut Vec<Action>,
    ) {
        let mut grid_seq = 0usize;
        let flush_grid = |ui: &mut egui::Ui, rows_buf: &mut Vec<usize>, seq: &mut usize, actions: &mut Vec<Action>| {
            if rows_buf.is_empty() {
                return;
            }
            let has_choice = rows_buf.iter().any(|&idx| {
                let p = &sub_rows[idx][0];
                self.edit_range(p).is_none() && p.values.len() >= 2
            });
            let has_edited = rows_buf.iter().any(|&idx| sub_rows[idx].iter().any(|l| self.changed(l)));
            let ctrl_w = (if has_choice { 132.0 } else { 104.0 }) + if has_edited { 28.0 } else { 0.0 };
            let label_w = (ui.available_width() - ctrl_w - 14.0).max(110.0);
            let id = ("inline_grid", owner_key, option, *seq);
            *seq += 1;
            egui::Grid::new(id).num_columns(2).striped(true).spacing([8.0, 4.0]).show(ui, |ui| {
                for &idx in rows_buf.iter() {
                    self.inline_param_row(ui, doc, &sub_rows[idx], label_w, editable, actions);
                    ui.end_row();
                }
            });
            rows_buf.clear();
        };

        let mut i = 0usize;
        let mut flat_buf: Vec<usize> = Vec::new();
        while i < sub_lines.len() {
            match &sub_lines[i] {
                Line::Row { index, depth: 0 } => {
                    flat_buf.push(*index);
                    i += 1;
                }
                Line::Heading { label, depth: 0, .. } => {
                    flush_grid(ui, &mut flat_buf, &mut grid_seq, actions);
                    let mut end = i + 1;
                    while end < sub_lines.len() {
                        match &sub_lines[end] {
                            Line::Heading { depth: 0, .. } | Line::Row { depth: 0, .. } | Line::Screen { depth: 0, .. } | Line::More | Line::Mode(_) => break,
                            _ => end += 1,
                        }
                    }
                    let slice = &sub_lines[(i + 1)..end];
                    let total = slice.iter().filter(|l| matches!(l, Line::Row { .. })).count();
                    let edited_cnt = slice.iter().filter(|l| matches!(l, Line::Row { index, .. } if sub_rows[*index].iter().any(|x| self.changed(x)))).count();
                    if total > 0 {
                        let head_text = if edited_cnt > 0 {
                            RichText::new(format!("{label} ({edited_cnt} edited)")).strong().color(tone::edit(ui.visuals()))
                        } else {
                            RichText::new(format!("{label} ({total})")).strong()
                        };
                        egui::CollapsingHeader::new(head_text)
                            .id_salt(("inline_head", owner_key, option, label.as_str(), i))
                            .default_open(edited_cnt > 0)
                            .show(ui, |ui| {
                                let mut sub_buf: Vec<usize> = Vec::new();
                                for l in slice {
                                    match l {
                                        Line::Heading { label: sub_lbl, .. } => {
                                            flush_grid(ui, &mut sub_buf, &mut grid_seq, actions);
                                            ui.label(RichText::new(sub_lbl).small().strong().color(tone::weak(ui.visuals())));
                                        }
                                        Line::Row { index, .. } => sub_buf.push(*index),
                                        _ => {}
                                    }
                                }
                                flush_grid(ui, &mut sub_buf, &mut grid_seq, actions);
                            });
                    }
                    i = end;
                }
                Line::Row { index, .. } => {
                    flat_buf.push(*index);
                    i += 1;
                }
                _ => i += 1,
            }
        }
        flush_grid(ui, &mut flat_buf, &mut grid_seq, actions);
    }

    /// The selected setting: where it is, its options (listed like the camera's picker),
    /// and the original / compare values. `linked` holds every record that stores this
    /// setting; the first one drives the display and the others follow it.
    pub(crate) fn detail_panel(&self, ui: &mut egui::Ui, tab: &str, group: &str, linked: &[Setting], editable: bool, actions: &mut Vec<Action>) {
        let s = &linked[0];
        self.detail_heading_ui(ui, tab, group, s, false);
        ui.horizontal_wrapped(|ui| {
            if !s.modes.is_empty() {
                ui.label(RichText::new(format!("Applies in: {}", s.modes)).small().color(tone::note(ui.visuals()))).on_hover_text(self.modes_hover());
            }
            // where the camera greys it whatever the file holds (`grey_in`)
            if let Some(words) = self.grey_in_words(s) {
                ui.label(RichText::new(words).small().color(tone::note(ui.visuals())));
            }
            if s.in_sets {
                ui.label(RichText::new("Kept in the memories too").small().color(tone::weak(ui.visuals()))).on_hover_text(self.memories_hover());
            } else if self.expert_tech_details() && s.area == "global" {
                ui.label(RichText::new("Live settings only").small().color(tone::weak(ui.visuals()))).on_hover_text("The memories don't keep it");
            }
            if self.expert_tech_details() {
                ui.label(RichText::new(format!("record 0x{:04x}", s.id)).small().color(tone::weak(ui.visuals())));
            }
            if self.expert_tech_details() && s.disputed {
                ui.label(RichText::new(DISPUTED).small().color(tone::caution(ui.visuals())))
                    .on_hover_text("The proofs of this setting disagree: what the editor shows is not counted as proved");
            } else if self.shows_proof() {
                match (&s.proved, s.unproved_in(self.target)) {
                    (_, Some(u)) => {
                        ui.label(RichText::new(s.proof_badge_in(self.target).0).small().color(tone::note(ui.visuals()))).on_hover_text(&u.why);
                    }
                    (Some(_), None) => {
                        ui.label(RichText::new(s.proof_badge().0).small().color(tone::ok(ui.visuals())))
                            .on_hover_text(proved_hover(s));
                    }
                    (None, None) => match &s.unproved_reason {
                        Some(u) => {
                            ui.label(RichText::new(s.proof_badge().0).small().color(tone::note(ui.visuals()))).on_hover_text(&u.why);
                        }
                        None => {
                            ui.label(RichText::new(s.proof_badge().0).small().color(tone::weak(ui.visuals())))
                                .on_hover_text("The meaning comes from the mapping work but has not been checked by choosing each option in the camera's own menu");
                        }
                    },
                }
            } else if s.not_on_camera() {
                // with the proof line off, the one plain fact it carries
                ui.label(RichText::new("Not on this camera's menu").small().color(tone::weak(ui.visuals())));
            }
        });
        // the values its menus never offer, and a factory value the camera writes itself, one line per reason
        self.not_offered_ui(ui, s);
        if !s.display_rule.is_empty() {
            ui.label(RichText::new(format!("Shown differently on the camera: {}", s.display_rule)).small().color(tone::weak(ui.visuals())));
        }
        let Some(doc) = &self.doc else {
            ui.label("Open a settings file to see and edit this value.");
            return;
        };
        let cur = doc.value(self.target, s.slot());
        let orig = doc.original_value(self.target, s.slot());
        let changed = cur != orig;
        ui.add_space(8.0);

        self.detail_grey_notices_ui(ui, s, editable, true, actions);
        let foreign = self.foreign_model(&doc.edited);
        let locked = linked.iter().find_map(|l| self.locked_why(l, self.target));
        self.detail_access_notices_ui(ui, linked, editable, foreign.as_deref(), locked.as_ref(), true, actions);
        self.unnamed_line(ui, s, cur);

        if let Some(rule) = &s.text {
            let rec = doc.edited.sections.get(self.target).and_then(|sec| sec.get(s.id));
            let cur_text = rec.and_then(|r| r.text()).unwrap_or_default();
            let editable_text = editable && rec.is_some() && linked.iter().all(|l| self.shape_ok(l)) && locked.is_none();
            // what is typed belongs to this file as opened and to the text it held: another file, an undo, a revert
            // or an edit from the page starts the field afresh, so it never applies text typed over something else
            let id = egui::Id::new(("text", s.key.as_str(), self.target, doc.opened, cur_text.as_str()));
            let mut buf = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| cur_text.clone());
            ui.add_enabled_ui(editable_text, |ui| {
                let resp = named(ui.add(egui::TextEdit::singleline(&mut buf).desired_width(160.0).char_limit(rule.max_len)), &s.name);
                if rule.uppercase {
                    buf = buf.to_uppercase();
                }
                match rule.check(&buf) {
                    Ok(()) if buf != cur_text => {
                        if resp.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            actions.push(Action::SetText(self.target, s.id, buf.clone()));
                        } else {
                            ui.label(RichText::new("press Enter to apply").small().color(tone::weak(ui.visuals())));
                        }
                    }
                    Ok(()) => {}
                    Err(e) => {
                        ui.label(RichText::new(e).small().color(tone::bad(ui.visuals())));
                    }
                }
            });
            ui.data_mut(|d| d.insert_temp(id, buf));
            let orig_text = doc.original.sections.get(self.target).and_then(|sec| sec.get(s.id)).and_then(|r| r.text()).unwrap_or_default();
            ui.add_space(8.0);
            egui::Grid::new("text_info").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                ui.label(RichText::new("Original").color(tone::weak(ui.visuals())));
                ui.label(&orig_text);
                ui.end_row();
                if let Some(c) = self.compare.as_ref().and_then(|d| d.edited.sections.get(self.target)?.get(s.id)?.text()) {
                    ui.label(RichText::new("Compare file").color(tone::weak(ui.visuals())));
                    ui.label(RichText::new(c).color(Src::B.tone(ui.visuals())));
                    ui.end_row();
                }
            });
            if cur_text != orig_text && ui.add_enabled(editable, egui::Button::new(format!("Revert to {orig_text}"))).on_disabled_hover_text("View only: this file cannot be edited, so nothing is reverted.").clicked() {
                actions.push(Action::Revert(self.target, (s.id, None)));
                ui.data_mut(|d| d.remove::<String>(id));
            }
        } else {
            let mut chosen = cur;
            let can_edit = editable && s.scalar && cur.is_some() && linked.iter().all(|l| self.shape_ok(l)) && locked.is_none();
            if let (Some((lo, hi)), Some(mut v)) = (self.edit_range(s), cur) {
                // numeric setting with a known range: only values the camera can produce
                let step = s.step.unwrap_or(1).max(1);
                ui.add_enabled_ui(can_edit, |ui| {
                    ui.horizontal(|ui| {
                        if named(ui.add_enabled(v.saturating_sub(step) >= lo, egui::Button::new(" − ")), &format!("{}: one step down", s.name)).clicked() {
                            v = v.saturating_sub(step);
                        }
                        named(ui.add(number_box(s, &mut v, lo, hi, step)), &s.name);
                        if named(ui.add_enabled(v.saturating_add(step) <= hi, egui::Button::new(" + ")), &format!("{}: one step up", s.name)).clicked() {
                            v = v.saturating_add(step);
                        }
                    });
                });
                ui.label(RichText::new(range_words(s, lo, hi, step)).small().color(tone::weak(ui.visuals())));
                chosen = Some(snap_to_step(v, lo, hi, step));
            } else if s.values.len() >= 2 {
                let hidden = s.hidden_unproved(self.allow_unobserved);
                if hidden > 0 && self.expert_tech_details() {
                    ui.label(RichText::new(hidden_words(hidden)).small().color(tone::weak(ui.visuals())));
                }
                if let Some((v, _)) = self.option_choice_ui(ui, self.target, s, (cur, orig), can_edit, foreign.is_some()) {
                    chosen = Some(v);
                }
                self.sub_choice_ui(ui, s, cur, editable, actions);
            } else {
                ui.label(RichText::new(Self::describe(s, cur)).strong());
                ui.label(RichText::new("Can't be changed here: only one value is known.").small().color(tone::weak(ui.visuals())));
            }
            // its other records follow it (`apply`)
            if chosen != cur {
                if let Some(v) = chosen {
                    actions.push(Action::Set(self.target, s.slot(), v));
                }
            }
            ui.add_space(8.0);
            egui::Grid::new("value_info").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                if changed {
                    ui.label(RichText::new("Original").color(tone::weak(ui.visuals())));
                    ui.label(Self::describe(s, orig));
                    ui.end_row();
                }
            });
            // a fraction tile's part goes back with its other part (`revert_actions`)
            if changed && ui.add_enabled(editable, egui::Button::new(format!("Revert to {}", Self::describe(s, orig)))).on_disabled_hover_text("View only: this file cannot be edited, so nothing is reverted.").clicked() {
                actions.extend(self.revert_actions(std::slice::from_ref(s), self.target));
            }
            // where the plain Revert does not serve: a value a Save As kept put back to what the camera wrote, a copy put
            // back in step with its setting (`put_back_choice`), its hover saying which (`put_back_hover`)
            if let Some((words, fix)) = self.put_back_choice(linked, self.target) {
                let hover = Self::put_back_hover(&words);
                if ui.add_enabled(editable, egui::Button::new(words)).on_hover_text(hover).on_disabled_hover_text("View only: this file cannot be edited, so nothing is changed.").clicked() {
                    actions.extend(fix);
                }
            }
        }

        ui.add_space(12.0);
        self.detail_expert_footer_ui(ui, doc, linked, cur, changed, true, actions);
    }

    /// A setting's named values as the detail panel lists them, like the camera's picker: each option with how it was
    /// proved (a value no proof on the camera established in italics, one the camera refuses in the caution colour,
    /// each saying so on hover with the option's help), the value held now marked (in the edit colour when it is an
    /// edit) and "↑ original" beside the one it was; as the camera nests them when the definition's option tree fits
    /// (the main options, and under the one the value belongs to, its choices). Values no proof established are listed
    /// only when the person asks for them (`allow_unobserved`), or when held now. The option clicked, if any, with whether
    /// it is final: false for a main option with choices of its own, whose choices it then shows. The detail panel
    /// and Compare's picker (`compare_picker`) both draw it, for set `section`, so a value is chosen the same way in each.
    pub(crate) fn option_choice_ui(&self, ui: &mut egui::Ui, section: usize, s: &Setting, (cur, orig): (Option<i64>, Option<i64>), can_edit: bool, weak: bool) -> Option<(i64, bool)> {
        let changed = cur != orig;
        let mut pick: Option<(i64, bool)> = None;
        // the options that open a choice of their own on the camera (`menu_rows::sub_choices`), marked "›"
        // (when in camera layout, family sub-choices drill down via `drill_pages` just like page-based families)
        let drill = if self.mode == Mode::Edit && self.camera_layout() { self.drill_pages(s) } else { Vec::new() };
        let beside: Vec<(Setting, String)> = if self.camera_layout() {
            self.beside(s).into_iter().filter(|(x, _)| !self.is_family(x)).collect()
        } else {
            self.beside(s)
        };
        let opens = |label: &str| -> Vec<&str> { beside.iter().filter(|(_, o)| o == label).map(|(x, _)| x.name.as_str()).collect() };
        // the options that open a whole page of rows (`menu_rows::pages`), marked "›" too, with a link to the page when
        // chosen or under the pointer (non-family pages in Edit; family pages use `drill_pages`)
        let pages = if self.mode == Mode::Edit && drill.is_empty() { self.option_pages(s) } else { Vec::new() };
        // one option: its label (and code), how it was seen, its help on hover, "original" beside it; true on a click
        let option_line = |ui: &mut egui::Ui, v: i64, label: &str| -> bool {
            // a value the menus never offer is listed only while the file holds it, and says why
            let never = s.never_offered(v);
            let seen = s.established(v) && never.is_none();
            let refused = s.refused.contains(&v);
            let subs = opens(label);
            let dp = drill.iter().find(|d| d.option == label);
            let page = menu_rows::page_for(&pages, label);
            let shown = if subs.is_empty() && page.is_none() { label.to_string() } else { format!("{label}  ›") };
            let mut text = RichText::new(if self.show_raw { format!("{shown}  [{v}]") } else { shown });
            if Some(v) == cur {
                text = text.strong().color(if changed { tone::edit(ui.visuals()) } else { ui.visuals().selection.stroke.color });
            } else if refused {
                text = text.color(tone::caution(ui.visuals()));
            } else if !seen {
                text = text.color(tone::weak(ui.visuals())).italics();
            }
            if weak { text = text.weak(); }
            // the option's help, and whose words it is, value by value (`option_help_from_file`)
            let whose = |h: &str| format!("{h}\n\n{}", self.help_hover(s.option_help_from_file.contains(&v), &self.schema.help_src));
            let unseen = match never {
                Some(n) => format!("The camera's menus never offer this value: {}", n.why),
                None => UNPROVED_HOVER.to_string(),
            };
            let hover = match (s.option_help(v), seen) {
                (Some(h), true) => whose(h),
                (Some(h), false) => format!("{}\n\n{unseen}", whose(h)),
                (None, true) => String::new(),
                (None, false) => unseen,
            };
            let hover = if !refused { hover } else if hover.is_empty() { REFUSED_HOVER.to_string() } else { format!("{hover}\n\n{REFUSED_HOVER}") };
            // an option not chosen says what choosing it opens beside it, as Right does on the camera
            let hover = match (subs.is_empty() || Some(v) == cur, hover.is_empty()) {
                (true, _) => hover,
                (false, true) => format!("Has a choice of its own: {}", subs.join(", ")),
                (false, false) => format!("{hover}\n\nHas a choice of its own: {}", subs.join(", ")),
            };
            let hover = match dp {
                Some(d) => format!("{}Click option to select it; click › to edit {} parameters ({} settings) without changing the active selection.",
                    if hover.is_empty() { String::new() } else { format!("{hover}\n\n") }, d.option, d.count),
                None => match page.filter(|_| Some(v) != cur) {
                    Some(p) => format!("{}Opens a page of {} settings on the camera (Right on it).", if hover.is_empty() { String::new() } else { format!("{hover}\n\n") }, p.count),
                    None => hover,
                },
            };
            let (resp, drill_clicked) = if let Some(d) = dp {
                let mut clicked = false;
                let r = ui.horizontal(|ui| {
                    let resp = ui.add_enabled(can_edit, egui::SelectableLabel::new(Some(v) == cur, text)).on_hover_text(&hover);
                    if changed && Some(v) == orig {
                        ui.label(RichText::new("   ↑ original").small().color(tone::note(ui.visuals())));
                    }
                    let btn_lbl = if d.edited > 0 { format!("› ({})", d.edited) } else { "›".to_string() };
                    let tip = format!("Edit {} parameters ({} settings) without changing the active selection", d.option, d.count);
                    if ui.small_button(btn_lbl).on_hover_text(tip).clicked() {
                        clicked = true;
                    }
                    resp
                }).inner;
                (r, clicked)
            } else {
                let resp = ui.add_enabled(can_edit, egui::SelectableLabel::new(Some(v) == cur, text)).on_hover_text(hover);
                if changed && Some(v) == orig {
                    ui.label(RichText::new("   ↑ original").small().color(tone::note(ui.visuals())));
                }
                (resp, false)
            };
            if drill_clicked {
                *self.open_drill.borrow_mut() = Some((s.key.clone(), s.name.clone(), label.to_string()));
            }
            // the link to the page the option opens: under it while it is chosen or under the pointer (non-family pages)
            if let Some(p) = page {
                let id = ui.id().with(("page_link", &s.key, v));
                let was = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
                let mut near = resp.hovered();
                if Some(v) == cur || was {
                    let words = Self::page_link_words(&p.option, self.camera_layout());
                    let link = ui.indent(("page_link", v), |ui| ui.link(RichText::new(words).small())).inner
                        .on_hover_text(format!("The {} settings the camera lists on the page {} opens", p.count, p.option));
                    near |= link.hovered() || ui.rect_contains_pointer(resp.rect.union(link.rect).expand(4.0));
                    if link.clicked() {
                        *self.open_page.borrow_mut() = Some(p.key.clone());
                    }
                }
                ui.ctx().data_mut(|d| d.insert_temp(id, near));
            }
            resp.clicked()
        };
        let sys = self.system_in(section);
        let shown = |v: i64| Some(v) == cur || (s.offerable(v) && (s.established(v) || self.allow_unobserved) && s.other_system(v, sys.as_deref()).is_none());
        let offered_total = s.values.iter().filter(|(v, _)| shown(*v)).count();
        let opt_query = if offered_total > 20 {
            let filter_id = egui::Id::new(("detail_opt_filter", s.key.as_str()));
            let mut filt = ui.ctx().data_mut(|d| d.get_temp::<String>(filter_id).unwrap_or_default());
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut filt).hint_text("Filter options…").desired_width(180.0));
                if !filt.is_empty() && ui.small_button("×").on_hover_text("Clear option filter").clicked() {
                    filt.clear();
                }
            });
            ui.ctx().data_mut(|d| d.insert_temp(filter_id, filt.clone()));
            filt.trim().to_ascii_lowercase()
        } else {
            String::new()
        };
        let matches_opt = |v: i64, lab: &str| opt_query.is_empty() || Some(v) == cur || lab.to_ascii_lowercase().contains(&opt_query);
        if let Some(tree) = s.option_tree() {
            // as the camera lays them out: the main options, and under the one the value belongs to, its choices
            let offered: Vec<i64> = s.values.iter().map(|(v, _)| *v).filter(|&v| shown(v)).collect();
            for node in tree {
                if let Some(v) = node.value {
                    let lab = s.label_for(v).unwrap_or(&node.label);
                    if shown(v) && matches_opt(v, lab) && option_line(ui, v, lab) {
                        pick = Some((v, true));
                    }
                    continue;
                }
                let subs: Vec<&(i64, String)> = node.options.iter().filter(|(v, _)| shown(*v)).collect();
                if subs.is_empty() {
                    continue;
                }
                let here = cur.is_some_and(|c| node.holds(c));
                let node_match = opt_query.is_empty() || here || node.label.to_ascii_lowercase().contains(&opt_query)
                    || subs.iter().any(|(v, l)| matches_opt(*v, l));
                if !node_match {
                    continue;
                }
                let mut text = RichText::new(&node.label);
                if here {
                    text = text.strong().color(if changed { tone::edit(ui.visuals()) } else { ui.visuals().selection.stroke.color });
                }
                if weak { text = text.weak(); }
                let hover = if here { String::new() } else {
                    format!("Has a choice of its own: {}", subs.iter().map(|(_, l)| l.as_str()).collect::<Vec<_>>().join(", "))
                };
                let resp = ui.add_enabled(can_edit, egui::SelectableLabel::new(here, text)).on_hover_text(hover);
                if let Some(o) = orig.filter(|&o| changed && !here && node.holds(o)) {
                    let was = node.options.iter().find(|(v, _)| *v == o).map_or(String::new(), |(_, l)| format!(": {l}"));
                    ui.label(RichText::new(format!("   ↑ original{was}")).small().color(tone::note(ui.visuals())));
                }
                if resp.clicked() {
                    pick = node.pick(cur, &offered).map(|v| (v, false));
                }
                if here {
                    ui.indent(("option_tree", &node.label), |ui| {
                        for (v, label) in &subs {
                            if matches_opt(*v, label) && option_line(ui, *v, label) {
                                pick = Some((*v, true));
                            }
                        }
                    });
                }
            }
        } else {
            for (v, label) in &s.values {
                if shown(*v) && matches_opt(*v, label) && option_line(ui, *v, label) {
                    pick = Some((*v, true));
                }
            }
        }
        if !drill.is_empty() {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if let Some(d) = cur.and_then(|v| s.label_for(v)).and_then(|cur_lbl| drill.iter().find(|d| d.option == cur_lbl)) {
                    let words = format!("Edit {} parameters ›", d.option);
                    if ui.small_button(words).on_hover_text(format!("Open {} ({} settings)", d.option, d.count)).clicked() {
                        *self.open_drill.borrow_mut() = Some((s.key.clone(), s.name.clone(), d.option.clone()));
                    }
                }
                if ui.small_button("Compare all in table").on_hover_text(format!("Compare all columns side by side in {}", drill[0].family_title)).clicked() {
                    *self.open_table.borrow_mut() = Some(drill[0].family_title.clone());
                }
            });
        }
        pick
    }

    /// The words of the link to the page an option opens: "Open the PP1 page" as on the camera; in the flat list, where
    /// the page is no group, its settings in their table.
    pub(crate) fn page_link_words(option: &str, camera: bool) -> String {
        if camera { format!("Open the {option} page") } else { format!("Open the {option} settings") }
    }

    /// The settings shown beside `s`'s options in the detail panel (`menu_rows::sub_choices`), with their option, from
    /// its camera group in the set being edited, and of a row a camera menu laid out (`shown_in`) as that menu lays
    /// them out (`beside_in`); none unless `s` is its row's own setting.
    pub(crate) fn beside(&self, s: &Setting) -> Vec<(Setting, String)> {
        self.beside_in(self.target, s.shown_in.as_deref(), s)
    }

    /// The settings of `s`'s camera group in the set being edited, as the camera menu that laid `s` out lists them
    /// (`settings_in_menu`), or as before menus: where the detail panel finds the records of a choice shown beside an
    /// option.
    fn camera_group_of(&self, s: &Setting) -> Vec<Setting> {
        let tab = self.layout_tab(s).to_string();
        let among: Vec<Setting> = match s.shown_in.as_deref().filter(|m| self.menu_named(m).is_some()) {
            Some(m) => self.settings_in_menu(self.target, m, Some(&tab)),
            None => self.settings_in(self.target, Some(&tab)).cloned().collect(),
        };
        among.into_iter().filter(|o| menu_rows::camera_group(o) == menu_rows::camera_group(s)).collect()
    }

    /// Under a setting's options in the detail panel: which of its options have a choice of their own on the camera,
    /// and every choice of the option chosen now (Drive Mode on Continuous Shooting: the continuous shooting speed;
    /// a look's parameters), in the order the definition lists them, each changed with the same control and rules as
    /// on a row, with its own Revert. As on the camera these are no rows of the middle panel (`menu_rows::lay_out`),
    /// so a sub-choice opened from elsewhere (`sub_focus`) is shown too, marked, whatever its option, and scrolled
    /// to. From the definition's `under_option` places; nothing when it has none for this setting, nor for an option
    /// whose choices the option tree shows already.
    fn sub_choice_ui(&self, ui: &mut egui::Ui, s: &Setting, cur: Option<i64>, editable: bool, actions: &mut Vec<Action>) {
        let mut subs = self.beside(s);
        if self.camera_layout() {
            // Family sub-choices use the unified drill-down sub-page in camera layout instead of stacked inline boxes.
            subs.retain(|(x, _)| !self.is_family(x));
        }
        if subs.is_empty() {
            return;
        }
        let Some(doc) = &self.doc else { return };
        let group = self.camera_group_of(s);
        let mut options: Vec<&str> = subs.iter().map(|(_, o)| o.as_str()).collect();
        options.dedup();
        ui.add_space(6.0);
        if self.expert_tech_details() {
            ui.label(RichText::new(format!("These options have a choice of their own on the camera: {}", options.join(", "))).small().color(tone::weak(ui.visuals())));
        }
        let now = cur.and_then(|v| s.label_for(v));
        let row_too = !self.camera_layout();
        // the chosen option's, and any other edited or opened from elsewhere, so an edit is never out of sight
        for (sub, option) in subs.iter().filter(|(x, o)| Some(o.as_str()) == now || self.changed(x) || self.sub_focus.as_ref() == Some(&x.key)) {
            // every record of that setting, as its own row has them
            let linked: Vec<Setting> = group.iter().filter(|o| o.links_with(sub)).cloned().collect();
            let (sv, so) = (doc.value(self.target, sub.slot()), doc.original_value(self.target, sub.slot()));
            let focused = self.sub_focus.as_ref() == Some(&sub.key);
            let mut frame = egui::Frame::new().fill(tone::boxed(ui.visuals())).inner_margin(8.0).corner_radius(4.0);
            if focused {
                frame = frame.stroke(egui::Stroke::new(1.5_f32, ui.visuals().selection.stroke.color));
            }
            let r = frame.show(ui, |ui| {
                let mut title = RichText::new(format!("For {option}: {}", sub.name)).strong();
                if sv != so {
                    title = title.color(tone::edit(ui.visuals()));
                }
                let hover = match (Some(option.as_str()) == now, row_too) {
                    (false, _) => format!("The camera shows this choice beside {option} when {option} is chosen; it is shown here as it is edited or was opened."),
                    (true, true) => "The choice the camera shows beside this option. It is also a row of its own in this group.".to_string(),
                    (true, false) => "The choice the camera shows beside this option (Right opens it on the camera).".to_string(),
                };
                ui.label(title).on_hover_text(hover);
                // its records move together, as on its own row (`apply`)
                ui.horizontal(|ui| self.compact_editor(ui, sub, editable && linked.iter().all(|l| self.shape_ok(l)), actions));
                if sv != so {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("was {}", Self::describe(sub, so))).small().color(tone::weak(ui.visuals())));
                        if ui.small_button("Revert").clicked() {
                            actions.extend(self.revert_actions(std::slice::from_ref(sub), self.target));
                        }
                    });
                }
            });
            if focused && self.sub_scroll.take() {
                r.response.scroll_to_me(Some(egui::Align::Center));
            }
            ui.add_space(4.0);
        }
    }
}

/// What a row of a view of one menu shows of the greys the file does not decide alone (`App::grey`): whether it is
/// dimmed, and the words beside it ("grey in S&Q"). Never hidden, never view only.
pub(crate) struct Grey {
    pub(crate) dim: bool,
    pub(crate) note: Option<String>,
}

/// A line of the detail panel about a grey (`App::grey_lines`): its words; the Activate it offers (the record, the value
/// that lifts the grey, the record's name and that value's label); why it offers none where its modes are none of the
/// view's (`muted`: Activate would change nothing there); and, for a rule that needs a device on the HDMI socket, the
/// words that say the cable is the owner's.
pub(crate) struct GreyLine {
    pub(crate) text: String,
    pub(crate) activate: Option<(usize, u16, i64, String, String)>,
    pub(crate) muted: Option<String>,
    pub(crate) cable: Option<String>,
}

/// "S&Q", "S&Q and Time-lapse", "Stills, Movie and S&Q".
fn modes_words(list: &[String]) -> String {
    match list {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

impl App {
    /// The shooting modes the definition names (`camera.live_mode`, `memory_sets.modes`).
    fn known_modes(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let names = self.schema.camera.live_mode.iter().flat_map(|l| l.modes.values().cloned())
            .chain(self.schema.camera.memory_sets.iter().flat_map(|m| m.modes.keys().cloned()));
        for n in names {
            if !out.contains(&n) {
                out.push(n);
            }
        }
        out
    }

    /// The shooting modes a view of menu `menu` for set `target` stands for: the set's own mode (`set_mode`: the live
    /// settings' by `camera.live_mode`, a memory's by `memory_sets.modes`) where it is one of the menu's, else every mode
    /// of the menu; with no menu, the set's mode where known, else every mode the definition names.
    pub(crate) fn view_modes(&self, target: usize, menu: Option<&str>) -> Vec<String> {
        let mode = self.set_mode(target);
        match menu.and_then(|m| self.menu_named(m)) {
            Some(m) => match mode.filter(|f| m.modes.contains(f)) {
                Some(f) => vec![f],
                None => m.modes.clone(),
            },
            None => mode.map_or_else(|| self.known_modes(), |f| vec![f]),
        }
    }

    /// `list` where the definition names every mode in it; None for a mode it does not name, so that grey is drawn
    /// as usual and said nowhere.
    fn named_modes(&self, list: &[String]) -> Option<Vec<String>> {
        let known = self.known_modes();
        list.iter().all(|m| known.contains(m)).then(|| list.to_vec())
    }

    /// The modes `s` is grey in whatever the file holds (`grey_in`), where it names any and the definition names them all.
    fn grey_in_modes(&self, s: &Setting) -> Option<Vec<String>> {
        self.named_modes(&s.grey_in).filter(|l| !l.is_empty())
    }

    /// The detail's words for `grey_in` ("The camera greys this out in S&Q and Time-lapse."), for every user.
    pub(crate) fn grey_in_words(&self, s: &Setting) -> Option<String> {
        self.grey_in_modes(s).map(|l| format!("The camera greys this out in {}.", modes_words(&l)))
    }

    /// Which section and record hold a grey blocker (`record`) when editing set `target`:
    /// `target` itself when present there (`in_sets` blockers); otherwise the camera's memory
    /// exposure mode (`exposure.memory_mode_key`, e.g. `set:0x0b8d`) when `record` is the live
    /// exposure mode (`exposure.mode_key`, e.g. `global:0x10b6`) and values share numbering;
    /// otherwise section `0` when the blocker is live-only (`in_sets: false`).
    pub(crate) fn blocker_target(&self, target: usize, record: u16) -> (usize, u16) {
        let Some(doc) = &self.doc else { return (target, record) };
        if target == 0 || doc.value(target, (record, None)).is_some() {
            return (target, record);
        }
        if let Some(ex) = &self.schema.camera.exposure {
            let find = |k: &str| (!k.is_empty()).then(|| self.schema.settings.iter().find(|s| s.key == k)).flatten();
            if let (Some(live), Some(mem)) = (find(&ex.mode_key), find(&ex.memory_mode_key)) {
                if live.id == record && live.index.is_none() && mem.index.is_none() && mem.in_sets
                    && doc.value(target, (mem.id, None)).is_some()
                    && mem.values.iter().all(|(v, l)| live.label_for(*v) == Some(l.as_str()))
                {
                    return (target, mem.id);
                }
            }
        }
        if doc.value(0, (record, None)).is_some() {
            return (0, record);
        }
        (target, record)
    }

    /// `s`'s `inactive_when` where its rule holds in set `target` by the file, with the blocker's section, record id,
    /// and value there.
    pub(crate) fn inactive_when_holds<'a>(&self, s: &'a Setting, target: usize) -> Option<(&'a camset_editor::schema::InactiveRule, usize, u16, Option<i64>)> {
        let r = s.inactive_when.as_ref()?;
        let (sec, rec) = self.blocker_target(target, r.record);
        let v = self.doc.as_ref()?.value(sec, (rec, None));
        r.inactive(v).then_some((r, sec, rec, v))
    }

    /// `s`'s `inactive_if` where its rule holds in set `target` by the file (and the definition names its modes), with
    /// the blocker's section, record id, and value there.
    fn inactive_if_holds<'a>(&self, s: &'a Setting, target: usize) -> Option<(&'a camset_editor::schema::InactiveIf, usize, u16, Option<i64>)> {
        let r = s.inactive_if.as_ref()?;
        self.named_modes(&r.family)?;
        let (sec, rec) = self.blocker_target(target, r.rule.record);
        let v = self.doc.as_ref()?.value(sec, (rec, None));
        r.rule.inactive(v).then_some((r, sec, rec, v))
    }

    /// What a row of `s` shows in a view of menu `menu` for set `target` (`view_modes`) of the greys the camera keeps:
    /// `inactive_when` dimmed where its rule holds, as always; `grey_in` dimmed where it covers every mode the view stands
    /// for, "grey in S&Q" beside it where it covers some; `inactive_if` where its rule holds: with `family` dimmed where it
    /// covers every mode, the reason and "in S&Q" where it covers some, as usual where none; with `hdmi_device` never
    /// dimmed, "greyed with an HDMI device connected" (and its modes where they cover some). Never hidden, never view only.
    pub(crate) fn grey(&self, s: &Setting, target: usize, menu: Option<&str>) -> Grey {
        let view = self.view_modes(target, menu);
        let covered = |list: &[String]| -> Vec<String> { view.iter().filter(|m| list.contains(m)).cloned().collect() };
        let mut dim = self.inactive_when_holds(s, target).is_some();
        let mut notes: Vec<String> = Vec::new();
        if let Some(list) = self.grey_in_modes(s) {
            let c = covered(&list);
            if !c.is_empty() && c.len() == view.len() {
                dim = true;
            } else if !c.is_empty() {
                notes.push(format!("grey in {}", modes_words(&c)));
            }
        }
        if let Some((r, _sec, rec, v)) = self.inactive_if_holds(s, target) {
            let c = covered(&r.family);
            let all = r.family.is_empty() || (!c.is_empty() && c.len() == view.len());
            let some = !all && !c.is_empty();
            if r.hdmi_device {
                if all || some {
                    let modes = if some { format!(", in {}", modes_words(&c)) } else { String::new() };
                    notes.push(format!("greyed with an HDMI device connected{modes}"));
                }
            } else if all {
                dim = true;
            } else if some {
                notes.push(format!("greyed while {} = {}, in {}", r.rule.name, Self::describe_record(&self.schema, rec, v), modes_words(&c)));
            }
        }
        Grey { dim, note: (!notes.is_empty()).then(|| notes.join("; ")) }
    }

    /// The detail panel's lines about `s`'s greys in set `target` as menu `menu` shows it, for every user: `grey_in`'s
    /// modes (no Activate), and where `inactive_if`'s rule holds, when the camera greys it, with Activate where its modes
    /// meet the view's (`view_modes`; else why there is none: it would change nothing here), and for a device on the
    /// HDMI socket that the cable is the owner's.
    pub(crate) fn grey_lines(&self, s: &Setting, target: usize, menu: Option<&str>) -> Vec<GreyLine> {
        let mut out: Vec<GreyLine> = self.grey_in_words(s).into_iter().map(|text| GreyLine { text, activate: None, muted: None, cable: None }).collect();
        if let Some((r, sec, rec, v)) = self.inactive_if_holds(s, target) {
            let what = format!("{} = {}", r.rule.name, Self::describe_record(&self.schema, rec, v));
            let device = if r.hdmi_device { " and a device is connected to the HDMI socket" } else { "" };
            let only = if r.family.is_empty() { String::new() } else { format!(", in {} only", modes_words(&r.family)) };
            let view = self.view_modes(target, menu);
            let here = r.family.is_empty() || r.family.iter().any(|m| view.contains(m));
            out.push(GreyLine {
                text: format!("Greyed out on the camera while {what}{device}{only}."),
                activate: (here && !r.rule.unlock_label.is_empty()).then(|| (sec, rec, r.rule.unlock, r.rule.name.clone(), r.rule.unlock_label.clone())),
                muted: (!here).then(|| format!("Nothing to activate in this menu: the camera greys it in {} only.", modes_words(&r.family))),
                cable: r.hdmi_device.then(|| "Unplugging the HDMI device is yours to do: Activate changes the setting only.".to_string()),
            });
        }
        out
    }

    /// The switch Activate sets for `s` in set `target` as menu `menu` shows it, the window's and the page's alike:
    /// `inactive_when`'s where its rule holds, else `inactive_if`'s where its rule holds and its modes meet the view's
    /// (`grey_lines`): the section, record, its value, the record's name and that value's label. None where nothing here
    /// is greyed that a setting lifts.
    pub(crate) fn activate_rule(&self, s: &Setting, target: usize, menu: Option<&str>) -> Option<(usize, u16, i64, String, String)> {
        if let Some((r, sec, rec, _)) = self.inactive_when_holds(s, target) {
            return (!r.unlock_label.is_empty()).then(|| (sec, rec, r.unlock, r.name.clone(), r.unlock_label.clone()));
        }
        self.grey_lines(s, target, menu).into_iter().find_map(|l| l.activate)
    }
}

/// A family's table beside an option of a camera row, and an option that opens a page of its own.
#[cfg(test)]
mod family_tests {
    use super::*;
    use crate::test_support::sample_app;

    /// A family's settings (both page-based profiles and sub-choice looks) stay inside their hosting group
    /// in camera layout, drilling down cleanly from their picker row via `drill_pages`, `option_page_rows`,
    /// and `option_page_lines`; standalone `family: true` sidebar tables appear only in the flat list.
    #[test]
    fn a_family_table_keeps_the_settings_beside_an_option() {
        let (mut app, dir, user) = sample_app("family_beside", None);
        assert!(app.camera_layout());
        let fam = app.schema.camera.families.iter().find(|f| f.title == "Creative Looks").expect("the Creative Looks family").clone();
        let params: Vec<Setting> = app.settings_in(0, None).filter(|s| s.group.starts_with(&fam.prefix) && s.under_option.is_some()).cloned().collect();
        assert!(params.len() >= 100, "{} look parameters placed beside a look", params.len());
        let tab = params[0].tab.clone();
        let home = menu_rows::camera_group(&params[0]).to_string();          // the group of the row that offers them
        for (flat, expert) in [(false, false), (false, true), (true, false), (true, true)] {
            (app.prefs.flat_list, app.prefs.expert) = (flat, expert);
            let groups = app.tab_groups(&tab);
            let table = groups.iter().find(|(n, is_fam, _)| *is_fam && *n == fam.title);
            assert_eq!(table.is_some(), app.family_table(), "the table is the flat list's alone (flat list {flat}, Expert {expert})");
            assert_eq!(app.family_table(), flat);
            if let Some(t) = table {
                let keys: std::collections::HashSet<&str> = t.2[0].iter().map(|s| s.key.as_str()).collect();
                assert!(params.iter().all(|p| keys.contains(p.key.as_str())), "flat list {flat}: a look parameter left the table");
            }
            // each setting once across the tab's groups (both normal and Expert in camera layout), and in flat list
            // both in the family table and its definition group
            let mut seen: std::collections::HashMap<&str, Vec<(String, bool)>> = Default::default();
            for (name, is_fam, rows) in &groups {
                for s in rows.iter().flatten() {
                    seen.entry(s.key.as_str()).or_default().push((name.clone(), *is_fam));
                }
            }
            for (key, at) in &seen {
                let s = app.schema.settings.iter().find(|s| s.key == *key).unwrap();
                if at.len() > 1 {
                    let shown = app.shown_group_of(s);
                    assert!(app.family_table() && at.len() == 2 && at.iter().any(|(_, f)| *f)
                        && at.contains(&(shown, false)), "flat list {flat}, Expert {expert}: {} listed in {at:?}", s.name);
                }
            }
            assert_eq!(app.visible_count(Some(&tab)), app.visible_settings(Some(&tab)).len(), "the Menu counts each setting once");
            let want = if flat { fam.title.clone() } else { home.clone() };
            assert!(params.iter().all(|p| app.shown_group_of(p) == want), "flat list {flat}, Expert {expert}: not in {want}");
        }
        (app.prefs.flat_list, app.prefs.expert) = (false, false);
        let own = menu_rows::owner(app.settings_in(0, Some(&tab)), &params[0]).cloned().expect("the Creative Look row's own setting");
        let now = app.doc.as_ref().unwrap().value(0, own.slot()).and_then(|v| own.label_for(v)).expect("a named look in the sample").to_string();
        let color = app.tab_groups(&tab).into_iter().find(|(n, _, _)| *n == home).expect("the row's camera group").2;
        assert!(color.iter().any(|r| r.iter().any(|s| s.key == own.key)), "the row that offers them is one of the group's");
        assert!(params.iter().all(|p| color.iter().any(|r| r.iter().any(|s| s.key == p.key))), "the parameters belong to that group");
        // In camera layout, look parameters do not appear in the resting group lines and drill down uniformly via `drill_pages`.
        let resting: std::collections::HashSet<usize> = menu_rows::order(&app.view_lines(&color)).into_iter().collect();
        assert!(!resting.iter().any(|&i| color[i].iter().any(|s| params.iter().any(|p| p.key == s.key))), "no look param in resting lines");
        let drill = app.drill_pages(&own);
        assert!(drill.len() >= 10 && drill.iter().any(|d| d.option == now && d.count >= 7), "drill_pages covers every look: {drill:?}");
        let sub_rows = app.option_page_rows(&color, &own, &now);
        assert!(sub_rows.len() >= 7 && app.option_page_lines(&sub_rows).iter().all(|l| matches!(l, Line::Row { depth: 0, .. })));
        // Web row exposes `pages` with `drill: true` in camera layout and no redundant `subs` boxes; flat list keeps `subs` with `family: true`.
        let row = app.web_row(0, std::slice::from_ref(&own));
        assert!(row["subs"].is_null(), "no redundant stacked subs box for family look in camera layout");
        assert!(row["pages"].as_array().is_some_and(|p| p.iter().any(|x| x["drill"] == true && x["option"] == now.as_str())));
        (app.prefs.expert, app.prefs.flat_list) = (false, true);
        let in_flat = app.web_row(0, std::slice::from_ref(&own))["subs"]["rows"].as_array().expect("flat list subs").iter()
            .filter(|r| params.iter().any(|p| p.key == r["key"].as_str().unwrap()))
            .map(|r| r["family"].as_bool().unwrap_or(false)).collect::<Vec<_>>();
        assert!(!in_flat.is_empty() && in_flat.iter().all(|f| *f), "the flat list's table counts them, not the row");
        let _ = (std::fs::remove_dir_all(dir), std::fs::remove_dir_all(user));
    }

    /// Unified camera-style drill-down for Picture Profiles & Creative Looks:
    /// resting Color/Tone shows only the camera's flush rows (no inline PP1 tree, no empty More),
    /// both Expert and normal mode show only the camera's groups in Exposure/Color, and both
    /// `drill_pages` + `open_drill` + `go_to` land in `GroupSubView::OptionPage` / `FamilyTable`.
    #[test]
    fn an_option_opens_its_page() {
        let (mut app, dir, user) = sample_app("page", Some(crate::test_support::strip_menus));
        let Some(own) = app.settings_in(0, None).find(|s| !app.drill_pages(s).is_empty() && app.settings_in(0, None).any(|x| x.page_of(s))).cloned() else {
            assert!(!app.schema.settings.iter().any(Setting::on_page), "settings on a page and no option opening it");
            let _ = (std::fs::remove_dir_all(dir), std::fs::remove_dir_all(user));
            return;
        };
        let drill = app.drill_pages(&own);
        let d = drill[0].clone();
        assert!(d.count > 10 && own.values.iter().any(|(_, l)| *l == d.option), "{d:?}");
        let on = app.schema.settings.iter().find(|s| s.key == d.first_key).cloned().unwrap();
        let tab = app.layout_tab(&on).to_string();
        let home = menu_rows::camera_group(&own).to_string();
        for expert in [false, true] {
            app.prefs.expert = expert;
            let groups = app.tab_groups(&tab);
            let names: Vec<&str> = groups.iter().map(|(n, _, _)| n.as_str()).collect();
            assert!(!groups.iter().any(|(_, is_fam, _)| *is_fam), "no standalone family tables in camera layout (Expert {expert}): {names:?}");
            assert!(names.iter().all(|n| !n.starts_with(&on.group)), "no group per profile (Expert {expert}): {names:?}");
        }
        app.prefs.expert = false;
        let groups = app.tab_groups(&tab);
        let (_, _, rows) = groups.iter().find(|(n, _, _)| *n == home).unwrap_or_else(|| panic!("no group {home}"));
        // Resting view_lines excludes inline PP1 tree and empty More stub.
        let resting_lines = app.view_lines(rows);
        assert!(!resting_lines.iter().any(|l| matches!(l, Line::Heading { label, .. } if *label == d.option)), "resting Color/Tone must not inline {}", d.option);
        assert!(!resting_lines.iter().any(|l| matches!(l, Line::More)), "resting Color/Tone must not leave an empty More divider");
        // Group hosts the family tables via `group_families` ("Compare in table").
        let fams = app.group_families(rows);
        assert!(fams.iter().any(|(t, _)| t == &d.family_title), "group_families exposes {}: {fams:?}", d.family_title);
        // Drilled OptionPage lays out PP1's sub-headings at depth 0 without a redundant PP1 heading.
        let sub_rows = app.option_page_rows(rows, &own, &d.option);
        let sub_lines = app.option_page_lines(&sub_rows);
        assert!(!sub_lines.iter().any(|l| matches!(l, Line::Heading { label, .. } if *label == d.option)), "no redundant option heading inside drill-down");
        assert!(sub_lines.iter().any(|l| matches!(l, Line::Heading { depth: 0, .. })), "camera sub-headings preserved at depth 0: {sub_lines:?}");
        let drawn: Vec<(String, usize)> = sub_lines.iter().filter_map(|l| match l { Line::Row { index, depth } => Some((sub_rows[*index][0].name.clone(), *depth)), _ => None }).collect();
        assert!(drawn.windows(2).any(|w| w[1].0 == format!("{} (stills)", w[0].0) && w[0].1 == w[1].1) || drawn.windows(2).any(|w| w[0].0 == format!("{} (stills)", w[1].0) && w[0].1 == w[1].1), "{drawn:?}");
        // Queuing `open_drill` enters `GroupSubView::OptionPage` on the next frame.
        let ctx = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        (app.view, app.group, app.item, app.item_key) = (View::Tab(tab.clone()), Some(home.clone()), Some(own.name.clone()), Some(own.key.clone()));
        *app.open_drill.borrow_mut() = Some((own.key.clone(), own.name.clone(), d.option.clone()));
        let _ = ctx.run(egui::RawInput::default(), |ctx| eframe::App::update(&mut app, ctx, &mut frame));
        assert_eq!(app.sub_view, Some(GroupSubView::OptionPage {
            tab: tab.clone(),
            group: home.clone(),
            owner_key: own.key.clone(),
            owner_name: own.name.clone(),
            option: d.option.clone(),
        }));
        assert!(app.item.as_ref().is_some_and(|i| sub_rows.iter().any(|r| &r[0].name == i)), "first parameter auto-selected inside drill-down");
        // Jumping (`open_in_menu` / `go_to`) to a placed PP setting opens OptionPage; jumping to an unplaced PP7 setting opens FamilyTable.
        app.open_in_menu(&on);
        assert!(matches!(&app.sub_view, Some(GroupSubView::OptionPage { option, group, .. }) if option == &d.option && group == &home));
        let unplaced = app.settings_in(0, None)
            .find(|s| !s.placed() && app.family_title_of(s) == Some(d.family_title.as_str()) && s.tab == tab)
            .cloned();
        if let Some(unplaced) = unplaced {
            app.open_in_menu(&unplaced);
            assert!(matches!(&app.sub_view, Some(GroupSubView::FamilyTable { family_title, group, .. }) if family_title == &d.family_title && group == &home));
        }
        // Switching to Flat list clears `sub_view` and restores standalone family tables.
        app.set_flat_list(true);
        assert!(app.sub_view.is_none());
        let fam_title = d.family_title.clone();
        assert!(app.tab_groups(&tab).iter().any(|(n, f, _)| *f && *n == fam_title), "the flat list keeps the table");
        assert_eq!(app.shown_group_of(&on), fam_title, "and shows the page's settings in it");
        app.set_flat_list(false);
        assert_eq!(app.shown_group_of(&on), home, "as on the camera, in the group of the row that opens it");
        let _ = (std::fs::remove_dir_all(dir), std::fs::remove_dir_all(user));
    }
}

/// The greys the camera measured that the definition could not say before (`grey_in`, `inactive_if`), stubbed as the
/// next data pass gives them (`test_support::grey_stub`).
#[cfg(test)]
mod grey_tests {
    use super::*;
    use crate::test_support::{done, grey_stub, sample_app};

    /// The live-mode record (`camera.live_mode`).
    const LIVE_MODE: u16 = 0x13bf;

    fn by(app: &App, key: &str) -> Setting {
        app.schema.settings.iter().find(|s| s.key == key).cloned().unwrap()
    }

    fn put(app: &mut App, section: usize, id: u16, v: i64) {
        app.doc.as_mut().unwrap().edited.sections[section].get_mut(id).unwrap().put(None, v).unwrap();
        app.schema_gen += 1;
    }

    /// A view of one menu stands for the edited set's mode (`set_mode`) where it is one of the menu's, else for every
    /// mode of the menu: the S&Q menu for S&Q and Time-lapse, for S&Q alone with the live settings saved in S&Q or an S&Q
    /// memory edited, for Time-lapse alone with a Time-lapse memory.
    #[test]
    fn a_view_stands_for_its_sets_mode_or_all_of_its_menus() {
        let (mut app, dir, user) = sample_app("grey_view", Some(grey_stub));
        put(&mut app, 0, LIVE_MODE, 0);
        assert_eq!(app.view_modes(0, Some("Still")), vec!["Stills".to_string()]);
        assert_eq!(app.view_modes(0, Some("S&Q")), vec!["S&Q".to_string(), "Time-lapse".into()]);
        assert_eq!(app.view_modes(7, Some("S&Q")), vec!["S&Q".to_string()], "an S&Q memory edited");
        assert_eq!(app.view_modes(10, Some("S&Q")), vec!["Time-lapse".to_string()], "a Time-lapse memory edited");
        put(&mut app, 0, LIVE_MODE, 2);
        assert_eq!(app.view_modes(0, Some("S&Q")), vec!["S&Q".to_string()], "the live settings saved in S&Q");
        done(&dir, &user);
    }

    /// `grey_in`: dimmed where it covers every mode the view stands for, as usual with "grey in S&Q" where it covers
    /// some, as usual where none; the detail says it for every user, with no Activate, and the row stays editable. A mode
    /// the definition does not name: as usual, said nowhere.
    #[test]
    fn grey_in_dims_where_it_covers_the_view_and_says_where_it_covers_some() {
        let (mut app, dir, user) = sample_app("grey_in", Some(grey_stub));
        put(&mut app, 0, LIVE_MODE, 0);
        let (audio, tc) = (by(&app, "global:0x02e9"), by(&app, "global:0x02f4"));
        let g = app.grey(&audio, 0, Some("Movie"));
        assert!(!g.dim && g.note.is_none(), "the Movie menu: as usual");
        assert!(app.grey(&audio, 0, Some("S&Q")).dim, "grey in both of the S&Q menu's modes: dimmed");
        let g = app.grey(&tc, 0, Some("S&Q"));
        assert!(!g.dim && g.note.as_deref() == Some("grey in S&Q"), "grey in one of them: a note");
        put(&mut app, 0, LIVE_MODE, 2);
        assert!(app.grey(&tc, 0, Some("S&Q")).dim, "the view standing for S&Q alone");
        assert!(app.grey(&audio, 10, Some("S&Q")).dim, "a Time-lapse memory edited");
        let lines = app.grey_lines(&audio, 0, Some("S&Q"));
        assert_eq!(lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["The camera greys this out in S&Q and Time-lapse."]);
        assert!(lines[0].activate.is_none());
        assert!(app.locked_why(&audio, 0).is_none() && app.cell_editable(Col::a(0), std::slice::from_ref(&audio)), "never view only");
        let slow = by(&app, "global:0x0332");
        let g = app.grey(&slow, 0, Some("S&Q"));
        assert!(!g.dim && g.note.is_none() && app.grey_lines(&slow, 0, Some("S&Q")).is_empty(), "an unknown mode: as usual");
        done(&dir, &user);
    }

    /// `inactive_if` with `family`: where the record's rule holds by the file, dimmed where its modes cover every mode
    /// the view stands for, as usual with the reason and "in S&Q" where they cover some, as usual where none; the detail
    /// says it with Activate; nothing where the rule does not hold.
    #[test]
    fn a_rule_of_some_modes_dims_only_where_they_cover_the_view() {
        let (mut app, dir, user) = sample_app("grey_family", Some(grey_stub));
        put(&mut app, 0, LIVE_MODE, 0);
        let zoom = by(&app, "global:0x02ff");
        put(&mut app, 0, 584, 4);
        let g = app.grey(&zoom, 0, Some("S&Q"));
        assert!(!g.dim && g.note.is_none() && app.grey_lines(&zoom, 0, Some("S&Q")).is_empty(), "60fps: the rule does not hold");
        put(&mut app, 0, 584, 2);
        let g = app.grey(&zoom, 0, Some("S&Q"));
        assert!(!g.dim && g.note.as_deref() == Some("greyed while S&Q Frame Rate = 120fps, in S&Q"), "{:?}", g.note);
        let g = app.grey(&zoom, 0, Some("Still"));
        assert!(!g.dim && g.note.is_none(), "the Still menu: as usual");
        put(&mut app, 7, 584, 2);
        assert!(app.grey(&zoom, 7, Some("S&Q")).dim, "an S&Q memory edited: dimmed");
        let lines = app.grey_lines(&zoom, 0, Some("S&Q"));
        assert_eq!(lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Greyed out on the camera while S&Q Frame Rate = 120fps, in S&Q only."]);
        assert_eq!(lines[0].activate.as_ref().map(|a| (a.0, a.1, a.2)), Some((0, 584, 4)));
        assert!(app.cell_editable(Col::a(0), std::slice::from_ref(&zoom)), "still editable");
        done(&dir, &user);
    }

    /// `inactive_if` with `hdmi_device`: never dimmed, in any view; where the rule holds the row says it is greyed with an
    /// HDMI device connected, and the detail says when, with Activate and that the cable is the owner's.
    #[test]
    fn an_hdmi_device_rule_never_dims_and_says_so() {
        let (mut app, dir, user) = sample_app("grey_hdmi", Some(grey_stub));
        let touch = by(&app, "global:0x0476");
        put(&mut app, 0, 1180, 0);
        for m in ["Still", "Movie", "S&Q"] {
            let g = app.grey(&touch, 0, Some(m));
            assert!(!g.dim && g.note.as_deref() == Some("greyed with an HDMI device connected"), "{m}");
        }
        let lines = app.grey_lines(&touch, 0, Some("Still"));
        assert_eq!(lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Greyed out on the camera while HDMI Info. Display = On and a device is connected to the HDMI socket."]);
        assert!(lines[0].activate.as_ref().is_some_and(|a| a.0 == 0 && a.1 == 1180 && a.2 == 1) && lines[0].cable.is_some());
        put(&mut app, 0, 1180, 1);
        assert!(app.grey(&touch, 0, Some("Still")).note.is_none() && app.grey_lines(&touch, 0, Some("Still")).is_empty(), "HDMI Info. Display Off");
        done(&dir, &user);
    }

    /// The reviewer's finding: a setting with both rules where only `inactive_if`'s holds: the window's Activate, the
    /// page's button and the page's request all set `inactive_if`'s record, never `inactive_when`'s; where
    /// `inactive_when`'s holds, its own; with neither holding the request is refused in plain words. Where the rule's
    /// modes are none of the view's (the Still menu, for a rule of S&Q only), the line stays and no Activate is offered:
    /// the window says why, the page's row too, and the page's request is refused.
    #[test]
    fn activate_sets_the_rule_that_holds_and_none_where_it_changes_nothing() {
        use crate::web::tests::answer;
        let (mut app, dir, user) = sample_app("grey_activate", Some(grey_stub));
        for s in app.schema.settings.iter_mut().filter(|s| s.key == "global:0x02ff") {
            s.inactive_when = serde_json::from_value(serde_json::json!({ "record": 1180, "name": "HDMI Info. Display", "values": [0], "unlock": 1, "unlock_label": "Off" })).unwrap();
        }
        app.schema_gen += 1;
        put(&mut app, 0, LIVE_MODE, 0);
        put(&mut app, 0, 1180, 1);
        put(&mut app, 0, 584, 2);
        let zoom = by(&app, "global:0x02ff");
        let value = |app: &App, id: u16| app.doc.as_ref().unwrap().value(0, (id, None));
        let row = |app: &mut App, menu: &str| -> serde_json::Value {
            let j: serde_json::Value = serde_json::from_slice(&answer(app, "tab", serde_json::json!({ "target": 0, "tab": "Shooting", "menu": menu })).body).unwrap();
            j["groups"].as_array().unwrap().iter().flat_map(|g| g["rows"].as_array().unwrap().iter()).find(|r| r["key"] == "global:0x02ff").cloned().unwrap()
        };
        let press = |app: &mut App, menu: &str| answer(app, "activate", serde_json::json!({ "target": 0, "key": "global:0x02ff", "menu": menu }));
        // only inactive_if's rule holds (S&Q Frame Rate 120fps, HDMI Info. Display Off)
        assert_eq!(app.activate_rule(&zoom, 0, Some("S&Q")).map(|a| (a.0, a.1, a.2)), Some((0, 584, 4)), "the window's switch");
        assert_eq!(row(&mut app, "S&Q")["inactive"]["unlock"], "Activate (set S&Q Frame Rate to 60fps)", "the page's button");
        assert_eq!(press(&mut app, "S&Q").status, 200);
        assert_eq!((value(&app, 584), value(&app, 1180)), (Some(4), Some(1)), "S&Q Frame Rate set, HDMI Info. Display left");
        let refused = press(&mut app, "S&Q");
        assert!(refused.status == 409 && String::from_utf8_lossy(&refused.body).contains("Nothing to activate here"), "neither holds now: refused");
        // inactive_when's holds: its own switch
        put(&mut app, 0, 1180, 0);
        assert_eq!(app.activate_rule(&zoom, 0, Some("S&Q")).map(|a| (a.0, a.1, a.2)), Some((0, 1180, 1)));
        put(&mut app, 0, 1180, 1);
        // the Still menu, the rule of S&Q only holding: the line stays, no Activate, and why
        put(&mut app, 0, 584, 2);
        let lines = app.grey_lines(&zoom, 0, Some("Still"));
        assert!(lines.iter().any(|l| l.text.ends_with("in S&Q only.") && l.activate.is_none() && l.muted.as_deref().is_some_and(|m| m.starts_with("Nothing to activate in this menu"))));
        assert!(app.activate_rule(&zoom, 0, Some("Still")).is_none());
        let r = row(&mut app, "Still");
        assert!(r["inactive"]["unlock"].is_null() && r["inactive"]["muted"].as_str().is_some(), "{}", r["inactive"]);
        assert_eq!(press(&mut app, "Still").status, 409);
        assert_eq!(value(&app, 584), Some(2), "nothing changed");
        done(&dir, &user);
    }

    /// The page says what the window says: a row's dim and note, the detail's words and Activate (which the page's
    /// activate takes for `inactive_if`); the window's third column and its search list draw the note.
    #[test]
    fn the_page_the_menu_and_the_search_list_say_the_same() {
        use crate::web::tests::answer;
        let (mut app, dir, user) = sample_app("grey_page", Some(grey_stub));
        put(&mut app, 0, LIVE_MODE, 0);
        put(&mut app, 0, 584, 2);
        put(&mut app, 0, 1180, 0);
        let j: serde_json::Value = serde_json::from_slice(&answer(&mut app, "tab", serde_json::json!({ "target": 0, "tab": "Shooting", "menu": "S&Q" })).body).unwrap();
        let row = |k: &str| j["groups"].as_array().unwrap().iter().flat_map(|g| g["rows"].as_array().unwrap().iter()).find(|r| r["key"] == k).cloned().unwrap_or_else(|| panic!("{k}"));
        let (tc, audio, zoom) = (row("global:0x02f4"), row("global:0x02e9"), row("global:0x02ff"));
        assert_eq!((tc["dim"].as_bool(), tc["grey_note"].as_str()), (Some(false), Some("grey in S&Q")));
        assert_eq!(audio["dim"], true);
        assert_eq!(audio["grey_in"], "The camera greys this out in S&Q and Time-lapse.");
        assert_eq!(zoom["inactive"]["text"], "Greyed out on the camera while S&Q Frame Rate = 120fps, in S&Q only.");
        assert!(zoom["inactive"]["unlock"].as_str().is_some() && zoom["editable"] == true);
        let k: serde_json::Value = serde_json::from_slice(&answer(&mut app, "tab", serde_json::json!({ "target": 0, "tab": "Setup", "menu": "Still" })).body).unwrap();
        let touch = k["groups"].as_array().unwrap().iter().flat_map(|g| g["rows"].as_array().unwrap().iter()).find(|r| r["key"] == "global:0x0476").cloned().unwrap();
        assert_eq!((touch["dim"].as_bool(), touch["grey_note"].as_str()), (Some(false), Some("greyed with an HDMI device connected")));
        assert!(touch["inactive"]["cable"].as_str().is_some_and(|c| c.contains("HDMI")));
        assert_eq!(answer(&mut app, "activate", serde_json::json!({ "target": 0, "key": "global:0x02ff", "menu": "S&Q" })).status, 200);
        assert_eq!(app.doc.as_ref().unwrap().value(0, (584, None)), Some(4), "the page's Activate set S&Q Frame Rate to 60fps");
        // the window: the third column and the search list draw the note
        app.set_menu("S&Q");
        app.select(Some(View::Tab("Shooting".into())), Some("TC/UB".into()), None);
        let texts = |app: &mut App| {
            let ctx = egui::Context::default();
            let mut frame = eframe::Frame::_new_kittest();
            let _ = ctx.run(egui::RawInput::default(), |ctx| eframe::App::update(app, ctx, &mut frame));
            let out = ctx.run(egui::RawInput::default(), |ctx| eframe::App::update(app, ctx, &mut frame));
            crate::test_support::texts(&out.shapes)
        };
        assert!(texts(&mut app).iter().any(|t| t == "grey in S&Q"), "the third column");
        (app.view, app.search) = (View::Search, "Time Code Run".into());
        assert!(texts(&mut app).iter().any(|t| t == "grey in S&Q"), "the search list");
        done(&dir, &user);
    }

    /// Memory sets (`target != 0`) evaluate live-only blockers (`0x0470` Touch Operation, `0x049c` HDMI Info. Display)
    /// against section `0` and memory exposure mode (`0x10b6` -> `0x0b8d`) against section `target`, routing Activate
    /// to the resolved section.
    #[test]
    fn global_and_memory_blockers_work_in_memory_sets_too() {
        use crate::web::tests::answer;
        let (mut app, dir, user) = sample_app("grey_mem", Some(grey_stub));
        let framing = by(&app, "global:0x116a");
        let iso_min = by(&app, "global:0x0336");
        // Add an HDMI inactive_if rule on Aspect Marker Level (an in_sets: true setting)
        for s in app.schema.settings.iter_mut().filter(|s| s.key == "global:0x1476") {
            s.inactive_if = serde_json::from_value(serde_json::json!({
                "record": 0x049c, "name": "HDMI Info. Display", "values": [0], "unlock": 1, "unlock_label": "Off", "hdmi_device": true
            })).unwrap();
        }
        app.schema_gen += 1;
        let aspect = by(&app, "global:0x1476");
        let val = |app: &App, sec: usize, id: u16| app.doc.as_ref().unwrap().value(sec, (id, None));

        // 1. Live-only blocker Touch Operation (0x0470) in section 0 greys Framing Stabilizer (0x116a) in Memory 1
        put(&mut app, 0, 0x0470, 2);
        assert!(app.grey(&framing, 1, Some("Movie")).dim);
        assert_eq!(app.activate_rule(&framing, 1, Some("Movie")).map(|a| (a.0, a.1, a.2)), Some((0, 0x0470, 0)));
        assert_eq!(answer(&mut app, "activate", serde_json::json!({ "target": 1, "key": framing.key, "menu": "Movie" })).status, 200);
        assert_eq!(val(&app, 0, 0x0470), Some(0));

        // 2. Exposure mode maps 0x10b6 -> 0x0b8d in Memory 1 (M=4 in set 1 while P=1 in section 0)
        put(&mut app, 0, 0x10b6, 1);
        put(&mut app, 1, 0x0b8d, 4);
        assert!(app.grey(&iso_min, 1, Some("Still")).dim);
        assert_eq!(app.activate_rule(&iso_min, 1, Some("Still")).map(|a| (a.0, a.1, a.2)), Some((1, 0x0b8d, 1)));
        assert_eq!(answer(&mut app, "activate", serde_json::json!({ "target": 1, "key": iso_min.key, "menu": "Still" })).status, 200);
        assert_eq!((val(&app, 1, 0x0b8d), val(&app, 0, 0x10b6)), (Some(1), Some(1)));

        // 3. Live-only HDMI inactive_if on in_sets: true Aspect Marker Level (0x1476) works in Memory 1
        put(&mut app, 0, 0x049c, 0);
        assert_eq!(app.grey(&aspect, 1, Some("Still")).note.as_deref(), Some("greyed with an HDMI device connected"));
        assert_eq!(app.activate_rule(&aspect, 1, Some("Still")).map(|a| (a.0, a.1, a.2)), Some((0, 0x049c, 1)));
        assert_eq!(answer(&mut app, "activate", serde_json::json!({ "target": 1, "key": aspect.key, "menu": "Still" })).status, 200);
        assert_eq!(val(&app, 0, 0x049c), Some(1));
        done(&dir, &user);
    }
}

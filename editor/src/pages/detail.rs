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
    if lo > hi {
        return v;
    }
    let vc = v.clamp(lo, hi);
    let step = step.max(1) as i128;
    if step == 1 {
        return vc;
    }
    let (lo128, hi128, v128) = (lo as i128, hi as i128, vc as i128);
    let top = lo128 + ((hi128 - lo128) / step) * step;
    let k = ((v128 - lo128) + step / 2) / step;
    (lo128 + k * step).clamp(lo128, top) as i64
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

/// Whether a numeric range (`lo..=hi`, `step`) represents a bounded camera adjustment scale:
/// `Some(true)` for bipolar center-zero (`-N..+N`), `Some(false)` for unipolar non-negative (`lo..hi`), `None` otherwise.
pub(crate) fn gauge_geometry(lo: i64, hi: i64, step: i64) -> Option<bool> {
    let step = step.max(1);
    let span = hi.checked_sub(lo)?;
    if span <= 0 || span / step > 64 {
        return None;
    }
    if lo < 0 && hi == -lo {
        Some(true)
    } else if lo >= 0 {
        Some(false)
    } else {
        None
    }
}

/// Paint a sleek interactive camera-style horizontal gauge bar for bounded scales (`Creative Look`, `Picture Profile`, etc.).
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_range_gauge(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash,
    cur_val: i64,
    lo: i64,
    hi: i64,
    step: i64,
    bipolar: bool,
    width: f32,
    editable: bool,
    edited: bool,
) -> Option<i64> {
    let step = step.max(1);
    let span = (hi - lo).max(1) as f32;
    let sense = if editable { egui::Sense::click_and_drag() } else { egui::Sense::hover() };
    let (rect, _resp) = ui.allocate_exact_size(egui::vec2(width.max(36.0), 10.0), sense);
    let resp = ui.interact(rect, ui.make_persistent_id(id), sense);
    let v = ui.visuals();
    let track = egui::Rect::from_center_size(rect.center(), egui::vec2(rect.width(), 5.0));
    ui.painter().rect(
        track,
        2.5,
        tone::boxed(v),
        egui::Stroke::new(1.0_f32, v.widgets.noninteractive.bg_stroke.color.gamma_multiply(0.6)),
        egui::StrokeKind::Inside,
    );
    let steps = (hi - lo) / step;
    if (2..=18).contains(&steps) {
        let tick_c = tone::weak(v).gamma_multiply(0.35);
        for k in 1..steps {
            let x = track.left() + track.width() * ((k * step) as f32 / span);
            ui.painter().line_segment(
                [egui::pos2(x, track.top() + 1.0), egui::pos2(x, track.bottom() - 1.0)],
                egui::Stroke::new(1.0_f32, tick_c),
            );
        }
    }
    let val_frac = ((cur_val - lo) as f32 / span).clamp(0.0, 1.0);
    let thumb_x = track.left() + track.width() * val_frac;
    let accent = if edited {
        tone::edit(v)
    } else if editable {
        v.selection.stroke.color
    } else {
        tone::weak(v)
    };
    if bipolar {
        let center_x = track.center().x;
        let (l, r) = if thumb_x >= center_x { (center_x, thumb_x) } else { (thumb_x, center_x) };
        if r - l >= 0.5 {
            ui.painter().rect_filled(egui::Rect::from_x_y_ranges(l..=r, track.y_range()), 2.0, accent.gamma_multiply(0.85));
        }
        ui.painter().line_segment(
            [egui::pos2(center_x, track.top() - 1.5), egui::pos2(center_x, track.bottom() + 1.5)],
            egui::Stroke::new(1.5_f32, v.text_color().gamma_multiply(0.75)),
        );
    } else if thumb_x - track.left() >= 0.5 {
        ui.painter().rect_filled(egui::Rect::from_x_y_ranges(track.left()..=thumb_x, track.y_range()), 2.0, accent.gamma_multiply(0.85));
    }
    let thumb_fill = if resp.hovered() || resp.dragged() { v.strong_text_color() } else { accent };
    ui.painter().circle(
        egui::pos2(thumb_x, track.center().y),
        3.5,
        thumb_fill,
        egui::Stroke::new(1.0_f32, v.panel_fill),
    );
    if editable && (resp.clicked() || resp.dragged()) {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0);
            let raw = (lo as f64 + (hi - lo) as f64 * t as f64).round() as i64;
            let snapped = snap_to_step(raw, lo, hi, step);
            if snapped != cur_val {
                return Some(snapped);
            }
        }
    }
    None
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

fn parse_scale_number(raw: &str) -> bool {
    let t = raw.trim();
    if t.is_empty() {
        return false;
    }
    let main = t.split('(').next().unwrap_or(t).trim();
    let s = if let Some(rest) = main.strip_prefix("ISO ") {
        rest.trim()
    } else if let Some(rest) = main.strip_prefix('F').or_else(|| main.strip_prefix('f')) {
        if rest.chars().next().is_some_and(|c| c.is_ascii_digit()) { rest } else { main }
    } else {
        main
    };
    let mut core = s.trim();
    for suf in [" seconds", " second", " EV", "EV", " fps", "fps", " mm", "mm", " dB", "dB", " Hz", "Hz", " K", "K", " s", "s", "%", "\""] {
        if let Some(stripped) = core.strip_suffix(suf) {
            core = stripped.trim();
            break;
        }
    }
    let core = core.trim_start_matches(['+', '-', '−']).trim();
    if core.is_empty() {
        return false;
    }
    if let Some((num, den)) = core.split_once('/') {
        return !num.is_empty()
            && !den.is_empty()
            && num.trim().parse::<f64>().is_ok_and(|x| x.is_finite())
            && den.trim().parse::<f64>().is_ok_and(|x| x.is_finite() && x != 0.0);
    }
    core.parse::<f64>().is_ok_and(|x| x.is_finite())
}

fn is_scale_endpoint(raw: &str) -> bool {
    matches!(raw.trim().to_ascii_uppercase().as_str(), "AUTO" | "OFF" | "BULB" | "STD" | "STANDARD" | "—")
}

/// Structural check (100% data-driven, no setting keys): true when a setting has `>= 10` flat values whose labels
/// form an ordered numeric/stop/unit scale (e.g., Exposure Comp., Shutter Speed, Aperture, ISO, Focal Length).
pub(crate) fn is_ordered_scale(s: &Setting) -> bool {
    if s.values.len() < 10 || s.option_tree().is_some() {
        return false;
    }
    let total = s.values.len();
    let mut numeric = 0usize;
    let mut endpoints = 0usize;
    for (_, lbl) in &s.values {
        if parse_scale_number(lbl) {
            numeric += 1;
        } else if is_scale_endpoint(lbl) {
            endpoints += 1;
        }
    }
    numeric >= 6 && (numeric + endpoints) * 4 >= total * 3
}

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

    pub(crate) fn other_system_words_for(&self, src: Src, s: &Setting, v: i64, section: usize) -> Option<String> {
        let sys = self.system_in_src(src, section);
        let other = s.other_system(v, sys.as_deref())?;
        Some(format!("{} is offered only with the camera set to {other}, and this file was saved with it set to {}.", Self::describe(s, Some(v)), sys.unwrap_or_default()))
    }

    /// Why `v` is not offered for `s` in set `section` of file A because of its video system, in plain words: the value
    /// is one the menus offer under another one than the file was saved under (`Setting::other_system`), in the live
    /// settings (`system_in`). None otherwise.
    pub(crate) fn other_system_words(&self, s: &Setting, v: i64, section: usize) -> Option<String> {
        self.other_system_words_for(Src::A, s, v, section)
    }

    pub(crate) fn offered_values_for(&self, src: Src, s: &Setting, section: usize) -> Vec<(i64, String)> {
        let sys = self.system_in_src(src, section);
        s.offered(self.allow_unobserved).into_iter().filter(|(v, _)| s.other_system(*v, sys.as_deref()).is_none()).collect()
    }

    /// The values the editor offers for `s` in set `section` of file A (`Setting::offered`, with Expert mode's "Offer
    /// values…"), less those of another video system than the file's in the live settings (`system_in`).
    pub(crate) fn offered_values(&self, s: &Setting, section: usize) -> Vec<(i64, String)> {
        self.offered_values_for(Src::A, s, section)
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

    /// Formats a multi-element non-scalar record (`count > 1`, `values` or `unit` known) element by element, e.g. `"[0, 0, ...]"`.
    pub(crate) fn describe_record_elements(s: &Setting, rec: &camset_editor::camset::Record) -> Option<String> {
        if s.scalar || s.index.is_some() || s.text.is_some() || (s.values.is_empty() && s.unit.is_empty()) {
            return None;
        }
        if rec.count <= 1 || rec.count > 24 || !matches!(rec.elem_size, 1 | 2 | 4 | 8)
            || rec.value.len() < (rec.elem_size as usize).checked_mul(rec.count as usize)?
        {
            return None;
        }
        let parts: Vec<String> = (0..rec.count as usize).map(|i| Self::describe(s, rec.elem(i))).collect();
        Some(format!("[{}]", parts.join(", ")))
    }

    /// Formats `s` in `section` of `c`, showing `[v0, v1, ...]` for multi-element non-scalar records instead of `"—"`.
    pub(crate) fn describe_in_set(c: &camset_editor::camset::CamSet, section: usize, s: &Setting) -> String {
        let Some(rec) = c.sections.get(section).and_then(|sec| sec.get(s.id)) else {
            return "—".into();
        };
        if !s.scalar && s.index.is_none() && s.text.is_none() {
            return Self::describe_record_elements(s, rec).unwrap_or_else(|| rec.display_value());
        }
        Self::describe(s, rec.get(s.index))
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
            if ui.small_button(if show_full { "Hide" } else { "?" })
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
        self.compact_editor_nav(ui, target, s, editable, combo_width, actions, false, 0);
    }

    #[allow(clippy::too_many_arguments)]
    fn compact_editor_nav(
        &self,
        ui: &mut egui::Ui,
        target: usize,
        s: &Setting,
        editable: bool,
        combo_width: f32,
        actions: &mut Vec<Action>,
        key_activate: bool,
        key_val_step: i32,
    ) {
        let Some(doc) = &self.doc else { ui.label(""); return };
        let cur = doc.value(target, s.slot());
        // a setting no menu writes is view only outside Expert mode (`locked_why`): why, on hover; and one the camera
        // keeps in more than one record says what changing it changes (`copy_note`), on hover too
        let locked = self.locked_why(s, target);
        let note = self.copy_note(s, target);
        let can_edit = editable && s.scalar && cur.is_some() && self.shape_ok_in(s, target) && locked.is_none();
        let mut chosen = cur;
        let r = ui.horizontal(|ui| {
            ui.add_enabled_ui(can_edit, |ui| {
                if let (Some((lo, hi)), Some(mut v)) = (self.edit_range(s), cur) {
                    let step = s.step.unwrap_or(1).max(1);
                    if can_edit && key_val_step != 0 {
                        let next = (v as i128).saturating_add((key_val_step as i128) * (step as i128));
                        v = next.clamp(lo as i128, hi as i128) as i64;
                    }
                    let mut drag_resp = None;
                    if combo_width < 180.0 {
                        let h = stepper_height(ui);
                        ui.scope(|ui| {
                            ui.spacing_mut().interact_size.y = h;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                ui.set_min_height(h);
                                if named(ui.add_enabled(v.saturating_sub(step) >= lo, egui::Button::new("−").min_size(egui::vec2(h, h))), &format!("{}: one step down", s.name)).clicked() {
                                    v = v.saturating_sub(step);
                                }
                                drag_resp = Some(named(ui.add(number_box(s, &mut v, lo, hi, step)), &s.name));
                                if named(ui.add_enabled(v.saturating_add(step) <= hi, egui::Button::new("+").min_size(egui::vec2(h, h))), &format!("{}: one step up", s.name)).clicked() {
                                    v = v.saturating_add(step);
                                }
                            });
                        });
                    } else {
                        drag_resp = Some(named(ui.add(number_box(s, &mut v, lo, hi, step)), &s.name));
                    }
                    if can_edit && key_activate {
                        if let Some(ref dr) = drag_resp {
                            dr.request_focus();
                        }
                    }
                    chosen = Some(snap_to_step(v, lo, hi, step));
                } else if s.scalar && s.values.len() >= 2 {
                    let offered = self.offered_values(s, target);
                    if can_edit && key_val_step != 0 && !offered.is_empty() {
                        let pos = cur.and_then(|c| offered.iter().position(|(x, _)| *x == c)).unwrap_or(0);
                        if let Some(ni) = crate::window::keys::step_in(offered.len(), pos, key_val_step) {
                            chosen = Some(offered[ni].0);
                        }
                    }
                    let r = egui::ComboBox::from_id_salt(("main", s.key.as_str(), target, combo_width as u32)).width(combo_width)
                        .selected_text(Self::describe(s, cur))
                        .show_ui(ui, |ui| {
                            for &(v, ref label) in &offered {
                                let grey = self.option_grey(s, v, target, self.menu_shown().as_deref());
                                let shown = match &grey {
                                    Some(_) => format!("{label} (greyed)"),
                                    None => label.clone(),
                                };
                                let text = if grey.is_some() && Some(v) != chosen {
                                    RichText::new(shown).color(tone::weak(ui.visuals()))
                                } else {
                                    RichText::new(shown)
                                };
                                let resp = ui.selectable_value(&mut chosen, Some(v), text);
                                if let Some((why, _)) = grey {
                                    resp.on_hover_text(why);
                                }
                            }
                        });
                    if can_edit && key_activate {
                        ui.memory_mut(|m| m.open_popup(r.response.id.with("popup")));
                    }
                    let r = named(r.response, &s.name);
                    if let Some(why) = self.unnamed_why(s, cur) { r.on_hover_text(why); }
                } else {
                    let shown = if !s.scalar && s.index.is_none() && cur.is_none() {
                        Self::describe_in_set(&doc.edited, target, s)
                    } else {
                        Self::describe(s, cur)
                    };
                    let r = ui.label(shown);
                    if let Some(why) = self.unnamed_why(s, cur) { r.on_hover_text(why); }
                }
            })
        }).inner;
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
        let show_noc = self.expert_hidden_settings();
        let visible_pp: Vec<&Setting> = pp.iter()
            .filter(|s| show_noc || !s.not_on_camera())
            .collect();
        let mut params: Vec<String> = Vec::new();
        for s in &visible_pp {
            if !params.contains(&s.name) {
                params.push(s.name.clone());
            }
        }
        let mut indices: Vec<usize> = visible_pp.iter()
            .filter_map(|s| s.index)
            .filter(|i| i & camset::FIELD == 0)
            .map(|i| i as usize)
            .collect();
        indices.sort_unstable();
        indices.dedup();
        // column titles from the group names, as the family says ("Picture Profile PP3" -> "PP3" with group_suffix)
        let col_title = |i: usize| -> String {
            visible_pp.iter().find(|s| s.index == Some(i as u16)).map(|s| self.family_column(pp, &s.group)).unwrap_or_default()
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
                        for _ in &indices {
                            // a profile's column holds a number box or a picker: it never drags narrower than those
                            t = t.column(Column::initial(124.0));
                        }
                        t.header(row_h, |mut h| {
                            h.col(|ui| { ui.strong("Parameter"); });
                            for &i in &indices {
                                h.col(|ui| { ui.strong(col_title(i)); });
                            }
                        })
                            .body(|mut body| {
                                for name in &params {
                                    let row_has_gauge = visible_pp.iter().any(|s| {
                                        &s.name == name
                                            && self.edit_range(s).is_some_and(|(lo, hi)| gauge_geometry(lo, hi, s.step.unwrap_or(1).max(1)).is_some())
                                    });
                                    body.row(if row_has_gauge { row_h + 11.0 } else { row_h }, |mut tr| {
                                        tr.col(|ui| { ui.add(egui::Label::new(name.as_str()).truncate()); });
                                        for &i in &indices {
                                            tr.col(|ui| {
                                                // the linked copies of this parameter for profile i
                                                let linked: Vec<&Setting> = visible_pp.iter().copied().filter(|s| &s.name == name && s.index == Some(i as u16)).collect();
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
                                                    if let (Some((lo, hi)), Some(mut v)) = (self.edit_range_in(self.target, s), cur) {
                                                        let step = s.step.unwrap_or(1).max(1);
                                                        if let Some(bipolar) = gauge_geometry(lo, hi, step) {
                                                            ui.vertical(|ui| {
                                                                ui.spacing_mut().item_spacing.y = 1.0;
                                                                named(ui.add(number_box(s, &mut v, lo, hi, step)), &spoken);
                                                                chosen = Some(snap_to_step(v, lo, hi, step));
                                                                if let Some(g) = paint_range_gauge(ui, ("pp_g", &s.key, i, self.target), chosen.unwrap_or(v), lo, hi, step, bipolar, 96.0, can_edit, changed) {
                                                                    chosen = Some(g);
                                                                }
                                                            });
                                                        } else {
                                                            named(ui.add(number_box(s, &mut v, lo, hi, step)), &spoken);
                                                            chosen = Some(snap_to_step(v, lo, hi, step));
                                                        }
                                                    } else {
                                                        let r = egui::ComboBox::from_id_salt((s.key.as_str(), self.target)).width(110.0)
                                                            .selected_text(Self::describe(s, cur))
                                                            .show_ui(ui, |ui| {
                                                                for (v, label) in self.offered_values(s, self.target) {
                                                                    let grey = self.option_grey(s, v, self.target, self.menu_shown().as_deref());
                                                                    let shown = match &grey {
                                                                        Some(_) => format!("{label} (greyed)"),
                                                                        None => label,
                                                                    };
                                                                    let text = if grey.is_some() && Some(v) != chosen {
                                                                        RichText::new(shown).color(tone::weak(ui.visuals()))
                                                                    } else {
                                                                        RichText::new(shown)
                                                                    };
                                                                    let resp = ui.selectable_value(&mut chosen, Some(v), text);
                                                                    if let Some((why, _)) = grey {
                                                                        resp.on_hover_text(why);
                                                                    }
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
            if self.doc.as_ref().is_some_and(|d| self.offers_edit_draft(d))
                && linked.iter().any(|l| self.is_draft_unlockable(l, self.target))
                && ui.small_button("Edit draft anyway…")
                    .on_hover_text("Unlock draft definition settings in this file for editing outside Expert mode")
                    .clicked()
            {
                self.open_draft_unlock.set(true);
            }
            if space_after_locked {
                ui.add_space(4.0);
            }
        }
        // a value the camera keeps in more than one record: compact badge + inline switch, full note on hover / ⓘ
        self.copy_badge_ui(ui, linked, editable, actions);
    }

    #[allow(clippy::too_many_arguments)]
    fn activate_button_ui(&self, ui: &mut egui::Ui, sec: usize, slot: Slot, unlock: i64, name: &str, label: &str, framed: bool, actions: &mut Vec<Action>) {
        let btn_lbl = format!("Activate (set {name} to {label})");
        let btn = if framed { egui::Button::new(btn_lbl) } else { egui::Button::new(btn_lbl).small() };
        let lock_why = self.activate_blocked_why(sec, slot, unlock);
        let resp = ui.add_enabled(lock_why.is_none(), btn);
        let resp = if let Some(why) = lock_why { resp.on_disabled_hover_text(why) } else { resp };
        if resp.clicked() {
            actions.push(Action::Set(sec, slot, unlock));
        }
    }

    /// Greyed-out rule banners (`inactive_when`, `inactive_if`, `inactive_rules`, `option_inactive`) rendered compactly or inside frames.
    fn detail_grey_notices_ui(&self, ui: &mut egui::Ui, s: &Setting, editable: bool, framed: bool, actions: &mut Vec<Action>) {
        let menu = self.menu_shown();
        let menu = menu.as_deref();
        if let Some((r, sec, slot, bv)) = self.inactive_when_holds(s, self.target, menu) {
            let draw = |ui: &mut egui::Ui, actions: &mut Vec<Action>| {
                let msg = if framed {
                    format!(
                        "Greyed out on the camera while {} = {}. The value is kept and takes effect when {} changes.",
                        r.name, Self::describe_slot(&self.schema, slot, bv), r.name
                    )
                } else {
                    format!("Greyed out on the camera while {} = {}.", r.name, Self::describe_slot(&self.schema, slot, bv))
                };
                let lbl = RichText::new(msg);
                ui.label(if framed { lbl } else { lbl.small().color(tone::note(ui.visuals())) });
                if editable {
                    if let Some(unlock) = r.unlock.filter(|_| !r.unlock_label.is_empty()) {
                        self.activate_button_ui(ui, sec, slot, unlock, &r.name, &r.unlock_label, framed, actions);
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
        for line in self.grey_lines(s, self.target, menu).into_iter().filter(|l| l.is_rule) {
            let draw = |ui: &mut egui::Ui, actions: &mut Vec<Action>| {
                let lbl = RichText::new(&line.text);
                ui.label(if framed { lbl } else { lbl.small().color(tone::note(ui.visuals())) });
                if let Some((sec, slot, unlock, name, label)) = &line.activate {
                    if editable {
                        self.activate_button_ui(ui, *sec, *slot, *unlock, name, label, framed, actions);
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

    fn visible_sub_choices<'a>(&self, s: &'a Setting, cur: Option<i64>, all: &'a [(Setting, String)]) -> Vec<(&'a Setting, &'a str)> {
        let now = cur.and_then(|v| s.label_for(v));
        all.iter()
            .filter(|(x, o)| Some(o.as_str()) == now || self.changed(x) || self.sub_focus.as_ref() == Some(&x.key))
            .map(|(x, o)| (x, o.as_str()))
            .collect()
    }

    fn is_detail_categorized(&self, section: usize, s: &Setting, cur: Option<i64>) -> bool {
        if self.mode != Mode::Edit || self.edit_range(s).is_some() || s.values.len() < 2
            || (is_ordered_scale(s) && self.beside(s).is_empty() && self.option_pages(s).is_empty() && self.drill_pages(s).is_empty())
        {
            return false;
        }
        let sys = self.system_in(section);
        let shown = |v: i64| Some(v) == cur || (s.offerable(v) && (s.established(v) || self.allow_unobserved) && s.other_system(v, sys.as_deref()).is_none());
        let shown_vals: Vec<(i64, String)> = s.values.iter().filter(|(v, _)| shown(*v)).cloned().collect();
        Self::is_categorized_picker(s, shown_vals.len()) && self.option_categories(&shown_vals).len() >= 2
    }
}

enum InlineStop {
    OptCombo,
    Heading { head_id: egui::Id, default_open: bool },
    Row,
}

struct InlineParamNav<'a> {
    active_stop: Option<usize>,
    activate: bool,
    val_step: i32,
    scroll: &'a mut bool,
    next_cursor: Option<usize>,
}

impl App {
    /// Right-pane hybrid inspector for drillable family rows (`Picture Profile`, `Creative Look`, ...):
    /// top scroll region holds the compact active-value pill grid + status notices; bottom region holds
    /// a sticky `Parameters: [option] [Open in center pane] [Compare all]` bar above an independently scrollable inline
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
            self.detail_panel(ui, tab, group, linked, editable, actions);
            return;
        };
        if drill.is_empty() {
            self.detail_panel(ui, tab, group, linked, editable, actions);
            return;
        }
        let cur = doc.value(self.target, s.slot());
        let orig = doc.original_value(self.target, s.slot());
        let changed = cur != orig;
        let foreign = self.foreign_model(&doc.edited);
        let locked = linked.iter().find_map(|l| self.locked_why(l, self.target));
        let can_edit = editable && s.scalar && cur.is_some() && linked.iter().all(|l| self.shape_ok(l)) && locked.is_none();

        self.detail_sub_kind.set(DetailSubKind::HybridParams);
        let detail_focused = self.mode == Mode::Edit && self.focus == Focus::Detail;
        let top_focused = detail_focused && !self.detail_pane_sub.get();
        let bot_focused = detail_focused && self.detail_pane_sub.get();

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
                Self::with_pane_focus(ui, top_focused, |ui| {
                let top_rect = ui.max_rect();
                if !self.modal_open()
                    && !ui.ctx().memory(|m| m.any_popup_open())
                    && ui.input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|p| top_rect.contains(p)))
                {
                    self.detail_next_focus.set(Some((Focus::Detail, false)));
                }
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
                        let pill_opts: Vec<(i64, String)> = s.values.iter().filter(|(v, _)| shown(*v)).cloned().collect();
                        let rects_id = egui::Id::new(("detail_pill_centers", s.key.as_str(), self.target));
                        let prev_centers: Vec<(f32, f32)> = ui.ctx().data(|d| d.get_temp::<Vec<(f32, f32)>>(rects_id)).unwrap_or_default();
                        let pill_cursor = if top_focused && !pill_opts.is_empty() {
                            let cur_pos = cur.and_then(|c| pill_opts.iter().position(|(v, _)| *v == c));
                            let mut next = self.detail_cursor.get().map(|i| i.min(pill_opts.len() - 1)).or(cur_pos).unwrap_or(0);
                            let dx = self.detail_key_x.replace(0);
                            let dy = self.detail_key_step.replace(0);
                            if dx < 0 {
                                if next == 0 {
                                    self.detail_next_focus.set(Some((Focus::Items, false)));
                                } else {
                                    next -= 1;
                                    self.detail_scroll_cursor.set(true);
                                }
                            } else if dx > 0 {
                                if next + 1 >= pill_opts.len() {
                                    self.detail_next_focus.set(Some((Focus::Detail, true)));
                                    self.detail_sub_cursor.set(Some(0));
                                    self.detail_sub_scroll.set(true);
                                } else {
                                    next += 1;
                                    self.detail_scroll_cursor.set(true);
                                }
                            }
                            if dy != 0 {
                                if prev_centers.len() == pill_opts.len() {
                                    let (cx, cy) = prev_centers[next];
                                    if dy > 0 {
                                        let min_y = prev_centers.iter().filter(|(_, py)| *py > cy + 8.0).map(|(_, py)| *py).fold(f32::INFINITY, f32::min);
                                        if min_y.is_finite() {
                                            if let Some((best, _)) = prev_centers.iter().enumerate()
                                                .filter(|(_, (_, py))| (*py - min_y).abs() <= 10.0)
                                                .min_by(|(_, (ax, _)), (_, (bx, _))| (ax - cx).abs().total_cmp(&(bx - cx).abs()))
                                            {
                                                next = best;
                                                self.detail_scroll_cursor.set(true);
                                            }
                                        } else {
                                            self.detail_next_focus.set(Some((Focus::Detail, true)));
                                            self.detail_sub_cursor.set(Some(0));
                                            self.detail_sub_scroll.set(true);
                                        }
                                    } else {
                                        let max_y = prev_centers.iter().filter(|(_, py)| *py < cy - 8.0).map(|(_, py)| *py).fold(f32::NEG_INFINITY, f32::max);
                                        if max_y.is_finite() {
                                            if let Some((best, _)) = prev_centers.iter().enumerate()
                                                .filter(|(_, (_, py))| (max_y - *py).abs() <= 10.0)
                                                .min_by(|(_, (ax, _)), (_, (bx, _))| (ax - cx).abs().total_cmp(&(bx - cx).abs()))
                                            {
                                                next = best;
                                                self.detail_scroll_cursor.set(true);
                                            }
                                        }
                                    }
                                } else if dy > 0 && next + 1 >= pill_opts.len() {
                                    self.detail_next_focus.set(Some((Focus::Detail, true)));
                                    self.detail_sub_cursor.set(Some(0));
                                    self.detail_sub_scroll.set(true);
                                } else if let Some(ni) = crate::window::keys::step_in(pill_opts.len(), next, dy) {
                                    next = ni;
                                    self.detail_scroll_cursor.set(true);
                                }
                            }
                            self.detail_cursor.set(Some(next));
                            Some(next)
                        } else {
                            if top_focused {
                                let dx = self.detail_key_x.replace(0);
                                let dy = self.detail_key_step.replace(0);
                                if dx < 0 {
                                    self.detail_next_focus.set(Some((Focus::Items, false)));
                                } else if dx > 0 || dy > 0 {
                                    self.detail_next_focus.set(Some((Focus::Detail, true)));
                                    self.detail_sub_cursor.set(Some(0));
                                    self.detail_sub_scroll.set(true);
                                }
                            } else if !bot_focused {
                                let _ = self.detail_key_x.replace(0);
                            }
                            None
                        };
                        let activate_pill = top_focused && self.detail_key_activate.replace(false);
                        let mut centers: Vec<(f32, f32)> = Vec::with_capacity(pill_opts.len());
                        ui.horizontal_wrapped(|ui| {
                            for (pi, &(v, ref label)) in pill_opts.iter().enumerate() {
                                let never = s.never_offered(v);
                                let seen = s.established(v) && never.is_none();
                                let refused = s.refused.contains(&v);
                                let opt_grey = self.option_grey(s, v, self.target, self.menu_shown().as_deref());
                                let dp = drill.iter().find(|d| d.option == *label);
                                let base = match dp {
                                    Some(d) if d.edited > 0 => format!("{label} ·{}", d.edited),
                                    _ => label.clone(),
                                };
                                let base = if opt_grey.is_some() { format!("{base} (greyed)") } else { base };
                                let shown_lbl = if self.show_raw { format!("{base} [{v}]") } else { base };
                                let mut text = RichText::new(shown_lbl);
                                if Some(v) == cur {
                                    text = text.strong().color(if changed { tone::edit(ui.visuals()) } else { ui.visuals().selection.stroke.color });
                                } else if refused {
                                    text = text.color(tone::caution(ui.visuals()));
                                } else if opt_grey.is_some() || !seen {
                                    text = text.color(tone::weak(ui.visuals()));
                                    if !seen { text = text.italics(); }
                                }
                                if foreign.is_some() { text = text.weak(); }
                                let mut hover = s.option_help(v)
                                    .map(|h| format!("{h}\n\n{}", self.help_hover(s.option_help_from_file.contains(&v), &self.schema.help_src)))
                                    .unwrap_or_default();
                                if let Some((why, _)) = &opt_grey {
                                    hover = if hover.is_empty() { why.clone() } else { format!("{hover}\n\n{why}") };
                                }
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
                                let resp = ui.add_enabled(can_edit, egui::SelectableLabel::new(Some(v) == cur, text)).on_hover_text(hover);
                                centers.push((resp.rect.center().x, resp.rect.center().y));
                                if Some(pi) == pill_cursor {
                                    ui.painter().rect_stroke(resp.rect.expand(2.0), 3.0, ui.visuals().selection.stroke, egui::StrokeKind::Inside);
                                    if self.detail_scroll_cursor.replace(false) {
                                        resp.scroll_to_me(None);
                                    }
                                }
                                if resp.clicked() {
                                    self.detail_cursor.set(Some(pi));
                                    self.detail_next_focus.set(Some((Focus::Detail, false)));
                                }
                                if resp.clicked() || (can_edit && activate_pill && Some(pi) == pill_cursor) {
                                    chosen = Some(v);
                                    if dp.is_some() {
                                        self.inspect_opt.borrow_mut().insert(s.key.clone(), label.clone());
                                    }
                                }
                            }
                        });
                        ui.ctx().data_mut(|d| d.insert_temp(rects_id, centers));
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
        let dy = if bot_focused { self.detail_key_step.replace(0) } else { 0 };
        let dx = if bot_focused { self.detail_key_x.replace(0) } else { 0 };
        let mut bot_activate = bot_focused && self.detail_key_activate.replace(false);
        let mut bot_val_step = if bot_focused { self.detail_key_val_step.replace(0) } else { 0 };
        let mut bot_scroll = bot_focused && self.detail_sub_scroll.replace(false);
        if bot_focused && self.detail_sub_cursor.get().unwrap_or(0) == 0 && bot_val_step != 0 && !drill.is_empty() {
            let pos = drill.iter().position(|d| d.option == inspected_opt).unwrap_or(0);
            if let Some(ni) = crate::window::keys::step_in(drill.len(), pos, bot_val_step) {
                inspected_opt = drill[ni].option.clone();
                self.inspect_opt.borrow_mut().insert(s.key.clone(), inspected_opt.clone());
            }
            bot_val_step = 0;
        }

        let sub_rows = self.option_page_rows(group_rows, s, &inspected_opt);
        let sub_lines = self.option_page_lines(&sub_rows);
        let has_inline_folds = sub_lines.iter().any(|l| matches!(l, Line::Heading { depth: 0, .. }));
        let stops = self.collect_inline_stops(ui.ctx(), doc, &s.name, &s.key, &inspected_opt, &sub_rows, &sub_lines, self.inline_fold_cmd.get());
        let mut active_stop: Option<usize> = None;
        let mut open_opt_combo = false;
        if bot_focused {
            let mut cur_stop = self.detail_sub_cursor.get().unwrap_or(0).min(stops.len().saturating_sub(1));
            if dy < 0 && cur_stop == 0 {
                self.detail_next_focus.set(Some((Focus::Detail, false)));
                self.detail_scroll_cursor.set(true);
            } else if dy != 0 {
                cur_stop = crate::window::keys::step_in(stops.len(), cur_stop, dy).unwrap_or(0);
            }
            self.detail_sub_cursor.set(Some(cur_stop));
            match stops.get(cur_stop) {
                Some(InlineStop::OptCombo) => {
                    if dx < 0 {
                        self.detail_next_focus.set(Some((Focus::Detail, false)));
                        self.detail_scroll_cursor.set(true);
                    } else if bot_activate {
                        open_opt_combo = true;
                        bot_activate = false;
                    }
                }
                Some(InlineStop::Heading { head_id, default_open }) => {
                    let mut st = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), *head_id, *default_open);
                    let open = self.inline_fold_cmd.get().unwrap_or_else(|| st.is_open());
                    if bot_activate || (dx > 0 && !open) || (dx < 0 && open) {
                        st.set_open(!open);
                        st.store(ui.ctx());
                        bot_activate = false;
                    } else if dx < 0 {
                        self.detail_next_focus.set(Some((Focus::Detail, false)));
                        self.detail_scroll_cursor.set(true);
                    }
                }
                Some(InlineStop::Row) if dx < 0 => {
                    self.detail_next_focus.set(Some((Focus::Detail, false)));
                    self.detail_scroll_cursor.set(true);
                }
                Some(InlineStop::Row) | None => {}
            }
            active_stop = Some(cur_stop);
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show_inside(ui, |ui| {
                Self::with_pane_focus(ui, bot_focused, |ui| {
                let bot_rect = ui.max_rect();
                if ui.input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|p| bot_rect.contains(p))) {
                    self.detail_next_focus.set(Some((Focus::Detail, true)));
                }
                let hdr_resp = ui.horizontal(|ui| {
                    ui.label(RichText::new("Parameters:").strong());
                    let mut picked_opt = inspected_opt.clone();
                    let cb_resp = egui::ComboBox::from_id_salt(("inline_drill_opt", s.key.as_str(), self.target))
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
                    if cb_resp.response.clicked() {
                        self.detail_next_focus.set(Some((Focus::Detail, true)));
                        self.detail_sub_cursor.set(Some(0));
                    }
                    if open_opt_combo {
                        ui.memory_mut(|m| m.open_popup(cb_resp.response.id.with("popup")));
                    }
                    if picked_opt != inspected_opt {
                        inspected_opt = picked_opt.clone();
                        self.inspect_opt.borrow_mut().insert(s.key.clone(), picked_opt);
                    }
                    if ui.small_button("Open in center pane").on_hover_text("Open all parameters in the center list with full help text").clicked() {
                        *self.open_drill.borrow_mut() = Some((s.key.clone(), s.name.clone(), inspected_opt.clone()));
                    }
                    if ui.small_button("Compare all").on_hover_text(format!("Compare all columns side by side in {fam_title}")).clicked() {
                        *self.open_table.borrow_mut() = Some(fam_title);
                    }
                    cb_resp.response.rect
                });
                if active_stop == Some(0) {
                    ui.painter().rect_stroke(hdr_resp.inner.expand(2.0), 3.0, ui.visuals().selection.stroke, egui::StrokeKind::Inside);
                }
                if has_inline_folds {
                    ui.horizontal_wrapped(|ui| {
                        if ui.small_button("Expand all").on_hover_text("Expand all parameter sections below").clicked() {
                            self.inline_fold_cmd.set(Some(true));
                        }
                        if ui.small_button("Collapse all").on_hover_text("Collapse all parameter sections below").clicked() {
                            self.inline_fold_cmd.set(Some(false));
                        }
                    });
                }
                ui.add_space(4.0);

                egui::ScrollArea::vertical()
                    .id_salt(("detail_params", s.key.as_str(), inspected_opt.as_str()))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if sub_rows.is_empty() {
                            ui.label(RichText::new("No parameters stored for this option.").small().color(tone::weak(ui.visuals())));
                        } else {
                            let mut nav = InlineParamNav {
                                active_stop,
                                activate: bot_activate,
                                val_step: bot_val_step,
                                scroll: &mut bot_scroll,
                                next_cursor: None,
                            };
                            self.inline_param_lines(ui, doc, &s.name, &s.key, &inspected_opt, &sub_rows, &sub_lines, editable, actions, &mut nav);
                            if let Some(idx) = nav.next_cursor {
                                self.detail_next_focus.set(Some((Focus::Detail, true)));
                                self.detail_sub_cursor.set(Some(idx));
                            }
                        }
                        if self.expert_tech_details() || self.expert_record_pages() || self.show_raw || cur.is_some_and(|v| (changed && s.acceptance(v).is_some()) || self.other_system_words(s, v, self.target).is_some()) {
                            ui.add_space(8.0);
                            ui.separator();
                            self.detail_expert_footer_ui(ui, doc, linked, cur, changed, false, actions);
                        }
                    });
                });
            });
    }

    #[allow(clippy::too_many_arguments)]
    fn inline_param_row(
        &self,
        ui: &mut egui::Ui,
        doc: &Doc,
        row: &[Setting],
        label_w: f32,
        editable: bool,
        actions: &mut Vec<Action>,
        focused: bool,
        key_activate: bool,
        key_val_step: i32,
        scroll: &mut bool,
    ) -> bool {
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
        let gauge = self.edit_range(p).and_then(|(lo, hi)| {
            let step = p.step.unwrap_or(1).max(1);
            let cur = doc.value(self.target, p.slot())?;
            gauge_geometry(lo, hi, step).map(|bipolar| (cur, lo, hi, step, bipolar))
        });
        let can_drag_gauge = editable && p.scalar && row.iter().all(|l| self.shape_ok(l)) && self.locked_why(p, self.target).is_none();
        let lbl_resp = ui.allocate_ui_with_layout(
            egui::vec2(label_w, ui.spacing().interact_size.y + if gauge.is_some() { 11.0 } else { 0.0 }),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(label_w);
                ui.spacing_mut().item_spacing.y = 2.0;
                let r = ui.add(egui::Label::new(lbl).wrap().sense(egui::Sense::click())).on_hover_text(hover_parts.join("\n\n"));
                if let Some((cur, lo, hi, step, bipolar)) = gauge {
                    let gw = (label_w - 6.0).clamp(48.0, 128.0);
                    if let Some(next_v) = paint_range_gauge(ui, ("in_g", &p.key, self.target), cur, lo, hi, step, bipolar, gw, can_drag_gauge, edited) {
                        actions.push(Action::Set(self.target, p.slot(), next_v));
                    }
                }
                r
            },
        ).inner;
        let ctrl_resp = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            self.compact_editor_nav(ui, self.target, p, editable, 120.0, actions, key_activate, key_val_step);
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
        }).response;
        let row_rect = lbl_resp.rect.union(ctrl_resp.rect);
        if focused {
            ui.painter().rect_stroke(row_rect.expand(1.5), 3.0, ui.visuals().selection.stroke, egui::StrokeKind::Inside);
            if *scroll {
                *scroll = false;
                lbl_resp.scroll_to_me(None);
            }
        }
        lbl_resp.clicked() || ui.input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|pt| row_rect.contains(pt)))
    }

    #[allow(clippy::too_many_arguments)]
    fn collect_inline_stops(
        &self,
        ctx: &egui::Context,
        doc: &Doc,
        owner_name: &str,
        owner_key: &str,
        option: &str,
        sub_rows: &[Vec<Setting>],
        sub_lines: &[Line],
        fold_cmd: Option<bool>,
    ) -> Vec<InlineStop> {
        let mut stops = vec![InlineStop::OptCombo];
        let mut i = 0usize;
        while i < sub_lines.len() {
            match &sub_lines[i] {
                Line::Heading { label, depth: 0, .. } => {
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
                        let head_id = egui::Id::new(("inline_head", owner_key, option, label.as_str(), i));
                        stops.push(InlineStop::Heading { head_id, default_open: edited_cnt > 0 });
                        let open = fold_cmd.unwrap_or_else(|| egui::collapsing_header::CollapsingState::load_with_default_open(ctx, head_id, edited_cnt > 0).is_open());
                        if open {
                            for l in slice {
                                if let Line::Row { index, .. } = l {
                                    if !self.zebra_inline_skip(doc, owner_name, option, sub_rows, &sub_rows[*index]) {
                                        stops.push(InlineStop::Row);
                                    }
                                }
                            }
                        }
                    }
                    i = end;
                }
                Line::Row { index, .. } => {
                    if !self.zebra_inline_skip(doc, owner_name, option, sub_rows, &sub_rows[*index]) {
                        stops.push(InlineStop::Row);
                    }
                    i += 1;
                }
                _ => i += 1,
            }
        }
        stops
    }

    #[allow(clippy::too_many_arguments)]
    fn inline_param_lines(
        &self,
        ui: &mut egui::Ui,
        doc: &Doc,
        owner_name: &str,
        owner_key: &str,
        option: &str,
        sub_rows: &[Vec<Setting>],
        sub_lines: &[Line],
        editable: bool,
        actions: &mut Vec<Action>,
        nav: &mut InlineParamNav<'_>,
    ) {
        if let Some((is_lower, sv, rv, lv)) = self.zebra_inline_meta(doc, owner_name, option, sub_rows) {
            crate::pages::camera_panels::paint_zebra_ire_card(ui, is_lower, sv, rv, lv);
            ui.add_space(4.0);
        }
        let mut grid_seq = 0usize;
        let mut stop_idx = 1usize;
        let flush_grid = |ui: &mut egui::Ui, rows_buf: &mut Vec<(usize, usize)>, seq: &mut usize, actions: &mut Vec<Action>, nav: &mut InlineParamNav<'_>| {
            if rows_buf.is_empty() {
                return;
            }
            let has_choice = rows_buf.iter().any(|&(idx, _)| {
                let p = &sub_rows[idx][0];
                self.edit_range(p).is_none() && p.values.len() >= 2
            });
            let has_edited = rows_buf.iter().any(|&(idx, _)| sub_rows[idx].iter().any(|l| self.changed(l)));
            let ctrl_w = (if has_choice { 132.0 } else { 104.0 }) + if has_edited { 28.0 } else { 0.0 };
            let label_w = (ui.available_width() - ctrl_w - 14.0).max(110.0);
            let id = ("inline_grid", owner_key, option, *seq);
            *seq += 1;
            egui::Grid::new(id).num_columns(2).striped(true).spacing([8.0, 4.0]).show(ui, |ui| {
                for &(idx, s_idx) in rows_buf.iter() {
                    let focused = nav.active_stop == Some(s_idx);
                    if self.inline_param_row(
                        ui,
                        doc,
                        &sub_rows[idx],
                        label_w,
                        editable,
                        actions,
                        focused,
                        focused && nav.activate,
                        if focused { nav.val_step } else { 0 },
                        nav.scroll,
                    ) {
                        nav.next_cursor = Some(s_idx);
                    }
                    ui.end_row();
                }
            });
            rows_buf.clear();
        };

        let mut i = 0usize;
        let mut flat_buf: Vec<(usize, usize)> = Vec::new();
        while i < sub_lines.len() {
            match &sub_lines[i] {
                Line::Row { index, depth: 0 } => {
                    if !self.zebra_inline_skip(doc, owner_name, option, sub_rows, &sub_rows[*index]) {
                        flat_buf.push((*index, stop_idx));
                        stop_idx += 1;
                    }
                    i += 1;
                }
                Line::Heading { label, depth: 0, .. } => {
                    flush_grid(ui, &mut flat_buf, &mut grid_seq, actions, nav);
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
                        let head_stop = stop_idx;
                        stop_idx += 1;
                        let head_text = if edited_cnt > 0 {
                            RichText::new(format!("{label} ({edited_cnt} edited)")).strong().color(tone::edit(ui.visuals()))
                        } else {
                            RichText::new(format!("{label} ({total})")).strong()
                        };
                        let head_id = egui::Id::new(("inline_head", owner_key, option, label.as_str(), i));
                        let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), head_id, edited_cnt > 0);
                        if let Some(open_cmd) = self.inline_fold_cmd.get() {
                            state.set_open(open_cmd);
                        }
                        let open_now = state.is_open();
                        let row_slots: Vec<(usize, usize)> = if open_now {
                            slice.iter().filter_map(|l| match l {
                                Line::Row { index, .. } => {
                                    let s_idx = stop_idx;
                                    stop_idx += 1;
                                    Some((*index, s_idx))
                                }
                                _ => None,
                            }).collect()
                        } else {
                            Vec::new()
                        };
                        let hdr = state.show_header(ui, |ui| {
                            ui.add(egui::Label::new(head_text).selectable(false))
                        });
                        let (toggle_resp, header_inner, _) = hdr.body(|ui| {
                            let mut slot_pos = 0usize;
                            let mut sub_buf: Vec<(usize, usize)> = Vec::new();
                            for l in slice {
                                match l {
                                    Line::Heading { label: sub_lbl, .. } => {
                                        flush_grid(ui, &mut sub_buf, &mut grid_seq, actions, nav);
                                        ui.label(RichText::new(sub_lbl).small().strong().color(tone::weak(ui.visuals())));
                                    }
                                    Line::Row { index, .. } => {
                                        let s_idx = row_slots.get(slot_pos).map_or(usize::MAX, |(_, s)| *s);
                                        slot_pos += 1;
                                        sub_buf.push((*index, s_idx));
                                    }
                                    _ => {}
                                }
                            }
                            flush_grid(ui, &mut sub_buf, &mut grid_seq, actions, nav);
                        });
                        if nav.active_stop == Some(head_stop) {
                            let hrect = toggle_resp.rect.union(header_inner.response.rect);
                            ui.painter().rect_stroke(hrect.expand(1.5_f32), 3.0_f32, ui.visuals().selection.stroke, egui::StrokeKind::Inside);
                            if *nav.scroll {
                                *nav.scroll = false;
                                header_inner.response.scroll_to_me(None);
                            }
                        }
                        if toggle_resp.clicked() || header_inner.response.clicked() {
                            nav.next_cursor = Some(head_stop);
                        }
                    }
                    i = end;
                }
                Line::Row { index, .. } => {
                    flat_buf.push((*index, stop_idx));
                    stop_idx += 1;
                    i += 1;
                }
                _ => i += 1,
            }
        }
        self.inline_fold_cmd.set(None);
        flush_grid(ui, &mut flat_buf, &mut grid_seq, actions, nav);
    }

    /// Compact stepped dropdown (`[ − ] [ ComboBox ▾ ] [ + ]`) for ordered numeric/stop enums (`is_ordered_scale`),
    /// centering the active value on popup open and supporting `Focus::Detail` stepping + Enter/Space commit.
    #[allow(clippy::too_many_arguments)]
    fn stepped_scale_ui(
        &self,
        ui: &mut egui::Ui,
        section: usize,
        s: &Setting,
        (cur, orig): (Option<i64>, Option<i64>),
        can_edit: bool,
        weak: bool,
    ) -> Option<i64> {
        let sys = self.system_in(section);
        let shown = |v: i64| {
            Some(v) == cur
                || (s.offerable(v)
                    && (s.established(v) || self.allow_unobserved)
                    && s.other_system(v, sys.as_deref()).is_none())
        };
        let opts: Vec<(i64, String)> = s.values.iter().filter(|(v, _)| shown(*v)).cloned().collect();
        if opts.is_empty() {
            return None;
        }
        let cur_idx = cur.and_then(|c| opts.iter().position(|(v, _)| *v == c));
        let in_focus = self.mode == Mode::Edit
            && self.focus == Focus::Detail
            && !self.detail_pane_sub.get()
            && !ui.ctx().memory(|m| m.any_popup_open());
        let cursor_idx = if in_focus {
            let base = self.detail_cursor.get().map(|i| i.min(opts.len() - 1)).or(cur_idx).unwrap_or(0);
            let step = self.detail_key_step.replace(0);
            let next = crate::window::keys::step_in(opts.len(), base, step);
            self.detail_cursor.set(next);
            self.detail_scroll_cursor.set(false);
            next
        } else {
            None
        };
        let activate = in_focus && self.detail_key_activate.replace(false);
        let mut chosen: Option<i64> = None;
        let step_down_ok = can_edit && cur_idx.is_some_and(|i| i > 0);
        let step_up_ok = can_edit && cur_idx.is_some_and(|i| i + 1 < opts.len());
        let selected_label = cur_idx
            .map(|i| {
                let l = &opts[i].1;
                if self.show_raw { format!("{l} [{}]", opts[i].0) } else { l.clone() }
            })
            .unwrap_or_else(|| Self::describe(s, cur));

        let h = stepper_height(ui);
        let resp = ui.scope(|ui| {
            ui.spacing_mut().interact_size.y = h;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.set_min_height(h);
                if named(ui.add_enabled(step_down_ok, egui::Button::new(" − ").min_size(egui::vec2(h, h))), &format!("{}: previous value", s.name)).clicked() {
                    if let Some(i) = cur_idx.filter(|&i| i > 0) {
                        chosen = Some(opts[i - 1].0);
                    }
                }
            let cur_frame = ui.ctx().cumulative_pass_nr();
            let pop_key = ui.id().with(("scale_pop_scroll", section, s.key.as_str()));
            let need_scroll = {
                let (last_frame, scrolled) = ui.ctx().data(|d| d.get_temp::<(u64, bool)>(pop_key)).unwrap_or((0, false));
                last_frame + 1 < cur_frame || !scrolled
            };
            let combo_w = (ui.available_width() - 72.0).clamp(130.0, 230.0);
            ui.add_enabled_ui(can_edit, |ui| {
                egui::ComboBox::from_id_salt(("scale_combo", s.key.as_str(), section))
                    .width(combo_w)
                    .selected_text(selected_label.as_str())
                    .show_ui(ui, |ui| {
                        for &(v, ref label) in &opts {
                            let never = s.never_offered(v);
                            let seen = s.established(v) && never.is_none();
                            let refused = s.refused.contains(&v);
                            let changed = cur != orig;
                            let disp = if self.show_raw { format!("{label}  [{v}]") } else { label.clone() };
                            let mut text = RichText::new(disp);
                            if Some(v) == cur {
                                text = text.strong().color(if changed { tone::edit(ui.visuals()) } else { ui.visuals().selection.stroke.color });
                            } else if refused {
                                text = text.color(tone::caution(ui.visuals()));
                            } else if !seen {
                                text = text.color(tone::weak(ui.visuals())).italics();
                            }
                            if weak { text = text.weak(); }
                            let r = ui.horizontal(|ui| {
                                let r = ui.selectable_label(Some(v) == cur, text);
                                if changed && Some(v) == orig {
                                    ui.label(RichText::new("   ↑ original").small().color(tone::note(ui.visuals())));
                                }
                                r
                            }).inner;
                            if need_scroll && Some(v) == cur {
                                r.scroll_to_me(Some(egui::Align::Center));
                            }
                            if r.clicked() {
                                chosen = Some(v);
                            }
                        }
                        ui.ctx().data_mut(|d| d.insert_temp(pop_key, (cur_frame, true)));
                    });
            });
                if named(ui.add_enabled(step_up_ok, egui::Button::new(" + ").min_size(egui::vec2(h, h))), &format!("{}: next value", s.name)).clicked() {
                    if let Some(i) = cur_idx.filter(|&i| i + 1 < opts.len()) {
                        chosen = Some(opts[i + 1].0);
                    }
                }
            }).response
        }).inner;
        if in_focus {
            ui.painter().rect_stroke(resp.rect.expand(2.0), 3.0, ui.visuals().selection.stroke, egui::StrokeKind::Inside);
            if let Some(ci) = cursor_idx {
                if Some(ci) != cur_idx {
                    ui.label(RichText::new(format!("Preview: {}  (Enter/Space to apply)", opts[ci].1)).small().color(tone::note(ui.visuals())));
                }
                if activate && can_edit {
                    chosen = Some(opts[ci].0);
                }
            }
        }
        ui.label(RichText::new(format!("{} values (use − / + or dropdown)", opts.len())).small().color(tone::weak(ui.visuals())));
        chosen
    }

    /// The selected setting: where it is, its options (listed like the camera's picker),
    /// and the original / compare values. `linked` holds every record that stores this
    /// setting; the first one drives the display and the others follow it.
    pub(crate) fn detail_panel(&self, ui: &mut egui::Ui, tab: &str, group: &str, linked: &[Setting], editable: bool, actions: &mut Vec<Action>) {
        let s = &linked[0];
        let cur_probe = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
        let mut all_subs = self.beside(s);
        if self.camera_layout() {
            all_subs.retain(|(x, _)| !self.is_family(x));
        }
        let has_subs = self.doc.is_some()
            && s.text.is_none()
            && self.edit_range_in(self.target, s).is_none()
            && s.values.len() >= 2
            && !self.visible_sub_choices(s, cur_probe, &all_subs).is_empty();
        let is_cat = !has_subs && self.doc.is_some() && s.text.is_none() && self.is_detail_categorized(self.target, s, cur_probe);
        let sub_kind = if has_subs {
            DetailSubKind::SubChoices
        } else if is_cat {
            DetailSubKind::Categorized
        } else {
            DetailSubKind::None
        };
        self.detail_sub_kind.set(sub_kind);
        if sub_kind == DetailSubKind::None && self.detail_pane_sub.get() {
            self.detail_pane_sub.set(false);
        }
        let detail_focused = self.mode == Mode::Edit && self.focus == Focus::Detail;
        let top_focused = match sub_kind {
            DetailSubKind::None => detail_focused,
            DetailSubKind::SubChoices => detail_focused && !self.detail_pane_sub.get(),
            DetailSubKind::Categorized | DetailSubKind::HybridParams => true,
        };
        let has_nav_controls = sub_kind != DetailSubKind::None
            || (s.text.is_none() && (self.edit_range_in(self.target, s).is_some() || s.values.len() >= 2));
        let detail_rect = ui.max_rect();
        if has_nav_controls
            && sub_kind != DetailSubKind::Categorized
            && !self.modal_open()
            && !ui.ctx().memory(|m| m.any_popup_open())
            && ui.input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|p| detail_rect.contains(p)))
        {
            self.detail_next_focus.set(Some((Focus::Detail, false)));
        }
        Self::pane_focus_bar(ui, sub_kind != DetailSubKind::Categorized && top_focused);
        Self::with_muted_selection(ui, top_focused, |ui| {
        // Sticky top header: setting name, badges, notices, and pinned current value + Revert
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
                    (Some(p), None) if p.is_unverified() => {
                        ui.label(RichText::new(s.proof_badge().0).small().color(tone::caution(ui.visuals())))
                            .on_hover_text("Draft definition entry: the meaning comes from firmware extraction and has not yet been proved by choosing each option in the camera's own menu");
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
        });
        let Some(doc) = &self.doc else {
            Self::with_muted_selection(ui, top_focused, |ui| {
                self.not_offered_ui(ui, s);
                if !s.display_rule.is_empty() {
                    ui.label(RichText::new(format!("Shown differently on the camera: {}", s.display_rule)).small().color(tone::weak(ui.visuals())));
                }
            });
            ui.label("Open a settings file to see and edit this value.");
            return;
        };
        let cur = doc.value(self.target, s.slot());
        let orig = doc.original_value(self.target, s.slot());
        let changed = cur != orig;
        ui.add_space(4.0);

        let foreign = self.foreign_model(&doc.edited);
        let locked = linked.iter().find_map(|l| self.locked_why(l, self.target));
        Self::with_muted_selection(ui, top_focused, |ui| {
            if let Some(_rule) = &s.text {
                let cur_text = doc.edited.sections.get(self.target).and_then(|sec| sec.get(s.id)).and_then(|r| r.text()).unwrap_or_default();
                let orig_text = doc.original.sections.get(self.target).and_then(|sec| sec.get(s.id)).and_then(|r| r.text()).unwrap_or_default();
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Current:").small().color(tone::weak(ui.visuals())));
                    let mut t = RichText::new(if cur_text.is_empty() { "—" } else { cur_text.as_str() }).strong();
                    if cur_text != orig_text {
                        t = t.color(tone::edit(ui.visuals()));
                    }
                    ui.label(t);
                    if cur_text != orig_text && ui.add_enabled(editable, egui::Button::new("Revert").small())
                        .on_hover_text(format!("Revert to {orig_text}"))
                        .on_disabled_hover_text("View only: this file cannot be edited, so nothing is reverted.")
                        .clicked()
                    {
                        actions.push(Action::Revert(self.target, (s.id, None)));
                    }
                });
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Current:").small().color(tone::weak(ui.visuals())));
                    let cur_shown = if !s.scalar && s.index.is_none() && cur.is_none() {
                        Self::describe_in_set(&doc.edited, self.target, s)
                    } else {
                        Self::describe(s, cur)
                    };
                    let mut t = RichText::new(cur_shown).strong();
                    if changed {
                        t = t.color(tone::edit(ui.visuals()));
                    }
                    ui.label(t);
                    if changed && ui.add_enabled(editable, egui::Button::new("Revert").small())
                        .on_hover_text(format!("Revert to {}", Self::describe(s, orig)))
                        .on_disabled_hover_text("View only: this file cannot be edited, so nothing is reverted.")
                        .clicked()
                    {
                        actions.extend(self.revert_actions(std::slice::from_ref(s), self.target));
                    }
                });
            }
            ui.separator();
        });

        // Scrollable bottom editor
        egui::ScrollArea::vertical()
            .id_salt(("detail_scroll", s.key.as_str()))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                Self::with_muted_selection(ui, top_focused, |ui| {
                    // the values its menus never offer, and a factory value the camera writes itself, one line per reason
                    self.not_offered_ui(ui, s);
                    if !s.display_rule.is_empty() {
                        ui.label(RichText::new(format!("Shown differently on the camera: {}", s.display_rule)).small().color(tone::weak(ui.visuals())));
                    }
                    self.detail_grey_notices_ui(ui, s, editable, true, actions);
                    self.detail_access_notices_ui(ui, linked, editable, foreign.as_deref(), locked.as_ref(), true, actions);
                    self.unnamed_line(ui, s, cur);
                });
                if let Some(rule) = &s.text {
                    Self::with_muted_selection(ui, top_focused, |ui| {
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
                    });
                } else {
                    let mut chosen = cur;
                    let can_edit = editable && s.scalar && cur.is_some() && linked.iter().all(|l| self.shape_ok(l)) && locked.is_none();
                    if let (Some((lo, hi)), Some(mut v)) = (self.edit_range_in(self.target, s), cur) {
                        Self::with_muted_selection(ui, top_focused, |ui| {
                        // numeric setting with a known range: only values the camera can produce
                        let step = s.step.unwrap_or(1).max(1);
                        if self.mode == Mode::Edit && self.focus == Focus::Detail && !ui.ctx().memory(|m| m.any_popup_open()) {
                            let d = self.detail_key_step.replace(0);
                            if can_edit && d != 0 {
                                let next = (v as i128).saturating_sub((d as i128) * (step as i128));
                                v = next.clamp(lo as i128, hi as i128) as i64;
                            }
                            self.detail_scroll_cursor.set(false);
                            self.detail_key_activate.set(false);
                        }
                        ui.add_enabled_ui(can_edit, |ui| {
                            let h = stepper_height(ui);
                            ui.scope(|ui| {
                                ui.spacing_mut().interact_size.y = h;
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    ui.set_min_height(h);
                                    if named(ui.add_enabled(v.saturating_sub(step) >= lo, egui::Button::new(" − ").min_size(egui::vec2(h, h))), &format!("{}: one step down", s.name)).clicked() {
                                        v = v.saturating_sub(step);
                                    }
                                    named(ui.add(number_box(s, &mut v, lo, hi, step)), &s.name);
                                    if named(ui.add_enabled(v.saturating_add(step) <= hi, egui::Button::new(" + ").min_size(egui::vec2(h, h))), &format!("{}: one step up", s.name)).clicked() {
                                        v = v.saturating_add(step);
                                    }
                                });
                            });
                        });
                        ui.label(RichText::new(range_words(s, lo, hi, step)).small().color(tone::weak(ui.visuals())));
                        let mut final_v = snap_to_step(v, lo, hi, step);
                        if let Some(bipolar) = gauge_geometry(lo, hi, step) {
                            let gw = ui.available_width().clamp(90.0, 190.0);
                            if let Some(next_v) = paint_range_gauge(ui, ("det_g", &s.key, self.target), final_v, lo, hi, step, bipolar, gw, can_edit, Some(final_v) != orig) {
                                final_v = next_v;
                            }
                        }
                        chosen = Some(final_v);
                        if let Some(af) = self.resolve_af_frame_pair(doc, self.target, s) {
                            crate::pages::camera_panels::af_frame_canvas_ui(ui, &af, editable, self.target, actions);
                        }
                        });
                    } else if s.scalar && s.values.len() >= 2 {
                        Self::with_muted_selection(ui, top_focused, |ui| {
                        let hidden = s.hidden_unproved(self.allow_unobserved);
                        if hidden > 0 && self.expert_tech_details() {
                            ui.label(RichText::new(hidden_words(hidden)).small().color(tone::weak(ui.visuals())));
                        }
                        if is_ordered_scale(s)
                            && self.beside(s).is_empty()
                            && self.option_pages(s).is_empty()
                            && self.drill_pages(s).is_empty()
                        {
                            if let Some(v) = self.stepped_scale_ui(ui, self.target, s, (cur, orig), can_edit, foreign.is_some()) {
                                chosen = Some(v);
                            }
                        } else if let Some((v, _)) = self.option_choice_ui(ui, self.target, s, (cur, orig), can_edit, foreign.is_some()) {
                            chosen = Some(v);
                            if sub_kind == DetailSubKind::SubChoices {
                                self.detail_next_focus.set(Some((Focus::Detail, false)));
                            }
                        }
                        if chosen == cur {
                            let offered = self.offered_values(s, self.target);
                            if let Some(v) = crate::pages::camera_panels::touch_pad_area_ui(ui, s, &offered, cur, can_edit) {
                                chosen = Some(v);
                            } else if let Some(v) = crate::pages::camera_panels::bracket_2d_matrix_ui(ui, &s.key, &offered, cur, can_edit) {
                                chosen = Some(v);
                            }
                        }
                        });
                        if has_subs {
                            ui.add_space(6.0);
                            Self::with_pane_focus(ui, detail_focused && self.detail_pane_sub.get(), |ui| {
                                self.sub_choice_ui(ui, s, cur, editable, actions);
                            });
                        } else {
                            self.sub_choice_ui(ui, s, cur, editable, actions);
                        }
                    } else {
                        if top_focused {
                            self.detail_key_step.set(0);
                            self.detail_scroll_cursor.set(false);
                            self.detail_key_activate.set(false);
                        }
                        let arr_rec = (!s.scalar && s.index.is_none() && s.text.is_none())
                            .then(|| doc.edited.sections.get(self.target).and_then(|sec| sec.get(s.id)))
                            .flatten()
                            .filter(|rec| rec.count > 1);
                        let arr_can_edit = editable && locked.is_none() && linked.iter().all(|l| self.shape_ok(l));
                        if let Some(rec) = arr_rec {
                            if s.row.first().map(String::as_str) == Some("Preset Focus/Zoom") {
                                self.preset_focus_zoom_ui(ui, doc, s, rec, arr_can_edit, actions);
                            } else if matches!(rec.elem_size, 1 | 2 | 4 | 8) {
                                self.array_slots_ui(ui, doc, s, rec, arr_can_edit, actions, None);
                            } else {
                                Self::with_muted_selection(ui, top_focused, |ui| {
                                    let cur_shown = Self::describe_in_set(&doc.edited, self.target, s);
                                    ui.label(RichText::new(cur_shown).strong());
                                    ui.label(RichText::new("Can't be changed here: only one value is known.").small().color(tone::weak(ui.visuals())));
                                });
                            }
                        } else {
                            Self::with_muted_selection(ui, top_focused, |ui| {
                                let cur_shown = if !s.scalar && s.index.is_none() && cur.is_none() {
                                    Self::describe_in_set(&doc.edited, self.target, s)
                                } else {
                                    Self::describe(s, cur)
                                };
                                ui.label(RichText::new(cur_shown).strong());
                                ui.label(RichText::new("Can't be changed here: only one value is known.").small().color(tone::weak(ui.visuals())));
                                if let Some(af) = self.resolve_af_frame_pair(doc, self.target, s) {
                                    crate::pages::camera_panels::af_frame_canvas_ui(ui, &af, false, self.target, actions);
                                }
                            });
                        }
                    }
                    // its other records follow it (`apply`)
                    if chosen != cur {
                        if let Some(v) = chosen {
                            actions.push(Action::Set(self.target, s.slot(), v));
                        }
                    }
                    Self::with_muted_selection(ui, top_focused, |ui| {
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
                    });
                    if matches!(s.row.first().map(String::as_str), Some("Focus Area" | "AF Area Registration")) {
                        Self::with_muted_selection(ui, top_focused, |ui| {
                            ui.add_space(8.0);
                            self.focus_area_orientations_ui(ui, doc, s, editable, actions);
                        });
                    }
                    Self::with_muted_selection(ui, top_focused, |ui| {
                        self.hold_companion_detail_ui(ui, doc, s, editable, actions);
                    });
                    let cam_grp = menu_rows::camera_group(s);
                    if (cam_grp == "Dial Customize" || s.name.starts_with("My Dial"))
                        && s.copy_of.is_none()
                        && s.copies.is_empty()
                        && s.row_icons.iter().flatten().next().is_none()
                        && s.row_menus.len() >= 2
                    {
                        Self::with_muted_selection(ui, top_focused, |ui| {
                            ui.add_space(4.0);
                            ui.label(RichText::new("Camera-wide setting: applies across Still, Movie, and S&Q modes.").small().color(tone::weak(ui.visuals())));
                        });
                    }
                }

                Self::with_muted_selection(ui, top_focused, |ui| {
                    ui.add_space(12.0);
                    self.detail_expert_footer_ui(ui, doc, linked, cur, changed, true, actions);
                });
            });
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
        self.option_choice_ui_for(ui, Src::A, section, s, (cur, orig), can_edit, weak)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn option_choice_ui_for(&self, ui: &mut egui::Ui, src: Src, section: usize, s: &Setting, (cur, orig): (Option<i64>, Option<i64>), can_edit: bool, weak: bool) -> Option<(i64, bool)> {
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
        let sys = self.system_in_src(src, section);
        let shown = |v: i64| Some(v) == cur || (s.offerable(v) && (s.established(v) || self.allow_unobserved) && s.other_system(v, sys.as_deref()).is_none());
        let shown_vals: Vec<(i64, String)> = s.values.iter().filter(|(v, _)| shown(*v)).cloned().collect();
        let offered_total = shown_vals.len();
        let in_edit_detail = self.mode == Mode::Edit && !ui.ctx().memory(|m| m.any_popup_open());
        let use_categorized = in_edit_detail && Self::is_categorized_picker(s, offered_total);
        let cats = if use_categorized { self.option_categories(&shown_vals) } else { Vec::new() };
        let use_categorized = use_categorized && cats.len() >= 2;
        let cat_id = egui::Id::new(("detail_opt_cat", s.key.as_str()));
        let mut cat_sel: Option<String> = if use_categorized {
            ui.ctx().data(|d| d.get_temp::<Option<String>>(cat_id)).flatten().filter(|c| cats.iter().any(|(x, _)| x == c))
        } else {
            None
        };
        let cat_focused = in_edit_detail && self.focus == Focus::Detail && !self.detail_pane_sub.get() && use_categorized;
        if cat_focused {
            let total_cats = 1 + cats.len();
            let cur_cat = cat_sel.as_ref().and_then(|c| cats.iter().position(|(x, _)| x == c)).map_or(0, |i| i + 1);
            let step = self.detail_key_step.replace(0);
            let act = self.detail_key_activate.replace(false);
            self.detail_key_x.set(0);
            self.detail_key_val_step.set(0);
            if step != 0 {
                if let Some(next_i) = crate::window::keys::step_in(total_cats, cur_cat, step) {
                    cat_sel = if next_i == 0 { None } else { Some(cats[next_i - 1].0.clone()) };
                    ui.ctx().data_mut(|d| d.insert_temp(cat_id, cat_sel.clone()));
                    self.detail_cursor.set(None);
                }
            } else if act {
                self.detail_next_focus.set(Some((Focus::Detail, true)));
                self.detail_cursor.set(Some(0));
            }
        }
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
        let allowed_vals: Option<std::collections::HashSet<i64>> = if use_categorized {
            cat_sel.as_ref().and_then(|c| cats.iter().find(|(name, _)| name == c)).map(|(_, idxs)| {
                idxs.iter().map(|&i| shown_vals[i].0).collect()
            })
        } else {
            None
        };
        let matches_opt = |v: i64, lab: &str| {
            let cat_ok = allowed_vals.as_ref().is_none_or(|set| set.contains(&v));
            let query_ok = opt_query.is_empty() || lab.to_ascii_lowercase().contains(&opt_query)
                || (allowed_vals.is_none() && Some(v) == cur);
            cat_ok && query_ok
        };
        let mut vis_count = 0usize;
        let mut active_pos: Option<usize> = None;
        if let Some(tree) = s.option_tree() {
            for node in tree {
                if let Some(v) = node.value {
                    let lab = s.label_for(v).unwrap_or(&node.label);
                    if shown(v) && matches_opt(v, lab) {
                        if Some(v) == cur && active_pos.is_none() {
                            active_pos = Some(vis_count);
                        }
                        vis_count += 1;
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
                if here && active_pos.is_none() {
                    active_pos = Some(vis_count);
                }
                vis_count += 1;
                if here {
                    for (v, label) in &subs {
                        if matches_opt(*v, label) {
                            if Some(*v) == cur {
                                active_pos = Some(vis_count);
                            }
                            vis_count += 1;
                        }
                    }
                }
            }
        } else {
            for (v, label) in &s.values {
                if shown(*v) && matches_opt(*v, label) {
                    if Some(*v) == cur && active_pos.is_none() {
                        active_pos = Some(vis_count);
                    }
                    vis_count += 1;
                }
            }
        }
        let in_cmp_picker = self.mode == Mode::Compare
            && self.cmp_picker_id.get().is_some_and(|id| ui.ctx().memory(|m| m.is_popup_open(id)))
            && !typing(ui.ctx());
        let opts_pane_focused = in_edit_detail
            && self.focus == Focus::Detail
            && if use_categorized { self.detail_pane_sub.get() } else { !self.detail_pane_sub.get() };
        let focus_opts = (opts_pane_focused || in_cmp_picker) && vis_count > 0;
        let cursor_pos = if focus_opts {
            let base = self.detail_cursor.get().map(|i| i.min(vis_count - 1)).or(active_pos).unwrap_or(0);
            let step = self.detail_key_step.replace(0);
            if !use_categorized
                && in_edit_detail
                && self.detail_sub_kind.get() == DetailSubKind::SubChoices
                && step > 0
                && base + 1 >= vis_count
            {
                self.detail_next_focus.set(Some((Focus::Detail, true)));
                self.detail_sub_cursor.set(Some(0));
                self.detail_sub_scroll.set(true);
                Some(base)
            } else {
                let next = crate::window::keys::step_in(vis_count, base, step);
                self.detail_cursor.set(next);
                next
            }
        } else {
            None
        };
        let activate_cursor = focus_opts && self.detail_key_activate.replace(false);
        let scroll_cursor = focus_opts && self.detail_scroll_cursor.replace(false);
        let popup_open = !in_edit_detail && ui.ctx().memory(|m| m.any_popup_open());
        let pop_scroll_key = ui.id().with(("opt_pop_scroll", section, s.key.as_str()));
        let cur_frame = ui.ctx().cumulative_pass_nr();
        let need_pop_scroll = popup_open && {
            let (last_frame, scrolled) = ui.ctx().data(|d| d.get_temp::<(u64, bool)>(pop_scroll_key)).unwrap_or((0, false));
            last_frame + 1 < cur_frame || !scrolled
        };
        let option_line = |ui: &mut egui::Ui, v: i64, label: &str, opt_idx: usize| -> bool {
            // a value the menus never offer is listed only while the file holds it, and says why
            let never = s.never_offered(v);
            let seen = s.established(v) && never.is_none();
            let refused = s.refused.contains(&v);
            let opt_grey = self.option_grey_for(src, s, v, section, self.menu_shown().as_deref());
            let limit_blocked = can_edit.then(|| self.limit_move_blocked_why_for(src, section, s, v)).flatten();
            let subs = opens(label);
            let dp = drill.iter().find(|d| d.option == label);
            let page = menu_rows::page_for(&pages, label);
            let named = if subs.is_empty() && page.is_none() { label.to_string() } else { format!("{label}  ›") };
            let shown = if opt_grey.is_some() { format!("{named} (greyed)") } else { named };
            let mut text = RichText::new(if self.show_raw { format!("{shown}  [{v}]") } else { shown });
            if Some(v) == cur {
                text = text.strong().color(if changed { tone::edit(ui.visuals()) } else { ui.visuals().selection.stroke.color });
            } else if refused {
                text = text.color(tone::caution(ui.visuals()));
            } else if opt_grey.is_some() || limit_blocked.is_some() || !seen {
                text = text.color(tone::weak(ui.visuals()));
                if !seen { text = text.italics(); }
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
            let hover = match &opt_grey {
                Some((why, _)) => if hover.is_empty() { why.clone() } else { format!("{hover}\n\n{why}") },
                None => hover,
            };
            let hover = match &limit_blocked {
                Some(why) => if hover.is_empty() { why.clone() } else { format!("{hover}\n\n{why}") },
                None => hover,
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
            let is_cursor = Some(opt_idx) == cursor_pos;
            if is_cursor {
                ui.painter().rect_stroke(resp.rect.expand(2.0), 3.0, ui.visuals().selection.stroke, egui::StrokeKind::Inside);
                if scroll_cursor {
                    resp.scroll_to_me(None);
                }
            }
            if Some(v) == cur {
                if in_edit_detail && !self.detail_scrolled.get() {
                    resp.scroll_to_me(Some(egui::Align::Center));
                    self.detail_scrolled.set(true);
                } else if need_pop_scroll {
                    resp.scroll_to_me(Some(egui::Align::Center));
                }
            }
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
            resp.clicked() || (can_edit && activate_cursor && is_cursor)
        };
        let mut opt_idx = 0usize;
        if let Some(tree) = s.option_tree() {
            // as the camera lays them out: the main options, and under the one the value belongs to, its choices
            let offered: Vec<i64> = s.values.iter().map(|(v, _)| *v).filter(|&v| shown(v)).collect();
            for node in tree {
                if let Some(v) = node.value {
                    let lab = s.label_for(v).unwrap_or(&node.label);
                    if shown(v) && matches_opt(v, lab) {
                        let idx = opt_idx;
                        opt_idx += 1;
                        if option_line(ui, v, lab, idx) {
                            pick = Some((v, true));
                        }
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
                let idx = opt_idx;
                opt_idx += 1;
                let mut text = RichText::new(&node.label);
                if here {
                    text = text.strong().color(if changed { tone::edit(ui.visuals()) } else { ui.visuals().selection.stroke.color });
                }
                if weak { text = text.weak(); }
                let hover = if here { String::new() } else {
                    format!("Has a choice of its own: {}", subs.iter().map(|(_, l)| l.as_str()).collect::<Vec<_>>().join(", "))
                };
                let resp = ui.add_enabled(can_edit, egui::SelectableLabel::new(here, text)).on_hover_text(hover);
                let is_cursor = Some(idx) == cursor_pos;
                if is_cursor {
                    ui.painter().rect_stroke(resp.rect.expand(2.0), 3.0, ui.visuals().selection.stroke, egui::StrokeKind::Inside);
                    if scroll_cursor {
                        resp.scroll_to_me(None);
                    }
                }
                if here && !subs.iter().any(|(v, _)| Some(*v) == cur && matches_opt(*v, s.label_for(*v).unwrap_or(""))) {
                    if in_edit_detail && !self.detail_scrolled.get() {
                        resp.scroll_to_me(Some(egui::Align::Center));
                        self.detail_scrolled.set(true);
                    } else if need_pop_scroll {
                        resp.scroll_to_me(Some(egui::Align::Center));
                    }
                }
                if let Some(o) = orig.filter(|&o| changed && !here && node.holds(o)) {
                    let was = node.options.iter().find(|(v, _)| *v == o).map_or(String::new(), |(_, l)| format!(": {l}"));
                    ui.label(RichText::new(format!("   ↑ original{was}")).small().color(tone::note(ui.visuals())));
                }
                if resp.clicked() || (can_edit && activate_cursor && is_cursor) {
                    pick = node.pick(cur, &offered).map(|v| (v, false));
                }
                if here {
                    ui.indent(("option_tree", &node.label), |ui| {
                        for (v, label) in &subs {
                            if matches_opt(*v, label) {
                                let sub_idx = opt_idx;
                                opt_idx += 1;
                                if option_line(ui, *v, label, sub_idx) {
                                    pick = Some((*v, true));
                                }
                            }
                        }
                    });
                }
            }
        } else if use_categorized {
            let list_h = ui.available_height().clamp(210.0, 380.0);
            let mut next_cat = cat_sel.clone();
            let v = ui.visuals().clone();
            ui.horizontal_top(|ui| {
                Self::with_pane_focus(ui, cat_focused, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(126.0);
                        let all_r = ui.selectable_label(cat_sel.is_none(), format!("All ({offered_total})"));
                        if cat_focused && cat_sel.is_none() {
                            ui.painter().rect_stroke(all_r.rect, 3.0_f32, egui::Stroke::new(1.0_f32, ui.visuals().selection.stroke.color), egui::StrokeKind::Inside);
                        }
                        if all_r.clicked() {
                            next_cat = None;
                            self.detail_cursor.set(None);
                            self.detail_next_focus.set(Some((Focus::Detail, false)));
                        }
                        for (cat, idxs) in &cats {
                            let has_cur = cur.is_some_and(|cv| idxs.iter().any(|&i| shown_vals[i].0 == cv));
                            let ink = if cat == "Other" { tone::weak(&v) } else { tab_ink(&v, &self.schema.camera, cat) };
                            let suffix = if has_cur { " ●" } else { "" };
                            let lbl = RichText::new(format!("{cat} ({}){suffix}", idxs.len())).small().color(ink);
                            let selected = cat_sel.as_deref() == Some(cat.as_str());
                            let r = ui.selectable_label(selected, lbl);
                            if cat_focused && selected {
                                ui.painter().rect_stroke(r.rect, 3.0_f32, egui::Stroke::new(1.0_f32, ui.visuals().selection.stroke.color), egui::StrokeKind::Inside);
                            }
                            if r.clicked() {
                                next_cat = Some(cat.clone());
                                self.detail_cursor.set(None);
                                self.detail_next_focus.set(Some((Focus::Detail, false)));
                            }
                        }
                    });
                });
                ui.separator();
                let right_focused = in_edit_detail && self.focus == Focus::Detail && self.detail_pane_sub.get();
                let right_r = Self::with_pane_focus(ui, right_focused, |ui| {
                ui.vertical(|ui| {
                    egui::ScrollArea::vertical()
                        .id_salt(("detail_opt_cat_list", s.key.as_str()))
                        .max_height(list_h)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            let mut drawn = 0usize;
                            for (v_opt, label) in &s.values {
                                if shown(*v_opt) && matches_opt(*v_opt, label) {
                                    let idx = opt_idx;
                                    opt_idx += 1;
                                    drawn += 1;
                                    if option_line(ui, *v_opt, label, idx) {
                                        pick = Some((*v_opt, true));
                                    }
                                }
                            }
                            if drawn == 0 {
                                ui.label(RichText::new("No matching options in this category.").small().color(tone::weak(&v)));
                            }
                        });
                })
                });
                if in_edit_detail && ui.rect_contains_pointer(right_r.response.rect) && ui.ctx().input(|i| i.pointer.primary_clicked()) {
                    self.detail_next_focus.set(Some((Focus::Detail, true)));
                }
            });
            if next_cat != cat_sel {
                cat_sel = next_cat;
                ui.ctx().data_mut(|d| d.insert_temp(cat_id, cat_sel));
            }
        } else {
            for (v, label) in &s.values {
                if shown(*v) && matches_opt(*v, label) {
                    let idx = opt_idx;
                    opt_idx += 1;
                    if option_line(ui, *v, label, idx) {
                        pick = Some((*v, true));
                    }
                }
            }
        }
        if popup_open {
            ui.ctx().data_mut(|d| d.insert_temp(pop_scroll_key, (cur_frame, true)));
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
        let group = menu_rows::camera_group(s);
        match s.shown_in.as_deref().filter(|m| self.menu_named(m).is_some()) {
            Some(m) => {
                let listed = self.listed(m, &self.bind_for(self.target));
                let in_set = self.target != 0;
                let in_entry = self.in_entry(Some(&tab));
                listed.rows.iter()
                    .filter(|o| self.listed_row_visible(o, in_set, &in_entry) && menu_rows::camera_group(o) == group)
                    .cloned()
                    .collect()
            }
            None => self.settings_in(self.target, Some(&tab))
                .filter(|o| menu_rows::camera_group(o) == group)
                .cloned()
                .collect(),
        }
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
        let visible: Vec<&(Setting, String)> = subs
            .iter()
            .filter(|(x, o)| {
                let is_redundant_global_gm = self.target > 0
                    && !self.expert_tech_details()
                    && self.sub_focus.as_ref() != Some(&x.key)
                    && x.area == "global"
                    && wb_fine_tune_axis(&x.name) == Some("G-M")
                    && subs.iter().any(|(set_gm, o2)| {
                        o2 == o
                            && set_gm.area == "set"
                            && wb_fine_tune_axis(&set_gm.name) == Some("G-M")
                            && doc.value(self.target, x.slot()) == doc.value(self.target, set_gm.slot())
                            && self.changed(x) == self.changed(set_gm)
                    });
                !is_redundant_global_gm
                    && (Some(o.as_str()) == now || self.changed(x) || self.sub_focus.as_ref() == Some(&x.key))
            })
            .collect();
        let bot_focused = self.mode == Mode::Edit && self.focus == Focus::Detail && self.detail_pane_sub.get();
        let key_cursor = if bot_focused && !visible.is_empty() {
            let base = self.detail_sub_cursor.get().map(|i| i.min(visible.len() - 1)).unwrap_or(0);
            let step = self.detail_key_step.replace(0);
            if step < 0 && base == 0 {
                self.detail_next_focus.set(Some((Focus::Detail, false)));
                self.detail_scroll_cursor.set(true);
                Some(base)
            } else {
                let next = crate::window::keys::step_in(visible.len(), base, step);
                self.detail_sub_cursor.set(next);
                next
            }
        } else {
            if bot_focused {
                self.detail_key_step.set(0);
            }
            None
        };
        let key_act = if bot_focused { self.detail_key_activate.replace(false) } else { false };
        let key_val = if bot_focused { self.detail_key_val_step.replace(0) } else { 0 };
        let do_scroll = bot_focused && self.detail_sub_scroll.replace(false);
        self.wb_fine_tune_pads_ui(ui, doc, &group, &visible, editable, actions);
        for (idx, (sub, option)) in visible.iter().enumerate() {
            // every record of that setting, as its own row has them
            let linked: Vec<Setting> = group.iter().filter(|o| o.links_with(sub)).cloned().collect();
            let (sv, so) = (doc.value(self.target, sub.slot()), doc.original_value(self.target, sub.slot()));
            let focused = self.sub_focus.as_ref() == Some(&sub.key);
            let key_selected = key_cursor == Some(idx);
            let mut frame = egui::Frame::new().fill(tone::boxed(ui.visuals())).inner_margin(8.0).corner_radius(4.0);
            if focused || key_selected {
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
                let (activate, val_step) = if key_selected { (key_act, key_val) } else { (false, 0) };
                let act_start = actions.len();
                ui.horizontal(|ui| {
                    self.compact_editor_nav(ui, self.target, sub, editable && linked.iter().all(|l| self.shape_ok(l)), 220.0, actions, activate, val_step)
                });
                if let (Some((lo, hi)), Some(cur_sub)) = (self.edit_range(sub), sv) {
                    let step = sub.step.unwrap_or(1).max(1);
                    if let Some(bipolar) = gauge_geometry(lo, hi, step) {
                        let sub_can = editable && sub.scalar && linked.iter().all(|l| self.shape_ok(l)) && self.locked_why(sub, self.target).is_none();
                        let gw = ui.available_width().clamp(90.0, 190.0);
                        if let Some(next_v) = paint_range_gauge(ui, ("sub_g", &sub.key, self.target), cur_sub, lo, hi, step, bipolar, gw, sub_can, sv != so) {
                            actions.push(Action::Set(self.target, sub.slot(), next_v));
                        }
                    }
                } else if sub.scalar && sub.values.len() >= 12 {
                    let sub_can = editable && linked.iter().all(|l| self.shape_ok(l)) && self.locked_why(sub, self.target).is_none();
                    let offered = self.offered_values(sub, self.target);
                    if let Some(next_v) = crate::pages::camera_panels::bracket_2d_matrix_ui(ui, &format!("sub_{}", sub.key), &offered, sv, sub_can) {
                        actions.push(Action::Set(self.target, sub.slot(), next_v));
                    }
                }
                let act_mid = actions.len();
                let mut reverted = false;
                if sv != so {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("was {}", Self::describe(sub, so))).small().color(tone::weak(ui.visuals())));
                        if ui.small_button("Revert").clicked() {
                            actions.extend(self.revert_actions(std::slice::from_ref(sub), self.target));
                            reverted = true;
                        }
                    });
                }
                if let Some(comp) = companion_global_wb_gm(self.target, sub, option, &group)
                    .filter(|c| c.slot() != sub.slot() && self.locked_why(c, self.target).is_none() && self.shape_ok(c))
                {
                    let extra_sets: Vec<Action> = (act_start..act_mid)
                        .filter_map(|i| match &actions[i] {
                            Action::Set(t, sl, v) if *t == self.target && *sl == sub.slot() => {
                                Some(Action::Set(*t, comp.slot(), *v))
                            }
                            _ => None,
                        })
                        .collect();
                    actions.extend(extra_sets);
                    if reverted {
                        actions.extend(self.revert_actions(std::slice::from_ref(comp), self.target));
                    }
                }
            });
            if self.mode == Mode::Edit
                && ui.rect_contains_pointer(r.response.rect)
                && ui.ctx().input(|i| i.pointer.primary_clicked())
            {
                self.detail_sub_cursor.set(Some(idx));
                self.detail_next_focus.set(Some((Focus::Detail, true)));
            }
            if (focused && self.sub_scroll.take()) || (key_selected && do_scroll) {
                r.response.scroll_to_me(Some(egui::Align::Center));
            }
            ui.add_space(4.0);
        }
    }

    pub(crate) fn preset_focus_zoom_slots(&self, doc: &Doc, target: usize) -> Vec<PresetFocusZoomSlot> {
        let Some(sec) = doc.edited.sections.get(target) else {
            return Vec::new();
        };
        let siblings: Vec<&Setting> = self.schema.settings.iter()
            .filter(|x| x.row.first().map(String::as_str) == Some("Preset Focus/Zoom") && kept_in(x, target))
            .collect();
        let tail_of = |name: &str| -> String {
            name.rsplit(": ").next().unwrap_or(name).trim().to_ascii_lowercase()
        };
        let find_sib = |pred: &dyn Fn(&str) -> bool| -> Option<&camset::Record> {
            siblings.iter()
                .find(|x| pred(&tail_of(&x.name)))
                .and_then(|x| sec.get(x.id))
        };
        let reg_rec = find_sib(&|t| t == "slot registered" || t == "preset focus zoom enable");
        let name_rec = find_sib(&|t| t.ends_with("lens name"));
        let ser_rec = find_sib(&|t| t.ends_with("lens serial number") || t.ends_with("lens serial"));
        let fl_mm_rec = find_sib(&|t| t == "focal length (mm)" || t == "preset zoom focal length");
        let fl_num_rec = find_sib(&|t| t.ends_with("focal length x 10") || t.ends_with("focal length numerator"));
        let fl_den_rec = find_sib(&|t| t.ends_with("focal length divisor") || t.ends_with("focal length denominator"));
        let focus_rec = find_sib(&|t| t.ends_with("focus position") && !t.contains("normalized"));
        let nfocus_rec = find_sib(&|t| t.ends_with("normalized focus position") || t.ends_with("focus normalized position"));
        let nzoom_rec = find_sib(&|t| t.ends_with("normalized zoom position") || t.ends_with("zoom normalized position"));
        let count = [reg_rec, name_rec, ser_rec, fl_mm_rec, fl_num_rec, fl_den_rec, focus_rec, nfocus_rec, nzoom_rec]
            .into_iter()
            .flatten()
            .map(|r| r.count as usize)
            .max()
            .unwrap_or(0);

        (0..count).map(|slot| {
            let lens_raw = name_rec.and_then(|r| r.slot_text(slot)).unwrap_or_default().trim().to_string();
            let reg_val = reg_rec.and_then(|r| r.elem(slot));
            let registered = reg_val.map_or(!lens_raw.is_empty(), |v| v != 0);
            if !registered {
                return PresetFocusZoomSlot {
                    slot,
                    registered: false,
                    status: "Empty".to_string(),
                    lens: "—".to_string(),
                    serial: "—".to_string(),
                    focal_length: "—".to_string(),
                    focus_pos: "—".to_string(),
                    zoom_pos: "—".to_string(),
                };
            }
            let status = match reg_val {
                Some(1) | None => "Registered".to_string(),
                Some(v) => format!("Registered ({v})"),
            };
            let lens = if lens_raw.is_empty() { "—".to_string() } else { lens_raw };
            let serial = ser_rec
                .and_then(|r| r.slot_text(slot))
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| "—".to_string());
            let focal_length = match (
                fl_num_rec.and_then(|r| r.elem(slot)),
                fl_den_rec.and_then(|r| r.elem(slot)),
                fl_mm_rec.and_then(|r| r.elem(slot)),
            ) {
                (Some(num), Some(den), _) if den > 0 && num > 0 => {
                    if num % den == 0 {
                        format!("{} mm", num / den)
                    } else {
                        format!("{:.1} mm", (num as f64) / (den as f64))
                    }
                }
                (_, _, Some(mm)) if mm > 0 => format!("{mm} mm"),
                _ => "—".to_string(),
            };
            let raw_focus = focus_rec.and_then(|r| r.elem(slot)).filter(|&v| (0..65_536_000).contains(&v));
            let norm_focus = nfocus_rec.and_then(|r| r.elem(slot)).filter(|&v| v >= 0);
            let focus_pos = match (raw_focus, norm_focus) {
                (Some(raw), Some(norm)) => format!("{norm} (step {raw})"),
                (Some(raw), None) => format!("step {raw}"),
                (None, Some(0)) => "Saved".to_string(),
                (None, Some(norm)) => norm.to_string(),
                (None, None) => "—".to_string(),
            };
            let zoom_pos = match nzoom_rec.and_then(|r| r.elem(slot)) {
                Some(v) if v > 0 => v.to_string(),
                _ => "—".to_string(),
            };
            PresetFocusZoomSlot {
                slot,
                registered: true,
                status,
                lens,
                serial,
                focal_length,
                focus_pos,
                zoom_pos,
            }
        }).collect()
    }

    fn preset_focus_zoom_ui(&self, ui: &mut egui::Ui, doc: &Doc, s: &Setting, rec: &camset::Record, can_edit: bool, actions: &mut Vec<Action>) {
        let slots = self.preset_focus_zoom_slots(doc, self.target);
        let count = rec.count as usize;
        let reg_count = slots.iter().filter(|sl| sl.registered).count();
        let summary = if slots.is_empty() {
            "Preset slots stored in this file (1–6):".to_string()
        } else if reg_count == 0 {
            format!("None registered (0 of {} slots used) — record or clear presets on the camera body.", slots.len())
        } else {
            format!("{reg_count} of {} slots registered — recorded per lens on the camera body.", slots.len())
        };
        ui.label(RichText::new(summary).small().color(tone::weak(ui.visuals())));
        egui::ScrollArea::horizontal().id_salt(("preset_fz_scroll", s.key.as_str(), self.target)).show(ui, |ui| {
            egui::Grid::new(("preset_fz_grid", s.key.as_str(), self.target))
                .striped(true)
                .spacing([10.0, 4.0])
                .show(ui, |ui| {
                    for h in ["Slot", "Status", "Lens", "Serial", "Focal length", "Focus pos.", "Zoom pos."] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for sl in &slots {
                        ui.strong(format!("Preset {}", sl.slot + 1));
                        ui.label(&sl.status);
                        ui.label(&sl.lens);
                        ui.label(&sl.serial);
                        ui.label(&sl.focal_length);
                        ui.label(&sl.focus_pos);
                        ui.label(&sl.zoom_pos);
                        ui.end_row();
                    }
                });
        });
        if self.expert_tech_details() {
            ui.add_space(6.0);
            if matches!(rec.elem_size, 1 | 2 | 4 | 8) {
                self.array_slots_ui(ui, doc, s, rec, can_edit, actions, Some("Preset"));
            } else {
                egui::Grid::new(("preset_fz_str_slots", s.key.as_str(), self.target))
                    .num_columns(2)
                    .spacing([10.0, 4.0])
                    .show(ui, |ui| {
                        for slot in 0..count {
                            ui.label(format!("Preset {}", slot + 1));
                            let txt = rec.slot_text(slot).unwrap_or_else(|| "(empty)".into());
                            ui.label(RichText::new(txt).strong());
                            ui.end_row();
                        }
                    });
                ui.label(RichText::new("Stored per lens preset slot (1–6); record or clear presets on the camera.").small().color(tone::weak(ui.visuals())));
            }
        } else {
            ui.add_space(4.0);
            ui.label(RichText::new("Can't be changed here: presets are saved directly on the camera when you register a lens focus/zoom position.").small().color(tone::weak(ui.visuals())));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn array_slots_ui(&self, ui: &mut egui::Ui, doc: &Doc, s: &Setting, rec: &camset::Record, can_edit: bool, actions: &mut Vec<Action>, prefix: Option<&str>) {
        let count = rec.count as usize;
        let is_hold4 = count == 4 && s.name.starts_with("Recall Custom hold");
        let slot_indices: Vec<usize> = if is_hold4 {
            if self.expert_tech_details() { (0..4).collect() } else { (0..3).collect() }
        } else if count > 12 {
            let exp_id = egui::Id::new(("array_slots_all", s.key.as_str(), self.target));
            let show_all = ui.ctx().data(|d| d.get_temp::<bool>(exp_id).unwrap_or(false));
            let n = if show_all { count } else { 12 };
            (0..n).collect()
        } else {
            (0..count).collect()
        };
        let offered = if s.values.len() >= 2 { self.offered_values(s, self.target) } else { Vec::new() };
        let raw_bounds = if offered.len() < 2 && self.prefs.expert && self.allow_raw_edits {
            match rec.elem_size {
                1 => Some((i8::MIN as i64, u8::MAX as i64)),
                2 => Some((i16::MIN as i64, u16::MAX as i64)),
                4 => Some((i32::MIN as i64, u32::MAX as i64)),
                8 => Some((i32::MIN as i64, i32::MAX as i64)),
                _ => None,
            }
        } else {
            None
        };
        let range = if s.prefers_named_values() { None } else { s.range.or(raw_bounds).filter(|(lo, hi)| lo <= hi) };
        let slot_editable = can_edit && (offered.len() >= 2 || range.is_some());
        let any_changed = slot_indices.iter().any(|&i| doc.value(self.target, (s.id, Some(i as u16))) != doc.original_value(self.target, (s.id, Some(i as u16))));
        if any_changed && slot_editable && ui.button("Revert all slots").clicked() {
            for &i in &slot_indices {
                if let Some(ov) = doc.original_value(self.target, (s.id, Some(i as u16))) {
                    if doc.value(self.target, (s.id, Some(i as u16))) != Some(ov) {
                        actions.push(Action::Set(self.target, (s.id, Some(i as u16)), ov));
                    }
                }
            }
        }
        let step = s.step.unwrap_or(1).max(1);
        egui::Grid::new(("array_slots_grid", s.key.as_str(), self.target))
            .num_columns(3)
            .spacing([10.0, 4.0])
            .show(ui, |ui| {
                for &i in &slot_indices {
                    let cur_i = doc.value(self.target, (s.id, Some(i as u16)));
                    let orig_i = doc.original_value(self.target, (s.id, Some(i as u16)));
                    let slot_changed = cur_i != orig_i;
                    let slot_label = if is_hold4 {
                        match i {
                            0..=2 => format!("Custom hold {}", i + 1),
                            _ => "Registration working copy".to_string(),
                        }
                    } else if let Some(p) = prefix {
                        format!("{p} {}", i + 1)
                    } else {
                        format!("Slot {}", i + 1)
                    };
                    let mut lbl = RichText::new(&slot_label);
                    if slot_changed {
                        lbl = lbl.strong().color(tone::edit(ui.visuals()));
                    }
                    ui.label(lbl);
                    if offered.len() >= 2 {
                        let mut opts = offered.clone();
                        if let Some(cv) = cur_i {
                            if !opts.iter().any(|(v, _)| *v == cv) {
                                opts.push((cv, Self::describe(s, Some(cv))));
                            }
                        }
                        let mut chosen = cur_i;
                        ui.horizontal(|ui| {
                            ui.add_enabled_ui(slot_editable, |ui| {
                                egui::ComboBox::from_id_salt(("arr_slot", s.key.as_str(), self.target, i))
                                    .width(190.0)
                                    .selected_text(Self::describe(s, cur_i))
                                    .show_ui(ui, |ui| {
                                        for &(v, ref label) in &opts {
                                            let text = if self.show_raw { format!("{label}  [{v}]") } else { label.clone() };
                                            ui.selectable_value(&mut chosen, Some(v), text);
                                        }
                                    });
                            });
                        });
                        if chosen != cur_i {
                            if let Some(v) = chosen {
                                actions.push(Action::Set(self.target, (s.id, Some(i as u16)), v));
                            }
                        }
                    } else if let (Some((lo, hi)), Some(mut v)) = (range, cur_i) {
                        if slot_editable {
                            ui.add(number_box(s, &mut v, lo, hi, step));
                            let snapped = snap_to_step(v, lo, hi, step);
                            if Some(snapped) != cur_i {
                                actions.push(Action::Set(self.target, (s.id, Some(i as u16)), snapped));
                            }
                        } else {
                            ui.label(RichText::new(Self::describe(s, cur_i)).strong());
                        }
                    } else {
                        ui.label(RichText::new(Self::describe(s, cur_i)).strong());
                    }
                    if slot_changed {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("was {}", Self::describe(s, orig_i))).small().color(tone::weak(ui.visuals())));
                            if slot_editable {
                                if let Some(ov) = orig_i {
                                    if ui.small_button("↺").on_hover_text(format!("Revert to {}", Self::describe(s, orig_i))).clicked() {
                                        actions.push(Action::Set(self.target, (s.id, Some(i as u16)), ov));
                                    }
                                }
                            }
                        });
                    } else {
                        ui.label("");
                    }
                    ui.end_row();
                }
            });
        if count > 12 {
            let exp_id = egui::Id::new(("array_slots_all", s.key.as_str(), self.target));
            let show_all = ui.ctx().data(|d| d.get_temp::<bool>(exp_id).unwrap_or(false));
            let btn_lbl = if show_all { "Show first 12 slots".to_string() } else { format!("Show all {count} slots") };
            if ui.small_button(btn_lbl).clicked() {
                ui.ctx().data_mut(|d| d.insert_temp(exp_id, !show_all));
            }
        }
        if !slot_editable {
            let msg = if range.is_none() && offered.is_empty() {
                "Read-only multi-slot record (only one value or raw values are present)."
            } else {
                "View only: unlock or open an editable file to change slots."
            };
            ui.label(RichText::new(msg).small().color(tone::weak(ui.visuals())));
        }
    }

    pub(crate) fn collect_orientation_rows(&self, row_label: &str, target: usize, include_expert: bool) -> Vec<(String, [Option<&Setting>; 3])> {
        let mut rows: Vec<(String, [Option<&Setting>; 3])> = Vec::new();
        for x in &self.schema.settings {
            if x.row.first().map(String::as_str) != Some(row_label) || !kept_in(x, target) {
                continue;
            }
            if !include_expert && (x.expert || x.values.len() < 2) {
                continue;
            }
            if !include_expert && row_label == "Focus Area" && (x.name.contains("Contrast-detect") || x.name.contains("Contrast Detect")) {
                continue;
            }
            if !include_expert
                && row_label == "AF Area Registration"
                && x.name.ends_with(" SET")
                && (x.name.contains("Flexible Spot") || x.name.contains("Custom") || x.name.contains("Tracking AF"))
            {
                continue;
            }
            let Some((base, col)) = focus_orientation_slot(&x.name) else { continue };
            if let Some(entry) = rows.iter_mut().find(|(b, _)| b == &base) {
                if entry.1[col].is_none() {
                    entry.1[col] = Some(x);
                }
            } else {
                let mut cols = [None, None, None];
                cols[col] = Some(x);
                rows.push((base, cols));
            }
        }
        if row_label == "Focus Area" && !rows.iter().any(|(b, _)| b == "Focus Area") {
            let mut cands: Vec<&Setting> = self.schema.settings.iter()
                .filter(|x| {
                    x.row.first().map(String::as_str) == Some("Focus Area")
                        && kept_in(x, target)
                        && !x.expert
                        && x.copy_of.is_none()
                        && x.copies.len() == 2
                        && x.values.len() >= 14
                        && x.name.starts_with("Focus Area")
                })
                .collect();
            cands.sort_by_key(|x| x.id);
            for w in cands.windows(3) {
                if w[1].id.saturating_sub(w[0].id) == w[2].id.saturating_sub(w[1].id)
                    && w[0].values.len() == w[1].values.len()
                    && w[1].values.len() == w[2].values.len()
                {
                    rows.insert(0, ("Focus Area".to_string(), [Some(w[0]), Some(w[2]), Some(w[1])]));
                    break;
                }
            }
        }
        if row_label == "AF Area Registration" && rows.is_empty() {
            let mut cands: Vec<&Setting> = self.schema.settings.iter()
                .filter(|x| {
                    x.row.is_empty()
                        && kept_in(x, target)
                        && !x.expert
                        && x.name.starts_with("AF Area Registration")
                        && x.values.len() >= 3
                })
                .collect();
            cands.sort_by_key(|x| x.id);
            let mut i = 0;
            while i + 2 < cands.len() {
                let (s0, s1, s2) = (cands[i], cands[i + 1], cands[i + 2]);
                let nv = s0.values.len();
                if s1.id.saturating_sub(s0.id) == s2.id.saturating_sub(s1.id)
                    && nv == s1.values.len()
                    && nv == s2.values.len()
                {
                    let first_lbl = s0.values.first().map(|(_, l)| l.as_str()).unwrap_or("");
                    let lbl = if first_lbl.starts_with("Tracking") {
                        "Registered AF area: Tracking start area"
                    } else if nv <= 10 {
                        "Registered AF area: Kind"
                    } else {
                        "Registered AF area: Area"
                    };
                    if !rows.iter().any(|(b, _)| b == lbl) {
                        rows.push((lbl.to_string(), [Some(s0), Some(s2), Some(s1)]));
                    }
                    i += 3;
                } else {
                    i += 1;
                }
            }
        }
        rows.retain(|(_, cols)| cols.iter().filter(|c| c.is_some()).count() >= 2);
        if row_label == "AF Area Registration" {
            let rank = |b: &str| match b {
                "Registered AF area: Kind" => 0,
                "Registered AF area: Area" => 1,
                "Registered AF area: Spot Size" => 2,
                "Registered AF area: Custom Area" => 3,
                "Registered AF area: Zone Position" => 4,
                "Registered AF area: Tracking start area" => 5,
                _ => 6,
            };
            rows.sort_by_key(|(b, _)| rank(b.as_str()));
        }
        rows
    }

    pub(crate) fn switch_vh_af_status(&self, doc: &Doc, target: usize) -> Option<(String, bool)> {
        let sw = self.schema.settings.iter().find(|x| {
            crate::menu_rows::norm(&x.name) == "switchvhafarea" && kept_in(x, target)
        })?;
        let val = doc.value(target, sw.slot());
        let label = Self::describe(sw, val);
        let is_off = label.trim().eq_ignore_ascii_case("off");
        Some((label, is_off))
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn orientation_grid_ui(
        &self,
        ui: &mut egui::Ui,
        doc: &Doc,
        salt: (&str, usize),
        rows: &[(String, [Option<&Setting>; 3])],
        focus_key: Option<&str>,
        editable: bool,
        show_vh_note: bool,
        actions: &mut Vec<Action>,
        pick_item: &mut Option<(String, String)>,
    ) {
        if rows.is_empty() {
            return;
        }
        if show_vh_note {
            if let Some((sw_label, is_off)) = self.switch_vh_af_status(doc, self.target) {
                let note = if is_off {
                    format!("Switch V/H AF Area is {sw_label} — camera uses Horizontal for all orientations (Vertical values remain stored in the file).")
                } else {
                    format!("Switch V/H AF Area is {sw_label} — camera switches column automatically when held vertically.")
                };
                ui.label(RichText::new(note).small().color(tone::weak(ui.visuals())));
            } else {
                ui.label(RichText::new("What this file keeps for each holding orientation (Horizontal, Vertical grip up, Vertical grip down).").small().color(tone::weak(ui.visuals())));
            }
        }
        egui::ScrollArea::horizontal().id_salt(("orient_scroll", salt.0, salt.1, self.target)).show(ui, |ui| {
            egui::Grid::new(("orient_grid", salt.0, salt.1, self.target))
                .striped(true)
                .spacing([12.0, 4.0])
                .show(ui, |ui| {
                    for h in ["Setting", "Horizontal", "Vertical (Grip Up)", "Vertical (Grip Down)"] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for (base, cols) in rows {
                        let is_cur_row = focus_key.is_some_and(|fk| cols.iter().flatten().any(|x| x.key == fk));
                        ui.label(if is_cur_row { RichText::new(base).strong() } else { RichText::new(base) });
                        for (col_idx, cell) in cols.iter().enumerate() {
                            match cell {
                                Some(x) => {
                                    let v = doc.value(self.target, x.slot());
                                    let txt = Self::describe(x, v);
                                    let edited = self.changed(x);
                                    let cell_edit = editable && self.locked_why(x, self.target).is_none();
                                    let offered = if cell_edit { self.offered_values(x, self.target) } else { Vec::new() };
                                    if cell_edit && offered.len() >= 2 {
                                        let mut chosen = v;
                                        let cb_txt = if edited {
                                            RichText::new(format!("{EDIT_MARK} {txt}")).color(tone::edit(ui.visuals())).strong()
                                        } else {
                                            RichText::new(&txt)
                                        };
                                        let resp = egui::ComboBox::from_id_salt(("orient_cb", salt.0, x.key.as_str(), col_idx, self.target))
                                            .width(142.0)
                                            .selected_text(cb_txt)
                                            .show_ui(ui, |ui| {
                                                let mut opts = offered.clone();
                                                if let Some(cv) = v {
                                                    if !opts.iter().any(|(ov, _)| *ov == cv) {
                                                        opts.push((cv, Self::describe(x, Some(cv))));
                                                    }
                                                }
                                                for (ov, label) in opts {
                                                    let disp = if self.show_raw { format!("{label}  [{ov}]") } else { label };
                                                    ui.selectable_value(&mut chosen, Some(ov), disp);
                                                }
                                            }).response;
                                        resp.on_hover_text(&x.name);
                                        if chosen != v {
                                            if let Some(nv) = chosen {
                                                actions.push(Action::Set(self.target, x.slot(), nv));
                                                *pick_item = Some((x.name.clone(), x.key.clone()));
                                            }
                                        }
                                    } else {
                                        let mut rt = if edited {
                                            RichText::new(format!("{EDIT_MARK} {txt}")).color(tone::edit(ui.visuals())).strong()
                                        } else if focus_key == Some(x.key.as_str()) {
                                            RichText::new(&txt).strong()
                                        } else {
                                            RichText::new(&txt)
                                        };
                                        if !cell_edit && !edited {
                                            rt = rt.color(tone::weak(ui.visuals()));
                                        }
                                        if ui.selectable_label(focus_key == Some(x.key.as_str()), rt).on_hover_text(&x.name).clicked() {
                                            *pick_item = Some((x.name.clone(), x.key.clone()));
                                        }
                                    }
                                }
                                None => {
                                    ui.label(RichText::new("—").color(tone::weak(ui.visuals())));
                                }
                            }
                        }
                        ui.end_row();
                    }
                });
        });
    }

    fn focus_area_orientations_ui(&self, ui: &mut egui::Ui, doc: &Doc, s: &Setting, editable: bool, actions: &mut Vec<Action>) {
        let Some(row_lbl) = s.row.first().map(String::as_str) else {
            return;
        };
        let rows = self.collect_orientation_rows(row_lbl, self.target, self.expert_tech_details());
        if rows.is_empty() {
            return;
        }
        let default_open = focus_orientation_slot(&s.name).is_some() || row_lbl == "AF Area Registration";
        let hdr = if row_lbl == "AF Area Registration" {
            "Registered AF area by camera orientation"
        } else {
            "Focus Area by camera orientation"
        };
        let mut ignored_pick = None;
        egui::CollapsingHeader::new(RichText::new(hdr).strong())
            .id_salt(("af_orient_hdr", s.key.as_str(), self.target))
            .default_open(default_open)
            .show(ui, |ui| {
                self.orientation_grid_ui(
                    ui,
                    doc,
                    ("detail", s.id as usize),
                    &rows,
                    Some(s.key.as_str()),
                    editable,
                    row_lbl == "Focus Area",
                    actions,
                    &mut ignored_pick,
                );
            });
    }

    fn hold_companion_detail_ui(&self, ui: &mut egui::Ui, doc: &Doc, s: &Setting, editable: bool, actions: &mut Vec<Action>) {
        if s.row.len() < 2 {
            return;
        }
        let def_name = self.def_of(s).name.as_str();
        if crate::pages::menu_view::classify_hold_companion(def_name).is_some() {
            return;
        }
        let parent_param = def_name.strip_suffix(": registered").unwrap_or(def_name);
        if !matches!(parent_param, "ISO" | "Metering Mode" | "Drive Mode" | "Exposure Comp.") {
            return;
        }
        let Some(top_row) = s.row.first() else {
            return;
        };
        let has_reg_siblings = self.schema.settings.iter().any(|x| {
            x.row.first() == Some(top_row) && x.name.ends_with(": registered")
        });
        if !has_reg_siblings {
            return;
        }
        let show_expert = self.expert_tech_details();
        let companions: Vec<(&Setting, &'static str)> = self.schema.settings.iter().filter_map(|x| {
            if x.row.first() != Some(top_row) || !kept_in(x, self.target) {
                return None;
            }
            let (p, sub_label, _) = crate::pages::menu_view::classify_hold_companion(&x.name)?;
            if p != parent_param {
                return None;
            }
            let is_array = !x.scalar && x.index.is_none();
            let edited = if is_array {
                doc.edited.sections.get(self.target).and_then(|sec| sec.get(x.id)).is_some_and(|rec| {
                    (0..rec.count as usize).any(|i| {
                        doc.value(self.target, (x.id, Some(i as u16))) != doc.original_value(self.target, (x.id, Some(i as u16)))
                    })
                })
            } else {
                doc.value(self.target, x.slot()) != doc.original_value(self.target, x.slot())
            };
            if x.expert && !show_expert && !edited {
                return None;
            }
            if !is_array && !show_expert && (x.index == Some(3) || x.row.get(1).is_some_and(|h| h.ends_with('4'))) && !edited {
                return None;
            }
            Some((x, sub_label))
        }).collect();
        if companions.is_empty() {
            return;
        }
        let (heading, subtitle) = match parent_param {
            "ISO" => ("ISO AUTO range saved per Custom Hold", "Used when a Custom Hold's ISO is set to AUTO."),
            "Metering Mode" => ("Spot Metering size saved per Custom Hold", "Used when a Custom Hold's Metering Mode is set to Spot."),
            "Drive Mode" => ("Bracket settings saved per Custom Hold", "Used when a Custom Hold's Drive Mode is set to a Bracket mode."),
            _ => ("Exposure step saved per Custom Hold", "Stored with each Custom Hold registration."),
        };
        ui.add_space(10.0);
        ui.label(RichText::new(heading).strong());
        ui.label(RichText::new(subtitle).small().color(tone::weak(ui.visuals())));
        ui.add_space(4.0);

        let mut indexed_groups: Vec<(&'static str, Vec<&Setting>)> = Vec::new();
        for &(x, sub_label) in &companions {
            let is_array = !x.scalar && x.index.is_none();
            if is_array {
                if let Some(rec) = doc.edited.sections.get(self.target).and_then(|sec| sec.get(x.id))
                    .filter(|rec| rec.count > 1 && matches!(rec.elem_size, 1 | 2 | 4 | 8))
                {
                    ui.label(RichText::new(sub_label).strong());
                    let x_linked: Vec<Setting> = self.schema.settings.iter().filter(|o| o.links_with(x)).cloned().collect();
                    let x_can_edit = editable && self.locked_why(x, self.target).is_none() && x_linked.iter().all(|l| self.shape_ok(l));
                    self.array_slots_ui(ui, doc, x, rec, x_can_edit, actions, None);
                    ui.add_space(4.0);
                }
            } else if let Some((_, list)) = indexed_groups.iter_mut().find(|(lbl, _)| *lbl == sub_label) {
                list.push(x);
            } else {
                indexed_groups.push((sub_label, vec![x]));
            }
        }
        for (sub_label, items) in indexed_groups {
            ui.label(RichText::new(sub_label).strong());
            egui::Grid::new(("hold_comp_indexed", sub_label, s.key.as_str(), self.target))
                .num_columns(3)
                .spacing([10.0, 4.0])
                .show(ui, |ui| {
                    for x in items {
                        let slot_label = if let Some(idx) = x.index {
                            match idx {
                                0..=2 => format!("Custom hold {}", idx + 1),
                                _ => "Registration working copy".to_string(),
                            }
                        } else if let Some(h) = x.row.get(1) {
                            h.clone()
                        } else {
                            x.name.clone()
                        };
                        let cur_v = doc.value(self.target, x.slot());
                        let orig_v = doc.original_value(self.target, x.slot());
                        let slot_changed = cur_v != orig_v;
                        let mut lbl = RichText::new(&slot_label);
                        if slot_changed {
                            lbl = lbl.strong().color(tone::edit(ui.visuals()));
                        }
                        ui.label(lbl);
                        let x_linked: Vec<Setting> = self.schema.settings.iter().filter(|o| o.links_with(x)).cloned().collect();
                        let offered = self.offered_values(x, self.target);
                        let x_can_edit = editable && self.locked_why(x, self.target).is_none() && x_linked.iter().all(|l| self.shape_ok(l)) && offered.len() >= 2;
                        if offered.len() >= 2 {
                            let mut opts = offered;
                            if let Some(cv) = cur_v {
                                if !opts.iter().any(|(v, _)| *v == cv) {
                                    opts.push((cv, Self::describe(x, Some(cv))));
                                }
                            }
                            let mut chosen = cur_v;
                            ui.horizontal(|ui| {
                                ui.add_enabled_ui(x_can_edit, |ui| {
                                    egui::ComboBox::from_id_salt(("hold_comp_cmb", x.key.as_str(), self.target))
                                        .width(190.0)
                                        .selected_text(Self::describe(x, cur_v))
                                        .show_ui(ui, |ui| {
                                            for &(v, ref label) in &opts {
                                                let text = if self.show_raw { format!("{label}  [{v}]") } else { label.clone() };
                                                ui.selectable_value(&mut chosen, Some(v), text);
                                            }
                                        });
                                });
                            });
                            if chosen != cur_v {
                                if let Some(v) = chosen {
                                    actions.push(Action::Set(self.target, x.slot(), v));
                                }
                            }
                        } else {
                            ui.label(RichText::new(Self::describe(x, cur_v)).strong());
                        }
                        if slot_changed {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("was {}", Self::describe(x, orig_v))).small().color(tone::weak(ui.visuals())));
                                if x_can_edit {
                                    if let Some(ov) = orig_v {
                                        if ui.small_button("↺").on_hover_text(format!("Revert to {}", Self::describe(x, orig_v))).clicked() {
                                            actions.push(Action::Set(self.target, x.slot(), ov));
                                        }
                                    }
                                }
                            });
                        } else {
                            ui.label("");
                        }
                        ui.end_row();
                    }
                });
            ui.add_space(4.0);
        }
    }

    fn wb_fine_tune_pads_ui(&self, ui: &mut egui::Ui, doc: &Doc, group: &[Setting], visible: &[&(Setting, String)], editable: bool, actions: &mut Vec<Action>) {
        let mut pads: Vec<(Option<&Setting>, &Setting, &str)> = Vec::new();
        let mut drawn_pairs: std::collections::HashSet<String> = Default::default();
        let mut paired_opts: std::collections::HashSet<&str> = Default::default();
        for (ab_sub, option) in visible {
            if wb_fine_tune_axis(&ab_sub.name) != Some("A-B") {
                continue;
            }
            let gm_exact = ab_sub.name.replacen("A-B", "G-M", 1);
            let gm_match = visible
                .iter()
                .find(|(g, opt)| opt == option && g.name == gm_exact)
                .or_else(|| {
                    visible.iter().find(|(g, opt)| {
                        opt == option && g.area == ab_sub.area && wb_fine_tune_axis(&g.name) == Some("G-M")
                    })
                })
                .or_else(|| {
                    visible.iter().find(|(g, opt)| opt == option && wb_fine_tune_axis(&g.name) == Some("G-M"))
                });
            let Some((gm_sub, _)) = gm_match else {
                continue;
            };
            let pair_id = format!("{option}::{}", ab_sub.name);
            if !drawn_pairs.insert(pair_id) {
                continue;
            }
            paired_opts.insert(option.as_str());
            pads.push((Some(ab_sub), gm_sub, option.as_str()));
        }
        for (gm_sub, option) in visible {
            if wb_fine_tune_axis(&gm_sub.name) != Some("G-M") {
                continue;
            }
            if !paired_opts.insert(option.as_str()) {
                continue;
            }
            pads.push((None, gm_sub, option.as_str()));
        }

        for (ab_opt, gm_sub, option) in pads {
            let gm_val = doc.value(self.target, gm_sub.slot()).unwrap_or(0);
            let (gm_lo, gm_hi) = wb_pad_bounds(gm_sub.range, gm_val);
            if gm_hi <= gm_lo {
                continue;
            }
            let gm_step = gm_sub.step.unwrap_or(250).max(1);
            let gm_linked: Vec<Setting> = group.iter().filter(|o| o.links_with(gm_sub)).cloned().collect();
            let comp_gm = companion_global_wb_gm(self.target, gm_sub, option, group)
                .filter(|c| c.slot() != gm_sub.slot() && self.locked_why(c, self.target).is_none() && self.shape_ok(c));

            let has_ab = ab_opt.is_some();
            let (ab_lo, ab_hi, ab_step, ab_val, ab_can_edit) = if let Some(ab_sub) = ab_opt {
                let ab_val = doc.value(self.target, ab_sub.slot()).unwrap_or(0);
                let (ab_lo, ab_hi) = wb_pad_bounds(ab_sub.range, ab_val);
                if ab_hi <= ab_lo {
                    continue;
                }
                let ab_step = ab_sub.step.unwrap_or(500).max(1);
                let ab_linked: Vec<Setting> = group.iter().filter(|o| o.links_with(ab_sub)).cloned().collect();
                let ab_ok = self.locked_why(ab_sub, self.target).is_none() && ab_linked.iter().all(|l| self.shape_ok(l));
                (ab_lo, ab_hi, ab_step, ab_val, ab_ok)
            } else {
                (-7000, 7000, 500, 0, true)
            };

            let can_edit = editable
                && ab_can_edit
                && self.locked_why(gm_sub, self.target).is_none()
                && gm_linked.iter().all(|l| self.shape_ok(l));

            let kelvin_sub = visible
                .iter()
                .find(|(k, opt)| opt == option && is_wb_kelvin_sub(k))
                .map(|(k, _)| k);
            let k_cur = kelvin_sub.and_then(|k| doc.value(self.target, k.slot()));
            let k_offered = kelvin_sub.map(|k| self.offered_values(k, self.target)).unwrap_or_default();
            let k_idx = k_cur.and_then(|v| k_offered.iter().position(|(ov, _)| *ov == v));
            let k_label = kelvin_sub.map(|k| Self::describe(k, k_cur)).unwrap_or_default();
            let k_can_edit = kelvin_sub.is_some_and(|k| {
                editable
                    && self.locked_why(k, self.target).is_none()
                    && group.iter().filter(|o| o.links_with(k)).all(|l| self.shape_ok(l))
            });

            let frame = egui::Frame::new().fill(tone::boxed(ui.visuals())).inner_margin(8.0).corner_radius(4.0);
            let card_w = 276.0_f32.min(ui.available_width().max(228.0));
            let base_coord = if has_ab {
                format!("({}, {})", format_wb_offset(ab_val, 'B', 'A', ab_hi), format_wb_offset(gm_val, 'M', 'G', gm_hi))
            } else {
                format!("(A-B: body, {})", format_wb_offset(gm_val, 'M', 'G', gm_hi))
            };
            let coord_txt = if !k_label.is_empty() {
                format!("{k_label} · {base_coord}")
            } else {
                base_coord
            };
            let push_gm = |next_gm: i64, actions: &mut Vec<Action>| {
                if next_gm != gm_val {
                    actions.push(Action::Set(self.target, gm_sub.slot(), next_gm));
                    if let Some(comp) = comp_gm {
                        actions.push(Action::Set(self.target, comp.slot(), next_gm));
                    }
                }
            };

            frame.show(ui, |ui| {
                ui.set_min_width(card_w);
                ui.set_max_width(card_w);
                ui.add(egui::Label::new(RichText::new(format!("For {option}: White Balance Fine-Tune Grid")).strong()).truncate());
                ui.allocate_ui_with_layout(egui::vec2(card_w, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.label(RichText::new(&coord_txt).monospace().strong().color(ui.visuals().selection.stroke.color));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add_enabled(can_edit && (ab_val != 0 || gm_val != 0), egui::Button::new("Pos. Reset").small()).clicked() {
                            if let Some(ab_sub) = ab_opt {
                                if ab_val != 0 {
                                    actions.push(Action::Set(self.target, ab_sub.slot(), 0));
                                }
                            }
                            push_gm(0, actions);
                        }
                    });
                });
                if let Some(k_sub) = kelvin_sub {
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Color Temp.").small().strong());
                        let can_down = k_can_edit && k_idx.is_some_and(|i| i > 0);
                        if ui.add_enabled(can_down, egui::Button::new("−").small()).clicked() {
                            if let Some(i) = k_idx.filter(|&i| i > 0) {
                                actions.push(Action::Set(self.target, k_sub.slot(), k_offered[i - 1].0));
                            }
                        }
                        let mut next_k = k_cur;
                        ui.add_enabled_ui(k_can_edit, |ui| {
                            egui::ComboBox::from_id_salt(("wb_kelvin", &k_sub.key, self.target))
                                .width(88.0)
                                .selected_text(&k_label)
                                .show_ui(ui, |ui| {
                                    for &(v, ref lbl) in &k_offered {
                                        let txt = if self.show_raw { format!("{lbl}  [{v}]") } else { lbl.clone() };
                                        ui.selectable_value(&mut next_k, Some(v), txt);
                                    }
                                });
                        });
                        if next_k != k_cur {
                            if let Some(v) = next_k {
                                actions.push(Action::Set(self.target, k_sub.slot(), v));
                            }
                        }
                        let can_up = k_can_edit && k_idx.is_some_and(|i| i + 1 < k_offered.len());
                        if ui.add_enabled(can_up, egui::Button::new("+").small()).clicked() {
                            if let Some(i) = k_idx.filter(|&i| i + 1 < k_offered.len()) {
                                actions.push(Action::Set(self.target, k_sub.slot(), k_offered[i + 1].0));
                            }
                        }
                    });
                    let bar_sense = if k_can_edit && k_offered.len() >= 2 { egui::Sense::click_and_drag() } else { egui::Sense::hover() };
                    let (bar_rect, bar_resp) = ui.allocate_exact_size(egui::vec2(card_w, 12.0), bar_sense);
                    if ui.is_rect_visible(bar_rect) {
                        let p = ui.painter_at(bar_rect);
                        let mut gmesh = egui::epaint::Mesh::default();
                        let alpha = if k_can_edit { 255 } else { 140 };
                        let c_warm = egui::Color32::from_rgba_unmultiplied(0xFF, 0x9E, 0x44, alpha);
                        let c_mid = egui::Color32::from_rgba_unmultiplied(0xF4, 0xF6, 0xF8, alpha);
                        let c_cool = egui::Color32::from_rgba_unmultiplied(0x6A, 0xA8, 0xFF, alpha);
                        let mid_x = bar_rect.left() + 0.45 * bar_rect.width();
                        for (pos, col) in [
                            (bar_rect.left_top(), c_warm),
                            (bar_rect.left_bottom(), c_warm),
                            (egui::pos2(mid_x, bar_rect.top()), c_mid),
                            (egui::pos2(mid_x, bar_rect.bottom()), c_mid),
                            (bar_rect.right_top(), c_cool),
                            (bar_rect.right_bottom(), c_cool),
                        ] {
                            gmesh.vertices.push(egui::epaint::Vertex { pos, uv: egui::epaint::WHITE_UV, color: col });
                        }
                        gmesh.add_triangle(0, 2, 3);
                        gmesh.add_triangle(0, 3, 1);
                        gmesh.add_triangle(2, 4, 5);
                        gmesh.add_triangle(2, 5, 3);
                        p.add(egui::Shape::mesh(gmesh));
                        p.rect_stroke(bar_rect, 2.0, egui::Stroke::new(1.0_f32, tone::weak(ui.visuals())), egui::StrokeKind::Inside);
                        if let Some(i) = k_idx {
                            let denom = (k_offered.len().saturating_sub(1)).max(1) as f32;
                            let tx = bar_rect.left() + ((i as f32) / denom) * bar_rect.width();
                            let tc = egui::pos2(tx.clamp(bar_rect.left() + 4.0, bar_rect.right() - 4.0), bar_rect.center().y);
                            p.circle_filled(tc, 4.5, egui::Color32::from_rgb(0xDD, 0x55, 0x33));
                            p.circle_stroke(tc, 5.0, egui::Stroke::new(1.5_f32, egui::Color32::WHITE));
                        }
                    }
                    if k_can_edit && k_offered.len() >= 2 && (bar_resp.clicked() || bar_resp.dragged()) {
                        if let Some(pos) = bar_resp.interact_pointer_pos() {
                            let t = ((pos.x - bar_rect.left()) / bar_rect.width()).clamp(0.0, 1.0);
                            let next_i = (t * ((k_offered.len() - 1) as f32)).round() as usize;
                            if let Some(&(next_v, _)) = k_offered.get(next_i) {
                                if Some(next_v) != k_cur {
                                    actions.push(Action::Set(self.target, k_sub.slot(), next_v));
                                }
                            }
                        }
                    }
                    ui.add_space(4.0);
                }
                let pad_side = 180.0_f32;
                let left_pad = ((card_w - (16.0 + pad_side + 16.0 + 2.0 * ui.spacing().item_spacing.x)) * 0.5).max(0.0);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.add_space(left_pad + 16.0 + ui.spacing().item_spacing.x + pad_side * 0.5 - 5.0);
                        ui.label(RichText::new("G").small().strong().color(egui::Color32::from_rgb(0x00, 0xBB, 0x44)));
                    });
                    ui.horizontal(|ui| {
                        if left_pad > 0.0 {
                            ui.add_space(left_pad);
                        }
                        ui.allocate_ui_with_layout(egui::vec2(16.0, pad_side), egui::Layout::centered_and_justified(egui::Direction::TopDown), |ui| {
                            ui.label(RichText::new("B").small().strong().color(egui::Color32::from_rgb(0x22, 0x44, 0xBB)));
                        });
                        let sense = if can_edit { egui::Sense::click_and_drag() } else { egui::Sense::hover() };
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(pad_side, pad_side), sense);
                        if ui.is_rect_visible(rect) {
                            let painter = ui.painter_at(rect);
                            let fade = |c: [u8; 3]| -> egui::Color32 {
                                if can_edit {
                                    egui::Color32::from_rgb(c[0], c[1], c[2])
                                } else {
                                    egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], 140)
                                }
                            };
                            let mut mesh = egui::epaint::Mesh::default();
                            let tl = rect.left_top();
                            let tr = rect.right_top();
                            let bl = rect.left_bottom();
                            let br = rect.right_bottom();
                            let ctr = rect.center();
                            for (pos, rgb) in [
                                (tl, [0x00, 0xBB, 0x44]),
                                (tr, [0xCC, 0xBB, 0x00]),
                                (bl, [0x22, 0x44, 0xBB]),
                                (br, [0xCC, 0x00, 0x88]),
                                (ctr, [0xC4, 0xCC, 0xCC]),
                            ] {
                                mesh.vertices.push(egui::epaint::Vertex { pos, uv: egui::epaint::WHITE_UV, color: fade(rgb) });
                            }
                            mesh.add_triangle(0, 1, 4);
                            mesh.add_triangle(1, 3, 4);
                            mesh.add_triangle(3, 2, 4);
                            mesh.add_triangle(2, 0, 4);
                            painter.add(egui::Shape::mesh(mesh));
                            let grid_col = egui::Color32::from_rgba_unmultiplied(0, 0, 0, 48);
                            for k in 1..14 {
                                let t = (k as f32) / 14.0;
                                let x = rect.left() + t * rect.width();
                                let y = rect.top() + t * rect.height();
                                painter.line_segment([egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())], egui::Stroke::new(1.0_f32, grid_col));
                                painter.line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)], egui::Stroke::new(1.0_f32, grid_col));
                            }
                            let axis_col = egui::Color32::from_rgba_unmultiplied(20, 20, 20, 140);
                            if !has_ab {
                                painter.line_segment(
                                    [egui::pos2(ctr.x, rect.top()), egui::pos2(ctr.x, rect.bottom())],
                                    egui::Stroke::new(3.2_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 125)),
                                );
                            }
                            painter.line_segment([egui::pos2(ctr.x, rect.top()), egui::pos2(ctr.x, rect.bottom())], egui::Stroke::new(if has_ab { 1.2_f32 } else { 1.8_f32 }, axis_col));
                            painter.line_segment([egui::pos2(rect.left(), ctr.y), egui::pos2(rect.right(), ctr.y)], egui::Stroke::new(1.2_f32, axis_col));
                            painter.rect_stroke(rect, 2.0, egui::Stroke::new(1.0_f32, tone::weak(ui.visuals())), egui::StrokeKind::Inside);

                            let nx = if has_ab {
                                (((ab_val - ab_lo) as f64) / ((ab_hi - ab_lo) as f64)).clamp(0.0, 1.0) as f32
                            } else {
                                0.5
                            };
                            let ny = (1.0 - ((gm_val - gm_lo) as f64) / ((gm_hi - gm_lo) as f64)).clamp(0.0, 1.0) as f32;
                            let pt = egui::pos2(rect.left() + nx * rect.width(), rect.top() + ny * rect.height());
                            let mark_col = egui::Color32::from_rgb(0xDD, 0x55, 0x33);
                            painter.line_segment([egui::pos2(pt.x - 7.0, pt.y), egui::pos2(pt.x + 7.0, pt.y)], egui::Stroke::new(2.0_f32, egui::Color32::WHITE));
                            painter.line_segment([egui::pos2(pt.x, pt.y - 7.0), egui::pos2(pt.x, pt.y + 7.0)], egui::Stroke::new(2.0_f32, egui::Color32::WHITE));
                            painter.circle_filled(pt, 5.0, mark_col);
                            painter.circle_stroke(pt, 5.5, egui::Stroke::new(1.5_f32, egui::Color32::WHITE));
                        }
                        if can_edit && (resp.clicked() || resp.dragged()) {
                            if let Some(pos) = resp.interact_pointer_pos() {
                                if let Some(ab_sub) = ab_opt {
                                    let nx = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0) as f64;
                                    let raw_ab = (ab_lo as f64 + nx * ((ab_hi - ab_lo) as f64)).round() as i64;
                                    let next_ab = snap_to_step(raw_ab, ab_lo, ab_hi, ab_step);
                                    if next_ab != ab_val {
                                        actions.push(Action::Set(self.target, ab_sub.slot(), next_ab));
                                    }
                                }
                                let ny = (1.0 - (pos.y - rect.top()) / rect.height()).clamp(0.0, 1.0) as f64;
                                let raw_gm = (gm_lo as f64 + ny * ((gm_hi - gm_lo) as f64)).round() as i64;
                                let next_gm = snap_to_step(raw_gm, gm_lo, gm_hi, gm_step);
                                push_gm(next_gm, actions);
                            }
                        }
                        ui.allocate_ui_with_layout(egui::vec2(16.0, pad_side), egui::Layout::centered_and_justified(egui::Direction::TopDown), |ui| {
                            ui.label(RichText::new("A").small().strong().color(egui::Color32::from_rgb(0xCC, 0xBB, 0x00)));
                        });
                    });
                    ui.horizontal(|ui| {
                        ui.add_space(left_pad + 16.0 + ui.spacing().item_spacing.x + pad_side * 0.5 - 5.0);
                        ui.label(RichText::new("M").small().strong().color(egui::Color32::from_rgb(0xCC, 0x00, 0x88)));
                    });
                });
                if !has_ab {
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new("Live CAMSET files save only G-M for Custom 1-3 (A-B stays in camera Custom WB memory; Memory slots save the full 2D A-B / G-M grid). Base Kelvin (K) is captured optically via [Custom Setup] and is not stored in CAMSET — choose C.Temp./Filter to dial a K value.")
                                .small()
                                .color(tone::weak(ui.visuals())),
                        )
                        .wrap(),
                    );
                }
            });
            ui.add_space(4.0);
        }
    }
}

pub(crate) fn is_wb_kelvin_sub(s: &Setting) -> bool {
    if !s.scalar || s.values.len() < 50 {
        return false;
    }
    let is_kelvin_lbl = |lbl: &str| -> bool {
        let t = lbl.trim();
        t.len() >= 5
            && (t.ends_with('K') || t.ends_with('k'))
            && t[..t.len() - 1].trim().len() == 4
            && t[..t.len() - 1].trim().bytes().all(|b| b.is_ascii_digit())
    };
    is_kelvin_lbl(&s.values[0].1) && is_kelvin_lbl(&s.values[s.values.len() - 1].1)
}

pub(crate) fn wb_fine_tune_axis(name: &str) -> Option<&'static str> {
    let low = name.to_ascii_lowercase();
    if !low.contains("wb fine-tune")
        && !low.contains("white balance adjustment")
        && !low.contains("white balance:")
    {
        return None;
    }
    if name.contains("A-B") {
        Some("A-B")
    } else if name.contains("G-M") {
        Some("G-M")
    } else {
        None
    }
}

fn wb_pad_bounds(range: Option<(i64, i64)>, cur_val: i64) -> (i64, i64) {
    let (lo, hi) = range.unwrap_or((-7000, 7000));
    if (lo, hi) == (-14000, 14000) && cur_val.abs() <= 7000 {
        (-7000, 7000)
    } else {
        (lo, hi)
    }
}

pub(crate) fn companion_global_wb_gm<'a>(
    target: usize,
    set_gm: &Setting,
    option: &str,
    group: &'a [Setting],
) -> Option<&'a Setting> {
    if target == 0 || set_gm.area != "set" || wb_fine_tune_axis(&set_gm.name) != Some("G-M") {
        return None;
    }
    group.iter().find(|o| {
        o.area == "global"
            && o.in_sets
            && o.under_option.as_deref() == Some(option)
            && wb_fine_tune_axis(&o.name) == Some("G-M")
    })
}

fn stepper_height(ui: &egui::Ui) -> f32 {
    ui.spacing().interact_size.y
        .max(ui.text_style_height(&egui::TextStyle::Button) + 2.0 * ui.spacing().button_padding.y)
}

pub(crate) fn format_wb_offset(v: i64, neg_ch: char, pos_ch: char, hi: i64) -> String {
    if v == 0 {
        return "0".to_string();
    }
    let ch = if v < 0 { neg_ch } else { pos_ch };
    let mag = v.unsigned_abs();
    if hi.abs() >= 1000 {
        let whole = mag / 1000;
        let rem = mag % 1000;
        if rem == 0 {
            format!("{ch}{whole}")
        } else {
            let frac = format!("{rem:03}").trim_end_matches('0').to_string();
            format!("{ch}{whole}.{frac}")
        }
    } else {
        format!("{ch}{mag}")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PresetFocusZoomSlot {
    pub(crate) slot: usize,
    pub(crate) registered: bool,
    pub(crate) status: String,
    pub(crate) lens: String,
    pub(crate) serial: String,
    pub(crate) focal_length: String,
    pub(crate) focus_pos: String,
    pub(crate) zoom_pos: String,
}

pub(crate) fn focus_orientation_slot(name: &str) -> Option<(String, usize)> {
    for (pat, rep, col) in [
        (" (vertical, grip up, grid index)", " (grid index)", 1usize),
        (" (vertical, grip down, grid index)", " (grid index)", 2usize),
        (" (horizontal, grid index)", " (grid index)", 0usize),
        (" (AF Area Reg., vertical, grip up)", " (AF Area Reg.)", 1usize),
        (" (AF Area Reg., vertical, grip down)", " (AF Area Reg.)", 2usize),
        (" (AF Area Reg., horizontal)", " (AF Area Reg.)", 0usize),
        (" (vertical, grip up)", "", 1usize),
        (" (vertical, grip down)", "", 2usize),
        (" (vertical, orientation 1)", "", 1usize),
        (" (vertical, orientation 2)", "", 2usize),
        (" (horizontal)", "", 0usize),
        (" 270 Degrees SET", " SET", 1usize),
        (" 90 Degrees SET", " SET", 2usize),
        (" 0 Degrees SET", " SET", 0usize),
        (" 270 Degrees (stills)", " (stills)", 1usize),
        (" 90 Degrees (stills)", " (stills)", 2usize),
        (" 0 Degrees (stills)", " (stills)", 0usize),
        (" 270 Degrees (movie)", " (movie)", 1usize),
        (" 90 Degrees (movie)", " (movie)", 2usize),
        (" 0 Degrees (movie)", " (movie)", 0usize),
        (" 270 Degrees", "", 1usize),
        (" 90 Degrees", "", 2usize),
        (" 0 Degrees", "", 0usize),
    ] {
        if let Some(stem) = name.strip_suffix(pat) {
            let clean_stem = match format!("{stem}{rep}").as_str() {
                "Focus Area memory" => "Focus Area".to_string(),
                "Spot size memory" => "Spot Size".to_string(),
                "Tracking start area memory" | "Tracking focus area" => "Tracking Start Area".to_string(),
                "Autofocus Area Zone" => "Zone Position".to_string(),
                "Registered AF area: kind" | "Registration Autofocus Area Contrast Detect AF" => {
                    "Registered AF area: Kind".to_string()
                }
                "Registered AF area: area" | "Registration Autofocus Area Contrast Detect AF SET" => {
                    "Registered AF area: Area".to_string()
                }
                "Registration Autofocus Area Contrast Detect AF Flexible Spot" => {
                    "Registered AF area: Spot Size".to_string()
                }
                "Registration Autofocus Area Contrast Detect AF Custom" => {
                    "Registered AF area: Custom Area".to_string()
                }
                "Registered AF area: Tracking start area"
                | "Registration Autofocus Area Contrast Detect AF Tracking AF" => {
                    "Registered AF area: Tracking start area".to_string()
                }
                "Registration Autofocus Area Zone" => "Registered AF area: Zone Position".to_string(),
                other => other.to_string(),
            };
            return Some((clean_stem, col));
        }
    }
    None
}

/// What a row of a view of one menu shows of the greys the file does not decide alone (`App::grey`): whether it is
/// dimmed, and the words beside it ("grey in S&Q"). Never hidden, never view only.
pub(crate) struct Grey {
    pub(crate) dim: bool,
    pub(crate) note: Option<String>,
}

/// A line of the detail panel about a grey (`App::grey_lines`): its words; whether it represents a conditional rule
/// (`is_rule`, vs `grey_in` badge text); the Activate it offers (section, slot, unlock value, name, unlock_label);
/// why it offers none where its modes are none of the view's (`muted`); and, for an HDMI condition, `cable`.
pub(crate) struct GreyLine {
    pub(crate) text: String,
    pub(crate) is_rule: bool,
    pub(crate) activate: Option<(usize, Slot, i64, String, String)>,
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

type ClauseHit<'a> = (&'a camset_editor::schema::InactiveRule, usize, Slot, Option<i64>);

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

    /// When a copy carries no grey rules of its own, fall back to its `copy_of` main setting.
    fn grey_owner<'a>(&'a self, s: &'a Setting) -> &'a Setting {
        if s.grey_in.is_empty()
            && s.inactive_when.is_none()
            && s.inactive_if.is_none()
            && s.inactive_rules.is_empty()
            && s.option_inactive.is_empty()
        {
            self.main_of(s).unwrap_or(s)
        } else {
            s
        }
    }

    /// The modes `s` is grey in whatever the file holds (`grey_in`), where it names any and the definition names them all.
    fn grey_in_modes(&self, s: &Setting) -> Option<Vec<String>> {
        self.named_modes(&self.grey_owner(s).grey_in).filter(|l| !l.is_empty())
    }

    /// The detail's words for `grey_in` ("The camera greys this out in S&Q and Time-lapse."), for every user.
    pub(crate) fn grey_in_words(&self, s: &Setting) -> Option<String> {
        self.grey_in_modes(s).map(|l| format!("The camera greys this out in {}.", modes_words(&l)))
    }

    /// Format a blocker slot's held value using its array index when present.
    pub(crate) fn describe_slot(schema: &Schema, slot: Slot, value: Option<i64>) -> String {
        if let Some(s) = schema.settings.iter().find(|s| s.id == slot.0 && s.index == slot.1) {
            return Self::describe(s, value);
        }
        Self::describe_record(schema, slot.0, value)
    }

    /// Which section and slot hold a grey blocker (`record`, optional `index`) when editing set `target` in `src`:
    /// `target` itself when present there (`in_sets` blockers); otherwise the camera's memory exposure mode
    /// (`exposure.memory_mode_key`) when `index` is None and `record` is the live exposure mode (`exposure.mode_key`)
    /// with matching labels on `codes` (or all values when empty); otherwise section `0` when live-only.
    pub(crate) fn blocker_target_for_codes(&self, src: Src, target: usize, record: u16, index: Option<u16>, codes: &[i64]) -> (usize, Slot) {
        let Some(doc) = self.doc_for(src) else { return (target, (record, index)) };
        let slot = (record, index);
        if target == 0 || doc.value(target, slot).is_some() {
            return (target, slot);
        }
        if index.is_none() {
            if let Some(ex) = &self.schema.camera.exposure {
                let find = |k: &str| (!k.is_empty()).then(|| self.index_of_key(k).map(|i| &self.schema.settings[i])).flatten();
                if let (Some(live), Some(mem)) = (find(&ex.mode_key), find(&ex.memory_mode_key)) {
                    let codes_match = if codes.is_empty() {
                        mem.values.iter().all(|(v, l)| live.label_for(*v) == Some(l.as_str()))
                    } else {
                        codes.iter().any(|c| mem.label_for(*c).is_some())
                            && mem.values.iter().filter(|(v, _)| codes.contains(v)).all(|(v, l)| live.label_for(*v) == Some(l.as_str()))
                    };
                    if live.id == record && live.index.is_none() && mem.index.is_none() && mem.in_sets
                        && doc.value(target, (mem.id, None)).is_some()
                        && codes_match
                    {
                        return (target, (mem.id, None));
                    }
                }
            }
        }
        if doc.value(0, slot).is_some() {
            return (0, slot);
        }
        (target, slot)
    }

    /// Resolve a grey-rule blocker to `(section, slot)`, following `row_record` in `menu` outside Expert mode's
    /// "Copies separately".
    pub(crate) fn blocker_target_in_for_codes(&self, src: Src, target: usize, record: u16, index: Option<u16>, menu: Option<&str>, codes: &[i64]) -> (usize, Slot) {
        let (sec, slot) = self.blocker_target_for_codes(src, target, record, index, codes);
        let (Some(m), Some(doc)) = (menu, self.doc_for(src)) else { return (sec, slot) };
        if self.expert_mode_copies() {
            return (sec, slot);
        }
        let base_idx = self.setting_indices_at_slot(slot)
            .into_iter()
            .find(|&i| {
                let s = &self.schema.settings[i];
                kept_in(s, sec) && !s.copies.is_empty()
            });
        let Some(base) = base_idx.map(|i| &self.schema.settings[i]) else {
            return (sec, slot);
        };
        let shown = self.row_record(base, m, &self.bind_for(sec));
        if shown.key != base.key && kept_in(shown, sec) && doc.value(sec, shown.slot()).is_some() {
            (sec, shown.slot())
        } else {
            (sec, slot)
        }
    }

    /// `s`'s `inactive_when` where its rule holds in set `target` and menu `menu` by the file, with the blocker's
    /// section, slot, and value there.
    pub(crate) fn inactive_when_holds<'a>(&'a self, s: &'a Setting, target: usize, menu: Option<&str>) -> Option<(&'a camset_editor::schema::InactiveRule, usize, Slot, Option<i64>)> {
        let r = self.grey_owner(s).inactive_when.as_ref()?;
        let (sec, slot) = self.blocker_target_in_for_codes(Src::A, target, r.record, r.index, menu, &r.values);
        let v = self.doc.as_ref()?.value(sec, slot);
        r.inactive(v).then_some((r, sec, slot, v))
    }

    /// Evaluate a conjunction of `InactiveRule`s scoped optionally by `family`.
    fn inactive_clause_holds<'a>(
        &self,
        all: &'a [camset_editor::schema::InactiveRule],
        family: &[String],
        target: usize,
        menu: Option<&str>,
    ) -> Option<Vec<ClauseHit<'a>>> {
        self.inactive_clause_holds_for(Src::A, all, family, target, menu)
    }

    fn inactive_clause_holds_for<'a>(
        &self,
        src: Src,
        all: &'a [camset_editor::schema::InactiveRule],
        family: &[String],
        target: usize,
        menu: Option<&str>,
    ) -> Option<Vec<ClauseHit<'a>>> {
        if all.is_empty() {
            return None;
        }
        self.named_modes(family)?;
        let doc = self.doc_for(src)?;
        let mut out = Vec::with_capacity(all.len());
        for r in all {
            let (sec, slot) = self.blocker_target_in_for_codes(src, target, r.record, r.index, menu, &r.values);
            let v = doc.value(sec, slot);
            if !r.inactive(v) {
                return None;
            }
            out.push((r, sec, slot, v));
        }
        Some(out)
    }

    /// `s`'s `inactive_if` where its rule holds in set `target` and menu `menu` by the file (and the definition names
    /// its modes), with the blocker's section, slot, and value there.
    fn inactive_if_holds<'a>(&'a self, s: &'a Setting, target: usize, menu: Option<&str>) -> Option<(&'a camset_editor::schema::InactiveIf, usize, Slot, Option<i64>)> {
        let r = self.grey_owner(s).inactive_if.as_ref()?;
        self.named_modes(&r.family)?;
        let (sec, slot) = self.blocker_target_in_for_codes(Src::A, target, r.rule.record, r.rule.index, menu, &r.rule.values);
        let v = self.doc.as_ref()?.value(sec, slot);
        r.rule.inactive(v).then_some((r, sec, slot, v))
    }

    fn format_clause_hits(&self, hits: &[ClauseHit<'_>]) -> String {
        hits.iter()
            .map(|(r, _sec, slot, v)| format!("{} = {}", r.name, Self::describe_slot(&self.schema, *slot, *v)))
            .collect::<Vec<_>>()
            .join(" and ")
    }

    /// Whether a specific option value `v` of `s` is conditionally greyed in `menu` / `target` (`option_inactive`),
    /// returning `(reason_text, dim)`.
    pub(crate) fn option_grey(&self, s: &Setting, v: i64, target: usize, menu: Option<&str>) -> Option<(String, bool)> {
        self.option_grey_for(Src::A, s, v, target, menu)
    }

    pub(crate) fn option_grey_for(&self, src: Src, s: &Setting, v: i64, target: usize, menu: Option<&str>) -> Option<(String, bool)> {
        let g = self.grey_owner(s);
        if g.option_inactive.is_empty() {
            return None;
        }
        let view = self.view_modes(target, menu);
        let mut texts = Vec::new();
        let mut dim = false;
        for entry in &g.option_inactive {
            if !entry.option_values.contains(&v) {
                continue;
            }
            let Some(hits) = self.inactive_clause_holds_for(src, &entry.all, &entry.family, target, menu) else {
                continue;
            };
            let covered: Vec<String> = view.iter().filter(|m| entry.family.contains(m)).cloned().collect();
            let all_modes = entry.family.is_empty() || (!covered.is_empty() && covered.len() == view.len());
            let some_modes = !all_modes && !covered.is_empty();
            if !all_modes && !some_modes {
                continue;
            }
            let what = self.format_clause_hits(&hits);
            let device = if entry.hdmi_device { " and a device is connected to the HDMI socket" } else { "" };
            let only = if entry.family.is_empty() { String::new() } else { format!(", in {} only", modes_words(&entry.family)) };
            texts.push(format!("Greyed out on the camera while {what}{device}{only}."));
            if !entry.hdmi_device && all_modes {
                dim = true;
            }
        }
        (!texts.is_empty()).then(|| (texts.join("\n"), dim))
    }

    /// What a row of `s` shows in a view of menu `menu` for set `target` (`view_modes`) of the greys the camera keeps.
    pub(crate) fn grey(&self, s: &Setting, target: usize, menu: Option<&str>) -> Grey {
        let g = self.grey_owner(s);
        let view = self.view_modes(target, menu);
        let covered = |list: &[String]| -> Vec<String> { view.iter().filter(|m| list.contains(m)).cloned().collect() };
        let mut dim = self.inactive_when_holds(s, target, menu).is_some();
        let mut notes: Vec<String> = Vec::new();
        let mut push_note = |n: String| {
            if !notes.contains(&n) {
                notes.push(n);
            }
        };
        if let Some(list) = self.grey_in_modes(s) {
            let c = covered(&list);
            if !c.is_empty() && c.len() == view.len() {
                dim = true;
            } else if !c.is_empty() {
                push_note(format!("grey in {}", modes_words(&c)));
            }
        }
        if let Some((r, _sec, slot, v)) = self.inactive_if_holds(s, target, menu) {
            let c = covered(&r.family);
            let all = r.family.is_empty() || (!c.is_empty() && c.len() == view.len());
            let some = !all && !c.is_empty();
            if r.hdmi_device {
                if all || some {
                    let modes = if some { format!(", in {}", modes_words(&c)) } else { String::new() };
                    push_note(format!("greyed with an HDMI device connected{modes}"));
                }
            } else if all {
                dim = true;
            } else if some {
                push_note(format!("greyed while {} = {}, in {}", r.rule.name, Self::describe_slot(&self.schema, slot, v), modes_words(&c)));
            }
        }
        for clause in &g.inactive_rules {
            if let Some(hits) = self.inactive_clause_holds(&clause.all, &clause.family, target, menu) {
                let c = covered(&clause.family);
                let all = clause.family.is_empty() || (!c.is_empty() && c.len() == view.len());
                let some = !all && !c.is_empty();
                if clause.hdmi_device {
                    if all || some {
                        let modes = if some { format!(", in {}", modes_words(&c)) } else { String::new() };
                        push_note(format!("greyed with an HDMI device connected{modes}"));
                    }
                } else if all {
                    dim = true;
                } else if some {
                    push_note(format!("greyed while {}, in {}", self.format_clause_hits(&hits), modes_words(&c)));
                }
            }
        }
        Grey { dim, note: (!notes.is_empty()).then(|| notes.join("; ")) }
    }

    fn build_rule_line(
        &self,
        prefix: &str,
        family: &[String],
        hdmi_device: bool,
        hits: &[ClauseHit<'_>],
        target: usize,
        menu: Option<&str>,
    ) -> GreyLine {
        let what = self.format_clause_hits(hits);
        let device = if hdmi_device { " and a device is connected to the HDMI socket" } else { "" };
        let only = if family.is_empty() { String::new() } else { format!(", in {} only", modes_words(family)) };
        let view = self.view_modes(target, menu);
        let here = family.is_empty() || family.iter().any(|m| view.contains(m));
        let activate = if here {
            let candidates: Vec<_> = hits.iter().filter_map(|(r, sec, slot, _)| {
                let unlock = r.unlock.filter(|_| !r.unlock_label.is_empty())?;
                Some((r, *sec, *slot, unlock))
            }).collect();
            candidates.iter().find(|(_, sec, slot, unlock)| self.activate_blocked_why(*sec, *slot, *unlock).is_none())
                .or_else(|| candidates.first())
                .map(|(r, sec, slot, unlock)| (*sec, *slot, *unlock, r.name.clone(), r.unlock_label.clone()))
        } else {
            None
        };
        GreyLine {
            text: format!("{prefix}{what}{device}{only}."),
            is_rule: true,
            activate,
            muted: (!here).then(|| format!("Nothing to activate in this menu: the camera greys it in {} only.", modes_words(family))),
            cable: hdmi_device.then(|| "Unplugging the HDMI device is yours to do: Activate changes the setting only.".to_string()),
        }
    }

    /// The detail panel's lines about `s`'s greys in set `target` as menu `menu` shows it.
    pub(crate) fn grey_lines(&self, s: &Setting, target: usize, menu: Option<&str>) -> Vec<GreyLine> {
        let g = self.grey_owner(s);
        let mut out: Vec<GreyLine> = self.grey_in_words(s).into_iter().map(|text| GreyLine {
            text, is_rule: false, activate: None, muted: None, cable: None,
        }).collect();
        if let Some((r, sec, slot, v)) = self.inactive_if_holds(s, target, menu) {
            out.push(self.build_rule_line("Greyed out on the camera while ", &r.family, r.hdmi_device, &[(&r.rule, sec, slot, v)], target, menu));
        }
        for clause in &g.inactive_rules {
            if let Some(hits) = self.inactive_clause_holds(&clause.all, &clause.family, target, menu) {
                out.push(self.build_rule_line("Greyed out on the camera while ", &clause.family, clause.hdmi_device, &hits, target, menu));
            }
        }
        if let Some(cur) = self.doc.as_ref().and_then(|d| d.value(target, s.slot())) {
            for entry in &g.option_inactive {
                if entry.option_values.contains(&cur) {
                    if let Some(hits) = self.inactive_clause_holds(&entry.all, &entry.family, target, menu) {
                        let prefix = format!("Option \"{}\" is greyed out on the camera while ", Self::describe(s, Some(cur)));
                        out.push(self.build_rule_line(&prefix, &entry.family, entry.hdmi_device, &hits, target, menu));
                    }
                }
            }
        }
        out
    }

    /// Active grey-rule lines (`inactive_when` first when it holds, then conditional rule lines from `grey_lines`)
    /// in clause order, so web rows and `"activate"` share one index mapping.
    pub(crate) fn active_grey_rules(&self, s: &Setting, target: usize, menu: Option<&str>) -> Vec<GreyLine> {
        let mut out = Vec::new();
        if let Some((r, sec, slot, bv)) = self.inactive_when_holds(s, target, menu) {
            out.push(GreyLine {
                text: format!(
                    "Greyed out on the camera while {} = {}. The value is kept and takes effect when {} changes.",
                    r.name, Self::describe_slot(&self.schema, slot, bv), r.name
                ),
                is_rule: true,
                activate: r.unlock.filter(|_| !r.unlock_label.is_empty()).map(|u| (sec, slot, u, r.name.clone(), r.unlock_label.clone())),
                muted: None,
                cable: None,
            });
        }
        out.extend(self.grey_lines(s, target, menu).into_iter().filter(|l| l.is_rule));
        out
    }

    /// The switch Activate sets for `s` in set `target` as menu `menu` shows it.
    pub(crate) fn activate_rule(&self, s: &Setting, target: usize, menu: Option<&str>) -> Option<(usize, Slot, i64, String, String)> {
        self.active_grey_rules(s, target, menu).into_iter().find_map(|l| l.activate)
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
        let resting: std::collections::HashSet<usize> = menu_rows::order(&app.view_lines(&tab, &home, &color)).into_iter().collect();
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
        let resting_lines = app.view_lines(&tab, &home, rows);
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
        assert_eq!(lines[0].activate.as_ref().map(|a| (a.0, a.1, a.2)), Some((0, (584, None), 4)));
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
        assert!(lines[0].activate.as_ref().is_some_and(|a| a.0 == 0 && a.1 == (1180, None) && a.2 == 1) && lines[0].cable.is_some());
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
        assert_eq!(app.activate_rule(&zoom, 0, Some("S&Q")).map(|a| (a.0, a.1, a.2)), Some((0, (584, None), 4)), "the window's switch");
        assert_eq!(row(&mut app, "S&Q")["inactive"]["unlock"], "Activate (set S&Q Frame Rate to 60fps)", "the page's button");
        assert_eq!(press(&mut app, "S&Q").status, 200);
        assert_eq!((value(&app, 584), value(&app, 1180)), (Some(4), Some(1)), "S&Q Frame Rate set, HDMI Info. Display left");
        let refused = press(&mut app, "S&Q");
        assert!(refused.status == 409 && String::from_utf8_lossy(&refused.body).contains("Nothing to activate here"), "neither holds now: refused");
        // inactive_when's holds: its own switch
        put(&mut app, 0, 1180, 0);
        assert_eq!(app.activate_rule(&zoom, 0, Some("S&Q")).map(|a| (a.0, a.1, a.2)), Some((0, (1180, None), 1)));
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
            s.inactive_rules.clear();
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
        assert_eq!(app.activate_rule(&framing, 1, Some("Movie")).map(|a| (a.0, a.1, a.2)), Some((0, (0x0470, None), 0)));
        assert_eq!(answer(&mut app, "activate", serde_json::json!({ "target": 1, "key": framing.key, "menu": "Movie" })).status, 200);
        assert_eq!(val(&app, 0, 0x0470), Some(0));

        // 2. Exposure mode maps 0x10b6 -> 0x0b8d in Memory 1 (M=4 in set 1 while P=1 in section 0)
        put(&mut app, 0, 0x10b6, 1);
        put(&mut app, 1, 0x0b8d, 4);
        assert!(app.grey(&iso_min, 1, Some("Still")).dim);
        assert_eq!(app.activate_rule(&iso_min, 1, Some("Still")).map(|a| (a.0, a.1, a.2)), Some((1, (0x0b8d, None), 1)));
        assert_eq!(answer(&mut app, "activate", serde_json::json!({ "target": 1, "key": iso_min.key, "menu": "Still" })).status, 200);
        assert_eq!((val(&app, 1, 0x0b8d), val(&app, 0, 0x10b6)), (Some(1), Some(1)));

        // 3. Live-only HDMI inactive_if on in_sets: true Aspect Marker Level (0x1476) works in Memory 1
        put(&mut app, 0, 0x049c, 0);
        assert_eq!(app.grey(&aspect, 1, Some("Still")).note.as_deref(), Some("greyed with an HDMI device connected"));
        assert_eq!(app.activate_rule(&aspect, 1, Some("Still")).map(|a| (a.0, a.1, a.2)), Some((0, (0x049c, None), 1)));
        assert_eq!(answer(&mut app, "activate", serde_json::json!({ "target": 1, "key": aspect.key, "menu": "Still" })).status, 200);
        assert_eq!(val(&app, 0, 0x049c), Some(1));
        done(&dir, &user);
    }

    #[test]
    fn indexed_compound_and_option_inactive_work_in_desktop_and_web() {
        use crate::document::Action;
        use crate::web::tests::answer;
        let (mut app, dir, user) = sample_app("grey_ext", Some(grey_stub));
        let arr = app.schema.settings.iter().find(|s| {
            s.index == Some(1) && !s.expert && !s.disputed && s.values.len() >= 2
                && app.doc.as_ref().unwrap().value(0, (s.id, Some(0))).is_some()
                && app.doc.as_ref().unwrap().value(0, (s.id, Some(1))).is_some()
        }).expect("an editable array setting in sample").clone();
        let (v0, v1) = (arr.values[0].0, arr.values[1].0);
        let l0 = arr.values[0].1.clone();
        let zoom_vals: Vec<i64> = by(&app, "global:0x02ff").values.iter().map(|(v, _)| *v).collect();
        let (zv0, zv1) = (zoom_vals[0], zoom_vals[1]);

        for s in app.schema.settings.iter_mut() {
            if s.key == "global:0x02ff" {
                s.inactive_if = None;
                s.inactive_rules.clear();
                s.inactive_when = Some(serde_json::from_value(serde_json::json!({
                    "record": arr.id, "index": 1, "name": arr.name, "values": [v1], "unlock": v0, "unlock_label": l0
                })).unwrap());
                s.option_inactive = vec![serde_json::from_value(serde_json::json!({
                    "option_values": [zv1],
                    "all": [{ "record": 1180, "name": "HDMI Info. Display", "values": [0], "unlock": 1, "unlock_label": "Off" }],
                    "family": ["Movie"]
                })).unwrap()];
            } else if s.key == "global:0x0332" {
                s.grey_in.clear();
                s.inactive_rules = vec![
                    serde_json::from_value(serde_json::json!({
                        "all": [
                            { "record": 584, "name": "S&Q Frame Rate", "values": [2], "unlock": 4, "unlock_label": "60fps" },
                            { "record": 1180, "name": "HDMI Info. Display", "values": [0], "unlock": 1, "unlock_label": "Off" }
                        ],
                        "family": ["Movie", "S&Q"]
                    })).unwrap(),
                    serde_json::from_value(serde_json::json!({
                        "all": [{ "record": 0x0470, "name": "Touch Operation", "values": [2], "unlock": 0, "unlock_label": "Off" }],
                        "family": ["S&Q"]
                    })).unwrap(),
                ];
            }
        }
        app.schema_gen += 1;

        let zoom = by(&app, "global:0x02ff");
        let slow = by(&app, "global:0x0332");
        let slot_val = |app: &App, id: u16, idx: Option<u16>| app.doc.as_ref().unwrap().value(0, (id, idx));

        // 1. Array index isolation: slot 0 holding v1 does NOT trigger rule bound to index 1
        assert_eq!(app.apply(vec![Action::Set(0, (arr.id, Some(0)), v1), Action::Set(0, (arr.id, Some(1)), v0)]), None);
        assert!(!app.grey(&zoom, 0, Some("Still")).dim);
        assert!(app.activate_rule(&zoom, 0, Some("Still")).is_none());

        // Putting v1 in slot 1 triggers inactive_when and Activate targets (arr.id, Some(1)) leaving slot 0 alone
        assert_eq!(app.apply(vec![Action::Set(0, (arr.id, Some(1)), v1)]), None);
        assert!(app.grey(&zoom, 0, Some("Still")).dim);
        assert_eq!(app.activate_rule(&zoom, 0, Some("Still")).map(|a| (a.0, a.1, a.2)), Some((0, (arr.id, Some(1)), v0)));
        assert_eq!(answer(&mut app, "activate", serde_json::json!({ "target": 0, "key": zoom.key, "menu": "Still" })).status, 200);
        assert_eq!((slot_val(&app, arr.id, Some(0)), slot_val(&app, arr.id, Some(1))), (Some(v1), Some(v0)));

        // 2. Option-level greying in Movie (dim = true because family Movie covers Movie view; note present even when zoom holds zv0)
        put(&mut app, 0, LIVE_MODE, 0);
        put(&mut app, 0, 1180, 0);
        assert!(app.option_grey(&zoom, zv0, 0, Some("Movie")).is_none());
        let og = app.option_grey(&zoom, zv1, 0, Some("Movie")).expect("option zv1 greyed in Movie");
        assert!(og.1 && og.0.contains("HDMI Info. Display"));
        assert!(app.apply(vec![Action::Set(0, zoom.slot(), zv1)]).is_none());
        assert!(app.grey_lines(&zoom, 0, Some("Movie")).iter().any(|l| l.is_rule && l.text.contains("Option \"")));

        // 3. Compound AND/OR inactive_rules: partial AND does not trigger; two active clauses show two lines & clause 1 Activate
        put(&mut app, 0, 584, 2);
        put(&mut app, 0, 1180, 1);
        put(&mut app, 0, 0x0470, 0);
        assert!(app.grey_lines(&slow, 0, Some("S&Q")).is_empty(), "only one conjunct of clause 0 holds");

        put(&mut app, 0, 1180, 0);
        put(&mut app, 0, 0x0470, 2);
        let lines: Vec<_> = app.grey_lines(&slow, 0, Some("S&Q")).into_iter().filter(|l| l.is_rule).collect();
        assert_eq!(lines.len(), 2, "both OR clauses hold");
        assert_eq!(answer(&mut app, "activate", serde_json::json!({ "target": 0, "key": slow.key, "menu": "S&Q", "clause": 1 })).status, 200);
        assert_eq!((slot_val(&app, 0x0470, None), slot_val(&app, 584, None), slot_val(&app, 1180, None)), (Some(0), Some(2), Some(0)));
        done(&dir, &user);
    }

    #[test]
    fn describe_record_elements_and_blocker_target_subset_labels() {
        let (mut app, dir, user) = sample_app("w3_detail", None);
        let mut s = by(&app, "global:0x02ff");
        s.scalar = false;
        s.index = None;
        s.text = None;
        s.values = vec![(0, "Off".into()), (1, "On".into())].into();
        let rec = camset_editor::camset::Record { id: 1, elem_size: 2, count: 3, value: vec![0, 0, 1, 0, 0, 0] };
        assert_eq!(App::describe_record_elements(&s, &rec).as_deref(), Some("[Off, On, Off]"));

        // Verify subset-label agreement in `blocker_target_in_for_codes` (master 0x0053 -> copies 0x0e12 Stills / 0x0e14 Movie)
        for st in app.schema.settings.iter_mut() {
            if st.key == "global:0x0053" || st.key == "global:0x0e12" || st.key == "global:0x0e14" {
                st.values = vec![(0, "Off".into()), (1, "Off".into()), (2, "PP1".into()), (3, "PP2".into())].into();
            }
        }
        app.schema_gen += 1;
        put(&mut app, 0, 0x014a, 1); // Keeps Picture Profile apart for Stills vs Movie
        put(&mut app, 0, 0x0053, 3);
        put(&mut app, 0, 0x0e12, 3); // Stills copy matches live while live_mode is Stills
        put(&mut app, 0, 0x0e14, 1); // Movie copy holds code 1 ("Off")
        // Movie menu while live_mode is Stills routes to Movie copy 0x0e14; Still menu stays on live 0x0053
        assert_eq!(app.blocker_target_in_for_codes(Src::A, 0, 0x0053, None, Some("Movie"), &[0]), (0, (0x0e14, None)));
        assert_eq!(app.blocker_target_in_for_codes(Src::A, 0, 0x0053, None, Some("Still"), &[0]), (0, (0x0053, None)));
        done(&dir, &user);
    }
}

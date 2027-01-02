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

pub(crate) struct RangeGaugeSpec {
    pub(crate) cur_val: i64,
    pub(crate) lo: i64,
    pub(crate) hi: i64,
    pub(crate) step: i64,
    pub(crate) bipolar: bool,
    pub(crate) width: f32,
    pub(crate) editable: bool,
    pub(crate) edited: bool,
}

/// Target setting and surrounding section context passed to detail panel entry points.
pub(crate) struct DetailTarget<'a> {
    pub(crate) tab: &'a str,
    pub(crate) group: &'a str,
    pub(crate) linked: &'a [Setting],
    pub(crate) group_rows: Option<&'a [Vec<Setting>]>,
    pub(crate) editable: bool,
}

/// Display and edit flags for `App::option_choice_ui_for`.
#[derive(Clone, Copy)]
pub(crate) struct ChoiceOpts {
    pub(crate) cur: Option<i64>,
    pub(crate) orig: Option<i64>,
    pub(crate) can_edit: bool,
    pub(crate) weak: bool,
}

/// Context for `App::orientation_grid_ui`.
pub(crate) struct OrientGridCtx<'a> {
    pub(crate) salt: (&'a str, usize),
    pub(crate) rows: &'a [(String, [Option<&'a Setting>; 3])],
    pub(crate) focus_key: Option<&'a str>,
    pub(crate) editable: bool,
    pub(crate) show_vh_note: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct CompactNavOpts {
    pub(crate) editable: bool,
    pub(crate) combo_width: f32,
    pub(crate) key_activate: bool,
    pub(crate) key_val_step: i32,
}

struct DetailAccessCtx<'a> {
    editable: bool,
    foreign: Option<&'a str>,
    locked: Option<&'a (String, String)>,
    space_after_locked: bool,
}

struct ActivateTarget<'a> {
    sec: usize,
    slot: Slot,
    unlock: i64,
    name: &'a str,
    label: &'a str,
}

#[derive(Clone, Copy)]
struct FooterState {
    cur: Option<i64>,
    changed: bool,
    mention_linked: bool,
}

struct InlineRowCtx<'a> {
    label_w: f32,
    editable: bool,
    focused: bool,
    key_activate: bool,
    key_val_step: i32,
    scroll: &'a mut bool,
}

#[derive(Clone, Copy)]
struct InlineOwner<'a> {
    owner_name: &'a str,
    owner_key: &'a str,
    option: &'a str,
    sub_rows: &'a [Vec<Setting>],
    sub_lines: &'a [Line],
}

/// Paint a sleek interactive camera-style horizontal gauge bar for bounded scales (`Creative Look`, `Picture Profile`, etc.).
pub(crate) fn paint_range_gauge(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    spec: RangeGaugeSpec,
) -> Option<i64> {
    let RangeGaugeSpec { cur_val, lo, hi, step, bipolar, width, editable, edited } = spec;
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
        tone::focus(v)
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
    *v = (*v).clamp(lo, hi);
    let d = egui::DragValue::new(v).range(lo..=hi).speed(0.2 * step as f64)
        .suffix(if s.unit.is_empty() { String::new() } else { format!(" {}", s.unit) });
    if s.effective_shown_as().is_none() {
        return d;
    }
    d.custom_formatter(move |n, _| s.shown_number(n.round() as i64)).custom_parser(move |t| s.stored_number(t).map(|x| x as f64))
}

/// A number's range in words, in the terms it is shown in (`shown_as`): "0 – 100 %, in steps of 5"; the step when it
/// is more than one stored unit, or shown other than as stored ("in steps of 0.1").
pub(crate) fn range_words(s: &Setting, lo: i64, hi: i64, step: i64) -> String {
    let (a, b) = (s.shown_number(lo), s.shown_number(hi));
    let unit_part = if s.unit.is_empty() { String::new() } else { format!(" {}", s.unit) };
    if step > 1 || s.effective_shown_as().is_some() {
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

/// Structural check (100% data-driven): true when the definition marks a setting's flat values as an ordered numeric/stop/unit scale.
pub(crate) fn is_ordered_scale(s: &Setting) -> bool {
    s.ordered_scale
}

/// When `s` is an ordered numeric/stop scale (`is_ordered_scale`) and `v` is a reset-only factory sentinel
/// (`not_offered` with `held: true` and not listed in `empty_sentinel_values`) sitting below the scale's lowest offered stop,
/// the camera clamps and displays that lowest offered stop (`(floor_v, floor_label)`).
pub(crate) fn clamped_scale_floor(s: &Setting, v: i64) -> Option<(i64, &str)> {
    if !is_ordered_scale(s) {
        return None;
    }
    let is_held_sentinel = s
        .not_offered
        .iter()
        .any(|n| n.value == v && n.held && !s.empty_sentinel_values.contains(&n.value));
    if !is_held_sentinel {
        return None;
    }
    let v_pos = s.values.iter().position(|(x, _)| *x == v)?;
    let (floor_pos, (floor_v, floor_lbl)) = s
        .values
        .iter()
        .enumerate()
        .find(|(_, (x, _))| s.offerable(*x) && s.established(*x))?;
    (v_pos < floor_pos).then_some((*floor_v, floor_lbl.as_str()))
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
            if let Some(elems) = Self::describe_record_elements(s, rec) {
                return elems;
            }
            if rec.count > 1 || rec.get(None).is_none() {
                return rec.display_value();
            }
        }
        Self::describe(s, rec.get(s.index))
    }

    /// Photographer-facing formatting for settings declaring `number_format` (`directional`, `mm_ss`, `f_number`,
    /// `hex_byte`) when no discrete value label exists (`s.label_for(v)` is `None`).
    pub(crate) fn photographer_number(s: &Setting, v: i64) -> Option<String> {
        let nf = s.number_format.as_ref()?;
        match nf.kind.as_str() {
            "directional" => {
                if v == 0 {
                    return Some(nf.zero.as_deref().filter(|z| !z.is_empty()).unwrap_or("0").to_string());
                }
                let dir = if v < 0 {
                    nf.negative.as_deref().unwrap_or("")
                } else {
                    nf.positive.as_deref().unwrap_or("")
                };
                let mag = v.unsigned_abs();
                if let Some(div) = nf.divide.filter(|&d| d > 1) {
                    let div_u = div as u64;
                    let whole = mag / div_u;
                    let rem = mag % div_u;
                    if rem == 0 {
                        Some(format!("{dir}{whole}"))
                    } else {
                        let frac = format!("{rem:03}").trim_end_matches('0').to_string();
                        Some(format!("{dir}{whole}.{frac}"))
                    }
                } else {
                    Some(format!("{dir}{mag}"))
                }
            }
            "mm_ss" => {
                if v >= 60 {
                    Some(format!("{} ({v} sec)", super::camera_panels::format_mm_ss(v)))
                } else if v >= 0 {
                    Some(format!("{v} sec"))
                } else {
                    None
                }
            }
            "f_number" => {
                if v <= 0 {
                    None
                } else {
                    let div = nf.divide.unwrap_or(100).max(1) as f64;
                    let dec = nf.decimals.unwrap_or(1) as usize;
                    Some(format!("F{:.*}", dec, v as f64 / div))
                }
            }
            "hex_byte" => Some(format!("{:02X}", v & 0xFF)),
            _ => None,
        }
    }

    /// A value in words: its label; photographer-formatted WB fine-tune/interval durations; for a setting with a range,
    /// the number and its unit; for a setting with named values, a number none of them names, marked "(no name yet)"
    /// (`unnamed_why` says why); for a setting with neither (a plain number the definition has no names for), the number.
    pub(crate) fn describe(s: &Setting, v: Option<i64>) -> String {
        match v {
            None => "—".into(),
            Some(v) => {
                if let Some((_, floor_lbl)) = clamped_scale_floor(s, v) {
                    return floor_lbl.to_string();
                }
                if let Some(l) = s.label_for(v) {
                    if l == v.to_string() {
                        if let Some(fmt) = Self::photographer_number(s, v) {
                            return fmt;
                        }
                    }
                    return l.to_string();
                }
                if let Some(fmt) = Self::photographer_number(s, v) {
                    return fmt;
                }
                if s.range.is_some() {
                    s.shown_value(v)
                } else if s.values.is_empty() && s.unit.is_empty() {
                    v.to_string()
                } else if s.values.is_empty() {
                    s.shown_value(v)
                } else {
                    format!("{v} (no name yet)")
                }
            }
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
        let info_id = egui::Id::unique(("copy_info", s.key.as_str(), self.target));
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
                .corner_radius(2.0)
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

    /// A one-line editor for a setting in the set `target`, as the My Menu page edits the live
    /// settings whatever set is being edited.
    pub(crate) fn compact_editor_in(&self, ui: &mut egui::Ui, target: usize, s: &Setting, editable: bool, actions: &mut Vec<Action>) {
        self.compact_editor_width(ui, target, s, editable, 220.0, actions);
    }

    fn compact_editor_width(&self, ui: &mut egui::Ui, target: usize, s: &Setting, editable: bool, combo_width: f32, actions: &mut Vec<Action>) {
        self.compact_editor_nav(ui, target, s, CompactNavOpts { editable, combo_width, key_activate: false, key_val_step: 0 }, actions);
    }

    pub(crate) fn compact_editor_nav(
        &self,
        ui: &mut egui::Ui,
        target: usize,
        s: &Setting,
        opts: CompactNavOpts,
        actions: &mut Vec<Action>,
    ) {
        let CompactNavOpts { editable, combo_width, key_activate, key_val_step } = opts;
        let Some(doc) = &self.doc else { ui.label(""); return };
        let kept = kept_in(s, target);
        if !kept {
            ui.horizontal(|ui| {
                ui.add_enabled_ui(false, |ui| {
                    ui.label("—");
                })
            })
            .inner
            .response
            .on_hover_text(crate::main_page::LIVE_ONLY_MEMORY_HOVER)
            .on_disabled_hover_text(crate::main_page::LIVE_ONLY_MEMORY_HOVER);
            return;
        }
        let locked = self.locked_why(s, target);
        let note = self.copy_note(s, target);
        if let Some(rule) = &s.text {
            let rec = doc.edited.sections.get(target).and_then(|sec| sec.get(s.id));
            let cur_text = rec.and_then(|r| r.text()).unwrap_or_default();
            let can_edit_text = editable && rec.is_some() && self.shape_ok_in(s, target) && locked.is_none();
            let id = egui::Id::unique(("compact_text", s.key.as_str(), target, doc.opened, cur_text.as_str()));
            let mut buf = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| cur_text.clone());
            let r = ui.horizontal(|ui| {
                ui.add_enabled_ui(can_edit_text, |ui| {
                    let resp = named(
                        ui.add(egui::TextEdit::singleline(&mut buf).desired_width(combo_width).char_limit(rule.max_len)),
                        &s.name,
                    );
                    if can_edit_text && key_activate {
                        resp.request_focus();
                    }
                    if rule.uppercase {
                        buf = buf.to_uppercase();
                    }
                    let enter_pressed = resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    match rule.check(&buf) {
                        Ok(()) if buf != cur_text => {
                            if resp.lost_focus() || enter_pressed {
                                actions.push(Action::SetText(target, s.id, buf.clone()));
                                if enter_pressed {
                                    ui.memory_mut(|m| m.surrender_focus(resp.id));
                                }
                            } else {
                                ui.label(RichText::new("Enter to apply").small().color(tone::weak(ui.visuals())));
                            }
                        }
                        Ok(()) => {
                            if enter_pressed {
                                ui.memory_mut(|m| m.surrender_focus(resp.id));
                            }
                        }
                        Err(e) => {
                            ui.label(RichText::new(e).small().color(tone::bad(ui.visuals())));
                        }
                    }
                })
            }).inner;
            ui.data_mut(|d| d.insert_temp(id, buf));
            let resp = match &locked {
                Some((why, _)) => r.response.on_disabled_hover_text(why),
                None => r.response,
            };
            if let Some((note, _)) = &note {
                resp.on_hover_text(note);
            }
            return;
        }
        let cur = doc.value(target, s.slot());
        // a setting no menu writes is view only outside Expert mode (`locked_why`): why, on hover; and one the camera
        // keeps in more than one record says what changing it changes (`copy_note`), on hover too
        let can_edit = editable && self.effective_scalar_in(s, target) && cur.is_some() && self.shape_ok_in(s, target) && locked.is_none();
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
                } else if self.effective_scalar_in(s, target) && s.values.len() >= 2 {
                    let offered = self.offered_values(s, target);
                    let eff_cur = cur.and_then(|v| clamped_scale_floor(s, v).map(|(fv, _)| fv)).or(cur);
                    if can_edit && key_val_step != 0 && !offered.is_empty() {
                        let pos = eff_cur.and_then(|c| offered.iter().position(|(x, _)| *x == c)).unwrap_or(0);
                        if let Some(ni) = crate::window::keys::step_in(offered.len(), pos, key_val_step) {
                            chosen = Some(offered[ni].0);
                        }
                    }
                    let combo_id = ui.make_persistent_id(("main", s.key.as_str(), target, combo_width as u32));
                    let pop_id = combo_id.with("popup");
                    let take_kbd = ui.data_mut(|d| d.get_temp::<bool>(pop_id.with("kbd_focus")).unwrap_or(false));
                    let mut combo_chosen = eff_cur;
                    let r = egui::ComboBox::from_id_salt(("main", s.key.as_str(), target, combo_width as u32)).width(combo_width)
                        .selected_text(Self::describe(s, eff_cur))
                        .show_ui(ui, |ui| {
                            full_width_combo_menu(ui, |ui| {
                                let focus_at = combo_chosen
                                    .and_then(|c| offered.iter().position(|(v, _)| *v == c))
                                    .unwrap_or(0);
                                let mut focused_one = false;
                                for (idx, &(v, ref label)) in offered.iter().enumerate() {
                                    let grey = self.option_grey(s, v, target, self.menu_shown().as_deref());
                                    let shown = match &grey {
                                        Some(_) => format!("{label} (greyed)"),
                                        None => label.clone(),
                                    };
                                    let text = if grey.is_some() && Some(v) != combo_chosen {
                                        RichText::new(shown).color(tone::weak(ui.visuals()))
                                    } else {
                                        RichText::new(shown)
                                    };
                                    let resp = ui.selectable_value(&mut combo_chosen, Some(v), text);
                                    if take_kbd && !focused_one && idx == focus_at {
                                        resp.request_focus();
                                        resp.scroll_to_me(Some(egui::Align::Center));
                                        focused_one = true;
                                    }
                                    if let Some((why, _)) = grey {
                                        resp.on_hover_text(why);
                                    }
                                }
                                if take_kbd {
                                    ui.data_mut(|d| d.insert_temp(pop_id.with("kbd_focus"), false));
                                }
                            });
                        });
                    if combo_chosen != eff_cur {
                        chosen = combo_chosen;
                    }
                    if can_edit && key_activate {
                        let open_id = r.response.id.with("popup");
                        egui::Popup::open_id(ui.ctx(), open_id);
                        ui.data_mut(|d| d.insert_temp(open_id.with("kbd_focus"), true));
                    }
                    let r = named(r.response, &s.name);
                    if let Some(why) = self.unnamed_why(s, cur) { r.on_hover_text(why); }
                } else {
                    let shown = if !self.effective_scalar_in(s, target) && s.index.is_none() && cur.is_none() {
                        Self::describe_in_set(&doc.edited, target, s)
                    } else {
                        Self::describe_shoot_mode_setting(s, cur)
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

    /// Whether a family table cell is declared absent on this camera body outside Expert Show hidden.
    pub(crate) fn hidden_family_cell(fam: Option<&camset_editor::schema::Family>, s: &Setting) -> bool {
        let Some(f) = fam else { return false; };
        let col = f.column_title(&s.group);
        f.is_absent_cell(&col, &s.name)
    }

    pub(crate) fn pp_table(&self, ui: &mut egui::Ui, title: &str, pp: &[Setting], editable: bool, actions: &mut Vec<Action>) {
        let Some(doc) = &self.doc else { return };
        let show_noc = self.expert_hidden_settings();
        let fam = self.family_of(pp);
        let visible_pp: Vec<&Setting> = pp.iter()
            .filter(|s| show_noc || (!s.not_on_camera() && !Self::hidden_family_cell(fam, s)))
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
                ui.label(RichText::new(format!("{}Only combinations available on the camera are listed.", self.family_note(pp))).small().color(tone::weak(ui.visuals())));
                egui::ScrollArea::horizontal().id_salt((title, "scroll")).show(ui, |ui| {
                    // a table with drag-resizable columns: a dragged width is kept for the session (egui_extras'
                    // own ui.data temp storage), per family table and set
                    let row_h = table_control_row_height(ui);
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
                                                                if let Some(g) = paint_range_gauge(ui, ("pp_g", &s.key, i, self.target), RangeGaugeSpec { cur_val: chosen.unwrap_or(v), lo, hi, step, bipolar, width: 96.0, editable: can_edit, edited: changed }) {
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
                                                                full_width_combo_menu(ui, |ui| {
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
                                                            });
                                                        named(r.response, &spoken);
                                                    }
                                                });
                                                let r = cell.response.rect;
                                                let radius = egui::CornerRadius::same(2);
                                                if changed {
                                                    ui.painter().rect_stroke(r, radius, egui::Stroke::new(1.5_f32, tone::edit(ui.visuals())), egui::StrokeKind::Inside);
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

    /// Sticky Photographer guide display mode (Brief / Detailed / Off) updated from inspector tabs, View menu, or Settings.
    pub(crate) fn set_ai_help_mode(&mut self, mode: AiHelpMode) {
        let slug = match mode {
            AiHelpMode::Brief => String::new(),
            AiHelpMode::Detailed => "detailed".into(),
            AiHelpMode::Off => "off".into(),
        };
        if self.prefs.ai_help_mode != slug {
            self.prefs.ai_help_mode = slug;
            self.caches.rows_cache.borrow_mut().clear();
            self.prefs.save();
        }
    }

    /// Hover help formatted with Design 1 separation: local camera help first (always), then deduplicated AI guide respecting `ai_help_mode`.
    pub(crate) fn setting_hover_help(&self, s: &Setting) -> String {
        let mut parts: Vec<String> = Vec::new();
        let cam = s.camera_help();
        if let Some(cam_txt) = cam {
            parts.push(cam_txt.to_string());
        }
        let mode = self.prefs.clean_ai_help_mode();
        if mode != AiHelpMode::Off && s.has_ai_help() {
            let mut ai: Vec<String> = Vec::new();
            if !s.affects.is_empty() {
                ai.push(format!("Affects: {}", s.affects));
            }
            if cam.is_some() {
                if mode == AiHelpMode::Detailed && !s.guide.is_empty() {
                    ai.push(s.guide.clone());
                }
            } else {
                let brief = s.ai_brief();
                if !brief.is_empty() {
                    ai.push(brief.to_string());
                } else if !s.guide.is_empty() {
                    ai.push(s.guide.clone());
                }
                if mode == AiHelpMode::Detailed && !s.guide.is_empty() && !brief.is_empty() {
                    ai.push(s.guide.clone());
                }
            }
            if !ai.is_empty() {
                parts.push(format!("Photographer guide (AI)\n{}", ai.join("\n")));
            }
        }
        if let Some(role) = self.image_quality_role_note(s) {
            parts.push(role);
        }
        parts.join("\n\n")
    }

    /// Single compact inline metadata chip row (`Affects`, shooting modes, `grey_in`, memory storage, plus optional extra tags).
    fn detail_meta_chips_ui(&self, ui: &mut egui::Ui, s: &Setting, extra: impl FnOnce(&mut egui::Ui)) {
        let mode = self.prefs.clean_ai_help_mode();
        let modes_chip = s.modes_label.as_deref().unwrap_or(s.modes.as_str());
        let show_modes = !modes_chip.is_empty() && !modes_chip.eq_ignore_ascii_case(s.affects.trim());
        let grey_w = self.grey_in_words(s);
        let dial = self.schema.camera.dial();
        let mem_chip = if s.in_sets {
            let lbl = if dial.is_empty() {
                "In memories".to_string()
            } else if dial.len() == 1 {
                format!("Memory {}", dial[0])
            } else {
                format!("Memories {}–{}", dial[0], dial[dial.len() - 1])
            };
            Some((lbl, self.memories_hover()))
        } else if s.area == "global" {
            Some(("Live only".to_string(), "The memories don't keep it".to_string()))
        } else {
            None
        };
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if mode != AiHelpMode::Off && !s.affects.is_empty() {
                Self::affects_chip_ui(ui, &s.affects);
            }
            if show_modes {
                ui.label(RichText::new(modes_chip).small().color(tone::note(ui.visuals())))
                    .on_hover_text(self.modes_hover());
            }
            if let Some(words) = grey_w {
                ui.label(RichText::new(words).small().color(tone::note(ui.visuals())));
            }
            if let Some((lbl, tip)) = mem_chip {
                ui.label(RichText::new(lbl).small().color(tone::weak(ui.visuals())))
                    .on_hover_text(tip);
            }
            extra(ui);
        });
    }

    /// Unified compact setting header: Row 1 (breadcrumb or child title + `▾ Guide: Brief | Detailed | Off`),
    /// Row 2 (heading when non-compact + single inline metadata chip strip), Row 3 (deduplicated camera/AI guide).
    #[allow(clippy::too_many_arguments)]
    fn detail_heading_inner_ui(
        &self,
        ui: &mut egui::Ui,
        tab: &str,
        group: &str,
        s: &Setting,
        compact_help: bool,
        compact_header: bool,
        extra_chips: impl FnOnce(&mut egui::Ui),
    ) -> Option<AiHelpMode> {
        let title_str = self.def_of(s).display_title();
        let clicked_mode = if compact_header {
            self.detail_header_top_row_ui(ui, &title_str, ui.visuals().strong_text_color(), true)
        } else {
            let crumb = format!("{tab} > {group}");
            self.detail_header_top_row_ui(ui, &crumb, tab_ink(ui.visuals(), &self.schema.camera, tab), false)
        };
        if !compact_header {
            ui.heading(title_str);
        }
        if let Some(role) = self.image_quality_role_note(s) {
            ui.label(RichText::new(role).small().color(tone::note(ui.visuals())));
        }
        self.detail_meta_chips_ui(ui, s, extra_chips);
        let cam_help = s.camera_help();
        let brief = s.ai_brief();
        let guide = s.guide.as_str();
        if cam_help.is_some() || s.has_ai_help() {
            ui.add_space(2.0);
            let brief_hover = self.help_hover(false, "");
            let (lead, det) = if !brief.is_empty() { (brief, guide) } else { (guide, "") };
            self.photographer_guide_body_ui(ui, cam_help, lead, det, compact_help, Some(&brief_hover));
        }
        // the note is the mapping team's words: Expert mode only
        if self.expert_tech_details() && !s.note.is_empty() {
            ui.label(RichText::new(&s.note).small().color(tone::weak(ui.visuals())));
        }
        clicked_mode
    }

    /// Foreign-model / view-only / locked notices and copy badge shared by standard and hybrid detail panels.
    fn detail_access_notices_ui(
        &self,
        ui: &mut egui::Ui,
        linked: &[Setting],
        ctx: DetailAccessCtx<'_>,
        actions: &mut Vec<Action>,
    ) {
        let DetailAccessCtx { editable, foreign, locked, space_after_locked } = ctx;
        if let Some(model) = foreign {
            ui.label(RichText::new(self.foreign_words(model)).color(tone::bad(ui.visuals())));
        } else if !editable {
            ui.add(egui::Label::new(RichText::new(self.view_only_why(false)).color(tone::bad(ui.visuals()))).wrap());
        }
        // a setting no menu of the camera writes: view only outside Expert mode, and why (`locked_why`)
        let in_custom = self.detail_nav.detail_sub_kind.get() == DetailSubKind::CustomPanel;
        if let Some((why, hover)) = locked {
            ui.add(egui::Label::new(RichText::new(why).small().color(tone::note(ui.visuals()))).wrap()).on_hover_text(hover);
            if self.doc.as_ref().is_some_and(|d| self.offers_edit_draft(d))
                && linked.iter().any(|l| self.is_draft_unlockable(l, self.target))
            {
                let btn = ui.small_button("Edit draft anyway…")
                    .on_hover_text("Unlock draft definition settings in this file for editing outside Expert mode");
                crate::window::widgets::record_detail_custom_widget(ui, in_custom, &btn);
                if btn.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_custom, btn.id) {
                    self.open_draft_unlock.set(true);
                }
            } else if editable
                && foreign.is_none()
                && linked.iter().any(|l| self.is_unproved_unlockable(l, self.target))
            {
                let btn = ui.small_button("Unlock unverified settings")
                    .on_hover_text("Allow editing settings not yet verified on a camera body (Save and Write to camera still flag unchecked values)");
                crate::window::widgets::record_detail_custom_widget(ui, in_custom, &btn);
                if btn.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_custom, btn.id) {
                    self.unlock_unproved_req.set(true);
                }
            }
            if space_after_locked {
                ui.add_space(4.0);
            }
        }
        // a value the camera keeps in more than one record: compact badge + inline switch, full note on hover / ⓘ
        self.copy_badge_ui(ui, linked, editable, actions);
    }

    fn activate_button_ui(&self, ui: &mut egui::Ui, target: ActivateTarget<'_>, framed: bool, actions: &mut Vec<Action>) {
        let ActivateTarget { sec, slot, unlock, name, label } = target;
        let btn_lbl = format!("Activate (set {name} to {label})");
        let btn = if framed { egui::Button::new(btn_lbl) } else { egui::Button::new(btn_lbl).small() };
        let lock_why = self.activate_blocked_why(sec, slot, unlock);
        let in_custom = self.detail_nav.detail_sub_kind.get() == DetailSubKind::CustomPanel;
        let resp = ui.add_enabled(lock_why.is_none(), btn);
        let resp = if let Some(why) = lock_why { resp.on_disabled_hover_text(why) } else { resp };
        crate::window::widgets::record_detail_custom_widget(ui, in_custom, &resp);
        if resp.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_custom, resp.id) {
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
                        self.activate_button_ui(ui, ActivateTarget { sec, slot, unlock, name: &r.name, label: &r.unlock_label }, framed, actions);
                    }
                }
            };
            if framed {
                egui::Frame::new().fill(tone::boxed(ui.visuals())).inner_margin(8.0).corner_radius(2.0).show(ui, |ui| draw(ui, actions));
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
                        self.activate_button_ui(ui, ActivateTarget { sec: *sec, slot: *slot, unlock: *unlock, name, label }, framed, actions);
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
                egui::Frame::new().fill(tone::boxed(ui.visuals())).inner_margin(8.0).corner_radius(2.0).show(ui, |ui| draw(ui, actions));
                ui.add_space(8.0);
            } else {
                draw(ui, actions);
            }
        }
    }

    /// Expert record metadata, Show-in-record-map trigger, acceptance / video-system cautions, and raw value/bytes.
    fn detail_expert_footer_ui(
        &self,
        ui: &mut egui::Ui,
        doc: &Doc,
        linked: &[Setting],
        state: FooterState,
        actions: &mut Vec<Action>,
    ) {
        let FooterState { cur, changed, mention_linked } = state;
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
        Self::is_categorized_picker(s, shown_vals.len()) && self.option_categories_for(s, &shown_vals).len() >= 2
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


mod inspector;
mod controls;
pub(crate) use controls::*;
mod grey;
#[cfg(test)]
mod tests;

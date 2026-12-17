//! Wave 3 camera-parity panels and detail-pane visual controls across Desktop (`egui`):
//! - `Time Code Preset` (`HH:MM:SS:FF`) & `User Bit Preset` (`XX XX XX XX` hex bytes)
//! - `Interval Shoot Func.` & `BULB Timer Settings` (`MM:SS` timers + computed shooting span)
//! - `Reg. Flash Shooting Set` (`Shutter Speed Range` + `ISO` compact 2-item editor)
//! - `Zebra Level > Custom 1/2` (`0..109+` IRE band card + Std+Range / Lower Limit toggle)
//! - `File/Folder Settings` & `File Settings` (live card folder/filename preview)
//! - `Touch Pad Settings > Operation Area` (9-zone `4:3` LCD overlay picker)
//! - 2-axis `Exposure Bracketing` (`EV Step × Shots`) matrix
//! - `640×480` 2D AF Frame & Custom Box viewfinder canvas
//!
//! All detection relies strictly on definition setting labels, row paths, option values, and
//! `Setting::frame` metadata (decision 20).

use crate::*;

const INDENT: f32 = 14.0;

fn heading_span(lines: &[Line], start_li: usize) -> Option<usize> {
    let Line::Heading { depth: head_depth, .. } = lines.get(start_li)? else {
        return None;
    };
    let mut end_li = start_li + 1;
    while end_li < lines.len() {
        match &lines[end_li] {
            Line::More | Line::Mode(_) => break,
            Line::Heading { depth, .. }
            | Line::Row { depth, .. }
            | Line::Screen { depth, .. }
            | Line::NoRecord { depth, .. }
                if *depth <= *head_depth =>
            {
                break;
            }
            _ => end_li += 1,
        }
    }
    Some(end_li)
}

fn is_off_label(lbl: &str) -> bool {
    let low = lbl.trim().to_ascii_lowercase();
    low == "off" || low == "not ticked" || low == "iso off" || low == "invalid" || low == "disable"
}

fn is_on_label(lbl: &str) -> bool {
    let low = lbl.trim().to_ascii_lowercase();
    low == "on" || low == "ticked" || low == "iso on" || low == "valid" || low == "enable"
}

fn toggle_on_off_pair(s: &Setting) -> Option<(i64, i64)> {
    if s.values.len() != 2 {
        return None;
    }
    let (v0, l0) = (s.values[0].0, s.values[0].1.as_str());
    let (v1, l1) = (s.values[1].0, s.values[1].1.as_str());
    if is_on_label(l0) && is_off_label(l1) {
        Some((v0, v1))
    } else if is_on_label(l1) && is_off_label(l0) {
        Some((v1, v0))
    } else {
        None
    }
}

fn draw_dashed_rect(painter: &egui::Painter, rect: egui::Rect, stroke: egui::Stroke) {
    let seg = 4.0_f32;
    let gap = 3.0_f32;
    let mut x = rect.left();
    while x < rect.right() {
        let nx = (x + seg).min(rect.right());
        painter.line_segment([egui::pos2(x, rect.top()), egui::pos2(nx, rect.top())], stroke);
        painter.line_segment([egui::pos2(x, rect.bottom()), egui::pos2(nx, rect.bottom())], stroke);
        x += seg + gap;
    }
    let mut y = rect.top();
    while y < rect.bottom() {
        let ny = (y + seg).min(rect.bottom());
        painter.line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.left(), ny)], stroke);
        painter.line_segment([egui::pos2(rect.right(), y), egui::pos2(rect.right(), ny)], stroke);
        y += seg + gap;
    }
}

// ---------------------------------------------------------------------------
// 1. Time Code Preset (HH:MM:SS:FF) & User Bit Preset (XX XX XX XX hex)
// ---------------------------------------------------------------------------

pub(crate) struct TimeCodeUserBitBlock {
    pub(crate) is_user_bit: bool,
    pub(crate) slots: [usize; 4],
    pub(crate) tc_format_idx: Option<usize>,
    pub(crate) expert_rows: Vec<usize>,
    pub(crate) extra_lines: Vec<usize>,
}

pub(crate) fn time_code_user_bit_block(
    lines: &[Line],
    rows: &[Vec<Setting>],
    start_li: usize,
) -> Option<(usize, TimeCodeUserBitBlock)> {
    let Line::Heading { label, depth, .. } = lines.get(start_li)? else {
        return None;
    };
    if *depth != 0 || (label != "Time Code Preset" && label != "User Bit Preset") {
        return None;
    }
    let is_user_bit = label == "User Bit Preset";
    let end_li = heading_span(lines, start_li)?;
    let mut part_idxs: Vec<usize> = Vec::new();
    let mut expert_rows: Vec<usize> = Vec::new();
    let mut extra_lines: Vec<usize> = Vec::new();

    for (li, line) in lines.iter().enumerate().take(end_li).skip(start_li + 1) {
        match line {
            Line::Row { index, .. } => {
                let s = &rows[*index][0];
                if App::expert_only(s) {
                    expert_rows.push(*index);
                } else {
                    part_idxs.push(*index);
                }
            }
            Line::Heading { .. } => {}
            _ => extra_lines.push(li),
        }
    }
    if part_idxs.len() != 4 {
        return None;
    }

    let ordered = if is_user_bit {
        let mut by_byte = [None; 4];
        for &ri in &part_idxs {
            let low = rows[ri][0].name.to_ascii_lowercase();
            let slot = if low.ends_with("byte 1") {
                Some(0)
            } else if low.ends_with("byte 2") {
                Some(1)
            } else if low.ends_with("byte 3") {
                Some(2)
            } else if low.ends_with("byte 4") {
                Some(3)
            } else {
                None
            };
            if let Some(pos) = slot.filter(|&p| by_byte[p].is_none()) {
                by_byte[pos] = Some(ri);
            }
        }
        if by_byte.iter().all(Option::is_some) {
            [by_byte[0]?, by_byte[1]?, by_byte[2]?, by_byte[3]?]
        } else {
            part_idxs.sort_by_key(|&ri| rows[ri][0].id);
            [part_idxs[0], part_idxs[1], part_idxs[2], part_idxs[3]]
        }
    } else {
        let mut by_hmsf = [None; 4];
        for &ri in &part_idxs {
            let low = rows[ri][0].name.to_ascii_lowercase();
            let slot = if low.contains("hour") {
                Some(0)
            } else if low.contains("minute") {
                Some(1)
            } else if low.contains("second") {
                Some(2)
            } else if low.contains("frame") {
                Some(3)
            } else {
                None
            };
            if let Some(pos) = slot.filter(|&p| by_hmsf[p].is_none()) {
                by_hmsf[pos] = Some(ri);
            }
        }
        if by_hmsf.iter().all(Option::is_some) {
            [by_hmsf[0]?, by_hmsf[1]?, by_hmsf[2]?, by_hmsf[3]?]
        } else {
            part_idxs.sort_by_key(|&ri| rows[ri][0].id);
            [part_idxs[0], part_idxs[1], part_idxs[2], part_idxs[3]]
        }
    };

    let tc_format_idx = if is_user_bit {
        None
    } else {
        rows.iter().position(|r| {
            !App::expert_only(&r[0])
                && r[0].row.as_slice() == ["Time Code Format"]
                && r[0].values.iter().any(|(_, l)| l.eq_ignore_ascii_case("DF"))
        })
    };

    Some((
        end_li,
        TimeCodeUserBitBlock {
            is_user_bit,
            slots: ordered,
            tc_format_idx,
            expert_rows,
            extra_lines,
        },
    ))
}

impl TimeCodeUserBitBlock {
    pub(crate) fn formatted(&self, app: &App, active_rows: &[Vec<Setting>]) -> (String, bool) {
        let vals: Vec<i64> = self.slots.iter().map(|&ri| {
            let s = &active_rows[ri][0];
            app.doc.as_ref().and_then(|d| d.value(app.target, s.slot())).unwrap_or(0)
        }).collect();
        let active = vals.iter().any(|&v| v != 0);
        if self.is_user_bit {
            (format!("{:02X} {:02X} {:02X} {:02X}", vals[0] & 0xFF, vals[1] & 0xFF, vals[2] & 0xFF, vals[3] & 0xFF), active)
        } else {
            let is_df = self.tc_format_idx.is_some_and(|fi| {
                let fs = &active_rows[fi][0];
                app.doc.as_ref()
                    .and_then(|d| d.value(app.target, fs.slot()))
                    .and_then(|v| fs.label_for(v))
                    .is_some_and(|l| l.eq_ignore_ascii_case("DF"))
            });
            let sep = if is_df { ';' } else { ':' };
            (format!("{:02}:{:02}:{:02}{sep}{:02}", vals[0], vals[1], vals[2], vals[3]), active)
        }
    }

    pub(crate) fn collapsed_summary(&self, app: &App, active_rows: &[Vec<Setting>]) -> Option<(String, bool)> {
        Some(self.formatted(app, active_rows))
    }
}

impl App {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn menu_time_code_user_bit_ui(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        depth: usize,
        path: &[String],
        at: &[i64],
        block: &TimeCodeUserBitBlock,
        lines: &[Line],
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
        let sum = block.collapsed_summary(self, active_rows);
        let sum_ref = sum.as_ref().map(|(t, a)| (t.as_str(), *a));
        if !self.menu_collapsible_heading_with_summary_ui(ui, label, sum_ref, depth, path, at, tab, gname, moved, fold) {
            return;
        }
        let (formatted, any_nonzero) = block.formatted(self, active_rows);
        let all_editable = editable && !foreign && block.slots.iter().all(|&ri| {
            let s = &active_rows[ri][0];
            let has_cur = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot())).is_some();
            has_cur && self.shape_ok(s) && self.locked_why(s, self.target).is_none() && self.edit_range(s).is_some()
        });
        let indent = INDENT * (depth + 1) as f32;
        let v = ui.visuals().clone();
        let any_edited = block.slots.iter().any(|&ri| active_rows[ri].iter().any(|l| self.changed(l)));

        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 2, bottom: 4 })
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    egui::Frame::new()
                        .fill(tone::boxed(&v))
                        .stroke(v.widgets.noninteractive.bg_stroke)
                        .corner_radius(4.0)
                        .inner_margin(egui::Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            let rt = RichText::new(formatted.as_str()).monospace().strong();
                            let rt = if any_edited { rt.color(tone::edit(&v)) } else { rt.color(v.strong_text_color()) };
                            ui.label(rt);
                        });
                    if any_nonzero && all_editable && ui.small_button("Reset").on_hover_text("Set all 4 fields to 00").clicked() {
                        for &ri in &block.slots {
                            let s = &active_rows[ri][0];
                            actions.push(Action::Set(self.target, s.slot(), 0));
                        }
                    }
                    if block.is_user_bit && !all_editable && editable {
                        ui.label(RichText::new("Hex bytes (view only until range proved)").small().color(tone::weak(&v)));
                    }
                });
                ui.add_space(4.0);
                let headers = if block.is_user_bit { ["B1", "B2", "B3", "B4"] } else { ["HH", "MM", "SS", "FF"] };
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for (idx, &ri) in block.slots.iter().enumerate() {
                        let s = &active_rows[ri][0];
                        let cur = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
                        let edited = active_rows[ri].iter().any(|l| self.changed(l));
                        let sel = current == Some(ri);
                        let can = editable && !foreign && cur.is_some() && self.shape_ok(s) && self.locked_why(s, self.target).is_none();
                        let range = if can { self.edit_range(s) } else { None };

                        egui::Frame::new()
                            .fill(tone::boxed(&v))
                            .stroke(if sel { v.selection.stroke } else { v.widgets.noninteractive.bg_stroke })
                            .corner_radius(3.0)
                            .inner_margin(egui::Margin::symmetric(5, 3))
                            .show(ui, |ui| {
                                ui.vertical(|ui| {
                                    let hdr_txt = if edited { format!("{EDIT_MARK} {}", headers[idx]) } else { headers[idx].to_string() };
                                    let mut hdr_rt = RichText::new(hdr_txt).small();
                                    if edited {
                                        hdr_rt = hdr_rt.color(tone::edit(&v)).strong();
                                    } else {
                                        hdr_rt = hdr_rt.color(tone::weak(&v));
                                    }
                                    let lr = ui.selectable_label(sel, hdr_rt).on_hover_text(&s.name);
                                    if lr.clicked() {
                                        *pick_item = Some((s.name.clone(), s.key.clone()));
                                        self.focus = Focus::Items;
                                    }
                                    if sel && moved {
                                        lr.scroll_to_me(None);
                                    }
                                    let val = cur.unwrap_or(0);
                                    if let Some((lo, hi)) = range {
                                        let step = s.step.unwrap_or(1).max(1);
                                        if block.is_user_bit {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 2.0;
                                                if ui.add_enabled(val - step >= lo, egui::Button::new("−").small()).clicked() {
                                                    actions.push(Action::Set(self.target, s.slot(), val - step));
                                                    *pick_item = Some((s.name.clone(), s.key.clone()));
                                                }
                                                let opened = self.doc.as_ref().map_or(0, |d| d.opened);
                                                let buf_id = egui::Id::new(("ub_hex", &s.key, self.target, opened, val));
                                                let mut hex_buf = ui.ctx().data_mut(|d| d.get_temp::<String>(buf_id))
                                                    .unwrap_or_else(|| format!("{:02X}", val & 0xFF));
                                                let te = ui.add(
                                                    egui::TextEdit::singleline(&mut hex_buf)
                                                        .desired_width(26.0)
                                                        .char_limit(2)
                                                        .font(egui::TextStyle::Monospace),
                                                );
                                                hex_buf = hex_buf.to_ascii_uppercase();
                                                if te.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                                    if let Ok(parsed) = i64::from_str_radix(hex_buf.trim(), 16) {
                                                        let clamped = parsed.clamp(lo, hi);
                                                        if Some(clamped) != cur {
                                                            actions.push(Action::Set(self.target, s.slot(), clamped));
                                                            *pick_item = Some((s.name.clone(), s.key.clone()));
                                                        }
                                                    } else {
                                                        hex_buf = format!("{:02X}", val & 0xFF);
                                                    }
                                                }
                                                ui.ctx().data_mut(|d| d.insert_temp(buf_id, hex_buf));
                                                if ui.add_enabled(val + step <= hi, egui::Button::new("+").small()).clicked() {
                                                    actions.push(Action::Set(self.target, s.slot(), val + step));
                                                    *pick_item = Some((s.name.clone(), s.key.clone()));
                                                }
                                            });
                                        } else {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 2.0;
                                                let mut next_v = val;
                                                if ui.add_enabled(val - step >= lo, egui::Button::new("−").small()).clicked() {
                                                    next_v = (val - step).clamp(lo, hi);
                                                }
                                                let dv = egui::DragValue::new(&mut next_v)
                                                    .range(lo..=hi)
                                                    .speed(0.2)
                                                    .custom_formatter(|n, _| format!("{:02}", n.round() as i64));
                                                ui.add(dv);
                                                if ui.add_enabled(val + step <= hi, egui::Button::new("+").small()).clicked() {
                                                    next_v = (val + step).clamp(lo, hi);
                                                }
                                                if Some(next_v) != cur {
                                                    actions.push(Action::Set(self.target, s.slot(), next_v));
                                                    *pick_item = Some((s.name.clone(), s.key.clone()));
                                                }
                                            });
                                        }
                                    } else {
                                        let disp = if block.is_user_bit {
                                            format!("{:02X}", val & 0xFF)
                                        } else {
                                            format!("{:02}", val)
                                        };
                                        ui.label(RichText::new(disp).monospace().strong().color(tone::weak(&v)));
                                    }
                                });
                            });
                    }
                });
                if self.expert_hidden_settings() && !block.expert_rows.is_empty() {
                    ui.add_space(4.0);
                    for &ri in &block.expert_rows {
                        let s = &active_rows[ri][0];
                        ui.label(RichText::new(&s.name).small().weak());
                    }
                }
                for &li in &block.extra_lines {
                    if let Line::Row { index, .. } = lines[li] {
                        let s = &active_rows[index][0];
                        ui.label(RichText::new(&s.name).small());
                    }
                }
            });
    }
}

// ---------------------------------------------------------------------------
// 2. Interval Shoot Func. & BULB Timer Settings (MM:SS + span calculator)
// ---------------------------------------------------------------------------

pub(crate) fn format_mm_ss(total_sec: i64) -> String {
    let clamped = total_sec.max(0);
    format!("{:02}:{:02}", clamped / 60, clamped % 60)
}

pub(crate) fn format_camera_shooting_time(total_sec: i64) -> String {
    let s = total_sec.max(0);
    let h = s / 3600;
    let m = (s % 3600) / 60;
    let rem = s % 60;
    format!("{h}h {m:02}min {rem:02}sec")
}

pub(crate) fn interval_duration_summary(
    start_sec: Option<i64>,
    interval_sec: Option<i64>,
    shots: Option<i64>,
) -> Option<String> {
    let iv = interval_sec?;
    let n = shots?;
    if iv < 1 || n < 1 {
        return None;
    }
    let span = (n - 1).saturating_mul(iv);
    let time_str = format_camera_shooting_time(span);
    let start_tail = match start_sec {
        Some(st) if st > 0 => format!(", + {} start", format_mm_ss(st)),
        _ => String::new(),
    };
    Some(format!(
        "Shooting Time: {time_str}  ({n} shots × {}{start_tail})",
        format_mm_ss(iv)
    ))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum IntervalFieldKind {
    Toggle,
    StartTime,
    Interval,
    Shots,
    ExposureTime,
    Other,
}

pub(crate) struct IntervalBulbBlock {
    pub(crate) is_bulb: bool,
    pub(crate) rows: Vec<(usize, IntervalFieldKind)>,
    pub(crate) expert_rows: Vec<usize>,
    pub(crate) extra_lines: Vec<usize>,
}

pub(crate) fn interval_bulb_block(
    lines: &[Line],
    rows: &[Vec<Setting>],
    start_li: usize,
) -> Option<(usize, IntervalBulbBlock)> {
    let Line::Heading { label, depth, .. } = lines.get(start_li)? else {
        return None;
    };
    if *depth != 0 || (label != "Interval Shoot Func." && label != "BULB Timer Settings") {
        return None;
    }
    let is_bulb = label == "BULB Timer Settings";
    let end_li = heading_span(lines, start_li)?;
    let mut item_rows: Vec<(usize, IntervalFieldKind)> = Vec::new();
    let mut expert_rows: Vec<usize> = Vec::new();
    let mut extra_lines: Vec<usize> = Vec::new();

    for (li, line) in lines.iter().enumerate().take(end_li).skip(start_li + 1) {
        match line {
            Line::Row { index, .. } => {
                let s = &rows[*index][0];
                if App::expert_only(s) {
                    expert_rows.push(*index);
                    continue;
                }
                let leaf = s.row.last().map(String::as_str).unwrap_or("");
                let low = s.name.to_ascii_lowercase();
                let kind = if leaf == "Interval Shooting" || leaf == "BULB Timer" || toggle_on_off_pair(s).is_some() && (low.contains("interval") && low.contains("mode") || low == "interval shooting" || low.contains("bulb timer")) {
                    IntervalFieldKind::Toggle
                } else if (leaf == "Shooting Start Time" || low.contains("start time")) && s.range.is_some() {
                    IntervalFieldKind::StartTime
                } else if (leaf == "Shooting Interval" || low.contains("shooting interval")) && s.range.is_some() {
                    IntervalFieldKind::Interval
                } else if (leaf == "Number of Shots" || low.contains("number of shots")) && s.range.is_some() {
                    IntervalFieldKind::Shots
                } else if (leaf == "Exposure Time" || low.contains("exposure time")) && s.range.is_some() {
                    IntervalFieldKind::ExposureTime
                } else {
                    IntervalFieldKind::Other
                };
                item_rows.push((*index, kind));
            }
            Line::Heading { .. } => {}
            _ => extra_lines.push(li),
        }
    }
    let has_timer = item_rows.iter().any(|(_, k)| {
        matches!(k, IntervalFieldKind::StartTime | IntervalFieldKind::Interval | IntervalFieldKind::ExposureTime)
    });
    if !has_timer {
        return None;
    }

    Some((
        end_li,
        IntervalBulbBlock {
            is_bulb,
            rows: item_rows,
            expert_rows,
            extra_lines,
        },
    ))
}

impl IntervalBulbBlock {
    fn val_of(&self, app: &App, active_rows: &[Vec<Setting>], kind: IntervalFieldKind) -> Option<i64> {
        let ri = self.rows.iter().find_map(|(i, k)| (*k == kind).then_some(*i))?;
        let s = &active_rows[ri][0];
        app.doc.as_ref().and_then(|d| d.value(app.target, s.slot()))
    }

    fn toggle_is_on(&self, app: &App, active_rows: &[Vec<Setting>]) -> Option<bool> {
        let ri = self.rows.iter().find_map(|(i, k)| (*k == IntervalFieldKind::Toggle).then_some(*i))?;
        let s = &active_rows[ri][0];
        let v = app.doc.as_ref().and_then(|d| d.value(app.target, s.slot()))?;
        let lbl = s.label_for(v)?;
        Some(!is_off_label(lbl))
    }

    pub(crate) fn collapsed_summary(&self, app: &App, active_rows: &[Vec<Setting>]) -> Option<(String, bool)> {
        let is_on = self.toggle_is_on(app, active_rows);
        if is_on == Some(false) {
            return Some(("Off".into(), false));
        }
        if self.is_bulb {
            let exp = self.val_of(app, active_rows, IntervalFieldKind::ExposureTime);
            let txt = match (is_on, exp) {
                (Some(true), Some(t)) => format!("On · {}", format_mm_ss(t)),
                (Some(true), None) => "On".into(),
                (None, Some(t)) => format_mm_ss(t),
                _ => return None,
            };
            return Some((txt, is_on.unwrap_or(false)));
        }
        let iv = self.val_of(app, active_rows, IntervalFieldKind::Interval);
        let n = self.val_of(app, active_rows, IntervalFieldKind::Shots);
        let prefix = if is_on == Some(true) { "On · " } else { "" };
        let txt = match (iv, n) {
            (Some(sec), Some(shots)) => format!("{prefix}{shots} × {}", format_mm_ss(sec)),
            _ if is_on == Some(true) => "On".into(),
            _ => return None,
        };
        Some((txt, is_on.unwrap_or(false)))
    }
}

impl App {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn menu_interval_bulb_ui(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        depth: usize,
        path: &[String],
        at: &[i64],
        block: &IntervalBulbBlock,
        lines: &[Line],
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
        let sum = block.collapsed_summary(self, active_rows);
        let sum_ref = sum.as_ref().map(|(t, a)| (t.as_str(), *a));
        if !self.menu_collapsible_heading_with_summary_ui(ui, label, sum_ref, depth, path, at, tab, gname, moved, fold) {
            return;
        }
        let master_on = block.toggle_is_on(self, active_rows).unwrap_or(true);
        let indent = INDENT * (depth + 1) as f32;
        let fold_id = menu_rows::fold_id(path, at);
        let v = ui.visuals().clone();

        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 2, bottom: 4 })
            .show(ui, |ui| {
                let row_h = ui.spacing().interact_size.y;
                egui::Grid::new(("iv_bulb_grid", tab, gname, &fold_id, self.target))
                    .striped(true)
                    .num_columns(2)
                    .spacing([14.0, 6.0])
                    .show(ui, |ui| {
                        for &(ri, fkind) in &block.rows {
                            let row = &active_rows[ri];
                            let s = &row[0];
                            let cur = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
                            let edited = row.iter().any(|l| self.changed(l));
                            let sel = current == Some(ri);
                            let short = s.row.last().map(String::as_str).unwrap_or(s.name.as_str());
                            let is_master = fkind == IntervalFieldKind::Toggle;
                            let dimmed = foreign || (!is_master && !master_on);
                            let can_edit = editable && !foreign && self.shape_ok(s) && self.locked_why(s, self.target).is_none();

                            let base_lbl = if edited { format!("{EDIT_MARK} {short}") } else { short.to_string() };
                            let mut rt = RichText::new(base_lbl).small();
                            if edited {
                                rt = rt.color(tone::edit(&v)).strong();
                            } else if dimmed {
                                rt = rt.color(tone::weak(&v));
                            }
                            let lr = ui.horizontal(|ui| {
                                ui.set_min_height(row_h);
                                ui.selectable_label(sel, rt).on_hover_text(&s.name)
                            }).inner;
                            if lr.clicked() {
                                *pick_item = Some((s.name.clone(), s.key.clone()));
                                self.focus = Focus::Items;
                            }
                            if sel && moved {
                                lr.scroll_to_me(None);
                            }

                            let is_sec = matches!(fkind, IntervalFieldKind::StartTime | IntervalFieldKind::Interval | IntervalFieldKind::ExposureTime);
                            if is_sec {
                                if let (Some((lo, hi)), Some(cur_val)) = (self.edit_range(s), cur) {
                                    ui.horizontal(|ui| {
                                        ui.set_min_height(row_h);
                                        ui.push_id(&s.key, |ui| {
                                            ui.add_enabled_ui(can_edit, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 3.0;
                                                    let mut mins = cur_val / 60;
                                                    let max_m = if hi > 60 { hi / 60 } else { 0 };
                                                    let mut secs = if max_m > 0 { cur_val % 60 } else { cur_val };
                                                    if max_m > 0 {
                                                        ui.add(egui::DragValue::new(&mut mins).range(0..=max_m).speed(0.2).suffix(" m"));
                                                        ui.label(RichText::new(":").monospace().weak());
                                                    }
                                                    let sec_max = if max_m == 0 { hi } else { 59 };
                                                    ui.add(egui::DragValue::new(&mut secs).range(0..=sec_max).speed(0.25).suffix(" s"));
                                                    let next_raw = if max_m > 0 {
                                                        mins.saturating_mul(60).saturating_add(secs)
                                                    } else {
                                                        secs
                                                    }.clamp(lo, hi);
                                                    let next_v = snap_to_step(next_raw, lo, hi, s.step.unwrap_or(1));
                                                    if max_m > 0 {
                                                        ui.label(RichText::new(format!("({})", format_mm_ss(cur_val))).small().color(tone::weak(&v)));
                                                    }
                                                    if next_v != cur_val {
                                                        actions.push(Action::Set(self.target, s.slot(), next_v));
                                                        *pick_item = Some((s.name.clone(), s.key.clone()));
                                                    }
                                                });
                                            });
                                        });
                                    });
                                } else {
                                    ui.label(RichText::new(Self::describe(s, cur)).small().color(tone::weak(&v)));
                                }
                            } else if fkind == IntervalFieldKind::Shots {
                                if let (Some((lo, hi)), Some(cur_val)) = (self.edit_range(s), cur) {
                                    ui.horizontal(|ui| {
                                        ui.set_min_height(row_h);
                                        ui.push_id(&s.key, |ui| {
                                            ui.add_enabled_ui(can_edit, |ui| {
                                                let mut v_edit = cur_val;
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 4.0;
                                                    ui.add(egui::DragValue::new(&mut v_edit).range(lo..=hi).speed(0.5));
                                                    ui.label(RichText::new("shots").small().color(tone::weak(&v)));
                                                });
                                                let next_v = snap_to_step(v_edit, lo, hi, s.step.unwrap_or(1));
                                                if next_v != cur_val {
                                                    actions.push(Action::Set(self.target, s.slot(), next_v));
                                                    *pick_item = Some((s.name.clone(), s.key.clone()));
                                                }
                                            });
                                        });
                                    });
                                } else {
                                    ui.label(RichText::new(Self::describe(s, cur)).small().color(tone::weak(&v)));
                                }
                            } else {
                                self.draw_panel_choice_cell(ui, ("iv_c", ri, 0), ri, dimmed, editable, active_rows, actions, pick_item);
                            }
                            ui.end_row();
                        }
                    });
                if !block.is_bulb {
                    let st = block.val_of(self, active_rows, IntervalFieldKind::StartTime);
                    let iv = block.val_of(self, active_rows, IntervalFieldKind::Interval);
                    let sh = block.val_of(self, active_rows, IntervalFieldKind::Shots);
                    if let Some(span_txt) = interval_duration_summary(st, iv, sh) {
                        ui.add_space(4.0);
                        egui::Frame::new()
                            .fill(tone::boxed(&v))
                            .stroke(v.widgets.noninteractive.bg_stroke)
                            .corner_radius(4.0)
                            .inner_margin(egui::Margin::symmetric(7, 3))
                            .show(ui, |ui| {
                                let mut rt = RichText::new(span_txt).small().strong();
                                if !master_on {
                                    rt = rt.color(tone::weak(&v));
                                }
                                ui.label(rt);
                            });
                    }
                }
                if self.expert_hidden_settings() && !block.expert_rows.is_empty() {
                    ui.add_space(4.0);
                    for &ri in &block.expert_rows {
                        ui.label(RichText::new(&active_rows[ri][0].name).small().weak());
                    }
                }
                for &li in &block.extra_lines {
                    if let Line::Row { index, .. } = lines[li] {
                        ui.label(RichText::new(&active_rows[index][0].name).small());
                    }
                }
            });
    }
}

// ---------------------------------------------------------------------------
// 3. Reg. Flash Shooting Set (compact SS Range + ISO registration panel)
// ---------------------------------------------------------------------------

pub(crate) struct RegFlashBlock {
    pub(crate) ss_toggle: Option<usize>,
    pub(crate) iso_toggle: Option<usize>,
    pub(crate) ss_min: Option<usize>,
    pub(crate) ss_max: Option<usize>,
    pub(crate) flash_iso: Option<usize>,
    pub(crate) iso_min: Option<usize>,
    pub(crate) iso_max: Option<usize>,
    pub(crate) extra_rows: Vec<usize>,
    pub(crate) expert_rows: Vec<usize>,
}

pub(crate) fn reg_flash_block(
    lines: &[Line],
    rows: &[Vec<Setting>],
    start_li: usize,
) -> Option<(usize, RegFlashBlock)> {
    let Line::Heading { label, depth, .. } = lines.get(start_li)? else {
        return None;
    };
    if *depth != 0 || label != "Reg. Flash Shooting Set" {
        return None;
    }
    let end_li = heading_span(lines, start_li)?;
    let (mut ss_toggle, mut iso_toggle) = (None, None);
    let (mut ss_min, mut ss_max) = (None, None);
    let (mut flash_iso, mut iso_min, mut iso_max) = (None, None, None);
    let mut extra_rows = Vec::new();
    let mut expert_rows = Vec::new();
    let mut matched_cnt = 0usize;

    for line in lines.iter().take(end_li).skip(start_li + 1) {
        let Line::Row { index, .. } = line else { continue };
        let s = &rows[*index][0];
        if App::expert_only(s) {
            expert_rows.push(*index);
            continue;
        }
        let low = s.name.to_ascii_lowercase();
        let leaf = s.row.last().map(|r| r.to_ascii_lowercase()).unwrap_or_default();
        if s.values.len() == 2 && (low.contains("ss range") || low.contains("shutter speed range") || leaf == "shutter speed range") && ss_toggle.is_none() {
            ss_toggle = Some(*index);
            matched_cnt += 1;
        } else if s.values.len() == 2 && (low.ends_with("iso") || leaf == "iso") && iso_toggle.is_none() {
            iso_toggle = Some(*index);
            matched_cnt += 1;
        } else if (low.contains("shutter speed min") || low.contains("ss range") && low.contains("min") || leaf == "minimum speed") && ss_min.is_none() {
            ss_min = Some(*index);
            matched_cnt += 1;
        } else if (low.contains("shutter speed max") || low.contains("ss range") && low.contains("max") || leaf == "maximum speed") && ss_max.is_none() {
            ss_max = Some(*index);
            matched_cnt += 1;
        } else if s.values.len() >= 10 && (low.contains("iso auto min") || leaf.contains("iso auto min")) && iso_min.is_none() {
            iso_min = Some(*index);
            matched_cnt += 1;
        } else if s.values.len() >= 10 && (low.contains("iso auto max") || leaf.contains("iso auto max")) && iso_max.is_none() {
            iso_max = Some(*index);
            matched_cnt += 1;
        } else if s.values.len() >= 10 && (low.contains("iso") || leaf == "iso") && flash_iso.is_none() {
            flash_iso = Some(*index);
            matched_cnt += 1;
        } else {
            extra_rows.push(*index);
        }
    }
    if matched_cnt < 3 {
        return None;
    }
    Some((
        end_li,
        RegFlashBlock {
            ss_toggle,
            iso_toggle,
            ss_min,
            ss_max,
            flash_iso,
            iso_min,
            iso_max,
            extra_rows,
            expert_rows,
        },
    ))
}

impl RegFlashBlock {
    fn is_on(&self, app: &App, active_rows: &[Vec<Setting>], idx: Option<usize>) -> bool {
        let Some(ri) = idx else { return false };
        let s = &active_rows[ri][0];
        let Some(v) = app.doc.as_ref().and_then(|d| d.value(app.target, s.slot())) else {
            return false;
        };
        s.label_for(v).is_some_and(|l| !is_off_label(l))
    }

    pub(crate) fn collapsed_summary(&self, app: &App, active_rows: &[Vec<Setting>]) -> Option<(String, bool)> {
        let ss_active = match self.ss_toggle {
            Some(_) => self.is_on(app, active_rows, self.ss_toggle),
            None => self.ss_min.is_some() || self.ss_max.is_some(),
        };
        let iso_active = match self.iso_toggle {
            Some(_) => self.is_on(app, active_rows, self.iso_toggle),
            None => self.flash_iso.is_some() || self.iso_min.is_some() || self.iso_max.is_some(),
        };
        let accent = (self.ss_toggle.is_some() && ss_active) || (self.iso_toggle.is_some() && iso_active);
        let text = match (ss_active, iso_active) {
            (true, true) => "SS Range + ISO",
            (true, false) => "Shutter Speed Range",
            (false, true) => "ISO",
            (false, false) => "None registered",
        };
        Some((text.to_string(), accent))
    }
}

impl App {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn menu_reg_flash_ui(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        depth: usize,
        path: &[String],
        at: &[i64],
        block: &RegFlashBlock,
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
        let sum = block.collapsed_summary(self, active_rows);
        let sum_ref = sum.as_ref().map(|(t, a)| (t.as_str(), *a));
        if !self.menu_collapsible_heading_with_summary_ui(ui, label, sum_ref, depth, path, at, tab, gname, moved, fold) {
            return;
        }
        let ss_on = block.is_on(self, active_rows, block.ss_toggle);
        let iso_on = block.is_on(self, active_rows, block.iso_toggle);
        let iso_is_auto = block.flash_iso.is_none_or(|ri| {
            let s = &active_rows[ri][0];
            self.doc.as_ref()
                .and_then(|d| d.value(self.target, s.slot()))
                .and_then(|v| s.label_for(v))
                .is_none_or(|l| l.to_ascii_uppercase().contains("AUTO"))
        });

        let indent = INDENT * (depth + 1) as f32;
        let v = ui.visuals().clone();
        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 2, bottom: 4 })
            .show(ui, |ui| {
                ui.label(RichText::new("Menu shows Shutter Speed Range and ISO as checkboxes; registered parameters open alongside each.").small().color(tone::weak(&v)));
                ui.add_space(3.0);

                egui::Frame::new()
                    .fill(tone::boxed(&v))
                    .stroke(v.widgets.noninteractive.bg_stroke)
                    .corner_radius(4.0)
                    .inner_margin(egui::Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        let has_ss_row = block.ss_toggle.is_some() || block.ss_min.is_some() || block.ss_max.is_some();
                        let has_iso_row = block.iso_toggle.is_some() || block.flash_iso.is_some() || block.iso_min.is_some() || block.iso_max.is_some();
                        if has_ss_row {
                            let ss_off = block.ss_toggle.is_some() && !ss_on;
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                if let Some(ri) = block.ss_toggle {
                                    self.draw_reg_flash_toggle(ui, ri, "Shutter Speed Range", current, moved, editable, foreign, active_rows, actions, pick_item);
                                } else {
                                    ui.label(RichText::new("Shutter Speed Range").small().strong());
                                }
                                if let Some(min_ri) = block.ss_min {
                                    ui.label(RichText::new("Min:").small().color(tone::weak(&v)));
                                    self.draw_panel_choice_cell(ui, ("rf_ss_min", min_ri, 0), min_ri, foreign || ss_off, editable, active_rows, actions, pick_item);
                                }
                                if let Some(max_ri) = block.ss_max {
                                    ui.label(RichText::new("Max:").small().color(tone::weak(&v)));
                                    self.draw_panel_choice_cell(ui, ("rf_ss_max", max_ri, 1), max_ri, foreign || ss_off, editable, active_rows, actions, pick_item);
                                }
                            });
                        }
                        if has_ss_row && has_iso_row {
                            ui.add_space(4.0);
                        }
                        if has_iso_row {
                            let iso_off = block.iso_toggle.is_some() && !iso_on;
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                if let Some(ri) = block.iso_toggle {
                                    self.draw_reg_flash_toggle(ui, ri, "ISO", current, moved, editable, foreign, active_rows, actions, pick_item);
                                } else {
                                    ui.label(RichText::new("ISO").small().strong());
                                }
                                if let Some(f_ri) = block.flash_iso {
                                    self.draw_panel_choice_cell(ui, ("rf_iso", f_ri, 0), f_ri, foreign || iso_off, editable, active_rows, actions, pick_item);
                                }
                                if let Some(min_ri) = block.iso_min {
                                    ui.label(RichText::new("AUTO Min:").small().color(tone::weak(&v)));
                                    self.draw_panel_choice_cell(ui, ("rf_iso_min", min_ri, 1), min_ri, foreign || iso_off || !iso_is_auto, editable, active_rows, actions, pick_item);
                                }
                                if let Some(max_ri) = block.iso_max {
                                    ui.label(RichText::new("Max:").small().color(tone::weak(&v)));
                                    self.draw_panel_choice_cell(ui, ("rf_iso_max", max_ri, 2), max_ri, foreign || iso_off || !iso_is_auto, editable, active_rows, actions, pick_item);
                                }
                            });
                        }
                    });

                for &ri in &block.extra_rows {
                    let s = &active_rows[ri][0];
                    ui.horizontal(|ui| {
                        if ui.selectable_label(current == Some(ri), RichText::new(&s.name).small()).clicked() {
                            *pick_item = Some((s.name.clone(), s.key.clone()));
                            self.focus = Focus::Items;
                        }
                        self.draw_panel_choice_cell(ui, ("rf_ext", ri, 0), ri, foreign, editable, active_rows, actions, pick_item);
                    });
                }
                if self.expert_hidden_settings() && !block.expert_rows.is_empty() {
                    for &ri in &block.expert_rows {
                        ui.label(RichText::new(&active_rows[ri][0].name).small().weak());
                    }
                }
            });
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_reg_flash_toggle(
        &self,
        ui: &mut egui::Ui,
        ri: usize,
        title: &str,
        current: Option<usize>,
        moved: bool,
        editable: bool,
        foreign: bool,
        active_rows: &[Vec<Setting>],
        actions: &mut Vec<Action>,
        pick_item: &mut Option<(String, String)>,
    ) {
        let v = ui.visuals().clone();
        let s = &active_rows[ri][0];
        let cur = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
        let edited = active_rows[ri].iter().any(|l| self.changed(l));
        let sel = current == Some(ri);
        let can = editable && !foreign && self.shape_ok(s) && self.locked_why(s, self.target).is_none();
        if let Some((on_v, off_v)) = toggle_on_off_pair(s) {
            let mut chk = cur == Some(on_v);
            let lbl = if edited { format!("{EDIT_MARK} {title}") } else { title.to_string() };
            let mut rt = RichText::new(lbl).small().strong();
            if edited {
                rt = rt.color(tone::edit(&v));
            }
            let resp = ui.add_enabled(can, egui::Checkbox::new(&mut chk, rt)).on_hover_text(&s.name);
            if resp.changed() {
                actions.push(Action::Set(self.target, s.slot(), if chk { on_v } else { off_v }));
                *pick_item = Some((s.name.clone(), s.key.clone()));
            }
            if sel && moved {
                resp.scroll_to_me(None);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 4. Zebra Custom 1 / 2 (0..109+ IRE band card + Std+Range / Lower Limit filter)
// ---------------------------------------------------------------------------

pub(crate) fn zebra_band_summary(
    is_lower_limit: bool,
    std_val: i64,
    range_val: i64,
    lower_val: i64,
) -> (String, f32, f32) {
    if is_lower_limit {
        let lo = lower_val.clamp(0, 109);
        (format!("{lo}+ IRE ({lo}% – 109%+)"), lo as f32 / 110.0, 1.0)
    } else {
        let lo = (std_val - range_val).clamp(0, 109);
        let hi = (std_val + range_val).clamp(0, 109);
        (
            format!("{lo}% – {hi}% IRE ({std_val}% ± {range_val}%)"),
            lo as f32 / 110.0,
            ((hi + 1).min(110)) as f32 / 110.0,
        )
    }
}

pub(crate) fn paint_zebra_ire_card(
    ui: &mut egui::Ui,
    is_lower_limit: bool,
    std_val: i64,
    range_val: i64,
    lower_val: i64,
) {
    let (summary, t_lo, t_hi) = zebra_band_summary(is_lower_limit, std_val, range_val, lower_val);
    let v = ui.visuals().clone();
    egui::Frame::new()
        .fill(tone::boxed(&v))
        .stroke(v.widgets.noninteractive.bg_stroke)
        .corner_radius(4.0)
        .inner_margin(egui::Margin::symmetric(8, 5))
        .show(ui, |ui| {
            let max_w = ui.available_width().clamp(140.0, 280.0);
            ui.set_max_width(max_w);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("IRE Band:").small().color(tone::weak(&v)));
                ui.label(RichText::new(summary).small().strong());
            });
            ui.add_space(3.0);
            let bar_w = max_w.min(ui.available_width()).max(110.0);
            let (bar_rect, _) = ui.allocate_exact_size(egui::vec2(bar_w, 18.0), egui::Sense::hover());
            if ui.is_rect_visible(bar_rect) {
                let p = ui.painter_at(bar_rect);
                p.rect(bar_rect, 2.0, v.extreme_bg_color, egui::Stroke::new(1.0_f32, tone::weak(&v)), egui::StrokeKind::Inside);
                let x0 = bar_rect.left() + bar_rect.width() * t_lo.clamp(0.0, 1.0);
                let x1 = bar_rect.left() + bar_rect.width() * t_hi.clamp(t_lo, 1.0);
                let band = egui::Rect::from_min_max(egui::pos2(x0, bar_rect.top() + 1.0), egui::pos2(x1.max(x0 + 3.0), bar_rect.bottom() - 1.0));
                let fill_col = v.selection.bg_fill.gamma_multiply(0.55);
                p.rect_filled(band, 1.0, fill_col);
                let stripe_c = v.strong_text_color().gamma_multiply(0.7);
                let pb = ui.painter_at(band);
                let mut sx = band.left() - band.height();
                while sx < band.right() {
                    pb.line_segment(
                        [egui::pos2(sx, band.bottom()), egui::pos2(sx + band.height(), band.top())],
                        egui::Stroke::new(1.0_f32, stripe_c),
                    );
                    sx += 4.5;
                }
                p.rect_stroke(band, 1.0, egui::Stroke::new(1.0_f32, v.selection.stroke.color), egui::StrokeKind::Inside);
                for tick in [0, 50, 70, 100, 109] {
                    let tx = bar_rect.left() + bar_rect.width() * (tick as f32 / 110.0);
                    p.line_segment(
                        [egui::pos2(tx, bar_rect.bottom() - 4.0), egui::pos2(tx, bar_rect.bottom())],
                        egui::Stroke::new(1.0_f32, tone::weak(&v)),
                    );
                }
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(RichText::new("0%").small().color(tone::weak(&v)));
                ui.add_space((bar_w * 0.40 - 18.0).max(4.0));
                ui.label(RichText::new("50%").small().color(tone::weak(&v)));
                ui.add_space((bar_w * 0.14 - 16.0).max(4.0));
                ui.label(RichText::new("70%").small().color(tone::weak(&v)));
                ui.add_space((bar_w * 0.22 - 18.0).max(4.0));
                ui.label(RichText::new("109%+").small().color(tone::weak(&v)));
            });
        });
}

pub(crate) struct ZebraCustomBlock {
    pub(crate) type_idx: usize,
    pub(crate) std_idx: Option<usize>,
    pub(crate) range_idx: Option<usize>,
    pub(crate) lower_idx: Option<usize>,
    pub(crate) extra_rows: Vec<usize>,
    pub(crate) expert_rows: Vec<usize>,
}

pub(crate) fn zebra_custom_block(
    lines: &[Line],
    rows: &[Vec<Setting>],
    start_li: usize,
) -> Option<(usize, ZebraCustomBlock)> {
    let Line::Heading { label, path, .. } = lines.get(start_li)? else {
        return None;
    };
    if !label.starts_with("Custom ") || path.first().map(String::as_str) != Some("Zebra Level") {
        return None;
    }
    let end_li = heading_span(lines, start_li)?;
    let (mut type_idx, mut std_idx, mut range_idx, mut lower_idx) = (None, None, None, None);
    let mut extra_rows = Vec::new();
    let mut expert_rows = Vec::new();

    for line in lines.iter().take(end_li).skip(start_li + 1) {
        let Line::Row { index, .. } = line else { continue };
        let s = &rows[*index][0];
        if App::expert_only(s) {
            expert_rows.push(*index);
            continue;
        }
        let low = s.name.to_ascii_lowercase();
        if low.ends_with("type") && s.values.len() == 2 && type_idx.is_none() {
            type_idx = Some(*index);
        } else if low.ends_with("standard") && std_idx.is_none() {
            std_idx = Some(*index);
        } else if low.ends_with("range") && range_idx.is_none() {
            range_idx = Some(*index);
        } else if low.ends_with("lower limit") && lower_idx.is_none() {
            lower_idx = Some(*index);
        } else {
            extra_rows.push(*index);
        }
    }
    Some((
        end_li,
        ZebraCustomBlock {
            type_idx: type_idx?,
            std_idx,
            range_idx,
            lower_idx,
            extra_rows,
            expert_rows,
        },
    ))
}

impl ZebraCustomBlock {
    fn state(&self, app: &App, active_rows: &[Vec<Setting>]) -> (bool, i64, i64, i64) {
        let type_s = &active_rows[self.type_idx][0];
        let type_v = app.doc.as_ref().and_then(|d| d.value(app.target, type_s.slot()));
        let is_lower = type_v.and_then(|v| type_s.label_for(v)).is_some_and(|l| l.to_ascii_lowercase().contains("lower"));
        let read = |opt: Option<usize>, def: i64| -> i64 {
            opt.and_then(|ri| {
                let s = &active_rows[ri][0];
                app.doc.as_ref().and_then(|d| d.value(app.target, s.slot()))
            }).unwrap_or(def)
        };
        (is_lower, read(self.std_idx, 70), read(self.range_idx, 5), read(self.lower_idx, 100))
    }

    pub(crate) fn visible_rows(&self, app: &App, active_rows: &[Vec<Setting>]) -> Vec<usize> {
        let (is_lower, _, _, _) = self.state(app, active_rows);
        let mut out = vec![self.type_idx];
        let push_if = |out: &mut Vec<usize>, opt: Option<usize>, active: bool| {
            if let Some(ri) = opt {
                if active || active_rows[ri].iter().any(|l| app.changed(l)) {
                    out.push(ri);
                }
            }
        };
        push_if(&mut out, self.std_idx, !is_lower);
        push_if(&mut out, self.range_idx, !is_lower);
        push_if(&mut out, self.lower_idx, is_lower);
        out.extend(self.extra_rows.iter().copied());
        out
    }

    pub(crate) fn collapsed_summary(&self, app: &App, active_rows: &[Vec<Setting>]) -> Option<(String, bool)> {
        let (is_lower, sv, rv, lv) = self.state(app, active_rows);
        Some((zebra_band_summary(is_lower, sv, rv, lv).0, false))
    }
}

impl App {
    /// Detect inline/OptionPage Zebra Level Custom rows so inactive rows are skipped and the IRE card draws above them.
    pub(crate) fn zebra_inline_meta(&self, doc: &Doc, owner_name: &str, option: &str, sub_rows: &[Vec<Setting>]) -> Option<(bool, i64, i64, i64)> {
        if owner_name != "Zebra Level" || !option.starts_with("Custom ") {
            return None;
        }
        let type_s = &sub_rows.iter().find(|r| r[0].name.to_ascii_lowercase().ends_with("type"))?[0];
        let is_lower = doc.value(self.target, type_s.slot())
            .and_then(|v| type_s.label_for(v))
            .is_some_and(|l| l.to_ascii_lowercase().contains("lower"));
        let read_s = |suffix: &str, def: i64| -> i64 {
            sub_rows.iter()
                .find(|r| r[0].name.to_ascii_lowercase().ends_with(suffix))
                .and_then(|r| doc.value(self.target, r[0].slot()))
                .unwrap_or(def)
        };
        Some((is_lower, read_s("standard", 70), read_s("range", 5), read_s("lower limit", 100)))
    }

    pub(crate) fn zebra_inline_skip(&self, doc: &Doc, owner_name: &str, option: &str, sub_rows: &[Vec<Setting>], row: &[Setting]) -> bool {
        let Some((is_lower, _, _, _)) = self.zebra_inline_meta(doc, owner_name, option, sub_rows) else {
            return false;
        };
        if row.iter().any(|l| self.changed(l)) {
            return false;
        }
        let low = row[0].name.to_ascii_lowercase();
        (is_lower && (low.ends_with("standard") || low.ends_with("range")))
            || (!is_lower && low.ends_with("lower limit"))
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn menu_zebra_custom_ui(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        depth: usize,
        path: &[String],
        at: &[i64],
        block: &ZebraCustomBlock,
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
        let sum = block.collapsed_summary(self, active_rows);
        let sum_ref = sum.as_ref().map(|(t, a)| (t.as_str(), *a));
        if !self.menu_collapsible_heading_with_summary_ui(ui, label, sum_ref, depth, path, at, tab, gname, moved, fold) {
            return;
        }
        let (is_lower, sv, rv, lv) = block.state(self, active_rows);
        let visible = block.visible_rows(self, active_rows);
        let indent = INDENT * (depth + 1) as f32;
        let fold_id = menu_rows::fold_id(path, at);
        let v = ui.visuals().clone();

        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 2, bottom: 4 })
            .show(ui, |ui| {
                paint_zebra_ire_card(ui, is_lower, sv, rv, lv);
                ui.add_space(4.0);
                egui::Grid::new(("zebra_c_grid", tab, gname, &fold_id, self.target))
                    .striped(true)
                    .num_columns(2)
                    .spacing([14.0, 4.0])
                    .show(ui, |ui| {
                        for ri in visible {
                            let row = &active_rows[ri];
                            let s = &row[0];
                            let edited = row.iter().any(|l| self.changed(l));
                            let sel = current == Some(ri);
                            let short = s.name.split(" > ").last()
                                .unwrap_or_else(|| {
                                    let low = s.name.to_ascii_lowercase();
                                    if low.ends_with("lower limit") { "Lower Limit" }
                                    else if low.ends_with("standard") { "Standard" }
                                    else if low.ends_with("range") { "Range" }
                                    else if low.ends_with("type") { "Type" }
                                    else { s.name.as_str() }
                                });
                            let mut rt = RichText::new(if edited { format!("{EDIT_MARK} {short}") } else { short.to_string() }).small();
                            if edited {
                                rt = rt.color(tone::edit(&v)).strong();
                            }
                            let lr = ui.selectable_label(sel, rt).on_hover_text(&s.name);
                            if lr.clicked() {
                                *pick_item = Some((s.name.clone(), s.key.clone()));
                                self.focus = Focus::Items;
                            }
                            if sel && moved {
                                lr.scroll_to_me(None);
                            }
                            self.draw_panel_choice_cell(ui, ("zb_c", ri, 0), ri, foreign, editable, active_rows, actions, pick_item);
                            ui.end_row();
                        }
                    });
                if self.expert_hidden_settings() && !block.expert_rows.is_empty() {
                    for &ri in &block.expert_rows {
                        ui.label(RichText::new(&active_rows[ri][0].name).small().weak());
                    }
                }
            });
    }
}

// ---------------------------------------------------------------------------
// 5. File/Folder Settings & File Settings (live card folder/filename preview)
// ---------------------------------------------------------------------------

pub(crate) fn stills_file_preview(prefix: &str, folder_label: &str, number_label: &str) -> String {
    let cleaned: String = prefix.trim().chars().filter(|&c| c != '\0').collect();
    let pfx = if cleaned.is_empty() { "DSC" } else { cleaned.as_str() };
    let folder = if folder_label.to_ascii_lowercase().contains("date") {
        "100YMMDD"
    } else {
        "100MSDCF"
    };
    let num_tag = if number_label.eq_ignore_ascii_case("Reset") {
        "Reset → 00001"
    } else {
        "Series"
    };
    format!("DCIM/{folder}/{pfx}00001.ARW  ({num_tag})")
}

pub(crate) fn movie_file_preview(
    fmt_label: &str,
    title: &str,
    cam_id: Option<&str>,
    reel: Option<i64>,
    cam_pos: Option<&str>,
) -> String {
    let trimmed = title.trim();
    let t = if trimmed.is_empty() { "C" } else { trimmed };
    let low = fmt_label.to_ascii_lowercase();
    if low.contains("cam id") {
        let cid = cam_id.map(str::trim).filter(|s| !s.is_empty()).unwrap_or("A");
        let r = reel.unwrap_or(1).clamp(1, 999);
        let pos = cam_pos.map(str::trim).filter(|s| !s.is_empty()).unwrap_or("C");
        format!("{cid}{r:03}{pos}0001_YYMMDD_0000.MP4")
    } else if low.contains("date + title") {
        format!("YYYYMMDD_{t}0001.MP4")
    } else if low.contains("title + date") {
        format!("{t}_YYYYMMDD_0001.MP4")
    } else if low.contains("title") {
        format!("{t}0001.MP4")
    } else {
        "C0001.MP4".to_string()
    }
}

pub(crate) struct FilePreviewBlock {
    pub(crate) is_movie: bool,
    pub(crate) rows: Vec<usize>,
    pub(crate) prefix_idx: Option<usize>,
    pub(crate) folder_idx: Option<usize>,
    pub(crate) number_idx: Option<usize>,
    pub(crate) fmt_idx: Option<usize>,
    pub(crate) title_idx: Option<usize>,
    pub(crate) cam_id_idx: Option<usize>,
    pub(crate) reel_idx: Option<usize>,
    pub(crate) cam_pos_idx: Option<usize>,
    pub(crate) expert_rows: Vec<usize>,
}

pub(crate) fn file_preview_block(
    lines: &[Line],
    rows: &[Vec<Setting>],
    start_li: usize,
) -> Option<(usize, FilePreviewBlock)> {
    let Line::Heading { label, depth, .. } = lines.get(start_li)? else {
        return None;
    };
    if *depth != 0 || (label != "File/Folder Settings" && label != "File Settings") {
        return None;
    }
    let is_movie = label == "File Settings";
    let end_li = heading_span(lines, start_li)?;
    let mut item_rows = Vec::new();
    let mut expert_rows = Vec::new();
    let (mut prefix_idx, mut folder_idx, mut number_idx) = (None, None, None);
    let (mut fmt_idx, mut title_idx, mut cam_id_idx, mut reel_idx, mut cam_pos_idx) = (None, None, None, None, None);

    for line in lines.iter().take(end_li).skip(start_li + 1) {
        let Line::Row { index, .. } = line else { continue };
        let s = &rows[*index][0];
        if App::expert_only(s) {
            expert_rows.push(*index);
            continue;
        }
        item_rows.push(*index);
        let low = s.name.to_ascii_lowercase();
        let leaf = s.row.last().map(|r| r.to_ascii_lowercase()).unwrap_or_default();
        if (low.contains("file name (prefix)") || leaf == "set file name") && prefix_idx.is_none() {
            prefix_idx = Some(*index);
        } else if (low.contains("folder name") || leaf == "folder name") && folder_idx.is_none() {
            folder_idx = Some(*index);
        } else if (low.contains("file number") || leaf == "file number") && number_idx.is_none() {
            number_idx = Some(*index);
        } else if (low.contains("file name format") || leaf == "file name format") && fmt_idx.is_none() {
            fmt_idx = Some(*index);
        } else if (low.contains("title name") || leaf == "title name settings") && title_idx.is_none() {
            title_idx = Some(*index);
        } else if (low.contains("camera id") || leaf == "camera id") && cam_id_idx.is_none() {
            cam_id_idx = Some(*index);
        } else if (low.contains("reel") || leaf == "reel number") && reel_idx.is_none() {
            reel_idx = Some(*index);
        } else if (low.contains("camera position") || leaf == "camera position") && cam_pos_idx.is_none() {
            cam_pos_idx = Some(*index);
        }
    }
    if item_rows.is_empty() {
        return None;
    }
    Some((
        end_li,
        FilePreviewBlock {
            is_movie,
            rows: item_rows,
            prefix_idx,
            folder_idx,
            number_idx,
            fmt_idx,
            title_idx,
            cam_id_idx,
            reel_idx,
            cam_pos_idx,
            expert_rows,
        },
    ))
}

impl FilePreviewBlock {
    pub(crate) fn preview_text(&self, app: &App, active_rows: &[Vec<Setting>]) -> String {
        let lbl_of = |opt: Option<usize>, def: &str| -> String {
            opt.and_then(|ri| {
                let s = &active_rows[ri][0];
                app.doc.as_ref().and_then(|d| d.value(app.target, s.slot())).and_then(|v| s.label_for(v)).map(str::to_string)
            }).unwrap_or_else(|| def.to_string())
        };
        let txt_of = |opt: Option<usize>| -> String {
            opt.and_then(|ri| {
                let s = &active_rows[ri][0];
                app.doc.as_ref()?.edited.sections.get(app.target)?.get(s.id)?.text()
            }).unwrap_or_default()
        };
        if self.is_movie {
            let fmt = lbl_of(self.fmt_idx, "Standard");
            let title = txt_of(self.title_idx);
            let cid = lbl_of(self.cam_id_idx, "A");
            let reel = self.reel_idx.and_then(|ri| {
                let s = &active_rows[ri][0];
                app.doc.as_ref().and_then(|d| d.value(app.target, s.slot()))
            });
            let cpos = lbl_of(self.cam_pos_idx, "C");
            movie_file_preview(&fmt, &title, Some(&cid), reel, Some(&cpos))
        } else {
            let pfx = txt_of(self.prefix_idx);
            let folder = lbl_of(self.folder_idx, "Standard Form");
            let num = lbl_of(self.number_idx, "Series");
            stills_file_preview(&pfx, &folder, &num)
        }
    }

    pub(crate) fn collapsed_summary(&self, app: &App, active_rows: &[Vec<Setting>]) -> Option<(String, bool)> {
        Some((self.preview_text(app, active_rows), false))
    }
}

impl App {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn menu_file_preview_ui(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        depth: usize,
        path: &[String],
        at: &[i64],
        block: &FilePreviewBlock,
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
        let sum = block.collapsed_summary(self, active_rows);
        let sum_ref = sum.as_ref().map(|(t, a)| (t.as_str(), *a));
        if !self.menu_collapsible_heading_with_summary_ui(ui, label, sum_ref, depth, path, at, tab, gname, moved, fold) {
            return;
        }
        let preview = block.preview_text(self, active_rows);
        let indent = INDENT * (depth + 1) as f32;
        let fold_id = menu_rows::fold_id(path, at);
        let v = ui.visuals().clone();

        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 2, bottom: 4 })
            .show(ui, |ui| {
                egui::Frame::new()
                    .fill(tone::boxed(&v))
                    .stroke(v.widgets.noninteractive.bg_stroke)
                    .corner_radius(4.0)
                    .inner_margin(egui::Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        let mut job = egui::text::LayoutJob::default();
                        job.append(
                            "Preview:  ",
                            0.0,
                            egui::TextFormat::simple(egui::TextStyle::Small.resolve(ui.style()), tone::weak(&v)),
                        );
                        job.append(
                            &preview,
                            0.0,
                            egui::TextFormat::simple(
                                egui::FontId::new(egui::TextStyle::Body.resolve(ui.style()).size, egui::FontFamily::Monospace),
                                v.strong_text_color(),
                            ),
                        );
                        ui.add(egui::Label::new(job).wrap());
                    });
                ui.add_space(4.0);
                egui::Grid::new(("fp_grid", tab, gname, &fold_id, self.target))
                    .striped(true)
                    .num_columns(2)
                    .spacing([14.0, 4.0])
                    .show(ui, |ui| {
                        for &ri in &block.rows {
                            let row = &active_rows[ri];
                            let s = &row[0];
                            let edited = row.iter().any(|l| self.changed(l));
                            let sel = current == Some(ri);
                            let short = s.row.last().map(String::as_str).unwrap_or(s.name.as_str());
                            let mut rt = RichText::new(if edited { format!("{EDIT_MARK} {short}") } else { short.to_string() }).small();
                            if edited {
                                rt = rt.color(tone::edit(&v)).strong();
                            }
                            let lr = ui.selectable_label(sel, rt).on_hover_text(&s.name);
                            if lr.clicked() {
                                *pick_item = Some((s.name.clone(), s.key.clone()));
                                self.focus = Focus::Items;
                            }
                            if sel && moved {
                                lr.scroll_to_me(None);
                            }
                            self.draw_panel_choice_cell(ui, ("fp_c", ri, 0), ri, foreign, editable, active_rows, actions, pick_item);
                            ui.end_row();
                        }
                    });
                if self.expert_hidden_settings() && !block.expert_rows.is_empty() {
                    for &ri in &block.expert_rows {
                        ui.label(RichText::new(&active_rows[ri][0].name).small().weak());
                    }
                }
            });
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_panel_choice_cell(
        &mut self,
        ui: &mut egui::Ui,
        id_tag: (&str, usize, usize),
        row_idx: usize,
        dimmed: bool,
        editable: bool,
        active_rows: &[Vec<Setting>],
        actions: &mut Vec<Action>,
        pick_item: &mut Option<(String, String)>,
    ) {
        let row = &active_rows[row_idx];
        let s = &row[0];
        let v = ui.visuals().clone();
        let row_h = ui.spacing().interact_size.y;
        if let Some(rule) = &s.text {
            let rec = self.doc.as_ref().and_then(|d| d.edited.sections.get(self.target)?.get(s.id));
            let cur_text = rec.and_then(|r| r.text()).unwrap_or_default();
            let opened = self.doc.as_ref().map_or(0, |d| d.opened);
            let can = editable && !dimmed && rec.is_some() && row.iter().all(|l| self.shape_ok(l)) && self.locked_why(s, self.target).is_none();
            let id = egui::Id::new(("panel_txt", id_tag.0, s.key.as_str(), self.target, opened, cur_text.as_str()));
            let mut buf = ui.ctx().data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| cur_text.clone());
            ui.horizontal(|ui| {
                ui.set_min_height(row_h);
                ui.push_id((id_tag.0, id_tag.1, id_tag.2, &s.key), |ui| {
                    ui.add_enabled_ui(can, |ui| {
                        let te = ui.add(egui::TextEdit::singleline(&mut buf).desired_width(110.0).char_limit(rule.max_len));
                        if rule.uppercase {
                            buf = buf.to_uppercase();
                        }
                        if rule.check(&buf).is_ok() && buf != cur_text && (te.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                            actions.push(Action::SetText(self.target, s.id, buf.clone()));
                            *pick_item = Some((s.name.clone(), s.key.clone()));
                        }
                    });
                });
            });
            ui.ctx().data_mut(|d| d.insert_temp(id, buf));
            return;
        }
        let cur = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
        let can_edit = editable && !dimmed && s.scalar && self.shape_ok(s) && self.locked_why(s, self.target).is_none();
        let edited = row.iter().any(|l| self.changed(l));
        if let (Some((lo, hi)), Some(cur_v)) = (self.edit_range_in(self.target, s), cur) {
            let step = s.step.unwrap_or(1).max(1);
            let mut next_v = cur_v;
            ui.horizontal(|ui| {
                ui.set_min_height(row_h);
                ui.push_id((id_tag.0, id_tag.1, id_tag.2, &s.key), |ui| {
                    ui.add_enabled_ui(can_edit, |ui| {
                        ui.add(egui::DragValue::new(&mut next_v).range(lo..=hi).speed(0.5));
                    });
                });
            });
            next_v = snap_to_step(next_v, lo, hi, step);
            if next_v != cur_v {
                actions.push(Action::Set(self.target, s.slot(), next_v));
                *pick_item = Some((s.name.clone(), s.key.clone()));
            }
            return;
        }
        let cur_lbl = Self::describe(s, cur);
        if s.scalar && s.values.len() >= 2 {
            let offered = self.offered_values(s, self.target);
            let mut next = cur;
            let txt = if edited { format!("{EDIT_MARK} {cur_lbl}") } else { cur_lbl };
            let mut rt = RichText::new(txt).small();
            if edited {
                rt = rt.color(tone::edit(&v)).strong();
            } else if dimmed {
                rt = rt.weak();
            }
            ui.horizontal(|ui| {
                ui.set_min_height(row_h);
                ui.push_id((id_tag.0, id_tag.1, id_tag.2, &s.key), |ui| {
                    ui.add_enabled_ui(can_edit, |ui| {
                        egui::ComboBox::from_id_salt((id_tag.0, id_tag.1, id_tag.2, &s.key, self.target))
                            .selected_text(rt)
                            .show_ui(ui, |ui| {
                                for &(val, ref ol) in &offered {
                                    let opt_t = if self.show_raw { format!("{ol}  [{val}]") } else { ol.clone() };
                                    ui.selectable_value(&mut next, Some(val), opt_t);
                                }
                            });
                    });
                });
            });
            if next != cur {
                if let Some(val) = next {
                    actions.push(Action::Set(self.target, s.slot(), val));
                    *pick_item = Some((s.name.clone(), s.key.clone()));
                }
            }
        } else {
            let mut rt = RichText::new(cur_lbl).small();
            if dimmed {
                rt = rt.weak();
            }
            ui.horizontal(|ui| {
                ui.set_min_height(row_h);
                ui.label(rt);
            });
        }
    }
}

// ---------------------------------------------------------------------------
// 6. Touch Pad > Operation Area (9-zone 4:3 LCD overlay picker)
// ---------------------------------------------------------------------------

pub(crate) fn touch_pad_area_rect(label: &str) -> Option<(f32, f32, f32, f32)> {
    match label.trim().to_ascii_lowercase().as_str() {
        "whole screen" => Some((0.0, 1.0, 0.0, 1.0)),
        "right 1/2" => Some((0.5, 1.0, 0.0, 1.0)),
        "right 1/4" => Some((0.75, 1.0, 0.0, 1.0)),
        "upper right" => Some((0.5, 1.0, 0.0, 0.5)),
        "lower right" => Some((0.5, 1.0, 0.5, 1.0)),
        "left 1/2" => Some((0.0, 0.5, 0.0, 1.0)),
        "left 1/4" => Some((0.0, 0.25, 0.0, 1.0)),
        "upper left" => Some((0.0, 0.5, 0.0, 0.5)),
        "lower left" => Some((0.0, 0.5, 0.5, 1.0)),
        _ => None,
    }
}

pub(crate) fn touch_pad_area_ui(
    ui: &mut egui::Ui,
    s: &Setting,
    opts: &[(i64, String)],
    cur: Option<i64>,
    can_edit: bool,
) -> Option<i64> {
    if opts.len() != 9 || !opts.iter().all(|(_, l)| touch_pad_area_rect(l).is_some()) {
        return None;
    }
    let mut picked: Option<i64> = None;
    let cur_rect = cur
        .and_then(|c| opts.iter().find(|(v, _)| *v == c).map(|(_, l)| l.as_str()))
        .or_else(|| cur.and_then(|c| s.label_for(c)))
        .and_then(touch_pad_area_rect);
    let v = ui.visuals().clone();
    let frame_w = ui.available_width().clamp(160.0, 268.0);

    ui.add_space(6.0);
    egui::Frame::new()
        .fill(tone::boxed(&v))
        .stroke(v.widgets.noninteractive.bg_stroke)
        .corner_radius(4.0)
        .inner_margin(8.0)
        .show(ui, |ui| {
            ui.set_max_width(frame_w);
            ui.label(RichText::new("Active touch pad region on rear monitor").small().color(tone::weak(&v)));
            ui.add_space(4.0);
            let lcd_w = (frame_w - 16.0).clamp(120.0, 168.0);
            let lcd_h = (lcd_w * 0.75).round();
            let (rect, _) = ui.allocate_exact_size(egui::vec2(lcd_w, lcd_h), egui::Sense::hover());
            if ui.is_rect_visible(rect) {
                let p = ui.painter_at(rect);
                p.rect(rect, 3.0, v.extreme_bg_color, egui::Stroke::new(1.5_f32, tone::weak(&v)), egui::StrokeKind::Inside);
                let guide = egui::Stroke::new(1.0_f32, tone::weak(&v).gamma_multiply(0.35));
                for frac in [0.25_f32, 0.5, 0.75] {
                    let gx = rect.left() + rect.width() * frac;
                    p.line_segment([egui::pos2(gx, rect.top()), egui::pos2(gx, rect.bottom())], guide);
                }
                let cy = rect.center().y;
                p.line_segment([egui::pos2(rect.left(), cy), egui::pos2(rect.right(), cy)], guide);

                if let Some((x0, x1, y0, y1)) = cur_rect {
                    let zone = egui::Rect::from_min_max(
                        egui::pos2(rect.left() + rect.width() * x0 + 1.5, rect.top() + rect.height() * y0 + 1.5),
                        egui::pos2(rect.left() + rect.width() * x1 - 1.5, rect.top() + rect.height() * y1 - 1.5),
                    );
                    p.rect(
                        zone,
                        2.0,
                        v.selection.bg_fill.gamma_multiply(0.55),
                        egui::Stroke::new(1.5_f32, v.selection.stroke.color),
                        egui::StrokeKind::Inside,
                    );
                }
            }
            ui.add_space(4.0);
            let mut btn = |ui: &mut egui::Ui, want: &str, short: &str| {
                if let Some(&(val, ref full_lbl)) = opts.iter().find(|(_, l)| l.eq_ignore_ascii_case(want)) {
                    let on = Some(val) == cur;
                    if ui.add_enabled(can_edit, egui::Button::new(RichText::new(short).small()).selected(on)).on_hover_text(full_lbl).clicked() && !on {
                        picked = Some(val);
                    }
                }
            };
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                btn(ui, "Whole Screen", "Whole Screen");
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                ui.label(RichText::new("Left:").small().color(tone::weak(&v)));
                btn(ui, "Left 1/2", "1/2");
                btn(ui, "Left 1/4", "1/4");
                btn(ui, "Upper Left", "Upper");
                btn(ui, "Lower Left", "Lower");
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                ui.label(RichText::new("Right:").small().color(tone::weak(&v)));
                btn(ui, "Right 1/2", "1/2");
                btn(ui, "Right 1/4", "1/4");
                btn(ui, "Upper Right", "Upper");
                btn(ui, "Lower Right", "Lower");
            });
        });
    picked
}

// ---------------------------------------------------------------------------
// 7. 2-Axis Exposure Bracketing (EV Step × Shots) Matrix
// ---------------------------------------------------------------------------

pub(crate) fn parse_bracket_label(label: &str) -> Option<(String, String)> {
    let trimmed = label.trim();
    let body = trimmed.rsplit_once(": ").map_or(trimmed, |(_, r)| r).trim();
    let mut cleaned = body;
    for sfx in ["(HW)", "(old)"] {
        if let Some(prefix) = cleaned.strip_suffix(sfx) {
            cleaned = prefix.trim();
        }
    }
    let up = cleaned.to_ascii_uppercase();
    let ev_idx = up.find("EV")?;
    let ev_raw = cleaned[..ev_idx].trim();
    if ev_raw.is_empty() || !ev_raw.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return None;
    }
    let ev_step = format!("{ev_raw} EV");
    let rest = cleaned[ev_idx + 2..].trim();
    if rest.is_empty() {
        return None;
    }
    let count_digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if count_digits.is_empty() {
        return None;
    }
    let after_cnt = rest[count_digits.len()..].trim().to_ascii_lowercase();
    let col = if count_digits == "2" {
        if after_cnt.ends_with('+') || after_cnt.contains("plus") {
            "2+".to_string()
        } else if after_cnt.ends_with('-') || after_cnt.ends_with('−') || after_cnt.contains("minus") {
            "2−".to_string()
        } else {
            return None;
        }
    } else {
        count_digits
    };
    Some((ev_step, col))
}

pub(crate) fn bracket_2d_matrix_ui(
    ui: &mut egui::Ui,
    id_salt: &str,
    opts: &[(i64, String)],
    cur: Option<i64>,
    can_edit: bool,
) -> Option<i64> {
    if opts.len() < 12 {
        return None;
    }
    let mut ev_steps: Vec<String> = Vec::new();
    let mut cols_seen: Vec<String> = Vec::new();
    let mut cells: std::collections::HashMap<(String, String), (i64, String)> = Default::default();
    let mut parsed_count = 0usize;

    for (val, lbl) in opts {
        let Some((ev, col)) = parse_bracket_label(lbl) else {
            continue;
        };
        parsed_count += 1;
        if !ev_steps.contains(&ev) {
            ev_steps.push(ev.clone());
        }
        if !cols_seen.contains(&col) {
            cols_seen.push(col.clone());
        }
        let is_legacy = lbl.ends_with("(HW)") || lbl.ends_with("(old)");
        let entry = cells.entry((ev, col));
        match entry {
            std::collections::hash_map::Entry::Vacant(e) => {
                e.insert((*val, lbl.clone()));
            }
            std::collections::hash_map::Entry::Occupied(mut e) => {
                if Some(*val) == cur || (!is_legacy && (e.get().1.ends_with("(HW)") || e.get().1.ends_with("(old)"))) {
                    e.insert((*val, lbl.clone()));
                }
            }
        }
    }
    if parsed_count < 12 || ev_steps.len() < 2 || cols_seen.len() < 2 {
        return None;
    }
    ev_steps.sort_by(|a, b| {
        let fa: f32 = a.trim_end_matches(" EV").parse().unwrap_or(99.0);
        let fb: f32 = b.trim_end_matches(" EV").parse().unwrap_or(99.0);
        fa.partial_cmp(&fb).unwrap_or(std::cmp::Ordering::Equal)
    });
    let col_order = ["3", "5", "7", "9", "2+", "2−"];
    let ordered_cols: Vec<String> = col_order.iter()
        .filter(|&&c| cols_seen.iter().any(|x| x == c))
        .map(|&s| s.to_string())
        .chain(cols_seen.iter().filter(|c| !col_order.contains(&c.as_str())).cloned())
        .collect();

    let mut chosen: Option<i64> = None;
    let v = ui.visuals().clone();
    let frame_w = ui.available_width().clamp(160.0, 290.0);

    ui.add_space(6.0);
    egui::Frame::new()
        .fill(tone::boxed(&v))
        .stroke(v.widgets.noninteractive.bg_stroke)
        .corner_radius(4.0)
        .inner_margin(6.0)
        .show(ui, |ui| {
            ui.set_max_width(frame_w);
            ui.label(RichText::new("EV step × frames grid").small().color(tone::weak(&v)));
            ui.add_space(3.0);
            egui::Grid::new(("brk_grid", id_salt))
                .striped(true)
                .spacing([4.0, 3.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Step").small().strong().color(tone::weak(&v)));
                    for col in &ordered_cols {
                        ui.label(RichText::new(col).small().strong());
                    }
                    ui.end_row();
                    for ev in &ev_steps {
                        ui.label(RichText::new(ev).small().strong());
                        for col in &ordered_cols {
                            if let Some((val, full_lbl)) = cells.get(&(ev.clone(), col.clone())) {
                                let on = Some(*val) == cur;
                                let r = ui.add_enabled(
                                    can_edit,
                                    egui::Button::new(RichText::new(if on { "✔" } else { "·" }).small()).selected(on),
                                ).on_hover_text(full_lbl);
                                if r.clicked() && !on {
                                    chosen = Some(*val);
                                }
                            } else {
                                ui.label(RichText::new("").small());
                            }
                        }
                        ui.end_row();
                    }
                });
        });
    chosen
}

// ---------------------------------------------------------------------------
// 8. 640×480 2D AF Frame & Custom Box Canvas
// ---------------------------------------------------------------------------

#[allow(dead_code)]
pub(crate) struct AfFramePair {
    pub(crate) focus_is_x: bool,
    pub(crate) x_key: String,
    pub(crate) y_key: String,
    pub(crate) x_slot: Slot,
    pub(crate) y_slot: Slot,
    pub(crate) x: i64,
    pub(crate) y: i64,
    pub(crate) x_lo: i64,
    pub(crate) x_hi: i64,
    pub(crate) y_lo: i64,
    pub(crate) y_hi: i64,
    pub(crate) x_editable: bool,
    pub(crate) y_editable: bool,
    pub(crate) box_w: Option<i64>,
    pub(crate) box_h: Option<i64>,
}

pub(crate) fn partner_coord_name(name: &str) -> Option<(bool, String)> {
    let patterns = [
        ("position: X", "position: Y", true),
        ("position: Y", "position: X", false),
        ("Position: X", "Position: Y", true),
        ("Position: Y", "Position: X", false),
        ("position X", "position Y", true),
        ("position Y", "position X", false),
        ("Position X", "Position Y", true),
        ("Position Y", "Position X", false),
        ("focus box X", "focus box Y", true),
        ("focus box Y", "focus box X", false),
        ("focus point X", "focus point Y", true),
        ("focus point Y", "focus point X", false),
        (": X (", ": Y (", true),
        (": Y (", ": X (", false),
    ];
    for (pat, rep, is_x) in patterns {
        if let Some(pos) = name.find(pat) {
            let mut out = String::with_capacity(name.len());
            out.push_str(&name[..pos]);
            out.push_str(rep);
            out.push_str(&name[pos + pat.len()..]);
            return Some((is_x, out));
        }
    }
    None
}

fn companion_osd_box_size(schema: &Schema, doc: &Doc, section: usize, x_s: &Setting) -> (Option<i64>, Option<i64>) {
    let Some(pos) = x_s.name.find("Position X").or_else(|| x_s.name.find("position X")) else {
        return (None, None);
    };
    let prefix = x_s.name[..pos].trim();
    if !prefix.to_ascii_lowercase().contains("custom") {
        return (None, None);
    }
    let w_name = format!("{prefix} OSD Width");
    let h_name = format!("{prefix} OSD Height");
    let find_dim = |want: &str, max_px: i64| -> Option<i64> {
        let s = schema.settings.iter().find(|o| o.area == x_s.area && kept_in(o, section) && o.name.eq_ignore_ascii_case(want))?;
        doc.value(section, s.slot()).filter(|&v| (1..=max_px).contains(&v))
    };
    (find_dim(&w_name, 640), find_dim(&h_name, 480))
}

impl App {
    pub(crate) fn resolve_af_frame_pair(&self, doc: &Doc, section: usize, s: &Setting) -> Option<AfFramePair> {
        if !kept_in(s, section) {
            return None;
        }
        let (focus_is_x, partner) = if let Some(ref fr) = s.frame {
            let p_idx = self.index_of_key(&fr.with)?;
            (fr.axis == "x", &self.schema.settings[p_idx])
        } else {
            let (is_x, want_name) = partner_coord_name(&s.name)?;
            let p = self.schema.settings.iter().find(|o| o.area == s.area && kept_in(o, section) && o.name.eq_ignore_ascii_case(&want_name))?;
            (is_x, p)
        };

        let (x_s, y_s) = if focus_is_x { (s, partner) } else { (partner, s) };
        let x_val = doc.value(section, x_s.slot())?;
        let y_val = doc.value(section, y_s.slot())?;
        if x_s.frame.is_none() && (!(0..=639).contains(&x_val) || !(0..=479).contains(&y_val)) {
            return None;
        }

        let (x_lo, x_hi) = match self.edit_range_in(section, x_s) {
            Some((lo, hi)) if x_s.range.is_none() && x_s.frame.is_none() => (lo.max(0), hi.min(639)),
            Some(b) => b,
            None => (0, 639),
        };
        let (y_lo, y_hi) = match self.edit_range_in(section, y_s) {
            Some((lo, hi)) if y_s.range.is_none() && y_s.frame.is_none() => (lo.max(0), hi.min(479)),
            Some(b) => b,
            None => (0, 479),
        };
        let x_editable = self.edit_range_in(section, x_s).is_some()
            && self.shape_ok_in(x_s, section)
            && self.locked_why(x_s, section).is_none();
        let y_editable = self.edit_range_in(section, y_s).is_some()
            && self.shape_ok_in(y_s, section)
            && self.locked_why(y_s, section).is_none();

        let size_from_frame = |axis_s: &Setting| -> Option<i64> {
            let fr = axis_s.frame.as_ref()?;
            let size_k = fr.limits.iter().find_map(|l| l.size.as_deref())?;
            let si = self.index_of_key(size_k)?;
            doc.value(section, self.schema.settings[si].slot())
        };
        let (mut box_w, mut box_h) = (size_from_frame(x_s), size_from_frame(y_s));
        if box_w.is_none() && box_h.is_none() {
            (box_w, box_h) = companion_osd_box_size(&self.schema, doc, section, x_s);
        }

        Some(AfFramePair {
            focus_is_x,
            x_key: x_s.key.clone(),
            y_key: y_s.key.clone(),
            x_slot: x_s.slot(),
            y_slot: y_s.slot(),
            x: x_val,
            y: y_val,
            x_lo,
            x_hi,
            y_lo,
            y_hi,
            x_editable,
            y_editable,
            box_w,
            box_h,
        })
    }
}

pub(crate) fn af_frame_canvas_ui(
    ui: &mut egui::Ui,
    pair: &AfFramePair,
    editable: bool,
    target: usize,
    actions: &mut Vec<Action>,
) {
    let v = ui.visuals().clone();
    let frame_w = ui.available_width().clamp(160.0, 268.0);
    let can_drag = editable && pair.x_editable && pair.y_editable;

    ui.add_space(6.0);
    egui::Frame::new()
        .fill(tone::boxed(&v))
        .stroke(v.widgets.noninteractive.bg_stroke)
        .corner_radius(4.0)
        .inner_margin(8.0)
        .show(ui, |ui| {
            ui.set_max_width(frame_w);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(RichText::new("640×480 Viewfinder Frame").small().strong());
                ui.label(RichText::new(format!("(X: {}, Y: {})", pair.x, pair.y)).monospace().small().color(v.selection.stroke.color));
            });
            ui.add_space(4.0);
            let canvas_w = (frame_w - 16.0).clamp(132.0, 224.0);
            let canvas_h = (canvas_w * 0.75).round();
            let sense = if can_drag { egui::Sense::click_and_drag() } else { egui::Sense::hover() };
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(canvas_w, canvas_h), sense);
            if ui.is_rect_visible(rect) {
                let p = ui.painter_at(rect);
                p.rect(rect, 3.0, egui::Color32::from_rgb(0x14, 0x16, 0x1B), egui::Stroke::new(1.5_f32, tone::weak(&v)), egui::StrokeKind::Inside);
                let guide = egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 36));
                for frac in [1.0 / 3.0, 2.0 / 3.0] {
                    let gx = rect.left() + rect.width() * frac;
                    let gy = rect.top() + rect.height() * frac;
                    p.line_segment([egui::pos2(gx, rect.top()), egui::pos2(gx, rect.bottom())], guide);
                    p.line_segment([egui::pos2(rect.left(), gy), egui::pos2(rect.right(), gy)], guide);
                }
                let to_px = |gx: f32, gy: f32| -> egui::Pos2 {
                    egui::pos2(
                        rect.left() + (gx / 639.0).clamp(0.0, 1.0) * rect.width(),
                        rect.top() + (gy / 479.0).clamp(0.0, 1.0) * rect.height(),
                    )
                };
                if pair.x_lo > 0 || pair.x_hi < 639 || pair.y_lo > 0 || pair.y_hi < 479 {
                    let lim_rect = egui::Rect::from_min_max(
                        to_px(pair.x_lo as f32, pair.y_lo as f32),
                        to_px(pair.x_hi as f32, pair.y_hi as f32),
                    );
                    draw_dashed_rect(&p, lim_rect, egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(0xAA, 0xCC, 0xFF, 110)));
                }
                let center_px = to_px(pair.x as f32, pair.y as f32);
                if let (Some(bw), Some(bh)) = (pair.box_w, pair.box_h) {
                    let pw = ((bw as f32) / 640.0) * rect.width();
                    let ph = ((bh as f32) / 480.0) * rect.height();
                    let box_r = egui::Rect::from_center_size(center_px, egui::vec2(pw.max(8.0), ph.max(8.0)));
                    p.rect(
                        box_r,
                        1.0,
                        v.selection.bg_fill.gamma_multiply(0.32),
                        egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(0x68, 0xE3, 0x9C)),
                        egui::StrokeKind::Inside,
                    );
                } else {
                    let reticle = egui::Rect::from_center_size(center_px, egui::vec2(12.0, 12.0));
                    p.rect_stroke(reticle, 1.5, egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(0x68, 0xE3, 0x9C)), egui::StrokeKind::Inside);
                }
                p.circle_filled(center_px, 2.5, egui::Color32::from_rgb(0xFF, 0xD2, 0x5A));
            }

            if can_drag && (resp.clicked() || resp.dragged()) {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let nx = (((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0) * 639.0).round() as i64;
                    let ny = (((pos.y - rect.top()) / rect.height()).clamp(0.0, 1.0) * 479.0).round() as i64;
                    let cx = nx.clamp(pair.x_lo, pair.x_hi);
                    let cy = ny.clamp(pair.y_lo, pair.y_hi);
                    if cx != pair.x {
                        actions.push(Action::Set(target, pair.x_slot, cx));
                    }
                    if cy != pair.y {
                        actions.push(Action::Set(target, pair.y_slot, cy));
                    }
                }
            }

            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let tx = 320_i64.clamp(pair.x_lo, pair.x_hi);
                let ty = 240_i64.clamp(pair.y_lo, pair.y_hi);
                if ui.add_enabled(can_drag && (pair.x != tx || pair.y != ty), egui::Button::new("Center (320, 240)").small()).clicked() {
                    if pair.x != tx {
                        actions.push(Action::Set(target, pair.x_slot, tx));
                    }
                    if pair.y != ty {
                        actions.push(Action::Set(target, pair.y_slot, ty));
                    }
                }
                if let (Some(bw), Some(bh)) = (pair.box_w, pair.box_h) {
                    ui.label(RichText::new(format!("Box: {bw}×{bh} px")).small().color(tone::weak(&v)));
                }
            });
            if !can_drag {
                ui.label(RichText::new("View-only AF position (limits locked on this mode/draft)").small().color(tone::weak(&v)));
            }
        });
}

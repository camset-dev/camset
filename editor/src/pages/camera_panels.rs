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

use crate::pages::menu_view::{heading_span, ROW_INDENT as INDENT};

fn is_off_label(lbl: &str) -> bool {
    let low = lbl.trim().to_ascii_lowercase();
    low == "off" || low == "not ticked" || low == "iso off" || low == "invalid" || low == "disable"
}

fn is_on_label(lbl: &str) -> bool {
    let low = lbl.trim().to_ascii_lowercase();
    low == "on" || low == "ticked" || low == "iso on" || low == "valid" || low == "enable"
}

pub(crate) fn toggle_on_off_pair(s: &Setting) -> Option<(i64, i64)> {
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
    pub(crate) fn menu_time_code_user_bit_ui(
        &mut self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        block: &TimeCodeUserBitBlock,
        lines: &[Line],
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let HeadingSpec { depth, .. } = heading;
        let sum = block.collapsed_summary(self, ctx.active_rows);
        let sum_ref = sum.as_ref().map(|(t, a)| (t.as_str(), *a));
        if !self.menu_collapsible_heading_with_summary_ui(ui, heading, sum_ref, ctx) {
            return;
        }
        let MenuPanelCtx { tab, active_rows, current, moved, editable, foreign, actions, pick_item, .. } = &mut *ctx;
        let in_detail = tab.starts_with("__detail");
        let (active_rows, current, moved, editable, foreign) = (*active_rows, *current, *moved, *editable, *foreign);
        let actions: &mut Vec<Action> = actions;
        let pick_item: &mut Option<(String, String)> = pick_item;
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
                        .corner_radius(2.0)
                        .inner_margin(egui::Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            let rt = RichText::new(formatted.as_str()).monospace().strong();
                            let rt = if any_edited { rt.color(tone::edit(&v)) } else { rt.color(v.strong_text_color()) };
                            ui.label(rt);
                        });
                    if any_nonzero && all_editable {
                        let rb = ui.small_button("Reset").on_hover_text("Set all 4 fields to 00");
                        crate::window::widgets::record_detail_custom_widget(ui, in_detail, &rb);
                        if rb.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, rb.id) {
                            for &ri in &block.slots {
                                let s = &active_rows[ri][0];
                                actions.push(Action::Set(self.target, s.slot(), 0));
                            }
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
                        let lock_tip = self.inline_lock_hover(s, editable && !foreign);
                        let range = if can { self.edit_range(s) } else { None };

                        egui::Frame::new()
                            .fill(tone::boxed(&v))
                            .stroke(if sel && self.workspace_pane_focused(ui.ctx(), Focus::Items) { egui::Stroke::new(1.5_f32, tone::focus(&v)) } else { v.widgets.noninteractive.bg_stroke })
                            .corner_radius(2.0)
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
                                    if range.is_none() {
                                        crate::window::widgets::record_detail_custom_widget(ui, in_detail, &lr);
                                    }
                                    if lr.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, lr.id) {
                                        *pick_item = Some((s.name.clone(), s.key.clone()));
                                        if !in_detail {
                                            self.focus = Focus::Items;
                                        }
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
                                                let mb = ui.add_enabled(val - step >= lo, egui::Button::new("−").small());
                                                crate::window::widgets::record_detail_custom_widget(ui, in_detail, &mb);
                                                if mb.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, mb.id) {
                                                    actions.push(Action::Set(self.target, s.slot(), val - step));
                                                    if !in_detail {
                                                        *pick_item = Some((s.name.clone(), s.key.clone()));
                                                    }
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
                                                crate::window::widgets::record_detail_custom_edit(ui, in_detail, &te);
                                                hex_buf = hex_buf.to_ascii_uppercase();
                                                if te.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                                    if let Ok(parsed) = i64::from_str_radix(hex_buf.trim(), 16) {
                                                        let clamped = parsed.clamp(lo, hi);
                                                        if Some(clamped) != cur {
                                                            actions.push(Action::Set(self.target, s.slot(), clamped));
                                                            if !in_detail {
                                                                *pick_item = Some((s.name.clone(), s.key.clone()));
                                                            }
                                                        }
                                                    } else {
                                                        hex_buf = format!("{:02X}", val & 0xFF);
                                                    }
                                                }
                                                ui.ctx().data_mut(|d| d.insert_temp(buf_id, hex_buf));
                                                let pb = ui.add_enabled(val + step <= hi, egui::Button::new("+").small());
                                                crate::window::widgets::record_detail_custom_widget(ui, in_detail, &pb);
                                                if pb.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, pb.id) {
                                                    actions.push(Action::Set(self.target, s.slot(), val + step));
                                                    if !in_detail {
                                                        *pick_item = Some((s.name.clone(), s.key.clone()));
                                                    }
                                                }
                                            });
                                        } else {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 2.0;
                                                let mut next_v = val.clamp(lo, hi);
                                                let mut edited_here = false;
                                                let mb = ui.add_enabled(val - step >= lo, egui::Button::new("−").small());
                                                crate::window::widgets::record_detail_custom_widget(ui, in_detail, &mb);
                                                if mb.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, mb.id) {
                                                    next_v = (val - step).clamp(lo, hi);
                                                    edited_here = true;
                                                }
                                                let dv = egui::DragValue::new(&mut next_v)
                                                    .range(lo..=hi)
                                                    .speed(0.2)
                                                    .custom_formatter(|n, _| format!("{:02}", n.round() as i64));
                                                let dvr = ui.add(dv);
                                                edited_here |= dvr.changed();
                                                crate::window::widgets::record_detail_custom_edit(ui, in_detail, &dvr);
                                                let pb = ui.add_enabled(val + step <= hi, egui::Button::new("+").small());
                                                crate::window::widgets::record_detail_custom_widget(ui, in_detail, &pb);
                                                if pb.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, pb.id) {
                                                    next_v = (val + step).clamp(lo, hi);
                                                    edited_here = true;
                                                }
                                                if edited_here && Some(next_v) != cur {
                                                    actions.push(Action::Set(self.target, s.slot(), next_v));
                                                    if !in_detail {
                                                        *pick_item = Some((s.name.clone(), s.key.clone()));
                                                    }
                                                }
                                            });
                                        }
                                    } else {
                                        let disp = if block.is_user_bit {
                                            format!("{:02X}", val & 0xFF)
                                        } else {
                                            format!("{:02}", val)
                                        };
                                        let r = ui.label(RichText::new(disp).monospace().strong().color(tone::weak(&v)));
                                        if let Some(tip) = lock_tip.as_deref() {
                                            r.on_hover_text(tip);
                                        }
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
    pub(crate) fn menu_interval_bulb_ui(
        &mut self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        block: &IntervalBulbBlock,
        lines: &[Line],
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let HeadingSpec { depth, path, at, .. } = heading;
        let sum = block.collapsed_summary(self, ctx.active_rows);
        let sum_ref = sum.as_ref().map(|(t, a)| (t.as_str(), *a));
        if !self.menu_collapsible_heading_with_summary_ui(ui, heading, sum_ref, ctx) {
            return;
        }
        let master_on = block.toggle_is_on(self, ctx.active_rows).unwrap_or(true);
        let menu_shown_now = self.menu_shown();
        let (tab, gname, active_rows, current, moved, editable, foreign) = (ctx.tab, ctx.gname, ctx.active_rows, ctx.current, ctx.moved, ctx.editable, ctx.foreign);
        let in_detail = tab.starts_with("__detail");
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
                            let grey = self.grey(s, self.target, menu_shown_now.as_deref());
                            let row_dim = foreign || grey.dim;
                            let can_edit = editable && !foreign && self.shape_ok(s) && self.locked_why(s, self.target).is_none();
                            let lock_tip = self.inline_lock_hover(s, editable && !foreign);

                            let base_lbl = if edited { format!("{EDIT_MARK} {short}") } else { short.to_string() };
                            let mut rt = RichText::new(base_lbl).small();
                            if edited {
                                rt = rt.color(tone::edit(&v)).strong();
                            } else if row_dim {
                                if sel {
                                    rt = rt.color(tone::chosen_text(&v));
                                } else {
                                    rt = rt.color(tone::weak(&v));
                                }
                            }
                            let is_sec = matches!(fkind, IntervalFieldKind::StartTime | IntervalFieldKind::Interval | IntervalFieldKind::ExposureTime);
                            let lr = ui.horizontal(|ui| {
                                ui.set_min_height(row_h);
                                ui.selectable_label(sel, rt).on_hover_text(&s.name)
                            }).inner;
                            if lr.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, lr.id) {
                                *ctx.pick_item = Some((s.name.clone(), s.key.clone()));
                                if !in_detail {
                                    self.focus = Focus::Items;
                                }
                            }
                            if sel && moved {
                                lr.scroll_to_me(None);
                            }

                            let mut row_has_ctrl = false;
                            if is_sec {
                                if let (Some((lo, hi)), Some(cur_val)) = (self.edit_range(s), cur) {
                                    row_has_ctrl = can_edit;
                                    ui.horizontal(|ui| {
                                        ui.set_min_height(row_h);
                                        ui.push_id(&s.key, |ui| {
                                            ui.add_enabled_ui(can_edit, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 3.0;
                                                    let clamped_cur = cur_val.clamp(lo, hi);
                                                    let max_m = if hi > 60 { hi / 60 } else { 0 };
                                                    let mut mins = (clamped_cur / 60).clamp(0, max_m);
                                                    let sec_lo = if max_m == 0 { lo } else { 0 };
                                                    let sec_max = if max_m == 0 { hi } else { 59 };
                                                    let mut secs = (if max_m > 0 { clamped_cur % 60 } else { clamped_cur }).clamp(sec_lo, sec_max);
                                                    let mut edited_here = false;
                                                    if max_m > 0 {
                                                        let mut dm = ui.add(egui::DragValue::new(&mut mins).range(0..=max_m).speed(0.2).suffix(" m"));
                                                        if let Some(tip) = lock_tip.as_deref() {
                                                            dm = dm.on_disabled_hover_text(tip);
                                                        }
                                                        edited_here |= dm.changed();
                                                        crate::window::widgets::record_detail_custom_edit(ui, in_detail, &dm);
                                                        ui.label(RichText::new(":").monospace().weak());
                                                    }
                                                    let mut ds = ui.add(egui::DragValue::new(&mut secs).range(sec_lo..=sec_max).speed(0.25).suffix(" s"));
                                                    if let Some(tip) = lock_tip.as_deref() {
                                                        ds = ds.on_disabled_hover_text(tip);
                                                    }
                                                    edited_here |= ds.changed();
                                                    crate::window::widgets::record_detail_custom_edit(ui, in_detail, &ds);
                                                    let next_raw = if max_m > 0 {
                                                        mins.saturating_mul(60).saturating_add(secs)
                                                    } else {
                                                        secs
                                                    }.clamp(lo, hi);
                                                    let next_v = snap_to_step(next_raw, lo, hi, s.step.unwrap_or(1));
                                                    if max_m > 0 {
                                                        ui.label(RichText::new(format!("({})", format_mm_ss(cur_val))).small().color(tone::weak(&v)));
                                                    }
                                                    if edited_here && next_v != cur_val {
                                                        ctx.actions.push(Action::Set(self.target, s.slot(), next_v));
                                                        if !in_detail {
                                                            *ctx.pick_item = Some((s.name.clone(), s.key.clone()));
                                                        }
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
                                    row_has_ctrl = can_edit;
                                    ui.horizontal(|ui| {
                                        ui.set_min_height(row_h);
                                        ui.push_id(&s.key, |ui| {
                                            ui.add_enabled_ui(can_edit, |ui| {
                                                let mut v_edit = cur_val.clamp(lo, hi);
                                                let mut edited_here = false;
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 4.0;
                                                    let mut ds = ui.add(egui::DragValue::new(&mut v_edit).range(lo..=hi).speed(0.5));
                                                    if let Some(tip) = lock_tip.as_deref() {
                                                        ds = ds.on_disabled_hover_text(tip);
                                                    }
                                                    edited_here |= ds.changed();
                                                    crate::window::widgets::record_detail_custom_edit(ui, in_detail, &ds);
                                                    ui.label(RichText::new("shots").small().color(tone::weak(&v)));
                                                });
                                                let next_v = snap_to_step(v_edit, lo, hi, s.step.unwrap_or(1));
                                                if edited_here && next_v != cur_val {
                                                    ctx.actions.push(Action::Set(self.target, s.slot(), next_v));
                                                    if !in_detail {
                                                        *ctx.pick_item = Some((s.name.clone(), s.key.clone()));
                                                    }
                                                }
                                            });
                                        });
                                    });
                                } else {
                                    ui.label(RichText::new(Self::describe(s, cur)).small().color(tone::weak(&v)));
                                }
                            } else {
                                row_has_ctrl = self.draw_panel_choice_cell(ui, ("iv_c", ri, 0), ri, foreign, ctx);
                            }
                            if !row_has_ctrl {
                                crate::window::widgets::record_detail_custom_widget(ui, in_detail, &lr);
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
                            .corner_radius(2.0)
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
    pub(crate) fn menu_reg_flash_ui(
        &mut self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        block: &RegFlashBlock,
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let HeadingSpec { depth, .. } = heading;
        let sum = block.collapsed_summary(self, ctx.active_rows);
        let sum_ref = sum.as_ref().map(|(t, a)| (t.as_str(), *a));
        if !self.menu_collapsible_heading_with_summary_ui(ui, heading, sum_ref, ctx) {
            return;
        }
        let (active_rows, current, foreign) = (ctx.active_rows, ctx.current, ctx.foreign);
        let in_detail = ctx.tab.starts_with("__detail");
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
                    .corner_radius(2.0)
                    .inner_margin(egui::Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        let has_ss_row = block.ss_toggle.is_some() || block.ss_min.is_some() || block.ss_max.is_some();
                        let has_iso_row = block.iso_toggle.is_some() || block.flash_iso.is_some() || block.iso_min.is_some() || block.iso_max.is_some();
                        if has_ss_row {
                            let ss_off = block.ss_toggle.is_some() && !ss_on;
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                if let Some(ri) = block.ss_toggle {
                                    self.draw_reg_flash_toggle(ui, ri, "Shutter Speed Range", ctx);
                                } else {
                                    ui.label(RichText::new("Shutter Speed Range").small().strong());
                                }
                                if let Some(min_ri) = block.ss_min {
                                    let min_s = &active_rows[min_ri][0];
                                    let lbl_rt = if ss_off { RichText::new("Min:").small().weak() } else { RichText::new("Min:").small().color(tone::weak(&v)) };
                                    let lbl_resp = if !ss_off {
                                        let r = ui.selectable_label(current == Some(min_ri), lbl_rt.clone()).on_hover_text(&min_s.name);
                                        if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id) {
                                            *ctx.pick_item = Some((min_s.name.clone(), min_s.key.clone()));
                                            if !in_detail {
                                                self.focus = Focus::Items;
                                            }
                                        }
                                        Some(r)
                                    } else {
                                        ui.label(lbl_rt).on_hover_text("Enable Shutter Speed Range to edit");
                                        None
                                    };
                                    let enabled = self.draw_panel_choice_cell_styled(ui, ("rf_ss_min", min_ri, 0), min_ri, foreign || ss_off, foreign || ss_off, ctx);
                                    if !enabled {
                                        if let Some(r) = lbl_resp {
                                            crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
                                        }
                                    }
                                }
                                if let Some(max_ri) = block.ss_max {
                                    let max_s = &active_rows[max_ri][0];
                                    let lbl_rt = if ss_off { RichText::new("Max:").small().weak() } else { RichText::new("Max:").small().color(tone::weak(&v)) };
                                    let lbl_resp = if !ss_off {
                                        let r = ui.selectable_label(current == Some(max_ri), lbl_rt.clone()).on_hover_text(&max_s.name);
                                        if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id) {
                                            *ctx.pick_item = Some((max_s.name.clone(), max_s.key.clone()));
                                            if !in_detail {
                                                self.focus = Focus::Items;
                                            }
                                        }
                                        Some(r)
                                    } else {
                                        ui.label(lbl_rt).on_hover_text("Enable Shutter Speed Range to edit");
                                        None
                                    };
                                    let enabled = self.draw_panel_choice_cell_styled(ui, ("rf_ss_max", max_ri, 1), max_ri, foreign || ss_off, foreign || ss_off, ctx);
                                    if !enabled {
                                        if let Some(r) = lbl_resp {
                                            crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
                                        }
                                    }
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
                                    self.draw_reg_flash_toggle(ui, ri, "ISO", ctx);
                                } else {
                                    ui.label(RichText::new("ISO").small().strong());
                                }
                                if let Some(f_ri) = block.flash_iso {
                                    let fs = &active_rows[f_ri][0];
                                    let lbl_rt = if iso_off { RichText::new("Value:").small().weak() } else { RichText::new("Value:").small().color(tone::weak(&v)) };
                                    let lbl_resp = if !iso_off {
                                        let r = ui.selectable_label(current == Some(f_ri), lbl_rt.clone()).on_hover_text(&fs.name);
                                        if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id) {
                                            *ctx.pick_item = Some((fs.name.clone(), fs.key.clone()));
                                            if !in_detail {
                                                self.focus = Focus::Items;
                                            }
                                        }
                                        Some(r)
                                    } else {
                                        ui.label(lbl_rt).on_hover_text("Enable ISO to edit");
                                        None
                                    };
                                    let enabled = self.draw_panel_choice_cell_styled(ui, ("rf_iso", f_ri, 0), f_ri, foreign || iso_off, foreign || iso_off, ctx);
                                    if !enabled {
                                        if let Some(r) = lbl_resp {
                                            crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
                                        }
                                    }
                                }
                                if let Some(min_ri) = block.iso_min {
                                    let min_s = &active_rows[min_ri][0];
                                    let off_range = iso_off || !iso_is_auto;
                                    let lbl_rt = if off_range { RichText::new("AUTO Min:").small().weak() } else { RichText::new("AUTO Min:").small().color(tone::weak(&v)) };
                                    let lbl_resp = if !off_range {
                                        let r = ui.selectable_label(current == Some(min_ri), lbl_rt.clone()).on_hover_text(&min_s.name);
                                        if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id) {
                                            *ctx.pick_item = Some((min_s.name.clone(), min_s.key.clone()));
                                            if !in_detail {
                                                self.focus = Focus::Items;
                                            }
                                        }
                                        Some(r)
                                    } else {
                                        ui.label(lbl_rt).on_hover_text("Enable ISO and select ISO AUTO to edit");
                                        None
                                    };
                                    let enabled = self.draw_panel_choice_cell_styled(ui, ("rf_iso_min", min_ri, 1), min_ri, foreign || off_range, foreign || off_range, ctx);
                                    if !enabled {
                                        if let Some(r) = lbl_resp {
                                            crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
                                        }
                                    }
                                }
                                if let Some(max_ri) = block.iso_max {
                                    let max_s = &active_rows[max_ri][0];
                                    let off_range = iso_off || !iso_is_auto;
                                    let lbl_rt = if off_range { RichText::new("Max:").small().weak() } else { RichText::new("Max:").small().color(tone::weak(&v)) };
                                    let lbl_resp = if !off_range {
                                        let r = ui.selectable_label(current == Some(max_ri), lbl_rt.clone()).on_hover_text(&max_s.name);
                                        if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id) {
                                            *ctx.pick_item = Some((max_s.name.clone(), max_s.key.clone()));
                                            if !in_detail {
                                                self.focus = Focus::Items;
                                            }
                                        }
                                        Some(r)
                                    } else {
                                        ui.label(lbl_rt).on_hover_text("Enable ISO and select ISO AUTO to edit");
                                        None
                                    };
                                    let enabled = self.draw_panel_choice_cell_styled(ui, ("rf_iso_max", max_ri, 2), max_ri, foreign || off_range, foreign || off_range, ctx);
                                    if !enabled {
                                        if let Some(r) = lbl_resp {
                                            crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
                                        }
                                    }
                                }
                            });
                        }
                        if ctx.editable
                            && !foreign
                            && [block.ss_min, block.ss_max, block.flash_iso, block.iso_min, block.iso_max]
                                .into_iter()
                                .flatten()
                                .any(|ri| self.is_unproved_unlockable(&active_rows[ri][0], self.target))
                        {
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.label(RichText::new("Shutter Speed Range & ISO values haven't been camera-proved on this body yet (view-only by default).").small().color(tone::note(&v)));
                                let ub = ui.small_button("Unlock unverified settings")
                                    .on_hover_text("Allow editing unproved settings in this file (Save and Write to camera still flag unchecked values)");
                                crate::window::widgets::record_detail_custom_widget(ui, in_detail, &ub);
                                if ub.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, ub.id) {
                                    self.unlock_unproved_req.set(true);
                                }
                            });
                        }
                    });

                for &ri in &block.extra_rows {
                    let s = &active_rows[ri][0];
                    ui.horizontal(|ui| {
                        let r = ui.selectable_label(current == Some(ri), RichText::new(&s.name).small());
                        if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id) {
                            *ctx.pick_item = Some((s.name.clone(), s.key.clone()));
                            if !in_detail {
                                self.focus = Focus::Items;
                            }
                        }
                        let enabled = self.draw_panel_choice_cell(ui, ("rf_ext", ri, 0), ri, foreign, ctx);
                        if !enabled {
                            crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
                        }
                    });
                }
                if self.expert_hidden_settings() && !block.expert_rows.is_empty() {
                    for &ri in &block.expert_rows {
                        ui.label(RichText::new(&active_rows[ri][0].name).small().weak());
                    }
                }
            });
    }

    fn draw_reg_flash_toggle(
        &self,
        ui: &mut egui::Ui,
        ri: usize,
        title: &str,
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let MenuPanelCtx { tab, active_rows, current, moved, editable, foreign, actions, pick_item, .. } = &mut *ctx;
        let in_detail = tab.starts_with("__detail");
        let (current, moved, editable, foreign) = (*current, *moved, *editable, *foreign);
        let actions: &mut Vec<Action> = actions;
        let pick_item: &mut Option<(String, String)> = pick_item;
        let v = ui.visuals().clone();
        let s = &active_rows[ri][0];
        let cur = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
        let edited = active_rows[ri].iter().any(|l| self.changed(l));
        let sel = current == Some(ri);
        let can = editable && !foreign && self.shape_ok(s) && self.locked_why(s, self.target).is_none();
        let lock_tip = self.inline_lock_hover(s, editable && !foreign);
        if let Some((on_v, off_v)) = toggle_on_off_pair(s) {
            let mut chk = cur == Some(on_v);
            let lbl = if edited { format!("{EDIT_MARK} {title}") } else { title.to_string() };
            let mut rt = RichText::new(lbl).small().strong();
            if edited {
                rt = rt.color(tone::edit(&v));
            }
            let mut resp = egui::Frame::new()
                .fill(if sel { v.selection.bg_fill } else { egui::Color32::TRANSPARENT })
                .corner_radius(2.0)
                .inner_margin(egui::Margin::symmetric(4, 1))
                .show(ui, |ui| {
                    let rt = if sel { rt.color(tone::chosen_text(&v)) } else { rt };
                    ui.add_enabled(can, egui::Checkbox::new(&mut chk, rt)).on_hover_text(&s.name)
                })
                .inner;
            if let Some(tip) = lock_tip.as_deref() {
                resp = resp.on_disabled_hover_text(tip);
            }
            crate::window::widgets::record_detail_custom_widget(ui, in_detail, &resp);
            if resp.changed() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, resp.id) {
                if !resp.changed() {
                    chk = !chk;
                }
                actions.push(Action::Set(self.target, s.slot(), if chk { on_v } else { off_v }));
                *pick_item = Some((s.name.clone(), s.key.clone()));
            }
            if !can && in_detail {
                let insp = ui.selectable_label(sel, RichText::new("?").small().weak()).on_hover_text(&s.name);
                crate::window::widgets::record_detail_custom_widget(ui, true, &insp);
                if insp.clicked() || crate::window::widgets::take_detail_custom_activate(ui, true, insp.id) {
                    *pick_item = Some((s.name.clone(), s.key.clone()));
                }
            }
            if sel && moved {
                resp.scroll_to_me(None);
            }
        }
    }
}

pub(crate) struct BrightnessBlock {
    pub(crate) setup_idx: usize,
    pub(crate) manual_idx: usize,
    pub(crate) expert_rows: Vec<usize>,
}

impl BrightnessBlock {
    fn is_manual(&self, app: &App, active_rows: &[Vec<Setting>]) -> bool {
        let s = &active_rows[self.setup_idx][0];
        let v = app.doc.as_ref().and_then(|d| d.value(app.target, s.slot()));
        App::describe(s, v).trim().eq_ignore_ascii_case("manual")
    }

    pub(crate) fn visible_rows(&self, app: &App, active_rows: &[Vec<Setting>]) -> Vec<usize> {
        let manual_edited = active_rows[self.manual_idx].iter().any(|l| app.changed(l));
        if self.is_manual(app, active_rows) || manual_edited {
            vec![self.setup_idx, self.manual_idx]
        } else {
            vec![self.setup_idx]
        }
    }
}

pub(crate) fn brightness_block(
    lines: &[Line],
    rows: &[Vec<Setting>],
    start_li: usize,
) -> Option<(usize, BrightnessBlock)> {
    let Line::Heading { label, depth: 0, .. } = lines.get(start_li)? else {
        return None;
    };
    if label != "Monitor Brightness" && label != "Viewfinder Bright." {
        return None;
    }
    let end_li = heading_span(lines, start_li)?;
    let mut setup_idx = None;
    let mut manual_idx = None;
    let mut expert_rows = Vec::new();
    for l in &lines[start_li + 1..end_li] {
        let Line::Row { index, .. } = l else { continue };
        let s = &rows[*index][0];
        if App::expert_only(s) {
            expert_rows.push(*index);
            continue;
        }
        let last = s.row.last().map(String::as_str).unwrap_or("");
        if last == "Brightness Setup" || (s.values.len() == 2 && s.values.iter().any(|(_, l)| l.eq_ignore_ascii_case("Manual"))) {
            setup_idx = Some(*index);
        } else if last == "Manual Brightness" || s.values.iter().any(|(_, l)| l == "±0" || l == "+2") {
            manual_idx = Some(*index);
        }
    }
    Some((end_li, BrightnessBlock { setup_idx: setup_idx?, manual_idx: manual_idx?, expert_rows }))
}

impl App {
    pub(crate) fn menu_brightness_ui(
        &mut self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        block: &BrightnessBlock,
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let HeadingSpec { depth, path, at, .. } = heading;
        let is_man = block.is_manual(self, ctx.active_rows);
        let setup_s = &ctx.active_rows[block.setup_idx][0];
        let man_s = &ctx.active_rows[block.manual_idx][0];
        let setup_val = self.doc.as_ref().and_then(|d| d.value(self.target, setup_s.slot()));
        let man_val = self.doc.as_ref().and_then(|d| d.value(self.target, man_s.slot()));
        let setup_lbl = Self::describe(setup_s, setup_val);
        let summary = if is_man {
            format!("Manual · {}", Self::describe(man_s, man_val))
        } else {
            setup_lbl
        };
        if !self.menu_collapsible_heading_with_summary_ui(ui, heading, Some((&summary, is_man)), ctx) {
            return;
        }
        let in_detail = ctx.tab.starts_with("__detail");
        let fold_id = menu_rows::fold_id(path, at);
        let indent = INDENT * (depth + 1) as f32;
        let vis = block.visible_rows(self, ctx.active_rows);
        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 2, bottom: 4 })
            .show(ui, |ui| {
                egui::Grid::new(("menu_bright_grid", ctx.tab, ctx.gname, &fold_id, self.target))
                    .num_columns(2)
                    .spacing([14.0, 4.0])
                    .show(ui, |ui| {
                        for ri in vis {
                            let s = &ctx.active_rows[ri][0];
                            let is_setup = ri == block.setup_idx;
                            let lbl = if is_setup { "Brightness Setup" } else { "Manual Brightness" };
                            let edited = ctx.active_rows[ri].iter().any(|l| self.changed(l));
                            let mut rt = RichText::new(if edited { format!("{EDIT_MARK} {lbl}") } else { lbl.to_string() }).small();
                            if edited {
                                rt = rt.color(tone::edit(ui.visuals())).strong();
                            }
                            let r = ui.selectable_label(ctx.current == Some(ri), rt);
                            if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id) {
                                *ctx.pick_item = Some((s.name.clone(), s.key.clone()));
                                if !in_detail {
                                    self.focus = Focus::Items;
                                }
                            }
                            let enabled = self.draw_panel_choice_cell(ui, ("bright_cell", ri, usize::from(is_setup)), ri, ctx.foreign, ctx);
                            if !enabled {
                                crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
                            }
                            ui.end_row();
                        }
                    });
                if self.expert_hidden_settings() && !block.expert_rows.is_empty() {
                    for &ri in &block.expert_rows {
                        let s = &ctx.active_rows[ri][0];
                        let r = ui.selectable_label(ctx.current == Some(ri), RichText::new(&s.name).small().weak());
                        crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
                        if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id) {
                            *ctx.pick_item = Some((s.name.clone(), s.key.clone()));
                            if !in_detail {
                                self.focus = Focus::Items;
                            }
                        }
                    }
                }
            });
    }
}

mod overlays;
pub(crate) use overlays::*;

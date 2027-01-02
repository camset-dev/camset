//! Camera-style image quality (Standard vs split-slot recording) and
//! active-codec movie / S&Q / time-lapse panels with live speed readout.
//!
//! All detection relies strictly on declarative `camera.ui` metadata (decision 20).

use crate::*;

use crate::pages::menu_view::{heading_span, ROW_INDENT as INDENT};
use camset_editor::schema::{CameraUi, CodecFormatSpec, CodecGroupSpec, ImageQualityRowSpec, ImageQualityUiSpec};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IqCol {
    Standard,
    Slot1,
    Slot2,
}

type MainIqResolved = (bool, Vec<(Setting, String, IqCol)>);

#[derive(Clone)]
pub(crate) struct IqMatrixRow {
    pub(crate) label: String,
    pub(crate) std_idx: Option<usize>,
    pub(crate) s1_idx: Option<usize>,
    pub(crate) s2_idx: Option<usize>,
    pub(crate) gate: String,
    pub(crate) raw_values: Vec<i64>,
    pub(crate) jh_values: Vec<i64>,
    pub(crate) slot_raw_values: Vec<i64>,
    pub(crate) slot_jh_values: Vec<i64>,
}

pub(crate) struct ImageQualityBlock {
    pub(crate) rec_media: Option<Setting>,
    pub(crate) rec_media_heading: Option<String>,
    pub(crate) has_dual_slots: bool,
    pub(crate) jh_switch_idx: Option<usize>,
    pub(crate) jh_heif_values: Vec<i64>,
    pub(crate) rows: Vec<IqMatrixRow>,
    pub(crate) expert_rows: Vec<usize>,
    pub(crate) extra_lines: Vec<usize>,
}

pub(crate) struct RecMediaBlock {
    pub(crate) row_indices: Vec<usize>,
    pub(crate) expert_rows: Vec<usize>,
    pub(crate) still_key: Option<String>,
    pub(crate) movie_key: Option<String>,
}

pub(crate) fn iq_row_for_key<'a>(ui: &'a ImageQualityUiSpec, key: &str) -> Option<(&'a ImageQualityRowSpec, IqCol)> {
    for r in &ui.rows {
        if r.standard_key.as_deref() == Some(key) {
            return Some((r, IqCol::Standard));
        }
        if r.slot1_key.as_deref() == Some(key) {
            return Some((r, IqCol::Slot1));
        }
        if r.slot2_key.as_deref() == Some(key) {
            return Some((r, IqCol::Slot2));
        }
    }
    None
}

pub(crate) fn iq_setting_info<'a>(ui: &'a ImageQualityUiSpec, s: &Setting) -> Option<(&'a ImageQualityRowSpec, IqCol, bool)> {
    if let Some((r, col)) = iq_row_for_key(ui, &s.key) {
        return Some((r, col, false));
    }
    if let Some(orig_key) = s.copy_of.as_deref() {
        if let Some((r, col)) = iq_row_for_key(ui, orig_key) {
            return Some((r, col, true));
        }
    }
    None
}

pub(crate) fn iq_file_format_row(ui: &ImageQualityUiSpec) -> Option<&ImageQualityRowSpec> {
    ui.rows.iter().find(|r| !r.raw_values.is_empty() || !r.jh_values.is_empty()).or_else(|| ui.rows.first())
}

pub(crate) fn iq_col_raw_jh(fr: &ImageQualityRowSpec, col: IqCol) -> (&[i64], &[i64]) {
    match col {
        IqCol::Slot1 | IqCol::Slot2
            if !fr.slot_raw_values.is_empty() || !fr.slot_jh_values.is_empty() =>
        {
            (&fr.slot_raw_values, &fr.slot_jh_values)
        }
        _ => (&fr.raw_values, &fr.jh_values),
    }
}

pub(crate) fn iq_row_gates(fmt_row: Option<&ImageQualityRowSpec>, col: IqCol, fmt_val: Option<i64>) -> (bool, bool) {
    let (Some(fr), Some(v)) = (fmt_row, fmt_val) else {
        return (true, true);
    };
    let (raw_vs, jh_vs) = iq_col_raw_jh(fr, col);
    if raw_vs.is_empty() && jh_vs.is_empty() {
        return (true, true);
    }
    (raw_vs.contains(&v), jh_vs.contains(&v))
}

pub(crate) fn iq_is_heif(ui: &ImageQualityUiSpec, sw_val: Option<i64>) -> Option<bool> {
    let v = sw_val?;
    if !ui.jh_heif_values.is_empty() {
        Some(ui.jh_heif_values.contains(&v))
    } else {
        None
    }
}

pub(crate) fn iq_has_separate_jh(ui: &ImageQualityUiSpec) -> bool {
    let has_jpeg = ui.rows.iter().any(|r| r.gate.as_deref() == Some("jpeg"));
    let has_heif = ui.rows.iter().any(|r| r.gate.as_deref() == Some("heif"));
    has_jpeg && has_heif
}

pub(crate) fn iq_is_dual_slot(ui: &ImageQualityUiSpec) -> bool {
    ui.rows.iter().any(|r| r.standard_key.is_some())
        && ui.rows.iter().any(|r| r.slot1_key.is_some() || r.slot2_key.is_some())
}

fn iq_gate_matches(gate: &str, raw_ok: bool, jh_ok: bool, any_jpeg: bool, any_heif: bool, separate_jh: bool) -> bool {
    match gate {
        "raw" => raw_ok,
        "jh" => jh_ok,
        "jpeg" => jh_ok && (!separate_jh || any_jpeg || !any_heif),
        "heif" => jh_ok && (!separate_jh || any_heif || !any_jpeg),
        _ => true,
    }
}

fn is_rec_media_still(s: &Setting, still_key: Option<&str>) -> bool {
    still_key == Some(s.key.as_str())
}

fn is_rec_media_movie(s: &Setting, movie_key: Option<&str>) -> bool {
    movie_key == Some(s.key.as_str())
}

pub(crate) fn rec_media_block(
    lines: &[Line],
    rows: &[Vec<Setting>],
    start_li: usize,
    ui_spec: Option<&CameraUi>,
) -> Option<(usize, RecMediaBlock)> {
    let iq = ui_spec?.image_quality.as_ref()?;
    let rm_head = iq.rec_media_heading.as_deref()?;
    let Line::Heading { label, depth: 0, .. } = lines.get(start_li)? else {
        return None;
    };
    if label != rm_head {
        return None;
    }
    let mut end_li = heading_span(lines, start_li)?;
    while matches!(lines.get(end_li), Some(Line::Heading { label, depth: 0, .. }) if label == rm_head) {
        end_li = heading_span(lines, end_li)?;
    }
    let mut row_indices = Vec::new();
    let mut expert_rows = Vec::new();
    for line in lines.iter().take(end_li).skip(start_li + 1) {
        let Line::Row { index, .. } = line else { continue };
        let s = &rows[*index][0];
        if App::expert_only(s) {
            if !expert_rows.contains(index) {
                expert_rows.push(*index);
            }
            continue;
        }
        if !row_indices.contains(index) {
            row_indices.push(*index);
        }
    }
    if row_indices.is_empty() {
        return None;
    }
    row_indices.sort_by_key(|&ri| {
        let k = rows[ri][0].key.as_str();
        iq.rec_media_keys.iter().position(|rk| rk == k).unwrap_or(iq.rec_media_keys.len())
    });
    Some((
        end_li,
        RecMediaBlock {
            row_indices,
            expert_rows,
            still_key: iq.rec_media_still_key.clone(),
            movie_key: iq.rec_media_movie_key.clone(),
        },
    ))
}

pub(crate) fn iq_standard_label(iq: Option<&ImageQualityUiSpec>) -> &str {
    iq.and_then(|spec| spec.standard_label.as_deref()).unwrap_or("Primary")
}

pub(crate) fn iq_slot1_label<'a>(iq: Option<&'a ImageQualityUiSpec>, rm: Option<&'a Setting>) -> &'a str {
    iq.and_then(|spec| spec.slot1_label.as_deref())
        .or_else(|| rm.and_then(|r| iq?.slot1_value.and_then(|v| r.label_for(v))))
        .unwrap_or("1")
}

pub(crate) fn iq_slot2_label<'a>(iq: Option<&'a ImageQualityUiSpec>, rm: Option<&'a Setting>) -> &'a str {
    iq.and_then(|spec| spec.slot2_label.as_deref())
        .or_else(|| rm.and_then(|r| iq?.slot2_value.and_then(|v| r.label_for(v))))
        .unwrap_or("2")
}

pub(crate) fn iq_simult_label<'a>(iq: Option<&'a ImageQualityUiSpec>, rm: Option<&'a Setting>) -> &'a str {
    iq.and_then(|spec| spec.simult_label.as_deref())
        .or_else(|| rm.and_then(|r| iq?.simult_value.and_then(|v| r.label_for(v))))
        .unwrap_or("1 & 2")
}

pub(crate) fn non_sort_iq_col_header<'a>(
    rm_val: Option<i64>,
    iq: Option<&'a ImageQualityUiSpec>,
    rm: Option<&'a Setting>,
    show_all: bool,
) -> &'a str {
    if show_all {
        return iq_standard_label(iq);
    }
    match (rm_val, iq) {
        (Some(v), Some(spec)) if spec.slot1_value == Some(v) => iq_slot1_label(iq, rm),
        (Some(v), Some(spec)) if spec.slot2_value == Some(v) => iq_slot2_label(iq, rm),
        (Some(v), Some(spec)) if spec.simult_value == Some(v) => iq_simult_label(iq, rm),
        _ => "Value",
    }
}

pub(crate) fn image_quality_block(
    lines: &[Line],
    rows: &[Vec<Setting>],
    rec_media: Option<Setting>,
    start_li: usize,
    ui_spec: Option<&CameraUi>,
) -> Option<(usize, ImageQualityBlock)> {
    let iq = ui_spec?.image_quality.as_ref()?;
    let iq_head = iq.heading.as_deref()?;
    let Line::Heading { label, depth: 0, .. } = lines.get(start_li)? else {
        return None;
    };
    if label != iq_head {
        return None;
    }
    let end_li = heading_span(lines, start_li)?;
    let mut matrix_rows: Vec<IqMatrixRow> = iq.rows.iter().map(|r| IqMatrixRow {
        label: r.label.clone(),
        std_idx: None,
        s1_idx: None,
        s2_idx: None,
        gate: r.gate.clone().unwrap_or_else(|| "always".to_string()),
        raw_values: r.raw_values.clone(),
        jh_values: r.jh_values.clone(),
        slot_raw_values: r.slot_raw_values.clone(),
        slot_jh_values: r.slot_jh_values.clone(),
    }).collect();
    let mut expert_rows = Vec::new();
    let mut extra_lines = Vec::new();
    let (mut std_cnt, mut s1_cnt, mut s2_cnt) = (0usize, 0usize, 0usize);

    for (li, line) in lines.iter().enumerate().take(end_li).skip(start_li + 1) {
        let Line::Row { index, .. } = line else {
            if !matches!(line, Line::Heading { .. }) {
                extra_lines.push(li);
            }
            continue;
        };
        let s = &rows[*index][0];
        if App::expert_only(s) {
            expert_rows.push(*index);
            continue;
        }
        let Some((spec_row, col)) = iq_row_for_key(iq, &s.key) else {
            extra_lines.push(li);
            continue;
        };
        let Some(pos) = matrix_rows.iter().position(|r| r.label == spec_row.label) else {
            extra_lines.push(li);
            continue;
        };
        let slot = &mut matrix_rows[pos];
        match col {
            IqCol::Standard if slot.std_idx.is_none() => {
                slot.std_idx = Some(*index);
                std_cnt += 1;
            }
            IqCol::Slot1 if slot.s1_idx.is_none() => {
                slot.s1_idx = Some(*index);
                s1_cnt += 1;
            }
            IqCol::Slot2 if slot.s2_idx.is_none() => {
                slot.s2_idx = Some(*index);
                s2_cnt += 1;
            }
            _ => extra_lines.push(li),
        }
    }
    matrix_rows.retain(|r| r.std_idx.is_some() || r.s1_idx.is_some() || r.s2_idx.is_some());
    let has_dual_slots = std_cnt >= 2 && s1_cnt >= 2 && s2_cnt >= 2;
    let is_single_slot = std_cnt >= 3 && s1_cnt == 0 && s2_cnt == 0;
    if !has_dual_slots && !is_single_slot {
        return None;
    }

    let jh_switch_idx = iq.jh_switch_key.as_deref().and_then(|sk| {
        rows.iter().position(|r| !App::expert_only(&r[0]) && r[0].key == sk)
    });

    Some((
        end_li,
        ImageQualityBlock {
            rec_media: if has_dual_slots { rec_media } else { None },
            rec_media_heading: iq.rec_media_heading.clone(),
            has_dual_slots,
            jh_switch_idx,
            jh_heif_values: iq.jh_heif_values.clone(),
            rows: matrix_rows,
            expert_rows,
            extra_lines,
        },
    ))
}

pub(crate) fn single_slot_image_quality_block(
    lines: &[Line],
    rows: &[Vec<Setting>],
    start_li: usize,
    ui_spec: Option<&CameraUi>,
) -> Option<(usize, ImageQualityBlock)> {
    let iq = ui_spec?.image_quality.as_ref()?;
    if iq.heading.is_some() || iq.rows.is_empty() {
        return None;
    }
    let Line::Row { index: first_idx, depth: 0 } = lines.get(start_li)? else {
        return None;
    };
    let first_s = &rows[*first_idx][0];
    let first_key = iq.rows.first()?.standard_key.as_deref()?;
    if App::expert_only(first_s) || first_s.key != first_key {
        return None;
    }
    let mut matrix_rows: Vec<IqMatrixRow> = Vec::new();
    let mut expert_rows = Vec::new();
    let mut end_li = start_li;
    while end_li < lines.len() {
        let Line::Row { index, depth: 0 } = &lines[end_li] else {
            break;
        };
        let s = &rows[*index][0];
        if App::expert_only(s) {
            if iq_setting_info(iq, s).is_some() {
                expert_rows.push(*index);
                end_li += 1;
                continue;
            }
            break;
        }
        let Some((spec_row, IqCol::Standard)) = iq_row_for_key(iq, &s.key) else {
            break;
        };
        if spec_row.standard_key.as_deref() == Some(first_key) && !matrix_rows.is_empty() {
            break;
        }
        if !matrix_rows.iter().any(|r| r.label == spec_row.label) {
            matrix_rows.push(IqMatrixRow {
                label: spec_row.label.clone(),
                std_idx: Some(*index),
                s1_idx: None,
                s2_idx: None,
                gate: spec_row.gate.clone().unwrap_or_else(|| "always".to_string()),
                raw_values: spec_row.raw_values.clone(),
                jh_values: spec_row.jh_values.clone(),
                slot_raw_values: spec_row.slot_raw_values.clone(),
                slot_jh_values: spec_row.slot_jh_values.clone(),
            });
        }
        end_li += 1;
    }
    if matrix_rows.len() < 3 {
        return None;
    }
    let jh_switch_idx = iq.jh_switch_key.as_deref().and_then(|sk| {
        rows.iter().position(|r| !App::expert_only(&r[0]) && r[0].key == sk)
    });
    Some((
        end_li,
        ImageQualityBlock {
            rec_media: None,
            rec_media_heading: iq.rec_media_heading.clone(),
            has_dual_slots: false,
            jh_switch_idx,
            jh_heif_values: iq.jh_heif_values.clone(),
            rows: matrix_rows,
            expert_rows,
            extra_lines: Vec::new(),
        },
    ))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum CodecKind {
    Movie,
    Sq,
    Timelapse,
}

impl CodecKind {
    pub(crate) fn from_str(s: &str) -> Self {
        match s {
            "sq" => Self::Sq,
            "timelapse" => Self::Timelapse,
            _ => Self::Movie,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum CodecRowKind {
    RecFrameRate,
    CaptureFrameRate,
    IntervalTime,
    RecordSetting,
    Other,
}

pub(crate) struct CodecEntry {
    pub(crate) row_idx: usize,
    pub(crate) kind: CodecRowKind,
    pub(crate) key: String,
}

pub(crate) struct CodecSettingsBlock {
    pub(crate) kind: CodecKind,
    pub(crate) file_format_idx: usize,
    pub(crate) capture_fps_by_value: std::collections::BTreeMap<String, f64>,
    pub(crate) interval_sec_by_value: std::collections::BTreeMap<String, f64>,
    pub(crate) formats: Vec<CodecFormatSpec>,
    pub(crate) entries: Vec<CodecEntry>,
    pub(crate) expert_rows: Vec<usize>,
    pub(crate) extra_lines: Vec<usize>,
}

pub(crate) fn codec_row_kind_for(cg: &CodecGroupSpec, s: &Setting) -> CodecRowKind {
    let k = s.key.as_str();
    let in_fps = cg.formats.iter().any(|f| f.fps_key.as_deref() == Some(k) || f.playback_fps_key.as_deref() == Some(k));
    if in_fps {
        return CodecRowKind::RecFrameRate;
    }
    let in_cap = cg.formats.iter().any(|f| f.capture_fps_key.as_deref() == Some(k));
    if in_cap {
        return CodecRowKind::CaptureFrameRate;
    }
    let in_rs = cg.formats.iter().any(|f| {
        f.record_setting_key.as_deref() == Some(k)
            || f.record_setting_by_rate.iter().any(|r| r.key == k)
    });
    if in_rs {
        return CodecRowKind::RecordSetting;
    }
    if cg.capture_fps_key.as_deref() == Some(k) {
        return CodecRowKind::CaptureFrameRate;
    }
    if cg.interval_key.as_deref() == Some(k) {
        return CodecRowKind::IntervalTime;
    }
    CodecRowKind::Other
}

pub(crate) fn codec_active_keys_for_format(
    cg: &CodecGroupSpec,
    ff_val: Option<i64>,
    read_val: impl Fn(&str) -> Option<i64>,
) -> (Option<String>, Option<String>, Option<String>) {
    let Some(v) = ff_val else {
        return (None, None, None);
    };
    let Some(fmt) = cg.formats.iter().find(|f| f.match_values.contains(&v)) else {
        return (None, None, None);
    };
    let rec_key = fmt.fps_key.clone().or_else(|| fmt.playback_fps_key.clone());
    let cap_key = fmt.capture_fps_key.clone();
    let rec_val = rec_key.as_deref().and_then(&read_val);
    let rs_key = rec_val
        .and_then(|rv| fmt.record_setting_by_rate.iter().find(|r| r.fps_values.contains(&rv)).map(|r| r.key.clone()))
        .or_else(|| fmt.record_setting_key.clone());
    (rec_key, cap_key, rs_key)
}

#[cfg(test)]
pub(crate) fn parse_nominal_fps(label: &str) -> Option<f64> {
    let core = label.split("  [").next().unwrap_or(label).trim().to_ascii_lowercase();
    if core.is_empty() || core == "-" || core == "—" {
        return None;
    }
    let normalized = core.replace("24 00p", "24.00p");
    let num_str = normalized.strip_suffix("fps").or_else(|| normalized.strip_suffix('p'))?.trim();
    let raw: f64 = num_str.parse().ok()?;
    if raw <= 0.0 {
        return None;
    }
    let nominal = if (raw - 23.98).abs() < 0.05 {
        24.0
    } else if (raw - 29.97).abs() < 0.05 {
        30.0
    } else if (raw - 59.94).abs() < 0.05 {
        60.0
    } else if (raw - 119.88).abs() < 0.1 {
        120.0
    } else {
        raw
    };
    Some(nominal)
}

fn format_factor(v: f64) -> String {
    if (v - v.round()).abs() < 1e-3 {
        format!("{}", v.round() as i64)
    } else if (v * 10.0 - (v * 10.0).round()).abs() < 1e-3 {
        format!("{v:.1}")
    } else {
        format!("{v:.2}")
    }
}

pub(crate) fn sq_speed_summary_from_values(cap: f64, rec: f64, capture_label: &str, playback_label: &str) -> String {
    let cap_clean = capture_label.split("  [").next().unwrap_or(capture_label).trim();
    let rec_clean = playback_label.split("  [").next().unwrap_or(playback_label).trim();
    if cap > rec + 1e-4 {
        let slow = cap / rec;
        let speed = rec / cap;
        format!("{cap_clean} → {rec_clean} · {}× slower ({speed:.2}×)", format_factor(slow))
    } else if rec > cap + 1e-4 {
        let fast = rec / cap;
        format!("{cap_clean} → {rec_clean} · {}× faster", format_factor(fast))
    } else {
        format!("{cap_clean} → {rec_clean} · 1× speed (no audio)")
    }
}

pub(crate) fn timelapse_speed_summary_from_values(secs: f64, rec: f64, interval_label: &str, playback_label: &str) -> Option<String> {
    if secs <= 0.0 || rec <= 0.0 {
        return None;
    }
    let iv_clean = interval_label.split("  [").next().unwrap_or(interval_label).trim();
    let rec_clean = playback_label.split("  [").next().unwrap_or(playback_label).trim();
    Some(format!("{iv_clean} interval · {rec_clean} · {}× faster", format_factor(secs * rec)))
}

#[cfg(test)]
pub(crate) fn sq_speed_summary(capture_label: &str, playback_label: &str) -> Option<String> {
    let cap = parse_nominal_fps(capture_label)?;
    let rec = parse_nominal_fps(playback_label)?;
    Some(sq_speed_summary_from_values(cap, rec, capture_label, playback_label))
}

#[cfg(test)]
pub(crate) fn timelapse_speed_summary(interval_label: &str, playback_label: &str) -> Option<String> {
    let iv_clean = interval_label.split("  [").next().unwrap_or(interval_label).trim();
    let secs: f64 = iv_clean.to_ascii_lowercase().strip_suffix('s')?.trim().parse().ok()?;
    let rec = parse_nominal_fps(playback_label)?;
    timelapse_speed_summary_from_values(secs, rec, interval_label, playback_label)
}

pub(crate) fn codec_settings_block(
    lines: &[Line],
    rows: &[Vec<Setting>],
    start_li: usize,
    ui_spec: Option<&CameraUi>,
) -> Option<(usize, CodecSettingsBlock)> {
    let Line::Heading { label, depth: 0, .. } = lines.get(start_li)? else {
        return None;
    };
    let cg = ui_spec?.codec_groups.iter().find(|c| c.heading.last().is_some_and(|h| h == label))?;
    let ff_key = cg.file_format_key.as_deref()?;
    let file_format_idx = rows.iter().position(|r| !App::expert_only(&r[0]) && r[0].key == ff_key)?;
    let end_li = heading_span(lines, start_li)?;

    let mut entries: Vec<CodecEntry> = Vec::new();
    let mut expert_rows = Vec::new();
    let mut extra_lines = Vec::new();
    for (li, line) in lines.iter().enumerate().take(end_li).skip(start_li + 1) {
        let Line::Row { index, .. } = line else {
            if !matches!(line, Line::Heading { .. }) {
                extra_lines.push(li);
            }
            continue;
        };
        let s = &rows[*index][0];
        if App::expert_only(s) {
            expert_rows.push(*index);
            continue;
        }
        let rkind = codec_row_kind_for(cg, s);
        entries.push(CodecEntry {
            row_idx: *index,
            kind: rkind,
            key: s.key.clone(),
        });
    }
    if entries.is_empty() {
        return None;
    }
    Some((
        end_li,
        CodecSettingsBlock {
            kind: CodecKind::from_str(&cg.kind),
            file_format_idx,
            capture_fps_by_value: cg.capture_fps_by_value.clone(),
            interval_sec_by_value: cg.interval_sec_by_value.clone(),
            formats: cg.formats.clone(),
            entries,
            expert_rows,
            extra_lines,
        },
    ))
}

impl CodecSettingsBlock {
    pub(crate) fn resolve_visible_indices(&self, app: &App, active_rows: &[Vec<Setting>], show_all: bool) -> (String, Option<String>, Option<&'static str>, Vec<usize>) {
        let ff_s = &active_rows[self.file_format_idx][0];
        let ff_val = app.doc.as_ref().and_then(|d| d.value(app.target, ff_s.slot()));
        let active_codec = ff_val
            .and_then(|v| ff_s.label_for(v))
            .unwrap_or("—")
            .trim()
            .to_string();
        let active_fmt = ff_val.and_then(|v| self.formats.iter().find(|f| f.match_values.contains(&v)));

        let has_tagged_rec = self.formats.iter().any(|f| f.fps_key.is_some() || f.playback_fps_key.is_some());
        let has_tagged_rs = self.formats.iter().any(|f| f.record_setting_key.is_some() || !f.record_setting_by_rate.is_empty());

        let rec_rate_entry = if let Some(fmt) = active_fmt {
            let want = fmt.fps_key.as_deref().or(fmt.playback_fps_key.as_deref());
            want.and_then(|wk| self.entries.iter().find(|e| e.key == wk))
        } else if !has_tagged_rec {
            self.entries.iter().find(|e| e.kind == CodecRowKind::RecFrameRate)
        } else {
            None
        };
        let rec_rate_val = rec_rate_entry.and_then(|e| {
            let s = &active_rows[e.row_idx][0];
            app.doc.as_ref().and_then(|d| d.value(app.target, s.slot()))
        });
        let rec_rate_label = rec_rate_entry.map(|e| {
            let s = &active_rows[e.row_idx][0];
            App::describe(s, rec_rate_val)
        });

        let capture_entry = active_fmt
            .and_then(|fmt| fmt.capture_fps_key.as_deref())
            .and_then(|ck| self.entries.iter().find(|e| e.key == ck))
            .or_else(|| self.entries.iter().find(|e| e.kind == CodecRowKind::CaptureFrameRate));
        let capture_val = capture_entry.and_then(|e| {
            let s = &active_rows[e.row_idx][0];
            app.doc.as_ref().and_then(|d| d.value(app.target, s.slot()))
        });
        let capture_label = capture_entry.map(|e| {
            let s = &active_rows[e.row_idx][0];
            App::describe(s, capture_val)
        });

        let interval_entry = self.entries.iter().find(|e| e.kind == CodecRowKind::IntervalTime);
        let interval_val = interval_entry.and_then(|e| {
            let s = &active_rows[e.row_idx][0];
            app.doc.as_ref().and_then(|d| d.value(app.target, s.slot()))
        });
        let interval_label = interval_entry.map(|e| {
            let s = &active_rows[e.row_idx][0];
            App::describe(s, interval_val)
        });

        let active_rs = if let Some(fmt) = active_fmt {
            let rs_key = rec_rate_val
                .and_then(|rv| fmt.record_setting_by_rate.iter().find(|r| r.fps_values.contains(&rv)).map(|r| r.key.as_str()))
                .or(fmt.record_setting_key.as_deref());
            rs_key.and_then(|rk| self.entries.iter().find(|e| e.key == rk))
        } else if !has_tagged_rs {
            self.entries.iter().find(|e| e.kind == CodecRowKind::RecordSetting)
        } else {
            None
        };

        let rec_fps_num = rec_rate_val.and_then(|v| {
            let k = v.to_string();
            active_fmt.and_then(|fmt| fmt.fps_by_value.get(&k).copied())
        });
        let cap_fps_num = capture_val.and_then(|v| {
            self.capture_fps_by_value.get(&v.to_string()).copied()
        });
        let interval_sec_num = interval_val.and_then(|v| {
            self.interval_sec_by_value.get(&v.to_string()).copied()
        });
        let speed_badge = match self.kind {
            CodecKind::Sq => cap_fps_num
                .zip(rec_fps_num)
                .zip(capture_label.as_deref().zip(rec_rate_label.as_deref()))
                .map(|((c_fps, r_fps), (c_lbl, r_lbl))| sq_speed_summary_from_values(c_fps, r_fps, c_lbl, r_lbl)),
            CodecKind::Timelapse => interval_sec_num
                .zip(rec_fps_num)
                .zip(interval_label.as_deref().zip(rec_rate_label.as_deref()))
                .and_then(|((secs, r_fps), (iv_lbl, r_lbl))| timelapse_speed_summary_from_values(secs, r_fps, iv_lbl, r_lbl)),
            CodecKind::Movie => None,
        };

        let unavailable_note = if self.kind != CodecKind::Movie && has_tagged_rec && rec_rate_entry.is_none() {
            Some("Unavailable for the active File Format")
        } else if rec_rate_entry.is_some() && has_tagged_rs && active_rs.is_none() {
            Some("Fixed bitrate for the active File Format and Frame Rate (no separate Record Setting on camera)")
        } else {
            None
        };

        let mut visible: Vec<usize> = Vec::new();
        if show_all {
            for e in &self.entries {
                if !visible.contains(&e.row_idx) {
                    visible.push(e.row_idx);
                }
            }
        } else {
            if self.kind == CodecKind::Sq {
                if let Some(e) = rec_rate_entry {
                    visible.push(e.row_idx);
                }
                if let Some(e) = capture_entry {
                    if !visible.contains(&e.row_idx) {
                        visible.push(e.row_idx);
                    }
                }
            } else if self.kind == CodecKind::Timelapse {
                if let Some(e) = rec_rate_entry {
                    visible.push(e.row_idx);
                }
                if let Some(e) = interval_entry {
                    if !visible.contains(&e.row_idx) {
                        visible.push(e.row_idx);
                    }
                }
            } else if let Some(e) = rec_rate_entry {
                visible.push(e.row_idx);
            }
            if let Some(e) = active_rs {
                if !visible.contains(&e.row_idx) {
                    visible.push(e.row_idx);
                }
            }
            for e in &self.entries {
                if e.kind == CodecRowKind::Other && !visible.contains(&e.row_idx) {
                    visible.push(e.row_idx);
                }
            }
        }

        (active_codec, speed_badge, unavailable_note, visible)
    }

    pub(crate) fn collapsed_summary(&self, app: &App, active_rows: &[Vec<Setting>]) -> Option<(String, bool)> {
        let (codec, speed, unavail, visible) = self.resolve_visible_indices(app, active_rows, false);
        if unavail.is_some() && visible.is_empty() {
            return Some((format!("{codec} · N/A"), false));
        }
        if let Some(sp) = speed {
            return Some((sp, true));
        }
        let mut parts = vec![codec];
        for &ri in &visible {
            let s = &active_rows[ri][0];
            let v = app.doc.as_ref().and_then(|d| d.value(app.target, s.slot()));
            let txt = App::describe(s, v);
            if txt != "—" {
                parts.push(txt);
            }
        }
        Some((parts.join(" · "), false))
    }
}

impl App {
    fn iq_sort_value(&self) -> Option<i64> {
        self.schema.camera.ui.as_ref().and_then(|u| u.image_quality.as_ref()).and_then(|iq| iq.sort_value)
    }

    pub(crate) fn image_quality_visible_rows(&self, block: &ImageQualityBlock, active_rows: &[Vec<Setting>], show_all: bool) -> (bool, Option<bool>, Vec<IqMatrixRow>) {
        let sort_val = self.iq_sort_value();
        let rm_val = block.rec_media.as_ref()
            .and_then(|o| self.doc.as_ref().and_then(|d| d.value(self.target, o.slot())));
        let is_sort = sort_val.is_some() && rm_val == sort_val;
        let is_heif = block.jh_switch_idx.and_then(|i| {
            let s = &active_rows[i][0];
            let v = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()))?;
            (!block.jh_heif_values.is_empty()).then(|| block.jh_heif_values.contains(&v))
        });

        let separate_jh = block.rows.iter().any(|r| r.gate == "jpeg")
            && block.rows.iter().any(|r| r.gate == "heif");

        let rows: Vec<IqMatrixRow> = block.rows.iter().filter(|r| {
            if show_all || self.expert_hidden_settings() || !separate_jh {
                return true;
            }
            let any_edited = [r.std_idx, r.s1_idx, r.s2_idx].into_iter().flatten().any(|ri| active_rows[ri].iter().any(|s| self.changed(s)));
            if any_edited {
                return true;
            }
            match is_heif {
                Some(true) => r.gate != "jpeg",
                Some(false) => r.gate != "heif",
                None => true,
            }
        }).cloned().collect();
        (is_sort, is_heif, rows)
    }

    pub(crate) fn image_quality_summary(&self, block: &ImageQualityBlock, active_rows: &[Vec<Setting>]) -> Option<(String, bool)> {
        let (is_sort, _, _) = self.image_quality_visible_rows(block, active_rows, false);
        let fmt_row = block.rows.first()?;
        let val_of = |idx: Option<usize>| -> Option<String> {
            let i = idx?;
            let s = &active_rows[i][0];
            let v = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()))?;
            Some(Self::describe(s, Some(v)))
        };
        if is_sort {
            let s1 = val_of(fmt_row.s1_idx).unwrap_or_else(|| "—".into());
            let s2 = val_of(fmt_row.s2_idx).unwrap_or_else(|| "—".into());
            Some((format!("Sort · 1: {s1} · 2: {s2}"), true))
        } else {
            let st = val_of(fmt_row.std_idx).unwrap_or_else(|| "—".into());
            Some((st, false))
        }
    }

    pub(crate) fn menu_image_quality_ui(
        &mut self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        block: &ImageQualityBlock,
        lines: &[Line],
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let HeadingSpec { depth, path, at, .. } = heading;
        let summary = self.image_quality_summary(block, ctx.active_rows);
        let summary_ref = summary.as_ref().map(|(t, a)| (t.as_str(), *a));
        if !self.menu_collapsible_heading_with_summary_ui(ui, heading, summary_ref, ctx) {
            return;
        }
        let (tab, gname, active_rows, current, moved, editable, foreign) = (ctx.tab, ctx.gname, ctx.active_rows, ctx.current, ctx.moved, ctx.editable, ctx.foreign);
        let in_detail = tab.starts_with("__detail");
        let fold_id = menu_rows::fold_id(path, at);
        let all_id = egui::Id::unique(("iq_show_all", tab, gname, &fold_id, self.target));
        let mut show_all = ui.ctx().data(|d| d.get_temp::<bool>(all_id)).unwrap_or(false);
        let separate_jh = block.rows.iter().any(|r| r.gate == "jpeg")
            && block.rows.iter().any(|r| r.gate == "heif");
        let (is_sort, is_heif, rows) = self.image_quality_visible_rows(block, active_rows, show_all);

        let indent = INDENT * (depth + 1) as f32;
        let v = ui.visuals().clone();
        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 2, bottom: 4 })
            .show(ui, |ui| {
                let show_jh_toggle = !block.has_dual_slots && separate_jh && is_heif.is_some();
                if block.rec_media.is_some() || is_heif.is_some() || block.has_dual_slots || show_jh_toggle {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if let Some(ref rm) = block.rec_media {
                            let rm_sel = current.is_none() && self.item_key.as_deref() == Some(rm.key.as_str());
                            let rm_tip = self.setting_hover_help(rm);
                            let cur_rm = self.doc.as_ref().and_then(|d| d.value(self.target, rm.slot()));
                            let rm_edited = self.changed(rm);
                            let can_rm = editable && rm.scalar && self.shape_ok(rm) && self.locked_why(rm, self.target).is_none();
                            let mut lbl_resp = ui.selectable_label(rm_sel, RichText::new("Recording Media:").small());
                            if !rm_tip.is_empty() {
                                lbl_resp = lbl_resp.on_hover_text(&rm_tip);
                            }
                            if !can_rm {
                                crate::window::widgets::record_detail_custom_widget(ui, in_detail, &lbl_resp);
                            }
                            if rm_sel && ctx.moved {
                                lbl_resp.scroll_to_me(None);
                            }
                            if lbl_resp.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, lbl_resp.id) {
                                *ctx.pick_item = Some((rm.name.clone(), rm.key.clone()));
                                if !in_detail {
                                    self.focus = Focus::Items;
                                }
                            }
                            let mut next_rm = cur_rm;
                            let lbl_str = Self::describe(rm, cur_rm);
                            let mut rt = RichText::new(if rm_edited { format!("{EDIT_MARK} {lbl_str}") } else { lbl_str }).small();
                            if rm_edited {
                                rt = rt.color(tone::edit(&v)).strong();
                            } else if is_sort {
                                rt = rt.strong();
                            }
                            let mut cb_clicked = false;
                            ui.add_enabled_ui(can_rm, |ui| {
                                let mut cb = egui::ComboBox::from_id_salt(("iq_rm", tab, gname, self.target))
                                    .selected_text(rt)
                                    .show_ui(ui, |ui| {
                                        full_width_combo_menu(ui, |ui| {
                                            for &(val, ref ol) in &self.offered_values(rm, self.target) {
                                                let txt = if self.show_raw { format!("{ol}  [{val}]") } else { ol.clone() };
                                                let resp = ui.selectable_value(&mut next_rm, Some(val), txt);
                                                if let Some(h) = rm.option_help(val) {
                                                    resp.on_hover_text(h);
                                                }
                                            }
                                        });
                                    });
                                if !rm_tip.is_empty() {
                                    cb.response = cb.response.on_hover_text(&rm_tip);
                                }
                                crate::window::widgets::record_detail_custom_combo(ui, in_detail, &cb.response);
                                cb_clicked = cb.response.clicked();
                            });
                            if !tab.starts_with("__detail") && (cb_clicked || next_rm != cur_rm) {
                                *ctx.pick_item = Some((rm.name.clone(), rm.key.clone()));
                            }
                            if next_rm != cur_rm {
                                if let Some(val) = next_rm {
                                    ctx.actions.push(Action::Set(self.target, rm.slot(), val));
                                }
                            }
                        }
                        if let Some(heif) = is_heif {
                            let iq_spec = self.schema.camera.ui.as_ref().and_then(|u| u.image_quality.as_ref());
                            let fmt_lbl = iq_spec
                                .and_then(|spec| if heif { spec.heif_label.as_deref() } else { spec.jpeg_label.as_deref() })
                                .map(str::to_string)
                                .or_else(|| {
                                    let sw_i = block.jh_switch_idx?;
                                    let sw_s = &active_rows[sw_i][0];
                                    let sw_v = self.doc.as_ref()?.value(self.target, sw_s.slot());
                                    Some(Self::describe(sw_s, sw_v))
                                })
                                .unwrap_or_else(|| if heif { "Format B" } else { "Format A" }.to_string());
                            ui.label(RichText::new(format!("Format: {fmt_lbl}")).small().color(tone::weak(&v)));
                        }
                        if block.has_dual_slots {
                            let cb = ui.checkbox(&mut show_all, RichText::new("All columns").small());
                            crate::window::widgets::record_detail_custom_widget(ui, in_detail, &cb);
                            if crate::window::widgets::take_detail_custom_activate(ui, in_detail, cb.id) {
                                show_all = !show_all;
                            }
                            ui.ctx().data_mut(|d| d.insert_temp(all_id, show_all));
                        } else if show_jh_toggle {
                            let iq_spec = self.schema.camera.ui.as_ref().and_then(|u| u.image_quality.as_ref());
                            let toggle_lbl = match (
                                iq_spec.and_then(|s| s.jpeg_label.as_deref()),
                                iq_spec.and_then(|s| s.heif_label.as_deref()),
                            ) {
                                (Some(j), Some(h)) => format!("Show {j} & {h}"),
                                _ => "Show all formats".to_string(),
                            };
                            let cb = ui.checkbox(&mut show_all, RichText::new(toggle_lbl).small());
                            crate::window::widgets::record_detail_custom_widget(ui, in_detail, &cb);
                            if crate::window::widgets::take_detail_custom_activate(ui, in_detail, cb.id) {
                                show_all = !show_all;
                            }
                            ui.ctx().data_mut(|d| d.insert_temp(all_id, show_all));
                        }
                    });
                }

                let fmt_row_ref = block.rows.iter().find(|r| !r.raw_values.is_empty() || !r.jh_values.is_empty()).or_else(|| block.rows.first());
                let fmt_gate = |col_idx: Option<usize>, is_slot: bool| -> (bool, bool) {
                    let (Some(fr), Some(ri)) = (fmt_row_ref, col_idx) else { return (true, true); };
                    let s = &active_rows[ri][0];
                    let v = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
                    let (raw_vs, jh_vs) = if is_slot && (!fr.slot_raw_values.is_empty() || !fr.slot_jh_values.is_empty()) {
                        (fr.slot_raw_values.as_slice(), fr.slot_jh_values.as_slice())
                    } else {
                        (fr.raw_values.as_slice(), fr.jh_values.as_slice())
                    };
                    match v {
                        Some(val) if !raw_vs.is_empty() || !jh_vs.is_empty() => {
                            (raw_vs.contains(&val), jh_vs.contains(&val))
                        }
                        _ => (true, true),
                    }
                };
                let (std_raw, std_jh) = fmt_gate(block.rows.first().and_then(|r| r.std_idx), false);
                let (s1_raw, s1_jh) = fmt_gate(block.rows.first().and_then(|r| r.s1_idx), true);
                let (s2_raw, s2_jh) = fmt_gate(block.rows.first().and_then(|r| r.s2_idx), true);

                let iq_spec = self.schema.camera.ui.as_ref().and_then(|u| u.image_quality.as_ref());
                let rm_ref = block.rec_media.as_ref();
                let rm_val = rm_ref
                    .and_then(|o| self.doc.as_ref().and_then(|d| d.value(self.target, o.slot())));
                let s1_hdr = iq_slot1_label(iq_spec, rm_ref).to_string();
                let s2_hdr = iq_slot2_label(iq_spec, rm_ref).to_string();
                let mut cols: Vec<(String, bool, bool)> = Vec::new();
                if !block.has_dual_slots {
                    cols.push(("Value".to_string(), std_raw, std_jh));
                } else if show_all {
                    cols.push((non_sort_iq_col_header(rm_val, iq_spec, rm_ref, true).to_string(), std_raw, std_jh));
                    cols.push((s1_hdr, s1_raw, s1_jh));
                    cols.push((s2_hdr, s2_raw, s2_jh));
                } else if is_sort {
                    cols.push((s1_hdr, s1_raw, s1_jh));
                    cols.push((s2_hdr, s2_raw, s2_jh));
                } else {
                    cols.push((non_sort_iq_col_header(rm_val, iq_spec, rm_ref, false).to_string(), std_raw, std_jh));
                }

                ui.add_space(3.0);
                egui::Grid::new(("iq_grid", tab, gname, &fold_id, self.target, cols.len()))
                    .striped(true)
                    .num_columns(1 + cols.len())
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Parameter").small().strong().color(tone::weak(&v)));
                        for (hdr, _, _) in &cols {
                            ui.label(RichText::new(hdr.as_str()).small().strong());
                        }
                        ui.end_row();

                        for r in &rows {
                            let is_raw_row = r.gate == "raw";
                            let is_jh_row = matches!(r.gate.as_str(), "jh" | "jpeg" | "heif");
                            let row_idxs = if !block.has_dual_slots {
                                vec![r.std_idx]
                            } else if show_all {
                                vec![r.std_idx, r.s1_idx, r.s2_idx]
                            } else if is_sort {
                                vec![r.s1_idx, r.s2_idx]
                            } else {
                                vec![r.std_idx]
                            };
                            let first_ri = row_idxs.iter().flatten().copied().next();
                            let sel = first_ri.is_some_and(|fi| current == Some(fi));
                            let any_cell_enabled = row_idxs.iter().enumerate().any(|(ci, opt_ri)| {
                                opt_ri.is_some_and(|ri| {
                                    let s = &active_rows[ri][0];
                                    let raw_ok = cols[ci].1;
                                    let jh_ok = cols[ci].2;
                                    let gated_off = foreign || (is_raw_row && !raw_ok) || (is_jh_row && !jh_ok);
                                    !gated_off && editable && s.scalar && s.values.len() >= 2 && self.shape_ok(s) && self.locked_why(s, self.target).is_none()
                                })
                            });
                            if let Some(fi) = first_ri {
                                let lbl_r = ui.selectable_label(sel, RichText::new(&r.label).small())
                                    .on_hover_text(&active_rows[fi][0].name);
                                if !any_cell_enabled {
                                    crate::window::widgets::record_detail_custom_widget(ui, in_detail, &lbl_r);
                                }
                                if lbl_r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, lbl_r.id) {
                                    *ctx.pick_item = Some((active_rows[fi][0].name.clone(), active_rows[fi][0].key.clone()));
                                    if !in_detail {
                                        self.focus = Focus::Items;
                                    }
                                }
                                if sel && moved {
                                    lbl_r.scroll_to_me(None);
                                }
                            } else {
                                ui.label(RichText::new(&r.label).small());
                            }
                            for (ci, opt_ri) in row_idxs.into_iter().enumerate() {
                                let Some(ri) = opt_ri else {
                                    ui.label(RichText::new("—").small().color(tone::weak(&v)));
                                    continue;
                                };
                                let raw_ok = cols[ci].1;
                                    let jh_ok = cols[ci].2;
                                let gated_off = foreign || (is_raw_row && !raw_ok) || (is_jh_row && !jh_ok);
                                let _ = self.draw_compact_iq_cell(ui, ("iq_c", ri, ci), ri, gated_off, ctx);
                            }
                            ui.end_row();
                        }
                        if block.has_dual_slots {
                            if let Some(rm_lead) = block.rec_media.as_ref() {
                                let (rm_head, rm_tip) = self.cross_jump_label_and_tip(rm_lead, block.rec_media_heading.as_deref());
                                ui.label(RichText::new(&rm_head).small());
                                let btn = ui.small_button(format!("{rm_head} ›"))
                                    .on_hover_text(rm_tip);
                                crate::window::widgets::record_detail_custom_widget(ui, in_detail, &btn);
                                if btn.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, btn.id) {
                                    if let Some(target) = block.rec_media_heading.as_deref() {
                                        self.pending_cross_jump = Some(PendingCrossJump(target.to_string()));
                                    }
                                }
                                for _ in 1..cols.len() {
                                    ui.label("");
                                }
                                ui.end_row();
                            }
                        }
                    });

                if self.expert_hidden_settings() && !block.expert_rows.is_empty() {
                    ui.add_space(4.0);
                    ui.label(RichText::new("Expert mode copies").small().weak());
                    for &ri in &block.expert_rows {
                        self.draw_compact_row_line(ui, ("iq_exp", ri), ri, ctx);
                    }
                }
                for &li in &block.extra_lines {
                    if let Line::Row { index, .. } = lines[li] {
                        self.draw_compact_row_line(ui, ("iq_ext", index), index, ctx);
                    }
                }
            });
    }

    pub(crate) fn rec_media_summary(&self, block: &RecMediaBlock, active_rows: &[Vec<Setting>]) -> Option<(String, bool)> {
        let still_ri = block.row_indices.iter().copied().find(|&ri| is_rec_media_still(&active_rows[ri][0], block.still_key.as_deref()));
        let movie_ri = block.row_indices.iter().copied().find(|&ri| !is_rec_media_still(&active_rows[ri][0], block.still_key.as_deref()) && is_rec_media_movie(&active_rows[ri][0], block.movie_key.as_deref()));
        let val_of = |ri: usize| -> String {
            let s = &active_rows[ri][0];
            let v = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
            Self::describe(s, v)
        };
        let sort_val = self.iq_sort_value();
        let still_ri_eff = still_ri.or_else(|| block.row_indices.first().copied())?;
        let still_s = &active_rows[still_ri_eff][0];
        let still_v = self.doc.as_ref().and_then(|d| d.value(self.target, still_s.slot()));
        let still_txt = Self::describe(still_s, still_v);
        let is_sort = sort_val.is_some() && still_v == sort_val;
        if let Some(mri) = movie_ri {
            let movie_txt = val_of(mri);
            if movie_txt != still_txt {
                return Some((format!("Still: {still_txt} · Movie: {movie_txt}"), is_sort));
            }
        }
        Some((still_txt, is_sort))
    }

    pub(crate) fn menu_rec_media_ui(
        &mut self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        block: &RecMediaBlock,
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let HeadingSpec { depth, path, at, .. } = heading;
        let summary = self.rec_media_summary(block, ctx.active_rows);
        let summary_ref = summary.as_ref().map(|(t, a)| (t.as_str(), *a));
        if !self.menu_collapsible_heading_with_summary_ui(ui, heading, summary_ref, ctx) {
            return;
        }
        let in_detail = ctx.tab.starts_with("__detail");
        let fold_id = menu_rows::fold_id(path, at);
        let indent = INDENT * (depth + 1) as f32;
        let rm_head = self.schema.camera.ui.as_ref()
            .and_then(|u| u.image_quality.as_ref())
            .and_then(|q| q.rec_media_heading.as_deref())
            .map(str::to_string);
        let rm_cnt = block.row_indices.iter().filter(|&&ri| {
            let s = &ctx.active_rows[ri][0];
            s.key == block.still_key.as_deref().unwrap_or("") || s.key == block.movie_key.as_deref().unwrap_or("")
        }).count();
        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 2, bottom: 4 })
            .show(ui, |ui| {
                egui::Grid::new(("rec_media_grid", ctx.tab, ctx.gname, &fold_id, self.target))
                    .striped(true)
                    .num_columns(2)
                    .spacing([14.0, 4.0])
                    .show(ui, |ui| {
                        for &ri in &block.row_indices {
                            let (s_name, s_key, lbl, edited, cell_enabled) = {
                                let s = &ctx.active_rows[ri][0];
                                let is_still = is_rec_media_still(s, block.still_key.as_deref());
                                let is_movie = is_rec_media_movie(s, block.movie_key.as_deref());
                                let lbl = if (is_still || is_movie) && rm_cnt >= 2 {
                                    if is_still {
                                        "Recording Media (Still)".to_string()
                                    } else {
                                        "Recording Media (Movie)".to_string()
                                    }
                                } else if is_still || is_movie {
                                    "Recording Media".to_string()
                                } else {
                                    s.row.last().filter(|l| l.as_str() != rm_head.as_deref().unwrap_or("")).cloned().unwrap_or_else(|| self.setting_title(s))
                                };
                                let edited = ctx.active_rows[ri].iter().any(|l| self.changed(l));
                                let cell_enabled = !ctx.foreign && ctx.editable && s.scalar && s.values.len() >= 2 && self.shape_ok(s) && self.locked_why(s, self.target).is_none();
                                (s.name.clone(), s.key.clone(), lbl, edited, cell_enabled)
                            };
                            let mut rt = RichText::new(if edited { format!("{EDIT_MARK} {lbl}") } else { lbl }).small();
                            if edited {
                                rt = rt.color(tone::edit(ui.visuals())).strong();
                            }
                            let sel = ctx.current == Some(ri);
                            let lbl_r = ui.selectable_label(sel, rt).on_hover_text(&s_name);
                            if !cell_enabled {
                                crate::window::widgets::record_detail_custom_widget(ui, in_detail, &lbl_r);
                            }
                            if lbl_r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, lbl_r.id) {
                                *ctx.pick_item = Some((s_name, s_key));
                                if !in_detail {
                                    self.focus = Focus::Items;
                                }
                            }
                            if sel && ctx.moved {
                                lbl_r.scroll_to_me(None);
                            }
                            let _ = self.draw_compact_iq_cell(ui, ("rm_c", ri, 0), ri, ctx.foreign, ctx);
                            ui.end_row();
                        }
                        if let Some(iq_lead) = self.find_dual_slot_iq_lead().cloned() {
                            let iq_head_opt = self.schema.camera.ui.as_ref().and_then(|u| u.image_quality.as_ref()).and_then(|q| q.heading.as_deref());
                            let (iq_head, iq_tip) = self.cross_jump_label_and_tip(&iq_lead, iq_head_opt);
                            ui.label(RichText::new(&iq_head).small());
                            let btn = ui.small_button(format!("{iq_head} ›"))
                                .on_hover_text(iq_tip);
                            crate::window::widgets::record_detail_custom_widget(ui, in_detail, &btn);
                            if btn.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, btn.id) {
                                if let Some(target) = iq_head_opt {
                                    self.pending_cross_jump = Some(PendingCrossJump(target.to_string()));
                                }
                            }
                            ui.end_row();
                        }
                    });
                if self.expert_hidden_settings() && !block.expert_rows.is_empty() {
                    ui.add_space(4.0);
                    ui.label(RichText::new("Expert mode copies").small().weak());
                    for &ri in &block.expert_rows {
                        self.draw_compact_row_line(ui, ("rm_exp", ri), ri, ctx);
                    }
                }
            });
    }

    pub(crate) fn menu_codec_settings_ui(
        &mut self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        block: &CodecSettingsBlock,
        lines: &[Line],
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let HeadingSpec { depth, path, at, .. } = heading;
        let sum = block.collapsed_summary(self, ctx.active_rows);
        let sum_ref = sum.as_ref().map(|(t, a)| (t.as_str(), *a));
        if !self.menu_collapsible_heading_with_summary_ui(ui, heading, sum_ref, ctx) {
            return;
        }
        let (tab, gname, active_rows, current, moved, foreign) = (ctx.tab, ctx.gname, ctx.active_rows, ctx.current, ctx.moved, ctx.foreign);
        let in_detail = tab.starts_with("__detail");
        let fold_id = menu_rows::fold_id(path, at);
        let all_id = egui::Id::unique(("codec_show_all", tab, gname, &fold_id, self.target));
        let mut show_all = ui.ctx().data(|d| d.get_temp::<bool>(all_id)).unwrap_or(false);
        let (codec, speed_badge, unavail_note, visible) = block.resolve_visible_indices(self, active_rows, show_all);
        let has_tagged = block.formats.iter().any(|f| f.fps_key.is_some() || f.playback_fps_key.is_some() || f.record_setting_key.is_some() || !f.record_setting_by_rate.is_empty());
        let hidden_count = block.entries.len().saturating_sub(visible.len());

        let indent = INDENT * (depth + 1) as f32;
        let v = ui.visuals().clone();
        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 2, bottom: 4 })
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    egui::Frame::new()
                        .fill(tone::boxed(&v))
                        .stroke(v.widgets.noninteractive.bg_stroke)
                        .corner_radius(2.0)
                        .inner_margin(egui::Margin::symmetric(6, 2))
                        .show(ui, |ui| {
                            ui.label(RichText::new(format!("Active format: {codec}")).small().strong());
                        });
                    if let Some(ref sp) = speed_badge {
                        egui::Frame::new()
                            .fill(tone::mix(tone::boxed(&v), v.selection.bg_fill, 0.25))
                            .stroke(egui::Stroke::new(1.0_f32, tone::focus(&v).gamma_multiply(0.75)))
                            .corner_radius(2.0)
                            .inner_margin(egui::Margin::symmetric(7, 2))
                            .show(ui, |ui| {
                                ui.label(RichText::new(sp).small().strong().color(v.strong_text_color()));
                            });
                    }
                    if has_tagged && (hidden_count > 0 || show_all) {
                        let cb = ui.checkbox(&mut show_all, RichText::new("All codecs").small());
                        crate::window::widgets::record_detail_custom_widget(ui, in_detail, &cb);
                        if crate::window::widgets::take_detail_custom_activate(ui, in_detail, cb.id) {
                            show_all = !show_all;
                        }
                        ui.ctx().data_mut(|d| d.insert_temp(all_id, show_all));
                    }
                });
                if let Some(note) = unavail_note.filter(|_| !show_all) {
                    ui.add_space(2.0);
                    ui.label(RichText::new(note).small().color(tone::weak(&v)));
                }
                if !visible.is_empty() {
                    ui.add_space(3.0);
                    egui::Grid::new(("codec_grid", tab, gname, &fold_id, self.target))
                        .striped(true)
                        .num_columns(2)
                        .spacing([14.0, 4.0])
                        .show(ui, |ui| {
                            for &ri in &visible {
                                let row = &active_rows[ri];
                                let s = &row[0];
                                let sel = current == Some(ri);
                                let edited = row.iter().any(|l| self.changed(l));
                                let short_lbl = block.entries.iter().find(|e| e.row_idx == ri).map(|e| match e.kind {
                                    CodecRowKind::RecFrameRate => "Rec Frame Rate",
                                    CodecRowKind::CaptureFrameRate => "Frame Rate",
                                    CodecRowKind::IntervalTime => "Interval Time",
                                    CodecRowKind::RecordSetting => "Record Setting",
                                    CodecRowKind::Other => s.name.as_str(),
                                });
                                let base_name = if show_all {
                                    self.setting_title(s)
                                } else {
                                    short_lbl.unwrap_or(s.name.as_str()).to_string()
                                };
                                let mut rt = RichText::new(if edited { format!("{EDIT_MARK} {base_name}") } else { base_name }).small();
                                if edited {
                                    rt = rt.color(tone::edit(&v)).strong();
                                }
                                let cell_enabled = !foreign && ctx.editable && s.scalar && s.values.len() >= 2 && self.shape_ok(s) && self.locked_why(s, self.target).is_none();
                                let r = ui.selectable_label(sel, rt).on_hover_text(&s.name);
                                if !cell_enabled {
                                    crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
                                }
                                if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id) {
                                    *ctx.pick_item = Some((s.name.clone(), s.key.clone()));
                                    if !in_detail {
                                        self.focus = Focus::Items;
                                    }
                                }
                                if sel && moved {
                                    r.scroll_to_me(None);
                                }
                                let _ = self.draw_compact_iq_cell(ui, ("codec_c", ri, 0), ri, foreign, ctx);
                                ui.end_row();
                            }
                        });
                }
                if self.expert_hidden_settings() && !block.expert_rows.is_empty() {
                    ui.add_space(4.0);
                    for &ri in &block.expert_rows {
                        self.draw_compact_row_line(ui, ("codec_exp", ri), ri, ctx);
                    }
                }
                for &li in &block.extra_lines {
                    if let Line::Row { index, .. } = lines[li] {
                        self.draw_compact_row_line(ui, ("codec_ext", index), index, ctx);
                    }
                }
            });
    }

    fn draw_compact_iq_cell(
        &mut self,
        ui: &mut egui::Ui,
        id_tag: (&str, usize, usize),
        row_idx: usize,
        dimmed: bool,
        ctx: &mut MenuPanelCtx<'_>,
    ) -> bool {
        let MenuPanelCtx { tab, editable, active_rows, actions, pick_item, .. } = &mut *ctx;
        let in_detail = tab.starts_with("__detail");
        let editable = *editable;
        let actions: &mut Vec<Action> = actions;
        let pick_item: &mut Option<(String, String)> = pick_item;
        let row = &active_rows[row_idx];
        let s = &row[0];
        let cur = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
        let can_edit = !dimmed && editable && self.shape_ok(s) && self.locked_why(s, self.target).is_none();
        let lock_tip = if dimmed && editable && self.shape_ok(s) && self.locked_why(s, self.target).is_none() {
            Some(format!("{}\nInactive for current File Format", s.name))
        } else {
            self.inline_lock_hover(s, editable)
        };
        let edited = row.iter().any(|l| self.changed(l));
        let v = ui.visuals().clone();
        let cur_lbl = Self::describe(s, cur);
        let row_h = ui.spacing().interact_size.y;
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
                        let mut cb = egui::ComboBox::from_id_salt((id_tag.0, id_tag.1, id_tag.2, &s.key, self.target))
                            .selected_text(rt)
                            .show_ui(ui, |ui| {
                                full_width_combo_menu(ui, |ui| {
                                    for &(val, ref ol) in &offered {
                                        let opt_t = if self.show_raw { format!("{ol}  [{val}]") } else { ol.clone() };
                                        ui.selectable_value(&mut next, Some(val), opt_t);
                                    }
                                });
                            });
                        if let Some(tip) = lock_tip.as_deref() {
                            cb.response = cb.response.on_disabled_hover_text(tip);
                        }
                        if dimmed {
                            cb.response = cb.response.on_hover_text(format!("{}\nInactive for current File Format", s.name));
                        }
                        crate::window::widgets::record_detail_custom_combo(ui, in_detail, &cb.response);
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
            let r = ui.selectable_label(false, rt).on_hover_text(&s.name);
            crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
            if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id) {
                *pick_item = Some((s.name.clone(), s.key.clone()));
                if !in_detail {
                    self.focus = Focus::Items;
                }
            }
            true
        }
    }

    fn draw_compact_row_line(
        &mut self,
        ui: &mut egui::Ui,
        id_tag: (&str, usize),
        row_idx: usize,
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let in_detail = ctx.tab.starts_with("__detail");
        let (s_name, s_key, cell_enabled) = {
            let s = &ctx.active_rows[row_idx][0];
            let cell_enabled = !ctx.foreign && ctx.editable && self.shape_ok(s) && self.locked_why(s, self.target).is_none();
            (s.name.clone(), s.key.clone(), cell_enabled)
        };
        ui.horizontal(|ui| {
            let r = ui.selectable_label(ctx.current == Some(row_idx), RichText::new(&s_name).small());
            if !cell_enabled {
                crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
            }
            if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id) {
                *ctx.pick_item = Some((s_name.clone(), s_key.clone()));
                if !in_detail {
                    self.focus = Focus::Items;
                }
            }
            let _ = self.draw_compact_iq_cell(ui, (id_tag.0, id_tag.1, 0), row_idx, false, ctx);
        });
    }

    pub(crate) fn cross_jump_label_and_tip(&self, lead: &Setting, heading_override: Option<&str>) -> (String, String) {
        let heading = heading_override
            .or_else(|| lead.row.first().map(String::as_str))
            .unwrap_or(lead.name.as_str())
            .to_string();
        let tab = self.entry_here(lead);
        let grp = self.group_here(lead);
        let tip = format!("Open {tab} › {grp} › {heading}");
        (heading, tip)
    }

    pub(crate) fn find_stills_recording_media(&self) -> Option<&Setting> {
        let k = self.schema.camera.ui.as_ref()
            .and_then(|u| u.image_quality.as_ref())
            .and_then(|iq| iq.rec_media_still_key.as_deref())?;
        let i = self.index_of_key(k)?;
        Some(&self.schema.settings[i])
    }

    pub(crate) fn find_dual_slot_iq_lead(&self) -> Option<&Setting> {
        if !self.schema_has_dual_slot_iq() || self.find_stills_recording_media().is_none() {
            return None;
        }
        let iq = self.schema.camera.ui.as_ref()?.image_quality.as_ref()?;
        let first_key = iq.rows.iter().find_map(|r| r.standard_key.as_deref().or(r.slot1_key.as_deref()).or(r.slot2_key.as_deref()))?;
        let i = self.index_of_key(first_key)?;
        let s = &self.schema.settings[i];
        (s.placed() && !Self::expert_only(s)).then_some(s)
    }

    pub(crate) fn has_rec_media_iq_link(&self) -> bool {
        self.find_dual_slot_iq_lead().is_some()
    }

    pub(crate) fn apply_pending_cross_jump(&mut self) {
        let Some(PendingCrossJump(target_head)) = self.pending_cross_jump.take() else { return };
        let iq_spec = self.schema.camera.ui.as_ref().and_then(|u| u.image_quality.as_ref());
        let is_iq = iq_spec.and_then(|q| q.heading.as_deref()) == Some(target_head.as_str());
        let is_rm = iq_spec.and_then(|q| q.rec_media_heading.as_deref()) == Some(target_head.as_str());
        if !is_iq && !is_rm {
            return;
        }
        let prev_track = self.nav_tracking;
        let (tab, grp, shown) = if is_iq {
            let Some(iq_lead) = self.find_dual_slot_iq_lead().cloned() else { return };
            self.nav_record_before_change();
            self.nav_tracking = false;
            self.switch_menu_for(&iq_lead);
            (self.entry_here(&iq_lead), self.group_here(&iq_lead), iq_lead)
        } else {
            let Some(rm_lead) = self.find_stills_recording_media().cloned() else { return };
            self.nav_record_before_change();
            self.nav_tracking = false;
            let (menu, rm_tab, rm_grp) = self.jump_place(&rm_lead, self.target, self.menu_shown().as_deref());
            let shown = match &menu {
                Some(m) => self.listed_record(&rm_lead, self.target, m),
                None => rm_lead.clone(),
            };
            if let Some(ref m) = menu {
                if self.menu_shown().as_deref() != Some(m.as_str()) {
                    self.set_menu(m);
                }
            }
            (rm_tab, rm_grp, shown)
        };
        let fid = self.tab_groups(&tab)
            .into_iter()
            .find(|(n, fam, _)| !*fam && n == &grp)
            .and_then(|(_, _, rows)| {
                let lines = self.cached_view_lines(&tab, &grp, &rows);
                lines.iter().find_map(|l| match l {
                    Line::Heading { label, path, at, .. } if label == &target_head => {
                        Some(menu_rows::fold_id(path, at))
                    }
                    _ => None,
                })
            });
        if matches!(self.view, View::All) {
            let sub_pfx = format!("{grp}\0");
            self.all_closed.remove(&(tab.clone(), String::new()));
            self.all_closed.remove(&(tab.clone(), grp.clone()));
            self.all_closed.retain(|(t, gsub)| !(t == &tab && gsub.starts_with(&sub_pfx)));
            self.all_head = None;
            self.item_no_record = None;
            if self.camera_layout() && !self.prefs.flat_list && self.search.trim().is_empty() && !self.only_changed {
                if let Some(fid) = fid {
                    self.select(None, Some(grp), None);
                    self.item_head = Some(fid);
                } else {
                    self.select(None, Some(grp), Some((&shown.name, &shown.key)));
                }
            } else {
                self.select(None, Some(grp), Some((&shown.name, &shown.key)));
            }
            self.all_scroll_to = true;
            self.focus = Focus::Items;
        } else {
            if !self.search.is_empty() {
                self.search.clear();
            }
            if let Some(ref f) = fid {
                self.folded.remove(&Self::fold_key(&tab, &grp, f));
            }
            if self.camera_layout() && !self.prefs.flat_list && !self.only_changed {
                if let Some(fid) = fid {
                    self.select(Some(View::Tab(tab)), Some(grp), None);
                    self.item_head = Some(fid);
                } else {
                    self.select(Some(View::Tab(tab)), Some(grp), Some((&shown.name, &shown.key)));
                }
            } else {
                self.select(Some(View::Tab(tab)), Some(grp), Some((&shown.name, &shown.key)));
            }
            self.focus = Focus::Items;
        }
        self.nav_tracking = prev_track;
    }

    pub(crate) fn schema_has_dual_slot_iq(&self) -> bool {
        self.schema.camera.ui.as_ref().and_then(|u| u.image_quality.as_ref()).is_some_and(iq_is_dual_slot)
    }

    pub(crate) fn dual_slot_iq_info(&self, s: &Setting) -> Option<(String, IqCol, bool)> {
        let iq = self.schema.camera.ui.as_ref()?.image_quality.as_ref()?;
        if !iq_is_dual_slot(iq) {
            return None;
        }
        let def = self.def_of(s);
        let (r, col, is_copy) = iq_setting_info(iq, def)?;
        Some((r.label.clone(), col, is_copy))
    }

    /// Plain-language explanation of when a dual-slot `Image Quality Settings` row is active on the camera.
    pub(crate) fn image_quality_role_note(&self, s: &Setting) -> Option<String> {
        let (_, col, _) = self.dual_slot_iq_info(s)?;
        let rm = self.find_stills_recording_media();
        let rm_name = rm.map_or("recording media", |r| r.name.as_str());
        let iq = self.schema.camera.ui.as_ref().and_then(|u| u.image_quality.as_ref());
        let s1_lbl = iq_slot1_label(iq, rm);
        let s2_lbl = iq_slot2_label(iq, rm);
        let sim_lbl = iq.and_then(|q| q.simult_value).and_then(|v| rm?.label_for(v)).unwrap_or("both slots simultaneously");
        let sort_lbl = iq.and_then(|q| q.sort_value).and_then(|v| rm?.label_for(v)).unwrap_or("split-slot mode");
        Some(match col {
            IqCol::Standard => format!("Active when {rm_name} is {s1_lbl}, {s2_lbl}, or {sim_lbl} (ignored while {sort_lbl} is active)."),
            IqCol::Slot1 => format!("Active for memory card {s1_lbl} only when {rm_name} is {sort_lbl}."),
            IqCol::Slot2 => format!("Active for memory card {s2_lbl} only when {rm_name} is {sort_lbl}."),
        })
    }

    /// Live right-pane inactive banner (+ one-click Activate action) when a dual-slot `Image Quality Settings` row
    /// is currently bypassed by `Recording Media` or by that card slot's active `File Format`.
    pub(crate) fn image_quality_inactive_line(&self, s: &Setting, target: usize) -> Option<crate::pages::detail::GreyLine> {
        let doc = self.doc.as_ref()?;
        let (_prefix, col, _) = self.dual_slot_iq_info(s)?;
        let sort_val = self.iq_sort_value();
        if let Some(rm) = self.find_stills_recording_media() {
            let rm_sec = if rm.in_sets { target } else { 0 };
            if let Some(v) = doc.value(rm_sec, rm.slot()) {
                if let Some(rm_lbl) = rm.label_for(v) {
                    let is_sort = sort_val.is_some() && Some(v) == sort_val;
                    let sort_lbl = sort_val.and_then(|sv| rm.label_for(sv)).unwrap_or("split-slot mode");
                    if col == IqCol::Standard && is_sort {
                        let slot1_val = self.schema.camera.ui.as_ref()
                            .and_then(|u| u.image_quality.as_ref())
                            .and_then(|iq| iq.slot1_value);
                        let activate = slot1_val.and_then(|sv| rm.label_for(sv).map(|ul| (rm_sec, rm.slot(), sv, rm.name.clone(), ul.to_string())));
                        let iq_spec = self.schema.camera.ui.as_ref().and_then(|u| u.image_quality.as_ref());
                        let s1_lbl = iq_slot1_label(iq_spec, Some(rm));
                        let s2_lbl = iq_slot2_label(iq_spec, Some(rm));
                        return Some(crate::pages::detail::GreyLine {
                            text: format!("Hidden on the camera while {} = {sort_lbl} (the camera uses the separate {s1_lbl} and {s2_lbl} settings instead).", rm.name),
                            is_rule: true,
                            activate,
                            muted: None,
                            cable: None,
                        });
                    }
                    if matches!(col, IqCol::Slot1 | IqCol::Slot2) && !is_sort {
                        let activate = sort_val.and_then(|sv| rm.label_for(sv).map(|ul| (rm_sec, rm.slot(), sv, rm.name.clone(), ul.to_string())));
                        return Some(crate::pages::detail::GreyLine {
                            text: format!("Hidden on the camera while {} = {rm_lbl} (only used when {} is {sort_lbl}).", rm.name, rm.name),
                            is_rule: true,
                            activate,
                            muted: None,
                            cable: None,
                        });
                    }
                }
            }
        }
        let iq = self.schema.camera.ui.as_ref()?.image_quality.as_ref()?;
        let def = self.def_of(s);
        let (spec_row, _, _) = iq_setting_info(iq, def)?;
        let gate = spec_row.gate.as_deref().unwrap_or("always");
        let needs_raw = gate == "raw";
        let needs_jh = matches!(gate, "jh" | "jpeg" | "heif");
        if !needs_raw && !needs_jh {
            return None;
        }
        let fmt_row = iq_file_format_row(iq)?;
        let fmt_key = match col {
            IqCol::Standard => fmt_row.standard_key.as_deref(),
            IqCol::Slot1 => fmt_row.slot1_key.as_deref(),
            IqCol::Slot2 => fmt_row.slot2_key.as_deref(),
        }?;
        let fmt_s = &self.schema.settings[self.index_of_key(fmt_key)?];
        let fmt_sec = if fmt_s.in_sets { target } else { 0 };
        let fv = doc.value(fmt_sec, fmt_s.slot())?;
        let fmt_lbl = fmt_s.label_for(fv)?;
        let (has_raw, has_jh) = iq_row_gates(Some(fmt_row), col, Some(fv));
        let (raw_vs, jh_vs) = iq_col_raw_jh(fmt_row, col);
        let fmt_title = fmt_s.display_title();
        if needs_raw && !has_raw {
            let activate = raw_vs.first()
                .and_then(|&uv| fmt_s.label_for(uv).map(|ul| (fmt_sec, fmt_s.slot(), uv, fmt_title.clone(), ul.to_string())));
            return Some(crate::pages::detail::GreyLine {
                text: format!("Shown as '–' on the camera while {fmt_title} = {fmt_lbl} (no RAW file is recorded here)."),
                is_rule: true,
                activate,
                muted: None,
                cable: None,
            });
        }
        if needs_jh && !has_jh {
            let activate = jh_vs.first()
                .and_then(|&uv| fmt_s.label_for(uv).map(|ul| (fmt_sec, fmt_s.slot(), uv, fmt_title.clone(), ul.to_string())));
            return Some(crate::pages::detail::GreyLine {
                text: format!("Shown as '–' on the camera while {fmt_title} = {fmt_lbl} (no JPEG or HEIF file is recorded here)."),
                is_rule: true,
                activate,
                muted: None,
                cable: None,
            });
        }
        None
    }

    /// Evaluate `(any_sort, any_non_sort)` across Compare columns `cols`.
    pub(crate) fn compare_iq_col_modes(&self, cols: &[Col]) -> (bool, bool) {
        let Some(rm) = self.find_stills_recording_media() else {
            return (true, true);
        };
        let fallback = [Col::a(self.target)];
        let eff = if cols.is_empty() { fallback.as_slice() } else { cols };
        let (mut any_sort, mut any_non_sort, mut checked) = (false, false, false);
        for c in eff {
            if self.set_for(c.src).is_none() || c.section >= self.n_sections_for(c.src) {
                continue;
            }
            checked = true;
            let rm_sec = if rm.in_sets { c.section } else { 0 };
            let rm_col = Col::with_mode(c.src, rm_sec, None);
            let sort_val = self.iq_sort_value();
            match self.col_value(rm_col, rm) {
                Some(v) if sort_val.is_some() && Some(v) == sort_val => any_sort = true,
                Some(_) => any_non_sort = true,
                None => {
                    any_sort = true;
                    any_non_sort = true;
                }
            }
        }
        if !checked {
            (true, true)
        } else {
            (any_sort, any_non_sort)
        }
    }

    /// Camera-matched Compare title for dual-slot `Image Quality Settings` rows:
    /// plain `"File Format"` when `Sort Recording` is off across all compared columns and hidden settings are off;
    /// `"File Format (Single / Simult.)"` whenever `Sort Recording` rows are also shown.
    pub(crate) fn compare_iq_row_title(&self, cols: &[Col], is_main: bool, tile_or_group: &str, s: &Setting) -> Option<String> {
        let (prefix, col, is_copy) = self.dual_slot_iq_info(s)?;
        let (any_sort, _) = self.compare_iq_col_modes(cols);
        let iq_spec = self.schema.camera.ui.as_ref().and_then(|u| u.image_quality.as_ref());
        let rm = self.find_stills_recording_media();
        let std_lbl = iq_standard_label(iq_spec);
        let s1_lbl = iq_slot1_label(iq_spec, rm);
        let s2_lbl = iq_slot2_label(iq_spec, rm);
        let mut base = match col {
            IqCol::Standard => {
                if is_copy {
                    format!("{prefix} ({std_lbl}, copy)")
                } else if !self.expert_hidden_settings() && self.camera_layout() && !self.menus().is_empty() && !any_sort {
                    prefix
                } else {
                    format!("{prefix} ({std_lbl})")
                }
            }
            IqCol::Slot1 => {
                if is_copy {
                    format!("{prefix} ({s1_lbl}, copy)")
                } else {
                    format!("{prefix} ({s1_lbl})")
                }
            }
            IqCol::Slot2 => {
                if is_copy {
                    format!("{prefix} ({s2_lbl}, copy)")
                } else {
                    format!("{prefix} ({s2_lbl})")
                }
            }
        };
        if is_main && !base.to_ascii_lowercase().starts_with(&tile_or_group.to_ascii_lowercase()) {
            base = format!("{tile_or_group}: {base}");
        }
        if self.shows_record_ids() {
            base = format!("{base}  {}", s.record_id_hex());
        }
        Some(base)
    }

    /// Compact cache key representing active `Image Quality Settings` gating across `cols` (`0` when unfiltered).
    pub(crate) fn compare_iq_cache_key(&self, cols: Option<&[Col]>) -> u16 {
        let Some(cols) = cols else { return 0 };
        if self.expert_hidden_settings() || !self.camera_layout() || self.menus().is_empty() || self.primary_doc().is_none() {
            return 0;
        }
        let Some((std_a, std_r, std_j, s1_a, s1_r, s1_j, s2_a, s2_r, s2_j, aj, ah, any_ed)) = self.eval_compare_iq_gates(cols) else {
            return 0;
        };
        let mut mask = 1u16;
        for (bit, on) in [
            (std_a, 1), (std_r, 2), (std_j, 3),
            (s1_a, 4), (s1_r, 5), (s1_j, 6),
            (s2_a, 7), (s2_r, 8), (s2_j, 9),
            (aj, 10), (ah, 11), (any_ed, 12),
        ] {
            if bit {
                mask |= 1u16 << on;
            }
        }
        mask
    }

    #[allow(clippy::type_complexity)]
    fn eval_compare_iq_gates(&self, cols: &[Col]) -> Option<(bool, bool, bool, bool, bool, bool, bool, bool, bool, bool, bool, bool)> {
        let iq = self.schema.camera.ui.as_ref()?.image_quality.as_ref()?;
        let valid_cols = {
            let base_cols = self.active_filter_cols(cols);
            let movie_menus = self.schema.camera.ui.as_ref().map(|u| u.movie_menus.as_slice()).unwrap_or(&[]);
            let still_cols: Vec<Col> = base_cols
                .iter()
                .copied()
                .filter(|&c| self.col_effective_menu(c).is_none_or(|m| !movie_menus.iter().any(|mm| mm == m)))
                .collect();
            if still_cols.is_empty() { base_cols } else { still_cols }
        };
        if valid_cols.is_empty() {
            return None;
        }
        let dual_slot = iq_is_dual_slot(iq);
        let rm = dual_slot.then(|| self.find_stills_recording_media()).flatten();
        let fmt_row = iq_file_format_row(iq);
        let lookup_key = |k: Option<&str>| k.and_then(|key| self.index_of_key(key)).map(|i| &self.schema.settings[i]);
        let (fmt_std, fmt_s1, fmt_s2) = (
            lookup_key(fmt_row.and_then(|r| r.standard_key.as_deref())),
            lookup_key(fmt_row.and_then(|r| r.slot1_key.as_deref())),
            lookup_key(fmt_row.and_then(|r| r.slot2_key.as_deref())),
        );
        let jh_sw = lookup_key(iq.jh_switch_key.as_deref());

        let (mut std_active, mut std_raw, mut std_jh) = (false, false, false);
        let (mut s1_active, mut s1_raw, mut s1_jh) = (false, false, false);
        let (mut s2_active, mut s2_raw, mut s2_jh) = (false, false, false);
        let (mut any_jpeg, mut any_heif) = (false, false);

        let gate_in = |c: Col, fs: Option<&Setting>, col: IqCol| -> (bool, bool) {
            let Some(f) = fs else { return (true, true); };
            let sec = if f.in_sets { c.section } else { 0 };
            let fv = self.col_value(Col::with_mode(c.src, sec, None), f);
            iq_row_gates(fmt_row, col, fv)
        };

        for &c in &valid_cols {
            let (col_sort, col_std) = if !dual_slot {
                (false, true)
            } else {
                match rm {
                    Some(r) => {
                        let rm_sec = if r.in_sets { c.section } else { 0 };
                        let sort_val = iq.sort_value;
                        match self.col_value(Col::with_mode(c.src, rm_sec, None), r) {
                            Some(v) if sort_val.is_some() && Some(v) == sort_val => (true, false),
                            Some(_) => (false, true),
                            None => (true, true),
                        }
                    }
                    None => (true, true),
                }
            };
            if col_std {
                std_active = true;
                let (r, j) = gate_in(c, fmt_std, IqCol::Standard);
                std_raw |= r;
                std_jh |= j;
            }
            if col_sort {
                s1_active = true;
                s2_active = true;
                let (r1, j1) = gate_in(c, fmt_s1, IqCol::Slot1);
                s1_raw |= r1;
                s1_jh |= j1;
                let (r2, j2) = gate_in(c, fmt_s2, IqCol::Slot2);
                s2_raw |= r2;
                s2_jh |= j2;
            }
            if let Some(sw) = jh_sw {
                let sw_sec = if sw.in_sets { c.section } else { 0 };
                let sw_v = self.col_value(Col::with_mode(c.src, sw_sec, None), sw);
                match iq_is_heif(iq, sw_v) {
                    Some(true) => any_heif = true,
                    Some(false) => any_jpeg = true,
                    None => { any_jpeg = true; any_heif = true; }
                }
            } else {
                any_jpeg = true;
                any_heif = true;
            }
        }
        let any_iq_edited = iq.rows.iter()
            .flat_map(|r| [&r.standard_key, &r.slot1_key, &r.slot2_key].into_iter().flatten())
            .filter_map(|k| self.index_of_key(k).map(|i| &self.schema.settings[i]))
            .any(|ls| {
                valid_cols.iter().any(|c| {
                    c.editable() && self.doc_for(c.src).is_some_and(|doc| {
                        Self::setting_changed_in(doc, if ls.in_sets { c.section } else { 0 }, ls)
                    })
                })
            });
        Some((std_active, std_raw, std_jh, s1_active, s1_raw, s1_jh, s2_active, s2_raw, s2_jh, any_jpeg, any_heif, any_iq_edited))
    }

    pub(crate) fn filter_compare_iq_rows(&self, rows: &[Row], cols: &[Col]) -> Option<Vec<Row>> {
        if self.expert_hidden_settings() || !self.camera_layout() || self.menus().is_empty() || self.primary_doc().is_none() {
            return None;
        }
        let iq = self.schema.camera.ui.as_ref()?.image_quality.as_ref()?;
        let (std_active, std_raw, std_jh, s1_active, s1_raw, s1_jh, s2_active, s2_raw, s2_jh, any_jpeg, any_heif, _) =
            self.eval_compare_iq_gates(cols)?;
        let valid_cols = self.active_filter_cols(cols);
        let separate_jh = iq_has_separate_jh(iq);
        let row_edited = |linked: &[Setting]| -> bool {
            valid_cols.iter().any(|c| {
                c.editable() && self.doc_for(c.src).is_some_and(|doc| {
                    linked.iter().any(|ls| Self::setting_changed_in(doc, if ls.in_sets { c.section } else { 0 }, ls))
                })
            })
        };

        let keep_row = |r: &Row| -> bool {
            let def = self.def_of(&r.2[0]);
            let Some((spec_row, col, _)) = iq_setting_info(iq, def) else {
                return true;
            };
            if row_edited(&r.2) {
                return true;
            }
            let (active, raw_ok, jh_ok) = match col {
                IqCol::Standard => (std_active, std_raw, std_jh),
                IqCol::Slot1 => (s1_active, s1_raw, s1_jh),
                IqCol::Slot2 => (s2_active, s2_raw, s2_jh),
            };
            if !active {
                return false;
            }
            let gate = spec_row.gate.as_deref().unwrap_or("always");
            iq_gate_matches(gate, raw_ok, jh_ok, any_jpeg, any_heif, separate_jh)
        };

        if rows.iter().all(&keep_row) {
            None
        } else {
            Some(rows.iter().filter(|r| keep_row(r)).cloned().collect())
        }
    }

    fn active_main_iq_resolved(&self, doc: &Doc, target: usize) -> Option<MainIqResolved> {
        if !self.camera_layout() || self.menus().is_empty() || self.expert_hidden_settings() {
            return None;
        }
        let iq = self.schema.camera.ui.as_ref()?.image_quality.as_ref()?;
        if !iq_is_dual_slot(iq) {
            return None;
        }
        let separate_jh = iq_has_separate_jh(iq);
        let sort_val = iq.sort_value;
        let is_sort = sort_val.is_some() && self.find_stills_recording_media().and_then(|r| {
            let rm_sec = if r.in_sets { target } else { 0 };
            doc.value(rm_sec, r.slot())
        }) == sort_val;
        let (any_jpeg, any_heif) = iq.jh_switch_key.as_deref()
            .and_then(|k| self.index_of_key(k))
            .map(|i| &self.schema.settings[i])
            .and_then(|sw| {
                let sw_sec = if sw.in_sets { target } else { 0 };
                iq_is_heif(iq, doc.value(sw_sec, sw.slot()))
            })
            .map_or((true, true), |is_h| if is_h { (false, true) } else { (true, false) });
        let fmt_row = iq_file_format_row(iq);

        let collect_col = |want: IqCol| -> Vec<(Setting, String, IqCol)> {
            let fmt_key = fmt_row.and_then(|fr| match want {
                IqCol::Standard => fr.standard_key.as_deref(),
                IqCol::Slot1 => fr.slot1_key.as_deref(),
                IqCol::Slot2 => fr.slot2_key.as_deref(),
            });
            let (raw_ok, jh_ok) = fmt_key
                .and_then(|k| self.index_of_key(k))
                .map(|i| &self.schema.settings[i])
                .map_or((true, true), |f| {
                    let fsec = if f.in_sets { target } else { 0 };
                    iq_row_gates(fmt_row, want, doc.value(fsec, f.slot()))
                });
            let mut items: Vec<(Setting, String, IqCol)> = Vec::new();
            for r in &iq.rows {
                let key_opt = match want {
                    IqCol::Standard => r.standard_key.as_deref(),
                    IqCol::Slot1 => r.slot1_key.as_deref(),
                    IqCol::Slot2 => r.slot2_key.as_deref(),
                };
                let Some(k) = key_opt else { continue };
                let Some(idx) = self.index_of_key(k) else { continue };
                let s = &self.schema.settings[idx];
                if Self::expert_only(s) || !kept_in(s, target) {
                    continue;
                }
                let sec = if s.in_sets { target } else { 0 };
                let edited = Self::setting_changed_in(doc, sec, s);
                let gate = r.gate.as_deref().unwrap_or("always");
                if !edited && !iq_gate_matches(gate, raw_ok, jh_ok, any_jpeg, any_heif, separate_jh) {
                    continue;
                }
                items.push((s.clone(), r.label.clone(), want));
            }
            items
        };

        let out = if is_sort {
            let mut both = collect_col(IqCol::Slot1);
            both.extend(collect_col(IqCol::Slot2));
            both
        } else {
            collect_col(IqCol::Standard)
        };
        (!out.is_empty()).then_some((is_sort, out))
    }

    pub(crate) fn active_main_iq_settings(&self, doc: &Doc, target: usize) -> Option<Vec<(Setting, String)>> {
        let (is_sort, entries) = self.active_main_iq_resolved(doc, target)?;
        let iq_head = self.schema.camera.ui.as_ref()
            .and_then(|u| u.image_quality.as_ref())
            .and_then(|q| q.heading.as_deref())
            .unwrap_or("Image Quality");
        let out = entries
            .into_iter()
            .map(|(s, prefix, col)| {
                let lbl = if is_sort {
                    match col {
                        IqCol::Slot1 => format!("{iq_head} – {prefix} (Slot 1)"),
                        IqCol::Slot2 => format!("{iq_head} – {prefix} (Slot 2)"),
                        IqCol::Standard => format!("{iq_head} – {prefix}"),
                    }
                } else {
                    format!("{iq_head} – {prefix}")
                };
                (s, lbl)
            })
            .collect();
        Some(out)
    }

    pub(crate) fn main_iq_tile_summary(&self, doc: &Doc, target: usize) -> Option<(String, String)> {
        let (is_sort, entries) = self.active_main_iq_resolved(doc, target)?;
        let fmt_pair = |s: &Setting, _prefix: &str| -> (String, String) {
            let sec = if s.in_sets { target } else { 0 };
            let v = doc.value(sec, s.slot());
            let full = Self::describe(s, v);
            let short = v.and_then(|val| s.short_label_for(val)).map(str::to_string).unwrap_or_else(|| full.clone());
            (short, full)
        };
        if !is_sort {
            let mut shorts = Vec::new();
            let mut fulls = Vec::new();
            for (s, prefix, _) in &entries {
                let (sh, fu) = fmt_pair(s, prefix);
                shorts.push(sh);
                fulls.push(fu);
            }
            let badge = shorts.join(" · ");
            let full_str = fulls.join(" · ");
            let hover = if badge != full_str { full_str } else { String::new() };
            return Some((badge, hover));
        }
        let (mut s1_sh, mut s1_fu, mut s2_sh, mut s2_fu) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (s, prefix, col) in &entries {
            let (sh, fu) = fmt_pair(s, prefix);
            match col {
                IqCol::Slot1 => {
                    s1_sh.push(sh);
                    s1_fu.push(fu);
                }
                IqCol::Slot2 => {
                    s2_sh.push(sh);
                    s2_fu.push(fu);
                }
                IqCol::Standard => {}
            }
        }
        let s1_badge = if s1_sh.is_empty() { "—".to_string() } else { s1_sh.join(" · ") };
        let s2_badge = if s2_sh.is_empty() { "—".to_string() } else { s2_sh.join(" · ") };
        let s1_hover = if s1_fu.is_empty() { "—".to_string() } else { s1_fu.join(" · ") };
        let s2_hover = if s2_fu.is_empty() { "—".to_string() } else { s2_fu.join(" · ") };
        let badge = format!("1: {s1_badge}  ·  2: {s2_badge}");
        let hover = format!("Slot 1: {s1_hover}\nSlot 2: {s2_hover}");
        Some((badge, hover))
    }

    /// Dynamically resolve active per-codec `Rec Frame Rate` and `(codec, frame_rate)` `Record Setting` records for
    /// codec-dependent `Main` tiles across `Movie`, `S&Q`, and `Time-lapse`.
    #[allow(clippy::type_complexity)]
    pub(crate) fn active_main_codec_tile_settings(
        &self,
        doc: &Doc,
        target: usize,
        tile_set_name: Option<&str>,
        tile: &Tile,
    ) -> Option<(Vec<Setting>, Option<(String, String)>)> {
        if !self.camera_layout() || self.menus().is_empty() || self.expert_hidden_settings() {
            return None;
        }
        let want_role = tile.role.as_deref()?;
        if !matches!(want_role, "codec_frame_rate" | "codec_record_setting") {
            return None;
        }
        let keys = tile.keys_for(target);
        if keys.is_empty() {
            return None;
        }
        let ui = self.schema.camera.ui.as_ref()?;
        let cg = tile_set_name
            .and_then(|tsn| ui.codec_groups.iter().find(|c| c.tile_set.as_deref() == Some(tsn)))
            .or_else(|| {
                ui.codec_groups.iter().find(|cg| {
                    keys.iter().any(|k| cg.formats.iter().any(|f| {
                        f.fps_key.as_deref() == Some(*k)
                            || f.playback_fps_key.as_deref() == Some(*k)
                            || f.capture_fps_key.as_deref() == Some(*k)
                            || f.record_setting_key.as_deref() == Some(*k)
                            || f.record_setting_by_rate.iter().any(|r| r.key == *k)
                    }))
                })
            })?;
        let kind = CodecKind::from_str(&cg.kind);
        let ff_s = &self.schema.settings[self.index_of_key(cg.file_format_key.as_deref()?)?];
        let ff_sec = if ff_s.in_sets { target } else { 0 };
        let ff_val = doc.value(ff_sec, ff_s.slot());
        let active_codec = ff_val
            .and_then(|v| ff_s.label_for(v))
            .map(str::trim)
            .filter(|l| !l.is_empty() && *l != "—")?;

        let (rec_key, _cap_key, rs_key) = codec_active_keys_for_format(cg, ff_val, |k| {
            let idx = self.index_of_key(k)?;
            let rs = &self.schema.settings[idx];
            let sec = if rs.in_sets { target } else { 0 };
            doc.value(sec, rs.slot())
        });
        let has_tagged_rec = cg.formats.iter().any(|f| f.fps_key.is_some() || f.playback_fps_key.is_some());
        let has_tagged_rs = cg.formats.iter().any(|f| f.record_setting_key.is_some() || !f.record_setting_by_rate.is_empty());
        let active_rec_rate = rec_key.as_deref().and_then(|k| self.index_of_key(k)).map(|i| &self.schema.settings[i]);
        let active_rs = rs_key.as_deref().and_then(|k| self.index_of_key(k)).map(|i| &self.schema.settings[i]);

        let mut out: Vec<Setting> = Vec::new();
        let mut badge_override: Option<(String, String)> = None;
        for k in keys {
            let Some(orig_idx) = self.index_of_key(k) else { continue };
            let orig_s = &self.schema.settings[orig_idx];
            let orig_kind = codec_row_kind_for(cg, orig_s);
            let chosen: Option<&Setting> = match orig_kind {
                CodecRowKind::RecFrameRate => {
                    if has_tagged_rec && active_rec_rate.is_none() {
                        badge_override = Some((
                            "—".to_string(),
                            format!("Unavailable for the active File Format ({active_codec})."),
                        ));
                        None
                    } else {
                        Some(active_rec_rate.unwrap_or(orig_s))
                    }
                }
                CodecRowKind::RecordSetting => {
                    if has_tagged_rs && active_rs.is_none() {
                        let why = if kind != CodecKind::Movie && has_tagged_rec && active_rec_rate.is_none() {
                            format!("Unavailable for the active File Format ({active_codec}).")
                        } else {
                            format!("Fixed by frame rate in {active_codec}; no separate Record Setting applies.")
                        };
                        badge_override = Some(("—".to_string(), why));
                        None
                    } else {
                        Some(active_rs.unwrap_or(orig_s))
                    }
                }
                _ => Some(orig_s),
            };
            if let Some(cs) = chosen {
                if !out.iter().any(|x| x.key == cs.key) {
                    out.push(cs.clone());
                }
            }
        }
        Some((out, badge_override))
    }
}

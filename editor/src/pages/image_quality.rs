//! Camera-style `Image Quality Settings` (Standard vs Sort Recording `Slot 1 | Slot 2`) and
//! active-codec `Movie Settings` / `S&Q Settings` / `Time-lapse Settings` with live S&Q speed readout.
//!
//! All detection relies strictly on definition setting labels, row paths, and option values (decision 20).

use crate::*;

use crate::pages::menu_view::{heading_span, ROW_INDENT as INDENT};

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
}

pub(crate) struct ImageQualityBlock {
    pub(crate) rec_media: Option<Setting>,
    pub(crate) has_dual_slots: bool,
    pub(crate) jh_switch_idx: Option<usize>,
    pub(crate) rows: Vec<IqMatrixRow>,
    pub(crate) expert_rows: Vec<usize>,
    pub(crate) extra_lines: Vec<usize>,
}

pub(crate) struct RecMediaBlock {
    pub(crate) row_indices: Vec<usize>,
    pub(crate) expert_rows: Vec<usize>,
}

fn is_rec_media_still(s: &Setting) -> bool {
    s.values.iter().any(|(_, l)| l == "Sort Recording")
        || s.row_words(1) == Some("Still")
        || (s.name.starts_with("Recording Media") && !s.name.contains("Movie") && !s.name.ends_with("#1"))
}

fn is_rec_media_movie(s: &Setting) -> bool {
    s.name.contains("Movie")
        || s.name.ends_with("#1")
        || s.row_words(1) == Some("Movie")
        || s.row.last().map(String::as_str) == Some("Recording Media")
}

fn rec_media_rank(s: &Setting) -> u8 {
    if is_rec_media_still(s) {
        0
    } else if is_rec_media_movie(s) {
        1
    } else if s.name.to_ascii_lowercase().contains("auto switch")
        || s.row.last().is_some_and(|l| l.to_ascii_lowercase().contains("auto switch"))
    {
        2
    } else {
        3
    }
}

pub(crate) fn rec_media_block(
    lines: &[Line],
    rows: &[Vec<Setting>],
    start_li: usize,
) -> Option<(usize, RecMediaBlock)> {
    let Line::Heading { label, depth: 0, .. } = lines.get(start_li)? else {
        return None;
    };
    if label != "Rec. Media Settings" {
        return None;
    }
    let mut end_li = heading_span(lines, start_li)?;
    while matches!(lines.get(end_li), Some(Line::Heading { label, depth: 0, .. }) if label == "Rec. Media Settings") {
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
    row_indices.sort_by_key(|&ri| rec_media_rank(&rows[ri][0]));
    Some((end_li, RecMediaBlock { row_indices, expert_rows }))
}

fn parse_plain_iq_name(def_name: &str, s: &Setting) -> Option<(String, IqCol)> {
    let canon = match def_name.trim().to_ascii_lowercase().as_str() {
        "file format" => {
            let has_xavc = s.values.iter().any(|(_, l)| l.contains("XAVC"));
            let has_still = s.values.iter().any(|(_, l)| {
                let u = l.to_ascii_uppercase();
                u.contains("RAW") || u.contains("JPEG") || u.contains("HEIF")
            });
            if has_xavc || !has_still {
                return None;
            }
            "File Format"
        }
        "raw file type" => "RAW File Type",
        "jpeg quality" => "JPEG Quality",
        "heif quality" => "HEIF Quality",
        "jpeg/heif quality" => "JPEG/HEIF Quality",
        "jpeg image size" => "JPEG Image Size",
        "heif image size" => "HEIF Image Size",
        "jpeg/heif image size" => "JPEG/HEIF Image Size",
        _ => return None,
    };
    Some((canon.to_string(), IqCol::Standard))
}

pub(crate) fn parse_iq_setting_name(def_name: &str, s: &Setting) -> Option<(String, IqCol, bool)> {
    let trimmed = def_name.trim();
    if trimmed.ends_with(')') {
        if let Some(open) = trimmed.rfind('(') {
            let prefix = trimmed[..open].trim();
            if !prefix.is_empty() {
                let raw_tag = trimmed[open + 1..trimmed.len() - 1].trim().to_ascii_lowercase();
                let (tag, is_copy) = match raw_tag.strip_suffix(", copy") {
                    Some(base) => (base.trim(), true),
                    None => (raw_tag.as_str(), false),
                };
                let col = match tag {
                    "one slot" | "stills" | "single / simult." => Some(IqCol::Standard),
                    "slot 1" | "slot 1 stills" => Some(IqCol::Slot1),
                    "slot 2" | "slot 2 stills" => Some(IqCol::Slot2),
                    _ => None,
                };
                if let Some(c) = col {
                    return Some((prefix.to_string(), c, is_copy));
                }
            }
        }
    }
    parse_plain_iq_name(def_name, s).map(|(p, c)| (p, c, false))
}

pub(crate) fn parse_iq_name(def_name: &str, s: &Setting) -> Option<(String, IqCol)> {
    parse_iq_setting_name(def_name, s).and_then(|(p, c, is_copy)| (!is_copy).then_some((p, c)))
}

pub(crate) fn non_sort_iq_col_header(rm_label: Option<&str>, show_all: bool) -> &'static str {
    if show_all {
        return "Single / Simult.";
    }
    match rm_label {
        Some("Slot 1") => "Slot 1",
        Some("Slot 2") => "Slot 2",
        Some("Simult. Recording") => "Slot 1 & 2",
        _ => "Value",
    }
}

pub(crate) fn format_gating_for_label(fmt_label: &str) -> (bool, bool) {
    let up = fmt_label.trim().to_ascii_uppercase();
    if up.is_empty() || up == "—" {
        return (true, true);
    }
    let has_raw = up.contains("RAW");
    let has_jh = up.contains("JPEG") || up.contains("HEIF");
    if !has_raw && !has_jh {
        (true, true)
    } else {
        (has_raw, has_jh)
    }
}

pub(crate) fn image_quality_block(
    lines: &[Line],
    rows: &[Vec<Setting>],
    def_names: &[String],
    rec_media: Option<Setting>,
    start_li: usize,
) -> Option<(usize, ImageQualityBlock)> {
    let Line::Heading { label, depth, .. } = lines.get(start_li)? else {
        return None;
    };
    if label != "Image Quality Settings" || *depth != 0 {
        return None;
    }
    let end_li = heading_span(lines, start_li)?;
    let mut matrix_rows: Vec<IqMatrixRow> = Vec::new();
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
        let dname = def_names.get(*index).map(String::as_str).unwrap_or(&s.name);
        let Some((param, col)) = parse_iq_name(dname, s) else {
            extra_lines.push(li);
            continue;
        };
        match col {
            IqCol::Standard => std_cnt += 1,
            IqCol::Slot1 => s1_cnt += 1,
            IqCol::Slot2 => s2_cnt += 1,
        }
        let pos = match matrix_rows.iter().position(|r| r.label.eq_ignore_ascii_case(&param)) {
            Some(p) => p,
            None => {
                matrix_rows.push(IqMatrixRow {
                    label: param,
                    std_idx: None,
                    s1_idx: None,
                    s2_idx: None,
                });
                matrix_rows.len() - 1
            }
        };
        let slot = &mut matrix_rows[pos];
        match col {
            IqCol::Standard if slot.std_idx.is_none() => slot.std_idx = Some(*index),
            IqCol::Slot1 if slot.s1_idx.is_none() => slot.s1_idx = Some(*index),
            IqCol::Slot2 if slot.s2_idx.is_none() => slot.s2_idx = Some(*index),
            _ => extra_lines.push(li),
        }
    }

    let has_dual_slots = std_cnt >= 2 && s1_cnt >= 2 && s2_cnt >= 2;
    let is_single_slot = std_cnt >= 3 && s1_cnt == 0 && s2_cnt == 0;
    if !has_dual_slots && !is_single_slot {
        return None;
    }

    let jh_switch_idx = rows.iter().position(|r| {
        !App::expert_only(&r[0])
            && r[0].row.as_slice() == ["JPEG/HEIF Switch"]
            && r[0].values.iter().any(|(_, l)| l.to_ascii_uppercase().starts_with("HEIF"))
    });

    Some((
        end_li,
        ImageQualityBlock {
            rec_media: if has_dual_slots { rec_media } else { None },
            has_dual_slots,
            jh_switch_idx,
            rows: matrix_rows,
            expert_rows,
            extra_lines,
        },
    ))
}

pub(crate) fn single_slot_image_quality_block(
    lines: &[Line],
    rows: &[Vec<Setting>],
    def_names: &[String],
    start_li: usize,
) -> Option<(usize, ImageQualityBlock)> {
    let Line::Row { index: first_idx, depth: 0 } = lines.get(start_li)? else {
        return None;
    };
    let first_s = &rows[*first_idx][0];
    let first_dname = def_names.get(*first_idx).map(String::as_str).unwrap_or(&first_s.name);
    if App::expert_only(first_s)
        || !parse_plain_iq_name(first_dname, first_s).is_some_and(|(p, _)| p == "File Format")
    {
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
        let dname = def_names.get(*index).map(String::as_str).unwrap_or(&s.name);
        if App::expert_only(s) {
            if parse_plain_iq_name(dname, s).is_some() {
                expert_rows.push(*index);
                end_li += 1;
                continue;
            }
            break;
        }
        let Some((param, IqCol::Standard)) = parse_iq_name(dname, s) else {
            break;
        };
        if param == "File Format" && matrix_rows.iter().any(|r| r.label == "File Format") {
            break;
        }
        if !matrix_rows.iter().any(|r| r.label.eq_ignore_ascii_case(&param)) {
            matrix_rows.push(IqMatrixRow {
                label: param,
                std_idx: Some(*index),
                s1_idx: None,
                s2_idx: None,
            });
        }
        end_li += 1;
    }
    if matrix_rows.len() < 3 {
        return None;
    }
    let jh_switch_idx = rows.iter().position(|r| {
        !App::expert_only(&r[0])
            && r[0].row.as_slice() == ["JPEG/HEIF Switch"]
            && r[0].values.iter().any(|(_, l)| l.to_ascii_uppercase().starts_with("HEIF"))
    });
    Some((
        end_li,
        ImageQualityBlock {
            rec_media: None,
            has_dual_slots: false,
            jh_switch_idx,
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
    pub(crate) codec: Option<String>,
    pub(crate) rate_tokens: Vec<String>,
    pub(crate) derived: bool,
}

pub(crate) struct CodecSettingsBlock {
    pub(crate) kind: CodecKind,
    pub(crate) file_format_idx: usize,
    pub(crate) entries: Vec<CodecEntry>,
    pub(crate) expert_rows: Vec<usize>,
    pub(crate) extra_lines: Vec<usize>,
}

fn extract_trailing_parens(name: &str) -> Option<&str> {
    let trimmed = name.trim();
    if !trimmed.ends_with(')') {
        return None;
    }
    let open = trimmed.rfind('(')?;
    Some(trimmed[open + 1..trimmed.len() - 1].trim())
}

fn extract_codec_and_rates(def_name: &str, sorted_codecs: &[String]) -> (Option<String>, Vec<String>) {
    let Some(paren) = extract_trailing_parens(def_name) else {
        return (None, Vec::new());
    };
    let codec = sorted_codecs.iter().find(|c| paren.contains(c.as_str())).cloned();
    let mut rem = if let Some(ref c) = codec {
        paren.replacen(c.as_str(), " ", 1)
    } else {
        paren.to_string()
    };
    for strip_word in ["Time-lapse", "S&Q", "Movie"] {
        rem = rem.replace(strip_word, " ");
    }
    let mut rates = Vec::new();
    for part in rem.split([',', ' ']) {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        for sub in p.split('/') {
            let tok = sub.trim().to_ascii_lowercase();
            if tok.ends_with('p') && tok.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                rates.push(tok);
            }
        }
    }
    (codec, rates)
}

pub(crate) fn rate_candidates_pub(rate_label: &str) -> (Option<&'static str>, Option<&'static str>) {
    rate_candidates(rate_label)
}

fn rate_candidates(rate_label: &str) -> (Option<&'static str>, Option<&'static str>) {
    let low = rate_label.split("  [").next().unwrap_or(rate_label).trim().to_ascii_lowercase();
    let norm = low.replace("24 00p", "24.00p");
    if norm == "24.00p" {
        return (Some("24.00p"), Some("24p"));
    }
    match norm.as_str() {
        "60p" | "59.94p" => (Some("60p"), None),
        "50p" => (Some("50p"), Some("60p")),
        "30p" | "29.97p" => (Some("30p"), None),
        "25p" => (Some("25p"), Some("30p")),
        "24p" | "23.98p" => (Some("24p"), None),
        "120p" | "119.88p" => (Some("120p"), None),
        "100p" => (Some("100p"), Some("120p")),
        _ => (None, None),
    }
}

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

pub(crate) fn sq_speed_summary(capture_label: &str, playback_label: &str) -> Option<String> {
    let cap = parse_nominal_fps(capture_label)?;
    let rec = parse_nominal_fps(playback_label)?;
    let cap_clean = capture_label.split("  [").next().unwrap_or(capture_label).trim();
    let rec_clean = playback_label.split("  [").next().unwrap_or(playback_label).trim();
    if cap > rec + 1e-4 {
        let slow = cap / rec;
        let speed = rec / cap;
        Some(format!("{cap_clean} → {rec_clean} · {}× slower ({speed:.2}×)", format_factor(slow)))
    } else if rec > cap + 1e-4 {
        let fast = rec / cap;
        Some(format!("{cap_clean} → {rec_clean} · {}× faster", format_factor(fast)))
    } else {
        Some(format!("{cap_clean} → {rec_clean} · 1× speed (no audio)"))
    }
}

pub(crate) fn timelapse_speed_summary(interval_label: &str, playback_label: &str) -> Option<String> {
    let iv_clean = interval_label.split("  [").next().unwrap_or(interval_label).trim();
    let secs: f64 = iv_clean.to_ascii_lowercase().strip_suffix('s')?.trim().parse().ok()?;
    let rec = parse_nominal_fps(playback_label)?;
    let rec_clean = playback_label.split("  [").next().unwrap_or(playback_label).trim();
    if secs <= 0.0 {
        return None;
    }
    Some(format!("{iv_clean} interval · {rec_clean} · {}× faster", format_factor(secs * rec)))
}

pub(crate) fn classify_codec_row(dname: &str, s: &Setting, codecs: &[String]) -> (CodecRowKind, Option<String>, Vec<String>, bool) {
    let low = dname.to_ascii_lowercase();
    let tail = s.row.last().map(String::as_str).unwrap_or("");
    let (codec, rate_tokens) = extract_codec_and_rates(dname, codecs);
    let derived = low.contains("active format") || s.note.to_ascii_lowercase().contains("derived");
    let rkind = if tail == "Rec Frame Rate" || low.starts_with("rec frame rate") {
        CodecRowKind::RecFrameRate
    } else if tail == "Frame Rate" || low.starts_with("s&q frame rate") || low.starts_with("frame rate") {
        CodecRowKind::CaptureFrameRate
    } else if tail == "Interval Time" || low.contains("interval time") {
        CodecRowKind::IntervalTime
    } else if tail == "Record Setting" || low.starts_with("record setting") {
        CodecRowKind::RecordSetting
    } else {
        CodecRowKind::Other
    };
    (rkind, codec, rate_tokens, derived)
}

pub(crate) fn bind_missing_movie_rec_codec(entries: &mut [CodecEntry], codecs: &[String], kind: CodecKind) {
    let tagged_rec_codecs: std::collections::HashSet<&str> = entries
        .iter()
        .filter(|e| e.kind == CodecRowKind::RecFrameRate && !e.derived)
        .filter_map(|e| e.codec.as_deref())
        .collect();
    if tagged_rec_codecs.is_empty() {
        return;
    }
    let missing: Vec<String> = codecs
        .iter()
        .filter(|c| !tagged_rec_codecs.contains(c.as_str()))
        .cloned()
        .collect();
    let bare_rec_idxs: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter(|(_, e)| e.kind == CodecRowKind::RecFrameRate && e.codec.is_none() && !e.derived)
        .map(|(i, _)| i)
        .collect();
    if missing.len() == 1 && bare_rec_idxs.len() == 1 && kind == CodecKind::Movie {
        entries[bare_rec_idxs[0]].codec = Some(missing[0].clone());
    } else if missing.is_empty() {
        for i in bare_rec_idxs {
            entries[i].derived = true;
        }
    }
}

fn iq_param_order(prefix: &str) -> u8 {
    match prefix.trim().to_ascii_lowercase().as_str() {
        "file format" => 0,
        "raw file type" => 1,
        "jpeg quality" | "jpeg/heif quality" => 2,
        "heif quality" => 3,
        "jpeg image size" | "jpeg/heif image size" => 4,
        "heif image size" => 5,
        _ => 6,
    }
}

pub(crate) fn codec_settings_block(
    lines: &[Line],
    rows: &[Vec<Setting>],
    def_names: &[String],
    start_li: usize,
) -> Option<(usize, CodecSettingsBlock)> {
    let Line::Heading { label, depth, .. } = lines.get(start_li)? else {
        return None;
    };
    if *depth != 0 {
        return None;
    }
    let kind = match label.as_str() {
        "Movie Settings" => CodecKind::Movie,
        "S&Q Settings" => CodecKind::Sq,
        "Time-lapse Settings" => CodecKind::Timelapse,
        _ => return None,
    };
    let file_format_idx = rows.iter().position(|r| {
        let s = &r[0];
        s.placed()
            && !App::expert_only(s)
            && s.row.as_slice() == ["File Format"]
            && s.values.iter().any(|(_, l)| l.contains("XAVC"))
    })?;
    let end_li = heading_span(lines, start_li)?;

    let mut codecs: Vec<String> = rows[file_format_idx][0]
        .values
        .iter()
        .map(|(_, l)| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    codecs.sort_by_key(|c| std::cmp::Reverse(c.len()));
    codecs.dedup();
    if codecs.is_empty() {
        return None;
    }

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
        let dname = def_names.get(*index).map(String::as_str).unwrap_or(&s.name).trim();
        let (rkind, codec, rate_tokens, derived) = classify_codec_row(dname, s, &codecs);
        entries.push(CodecEntry {
            row_idx: *index,
            kind: rkind,
            codec,
            rate_tokens,
            derived,
        });
    }

    if entries.is_empty() {
        return None;
    }

    bind_missing_movie_rec_codec(&mut entries, &codecs, kind);

    Some((
        end_li,
        CodecSettingsBlock {
            kind,
            file_format_idx,
            entries,
            expert_rows,
            extra_lines,
        },
    ))
}

impl CodecSettingsBlock {
    pub(crate) fn resolve_visible_indices(&self, app: &App, active_rows: &[Vec<Setting>], show_all: bool) -> (String, Option<String>, Option<&'static str>, Vec<usize>) {
        let ff_s = &active_rows[self.file_format_idx][0];
        let active_codec = app.doc.as_ref()
            .and_then(|d| d.value(app.target, ff_s.slot()))
            .and_then(|v| ff_s.label_for(v))
            .unwrap_or("—")
            .trim()
            .to_string();

        let has_tagged_rec = self.entries.iter().any(|e| e.kind == CodecRowKind::RecFrameRate && e.codec.is_some());
        let has_tagged_rs = self.entries.iter().any(|e| e.kind == CodecRowKind::RecordSetting && e.codec.is_some());

        // 1. Active Rec Frame Rate row(s)
        let rec_rate_entry = if !has_tagged_rec {
            self.entries.iter().find(|e| e.kind == CodecRowKind::RecFrameRate && !e.derived)
        } else {
            self.entries.iter().find(|e| e.kind == CodecRowKind::RecFrameRate && !e.derived && e.codec.as_deref() == Some(active_codec.as_str()))
        };
        let rec_rate_label = rec_rate_entry.map(|e| {
            let s = &active_rows[e.row_idx][0];
            let v = app.doc.as_ref().and_then(|d| d.value(app.target, s.slot()));
            App::describe(s, v)
        });

        // 2. Active S&Q capture Frame Rate row
        let capture_entry = self.entries.iter()
            .find(|e| e.kind == CodecRowKind::CaptureFrameRate && e.codec.as_deref() == Some(active_codec.as_str()))
            .or_else(|| self.entries.iter().find(|e| e.kind == CodecRowKind::CaptureFrameRate && e.codec.is_none()));
        let capture_label = capture_entry.map(|e| {
            let s = &active_rows[e.row_idx][0];
            let v = app.doc.as_ref().and_then(|d| d.value(app.target, s.slot()));
            App::describe(s, v)
        });

        // 3. Active Interval Time row
        let interval_entry = self.entries.iter().find(|e| e.kind == CodecRowKind::IntervalTime);
        let interval_label = interval_entry.map(|e| {
            let s = &active_rows[e.row_idx][0];
            let v = app.doc.as_ref().and_then(|d| d.value(app.target, s.slot()));
            App::describe(s, v)
        });

        // 4. Active Record Setting matching (active_codec, rec_rate_label)
        let (pri_tok, fallback_tok) = rec_rate_label.as_deref().map_or((None, None), rate_candidates);
        let match_codec_rs: Vec<&CodecEntry> = if !has_tagged_rs {
            self.entries.iter().filter(|e| e.kind == CodecRowKind::RecordSetting).collect()
        } else {
            self.entries.iter().filter(|e| e.kind == CodecRowKind::RecordSetting && e.codec.as_deref() == Some(active_codec.as_str())).collect()
        };
        let active_rs: Option<&CodecEntry> = if !has_tagged_rs {
            match_codec_rs.first().copied()
        } else if !match_codec_rs.is_empty() {
            pri_tok.and_then(|tok| match_codec_rs.iter().find(|e| e.rate_tokens.iter().any(|t| t == tok)).copied())
                .or_else(|| fallback_tok.and_then(|tok| match_codec_rs.iter().find(|e| e.rate_tokens.iter().any(|t| t == tok)).copied()))
                .or_else(|| {
                    // Fallback to untagged bare Record Setting when a rate bucket was omitted under that codec
                    self.entries.iter().find(|e| e.kind == CodecRowKind::RecordSetting && e.codec.is_none())
                })
        } else {
            None
        };

        let speed_badge = match self.kind {
            CodecKind::Sq => capture_label.as_deref().zip(rec_rate_label.as_deref()).and_then(|(c, r)| sq_speed_summary(c, r)),
            CodecKind::Timelapse => interval_label.as_deref().zip(rec_rate_label.as_deref()).and_then(|(iv, r)| timelapse_speed_summary(iv, r)),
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
    pub(crate) fn image_quality_visible_rows(&self, block: &ImageQualityBlock, active_rows: &[Vec<Setting>], show_all: bool) -> (bool, Option<bool>, Vec<IqMatrixRow>) {
        let rm_label = block.rec_media.as_ref()
            .and_then(|o| self.doc.as_ref().and_then(|d| d.value(self.target, o.slot())).and_then(|v| o.label_for(v)));
        let is_sort = rm_label == Some("Sort Recording");
        let is_heif = block.jh_switch_idx.and_then(|i| {
            let s = &active_rows[i][0];
            self.doc.as_ref().and_then(|d| d.value(self.target, s.slot())).and_then(|v| s.label_for(v))
        }).map(|l| l.to_ascii_uppercase().starts_with("HEIF"));

        let separate_jh = block.rows.iter().any(|r| r.label.eq_ignore_ascii_case("JPEG Quality"))
            && block.rows.iter().any(|r| r.label.eq_ignore_ascii_case("HEIF Quality"));

        let rows: Vec<IqMatrixRow> = block.rows.iter().filter(|r| {
            if show_all || self.expert_hidden_settings() || !separate_jh {
                return true;
            }
            let any_edited = [r.std_idx, r.s1_idx, r.s2_idx].into_iter().flatten().any(|ri| active_rows[ri].iter().any(|s| self.changed(s)));
            if any_edited {
                return true;
            }
            match is_heif {
                Some(true) => !r.label.to_ascii_uppercase().starts_with("JPEG "),
                Some(false) => !r.label.to_ascii_uppercase().starts_with("HEIF "),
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
        let all_id = egui::Id::new(("iq_show_all", tab, gname, &fold_id, self.target));
        let mut show_all = ui.ctx().data(|d| d.get_temp::<bool>(all_id)).unwrap_or(false);
        let separate_jh = block.rows.iter().any(|r| r.label.eq_ignore_ascii_case("JPEG Quality"))
            && block.rows.iter().any(|r| r.label.eq_ignore_ascii_case("HEIF Quality"));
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
                            let tag = if heif { "Format: HEIF" } else { "Format: JPEG" };
                            ui.label(RichText::new(tag).small().color(tone::weak(&v)));
                        }
                        if block.has_dual_slots {
                            let cb = ui.checkbox(&mut show_all, RichText::new("All columns").small());
                            crate::window::widgets::record_detail_custom_widget(ui, in_detail, &cb);
                            if crate::window::widgets::take_detail_custom_activate(ui, in_detail, cb.id) {
                                show_all = !show_all;
                            }
                            ui.ctx().data_mut(|d| d.insert_temp(all_id, show_all));
                        } else if show_jh_toggle {
                            let cb = ui.checkbox(&mut show_all, RichText::new("Show JPEG & HEIF").small());
                            crate::window::widgets::record_detail_custom_widget(ui, in_detail, &cb);
                            if crate::window::widgets::take_detail_custom_activate(ui, in_detail, cb.id) {
                                show_all = !show_all;
                            }
                            ui.ctx().data_mut(|d| d.insert_temp(all_id, show_all));
                        }
                    });
                }

                let fmt_gate = |col_idx: Option<usize>| -> (bool, bool) {
                    let Some(ri) = col_idx else { return (true, true); };
                    let s = &active_rows[ri][0];
                    let v = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
                    format_gating_for_label(&Self::describe(s, v))
                };
                let (std_raw, std_jh) = fmt_gate(block.rows.first().and_then(|r| r.std_idx));
                let (s1_raw, s1_jh) = fmt_gate(block.rows.first().and_then(|r| r.s1_idx));
                let (s2_raw, s2_jh) = fmt_gate(block.rows.first().and_then(|r| r.s2_idx));

                let rm_label = block.rec_media.as_ref()
                    .and_then(|o| self.doc.as_ref().and_then(|d| d.value(self.target, o.slot())).and_then(|v| o.label_for(v)));
                let mut cols: Vec<(&str, bool, bool)> = Vec::new();
                if !block.has_dual_slots {
                    cols.push(("Value", std_raw, std_jh));
                } else if show_all {
                    cols.push((non_sort_iq_col_header(rm_label, true), std_raw, std_jh));
                    cols.push(("Slot 1", s1_raw, s1_jh));
                    cols.push(("Slot 2", s2_raw, s2_jh));
                } else if is_sort {
                    cols.push(("Slot 1", s1_raw, s1_jh));
                    cols.push(("Slot 2", s2_raw, s2_jh));
                } else {
                    cols.push((non_sort_iq_col_header(rm_label, false), std_raw, std_jh));
                }

                ui.add_space(3.0);
                egui::Grid::new(("iq_grid", tab, gname, &fold_id, self.target, cols.len()))
                    .striped(true)
                    .num_columns(1 + cols.len())
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Parameter").small().strong().color(tone::weak(&v)));
                        for (hdr, _, _) in &cols {
                            ui.label(RichText::new(*hdr).small().strong());
                        }
                        ui.end_row();

                        for r in &rows {
                            let param_low = r.label.to_ascii_lowercase();
                            let is_raw_row = param_low.contains("raw");
                            let is_jh_row = param_low.contains("quality") || param_low.contains("image size");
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
                                    let (_, raw_ok, jh_ok) = cols[ci];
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
                                let (_, raw_ok, jh_ok) = cols[ci];
                                let gated_off = foreign || (is_raw_row && !raw_ok) || (is_jh_row && !jh_ok);
                                let _ = self.draw_compact_iq_cell(ui, ("iq_c", ri, ci), ri, gated_off, ctx);
                            }
                            ui.end_row();
                        }
                        if block.has_dual_slots && block.rec_media.is_some() {
                            ui.label(RichText::new("Rec. Media Settings").small());
                            let btn = ui.small_button("Rec. Media Settings ›")
                                .on_hover_text("Open Shooting › Media › Rec. Media Settings");
                            crate::window::widgets::record_detail_custom_widget(ui, in_detail, &btn);
                            if btn.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, btn.id) {
                                self.pending_cross_jump = Some(PendingCrossJump::RecMediaSettings);
                            }
                            for _ in 1..cols.len() {
                                ui.label("");
                            }
                            ui.end_row();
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
        let still_ri = block.row_indices.iter().copied().find(|&ri| is_rec_media_still(&active_rows[ri][0]));
        let movie_ri = block.row_indices.iter().copied().find(|&ri| !is_rec_media_still(&active_rows[ri][0]) && is_rec_media_movie(&active_rows[ri][0]));
        let val_of = |ri: usize| -> String {
            let s = &active_rows[ri][0];
            let v = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
            Self::describe(s, v)
        };
        let still_txt = val_of(still_ri.or(block.row_indices.first().copied())?);
        let is_sort = still_txt == "Sort Recording";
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
        let rm_cnt = block.row_indices.iter().filter(|&&ri| {
            let s = &ctx.active_rows[ri][0];
            s.name.starts_with("Recording Media") || s.row.last().map(String::as_str) == Some("Recording Media")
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
                                let is_rm = s.name.starts_with("Recording Media") || s.row.last().map(String::as_str) == Some("Recording Media");
                                let lbl = if is_rm && rm_cnt >= 2 {
                                    if is_rec_media_still(s) {
                                        "Recording Media (Still)".to_string()
                                    } else {
                                        "Recording Media (Movie)".to_string()
                                    }
                                } else if is_rm {
                                    "Recording Media".to_string()
                                } else {
                                    s.row.last().filter(|l| *l != "Rec. Media Settings").cloned().unwrap_or_else(|| self.setting_title(s))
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
                        if self.has_rec_media_iq_link() {
                            ui.label(RichText::new("Image Quality Settings").small());
                            let btn = ui.small_button("Image Quality Settings ›")
                                .on_hover_text("Open Shooting › Image Quality/Rec › Image Quality Settings");
                            crate::window::widgets::record_detail_custom_widget(ui, in_detail, &btn);
                            if btn.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, btn.id) {
                                self.pending_cross_jump = Some(PendingCrossJump::ImageQualitySettings);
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
        let all_id = egui::Id::new(("codec_show_all", tab, gname, &fold_id, self.target));
        let mut show_all = ui.ctx().data(|d| d.get_temp::<bool>(all_id)).unwrap_or(false);
        let (codec, speed_badge, unavail_note, visible) = block.resolve_visible_indices(self, active_rows, show_all);
        let has_tagged = block.entries.iter().any(|e| e.codec.is_some());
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

    pub(crate) fn find_stills_recording_media(&self) -> Option<&Setting> {
        self.schema.settings.iter().find(|o| {
            o.placed()
                && o.tab == "Shooting"
                && !Self::expert_only(o)
                && o.values.iter().any(|(_, l)| l == "Sort Recording")
        }).or_else(|| {
            self.schema.settings.iter().find(|o| {
                o.placed()
                    && o.tab == "Shooting"
                    && !Self::expert_only(o)
                    && o.row.first().map(String::as_str) == Some("Rec. Media Settings")
                    && !o.name.contains("Movie")
                    && !o.name.ends_with("#1")
                    && o.values.iter().any(|(_, l)| l == "Slot 1")
                    && o.values.iter().any(|(_, l)| l == "Slot 2")
            })
        })
    }

    pub(crate) fn find_dual_slot_iq_lead(&self) -> Option<&Setting> {
        if !self.schema_has_dual_slot_iq() || self.find_stills_recording_media().is_none() {
            return None;
        }
        self.schema.settings.iter().find(|s| {
            s.placed()
                && !Self::expert_only(s)
                && s.row.first().map(String::as_str) == Some("Image Quality Settings")
        })
    }

    pub(crate) fn has_rec_media_iq_link(&self) -> bool {
        self.find_dual_slot_iq_lead().is_some()
    }

    pub(crate) fn apply_pending_cross_jump(&mut self) {
        let Some(jump) = self.pending_cross_jump.take() else { return };
        match jump {
            PendingCrossJump::ImageQualitySettings => {
                let Some(iq_lead) = self.find_dual_slot_iq_lead().cloned() else { return };
                self.nav_record_before_change();
                let prev_track = self.nav_tracking;
                self.nav_tracking = false;
                self.switch_menu_for(&iq_lead);
                let iq_tab = self.entry_here(&iq_lead);
                let iq_grp = self.group_here(&iq_lead);
                let iq_fid = self.tab_groups(&iq_tab)
                    .into_iter()
                    .find(|(n, fam, _)| !*fam && n == &iq_grp)
                    .and_then(|(_, _, rows)| {
                        let lines = self.cached_view_lines(&iq_tab, &iq_grp, &rows);
                        lines.iter().find_map(|l| match l {
                            Line::Heading { label, path, at, .. } if label == "Image Quality Settings" => {
                                Some(menu_rows::fold_id(path, at))
                            }
                            _ => None,
                        })
                    });
                if matches!(self.view, View::All) {
                    let sub_pfx = format!("{iq_grp}\0");
                    self.all_closed.remove(&(iq_tab.clone(), String::new()));
                    self.all_closed.remove(&(iq_tab.clone(), iq_grp.clone()));
                    self.all_closed.retain(|(t, gsub)| !(t == &iq_tab && gsub.starts_with(&sub_pfx)));
                    self.all_head = None;
                    self.item_no_record = None;
                    if self.camera_layout() && !self.prefs.flat_list && self.search.trim().is_empty() && !self.only_changed {
                        if let Some(fid) = iq_fid {
                            self.select(None, Some(iq_grp), None);
                            self.item_head = Some(fid);
                        } else {
                            self.select(None, Some(iq_grp), Some((&iq_lead.name, &iq_lead.key)));
                        }
                    } else {
                        self.select(None, Some(iq_grp), Some((&iq_lead.name, &iq_lead.key)));
                    }
                    self.all_scroll_to = true;
                    self.focus = Focus::Items;
                } else {
                    if !self.search.is_empty() {
                        self.search.clear();
                    }
                    if let Some(ref fid) = iq_fid {
                        self.folded.remove(&Self::fold_key(&iq_tab, &iq_grp, fid));
                    }
                    if self.camera_layout() && !self.prefs.flat_list && !self.only_changed {
                        if let Some(fid) = iq_fid {
                            self.select(Some(View::Tab(iq_tab)), Some(iq_grp), None);
                            self.item_head = Some(fid);
                        } else {
                            self.select(Some(View::Tab(iq_tab)), Some(iq_grp), Some((&iq_lead.name, &iq_lead.key)));
                        }
                    } else {
                        self.select(Some(View::Tab(iq_tab)), Some(iq_grp), Some((&iq_lead.name, &iq_lead.key)));
                    }
                    self.focus = Focus::Items;
                }
                self.nav_tracking = prev_track;
            }
            PendingCrossJump::RecMediaSettings => {
                let Some(rm_lead) = self.find_stills_recording_media().cloned() else { return };
                self.nav_record_before_change();
                let prev_track = self.nav_tracking;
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
                let rm_fid = self.tab_groups(&rm_tab)
                    .into_iter()
                    .find(|(n, fam, _)| !*fam && n == &rm_grp)
                    .and_then(|(_, _, rows)| {
                        let lines = self.cached_view_lines(&rm_tab, &rm_grp, &rows);
                        lines.iter().find_map(|l| match l {
                            Line::Heading { label, path, at, .. } if label == "Rec. Media Settings" => {
                                Some(menu_rows::fold_id(path, at))
                            }
                            _ => None,
                        })
                    });
                if matches!(self.view, View::All) {
                    let sub_pfx = format!("{rm_grp}\0");
                    self.all_closed.remove(&(rm_tab.clone(), String::new()));
                    self.all_closed.remove(&(rm_tab.clone(), rm_grp.clone()));
                    self.all_closed.retain(|(t, gsub)| !(t == &rm_tab && gsub.starts_with(&sub_pfx)));
                    self.all_head = None;
                    self.item_no_record = None;
                    if self.camera_layout() && !self.prefs.flat_list && self.search.trim().is_empty() && !self.only_changed {
                        if let Some(fid) = rm_fid {
                            self.select(None, Some(rm_grp), None);
                            self.item_head = Some(fid);
                        } else {
                            self.select(None, Some(rm_grp), Some((&shown.name, &shown.key)));
                        }
                    } else {
                        self.select(None, Some(rm_grp), Some((&shown.name, &shown.key)));
                    }
                    self.all_scroll_to = true;
                    self.focus = Focus::Items;
                } else {
                    if !self.search.is_empty() {
                        self.search.clear();
                    }
                    if let Some(ref fid) = rm_fid {
                        self.folded.remove(&Self::fold_key(&rm_tab, &rm_grp, fid));
                    }
                    if self.camera_layout() && !self.prefs.flat_list && !self.only_changed {
                        if let Some(fid) = rm_fid {
                            self.select(Some(View::Tab(rm_tab)), Some(rm_grp), None);
                            self.item_head = Some(fid);
                        } else {
                            self.select(Some(View::Tab(rm_tab)), Some(rm_grp), Some((&shown.name, &shown.key)));
                        }
                    } else {
                        self.select(Some(View::Tab(rm_tab)), Some(rm_grp), Some((&shown.name, &shown.key)));
                    }
                    self.focus = Focus::Items;
                }
                self.nav_tracking = prev_track;
            }
        }
    }

    pub(crate) fn schema_has_dual_slot_iq(&self) -> bool {
        let (mut has_std, mut has_s1, mut has_s2) = (false, false, false);
        for s in &self.schema.settings {
            if s.row.first().map(String::as_str) != Some("Image Quality Settings") {
                continue;
            }
            if let Some((_, col)) = parse_iq_name(&s.name, s) {
                match col {
                    IqCol::Standard => has_std = true,
                    IqCol::Slot1 => has_s1 = true,
                    IqCol::Slot2 => has_s2 = true,
                }
                if has_std && (has_s1 || has_s2) {
                    return true;
                }
            }
        }
        false
    }

    pub(crate) fn dual_slot_iq_info(&self, s: &Setting) -> Option<(String, IqCol, bool)> {
        let def = self.def_of(s);
        if def.row.first().map(String::as_str) != Some("Image Quality Settings") || !self.schema_has_dual_slot_iq() {
            return None;
        }
        parse_iq_setting_name(&def.name, def)
    }

    /// Plain-language explanation of when a dual-slot `Image Quality Settings` row is active on the camera.
    pub(crate) fn image_quality_role_note(&self, s: &Setting) -> Option<&'static str> {
        let (_, col, _) = self.dual_slot_iq_info(s)?;
        Some(match col {
            IqCol::Standard => "Active when Recording Media is Slot 1, Slot 2, or Simult. Recording (ignored by the camera while Sort Recording is selected).",
            IqCol::Slot1 => "Active for memory card Slot 1 only when Recording Media is set to Sort Recording (ignored in Slot 1, Slot 2, or Simult. Recording).",
            IqCol::Slot2 => "Active for memory card Slot 2 only when Recording Media is set to Sort Recording (ignored in Slot 1, Slot 2, or Simult. Recording).",
        })
    }

    /// Live right-pane inactive banner (+ one-click Activate action) when a dual-slot `Image Quality Settings` row
    /// is currently bypassed by `Recording Media` or by that card slot's active `File Format`.
    pub(crate) fn image_quality_inactive_line(&self, s: &Setting, target: usize) -> Option<crate::pages::detail::GreyLine> {
        let doc = self.doc.as_ref()?;
        let (prefix, col, _) = self.dual_slot_iq_info(s)?;
        if let Some(rm) = self.find_stills_recording_media() {
            let rm_sec = if rm.in_sets { target } else { 0 };
            if let Some(v) = doc.value(rm_sec, rm.slot()) {
                if let Some(rm_lbl) = rm.label_for(v) {
                    let is_sort = rm_lbl == "Sort Recording";
                    if col == IqCol::Standard && is_sort {
                        let activate = rm.values.iter().find(|(_, l)| l == "Slot 1")
                            .map(|(uv, ul)| (rm_sec, rm.slot(), *uv, rm.name.clone(), ul.clone()));
                        return Some(crate::pages::detail::GreyLine {
                            text: "Hidden on the camera while Recording Media = Sort Recording (the camera uses the separate Slot 1 and Slot 2 settings instead).".to_string(),
                            is_rule: true,
                            activate,
                            muted: None,
                            cable: None,
                        });
                    }
                    if matches!(col, IqCol::Slot1 | IqCol::Slot2) && !is_sort {
                        let activate = rm.values.iter().find(|(_, l)| l == "Sort Recording")
                            .map(|(uv, ul)| (rm_sec, rm.slot(), *uv, rm.name.clone(), ul.clone()));
                        return Some(crate::pages::detail::GreyLine {
                            text: format!("Hidden on the camera while Recording Media = {rm_lbl} (only used when Recording Media is Sort Recording)."),
                            is_rule: true,
                            activate,
                            muted: None,
                            cable: None,
                        });
                    }
                }
            }
        }
        let p_low = prefix.to_ascii_lowercase();
        let needs_raw = p_low.contains("raw");
        let needs_jh = p_low.contains("quality") || p_low.contains("image size");
        if !needs_raw && !needs_jh {
            return None;
        }
        let fmt_s = self.schema.settings.iter().find(|cand| {
            !Self::expert_only(cand)
                && cand.row.first().map(String::as_str) == Some("Image Quality Settings")
                && parse_iq_name(&cand.name, cand).is_some_and(|(cp, cc)| cc == col && cp.eq_ignore_ascii_case("File Format"))
        })?;
        let fmt_sec = if fmt_s.in_sets { target } else { 0 };
        let fv = doc.value(fmt_sec, fmt_s.slot())?;
        let fmt_lbl = fmt_s.label_for(fv)?;
        let (has_raw, has_jh) = format_gating_for_label(fmt_lbl);
        let fmt_title = Self::humanize_flat_name(&fmt_s.name);
        if needs_raw && !has_raw {
            let activate = fmt_s.values.iter().find(|(_, l)| l.to_ascii_uppercase().contains("RAW"))
                .map(|(uv, ul)| (fmt_sec, fmt_s.slot(), *uv, fmt_title.clone(), ul.clone()));
            return Some(crate::pages::detail::GreyLine {
                text: format!("Shown as '–' on the camera while {fmt_title} = {fmt_lbl} (no RAW file is recorded here)."),
                is_rule: true,
                activate,
                muted: None,
                cable: None,
            });
        }
        if needs_jh && !has_jh {
            let activate = fmt_s.values.iter().find(|(_, l)| {
                let u = l.to_ascii_uppercase();
                u.contains("JPEG") || u.contains("HEIF")
            }).map(|(uv, ul)| (fmt_sec, fmt_s.slot(), *uv, fmt_title.clone(), ul.clone()));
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
            match self.col_value(rm_col, rm).and_then(|v| rm.label_for(v)) {
                Some("Sort Recording") => any_sort = true,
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
        let mut base = match col {
            IqCol::Standard => {
                if is_copy {
                    format!("{prefix} (Single / Simult., copy)")
                } else if !self.expert_hidden_settings() && self.camera_layout() && !self.menus().is_empty() && !any_sort {
                    prefix
                } else {
                    format!("{prefix} (Single / Simult.)")
                }
            }
            IqCol::Slot1 => {
                if is_copy {
                    format!("{prefix} (Slot 1, copy)")
                } else {
                    format!("{prefix} (Slot 1)")
                }
            }
            IqCol::Slot2 => {
                if is_copy {
                    format!("{prefix} (Slot 2, copy)")
                } else {
                    format!("{prefix} (Slot 2)")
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
        let valid_cols = {
            let base_cols = self.active_filter_cols(cols);
            let still_cols: Vec<Col> = base_cols
                .iter()
                .copied()
                .filter(|&c| self.col_effective_menu(c).is_none_or(|m| m == "Still"))
                .collect();
            if still_cols.is_empty() { base_cols } else { still_cols }
        };
        if valid_cols.is_empty() {
            return None;
        }
        let dual_slot = self.schema_has_dual_slot_iq();
        let rm = dual_slot.then(|| self.find_stills_recording_media()).flatten();
        let find_fmt = |want_col: IqCol| -> Option<&Setting> {
            self.schema.settings.iter().find(|cand| {
                !Self::expert_only(cand)
                    && cand.row.first().map(String::as_str) == Some("Image Quality Settings")
                    && parse_iq_name(&cand.name, cand).is_some_and(|(cp, cc)| cc == want_col && cp.eq_ignore_ascii_case("File Format"))
            })
        };
        let (fmt_std, fmt_s1, fmt_s2) = (
            find_fmt(IqCol::Standard).or_else(|| {
                (!dual_slot).then(|| {
                    self.schema.settings.iter().find(|cand| {
                        !Self::expert_only(cand)
                            && cand.row.as_slice() == ["File Format"]
                            && cand.values.iter().any(|(_, l)| l.to_ascii_uppercase().contains("RAW"))
                            && cand.values.iter().any(|(_, l)| {
                                let up = l.to_ascii_uppercase();
                                up.contains("JPEG") || up.contains("HEIF")
                            })
                    })
                }).flatten()
            }),
            find_fmt(IqCol::Slot1),
            find_fmt(IqCol::Slot2),
        );
        let jh_sw = self.schema.settings.iter().find(|cand| {
            !Self::expert_only(cand)
                && cand.row.as_slice() == ["JPEG/HEIF Switch"]
                && cand.values.iter().any(|(_, l)| l.to_ascii_uppercase().starts_with("HEIF"))
        });

        let (mut std_active, mut std_raw, mut std_jh) = (false, false, false);
        let (mut s1_active, mut s1_raw, mut s1_jh) = (false, false, false);
        let (mut s2_active, mut s2_raw, mut s2_jh) = (false, false, false);
        let (mut any_jpeg, mut any_heif) = (false, false);

        let gate_in = |c: Col, fs: Option<&Setting>| -> (bool, bool) {
            let Some(f) = fs else { return (true, true); };
            let sec = if f.in_sets { c.section } else { 0 };
            let lbl = self.col_value(Col::with_mode(c.src, sec, None), f)
                .and_then(|v| f.label_for(v))
                .unwrap_or("—");
            format_gating_for_label(lbl)
        };

        for &c in &valid_cols {
            let (col_sort, col_std) = if !dual_slot {
                (false, true)
            } else {
                match rm {
                    Some(r) => {
                        let rm_sec = if r.in_sets { c.section } else { 0 };
                        match self.col_value(Col::with_mode(c.src, rm_sec, None), r).and_then(|v| r.label_for(v)) {
                            Some("Sort Recording") => (true, false),
                            Some(_) => (false, true),
                            None => (true, true),
                        }
                    }
                    None => (true, true),
                }
            };
            if col_std {
                std_active = true;
                let (r, j) = gate_in(c, fmt_std);
                std_raw |= r;
                std_jh |= j;
            }
            if col_sort {
                s1_active = true;
                s2_active = true;
                let (r1, j1) = gate_in(c, fmt_s1);
                s1_raw |= r1;
                s1_jh |= j1;
                let (r2, j2) = gate_in(c, fmt_s2);
                s2_raw |= r2;
                s2_jh |= j2;
            }
            if let Some(sw) = jh_sw {
                let sw_sec = if sw.in_sets { c.section } else { 0 };
                match self.col_value(Col::with_mode(c.src, sw_sec, None), sw).and_then(|v| sw.label_for(v)) {
                    Some(lbl) if lbl.to_ascii_uppercase().starts_with("HEIF") => any_heif = true,
                    Some(_) => any_jpeg = true,
                    None => { any_jpeg = true; any_heif = true; }
                }
            } else {
                any_jpeg = true;
                any_heif = true;
            }
        }
        let any_iq_edited = self.schema.settings.iter()
            .filter(|s| {
                s.row.first().map(String::as_str) == Some("Image Quality Settings")
                    || (!dual_slot
                        && matches!(
                            s.row.first().map(String::as_str),
                            Some("RAW File Type" | "JPEG Quality" | "JPEG Image Size" | "HEIF Quality" | "HEIF Image Size" | "Image Quality" | "Image Size")
                        )
                        && s.row.len() == 1)
            })
            .any(|ls| {
                valid_cols.iter().any(|c| {
                    c.editable() && self.doc_for(c.src).is_some_and(|doc| {
                        Self::setting_changed_in(doc, if ls.in_sets { c.section } else { 0 }, ls)
                    })
                })
            });
        Some((std_active, std_raw, std_jh, s1_active, s1_raw, s1_jh, s2_active, s2_raw, s2_jh, any_jpeg, any_heif, any_iq_edited))
    }

    /// Filter out inactive `Image Quality Settings` rows in Compare and Memories when `Show hidden settings` is unchecked,
    /// matching what the camera's `Image Quality Settings` screen displays across the compared columns (single- or dual-slot).
    pub(crate) fn filter_compare_iq_rows(&self, rows: &[Row], cols: &[Col]) -> Option<Vec<Row>> {
        if self.expert_hidden_settings() || !self.camera_layout() || self.menus().is_empty() || self.primary_doc().is_none() {
            return None;
        }
        let (std_active, std_raw, std_jh, s1_active, s1_raw, s1_jh, s2_active, s2_raw, s2_jh, any_jpeg, any_heif, _) =
            self.eval_compare_iq_gates(cols)?;
        let valid_cols = self.active_filter_cols(cols);
        let separate_jh = {
            let (mut has_jq, mut has_hq) = (false, false);
            for s in &self.schema.settings {
                if s.row.first().map(String::as_str) == Some("Image Quality Settings") {
                    if let Some((p, _)) = parse_iq_name(&s.name, s) {
                        if p.eq_ignore_ascii_case("JPEG Quality") { has_jq = true; }
                        if p.eq_ignore_ascii_case("HEIF Quality") { has_hq = true; }
                    }
                }
            }
            has_jq && has_hq
        };

        let row_edited = |linked: &[Setting]| -> bool {
            valid_cols.iter().any(|c| {
                c.editable() && self.doc_for(c.src).is_some_and(|doc| {
                    linked.iter().any(|ls| Self::setting_changed_in(doc, if ls.in_sets { c.section } else { 0 }, ls))
                })
            })
        };

        let dual_slot = self.schema_has_dual_slot_iq();
        let keep_row = |r: &Row| -> bool {
            let def = self.def_of(&r.2[0]);
            if def.row.first().map(String::as_str) != Some("Image Quality Settings") {
                if !dual_slot && def.row.len() == 1 {
                    let r0 = def.row[0].as_str();
                    if matches!(r0, "RAW File Type" | "JPEG Quality" | "JPEG Image Size" | "HEIF Quality" | "HEIF Image Size" | "Image Quality" | "Image Size") && !row_edited(&r.2) {
                        return match r0 {
                            "RAW File Type" => std_raw,
                            "JPEG Quality" | "JPEG Image Size" => std_jh && (!separate_jh || any_jpeg || !any_heif),
                            "HEIF Quality" | "HEIF Image Size" => std_jh && (!separate_jh || any_heif || !any_jpeg),
                            _ => std_jh,
                        };
                    }
                }
                return true;
            }
            let Some((prefix, col, _)) = parse_iq_setting_name(&def.name, def) else {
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
            let p_low = prefix.to_ascii_lowercase();
            if p_low.contains("raw") && !raw_ok {
                return false;
            }
            if (p_low.contains("quality") || p_low.contains("image size")) && !jh_ok {
                return false;
            }
            if separate_jh {
                if p_low.starts_with("jpeg ") && !any_jpeg && any_heif {
                    return false;
                }
                if p_low.starts_with("heif ") && !any_heif && any_jpeg {
                    return false;
                }
            }
            true
        };

        if rows.iter().all(&keep_row) {
            None
        } else {
            Some(rows.iter().filter(|r| keep_row(r)).cloned().collect())
        }
    }

    /// Resolve active dual-slot `Image Quality Settings` records for `Main`: returns `(is_sort, entries)` where
    /// each entry is `(setting, param_prefix, column)` sorted in camera order and gated by `Recording Media`,
    /// the active `File Format`, and `JPEG/HEIF Switch` (always keeping edited rows visible).
    fn active_main_iq_resolved(&self, doc: &Doc, target: usize) -> Option<MainIqResolved> {
        if !self.camera_layout() || self.menus().is_empty() || self.expert_hidden_settings() {
            return None;
        }
        let mut all_iq: Vec<(usize, &Setting, String, IqCol)> = Vec::new();
        let (mut has_std, mut has_s1, mut has_s2) = (false, false, false);
        let (mut has_jq, mut has_hq) = (false, false);
        for (idx, s) in self.schema.settings.iter().enumerate() {
            if Self::expert_only(s)
                || s.row.first().map(String::as_str) != Some("Image Quality Settings")
                || !kept_in(s, target)
            {
                continue;
            }
            let Some((prefix, col)) = parse_iq_name(&s.name, s) else {
                continue;
            };
            match col {
                IqCol::Standard => has_std = true,
                IqCol::Slot1 => has_s1 = true,
                IqCol::Slot2 => has_s2 = true,
            }
            if prefix.eq_ignore_ascii_case("JPEG Quality") {
                has_jq = true;
            } else if prefix.eq_ignore_ascii_case("HEIF Quality") {
                has_hq = true;
            }
            all_iq.push((idx, s, prefix, col));
        }
        if !(has_std && (has_s1 || has_s2)) {
            return None;
        }
        let separate_jh = has_jq && has_hq;
        let is_sort = self.find_stills_recording_media().and_then(|r| {
            let rm_sec = if r.in_sets { target } else { 0 };
            doc.value(rm_sec, r.slot()).and_then(|v| r.label_for(v))
        }) == Some("Sort Recording");
        let (any_jpeg, any_heif) = self
            .schema
            .settings
            .iter()
            .find(|cand| {
                !Self::expert_only(cand)
                    && cand.row.as_slice() == ["JPEG/HEIF Switch"]
                    && cand.values.iter().any(|(_, l)| l.to_ascii_uppercase().starts_with("HEIF"))
            })
            .and_then(|sw| {
                let sw_sec = if sw.in_sets { target } else { 0 };
                doc.value(sw_sec, sw.slot()).and_then(|v| sw.label_for(v))
            })
            .map_or((true, true), |lbl| {
                if lbl.to_ascii_uppercase().starts_with("HEIF") {
                    (false, true)
                } else {
                    (true, false)
                }
            });

        let collect_col = |want: IqCol| -> Vec<(Setting, String, IqCol)> {
            let fmt_s = all_iq
                .iter()
                .find(|(_, _, p, c)| *c == want && p.eq_ignore_ascii_case("File Format"))
                .map(|(_, s, _, _)| *s);
            let (raw_ok, jh_ok) = fmt_s
                .and_then(|f| {
                    let fsec = if f.in_sets { target } else { 0 };
                    doc.value(fsec, f.slot()).and_then(|v| f.label_for(v))
                })
                .map_or((true, true), format_gating_for_label);
            let mut items: Vec<(u8, usize, Setting, String, IqCol)> = Vec::new();
            for &(orig_idx, s, ref prefix, col) in &all_iq {
                if col != want {
                    continue;
                }
                let sec = if s.in_sets { target } else { 0 };
                let edited = Self::setting_changed_in(doc, sec, s);
                if !edited {
                    let p_low = prefix.to_ascii_lowercase();
                    if p_low.contains("raw") && !raw_ok {
                        continue;
                    }
                    if (p_low.contains("quality") || p_low.contains("image size")) && !jh_ok {
                        continue;
                    }
                    if separate_jh {
                        if p_low.starts_with("jpeg ") && !any_jpeg && any_heif {
                            continue;
                        }
                        if p_low.starts_with("heif ") && !any_heif && any_jpeg {
                            continue;
                        }
                    }
                }
                items.push((iq_param_order(prefix), orig_idx, s.clone(), prefix.clone(), col));
            }
            items.sort_by_key(|(rank, orig_idx, _, _, _)| (*rank, *orig_idx));
            items.into_iter().map(|(_, _, s, p, c)| (s, p, c)).collect()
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

    /// Active dual-slot `Image Quality Settings` rows for `Main`'s `"All Main settings"` list, paired with
    /// camera-matched labels (`Image Quality Settings – <Param>` or `... (Slot 1|2)` under `Sort Recording`).
    pub(crate) fn active_main_iq_settings(&self, doc: &Doc, target: usize) -> Option<Vec<(Setting, String)>> {
        let (is_sort, entries) = self.active_main_iq_resolved(doc, target)?;
        let out = entries
            .into_iter()
            .map(|(s, prefix, col)| {
                let lbl = if is_sort {
                    match col {
                        IqCol::Slot1 => format!("Image Quality Settings – {prefix} (Slot 1)"),
                        IqCol::Slot2 => format!("Image Quality Settings – {prefix} (Slot 2)"),
                        IqCol::Standard => format!("Image Quality Settings – {prefix}"),
                    }
                } else {
                    format!("Image Quality Settings – {prefix}")
                };
                (s, lbl)
            })
            .collect();
        Some(out)
    }

    /// Compact single-line tile badge and full hover details for `Main`'s dual-slot `Image Quality Settings` tile.
    pub(crate) fn main_iq_tile_summary(&self, doc: &Doc, target: usize) -> Option<(String, String)> {
        let (is_sort, entries) = self.active_main_iq_resolved(doc, target)?;
        let fmt_pair = |s: &Setting, prefix: &str| -> (String, String) {
            let sec = if s.in_sets { target } else { 0 };
            let full = Self::describe(s, doc.value(sec, s.slot()));
            let short = if prefix.to_ascii_lowercase().contains("raw") {
                crate::pages::main_page::compact_raw_file_type_badge(&full)
            } else {
                full.clone()
            };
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
        if !matches!(
            tile.caption.as_str(),
            "Rec Frame Rate" | "Record Setting" | "S&Q Frame Rate Settings" | "S&Q Record Setting" | "Frame Rate Settings"
        ) {
            return None;
        }
        let keys = tile.keys_for(target);
        if keys.is_empty() {
            return None;
        }
        let heading_name: &str = match tile_set_name {
            Some("S&Q") => "S&Q Settings",
            Some("Time-lapse") => "Time-lapse Settings",
            Some("Movie") => "Movie Settings",
            _ => match tile.caption.as_str() {
                c if c.starts_with("S&Q") => "S&Q Settings",
                "Frame Rate Settings" => "Time-lapse Settings",
                _ => keys
                    .iter()
                    .find_map(|k| self.index_of_key(k))
                    .and_then(|i| self.schema.settings[i].row.first().map(String::as_str))
                    .filter(|h| matches!(*h, "Movie Settings" | "S&Q Settings" | "Time-lapse Settings"))?,
            },
        };
        let kind = match heading_name {
            "S&Q Settings" => CodecKind::Sq,
            "Time-lapse Settings" => CodecKind::Timelapse,
            _ => CodecKind::Movie,
        };
        let ff_s = self.schema.settings.iter().find(|s| {
            s.placed()
                && !Self::expert_only(s)
                && s.row.as_slice() == ["File Format"]
                && s.values.iter().any(|(_, l)| l.contains("XAVC"))
        })?;
        let ff_sec = if ff_s.in_sets { target } else { 0 };
        let active_codec = doc
            .value(ff_sec, ff_s.slot())
            .and_then(|v| ff_s.label_for(v))
            .map(str::trim)
            .filter(|l| !l.is_empty() && *l != "—")?;

        let mut codecs: Vec<String> = ff_s
            .values
            .iter()
            .map(|(_, l)| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();
        codecs.sort_by_key(|c| std::cmp::Reverse(c.len()));
        codecs.dedup();
        if codecs.is_empty() {
            return None;
        }

        let mut entries: Vec<CodecEntry> = Vec::new();
        for (idx, s) in self.schema.settings.iter().enumerate() {
            if Self::expert_only(s)
                || s.row.first().map(String::as_str) != Some(heading_name)
                || !kept_in(s, target)
            {
                continue;
            }
            let (rkind, codec, rate_tokens, derived) = classify_codec_row(s.name.trim(), s, &codecs);
            entries.push(CodecEntry {
                row_idx: idx,
                kind: rkind,
                codec,
                rate_tokens,
                derived,
            });
        }
        if entries.is_empty() {
            return None;
        }
        bind_missing_movie_rec_codec(&mut entries, &codecs, kind);

        let has_tagged_rec = entries.iter().any(|e| e.kind == CodecRowKind::RecFrameRate && e.codec.is_some());
        let has_tagged_rs = entries.iter().any(|e| e.kind == CodecRowKind::RecordSetting && e.codec.is_some());

        let rec_rate_entry = if !has_tagged_rec {
            entries.iter().find(|e| e.kind == CodecRowKind::RecFrameRate && !e.derived)
        } else {
            entries
                .iter()
                .find(|e| e.kind == CodecRowKind::RecFrameRate && !e.derived && e.codec.as_deref() == Some(active_codec))
        };
        let active_rec_rate = rec_rate_entry.map(|e| &self.schema.settings[e.row_idx]);
        let rec_rate_label = active_rec_rate.map(|s| {
            let sec = if s.in_sets { target } else { 0 };
            Self::describe(s, doc.value(sec, s.slot()))
        });

        let (pri_tok, fallback_tok) = rec_rate_label.as_deref().map_or((None, None), rate_candidates);
        let match_codec_rs: Vec<&CodecEntry> = if !has_tagged_rs {
            entries.iter().filter(|e| e.kind == CodecRowKind::RecordSetting).collect()
        } else {
            entries
                .iter()
                .filter(|e| e.kind == CodecRowKind::RecordSetting && e.codec.as_deref() == Some(active_codec))
                .collect()
        };
        let active_rs: Option<&Setting> = if !has_tagged_rs {
            match_codec_rs.first().map(|e| &self.schema.settings[e.row_idx])
        } else if !match_codec_rs.is_empty() {
            pri_tok
                .and_then(|tok| match_codec_rs.iter().find(|e| e.rate_tokens.iter().any(|t| t == tok)).copied())
                .or_else(|| fallback_tok.and_then(|tok| match_codec_rs.iter().find(|e| e.rate_tokens.iter().any(|t| t == tok)).copied()))
                .or_else(|| entries.iter().find(|e| e.kind == CodecRowKind::RecordSetting && e.codec.is_none()))
                .map(|e| &self.schema.settings[e.row_idx])
        } else {
            None
        };

        let mut out: Vec<Setting> = Vec::new();
        let mut badge_override: Option<(String, String)> = None;
        for k in keys {
            let Some(orig_idx) = self.index_of_key(k) else { continue };
            let orig_s = &self.schema.settings[orig_idx];
            let (orig_kind, _, _, _) = classify_codec_row(orig_s.name.trim(), orig_s, &codecs);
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

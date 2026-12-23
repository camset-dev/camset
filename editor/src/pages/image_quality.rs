//! Camera-style `Image Quality Settings` (Standard vs Sort Recording `Slot 1 | Slot 2`) and
//! active-codec `Movie Settings` / `S&Q Settings` / `Time-lapse Settings` with live S&Q speed readout.
//!
//! All detection relies strictly on definition setting labels, row paths, and option values (decision 20).

use crate::*;

use crate::pages::menu_view::{heading_span, ROW_INDENT as INDENT};

#[derive(Clone, Copy, PartialEq, Eq)]
enum IqCol {
    Standard,
    Slot1,
    Slot2,
}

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

fn parse_iq_name(def_name: &str, s: &Setting) -> Option<(String, IqCol)> {
    let trimmed = def_name.trim();
    if trimmed.ends_with(')') {
        if let Some(open) = trimmed.rfind('(') {
            let prefix = trimmed[..open].trim();
            if !prefix.is_empty() {
                let tag = trimmed[open + 1..trimmed.len() - 1].trim().to_ascii_lowercase();
                let col = match tag.as_str() {
                    "one slot" | "stills" => Some(IqCol::Standard),
                    "slot 1" | "slot 1 stills" => Some(IqCol::Slot1),
                    "slot 2" | "slot 2 stills" => Some(IqCol::Slot2),
                    _ => None,
                };
                if let Some(c) = col {
                    return Some((prefix.to_string(), c));
                }
            }
        }
    }
    parse_plain_iq_name(def_name, s)
}

fn format_gating_for_label(fmt_label: &str) -> (bool, bool) {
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
        let low = dname.to_ascii_lowercase();
        let tail = s.row.last().map(String::as_str).unwrap_or("");
        let (codec, rate_tokens) = extract_codec_and_rates(dname, &codecs);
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

    // Bind single missing-codec bare Rec Frame Rate row or mark redundant bare Rec Frame Rate mirror as derived.
    let tagged_rec_codecs: std::collections::HashSet<&str> = entries.iter()
        .filter(|e| e.kind == CodecRowKind::RecFrameRate && !e.derived)
        .filter_map(|e| e.codec.as_deref())
        .collect();
    if !tagged_rec_codecs.is_empty() {
        let missing: Vec<String> = codecs.iter()
            .filter(|c| !tagged_rec_codecs.contains(c.as_str()))
            .cloned()
            .collect();
        let bare_rec_idxs: Vec<usize> = entries.iter().enumerate()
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
                            let mut lbl_resp = ui.selectable_label(rm_sel, RichText::new("Recording Media:").small());
                            if !rm_tip.is_empty() {
                                lbl_resp = lbl_resp.on_hover_text(&rm_tip);
                            }
                            if lbl_resp.clicked() {
                                *ctx.pick_item = Some((rm.name.clone(), rm.key.clone()));
                                self.focus = Focus::Items;
                            }
                            let cur_rm = self.doc.as_ref().and_then(|d| d.value(self.target, rm.slot()));
                            let rm_edited = self.changed(rm);
                            let can_rm = editable && rm.scalar && self.shape_ok(rm) && self.locked_why(rm, self.target).is_none();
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
                                cb_clicked = cb.response.clicked();
                            });
                            if cb_clicked || next_rm != cur_rm {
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
                            ui.checkbox(&mut show_all, RichText::new("All columns").small());
                            ui.ctx().data_mut(|d| d.insert_temp(all_id, show_all));
                        } else if show_jh_toggle {
                            ui.checkbox(&mut show_all, RichText::new("Show JPEG & HEIF").small());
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

                let mut cols: Vec<(&str, bool, bool)> = Vec::new();
                if !block.has_dual_slots {
                    cols.push(("Value", std_raw, std_jh));
                } else if show_all {
                    cols.push(("Standard", std_raw, std_jh));
                    cols.push(("Slot 1", s1_raw, s1_jh));
                    cols.push(("Slot 2", s2_raw, s2_jh));
                } else if is_sort {
                    cols.push(("Slot 1", s1_raw, s1_jh));
                    cols.push(("Slot 2", s2_raw, s2_jh));
                } else {
                    cols.push(("Standard", std_raw, std_jh));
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
                            if let Some(fi) = first_ri {
                                let lbl_r = ui.selectable_label(sel, RichText::new(&r.label).small())
                                    .on_hover_text(&active_rows[fi][0].name);
                                if lbl_r.clicked() {
                                    *ctx.pick_item = Some((active_rows[fi][0].name.clone(), active_rows[fi][0].key.clone()));
                                    self.focus = Focus::Items;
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
                                self.draw_compact_iq_cell(ui, ("iq_c", ri, ci), ri, gated_off, ctx);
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
                        .corner_radius(4.0)
                        .inner_margin(egui::Margin::symmetric(6, 2))
                        .show(ui, |ui| {
                            ui.label(RichText::new(format!("Active format: {codec}")).small().strong());
                        });
                    if let Some(ref sp) = speed_badge {
                        egui::Frame::new()
                            .fill(tone::mix(tone::boxed(&v), v.selection.bg_fill, 0.25))
                            .stroke(egui::Stroke::new(1.0_f32, v.selection.stroke.color.gamma_multiply(0.75)))
                            .corner_radius(4.0)
                            .inner_margin(egui::Margin::symmetric(7, 2))
                            .show(ui, |ui| {
                                ui.label(RichText::new(sp).small().strong().color(v.strong_text_color()));
                            });
                    }
                    if has_tagged && (hidden_count > 0 || show_all) {
                        ui.checkbox(&mut show_all, RichText::new("All codecs").small());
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
                                let r = ui.selectable_label(sel, rt).on_hover_text(&s.name);
                                if r.clicked() {
                                    *ctx.pick_item = Some((s.name.clone(), s.key.clone()));
                                    self.focus = Focus::Items;
                                }
                                if sel && moved {
                                    r.scroll_to_me(None);
                                }
                                self.draw_compact_iq_cell(ui, ("codec_c", ri, 0), ri, foreign, ctx);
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
    ) {
        let MenuPanelCtx { editable, active_rows, actions, pick_item, .. } = &mut *ctx;
        let editable = *editable;
        let actions: &mut Vec<Action> = actions;
        let pick_item: &mut Option<(String, String)> = pick_item;
        let row = &active_rows[row_idx];
        let s = &row[0];
        let cur = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
        let can_edit = editable && self.shape_ok(s) && self.locked_why(s, self.target).is_none();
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
                        if dimmed {
                            cb.response = cb.response.on_hover_text(format!("{}\nInactive for current File Format", s.name));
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
        } else {
            let mut rt = RichText::new(cur_lbl).small();
            if dimmed {
                rt = rt.weak();
            }
            if ui.selectable_label(false, rt).on_hover_text(&s.name).clicked() {
                *pick_item = Some((s.name.clone(), s.key.clone()));
                self.focus = Focus::Items;
            }
        }
    }

    fn draw_compact_row_line(
        &mut self,
        ui: &mut egui::Ui,
        id_tag: (&str, usize),
        row_idx: usize,
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let s = &ctx.active_rows[row_idx][0];
        ui.horizontal(|ui| {
            if ui.selectable_label(ctx.current == Some(row_idx), RichText::new(&s.name).small()).clicked() {
                *ctx.pick_item = Some((s.name.clone(), s.key.clone()));
                self.focus = Focus::Items;
            }
            self.draw_compact_iq_cell(ui, (id_tag.0, id_tag.1, 0), row_idx, false, ctx);
        });
    }
}

//! Camera-style checklists, DISP cycle cards, 5-star rating toggles, and Playback Filter Condition panels.
//!
//! All detection relies strictly on definition setting labels, row paths, and option shapes (decision 20).

use crate::*;

use crate::pages::menu_view::{heading_span, ROW_INDENT as INDENT};

fn leading_rows_span(lines: &[Line], start_li: usize) -> Option<usize> {
    let Line::Heading { depth: head_depth, .. } = lines.get(start_li)? else {
        return None;
    };
    let mut end_li = start_li + 1;
    while end_li < lines.len() {
        match &lines[end_li] {
            Line::Row { depth, .. } if *depth > *head_depth => end_li += 1,
            _ => break,
        }
    }
    Some(end_li)
}

fn is_pos_label(low: &str) -> bool {
    matches!(
        low,
        "allowed"
            | "allowed (ticked)"
            | "allow"
            | "do not restrict"
            | "not limited"
            | "mode not limited"
            | "ticked"
            | "checked"
            | "included in disp cycle"
            | "valid"
            | "registered"
            | "on"
            | "enable"
            | "enabled"
    ) || low.ends_with(" valid")
}

fn is_neg_label(low: &str) -> bool {
    matches!(
        low,
        "excluded"
            | "restrict"
            | "not allow"
            | "limited"
            | "mode limited"
            | "not ticked"
            | "unchecked"
            | "not included"
            | "invalid"
            | "not registered"
            | "off"
            | "disable"
            | "disabled"
    ) || low.ends_with(" invalid")
}

fn star_count(s: &str) -> Option<usize> {
    let n = s.chars().filter(|&c| c == '★').count();
    (1..=5).contains(&n).then_some(n)
}

/// Resolve `(checked_val, unchecked_val)` for any 2-value boolean/tick/limit/star setting.
pub(crate) fn checkbox_pair(s: &Setting) -> Option<(i64, i64)> {
    if !s.scalar || s.values.len() != 2 {
        return None;
    }
    let a_val = s.values[0].0;
    let b_val = s.values[1].0;
    let a_trim = s.values[0].1.trim();
    let b_trim = s.values[1].1.trim();
    let a_low = a_trim.to_ascii_lowercase();
    let b_low = b_trim.to_ascii_lowercase();

    // Never match exposure timeout pairs or yes/no / never-set value toggles as checkboxes.
    if a_low.contains("timeout")
        || b_low.contains("timeout")
        || matches!((a_low.as_str(), b_low.as_str()), ("yes", "no") | ("no", "yes") | ("set once", "never set") | ("never set", "set once"))
    {
        return None;
    }

    if is_pos_label(&a_low) && is_neg_label(&b_low) {
        return Some((a_val, b_val));
    }
    if is_pos_label(&b_low) && is_neg_label(&a_low) {
        return Some((b_val, a_val));
    }
    if star_count(a_trim).is_some() && !a_low.contains("off") && (b_low == "★off" || is_neg_label(&b_low)) {
        return Some((a_val, b_val));
    }
    if star_count(b_trim).is_some() && !b_low.contains("off") && (a_low == "★off" || is_neg_label(&a_low)) {
        return Some((b_val, a_val));
    }
    if a_low == "★off" && is_neg_label(&b_low) {
        return Some((a_val, b_val));
    }
    if b_low == "★off" && is_neg_label(&a_low) {
        return Some((b_val, a_val));
    }
    None
}

/// Star pill tag (`"★"`..`"★★★★★"` or `"★OFF"`) for rating toggle settings.
pub(crate) fn rating_star_tag(s: &Setting) -> Option<&'static str> {
    let low = s.name.to_ascii_lowercase();
    if low.contains("★off")
        || low.ends_with("rating off")
        || low.ends_with("off selecting")
        || s.values.iter().any(|(_, l)| l.trim().eq_ignore_ascii_case("★off"))
            && !s.values.iter().any(|(_, l)| {
                let t = l.trim();
                !t.to_ascii_lowercase().contains("off") && star_count(t).is_some()
            })
    {
        return Some("★OFF");
    }
    let from_name = star_count(&s.name).or_else(|| {
        ["5", "4", "3", "2", "1"]
            .into_iter()
            .position(|d| low.contains(&format!("rating {d}")))
            .map(|d| 5 - d)
    });
    let from_val = s.values.iter().find_map(|(_, l)| {
        let t = l.trim();
        if t.to_ascii_lowercase().contains("off") { None } else { star_count(t) }
    });
    match from_name.or(from_val) {
        Some(1) => Some("★"),
        Some(2) => Some("★★"),
        Some(3) => Some("★★★"),
        Some(4) => Some("★★★★"),
        Some(5) => Some("★★★★★"),
        _ => None,
    }
}

fn strip_bracket_tag(s: &str) -> &str {
    let trimmed = s.trim();
    if let Some(rest) = trimmed.strip_prefix('[') {
        rest.split_once(']').map_or(trimmed, |(_, r)| r).trim()
    } else {
        trimmed
    }
}

fn timeout_pair(s: &Setting) -> Option<(i64, i64)> {
    if !s.scalar || s.values.len() != 2 {
        return None;
    }
    let to_idx = s.values.iter().position(|(_, l)| l.to_ascii_lowercase().contains("timeout"))?;
    let on_idx = 1 - to_idx;
    Some((s.values[on_idx].0, s.values[to_idx].0))
}

#[derive(Clone)]
pub(crate) struct StarRatingItem {
    pub(crate) row_idx: usize,
    pub(crate) tag: &'static str,
    pub(crate) on_val: i64,
    pub(crate) off_val: i64,
}

pub(crate) struct StarRatingBlock {
    pub(crate) items: Vec<StarRatingItem>,
    pub(crate) extra_lines: Vec<usize>,
}

pub(crate) enum CopyFormRow {
    Selector { row_idx: usize, label: String },
    StarBar(Vec<StarRatingItem>),
}

pub(crate) struct CopyFormBlock {
    pub(crate) summary_row: Option<usize>,
    pub(crate) entries: Vec<CopyFormRow>,
}

impl CopyFormBlock {
    pub(crate) fn contains_row(&self, row_idx: usize) -> bool {
        self.entries.iter().any(|entry| match entry {
            CopyFormRow::Selector { row_idx: ri, .. } => *ri == row_idx,
            CopyFormRow::StarBar(items) => items.iter().any(|it| it.row_idx == row_idx),
        })
    }

    #[cfg(test)]
    pub(crate) fn visible_rows(&self) -> Vec<usize> {
        let mut out = Vec::new();
        for entry in &self.entries {
            match entry {
                CopyFormRow::Selector { row_idx, .. } => out.push(*row_idx),
                CopyFormRow::StarBar(items) => {
                    for it in items {
                        out.push(it.row_idx);
                    }
                }
            }
        }
        out
    }
}

fn clean_copy_row_label(s: &Setting) -> String {
    let clean = s.name.strip_prefix("Copy:").map(str::trim).unwrap_or(s.name.trim());
    if clean.is_empty() { s.name.clone() } else { clean.to_string() }
}

pub(crate) fn copy_form_block(
    lines: &[Line],
    rows: &[Vec<Setting>],
    start_li: usize,
) -> Option<(usize, CopyFormBlock)> {
    let Line::Heading { label, .. } = lines.get(start_li)? else {
        return None;
    };
    if label != "Copy" {
        return None;
    }
    let end_li = heading_span(lines, start_li)?;
    let mut entries: Vec<CopyFormRow> = Vec::new();
    let mut star_pos: Option<usize> = None;
    let mut summary_row: Option<usize> = None;
    let mut selectors = 0usize;
    let mut star_count_total = 0usize;

    // Preserve exact `lines` (`row_at`) order per ADR 30 instead of hardcoding Copy field slots.
    for l in &lines[start_li + 1..end_li] {
        let Line::Row { index, .. } = l else { continue };
        let s = &rows[*index][0];
        if let (Some(tag), Some((on_val, off_val))) = (rating_star_tag(s), checkbox_pair(s)) {
            star_count_total += 1;
            let item = StarRatingItem { row_idx: *index, tag, on_val, off_val };
            if let Some(pos) = star_pos {
                if let CopyFormRow::StarBar(items) = &mut entries[pos] {
                    items.push(item);
                }
            } else {
                star_pos = Some(entries.len());
                entries.push(CopyFormRow::StarBar(vec![item]));
            }
        } else {
            selectors += 1;
            if summary_row.is_none() || s.name.to_ascii_lowercase().contains("target group") {
                summary_row = Some(*index);
            }
            entries.push(CopyFormRow::Selector {
                row_idx: *index,
                label: clean_copy_row_label(s),
            });
        }
    }
    if selectors == 0 || star_count_total == 0 {
        return None;
    }
    Some((end_li, CopyFormBlock { summary_row, entries }))
}

pub(crate) fn star_rating_block(lines: &[Line], rows: &[Vec<Setting>], start_li: usize) -> Option<(usize, StarRatingBlock)> {
    let Line::Heading { label, .. } = lines.get(start_li)? else {
        return None;
    };
    if label != "Rating Set(Custom Key)" && label != "Target Img (Rating)" && label != "Copy" {
        return None;
    }
    let end_li = heading_span(lines, start_li)?;
    let mut items = Vec::new();
    let mut extra_lines = Vec::new();
    for (li, l) in lines.iter().enumerate().take(end_li).skip(start_li + 1) {
        if let Line::Row { index, .. } = l {
            let s = &rows[*index][0];
            if let (Some(tag), Some((on_val, off_val))) = (rating_star_tag(s), checkbox_pair(s)) {
                items.push(StarRatingItem { row_idx: *index, tag, on_val, off_val });
                continue;
            }
        }
        extra_lines.push(li);
    }
    if items.len() < 4 {
        return None;
    }
    Some((end_li, StarRatingBlock { items, extra_lines }))
}

pub(crate) struct ChecklistItem {
    pub(crate) row_idx: usize,
    pub(crate) line_idx: usize,
    pub(crate) label: String,
    pub(crate) on_val: i64,
    pub(crate) off_val: i64,
}

pub(crate) struct ChecklistBlock {
    pub(crate) summary_word: &'static str,
    pub(crate) caption: Option<&'static str>,
    pub(crate) items: Vec<ChecklistItem>,
    pub(crate) extra_lines: Vec<usize>,
}

fn clean_checklist_label(heading: &str, raw_name: &str) -> String {
    let trimmed = raw_name.trim();
    let stripped = match heading {
        "Drive Mode Limit" => trimmed
            .strip_prefix("Drive Mode Limit")
            .unwrap_or(trimmed),
        "Different Set for Still/Mv" => {
            let s = trimmed
                .strip_prefix("Different Set for Still/Mv")
                .or_else(|| trimmed.strip_prefix("Separate Movie"))
                .unwrap_or(trimmed);
            strip_bracket_tag(s)
        }
        "Recog Trgt Select Set" => trimmed
            .strip_prefix("Recog Trgt Select Set")
            .or_else(|| trimmed.strip_prefix("Recog Trgt Select"))
            .unwrap_or(trimmed),
        "Recog. Part Sel. Settings" => trimmed
            .rsplit_once("Recog. Part Sel. Settings")
            .map_or(trimmed, |(_, r)| r),
        "Auto" => trimmed
            .strip_prefix("Auto Recog. Target")
            .unwrap_or(trimmed),
        _ => trimmed,
    };
    let s = strip_bracket_tag(stripped).trim_start_matches(':').trim();
    if s.is_empty() { trimmed.to_string() } else { s.to_string() }
}

pub(crate) fn checklist_block(lines: &[Line], rows: &[Vec<Setting>], start_li: usize) -> Option<(usize, ChecklistBlock)> {
    let Line::Heading { label, path, .. } = lines.get(start_li)? else {
        return None;
    };
    let (end_li, summary_word, caption, min_items) = match label.as_str() {
        "Drive Mode Limit" => (heading_span(lines, start_li)?, "allowed", None, 4usize),
        "Different Set for Still/Mv" => (
            heading_span(lines, start_li)?,
            "separate",
            Some("Checked settings keep separate values between Still and Movie/S&Q"),
            4usize,
        ),
        "Recog Trgt Select Set" => (heading_span(lines, start_li)?, "enabled", None, 3usize),
        "Recog. Part Sel. Settings" => (heading_span(lines, start_li)?, "enabled", None, 2usize),
        "Auto" if path.first().map(String::as_str) == Some("Recognition Target") => (
            leading_rows_span(lines, start_li)?,
            "enabled",
            Some("Subjects active when Recognition Target is set to Auto"),
            3usize,
        ),
        _ => return None,
    };
    let mut items = Vec::new();
    let mut extra_lines = Vec::new();
    for (li, l) in lines.iter().enumerate().take(end_li).skip(start_li + 1) {
        if let Line::Row { index, .. } = l {
            let s = &rows[*index][0];
            if let Some((on_val, off_val)) = checkbox_pair(s) {
                items.push(ChecklistItem {
                    row_idx: *index,
                    line_idx: li,
                    label: clean_checklist_label(label, &s.name),
                    on_val,
                    off_val,
                });
                continue;
            }
        }
        extra_lines.push(li);
    }
    if items.len() < min_items {
        return None;
    }
    Some((
        end_li,
        ChecklistBlock {
            summary_word,
            caption,
            items,
            extra_lines,
        },
    ))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum DispScopeKind {
    Generic,
    Still,
    Movie,
}

impl DispScopeKind {
    fn tag(self) -> &'static str {
        match self {
            Self::Generic => "",
            Self::Still => "Still",
            Self::Movie => "Movie",
        }
    }
}

pub(crate) struct DispEntry {
    pub(crate) row_idx: usize,
    pub(crate) label: String,
    pub(crate) scope: DispScopeKind,
    pub(crate) on_val: i64,
    pub(crate) off_val: i64,
    pub(crate) timeout_row: Option<(usize, i64, i64)>,
    pub(crate) custom_toggles: Vec<(usize, &'static str, i64, i64)>,
}

pub(crate) struct DispBlock {
    pub(crate) active_selectors: Vec<usize>,
    pub(crate) entries: Vec<DispEntry>,
    pub(crate) multi_scope: bool,
    pub(crate) extra_lines: Vec<usize>,
}

fn disp_scope_and_mode_key(raw_name: &str) -> (DispScopeKind, String, Option<&'static str>) {
    let low = raw_name.to_ascii_lowercase();
    let scope = if low.contains("still shoot") || low.contains("still disp") || low.ends_with(" still") || low.contains("custom1 still") || low.contains("custom2 still") || low.contains("custom3 still") {
        DispScopeKind::Still
    } else if low.contains("movie shoot") || low.contains("movie disp") || low.ends_with(" movie") {
        DispScopeKind::Movie
    } else {
        DispScopeKind::Generic
    };
    let custom_slot = if low.contains("custom 1") || low.contains("custom1") || low.contains("customize1") {
        Some("custom1")
    } else if low.contains("custom 2") || low.contains("custom2") || low.contains("customize2") {
        Some("custom2")
    } else if low.contains("custom 3") || low.contains("custom3") || low.contains("customize3") {
        Some("custom3")
    } else {
        None
    };
    let sub_part = custom_slot.and_then(|_| {
        if low.contains("histogram") || low.contains("histgram") {
            Some("Histogram")
        } else if low.contains("level") {
            Some("Level")
        } else {
            None
        }
    });
    let canon = if let Some(cs) = custom_slot {
        cs.to_string()
    } else if low.contains("all info") {
        "all".to_string()
    } else if low.contains("no disp") || low.contains("no info") {
        "none".to_string()
    } else if low.contains("histogram") && low.contains("level") {
        "hist_level".to_string()
    } else if low.contains("histogram") || low.contains("histgram") {
        "hist".to_string()
    } else if low.contains("level") {
        "level".to_string()
    } else if low.contains("viewfinder") {
        "vf".to_string()
    } else if low.contains("monitor off") {
        "moff".to_string()
    } else {
        low
    };
    (scope, canon, sub_part)
}

fn clean_disp_label(raw_name: &str, scope: DispScopeKind, multi_scope: bool) -> String {
    let mut s = raw_name.trim();
    for pref in ["Monitor:", "Finder:", "Valid DISP Mode"] {
        if let Some(rest) = s.strip_prefix(pref) {
            s = rest.trim();
        }
    }
    for mid in ["Still Shoot Monitor", "Still Shoot Finder", "Movie Shoot Monitor", "Movie Shoot Finder", "Shoot Monitor", "Shoot Finder", "Still", "Movie"] {
        if let Some(rest) = s.strip_prefix(mid) {
            s = rest.trim();
        }
    }
    let pretty = match s.to_ascii_lowercase().as_str() {
        "all info" => "Display All Info.".to_string(),
        "no info" => "No Disp. Info.".to_string(),
        "for viewfinder" => "For viewfinder".to_string(),
        "monitor off" => "Monitor Off".to_string(),
        "histogram level" | "histogram&level" => "Histogram & Level".to_string(),
        "customize1" | "custom1" => "Custom 1".to_string(),
        "customize2" | "custom2" => "Custom 2".to_string(),
        "customize3" | "custom3" => "Custom 3".to_string(),
        _ => s.trim_start_matches(':').trim().to_string(),
    };
    if multi_scope && !scope.tag().is_empty() {
        format!("{}: {pretty}", scope.tag())
    } else {
        pretty
    }
}

pub(crate) fn disp_block(lines: &[Line], rows: &[Vec<Setting>], start_li: usize) -> Option<(usize, DispBlock)> {
    let Line::Heading { label, path, .. } = lines.get(start_li)? else {
        return None;
    };
    if (label != "Monitor" && label != "Finder")
        || !path.first().is_some_and(|p| p.starts_with("DISP "))
    {
        return None;
    }
    let end_li = heading_span(lines, start_li)?;
    let mut active_selectors = Vec::new();
    let mut raw_entries: Vec<(usize, DispScopeKind, String)> = Vec::new();
    let mut timeouts: Vec<(DispScopeKind, String, usize, i64, i64)> = Vec::new();
    let mut sub_toggles: Vec<(DispScopeKind, String, &'static str, usize, i64, i64)> = Vec::new();
    let mut extra_lines = Vec::new();

    for (li, l) in lines.iter().enumerate().take(end_li).skip(start_li + 1) {
        let Line::Row { index, .. } = l else {
            extra_lines.push(li);
            continue;
        };
        let s = &rows[*index][0];
        if s.scalar && s.values.len() >= 4 && s.name.to_ascii_lowercase().contains("disp mode") {
            active_selectors.push(*index);
            continue;
        }
        let (scope, canon, sub_part) = disp_scope_and_mode_key(&s.name);
        if let Some((on_v, to_v)) = timeout_pair(s) {
            timeouts.push((scope, canon, *index, on_v, to_v));
            continue;
        }
        if let Some((on_v, off_v)) = checkbox_pair(s) {
            if let Some(part) = sub_part {
                sub_toggles.push((scope, canon, part, *index, on_v, off_v));
            } else {
                raw_entries.push((*index, scope, canon));
            }
            continue;
        }
        extra_lines.push(li);
    }

    if raw_entries.len() < 3 {
        return None;
    }
    let scopes_seen: std::collections::HashSet<DispScopeKind> = raw_entries.iter().map(|(_, sc, _)| *sc).collect();
    let multi_scope = scopes_seen.len() > 1;
    let mut entries = Vec::new();
    for (row_idx, scope, canon) in raw_entries {
        let s = &rows[row_idx][0];
        let Some((on_val, off_val)) = checkbox_pair(s) else { continue };
        let to_pos = timeouts
            .iter()
            .position(|(sc, k, ..)| *sc == scope && k == &canon)
            .or_else(|| timeouts.iter().position(|(_, k, ..)| k == &canon));
        let timeout_row = to_pos.map(|p| {
            let (_, _, ti, ov, tv) = timeouts.remove(p);
            (ti, ov, tv)
        });
        let mut custom_toggles = Vec::new();
        let mut i = 0;
        while i < sub_toggles.len() {
            if sub_toggles[i].1 == canon && (sub_toggles[i].0 == scope || !multi_scope) {
                let (_, _, part, si, ov, fv) = sub_toggles.remove(i);
                custom_toggles.push((si, part, ov, fv));
            } else {
                i += 1;
            }
        }
        entries.push(DispEntry {
            row_idx,
            label: clean_disp_label(&s.name, scope, multi_scope),
            scope,
            on_val,
            off_val,
            timeout_row,
            custom_toggles,
        });
    }
    // Any unmatched timeout/sub-toggle rows fall back to normal rows so nothing is lost.
    for (_, _, ti, _, _) in timeouts {
        if let Some(li) = (start_li + 1..end_li).find(|&i| matches!(lines[i], Line::Row { index, .. } if index == ti)) {
            extra_lines.push(li);
        }
    }
    for (_, _, _, si, _, _) in sub_toggles {
        if let Some(li) = (start_li + 1..end_li).find(|&i| matches!(lines[i], Line::Row { index, .. } if index == si)) {
            extra_lines.push(li);
        }
    }
    extra_lines.sort_unstable();
    Some((
        end_li,
        DispBlock {
            active_selectors,
            entries,
            multi_scope,
            extra_lines,
        },
    ))
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum FilterKind {
    Date,
    Folder,
    Contents,
    StillFmt,
    MovieFmt,
    Rating,
    Protect,
    ShotMark,
    Ftp,
    Smartphone,
    VoiceMemo,
}

impl FilterKind {
    fn all_ordered() -> [Self; 11] {
        [
            Self::Date,
            Self::Folder,
            Self::Contents,
            Self::StillFmt,
            Self::MovieFmt,
            Self::Rating,
            Self::Protect,
            Self::ShotMark,
            Self::Ftp,
            Self::Smartphone,
            Self::VoiceMemo,
        ]
    }
    fn label(self) -> &'static str {
        match self {
            Self::Date => "Date",
            Self::Folder => "Folder",
            Self::Contents => "Still Images/Movies",
            Self::StillFmt => "Still Image File Format",
            Self::MovieFmt => "Movie File Format",
            Self::Rating => "Rating",
            Self::Protect => "Protect",
            Self::ShotMark => "Shot Mark",
            Self::Ftp => "FTP Transfer Status",
            Self::Smartphone => "Smartphone Trans State",
            Self::VoiceMemo => "Voice Memo",
        }
    }
}

pub(crate) struct FilterCriterion {
    pub(crate) label: &'static str,
    pub(crate) enable: Option<(usize, i64, i64)>,
    pub(crate) value_rows: Vec<usize>,
    pub(crate) star_items: Vec<StarRatingItem>,
    pub(crate) card_array_idx: Option<usize>,
}

pub(crate) struct PlaybackFilterBlock {
    pub(crate) criteria: Vec<FilterCriterion>,
    pub(crate) custom_key_stars: Vec<StarRatingItem>,
    pub(crate) internal_flags: Vec<usize>,
    pub(crate) extra_rows: Vec<usize>,
}

fn filter_enable_pair(s: &Setting) -> Option<(i64, i64)> {
    if let Some(p) = checkbox_pair(s) {
        return Some(p);
    }
    if s.scalar
        && s.values.len() == 2
        && s.values[0].1.trim().eq_ignore_ascii_case("not ticked")
        && rating_star_tag(s).is_none()
    {
        return Some((s.values[1].0, s.values[0].0));
    }
    None
}

fn classify_filter_kind(s: &Setting) -> Option<FilterKind> {
    let low = s.name.to_ascii_lowercase();
    let row_tail = s.row.last().map(|x| x.to_ascii_lowercase()).unwrap_or_default();
    if low.contains("date") {
        Some(FilterKind::Date)
    } else if low.contains("folder") {
        Some(FilterKind::Folder)
    } else if low.contains("still images/movies") || low.contains("contents type") || low.contains("content type") || row_tail.contains("still images/movies") {
        Some(FilterKind::Contents)
    } else if low.contains("still image file format") || low.contains("still format") || (low.contains("file format") && low.contains("still")) {
        Some(FilterKind::StillFmt)
    } else if low.contains("movie file format") || low.contains("movie format") || (low.contains("file format") && low.contains("movie")) {
        Some(FilterKind::MovieFmt)
    } else if low.contains("rating") || low.contains("raiting") || row_tail == "rating" {
        Some(FilterKind::Rating)
    } else if low.contains("protect") || row_tail == "protect" {
        Some(FilterKind::Protect)
    } else if low.contains("shot mark") || low.contains("shotmark") || row_tail == "shot mark" {
        Some(FilterKind::ShotMark)
    } else if low.contains("ftp transfer") || row_tail.contains("ftp") {
        Some(FilterKind::Ftp)
    } else if low.contains("smartphone") || low.contains("smf transfer") || row_tail.contains("smartphone") {
        Some(FilterKind::Smartphone)
    } else if low.contains("voice memo") || row_tail == "voice memo" {
        Some(FilterKind::VoiceMemo)
    } else {
        None
    }
}

pub(crate) fn playback_filter_block(lines: &[Line], rows: &[Vec<Setting>], start_li: usize) -> Option<(usize, PlaybackFilterBlock)> {
    let Line::Heading { label, depth, .. } = lines.get(start_li)? else {
        return None;
    };
    if label != "Playback Filter Condition" || *depth != 0 {
        return None;
    }
    let end_li = heading_span(lines, start_li)?;

    let mut internal_flags = Vec::new();
    let mut extra_rows = Vec::new();
    let custom_key_stars = Vec::new();
    let mut enables: std::collections::HashMap<FilterKind, (usize, i64, i64)> = Default::default();
    let mut val_rows: std::collections::HashMap<FilterKind, Vec<usize>> = Default::default();
    let mut card_arrays: std::collections::HashMap<FilterKind, usize> = Default::default();
    let mut filter_stars: Vec<(String, StarRatingItem)> = Vec::new();

    for l in &lines[(start_li + 1)..end_li] {
        let Line::Row { index, .. } = l else { continue };
        let s = &rows[*index][0];
        let low = s.name.to_ascii_lowercase();

        if low.ends_with(" never set") || low.ends_with(" not set") {
            internal_flags.push(*index);
            continue;
        }
        if low.starts_with("rating set(custom key)") || (low.contains("is valid rating") && low.contains("selecting")) {
            internal_flags.push(*index);
            continue;
        }
        let Some(kind) = classify_filter_kind(s) else {
            extra_rows.push(*index);
            continue;
        };
        if !s.scalar && s.index.is_none() && matches!(kind, FilterKind::Date | FilterKind::Folder) {
            card_arrays.entry(kind).or_insert(*index);
            continue;
        }
        if s.scalar && s.values.len() == 1 {
            internal_flags.push(*index);
            continue;
        }
        if kind == FilterKind::Rating {
            if low.contains("(box)") || low.contains("is valid playback filter raiting") {
                if let Some((on_v, off_v)) = filter_enable_pair(s) {
                    enables.entry(FilterKind::Rating).or_insert((*index, on_v, off_v));
                    continue;
                }
            }
            if let (Some(tag), Some((on_val, off_val))) = (rating_star_tag(s), checkbox_pair(s)) {
                if !filter_stars.iter().any(|(t, _)| t == tag) {
                    filter_stars.push((tag.to_string(), StarRatingItem { row_idx: *index, tag, on_val, off_val }));
                } else {
                    extra_rows.push(*index);
                }
                continue;
            }
        }
        let looks_like_box = low.contains("(box)")
            || low.starts_with("is valid playback filter")
            || (s.values.len() == 2 && s.values[0].1.trim().eq_ignore_ascii_case("not ticked"));
        if looks_like_box && !enables.contains_key(&kind) {
            if let Some((on_v, off_v)) = filter_enable_pair(s) {
                enables.insert(kind, (*index, on_v, off_v));
                continue;
            }
        }
        if let Some(p) = checkbox_pair(s).filter(|_| !enables.contains_key(&kind) && (low.contains("exclusion") || low.contains("valid"))) {
            enables.insert(kind, (*index, p.0, p.1));
            continue;
        }
        val_rows.entry(kind).or_default().push(*index);
    }

    let rank_star = |t: &str| match t {
        "★" => 0,
        "★★" => 1,
        "★★★" => 2,
        "★★★★" => 3,
        "★★★★★" => 4,
        "★OFF" => 5,
        _ => 6,
    };
    filter_stars.sort_by_key(|(_, it)| rank_star(it.tag));

    let mut criteria = Vec::new();
    for kind in FilterKind::all_ordered() {
        let enable = enables.remove(&kind);
        let value_rows = val_rows.remove(&kind).unwrap_or_default();
        let card_array_idx = card_arrays.remove(&kind);
        let star_items: Vec<StarRatingItem> = if kind == FilterKind::Rating {
            filter_stars.iter().map(|(_, it)| it.clone()).collect()
        } else {
            Vec::new()
        };
        if enable.is_none() && value_rows.is_empty() && star_items.is_empty() && card_array_idx.is_none() {
            continue;
        }
        criteria.push(FilterCriterion {
            label: kind.label(),
            enable,
            value_rows,
            star_items,
            card_array_idx,
        });
    }

    if criteria.is_empty() {
        return None;
    }
    Some((
        end_li,
        PlaybackFilterBlock {
            criteria,
            custom_key_stars,
            internal_flags,
            extra_rows,
        },
    ))
}

struct CheckboxCell<'a> {
    row_idx: usize,
    line_idx: Option<usize>,
    label: &'a str,
    on_val: i64,
    off_val: i64,
    editable_override: Option<bool>,
    foreign_override: Option<bool>,
    force_disabled_title: Option<&'a str>,
}

impl<'a> CheckboxCell<'a> {
    fn new(row_idx: usize, label: &'a str, on_val: i64, off_val: i64) -> Self {
        Self { row_idx, line_idx: None, label, on_val, off_val, editable_override: None, foreign_override: None, force_disabled_title: None }
    }
    fn at_line(mut self, li: usize) -> Self {
        self.line_idx = Some(li);
        self
    }
    fn access(mut self, editable: bool, foreign: bool) -> Self {
        self.editable_override = Some(editable);
        self.foreign_override = Some(foreign);
        self
    }
    fn disabled_title(mut self, title: Option<&'a str>) -> Self {
        self.force_disabled_title = title;
        self
    }
}

impl App {
    fn draw_checkbox_cell(
        &mut self,
        ui: &mut egui::Ui,
        cell: CheckboxCell<'_>,
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let CheckboxCell { row_idx, line_idx, label, on_val, off_val, editable_override, foreign_override, force_disabled_title } = cell;
        let editable = editable_override.unwrap_or(ctx.editable);
        let foreign = foreign_override.unwrap_or(ctx.foreign);
        let MenuPanelCtx { tab, current, active_line, moved, active_rows, actions, pick_item, pick_line, .. } = &mut *ctx;
        let in_detail = tab.starts_with("__detail");
        let (current, active_line, moved) = (*current, *active_line, *moved);
        let actions: &mut Vec<Action> = actions;
        let pick_item: &mut Option<(String, String)> = pick_item;
        let pick_line: &mut Option<usize> = pick_line;
        let row = &active_rows[row_idx];
        let s = &row[0];
        let cur = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
        let mut checked = cur == Some(on_val);
        let locked = !editable || !self.shape_ok(s) || self.locked_why(s, self.target).is_some();
        let lock_tip = self.inline_lock_hover(s, editable);
        let can_edit = !locked && !(checked && force_disabled_title.is_some());
        let edited = row.iter().any(|l| self.changed(l));
        let selected = current == Some(row_idx) && match (line_idx, active_line) {
            (Some(li), Some(al)) => li == al,
            _ => true,
        };
        let v = ui.visuals().clone();
        ui.horizontal(|ui| {
            let mut cb = ui.add_enabled(can_edit, egui::Checkbox::without_text(&mut checked));
            if let Some(tip) = force_disabled_title.filter(|_| cur == Some(on_val)) {
                cb = cb.on_disabled_hover_text(tip);
            } else if let Some(tip) = lock_tip.as_deref() {
                cb = cb.on_disabled_hover_text(tip);
            }
            crate::window::widgets::record_detail_custom_widget(ui, in_detail, &cb);
            if cb.changed() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, cb.id) {
                if !cb.changed() {
                    checked = !checked;
                }
                actions.push(Action::Set(self.target, s.slot(), if checked { on_val } else { off_val }));
                *pick_item = Some((s.name.clone(), s.key.clone()));
                *pick_line = line_idx;
            }
            let text = if edited { format!("{EDIT_MARK} {label}") } else { label.to_string() };
            let mut rt = RichText::new(text);
            if edited {
                rt = rt.color(tone::edit(&v)).strong();
            } else if (!checked || foreign) && !selected {
                rt = rt.weak();
            }
            let r = ui.selectable_label(selected, rt).on_hover_text(&s.name);
            if !can_edit {
                crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
            }
            if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id) {
                *pick_item = Some((s.name.clone(), s.key.clone()));
                *pick_line = line_idx;
                if !in_detail {
                    self.focus = Focus::Items;
                }
            }
            if selected && moved {
                r.scroll_to_me(None);
            }
        });
    }

    fn draw_compact_row_control(
        &mut self,
        ui: &mut egui::Ui,
        id_tag: (&str, usize),
        row_idx: usize,
        dimmed: bool,
        ctx: &mut MenuPanelCtx<'_>,
    ) -> bool {
        let MenuPanelCtx { tab, editable, active_rows, actions, pick_item, current, moved, .. } = &mut *ctx;
        let in_detail = tab.starts_with("__detail");
        let (editable, current, moved) = (*editable, *current, *moved);
        let actions: &mut Vec<Action> = actions;
        let pick_item: &mut Option<(String, String)> = pick_item;
        let is_sel = current == Some(row_idx);
        let s = &active_rows[row_idx][0];
        let cur = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
        let can_edit = !dimmed && editable && self.shape_ok(s) && self.locked_why(s, self.target).is_none();
        let lock_tip = if dimmed && editable && self.shape_ok(s) && self.locked_why(s, self.target).is_none() {
            Some("Enable the parent checkbox to change this setting".to_string())
        } else {
            self.inline_lock_hover(s, editable)
        };
        let edited = active_rows[row_idx].iter().any(|l| self.changed(l));
        let v = ui.visuals().clone();
        let cur_lbl = Self::describe(s, cur);
        let row_h = ui.spacing().interact_size.y;
        if s.scalar && s.values.len() >= 2 {
            let offered = self.offered_values(s, self.target);
            let mut next = cur;
            let txt = if edited { format!("{EDIT_MARK} {cur_lbl}") } else { cur_lbl.clone() };
            let mut rt = RichText::new(txt).small();
            if edited {
                rt = rt.color(tone::edit(&v)).strong();
            } else if dimmed {
                rt = rt.weak();
            }
            ui.horizontal(|ui| {
                ui.set_min_height(row_h);
                ui.push_id((id_tag.0, id_tag.1, &s.key), |ui| {
                    ui.add_enabled_ui(can_edit, |ui| {
                        let cb = egui::ComboBox::from_id_salt((id_tag.0, id_tag.1, &s.key, self.target))
                            .selected_text(rt)
                            .show_ui(ui, |ui| {
                                full_width_combo_menu(ui, |ui| {
                                    for &(val, ref ol) in &offered {
                                        let opt_t = if self.show_raw { format!("{ol}  [{val}]") } else { ol.clone() };
                                        ui.selectable_value(&mut next, Some(val), opt_t);
                                    }
                                });
                            });
                        let mut r = cb.response;
                        if let Some(tip) = lock_tip.as_deref() {
                            r = r.on_disabled_hover_text(tip);
                        }
                        crate::window::widgets::record_detail_custom_combo(ui, in_detail, &r);
                        if is_sel && !in_detail && self.workspace_pane_focused(ui.ctx(), Focus::Items) {
                            paint_focus_ring(ui, &r);
                            if moved {
                                r.scroll_to_me(None);
                            }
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
            can_edit
        } else {
            let mut rt = RichText::new(cur_lbl).small();
            if dimmed {
                rt = rt.weak();
            }
            if !dimmed {
                let r = ui.selectable_label(false, rt).on_hover_text(&s.name);
                crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
                if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id) {
                    *pick_item = Some((s.name.clone(), s.key.clone()));
                    if !in_detail {
                        self.focus = Focus::Items;
                    }
                }
                true
            } else {
                ui.add_enabled(false, egui::Label::new(rt)).on_disabled_hover_text("Enable the parent checkbox to change this setting");
                false
            }
        }
    }

    fn draw_star_bar_inline(
        &mut self,
        ui: &mut egui::Ui,
        items: &[StarRatingItem],
        dimmed: bool,
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let MenuPanelCtx { tab, editable, active_rows, actions, pick_item, current, moved, .. } = &mut *ctx;
        let in_detail = tab.starts_with("__detail");
        let (editable, current, moved) = (*editable, *current, *moved);
        let actions: &mut Vec<Action> = actions;
        let pick_item: &mut Option<(String, String)> = pick_item;
        let v = ui.visuals().clone();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for it in items {
                let row = &active_rows[it.row_idx];
                let s = &row[0];
                let cur = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
                let active = cur == Some(it.on_val);
                let is_sel = current == Some(it.row_idx);
                let edited = row.iter().any(|l| self.changed(l));
                let can_edit = !dimmed && editable && self.shape_ok(s) && self.locked_why(s, self.target).is_none();
                let lock_tip = if dimmed && editable && self.shape_ok(s) && self.locked_why(s, self.target).is_none() {
                    Some("Enable the parent checkbox to change this setting".to_string())
                } else {
                    self.inline_lock_hover(s, editable)
                };
                let mut text = if active { format!("✔ {}", it.tag) } else { it.tag.to_string() };
                if edited {
                    text = format!("{EDIT_MARK} {text}");
                }
                let mut rt = RichText::new(text).small();
                if edited {
                    rt = rt.color(tone::edit(&v)).strong();
                } else if active && !dimmed {
                    rt = rt.color(tone::chosen_text(&v)).strong();
                } else {
                    rt = rt.weak();
                }
                let mut btn = egui::Button::new(rt).selected(active && !dimmed);
                if active && !dimmed {
                    btn = btn.fill(v.selection.bg_fill);
                }
                let mut resp = ui.add_enabled(can_edit, btn).on_hover_text(&s.name);
                if let Some(tip) = lock_tip.as_deref() {
                    resp = resp.on_disabled_hover_text(tip);
                }
                crate::window::widgets::record_detail_custom_widget(ui, in_detail, &resp);
                if is_sel && !in_detail && self.workspace_pane_focused(ui.ctx(), Focus::Items) {
                    paint_focus_ring(ui, &resp);
                    if moved {
                        resp.scroll_to_me(None);
                    }
                }
                if resp.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, resp.id) {
                    actions.push(Action::Set(self.target, s.slot(), if active { it.off_val } else { it.on_val }));
                    *pick_item = Some((s.name.clone(), s.key.clone()));
                }
            }
        });
    }

    fn render_extra_lines(
        &mut self,
        ui: &mut egui::Ui,
        extra_lines: &[usize],
        lines: &[Line],
        tag: &str,
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        if extra_lines.is_empty() {
            return;
        }
        ui.add_space(2.0);
        let in_detail = ctx.tab.starts_with("__detail");
        for &li in extra_lines {
            if let Line::Row { index, .. } = lines[li] {
                let (s_name, s_key) = {
                    let s = &ctx.active_rows[index][0];
                    (s.name.clone(), s.key.clone())
                };
                ui.horizontal(|ui| {
                    let r = ui.selectable_label(ctx.current == Some(index), &s_name);
                    let clicked = r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id);
                    if clicked {
                        *ctx.pick_item = Some((s_name.clone(), s_key.clone()));
                        if !in_detail {
                            self.focus = Focus::Items;
                        }
                    }
                    let enabled = self.draw_compact_row_control(ui, (tag, index), index, false, ctx);
                    if !enabled {
                        crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
                    }
                });
            }
        }
    }

    pub(crate) fn menu_star_rating_ui(
        &mut self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        block: &StarRatingBlock,
        lines: &[Line],
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let HeadingSpec { label, depth, .. } = heading;
        let on_cnt = block.items.iter().filter(|it| {
            let s = &ctx.active_rows[it.row_idx][0];
            self.doc.as_ref().and_then(|d| d.value(self.target, s.slot())) == Some(it.on_val)
        }).count();
        let summary = format!("{on_cnt} of {} active", block.items.len());
        if !self.menu_collapsible_heading_with_summary_ui(ui, heading, Some((&summary, on_cnt > 0)), ctx) {
            return;
        }
        let indent = INDENT * (depth + 1) as f32;
        let in_detail = ctx.tab.starts_with("__detail");
        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 2, bottom: 4 })
            .show(ui, |ui| {
                if label == "Copy" {
                    ui.label(RichText::new("Target Img (Rating)").small().weak());
                }
                self.draw_star_bar_inline(ui, &block.items, false, ctx);
                if in_detail && !block.items.iter().any(|it| {
                    let s = &ctx.active_rows[it.row_idx][0];
                    ctx.editable && self.shape_ok(s) && self.locked_why(s, self.target).is_none()
                }) {
                    if let Some(first) = block.items.first() {
                        let s = &ctx.active_rows[first.row_idx][0];
                        let r = ui.selectable_label(false, RichText::new("Inspect star rating details").small().weak());
                        crate::window::widgets::record_detail_custom_widget(ui, true, &r);
                        if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, true, r.id) {
                            *ctx.pick_item = Some((s.name.clone(), s.key.clone()));
                        }
                    }
                }
                self.render_extra_lines(ui, &block.extra_lines, lines, "star_ext", ctx);
            });
    }

    pub(crate) fn menu_checklist_ui(
        &mut self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        block: &ChecklistBlock,
        lines: &[Line],
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let HeadingSpec { depth, path, at, .. } = heading;
        let on_cnt = block.items.iter().filter(|it| {
            let s = &ctx.active_rows[it.row_idx][0];
            self.doc.as_ref().and_then(|d| d.value(self.target, s.slot())) == Some(it.on_val)
        }).count();
        let summary = format!("{on_cnt} of {} {}", block.items.len(), block.summary_word);
        if !self.menu_collapsible_heading_with_summary_ui(ui, heading, Some((&summary, false)), ctx) {
            return;
        }
        let (tab, gname) = (ctx.tab, ctx.gname);
        let fold_id = menu_rows::fold_id(path, at);
        let indent = INDENT * (depth + 1) as f32;
        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 0, bottom: 0 })
            .show(ui, |ui| {
                if let Some(cap) = block.caption {
                    ui.label(RichText::new(cap).small().color(tone::weak(ui.visuals())));
                }
                let mid = block.items.len().div_ceil(2);
                egui::Grid::new(("menu_chk_grid", tab, gname, &fold_id, self.target))
                    .num_columns(2)
                    .striped(true)
                    .spacing([24.0, 4.0])
                    .show(ui, |ui| {
                        for ri in 0..mid {
                            let left = &block.items[ri];
                            self.draw_checkbox_cell(ui, CheckboxCell::new(left.row_idx, &left.label, left.on_val, left.off_val).at_line(left.line_idx), ctx);
                            if let Some(right) = block.items.get(ri + mid) {
                                self.draw_checkbox_cell(ui, CheckboxCell::new(right.row_idx, &right.label, right.on_val, right.off_val).at_line(right.line_idx), ctx);
                            } else {
                                ui.label("");
                            }
                            ui.end_row();
                        }
                    });
                self.render_extra_lines(ui, &block.extra_lines, lines, "chk_ext", ctx);
            });
        ui.add_space(4.0);
    }

    pub(crate) fn menu_disp_block_ui(
        &mut self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        block: &DispBlock,
        lines: &[Line],
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let HeadingSpec { depth, path, at, .. } = heading;
        let on_cnt = block.entries.iter().filter(|e| {
            let s = &ctx.active_rows[e.row_idx][0];
            self.doc.as_ref().and_then(|d| d.value(self.target, s.slot())) == Some(e.on_val)
        }).count();
        let summary = format!("{on_cnt} of {} screens", block.entries.len());
        if !self.menu_collapsible_heading_with_summary_ui(ui, heading, Some((&summary, false)), ctx) {
            return;
        }
        let (tab, gname, active_rows, editable, foreign) = (ctx.tab, ctx.gname, ctx.active_rows, ctx.editable, ctx.foreign);
        let fold_id = menu_rows::fold_id(path, at);
        let indent = INDENT * (depth + 1) as f32;
        let mut scope_counts: std::collections::HashMap<DispScopeKind, usize> = Default::default();
        for e in &block.entries {
            let s = &active_rows[e.row_idx][0];
            if self.doc.as_ref().and_then(|d| d.value(self.target, s.slot())) == Some(e.on_val) {
                *scope_counts.entry(e.scope).or_default() += 1;
            }
        }
        let guard_tip = "At least one DISP screen must remain enabled on the camera";
        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 0, bottom: 0 })
            .show(ui, |ui| {
                for &sel_idx in &block.active_selectors {
                    let s = &active_rows[sel_idx][0];
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(if block.multi_scope { s.name.as_str() } else { "Active screen:" }).small().strong());
                        self.draw_compact_row_control(ui, ("disp_act", sel_idx), sel_idx, false, ctx);
                    });
                }
                egui::Grid::new(("menu_disp_grid", tab, gname, &fold_id, self.target))
                    .num_columns(2)
                    .striped(true)
                    .spacing([18.0, 4.0])
                    .show(ui, |ui| {
                        for e in &block.entries {
                            let s = &active_rows[e.row_idx][0];
                            let is_checked = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot())) == Some(e.on_val);
                            let sc_cnt = scope_counts.get(&e.scope).copied().unwrap_or(0);
                            let lock_last = if sc_cnt <= 1 { Some(guard_tip) } else { None };
                            self.draw_checkbox_cell(ui, CheckboxCell::new(e.row_idx, &e.label, e.on_val, e.off_val).disabled_title(lock_last), ctx);
                            if e.timeout_row.is_none() && e.custom_toggles.is_empty() {
                                ui.label("");
                            } else {
                                ui.horizontal_wrapped(|ui| {
                                    if let Some((ti, _, _)) = e.timeout_row {
                                        self.draw_compact_row_control(ui, ("disp_to", e.row_idx), ti, !is_checked, ctx);
                                    }
                                    for &(si, part, ov, fv) in &e.custom_toggles {
                                        self.draw_checkbox_cell(ui, CheckboxCell::new(si, part, ov, fv).access(editable && is_checked, foreign || !is_checked), ctx);
                                    }
                                });
                            }
                            ui.end_row();
                        }
                    });
                self.render_extra_lines(ui, &block.extra_lines, lines, "disp_ext", ctx);
            });
        ui.add_space(4.0);
    }

    pub(crate) fn menu_playback_filter_ui(
        &mut self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        block: &PlaybackFilterBlock,
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let HeadingSpec { depth, path, at, .. } = heading;
        let active_cnt = block.criteria.iter().filter(|c| {
            c.enable.is_some_and(|(ri, on_v, _)| {
                let s = &ctx.active_rows[ri][0];
                self.doc.as_ref().and_then(|d| d.value(self.target, s.slot())) == Some(on_v)
            })
        }).count();
        let summary = if active_cnt == 0 {
            "No filters active".to_string()
        } else {
            format!("{active_cnt} active")
        };
        if !self.menu_collapsible_heading_with_summary_ui(ui, heading, Some((&summary, active_cnt > 0)), ctx) {
            return;
        }
        let (tab, gname, active_rows) = (ctx.tab, ctx.gname, ctx.active_rows);
        let fold_id = menu_rows::fold_id(path, at);
        let indent = INDENT * (depth + 1) as f32;
        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 0, bottom: 0 })
            .show(ui, |ui| {
                egui::Grid::new(("menu_pfc_grid", tab, gname, &fold_id, self.target))
                    .num_columns(2)
                    .striped(true)
                    .spacing([18.0, 4.0])
                    .show(ui, |ui| {
                        for (ci, c) in block.criteria.iter().enumerate() {
                            let enabled_crit = match c.enable {
                                Some((ri, on_v, off_v)) => {
                                    let s = &active_rows[ri][0];
                                    let on = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot())) == Some(on_v);
                                    self.draw_checkbox_cell(ui, CheckboxCell::new(ri, c.label, on_v, off_v), ctx);
                                    on
                                }
                                None => {
                                    ui.label(RichText::new(c.label));
                                    true
                                }
                            };
                            if !c.star_items.is_empty() {
                                self.draw_star_bar_inline(ui, &c.star_items, !enabled_crit, ctx);
                            } else if !c.value_rows.is_empty() {
                                ui.horizontal_wrapped(|ui| {
                                    for &vi in &c.value_rows {
                                        self.draw_compact_row_control(ui, ("pfc_val", ci * 100 + vi), vi, !enabled_crit, ctx);
                                    }
                                });
                            } else if let Some(arr_idx) = c.card_array_idx {
                                let in_detail = ctx.tab.starts_with("__detail");
                                let s = &active_rows[arr_idx][0];
                                let r = ui.selectable_label(ctx.current == Some(arr_idx), RichText::new("Selected on camera card").small().weak())
                                    .on_hover_text("Camera-selected card dates/folders; click to inspect raw slots");
                                crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
                                if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id) {
                                    *ctx.pick_item = Some((s.name.clone(), s.key.clone()));
                                    if !in_detail {
                                        self.focus = Focus::Items;
                                    }
                                }
                            } else {
                                ui.label("");
                            }
                            ui.end_row();
                        }
                        if !block.custom_key_stars.is_empty() {
                            ui.label(RichText::new("Custom Key Rating Set").small().weak());
                            self.draw_star_bar_inline(ui, &block.custom_key_stars, false, ctx);
                            ui.end_row();
                        }
                    });
                let edited_flags: Vec<usize> = block
                    .internal_flags
                    .iter()
                    .chain(&block.extra_rows)
                    .copied()
                    .filter(|&ri| active_rows[ri].iter().any(|l| self.changed(l)))
                    .collect();
                if !edited_flags.is_empty() {
                    ui.add_space(4.0);
                    egui::CollapsingHeader::new(RichText::new(format!("Additional edited filter records ({})", edited_flags.len())).small())
                        .id_salt(("pfc_extra", tab, gname, self.target))
                        .open(if tab.starts_with("__detail") { self.detail_nav.inline_fold_cmd.get() } else { None })
                        .show(ui, |ui| {
                            for ri in edited_flags {
                                let in_detail = tab.starts_with("__detail");
                                let s = &active_rows[ri][0];
                                ui.horizontal(|ui| {
                                    let r = ui.selectable_label(ctx.current == Some(ri), RichText::new(&s.name).small());
                                    if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id) {
                                        *ctx.pick_item = Some((s.name.clone(), s.key.clone()));
                                        if !in_detail {
                                            self.focus = Focus::Items;
                                        }
                                    }
                                    let enabled = self.draw_compact_row_control(ui, ("pfc_ext", ri), ri, false, ctx);
                                    if !enabled {
                                        crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
                                    }
                                });
                            }
                        });
                }
            });
        ui.add_space(4.0);
    }

    pub(crate) fn menu_copy_form_ui(
        &mut self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        block: &CopyFormBlock,
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let HeadingSpec { depth, path, at, .. } = heading;
        let summary = block.summary_row.map(|ri| {
            let s = &ctx.active_rows[ri][0];
            let v = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
            Self::describe(s, v)
        });
        let sum_ref = summary.as_deref().map(|t| (t, false));
        if !self.menu_collapsible_heading_with_summary_ui(ui, heading, sum_ref, ctx) {
            return;
        }
        let (tab, gname, active_rows) = (ctx.tab, ctx.gname, ctx.active_rows);
        let fold_id = menu_rows::fold_id(path, at);
        let indent = INDENT * (depth + 1) as f32;
        let draw_sel_row = |app: &mut Self, ui: &mut egui::Ui, salt: usize, lbl: &str, ri: usize, ctx: &mut MenuPanelCtx<'_>| {
            let in_detail = ctx.tab.starts_with("__detail");
            let s = &active_rows[ri][0];
            let edited = active_rows[ri].iter().any(|l| app.changed(l));
            let mut rt = RichText::new(if edited { format!("{EDIT_MARK} {lbl}") } else { lbl.to_string() });
            if edited {
                rt = rt.color(tone::edit(ui.visuals())).strong();
            }
            let r = ui.scope(|ui| {
                ui.set_min_width(136.0);
                ui.selectable_label(ctx.current == Some(ri), rt).on_hover_text(&s.name)
            }).inner;
            if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id) {
                *ctx.pick_item = Some((s.name.clone(), s.key.clone()));
                if !in_detail {
                    app.focus = Focus::Items;
                }
            }
            let enabled = app.draw_compact_row_control(ui, ("copy_val", salt), ri, false, ctx);
            if !enabled {
                crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
            }
            ui.end_row();
        };
        let copy_rating_active = block.entries.iter().find_map(|e| match e {
            CopyFormRow::Selector { row_idx, label } if label.to_ascii_lowercase().contains("target img") => {
                let s = &active_rows[*row_idx][0];
                let v = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
                Some(Self::describe(s, v).to_ascii_lowercase().contains("rating"))
            }
            _ => None,
        }).unwrap_or(true);
        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 2, bottom: 4 })
            .show(ui, |ui| {
                let mut i = 0usize;
                let mut grid_seq = 0usize;
                while i < block.entries.len() {
                    match &block.entries[i] {
                        CopyFormRow::StarBar(items) => {
                            ui.add_space(2.0);
                            let mut lbl_rt = RichText::new("Target Img (Rating)");
                            if !copy_rating_active {
                                lbl_rt = lbl_rt.weak();
                            }
                            ui.label(lbl_rt);
                            self.draw_star_bar_inline(ui, items, !copy_rating_active, ctx);
                            ui.add_space(2.0);
                            i += 1;
                        }
                        CopyFormRow::Selector { .. } => {
                            let start = i;
                            while i < block.entries.len() && matches!(block.entries[i], CopyFormRow::Selector { .. }) {
                                i += 1;
                            }
                            egui::Grid::new(("menu_copy_grid", tab, gname, &fold_id, self.target, grid_seq))
                                .num_columns(2)
                                .striped(true)
                                .spacing([18.0, 4.0])
                                .show(ui, |ui| {
                                    for (offset, entry) in block.entries[start..i].iter().enumerate() {
                                        if let CopyFormRow::Selector { row_idx, label } = entry {
                                            draw_sel_row(self, ui, start + offset, label, *row_idx, ctx);
                                        }
                                    }
                                });
                            grid_seq += 1;
                        }
                    }
                }
            });
        ui.add_space(4.0);
    }
}

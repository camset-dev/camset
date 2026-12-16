//! Camera-style checklists, DISP cycle cards, 5-star rating toggles, and Playback Filter Condition panels.
//!
//! All detection relies strictly on definition setting labels, row paths, and option shapes (decision 20).

use crate::*;

/// Row indent matching `menu_view::ROW_INDENT`.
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
    let mut custom_key_stars = Vec::new();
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
            if let (Some(tag), Some((on_val, off_val))) = (rating_star_tag(s), checkbox_pair(s)) {
                custom_key_stars.push(StarRatingItem { row_idx: *index, tag, on_val, off_val });
                continue;
            }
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

impl App {
    #[allow(clippy::too_many_arguments)]
    fn draw_checkbox_cell(
        &mut self,
        ui: &mut egui::Ui,
        row_idx: usize,
        label: &str,
        on_val: i64,
        off_val: i64,
        editable: bool,
        foreign: bool,
        current: Option<usize>,
        moved: bool,
        force_disabled_title: Option<&str>,
        active_rows: &[Vec<Setting>],
        actions: &mut Vec<Action>,
        pick_item: &mut Option<(String, String)>,
    ) {
        let row = &active_rows[row_idx];
        let s = &row[0];
        let cur = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
        let mut checked = cur == Some(on_val);
        let locked = !editable || !self.shape_ok(s) || self.locked_why(s, self.target).is_some();
        let can_edit = !locked && !(checked && force_disabled_title.is_some());
        let edited = row.iter().any(|l| self.changed(l));
        let selected = current == Some(row_idx);
        let v = ui.visuals().clone();
        ui.horizontal(|ui| {
            let mut cb = ui.add_enabled(can_edit, egui::Checkbox::without_text(&mut checked));
            if let Some(tip) = force_disabled_title.filter(|_| cur == Some(on_val)) {
                cb = cb.on_disabled_hover_text(tip);
            }
            if cb.changed() {
                actions.push(Action::Set(self.target, s.slot(), if checked { on_val } else { off_val }));
                *pick_item = Some((s.name.clone(), s.key.clone()));
            }
            let text = if edited { format!("{EDIT_MARK} {label}") } else { label.to_string() };
            let mut rt = RichText::new(text);
            if edited {
                rt = rt.color(tone::edit(&v)).strong();
            } else if (!checked || foreign) && !selected {
                rt = rt.weak();
            }
            let r = ui.selectable_label(selected, rt).on_hover_text(&s.name);
            if r.clicked() {
                *pick_item = Some((s.name.clone(), s.key.clone()));
                self.focus = Focus::Items;
            }
            if selected && moved {
                r.scroll_to_me(None);
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_compact_row_control(
        &mut self,
        ui: &mut egui::Ui,
        id_tag: (&str, usize),
        row_idx: usize,
        dimmed: bool,
        editable: bool,
        active_rows: &[Vec<Setting>],
        actions: &mut Vec<Action>,
        pick_item: &mut Option<(String, String)>,
    ) {
        let s = &active_rows[row_idx][0];
        let cur = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
        let can_edit = editable && self.shape_ok(s) && self.locked_why(s, self.target).is_none();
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
                        egui::ComboBox::from_id_salt((id_tag.0, id_tag.1, &s.key, self.target))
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
            if ui.selectable_label(false, rt).on_hover_text(&s.name).clicked() {
                *pick_item = Some((s.name.clone(), s.key.clone()));
                self.focus = Focus::Items;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_star_bar_inline(
        &mut self,
        ui: &mut egui::Ui,
        items: &[StarRatingItem],
        dimmed: bool,
        editable: bool,
        active_rows: &[Vec<Setting>],
        actions: &mut Vec<Action>,
        pick_item: &mut Option<(String, String)>,
    ) {
        let v = ui.visuals().clone();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for it in items {
                let row = &active_rows[it.row_idx];
                let s = &row[0];
                let cur = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
                let active = cur == Some(it.on_val);
                let edited = row.iter().any(|l| self.changed(l));
                let can_edit = editable && self.shape_ok(s) && self.locked_why(s, self.target).is_none();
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
                let resp = ui.add_enabled(can_edit, btn).on_hover_text(&s.name);
                if resp.clicked() {
                    actions.push(Action::Set(self.target, s.slot(), if active { it.off_val } else { it.on_val }));
                    *pick_item = Some((s.name.clone(), s.key.clone()));
                }
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn render_extra_lines(
        &mut self,
        ui: &mut egui::Ui,
        extra_lines: &[usize],
        lines: &[Line],
        tag: &str,
        current: Option<usize>,
        editable: bool,
        active_rows: &[Vec<Setting>],
        actions: &mut Vec<Action>,
        pick_item: &mut Option<(String, String)>,
    ) {
        if extra_lines.is_empty() {
            return;
        }
        ui.add_space(2.0);
        for &li in extra_lines {
            if let Line::Row { index, .. } = lines[li] {
                let s = &active_rows[index][0];
                ui.horizontal(|ui| {
                    if ui.selectable_label(current == Some(index), &s.name).clicked() {
                        *pick_item = Some((s.name.clone(), s.key.clone()));
                        self.focus = Focus::Items;
                    }
                    self.draw_compact_row_control(ui, (tag, index), index, false, editable, active_rows, actions, pick_item);
                });
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn menu_star_rating_ui(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        depth: usize,
        path: &[String],
        at: &[i64],
        block: &StarRatingBlock,
        lines: &[Line],
        tab: &str,
        gname: &str,
        active_rows: &[Vec<Setting>],
        current: Option<usize>,
        moved: bool,
        editable: bool,
        actions: &mut Vec<Action>,
        fold: &mut Option<Vec<String>>,
        pick_item: &mut Option<(String, String)>,
    ) {
        let on_cnt = block.items.iter().filter(|it| {
            let s = &active_rows[it.row_idx][0];
            self.doc.as_ref().and_then(|d| d.value(self.target, s.slot())) == Some(it.on_val)
        }).count();
        let summary = format!("{on_cnt} of {} active", block.items.len());
        if !self.menu_collapsible_heading_with_summary_ui(ui, label, Some((&summary, on_cnt > 0)), depth, path, at, tab, gname, moved, fold) {
            return;
        }
        let indent = INDENT * (depth + 1) as f32;
        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 2, bottom: 4 })
            .show(ui, |ui| {
                if label == "Copy" {
                    ui.label(RichText::new("Target Img (Rating)").small().weak());
                }
                self.draw_star_bar_inline(ui, &block.items, false, editable, active_rows, actions, pick_item);
                self.render_extra_lines(ui, &block.extra_lines, lines, "star_ext", current, editable, active_rows, actions, pick_item);
            });
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn menu_checklist_ui(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        depth: usize,
        path: &[String],
        at: &[i64],
        block: &ChecklistBlock,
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
        let on_cnt = block.items.iter().filter(|it| {
            let s = &active_rows[it.row_idx][0];
            self.doc.as_ref().and_then(|d| d.value(self.target, s.slot())) == Some(it.on_val)
        }).count();
        let summary = format!("{on_cnt} of {} {}", block.items.len(), block.summary_word);
        if !self.menu_collapsible_heading_with_summary_ui(ui, label, Some((&summary, false)), depth, path, at, tab, gname, moved, fold) {
            return;
        }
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
                            self.draw_checkbox_cell(ui, left.row_idx, &left.label, left.on_val, left.off_val, editable, foreign, current, moved, None, active_rows, actions, pick_item);
                            if let Some(right) = block.items.get(ri + mid) {
                                self.draw_checkbox_cell(ui, right.row_idx, &right.label, right.on_val, right.off_val, editable, foreign, current, moved, None, active_rows, actions, pick_item);
                            } else {
                                ui.label("");
                            }
                            ui.end_row();
                        }
                    });
                self.render_extra_lines(ui, &block.extra_lines, lines, "chk_ext", current, editable, active_rows, actions, pick_item);
            });
        ui.add_space(4.0);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn menu_disp_block_ui(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        depth: usize,
        path: &[String],
        at: &[i64],
        block: &DispBlock,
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
        let on_cnt = block.entries.iter().filter(|e| {
            let s = &active_rows[e.row_idx][0];
            self.doc.as_ref().and_then(|d| d.value(self.target, s.slot())) == Some(e.on_val)
        }).count();
        let summary = format!("{on_cnt} of {} screens", block.entries.len());
        if !self.menu_collapsible_heading_with_summary_ui(ui, label, Some((&summary, false)), depth, path, at, tab, gname, moved, fold) {
            return;
        }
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
                        self.draw_compact_row_control(ui, ("disp_act", sel_idx), sel_idx, false, editable, active_rows, actions, pick_item);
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
                            self.draw_checkbox_cell(ui, e.row_idx, &e.label, e.on_val, e.off_val, editable, foreign, current, moved, lock_last, active_rows, actions, pick_item);
                            if e.timeout_row.is_none() && e.custom_toggles.is_empty() {
                                ui.label("");
                            } else {
                                ui.horizontal_wrapped(|ui| {
                                    if let Some((ti, _, _)) = e.timeout_row {
                                        self.draw_compact_row_control(ui, ("disp_to", e.row_idx), ti, !is_checked, editable, active_rows, actions, pick_item);
                                    }
                                    for &(si, part, ov, fv) in &e.custom_toggles {
                                        self.draw_checkbox_cell(ui, si, part, ov, fv, editable && is_checked, foreign || !is_checked, current, moved, None, active_rows, actions, pick_item);
                                    }
                                });
                            }
                            ui.end_row();
                        }
                    });
                self.render_extra_lines(ui, &block.extra_lines, lines, "disp_ext", current, editable, active_rows, actions, pick_item);
            });
        ui.add_space(4.0);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn menu_playback_filter_ui(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        depth: usize,
        path: &[String],
        at: &[i64],
        block: &PlaybackFilterBlock,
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
        let active_cnt = block.criteria.iter().filter(|c| {
            c.enable.is_some_and(|(ri, on_v, _)| {
                let s = &active_rows[ri][0];
                self.doc.as_ref().and_then(|d| d.value(self.target, s.slot())) == Some(on_v)
            })
        }).count();
        let summary = if active_cnt == 0 {
            "No filters active".to_string()
        } else {
            format!("{active_cnt} active")
        };
        if !self.menu_collapsible_heading_with_summary_ui(ui, label, Some((&summary, active_cnt > 0)), depth, path, at, tab, gname, moved, fold) {
            return;
        }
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
                                    self.draw_checkbox_cell(ui, ri, c.label, on_v, off_v, editable, foreign, current, moved, None, active_rows, actions, pick_item);
                                    on
                                }
                                None => {
                                    ui.label(RichText::new(c.label));
                                    true
                                }
                            };
                            if !c.star_items.is_empty() {
                                self.draw_star_bar_inline(ui, &c.star_items, !enabled_crit, editable, active_rows, actions, pick_item);
                            } else if !c.value_rows.is_empty() {
                                ui.horizontal_wrapped(|ui| {
                                    for &vi in &c.value_rows {
                                        self.draw_compact_row_control(ui, ("pfc_val", ci * 100 + vi), vi, !enabled_crit, editable, active_rows, actions, pick_item);
                                    }
                                });
                            } else if let Some(arr_idx) = c.card_array_idx {
                                let s = &active_rows[arr_idx][0];
                                let r = ui.selectable_label(current == Some(arr_idx), RichText::new("Selected on camera card").small().weak())
                                    .on_hover_text("Camera-selected card dates/folders; click to inspect raw slots");
                                if r.clicked() {
                                    *pick_item = Some((s.name.clone(), s.key.clone()));
                                    self.focus = Focus::Items;
                                }
                            } else {
                                ui.label("");
                            }
                            ui.end_row();
                        }
                        if !block.custom_key_stars.is_empty() {
                            ui.label(RichText::new("Custom Key Rating Set").small().weak());
                            self.draw_star_bar_inline(ui, &block.custom_key_stars, false, editable, active_rows, actions, pick_item);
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
                        .show(ui, |ui| {
                            for ri in edited_flags {
                                let s = &active_rows[ri][0];
                                ui.horizontal(|ui| {
                                    if ui.selectable_label(current == Some(ri), RichText::new(&s.name).small()).clicked() {
                                        *pick_item = Some((s.name.clone(), s.key.clone()));
                                        self.focus = Focus::Items;
                                    }
                                    self.draw_compact_row_control(ui, ("pfc_ext", ri), ri, false, editable, active_rows, actions, pick_item);
                                });
                            }
                        });
                }
            });
        ui.add_space(4.0);
    }
}

//! Edit mode's columns: the Menu on the left, a tab's groups and rows, and the search's results.

use crate::*;
use egui_extras::{Column, TableBuilder};

/// How far a submenu's rows are indented under the row that opens it, per level, in the "As on the camera" layout.
pub(crate) const ROW_INDENT: f32 = 14.0;

/// Title and fold-tree coordinates for a collapsible heading inside a camera-layout menu group.
#[derive(Clone, Copy)]
pub(crate) struct HeadingSpec<'a> {
    pub(crate) label: &'a str,
    pub(crate) depth: usize,
    pub(crate) path: &'a [String],
    pub(crate) at: &'a [i64],
}

/// Shared rendering state passed to custom camera-layout menu panel builders and cell helpers.
pub(crate) struct MenuPanelCtx<'a> {
    pub(crate) tab: &'a str,
    pub(crate) gname: &'a str,
    pub(crate) active_rows: &'a [Vec<Setting>],
    pub(crate) current: Option<usize>,
    pub(crate) moved: bool,
    pub(crate) editable: bool,
    pub(crate) foreign: bool,
    pub(crate) actions: &'a mut Vec<Action>,
    pub(crate) fold: &'a mut Option<Vec<String>>,
    pub(crate) pick_item: &'a mut Option<(String, String)>,
    pub(crate) pick_norec: &'a mut Option<(String, usize, i64)>,
}

struct ItemsNavCtx<'a> {
    tab: &'a str,
    gname: &'a str,
    clean_mode: bool,
    only_changed: bool,
    cross_mat: Option<&'a crate::pages::customize::CrossModeMatrix>,
    cross_id: egui::Id,
    cross_active: &'a mut bool,
    active_rows: &'a [Vec<Setting>],
    def_names: &'a [String],
    rec_media_iq: &'a Option<Setting>,
    lines: &'a [Line],
    items: &'a [Item],
}

struct DrilledFamilyCtx<'a> {
    tab: &'a str,
    gname: &'a str,
    group_fams: &'a [(String, Vec<Setting>)],
    active_fam_table: &'a str,
    editable: bool,
}

/// One entry of the items column: a line of the group's layout (`lines[li]`), or a part of a screen's split view
/// (`Line::Screen`): an orientation grid, a rail entry's label with the pane's rows under it, and the head of the also-kept section.
enum Item {
    Line(usize),
    Orientations(String, usize, usize),
    Pane(String, usize),
    Member(usize, usize),
    Also(usize, usize, Vec<String>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HoldSubTrigger {
    IsoAuto,
    SpotMetering,
    ContBracket,
    SingleBracket,
    WbBracket,
    DroBracket,
    AnyBracket,
    ContShooting,
    ExpertAlways,
}

impl HoldSubTrigger {
    pub(crate) fn matches_parent_label(self, label: &str) -> bool {
        let low = label.trim().to_ascii_lowercase();
        match self {
            Self::IsoAuto => low == "auto" || low == "iso auto",
            Self::SpotMetering => low == "spot" || low.starts_with("spot:") || low.starts_with("spot "),
            Self::ContBracket => low.contains("cont. bracket"),
            Self::SingleBracket => low.contains("single bracket"),
            Self::WbBracket => low.contains("wb bracket"),
            Self::DroBracket => low.contains("dro bracket"),
            Self::AnyBracket => low.contains("bracket"),
            Self::ContShooting => low.contains("cont. shooting") || low.contains("speed prior"),
            Self::ExpertAlways => false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum HoldSubSlot {
    ArrayElem { row_idx: usize, elem: u16 },
    IndexedRow { row_idx: usize },
}

pub(crate) struct HoldSubRow {
    pub(crate) label: String,
    pub(crate) trigger: HoldSubTrigger,
    pub(crate) slots: Vec<Option<HoldSubSlot>>,
}

/// Match a custom-hold companion, bracket, or expert snapshot setting to its parent row in the Hold matrix.
pub(crate) fn classify_hold_companion(raw_name: &str) -> Option<(&'static str, &'static str, HoldSubTrigger)> {
    let trimmed = raw_name.trim();
    let stripped = trimmed
        .strip_prefix("Recall Custom hold:")
        .or_else(|| trimmed.strip_prefix("Recall custom hold:"))
        .unwrap_or(trimmed)
        .trim();
    let low = stripped.to_ascii_lowercase();
    let out = match low.as_str() {
        "iso auto minimum" => ("ISO", "ISO AUTO Min", HoldSubTrigger::IsoAuto),
        "iso auto maximum" => ("ISO", "ISO AUTO Max", HoldSubTrigger::IsoAuto),
        "spot size" => ("Metering Mode", "Spot size", HoldSubTrigger::SpotMetering),
        "cont. bracket setting" | "drive mode bracket multi" => ("Drive Mode", "Cont. Bracket", HoldSubTrigger::ContBracket),
        "single bracket setting" | "drive mode bracket single" => ("Drive Mode", "Single Bracket", HoldSubTrigger::SingleBracket),
        "wb bracket setting" | "drive mode bracket white balance" => ("Drive Mode", "WB Bracket", HoldSubTrigger::WbBracket),
        "dro bracket setting" | "drive mode bracket dro" => ("Drive Mode", "DRO Bracket", HoldSubTrigger::DroBracket),
        "bracket order" | "drive mode bracket order" => ("Drive Mode", "Bracket Order", HoldSubTrigger::AnyBracket),
        "continuous speed (remembered)" => ("Drive Mode", "Cont. Speed", HoldSubTrigger::ContShooting),
        "exposure step" => ("Exposure Comp.", "Exposure step", HoldSubTrigger::ExpertAlways),
        _ => return None,
    };
    Some(out)
}

pub(crate) struct CustomHoldCell {
    pub(crate) reg_idx: usize,
    pub(crate) reg_elem: Option<u16>,
    pub(crate) val_idx: Option<usize>,
}

pub(crate) struct CustomHoldRow {
    pub(crate) canon: String,
    pub(crate) name: String,
    pub(crate) cells: Vec<Option<CustomHoldCell>>,
    pub(crate) subs: Vec<HoldSubRow>,
}

/// Parse an array-backed `"Recall Custom hold: <Param> registered"` row name into `<Param>`.
fn parse_array_hold_registered(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    let rest = trimmed
        .strip_prefix("Recall Custom hold:")
        .or_else(|| trimmed.strip_prefix("Recall custom hold:"))?
        .trim();
    let param = rest.strip_suffix(" registered")?.trim();
    (!param.is_empty()).then_some(param)
}

pub(crate) struct CustomHoldMatrix {
    pub(crate) holds: Vec<String>,
    pub(crate) rows: Vec<CustomHoldRow>,
    pub(crate) extra_rows: Vec<(usize, usize)>,
}

/// Dynamically resolve `(registered_value, not_registered_value)` from a toggle's value labels so
/// inverted encodings work without hard-coding raw numbers; returns `None` if either label is absent.
pub(crate) fn registered_pair(s: &Setting) -> Option<(i64, i64)> {
    let reg = s.values.iter().find(|(_, l)| {
        let low = l.trim().to_ascii_lowercase();
        low == "registered" || low == "on"
    }).map(|(v, _)| *v)?;
    let unreg = s.values.iter().find(|(_, l)| {
        let low = l.trim().to_ascii_lowercase();
        low == "not registered" || low == "off"
    }).map(|(v, _)| *v)?;
    Some((reg, unreg))
}

pub(crate) fn heading_span(lines: &[Line], start_li: usize) -> Option<usize> {
    let Line::Heading { depth: head_depth, .. } = lines.get(start_li)? else {
        return None;
    };
    let mut end_li = start_li + 1;
    while end_li < lines.len() {
        match &lines[end_li] {
            Line::More | Line::Mode(_) => break,
            l if l.depth() <= *head_depth => break,
            _ => end_li += 1,
        }
    }
    Some(end_li)
}

fn preset_focus_zoom_block(lines: &[Line], rows: &[Vec<Setting>], start_li: usize) -> Option<(usize, usize)> {
    let Line::Heading { label, .. } = lines.get(start_li)? else {
        return None;
    };
    if label != "Preset Focus/Zoom" {
        return None;
    }
    let end_li = heading_span(lines, start_li)?;
    let mut primary: Option<usize> = None;
    let mut fallback: Option<usize> = None;
    let mut matched = 0usize;
    for l in &lines[(start_li + 1)..end_li] {
        let Line::Row { index, .. } = l else {
            return None;
        };
        let s = &rows.get(*index)?.first()?;
        if s.row.first().map(String::as_str) != Some("Preset Focus/Zoom") || s.scalar || s.index.is_some() {
            return None;
        }
        matched += 1;
        if fallback.is_none() {
            fallback = Some(*index);
        }
        let low = s.name.to_ascii_lowercase();
        if primary.is_none() && (low.ends_with("slot registered") || low.ends_with("lens name") || low.ends_with("preset focus zoom enable")) {
            primary = Some(*index);
        }
    }
    if matched < 2 {
        return None;
    }
    Some((end_li, primary.or(fallback)?))
}

struct FocusAreaLimitItem {
    row_idx: usize,
    label: String,
    is_tracking: bool,
    allow_val: i64,
    block_val: i64,
}

pub(crate) struct FocusAreaLimitBlock {
    items: Vec<FocusAreaLimitItem>,
}

fn focus_area_limit_block(lines: &[Line], rows: &[Vec<Setting>], start_li: usize) -> Option<(usize, FocusAreaLimitBlock)> {
    let Line::Heading { label, .. } = lines.get(start_li)? else {
        return None;
    };
    if label != "Focus Area Limit" {
        return None;
    }
    let end_li = heading_span(lines, start_li)?;
    let mut items = Vec::new();
    for l in &lines[(start_li + 1)..end_li] {
        let Line::Row { index, .. } = l else {
            return None;
        };
        let s = rows.get(*index)?.first()?;
        let (allow_val, block_val) = crate::pages::checklists::checkbox_pair(s)?;
        let raw_name = s.name.trim();
        let after_prefix = raw_name.strip_prefix("Focus Area Limit").unwrap_or(raw_name).trim();
        let after_ctx = if let Some(rest) = after_prefix.strip_prefix('[') {
            rest.split_once(']').map_or(after_prefix, |(_, r)| r).trim()
        } else {
            after_prefix
        };
        let clean_tail = after_ctx.strip_prefix(':').unwrap_or(after_ctx).trim();
        let (is_tracking, item_lbl) = if let Some(r) = clean_tail.strip_prefix("Tracking:") {
            (true, r.trim().to_string())
        } else if let Some(r) = clean_tail.strip_prefix("Tracking ") {
            (true, r.trim().to_string())
        } else {
            (false, clean_tail.to_string())
        };
        items.push(FocusAreaLimitItem {
            row_idx: *index,
            label: if item_lbl.is_empty() { raw_name.to_string() } else { item_lbl },
            is_tracking,
            allow_val,
            block_val,
        });
    }
    if items.len() < 4 {
        return None;
    }
    let rank_of = |lbl: &str| -> (usize, String) {
        let low = lbl.trim().to_ascii_lowercase();
        let r = match low.as_str() {
            "wide" => 0,
            "zone" => 1,
            "center" | "center fix" => 2,
            "spot: xs" | "flexible spot xs" => 3,
            "spot: s" | "flexible spot s" | "spot s" => 4,
            "spot: m" | "flexible spot m" | "spot m" => 5,
            "spot: l" | "flexible spot l" | "spot l" => 6,
            "spot: xl" | "flexible spot xl" | "spot xl" => 7,
            "expand spot" | "expand flexible spot" => 8,
            "custom 1" => 9,
            "custom 2" => 10,
            "custom 3" => 11,
            _ => 99,
        };
        (r, low)
    };
    items.sort_by(|a, b| a.is_tracking.cmp(&b.is_tracking).then_with(|| rank_of(&a.label).cmp(&rank_of(&b.label))));
    Some((end_li, FocusAreaLimitBlock { items }))
}

/// Short column titles for hold columns by stripping the longest shared leading space-delimited word prefix
/// across all holds (stepping back one word if stripping would leave bare digits) and uppercasing the first ASCII letter.
pub(crate) fn hold_short_titles(holds: &[String]) -> Vec<String> {
    if holds.is_empty() {
        return Vec::new();
    }
    let split: Vec<Vec<&str>> = holds.iter().map(|h| h.split_whitespace().collect()).collect();
    let min_words = split.iter().map(Vec::len).min().unwrap_or(0);
    let mut prefix = 0;
    while prefix + 1 < min_words {
        let word = split[0][prefix];
        if split.iter().all(|w| w[prefix].eq_ignore_ascii_case(word)) {
            prefix += 1;
        } else {
            break;
        }
    }
    if prefix >= 2 && split.iter().all(|w| w[prefix..].len() == 1 && w[prefix].chars().all(|c| c.is_ascii_digit())) {
        prefix -= 1;
    }
    split.into_iter().map(|words| {
        let rest = words[prefix..].join(" ");
        let mut ch = rest.chars();
        match ch.next() {
            Some(first) if first.is_ascii_lowercase() => format!("{}{}", first.to_ascii_uppercase(), ch.as_str()),
            Some(_) => rest,
            None => String::new(),
        }
    }).collect()
}

/// Collect a multi-hold custom registration matrix structurally from `lines[start_li..]`, pairing each
/// `<Param>: registered` toggle with its registered `<Param>` value row per hold. Returns `None` if no such
/// toggles exist or any toggle lacks explicit Registered/Not-registered labels, stopping before non-hold sub-sections.
pub(crate) fn custom_hold_matrix(lines: &[Line], rows: &[Vec<Setting>], def_names: &[String], start_li: usize) -> Option<(usize, CustomHoldMatrix)> {
    let Line::Heading { depth: head_depth, .. } = &lines.get(start_li)? else { return None };
    let mut end_li = start_li + 1;
    while end_li < lines.len() {
        match &lines[end_li] {
            Line::More | Line::Mode(_) => break,
            Line::Heading { depth, .. } | Line::Row { depth, .. } | Line::Screen { depth, .. } | Line::NoRecord { depth, .. }
                if *depth <= *head_depth => break,
            _ => end_li += 1,
        }
    }
    // Check each child sub-heading (depth == head_depth + 1) and keep child sections that hold either
    // `: registered` toggles (Hold 1..3) or companion/bracket rows (e.g. Drive Mode Cont./Single Bracket).
    let mut trimmed_end = end_li;
    let mut i = start_li + 1;
    while i < end_li {
        if let Line::Heading { depth, .. } = &lines[i] {
            if *depth == head_depth + 1 {
                let mut sub_end = i + 1;
                while sub_end < end_li {
                    match &lines[sub_end] {
                        Line::Heading { depth: d, .. } if *d <= head_depth + 1 => break,
                        _ => sub_end += 1,
                    }
                }
                let has_reg_or_companion = lines[(i + 1)..sub_end].iter().any(|l| {
                    let Line::Row { index, .. } = l else { return false };
                    let Some(s) = rows.get(*index).and_then(|r| r.first()) else { return false };
                    let canon = def_names.get(*index).map(String::as_str).unwrap_or(s.name.as_str());
                    s.name.ends_with(": registered") || classify_hold_companion(canon).is_some() || classify_hold_companion(&s.name).is_some()
                });
                if !has_reg_or_companion {
                    trimmed_end = i;
                    break;
                }
                i = sub_end;
                continue;
            }
        }
        i += 1;
    }
    end_li = trimmed_end;

    let mut holds: Vec<String> = Vec::new();
    let mut param_names: Vec<String> = Vec::new();
    let mut by_hold_param: std::collections::HashMap<(usize, String), CustomHoldCell> = Default::default();
    let mut used: std::collections::HashSet<usize> = Default::default();
    let hold_index = |holds: &mut Vec<String>, name: String| -> usize {
        if let Some(p) = holds.iter().position(|h| h == &name) { p } else { holds.push(name); holds.len() - 1 }
    };
    for l in &lines[(start_li + 1)..end_li] {
        let Line::Row { index, .. } = l else { continue };
        let Some(s) = rows.get(*index).and_then(|r| r.first()) else { continue };
        let Some(hold) = s.row.get(1).cloned() else { continue };
        if let Some(param) = s.name.strip_suffix(": registered") {
            registered_pair(s)?;
            let hi = hold_index(&mut holds, hold);
            if !param_names.iter().any(|n| n == param) {
                param_names.push(param.to_string());
            }
            used.insert(*index);
            by_hold_param.entry((hi, param.to_string()))
                .and_modify(|c| {
                    c.reg_idx = *index;
                    c.reg_elem = None;
                })
                .or_insert(CustomHoldCell { reg_idx: *index, reg_elem: None, val_idx: None });
        }
    }
    if holds.len() >= 2 {
        for l in &lines[(start_li + 1)..end_li] {
            let Line::Row { index, .. } = l else { continue };
            if used.contains(index) {
                continue;
            }
            let Some(s) = rows.get(*index).and_then(|r| r.first()) else { continue };
            if s.scalar || s.index.is_some() || (s.count as usize) < holds.len() {
                continue;
            }
            let canon = def_names.get(*index).map(String::as_str).unwrap_or(s.name.as_str());
            let Some(param) = parse_array_hold_registered(canon).or_else(|| parse_array_hold_registered(&s.name)) else {
                continue;
            };
            registered_pair(s)?;
            if !param_names.iter().any(|n| n == param) {
                param_names.push(param.to_string());
            }
            used.insert(*index);
            for hi in 0..holds.len() {
                by_hold_param.entry((hi, param.to_string()))
                    .or_insert(CustomHoldCell { reg_idx: *index, reg_elem: Some(hi as u16), val_idx: None });
            }
        }
    }
    for l in &lines[(start_li + 1)..end_li] {
        let Line::Row { index, .. } = l else { continue };
        let Some(s) = rows.get(*index).and_then(|r| r.first()) else { continue };
        let canon = def_names.get(*index).map(String::as_str).unwrap_or(s.name.as_str());
        if canon.ends_with(": registered") { continue; }
        let Some(hold) = s.row.get(1) else { continue };
        let Some(hi) = holds.iter().position(|h| h == hold) else { continue };
        let key = if by_hold_param.contains_key(&(hi, canon.to_string())) {
            Some((hi, canon.to_string()))
        } else {
            s.row.get(2).cloned().filter(|lbl| by_hold_param.contains_key(&(hi, lbl.clone()))).map(|lbl| (hi, lbl))
        };
        if let Some(cell) = key.and_then(|k| by_hold_param.get_mut(&k)) {
            cell.val_idx = Some(*index);
            used.insert(*index);
        }
    }
    if holds.len() < 2 || param_names.len() < 2 {
        return None;
    }
    let mut subs_by_param: Vec<Vec<HoldSubRow>> = (0..param_names.len()).map(|_| Vec::new()).collect();
    for l in &lines[(start_li + 1)..end_li] {
        let Line::Row { index, .. } = l else { continue };
        if used.contains(index) {
            continue;
        }
        let Some(s) = rows.get(*index).and_then(|r| r.first()) else { continue };
        let canon = def_names.get(*index).map(String::as_str).unwrap_or(s.name.as_str());
        let Some((parent_param, sub_label, trigger)) = classify_hold_companion(canon).or_else(|| classify_hold_companion(&s.name)) else {
            continue;
        };
        let Some(pi) = param_names.iter().position(|p| p == parent_param) else {
            continue;
        };
        let is_array = !s.scalar && s.index.is_none() && (s.count as usize) >= holds.len();
        if is_array {
            let slots = (0..holds.len())
                .map(|hi| Some(HoldSubSlot::ArrayElem { row_idx: *index, elem: hi as u16 }))
                .collect();
            subs_by_param[pi].push(HoldSubRow {
                label: sub_label.to_string(),
                trigger,
                slots,
            });
            used.insert(*index);
        } else {
            let hi = s.row.get(1)
                .and_then(|h| holds.iter().position(|x| x == h))
                .or_else(|| s.index.map(|idx| idx as usize).filter(|&idx| idx < holds.len()));
            if let Some(hi) = hi {
                let entry = if let Some(existing) = subs_by_param[pi].iter_mut().find(|sr| sr.label == sub_label && sr.trigger == trigger) {
                    existing
                } else {
                    subs_by_param[pi].push(HoldSubRow {
                        label: sub_label.to_string(),
                        trigger,
                        slots: vec![None; holds.len()],
                    });
                    subs_by_param[pi].last_mut().expect("just pushed")
                };
                if entry.slots[hi].is_none() {
                    entry.slots[hi] = Some(HoldSubSlot::IndexedRow { row_idx: *index });
                }
                used.insert(*index);
            } else if s.index.is_some() {
                used.insert(*index);
            }
        }
    }
    let extra_rows = lines[(start_li + 1)..end_li]
        .iter()
        .filter_map(|l| match l {
            Line::Row { index, depth } if !used.contains(index) => Some((*index, *depth)),
            _ => None,
        })
        .collect();
    let mut keyed_rows: Vec<(Vec<i64>, bool, usize, CustomHoldRow)> = param_names.into_iter().zip(subs_by_param).enumerate().map(|(orig_idx, (canon, subs))| {
        let cells: Vec<Option<CustomHoldCell>> = (0..holds.len()).map(|hi| by_hold_param.remove(&(hi, canon.clone()))).collect();
        let hold1_val = cells.first()
            .and_then(|c| c.as_ref())
            .and_then(|c| c.val_idx)
            .and_then(|vi| rows.get(vi).and_then(|r| r.first()));
        let display_name = hold1_val
            .and_then(|s| s.row.get(2).cloned())
            .filter(|lbl| !lbl.trim().is_empty())
            .unwrap_or_else(|| canon.clone());
        let (has_at, sort_at) = match hold1_val.filter(|s| s.row_at.len() >= 3) {
            Some(s) => (true, s.row_at.clone()),
            None => (false, Vec::new()),
        };
        (sort_at, has_at, orig_idx, CustomHoldRow { canon, name: display_name, cells, subs })
    }).collect();
    keyed_rows.sort_by(|a, b| {
        let ka = if a.1 { (0u8, a.0.as_slice(), a.2) } else { (1u8, &[][..], a.2) };
        let kb = if b.1 { (0u8, b.0.as_slice(), b.2) } else { (1u8, &[][..], b.2) };
        ka.cmp(&kb)
    });
    let rows_out = keyed_rows.into_iter().map(|(_, _, _, r)| r).collect();
    Some((end_li, CustomHoldMatrix { holds, rows: rows_out, extra_rows }))
}

pub(crate) enum CustomBlock {
    Hold(usize, CustomHoldMatrix),
    FnGrid(usize, crate::pages::customize::FnMenuGrid),
    MyDials(usize, crate::pages::customize::MyDialGrid),
    DialWheel(usize, crate::pages::customize::DialWheelPanel),
    PresetFocusZoom(usize, usize),
    FocusAreaLimit(usize, FocusAreaLimitBlock),
    Keys(usize, crate::pages::customize::CustomKeyPanel),
    Stars(usize, crate::pages::checklists::StarRatingBlock),
    CopyForm(usize, crate::pages::checklists::CopyFormBlock),
    Checklist(usize, crate::pages::checklists::ChecklistBlock),
    Disp(usize, crate::pages::checklists::DispBlock),
    PlaybackFilter(usize, crate::pages::checklists::PlaybackFilterBlock),
    ImageQuality(usize, Box<crate::pages::image_quality::ImageQualityBlock>),
    CodecSettings(usize, crate::pages::image_quality::CodecSettingsBlock),
    TimeCodeUserBit(usize, crate::pages::camera_panels::TimeCodeUserBitBlock),
    IntervalBulb(usize, crate::pages::camera_panels::IntervalBulbBlock),
    RegFlash(usize, crate::pages::camera_panels::RegFlashBlock),
    ZebraCustom(usize, crate::pages::camera_panels::ZebraCustomBlock),
    FilePreview(usize, crate::pages::camera_panels::FilePreviewBlock),
    Brightness(usize, crate::pages::camera_panels::BrightnessBlock),
}

impl CustomBlock {
    pub(crate) fn end_li(&self) -> usize {
        match *self {
            Self::Hold(e, _)
            | Self::FnGrid(e, _)
            | Self::MyDials(e, _)
            | Self::DialWheel(e, _)
            | Self::PresetFocusZoom(e, _)
            | Self::FocusAreaLimit(e, _)
            | Self::Keys(e, _)
            | Self::Stars(e, _)
            | Self::CopyForm(e, _)
            | Self::Checklist(e, _)
            | Self::Disp(e, _)
            | Self::PlaybackFilter(e, _)
            | Self::ImageQuality(e, _)
            | Self::CodecSettings(e, _)
            | Self::TimeCodeUserBit(e, _)
            | Self::IntervalBulb(e, _)
            | Self::RegFlash(e, _)
            | Self::ZebraCustom(e, _)
            | Self::FilePreview(e, _)
            | Self::Brightness(e, _) => e,
        }
    }

    pub(crate) fn contains_row(&self, row_idx: usize) -> bool {
        match self {
            Self::FnGrid(_, g) => g.groups.iter().any(|grp| {
                grp.upper.iter().chain(&grp.lower).flatten().any(|&i| i == row_idx)
            }),
            Self::Keys(_, p) => p.controls.iter().any(|c| c.row_index == row_idx),
            Self::Hold(_, m) => {
                m.extra_rows.iter().any(|&(r, _)| r == row_idx)
                    || m.rows.iter().any(|hr| {
                        hr.cells.iter().flatten().any(|c| c.reg_idx == row_idx || c.val_idx == Some(row_idx))
                            || hr.subs.iter().any(|sr| {
                                sr.slots.iter().flatten().any(|sl| match sl {
                                    HoldSubSlot::ArrayElem { row_idx: r, .. }
                                    | HoldSubSlot::IndexedRow { row_idx: r } => *r == row_idx,
                                })
                            })
                    })
            }
            Self::FilePreview(_, fp) => fp.items.iter().any(|it| matches!(it, crate::pages::camera_panels::FilePreviewItem::Row(i) if *i == row_idx)),
            Self::CopyForm(_, cf) => cf.contains_row(row_idx),
            Self::Brightness(_, br) => br.setup_idx == row_idx || br.manual_idx == row_idx,
            _ => false,
        }
    }
}

pub(crate) struct CustomEntry {
    pub(crate) block: CustomBlock,
    pub(crate) label: String,
    pub(crate) depth: usize,
    pub(crate) path: Vec<String>,
    pub(crate) at: Vec<i64>,
}

pub(crate) fn detect_custom_entry(
    lines: &[Line],
    active_rows: &[Vec<Setting>],
    def_names: &[String],
    rec_media_iq: Option<&Setting>,
    li: usize,
) -> Option<CustomEntry> {
    if let Some(Line::Row { index, depth: 0 }) = lines.get(li) {
        let (end_li, iq) = crate::pages::image_quality::single_slot_image_quality_block(lines, active_rows, def_names, li)?;
        let at = active_rows[*index][0].row_at.clone();
        return Some(CustomEntry {
            block: CustomBlock::ImageQuality(end_li, Box::new(iq)),
            label: "Image Quality Settings".into(),
            depth: 0,
            path: vec!["Image Quality Settings".into()],
            at,
        });
    }
    let Line::Heading { label, depth, path, at } = lines.get(li)? else { return None };
    let mut heading_label = label.clone();
    let block = if let Some((end_li, matrix)) = custom_hold_matrix(lines, active_rows, def_names, li) {
        CustomBlock::Hold(end_li, matrix)
    } else if let Some((end_li, grid)) = crate::pages::customize::fn_menu_grid(lines, active_rows, li) {
        if let Some(disp) = &grid.display_label {
            heading_label = disp.clone();
        }
        CustomBlock::FnGrid(end_li, grid)
    } else if let Some((end_li, grid)) = crate::pages::customize::my_dial_grid(lines, active_rows, li) {
        CustomBlock::MyDials(end_li, grid)
    } else if let Some((end_li, panel)) = crate::pages::customize::dial_wheel_panel(lines, active_rows, li) {
        CustomBlock::DialWheel(end_li, panel)
    } else if let Some((end_li, primary_idx)) = preset_focus_zoom_block(lines, active_rows, li) {
        CustomBlock::PresetFocusZoom(end_li, primary_idx)
    } else if let Some((end_li, fal)) = focus_area_limit_block(lines, active_rows, li) {
        CustomBlock::FocusAreaLimit(end_li, fal)
    } else if let Some((end_li, iq)) = crate::pages::image_quality::image_quality_block(lines, active_rows, def_names, rec_media_iq.cloned(), li) {
        CustomBlock::ImageQuality(end_li, Box::new(iq))
    } else if let Some((end_li, cb)) = crate::pages::image_quality::codec_settings_block(lines, active_rows, def_names, li) {
        CustomBlock::CodecSettings(end_li, cb)
    } else if let Some((end_li, panel)) = crate::pages::customize::custom_key_panel(lines, active_rows, li) {
        CustomBlock::Keys(end_li, panel)
    } else if let Some((end_li, cf)) = crate::pages::checklists::copy_form_block(lines, active_rows, li) {
        CustomBlock::CopyForm(end_li, cf)
    } else if let Some((end_li, stars)) = crate::pages::checklists::star_rating_block(lines, active_rows, li) {
        CustomBlock::Stars(end_li, stars)
    } else if let Some((end_li, chk)) = crate::pages::checklists::checklist_block(lines, active_rows, li) {
        CustomBlock::Checklist(end_li, chk)
    } else if let Some((end_li, disp)) = crate::pages::checklists::disp_block(lines, active_rows, li) {
        CustomBlock::Disp(end_li, disp)
    } else if let Some((end_li, pfc)) = crate::pages::checklists::playback_filter_block(lines, active_rows, li) {
        CustomBlock::PlaybackFilter(end_li, pfc)
    } else if let Some((end_li, tcub)) = crate::pages::camera_panels::time_code_user_bit_block(lines, active_rows, li) {
        CustomBlock::TimeCodeUserBit(end_li, tcub)
    } else if let Some((end_li, iv)) = crate::pages::camera_panels::interval_bulb_block(lines, active_rows, li) {
        CustomBlock::IntervalBulb(end_li, iv)
    } else if let Some((end_li, rf)) = crate::pages::camera_panels::reg_flash_block(lines, active_rows, li) {
        CustomBlock::RegFlash(end_li, rf)
    } else if let Some((end_li, zb)) = crate::pages::camera_panels::zebra_custom_block(lines, active_rows, li) {
        CustomBlock::ZebraCustom(end_li, zb)
    } else if let Some((end_li, fp)) = crate::pages::camera_panels::file_preview_block(lines, active_rows, li) {
        CustomBlock::FilePreview(end_li, fp)
    } else if let Some((end_li, br)) = crate::pages::camera_panels::brightness_block(lines, active_rows, li) {
        CustomBlock::Brightness(end_li, br)
    } else {
        return None;
    };
    Some(CustomEntry {
        block,
        label: heading_label,
        depth: *depth,
        path: path.clone(),
        at: at.clone(),
    })
}

/// Top accent bar thickness and clear vertical breathing room below it inside each column/pane.
pub(crate) const PANE_FOCUS_BAR_H: f32 = 2.0;
pub(crate) const PANE_FOCUS_GAP: f32 = 8.0;

/// Responsive default, min, and max widths for the right `Detail` inspector pane:
/// defaults to ~50% of remaining workspace (`380..=520` pt comfortable measure), leaving
/// room for the center `Items` list, while letting users drag wider up to `max_w`.
pub(crate) fn detail_panel_bounds(avail: f32, saved: Option<f32>) -> (f32, f32, f32) {
    let min_w = 300.0_f32.min((avail - 220.0).max(220.0));
    let max_w = (avail - 260.0).max(min_w);
    let auto_w = (avail * 0.50).clamp(380.0, 520.0).clamp(min_w, max_w);
    let default_w = saved.filter(|w| w.is_finite() && *w > 0.0).unwrap_or(auto_w).clamp(min_w, max_w);
    (default_w, min_w, max_w)
}

enum ItemsNavStop {
    CrossView(usize),
    CrossFilter(usize),
    CrossRow { row_indices: Vec<Option<usize>> },
    FnMode { fold_id: Vec<String>, count: usize },
    FnTile { slots: Vec<Option<usize>> },
    CustomKeySurface { fold_id: Vec<String>, count: usize },
    Row(usize),
    NoRecord { label: String, depth: usize, at: i64 },
    Heading(Vec<String>),
}

impl App {
    /// Identify redundant internal mode/memory-bookkeeping rows purely from definition metadata
    /// (`camera.live_mode` and `camera.text.memory_register_menu`).
    pub(crate) fn is_internal_mode_row(&self, s: &Setting, target: usize) -> bool {
        if s.expert {
            return true;
        }
        if s.row.len() != 1 {
            return false;
        }
        let live_row = self.schema.camera.live_mode.as_ref()
            .and_then(|lm| self.index_of_key(&lm.key))
            .and_then(|i| self.schema.settings[i].row.first())
            .map(String::as_str);
        let mem_reg_row = self.schema.camera.text.memory_register_menu.as_deref().filter(|t| !t.is_empty());
        (live_row.is_some_and(|r| s.row[0] == r) && (s.in_sets || !s.scalar))
            || (mem_reg_row.is_some_and(|r| s.row[0] == r) && !s.in_sets && target == 0)
    }

    /// A small count of edits in a pill, like the badges on the camera's menu tabs: the edit's orange.
    pub(crate) fn badge(ui: &mut egui::Ui, text: String, hover: &str) {
        let (fill, ink) = (tone::edit(ui.visuals()), tone::on_edit(ui.visuals()));
        let r = egui::Frame::new().fill(fill).corner_radius(8.0).inner_margin(egui::Margin::symmetric(6, 1))
            .show(ui, |ui| { ui.label(RichText::new(text).small().strong().color(ink)); }).response;
        r.on_hover_text(hover);
    }

    /// A small count of rows that differ in a pill, Compare's: the pale amber of a value that differs, so it is not
    /// taken for a count of edits.
    fn diff_badge(ui: &mut egui::Ui, text: String, hover: &str) {
        let (fill, ink) = (tone::differs_mark(ui.visuals()), tone::on_differs(ui.visuals()));
        let r = egui::Frame::new().fill(fill).corner_radius(8.0).inner_margin(egui::Margin::symmetric(6, 1))
            .show(ui, |ui| { ui.label(RichText::new(text).small().strong().color(ink)); }).response;
        r.on_hover_text(hover);
    }

    /// The camera's menus to pick one of (`menus`: two or more in the definition, the rows as on the camera), at the
    /// head of the Menu, Edit's and Compare's alike: the definition's words before them (`text.menus_label`, its hover
    /// `text.menus_hover`), then one button per menu in the definition's order, labelled from it, the menu shown
    /// pressed, each with its hover (`menu_hover`: the file's own mode says so). In Compare (`differences`) each says
    /// how many rows differ in it. A click shows that menu and changes nothing in the file (`set_menu`). Nothing
    /// without menus.
    fn menu_selector(&mut self, ui: &mut egui::Ui, differences: Option<Vec<usize>>) {
        let menus: Vec<(String, String, String)> = self.menus().iter().map(|m| (m.name.clone(), m.display_label().to_string(), self.menu_hover(&m.name))).collect();
        if menus.is_empty() {
            return;
        }
        let (label, hover) = (self.schema.camera.text.menus_label().to_string(), self.schema.camera.text.menus_hover().to_string());
        ui.label(RichText::new(label).strong()).on_hover_text(&hover);
        let now = self.menu_shown();
        let mut pick = None;
        ui.horizontal_wrapped(|ui| {
            for (i, (name, shown_label, tip)) in menus.iter().enumerate() {
                // named by its label, its pressed state told to screen readers (a selectable button)
                let r = ui.selectable_label(now.as_deref() == Some(name.as_str()), shown_label).on_hover_text(if tip.is_empty() { &hover } else { tip });
                if r.clicked() {
                    pick = Some(name.clone());
                }
                if let Some(&n) = differences.as_ref().and_then(|d| d.get(i)).filter(|n| **n > 0) {
                    Self::diff_badge(ui, n.to_string(), &format!("rows that differ in the {name} menu"));
                }
            }
        });
        if let Some(m) = pick {
            self.set_menu(&m);
            self.cmp_mem.diff_cursor = None;
            self.cmp_mem.cmp_head = None;
        }
        ui.add_space(4.0);
    }

    /// Reserve a fixed top strip for a pane's focus bar and paint a crisp 2 px accent rule when active,
    /// keeping column headings at a consistent y-offset with clear breathing room above the text.
    pub(crate) fn pane_focus_bar(ui: &mut egui::Ui, focused: bool) {
        let top = ui.cursor().top();
        let x_range = ui.max_rect().x_range();
        if focused {
            let bar = egui::Rect::from_x_y_ranges(x_range, top..=(top + PANE_FOCUS_BAR_H));
            ui.painter().rect_filled(bar, 1.0, ui.visuals().selection.stroke.color);
        }
        ui.add_space(PANE_FOCUS_BAR_H + PANE_FOCUS_GAP);
    }

    /// Apply muted selection visuals inside inactive panes while keeping widget IDs intact.
    pub(crate) fn with_muted_selection<R>(ui: &mut egui::Ui, focused: bool, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
        if focused {
            return body(ui);
        }
        let prev = ui.visuals().selection;
        let v = ui.visuals().clone();
        ui.visuals_mut().selection.bg_fill = tone::boxed(&v);
        ui.visuals_mut().selection.stroke = egui::Stroke::new(1.0_f32, v.text_color());
        let out = body(ui);
        ui.visuals_mut().selection = prev;
        out
    }

    /// Finder-column-style pane framing: reserves clear top space for the 2 px active rule and renders
    /// full accent selection when focused, or muted neutral grey selection when inactive.
    pub(crate) fn with_pane_focus<R>(ui: &mut egui::Ui, focused: bool, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
        Self::pane_focus_bar(ui, focused);
        Self::with_muted_selection(ui, focused, body)
    }

    /// One entry of the Menu (`BarEntry`), Edit's or Compare's: its colour mark (Main's in the strong text colour, none
    /// for All settings), its words `text`, chosen or not, its hover, and its badge (Compare's `diff`: the rows that
    /// differ; Edit's: the settings edited, `badge_hover`). True when clicked.
    fn bar_entry_ui(ui: &mut egui::Ui, e: &BarEntry, text: String, selected: bool, diff: bool, badge_hover: &str) -> bool {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(6.0, 20.0), egui::Sense::hover());
            let mark = match (&e.key, e.color) {
                (BarKey::All, _) => None,
                (_, Some(c)) => Some(c),
                (_, None) => Some(ui.visuals().strong_text_color()),
            };
            if let Some(c) = mark {
                ui.painter().rect_filled(rect, 2.0, c);
            }
            let r = ui.selectable_label(selected, RichText::new(text));
            let r = match &e.hover { Some(h) => r.on_hover_text(h), None => r };
            if e.badge > 0 {
                if diff { Self::diff_badge(ui, e.badge.to_string(), badge_hover) } else { Self::badge(ui, e.badge.to_string(), badge_hover) }
            }
            r.clicked()
        }).inner
    }

    /// Whether Edit shows the page of the Menu's entry `key`.
    fn shows_entry(&self, key: &BarKey) -> bool {
        match key {
            BarKey::All => self.view == View::All,
            BarKey::Main => self.view == View::Main,
            BarKey::MyMenu => self.view == View::MyMenu,
            BarKey::Tab(t) => self.view == View::Tab(t.clone()),
        }
    }

    /// Edit's Menu: the camera's menus to pick one of (`menu_selector`), then the entries of the menu shown
    /// (`edit_entries`: All settings, Main, My Menu, the tabs with how many settings each lists, Other and what the menus
    /// do not hold, each with its edits), then the pages beside them (the search's results, the memories, the exposure
    /// page, All edits, and Expert mode's).
    fn cached_edit_entries(&self) -> Vec<BarEntry> {
        let menu = self.menu_shown();
        let key: crate::EditEntriesKey = (
            self.schema_gen,
            self.schema.settings.len(),
            self.doc.as_ref().map(|d| (d.opened, d.rev)),
            self.target,
            menu.clone(),
            self.search.clone(),
            self.only_changed,
            (
                self.expert_mode_copies(),
                self.expert_hidden_settings(),
                self.camera_layout(),
                self.prefs.show_no_record,
                self.expert_unlock_edits(),
            ),
            self.rows_files_key(&self.search),
        );
        if let Some((ref c_key, ref entries)) = *self.caches.edit_entries_cache.borrow() {
            if *c_key == key {
                return entries.clone();
            }
        }
        let entries = self.edit_entries(self.target, menu.as_deref(), &self.search, self.only_changed);
        *self.caches.edit_entries_cache.borrow_mut() = Some((key, entries.clone()));
        entries
    }

    fn cached_search_hits_len(&self) -> usize {
        let key: crate::SearchHitsLenKey = (
            self.schema_gen,
            self.schema.settings.len(),
            self.doc.as_ref().map(|d| (d.opened, d.rev)),
            self.target,
            self.menu_shown(),
            self.search.clone(),
            self.search_scope_tab().map(str::to_string),
            (
                self.expert_mode_copies(),
                self.expert_hidden_settings(),
                self.camera_layout(),
            ),
            self.rows_files_key(&self.search),
        );
        if let Some((ref c_key, n)) = *self.caches.search_hits_len_cache.borrow() {
            if *c_key == key {
                return n;
            }
        }
        let n = self.search_hits().len();
        *self.caches.search_hits_len_cache.borrow_mut() = Some((key, n));
        n
    }

    fn cached_compare_sidebar(&self, cols: &[Col], any_mode: bool, bar_menu: Option<&str>) -> (Option<Vec<usize>>, Vec<BarEntry>) {
        let key: crate::CompareSidebarKey = (
            self.schema_gen,
            self.schema.settings.len(),
            self.doc.as_ref().map(|d| (d.opened, d.rev)),
            self.compare.as_ref().map(|d| (d.opened, d.rev)),
            self.base.as_ref().map(|(_, c)| self.cached_base_signature(c)),
            cols.to_vec(),
            bar_menu.map(str::to_string),
            self.search.clone(),
            (
                self.expert_mode_copies(),
                self.expert_hidden_settings(),
                self.camera_layout(),
                self.prefs.show_no_record,
            ),
            self.rows_files_key(&self.search),
        );
        if let Some((ref c_key, ref diffs, ref entries)) = *self.caches.compare_sidebar_cache.borrow() {
            if *c_key == key {
                return (diffs.clone(), entries.clone());
            }
        }
        // a row's standing worked out once per state change, whichever entries and menus list it
        let seen: std::cell::RefCell<std::collections::HashMap<String, bool>> = Default::default();
        let differs = |s: &Setting| {
            if let Some(&d) = seen.borrow().get(&s.key) {
                return d;
            }
            let d = self.row_differs(cols, s);
            seen.borrow_mut().insert(s.key.clone(), d);
            d
        };
        let differences = (!any_mode && cols.len() >= 2 && !self.menus().is_empty())
            .then(|| self.menu_differences(&self.search, &differs));
        let entries = self.compare_bar(bar_menu, &self.search, &differs);
        *self.caches.compare_sidebar_cache.borrow_mut() = Some((key, differences.clone(), entries.clone()));
        (differences, entries)
    }

    pub(crate) fn cached_rec_media_iq(&self) -> Option<Setting> {
        let sig = (self.schema_gen, self.schema.settings.len(), self.target, self.expert_hidden_settings());
        let is_rec_media_iq = |o: &Setting| {
            o.placed()
                && o.tab == "Shooting"
                && (self.expert_hidden_settings() || !Self::expert_only(o))
                && (self.target == 0 || o.in_sets)
                && o.values.iter().any(|(_, l)| l == "Sort Recording")
        };
        if let Some((c_sig, opt_idx)) = *self.caches.rec_media_iq_cache.borrow() {
            if c_sig == sig {
                let idx = opt_idx?;
                if let Some(s) = self.schema.settings.get(idx).filter(|s| is_rec_media_iq(s)) {
                    return Some(s.clone());
                }
            }
        }
        let found = self.schema.settings.iter().position(is_rec_media_iq);
        *self.caches.rec_media_iq_cache.borrow_mut() = Some((sig, found));
        found.map(|i| self.schema.settings[i].clone())
    }

    pub(crate) fn side_bar(&mut self, ui: &mut egui::Ui) {
        // the entry the search's "This tab" scopes to: kept while a tab's page is shown, and the search page keeps
        // the one shown before it (the search overlays that tab); any other page clears it, so the scope falls back
        // to every tab with no tab context (`search_scope_tab`)
        match &self.view {
            View::Tab(t) => {
                if self.prefs.search_tab.as_deref() != Some(t.as_str()) {
                    self.prefs.search_tab = Some(t.clone());
                }
            }
            View::Search => {}
            _ => self.prefs.search_tab = None,
        }
        let has_doc = self.doc.is_some();
        if has_doc || self.ftp.ftp_doc.is_some() {
            let side_rect = ui.max_rect();
            if !self.modal_open()
                && !ui.ctx().memory(|m| m.any_popup_open())
                && ui.input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|p| side_rect.contains(p)))
            {
                self.focus = Focus::Tabs;
                self.item_strip = None;
                self.items_has_grid_row.set(false);
            }
            Self::pane_focus_bar(ui, self.focus == Focus::Tabs);
        }
        let focused = self.focus == Focus::Tabs;
        egui::ScrollArea::vertical()
            .id_salt("tabs_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.doc.is_some() {
                    // the camera's menus head the Menu, as on the page
                    self.menu_selector(ui, None);
                    let entries = self.cached_edit_entries();
                    let my_menu = self.schema.camera.text.my_menu_name().to_string();
                    let mut go = None;
                    Self::with_muted_selection(ui, focused, |ui| {
                        ui.heading("Menu");
                        ui.add_space(4.0);
                        for e in &entries {
                            let selected = self.shows_entry(&e.key);
                            // All settings and tabs say how many settings they list; Main says nothing, My Menu's words say it
                            let text = match (&e.key, e.count) {
                                (BarKey::All | BarKey::Tab(_), Some(n)) => format!("{}  ({n})", e.label),
                                _ => e.label.clone(),
                            };
                            let hover = match &e.key {
                                BarKey::MyMenu => format!("places and settings edited in {my_menu}"),
                                BarKey::All => "edited settings across all tabs".to_string(),
                                _ => "settings edited in this tab".to_string(),
                            };
                            if Self::bar_entry_ui(ui, e, text, selected, false, &hover) {
                                go = Some(e.key.clone());
                            }
                        }
                    });
                    match go {
                        Some(BarKey::All) => {
                            self.nav_record_before_change();
                            self.sub_view = None;
                            self.item_strip = None;
                            self.items_has_grid_row.set(false);
                            self.view = View::All;
                            self.focus = Focus::Items;
                        }
                        Some(BarKey::Main) => {
                            self.nav_record_before_change();
                            self.sub_view = None;
                            self.item_strip = None;
                            self.items_has_grid_row.set(false);
                            self.view = View::Main;
                            self.focus = Focus::Tabs;
                        }
                        Some(BarKey::MyMenu) => {
                            self.nav_record_before_change();
                            self.sub_view = None;
                            self.item_strip = None;
                            self.items_has_grid_row.set(false);
                            self.view = View::MyMenu;
                            self.focus = Focus::Tabs;
                        }
                        Some(BarKey::Tab(t)) => {
                            self.nav_record_before_change();
                            self.sub_view = None;
                            self.item_strip = None;
                            self.items_has_grid_row.set(false);
                            self.view = View::Tab(t);
                            self.focus = Focus::Groups;
                        }
                        None => {}
                    }
                    ui.separator();
                    if !self.search.trim().is_empty() {
                        let n = self.cached_search_hits_len();
                        if ui.selectable_label(self.view == View::Search, format!("🔍 Search results ({n})")).clicked() {
                            self.item_strip = None;
                            self.items_has_grid_row.set(false);
                            self.view = View::Search;
                            self.focus = Focus::Tabs;
                        }
                    }
                    let mem_hover = if !self.schema.camera.dial().is_empty() {
                        "The memories on the mode dial beside the live settings: recall one into the live settings, or register the live settings into one"
                    } else {
                        "The camera's stored memory presets beside the live settings: load one into the live settings, or save the live settings into one"
                    };
                    if self.has_memories() && ui.selectable_label(self.view == View::Memories, self.memories_title()).on_hover_text(mem_hover).clicked() {
                        self.item_strip = None;
                        self.items_has_grid_row.set(false);
                        self.view = View::Memories;
                        self.focus = Focus::Tabs;
                    }
                    // the lines All edits lists, setting by setting (`edit_lines`)
                    let n_changes = self.doc.as_ref().map_or(0, |d| self.doc_edit_lines(d).len());
                    if ui.selectable_label(self.view == View::Changes, format!("All edits ({n_changes})")).clicked() {
                        self.item_strip = None;
                        self.items_has_grid_row.set(false);
                        self.view = View::Changes;
                        self.focus = Focus::Tabs;
                    }
                    if self.expert_record_pages() {
                        if ui.selectable_label(self.view == View::Unmapped, "Unmapped records").clicked() {
                            self.item_strip = None;
                            self.items_has_grid_row.set(false);
                            self.view = View::Unmapped;
                            self.focus = Focus::Tabs;
                        }
                        if ui.selectable_label(self.view == View::Records, "Record map").on_hover_text("Every record of the set in file order, mapped or not, so an unmapped record can be read next to its neighbours").clicked() {
                            self.item_strip = None;
                            self.items_has_grid_row.set(false);
                            self.view = View::Records;
                            self.focus = Focus::Tabs;
                        }
                    }
                }
                if self.doc.is_some() || self.ftp.ftp_doc.is_some() {
                    if self.doc.is_some() {
                        ui.separator();
                    } else {
                        ui.heading("Menu");
                        ui.add_space(4.0);
                    }
                    let edits = self.ftp.ftp_doc.as_ref().map_or(0, |f| f.changed_count());
                    let lbl = if edits > 0 {
                        format!("📡 FTP Settings ({edits})")
                    } else {
                        "📡 FTP Settings".to_string()
                    };
                    if ui.selectable_label(self.view == View::Ftp, lbl)
                        .on_hover_text("Open or edit encrypted Sony FTP transfer settings (FTPSET.DAT)")
                        .clicked()
                    {
                        self.item_strip = None;
                        self.items_has_grid_row.set(false);
                        self.view = View::Ftp;
                        self.focus = if self.doc.is_some() { Focus::Tabs } else { Focus::Items };
                    }
                }
                if self.doc.is_some() && self.expert_tech_details() {
                    ui.separator();
                    ui.label(RichText::new(format!("{} known settings", self.schema.settings.len())).small().color(tone::weak(ui.visuals())))
                        .on_hover_text("The settings the editor can name for this camera. Where they come from: ⚙ Settings > Camera support & web page");
                }
            });
    }

    /// Compare's Menu, the same as Edit's: the camera's menus to pick one of, each with how many rows differ in it, then
    /// "All settings" and Edit's entries in the menu shown (`compare_bar`), each with how many rows it lists and how many
    /// of them differ between the columns. A click shows that entry's rows (`compare_entry`); an entry the menu no longer
    /// lists gives way to All settings.
    pub(crate) fn compare_side_bar(&mut self, ui: &mut egui::Ui) {
        let cols = self.cols.clone();
        let any_mode = Self::any_mode_col(&cols);
        let bar_menu = (!any_mode).then(|| self.compare_menu()).flatten();
        let (differences, entries) = self.cached_compare_sidebar(&cols, any_mode, bar_menu.as_deref());
        let side_rect = ui.max_rect();
        if !self.modal_open()
            && !ui.ctx().memory(|m| m.any_popup_open())
            && ui.input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|p| side_rect.contains(p)))
        {
            self.focus = Focus::Tabs;
        }
        Self::pane_focus_bar(ui, self.focus == Focus::Tabs);
        egui::ScrollArea::vertical()
            .id_salt("compare_tabs_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if !any_mode {
                    self.menu_selector(ui, differences);
                }
                if !entries.iter().any(|e| e.key == self.compare_key()) {
                    self.cmp_mem.compare_entry = BarKey::All;
                }
                let mut go = None;
                Self::with_muted_selection(ui, self.focus == Focus::Tabs, |ui| {
                    ui.heading("Menu");
                    ui.add_space(4.0);
                    for e in &entries {
                        let selected = e.key == self.compare_key();
                        let text = format!("{}  ({})", e.label, e.count.unwrap_or_default());
                        if Self::bar_entry_ui(ui, e, text, selected, true, "rows that differ between the columns") {
                            go = Some(e.key.clone());
                        }
                    }
                });
                if let Some(k) = go {
                    self.cmp_mem.compare_entry = k;
                    self.cmp_mem.diff_cursor = None;
                    self.cmp_mem.cmp_head = None;
                    self.focus = Focus::Tabs;
                }
            });
    }

    /// Up and Down while the arrow keys move in the Menu (`Focus::Tabs`, Left from the groups in Edit, a click on an
    /// entry in Compare): the previous or next of the Menu's own entries (`bar_keys`: Main, My Menu, the tabs, Other and
    /// what the menus do not hold; in Compare All settings first), the keys taken so the columns' keys do not move too.
    /// Only plain arrows: Alt with them steps through Compare's differences.
    pub(crate) fn bar_nav(&mut self, ctx: &egui::Context) {
        let no_doc = match self.mode {
            Mode::Edit => self.doc.is_none(),
            Mode::Compare => self.primary_doc().is_none(),
        };
        let single_content_edit = self.mode == Mode::Edit && !matches!(self.view, View::Tab(_) | View::All);
        if no_doc
            || self.modal_open()
            || (self.focus != Focus::Tabs && !single_content_edit)
            || typing(ctx)
            || ctx.memory(|m| m.any_popup_open())
            || ctx.is_context_menu_open()
            || (self.mode == Mode::Compare && self.cmp_mem.compare_records)
        {
            return;
        }
        let arrow = |k: egui::Key| move |e: &egui::Event| matches!(e, egui::Event::Key { key, pressed: true, modifiers, .. } if *key == k && modifiers.is_none());
        let (up, down) = ctx.input_mut(|i| {
            let (up, down) = (i.events.iter().any(arrow(egui::Key::ArrowUp)), i.events.iter().any(arrow(egui::Key::ArrowDown)));
            i.events.retain(|e| !arrow(egui::Key::ArrowUp)(e) && !arrow(egui::Key::ArrowDown)(e));
            (up, down)
        });
        let step = if down { 1 } else if up { -1 } else { return };
        let menu = self.menu_shown();
        let (keys, now) = match self.mode {
            Mode::Edit => {
                let now = match &self.view {
                    View::All => Some(BarKey::All),
                    View::Main => Some(BarKey::Main),
                    View::MyMenu => Some(BarKey::MyMenu),
                    View::Tab(t) => Some(BarKey::Tab(t.clone())),
                    _ => None,
                };
                (self.bar_keys(false, self.target, menu.as_deref(), &self.search, self.only_changed), now)
            }
            Mode::Compare => {
                let cmp_menu = (!Self::any_mode_col(&self.cols)).then_some(menu).flatten();
                (self.bar_keys(true, 0, cmp_menu.as_deref(), &self.search, false), Some(self.compare_key()))
            }
        };
        // a page the bar does not list (Only edited, a search): the keys start from its first entry
        let pos = now.as_ref().and_then(|n| keys.iter().position(|k| k == n));
        self.focus = Focus::Tabs;
        self.keep_focus(ctx);
        let next = match pos { Some(p) => step_in(keys.len(), p, step), None => (!keys.is_empty()).then_some(0) };
        let Some(key) = next.map(|i| keys[i].clone()) else { return };
        match self.mode {
            Mode::Edit => {
                let view = match key {
                    BarKey::All => View::All,
                    BarKey::Main => View::Main,
                    BarKey::MyMenu => View::MyMenu,
                    BarKey::Tab(t) => View::Tab(t),
                };
                self.nav_record_before_change();
                self.sub_view = None;
                // the row chosen stays chosen, as after a click on the entry
                let (item, key) = (self.item.clone(), self.item_key.clone());
                self.select(Some(view), None, item.as_deref().zip(key.as_deref()));
            }
            Mode::Compare => {
                self.cmp_mem.compare_entry = key;
                self.cmp_mem.diff_cursor = None;
                self.cmp_mem.cmp_head = None;
            }
        }
    }

    pub(crate) fn changed(&self, s: &Setting) -> bool {
        self.doc.as_ref().is_some_and(|d| Self::setting_changed_in(d, self.target, s))
    }

    /// Value of a row as the camera would show it (text settings show their text).
    pub(crate) fn row_value(&self, s: &Setting) -> String {
        self.row_value_in(self.target, s)
    }

    /// Value of a row in the set `target` (`row_value`), as the My Menu page shows the live settings whatever set is
    /// being edited.
    pub(crate) fn row_value_in(&self, target: usize, s: &Setting) -> String {
        let Some(doc) = &self.doc else { return String::new() };
        if s.text.is_some() {
            return doc.edited.sections.get(target).and_then(|sec| sec.get(s.id)).and_then(|r| r.text()).unwrap_or_default();
        }
        if !s.scalar && s.index.is_none() {
            let desc = Self::describe_in_set(&doc.edited, target, s);
            let raw = doc.edited.sections.get(target).and_then(|sec| sec.get(s.id)).map(|r| r.display_value());
            return match raw.filter(|raw| self.show_raw && s.text.is_none() && desc != *raw) {
                Some(raw) => format!("{desc}  [{raw}]"),
                None => desc,
            };
        }
        let v = doc.value(target, s.slot());
        let desc = Self::describe(s, v);
        match v.filter(|raw| self.show_raw && s.text.is_none() && desc != raw.to_string()) {
            Some(raw) => format!("{desc}  [{raw}]"),
            None => desc,
        }
    }

    /// Humanize internal remembered-orientation phrasing for flattened display contexts.
    pub(crate) fn humanize_flat_name(name: &str) -> String {
        if let Some(rest) = name.strip_prefix("Focus Area remembered (") {
            let mut chs = rest.chars();
            if let Some(first) = chs.next() {
                return format!("Focus Area ({}{}", first.to_uppercase(), chs.as_str());
            }
        }
        if let Some(rest) = name.strip_prefix("Custom area remembered (") {
            let mut chs = rest.chars();
            if let Some(first) = chs.next() {
                return format!("Registered AF Area ({}{}", first.to_uppercase(), chs.as_str());
            }
        }
        name.to_string()
    }

    /// Context-complete, humanized setting name for flattened lists (without record ID).
    pub(crate) fn flat_setting_name(group: &str, s: &Setting) -> String {
        let mut base = Self::humanize_flat_name(&s.name);
        if s.row.len() >= 2 && s.under_option.is_none() {
            if s.row[0] == "Interval Shoot Func." {
                if let Some(rest) = base.strip_prefix("Interval Rec ") {
                    base = rest.to_string();
                }
            } else if s.row[0] == "BULB Timer Settings" && !base.eq_ignore_ascii_case("BULB Timer") {
                if let Some(rest) = base.strip_prefix("BULB ").or_else(|| base.strip_prefix("Bulb ")) {
                    base = rest.to_string();
                }
            }
            let base_low = base.to_ascii_lowercase();
            let start_idx = s
                .row
                .iter()
                .rposition(|seg| crate::menu_rows::drawn(seg).eq_ignore_ascii_case(group))
                .map_or(0, |i| i + 1);
            let tokenize = |text: &str| -> Vec<String> {
                text.to_ascii_lowercase()
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .filter(|w| !w.is_empty() && !matches!(*w, "settings" | "setting" | "set" | "setup"))
                    .map(str::to_string)
                    .collect()
            };
            let base_words = tokenize(&base);
            let group_words = tokenize(group);
            let mut prefixes = Vec::new();
            for idx in start_idx..s.row.len().saturating_sub(1) {
                let raw_seg = crate::menu_rows::drawn(&s.row[idx]);
                let raw_low = raw_seg.to_ascii_lowercase();
                if raw_seg.is_empty() || raw_seg.eq_ignore_ascii_case(group) || base_low.contains(&raw_low) {
                    continue;
                }
                if s.row_words(idx).is_none() && (raw_low.ends_with(" settings") || raw_low.ends_with(" setting")) {
                    let seg_words = tokenize(raw_seg);
                    let word_in = |w: &str, pool: &[String]| -> bool {
                        pool.iter().any(|p| p == w || (w.len() >= 3 && p.starts_with(w)))
                    };
                    if seg_words.len() >= 2
                        && seg_words.iter().all(|w| word_in(w, &base_words))
                        && seg_words.iter().any(|w| word_in(w, &group_words))
                    {
                        continue;
                    }
                }
                let seg = crate::menu_rows::with_words(&s.row[idx], s.row_words(idx));
                if !prefixes.contains(&seg) {
                    prefixes.push(seg);
                }
            }
            if !prefixes.is_empty() {
                base = format!("{} › {base}", prefixes.join(" › "));
            }
        }
        base
    }

    /// Context-complete, humanized title for flattened lists (`Edit › All settings` and `Compare`),
    /// badged with record ID when `shows_record_ids()` is enabled.
    pub(crate) fn flat_setting_title(&self, group: &str, s: &Setting) -> String {
        let base = Self::flat_setting_name(group, s);
        if self.shows_record_ids() {
            format!("{base}  {}", s.record_id_hex())
        } else {
            base
        }
    }

    /// All fold IDs belonging to heading `fold_id` (itself plus any sibling headings coalesced into its `fn_menu_grid`).
    pub(crate) fn heading_fold_ids(&self, lines: &[Line], rows: &[Vec<Setting>], fold_id: &[String]) -> Vec<Vec<String>> {
        let mut ids = vec![fold_id.to_vec()];
        if let Some((li, _)) = lines.iter().enumerate().find(|(_, l)| {
            matches!(l, Line::Heading { path, at, .. } if menu_rows::fold_id(path, at) == fold_id)
        }) {
            if let Some((_, grid)) = crate::pages::customize::fn_menu_grid(lines, rows, li) {
                ids.extend(grid.extra_fold_ids);
            }
        }
        ids
    }

    /// Setting name, optionally badged with its record ID (e.g. "0x01d8" or "0x05db[0]") when show_record_ids is on.
    pub(crate) fn setting_title(&self, s: &Setting) -> String {
        if self.shows_record_ids() {
            format!("{}  {}", s.name, s.record_id_hex())
        } else {
            s.name.clone()
        }
    }

    /// When `White Balance` stands on `C.Temp./Filter`, format the active Kelvin temperature and filter offsets for inline menus.
    pub(crate) fn wb_ctemp_inline_summary(&self, target: usize, s: &Setting) -> Option<String> {
        if s.row.as_slice() != ["White Balance"] || s.under_option.is_some() {
            return None;
        }
        let doc = self.doc.as_ref()?;
        let cur = doc.value(target, s.slot())?;
        let lbl = s.label_for(cur)?;
        if lbl != "C.Temp./Filter" && lbl != "Color Temp Color Filter" {
            return None;
        }
        let subs = self.beside_in(target, s.shown_in.as_deref(), s);
        let mut parts = Vec::new();
        if let Some((k_sub, _)) = subs.iter().find(|(x, opt)| opt == "C.Temp./Filter" && crate::pages::detail::is_wb_kelvin_sub(x)) {
            let kv = doc.value(target, k_sub.slot());
            let kl = Self::describe(k_sub, kv);
            if !kl.is_empty() && kl != "-" && kl != "—" {
                parts.push(kl);
            }
        }
        let mut offs = Vec::new();
        if let Some((ab_sub, _)) = subs.iter().find(|(x, opt)| opt == "C.Temp./Filter" && crate::pages::detail::wb_fine_tune_axis(&x.name) == Some("A-B")) {
            let av = doc.value(target, ab_sub.slot()).unwrap_or(0);
            if av != 0 {
                let hi = ab_sub.range.map_or(7000, |(_, h)| if h == 14000 { 7000 } else { h });
                offs.push(crate::pages::detail::format_wb_offset(av, 'B', 'A', hi));
            }
        }
        if let Some((gm_sub, _)) = subs.iter().find(|(x, opt)| opt == "C.Temp./Filter" && crate::pages::detail::wb_fine_tune_axis(&x.name) == Some("G-M")) {
            let gv = doc.value(target, gm_sub.slot()).unwrap_or(0);
            if gv != 0 {
                let hi = gm_sub.range.map_or(7000, |(_, h)| if h == 14000 { 7000 } else { h });
                offs.push(crate::pages::detail::format_wb_offset(gv, 'M', 'G', hi));
            }
        }
        if !offs.is_empty() {
            parts.push(offs.join(", "));
        }
        (!parts.is_empty()).then(|| parts.join(" · "))
    }

    /// What names a screen's row for folding (its master's labels and places, `menu_rows::fold_id`), and its
    /// also-kept section (that id and the section's words). The section is the one inversion of `folded`: it is
    /// OPEN while `folded` holds its key, so it is folded by default.
    pub(crate) fn screen_id(s: &Setting) -> Vec<String> {
        let labels: Vec<String> = s.row_mode.iter().chain(s.row.iter()).cloned().collect();
        menu_rows::fold_id(&labels, &s.row_at)
    }

    pub(crate) fn also_id(s: &Setting) -> Vec<String> {
        let mut id = Self::screen_id(s);
        id.push(menu_rows::ALSO_KEPT.to_string());
        id
    }

    /// What the items column draws: the group's lines a fold leaves shown, and under each screen's line its rail
    /// entries' labels with their panes' rows (`menu_rows::screen_panes`), then its also-kept section's head
    /// (`menu_rows::also_kept`) and, while it is open, its rows too.
    fn screen_items(&self, lines: &[Line], hidden: &[bool], rows: &[Vec<Setting>], tab: &str, group: &str) -> Vec<Item> {
        let mut out = Vec::new();
        let clean = !self.prefs.flat_list;
        let show_hidden = self.expert_hidden_settings();
        let is_contrast_dup = |s: &Setting| -> bool {
            let low = s.name.to_ascii_lowercase();
            low.contains("contrast-detect") || low.contains("contrast detect")
        };
        let af_reg_rows = if clean { self.collect_orientation_rows("AF Area Registration", self.target, false) } else { Vec::new() };
        let af_reg_keys: std::collections::HashSet<&str> = af_reg_rows.iter()
            .flat_map(|(_, cols)| cols.iter().flatten().map(|x| x.key.as_str()))
            .collect();
        let mut skip_af_reg_depth: Option<usize> = None;

        for (li, l) in lines.iter().enumerate() {
            if hidden[li] {
                continue;
            }
            if let Some(d) = skip_af_reg_depth {
                match l {
                    Line::Row { index, depth } if *depth > d => {
                        if af_reg_keys.contains(rows[*index][0].key.as_str()) {
                            continue;
                        }
                    }
                    Line::Row { depth, .. } | Line::Heading { depth, .. } | Line::Screen { depth, .. } | Line::NoRecord { depth, .. }
                        if *depth <= d => skip_af_reg_depth = None,
                    Line::More | Line::Mode(_) => skip_af_reg_depth = None,
                    _ => {}
                }
            }
            out.push(Item::Line(li));
            if let Line::Row { index, depth } = l {
                if clean
                    && !af_reg_rows.is_empty()
                    && rows[*index][0].row.first().map(String::as_str) == Some("AF Area Registration")
                    && menu_rows::own_row_fold_id(lines, rows, li)
                        .is_some_and(|fid| !self.folded.contains(&Self::fold_key(tab, group, &fid)))
                {
                    out.push(Item::Orientations("AF Area Registration".to_string(), depth + 1, *index));
                    skip_af_reg_depth = Some(*depth);
                }
                continue;
            }
            let Line::Screen { index, depth } = l else { continue };
            let s = &rows[*index][0];
            let screen_open = self.folded.contains(&Self::fold_key(tab, group, &Self::screen_id(s)));
            if !screen_open {
                continue;
            }
            let orient_rows = if clean {
                self.collect_orientation_rows("Focus Area", self.target, false)
            } else {
                Vec::new()
            };
            let orient_keys: std::collections::HashSet<&str> = orient_rows.iter()
                .flat_map(|(_, cols)| cols.iter().flatten().map(|x| x.key.as_str()))
                .collect();
            if !orient_rows.is_empty() {
                out.push(Item::Orientations("Focus Area".to_string(), depth + 1, *index));
            }
            let keep_screen_row = |i: usize| -> bool {
                if !clean {
                    return true;
                }
                let x = &rows[i][0];
                !orient_keys.contains(x.key.as_str()) && (show_hidden || (!x.expert && !is_contrast_dup(x)))
            };
            for pane in menu_rows::screen_panes(s, rows) {
                let kept: Vec<usize> = pane.rows.into_iter().filter(|&i| keep_screen_row(i)).collect();
                if kept.is_empty() {
                    continue;
                }
                out.push(Item::Pane(pane.label, depth + 1));
                out.extend(kept.into_iter().map(|i| Item::Member(i, depth + 1)));
            }
            let also: Vec<usize> = menu_rows::also_kept(s, rows).into_iter().filter(|&i| keep_screen_row(i)).collect();
            if !also.is_empty() {
                let id = Self::also_id(s);
                let open = self.folded.contains(&Self::fold_key(tab, group, &id));
                out.push(Item::Also(also.len(), depth + 1, id));
                if open {
                    if clean && self.target > 0 {
                        let bucket_of = |x: &Setting| -> usize {
                            let low = x.name.to_ascii_lowercase();
                            if low.contains("af area reg") {
                                3
                            } else if low.contains("custom 1") || low.contains("custom 2") || low.contains("custom 3") || low.contains("frame size") {
                                0
                            } else if low.contains("vertical") {
                                2
                            } else {
                                1
                            }
                        };
                        let titles = [
                            "Custom 1–3 AF box sizes",
                            "AF frame positions — Horizontal",
                            "AF frame positions — Vertical",
                            "Registered AF area positions",
                        ];
                        for (bi, title) in titles.iter().enumerate() {
                            let group_rows: Vec<usize> = also.iter().copied().filter(|&i| bucket_of(&rows[i][0]) == bi).collect();
                            if !group_rows.is_empty() {
                                out.push(Item::Pane((*title).to_string(), depth + 1));
                                out.extend(group_rows.into_iter().map(|i| Item::Member(i, depth + 2)));
                            }
                        }
                    } else {
                        out.extend(also.into_iter().map(|i| Item::Member(i, depth + 1)));
                    }
                }
            }
        }
        out
    }

    fn layout_switch_ltr(&self, ui: &mut egui::Ui, set_flat: &mut Option<bool>) {
        let flat = self.prefs.flat_list;
        if ui.selectable_label(!flat, "As on the camera")
            .on_hover_text("The rows in the camera's order, each submenu's rows indented under it, as the camera's menu lists them")
            .clicked()
        {
            *set_flat = Some(false);
        }
        if ui.selectable_label(flat, "Flat list")
            .on_hover_text("Every setting of the group in one list")
            .clicked()
        {
            *set_flat = Some(true);
        }
    }

    fn layout_switch_rtl(&self, ui: &mut egui::Ui, set_flat: &mut Option<bool>) {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let flat = self.prefs.flat_list;
            if ui.selectable_label(flat, "Flat list")
                .on_hover_text("Every setting of the group in one list")
                .clicked()
            {
                *set_flat = Some(true);
            }
            if ui.selectable_label(!flat, "As on the camera")
                .on_hover_text("The rows in the camera's order, each submenu's rows indented under it, as the camera's menu lists them")
                .clicked()
            {
                *set_flat = Some(false);
            }
        });
    }

    /// Place the layout switch right-aligned when enough horizontal space remains, falling back to a wrapped row
    /// underneath when the container is narrow or the header title/controls use the width.
    fn layout_switch_in_header(&self, ui: &mut egui::Ui, set_flat: &mut Option<bool>) -> bool {
        if !self.places() {
            return true;
        }
        if ui.available_width() >= 220.0 {
            self.layout_switch_rtl(ui, set_flat);
            true
        } else {
            false
        }
    }

    /// Left group rail (`groups` panel) for `menu_view`.
    fn menu_group_rail_ui(
        &self,
        ui: &mut egui::Ui,
        tab: &str,
        groups: &[(String, bool, Vec<Vec<Setting>>)],
        pick_group: &mut Option<String>,
        focus_groups: &mut bool,
    ) {
        let group_focused = self.focus == Focus::Groups;
        egui::SidePanel::left("groups").resizable(true).default_width(220.0).show_inside(ui, |ui| {
            let rail_rect = ui.max_rect();
            if !self.modal_open()
                && !ui.ctx().memory(|m| m.any_popup_open())
                && ui.input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|p| rail_rect.contains(p)))
            {
                *focus_groups = true;
            }
            Self::with_pane_focus(ui, group_focused, |ui| {
                ui.label(RichText::new(tab).strong().color(tab_ink(ui.visuals(), &self.schema.camera, tab)));
                ui.separator();
                egui::ScrollArea::vertical().id_salt("groups_scroll").auto_shrink([false, false]).show(ui, |ui| {
                    for (name, family, rows) in groups {
                        let all: Vec<&Setting> = if *family { rows[0].iter().collect() } else { rows.iter().flatten().collect() };
                        let n = if *family {
                            rows[0].len()
                        } else if self.camera_layout() && !rows.iter().all(|r| !r[0].placed()) {
                            rows.iter().filter(|r| r[0].placed()).count()
                        } else {
                            rows.len()
                        };
                        let edited = if *family { all.iter().filter(|s| self.changed(s)).count() } else { rows.iter().filter(|r| r.iter().any(|s| self.changed(s))).count() };
                        let selected = Some(name) == self.group.as_ref();
                        // a group that is only the page an option opens, under the group of its owner's row, as Right
                        // opens it on the camera; a group of the camera's own that holds such a page (Color/Tone's
                        // Picture Profile row, Zebra Level's Custom boxes) is the camera's group, not a page
                        let page = !*family && self.camera_layout() && all.iter().any(|s| s.on_page())
                            && !all.iter().any(|s| s.placed() && !s.on_page());
                        let text = RichText::new(if page { format!("› {name}  ({n})") } else { format!("{name}  ({n})") });
                        ui.horizontal(|ui| {
                            if page {
                                ui.add_space(12.0);
                            }
                            let resp = ui.selectable_label(selected, text);
                            let resp = if page { resp.on_hover_text("A page of settings an option opens on the camera (Right on it)") } else { resp };
                            if resp.clicked() {
                                *pick_group = Some(name.clone());
                            }
                            if edited > 0 {
                                Self::badge(ui, edited.to_string(), "settings edited in this group");
                            }
                        });
                    }
                });
            });
        });
    }

}

mod items;
mod columns;

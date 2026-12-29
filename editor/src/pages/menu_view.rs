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

/// Layout spec for rendering a multi-part `CustomEntry` as one Master–Detail summary row inside the middle `Items` grid.
#[derive(Clone, Copy)]
pub(crate) struct SummaryRowSpec {
    pub(crate) col1_min_w: f32,
    pub(crate) col1_cap: f32,
    pub(crate) row_h: f32,
    pub(crate) edited: bool,
}

/// Shared rendering state passed to custom camera-layout menu panel builders and cell helpers.
pub(crate) struct MenuPanelCtx<'a> {
    pub(crate) tab: &'a str,
    pub(crate) gname: &'a str,
    pub(crate) active_rows: &'a [Vec<Setting>],
    pub(crate) current: Option<usize>,
    pub(crate) active_line: Option<usize>,
    pub(crate) moved: bool,
    pub(crate) editable: bool,
    pub(crate) foreign: bool,
    pub(crate) actions: &'a mut Vec<Action>,
    pub(crate) fold: &'a mut Option<Vec<String>>,
    pub(crate) pick_item: &'a mut Option<(String, String)>,
    pub(crate) pick_line: &'a mut Option<usize>,
    pub(crate) pick_norec: &'a mut Option<(String, usize, i64)>,
    pub(crate) pick_head: &'a mut Option<Vec<String>>,
    pub(crate) summary_row: Option<SummaryRowSpec>,
}

pub(super) struct HeadingDetailCtx<'a> {
    pub(super) tab: &'a str,
    pub(super) gname: &'a str,
    pub(super) label: &'a str,
    pub(super) active_rows: &'a [Vec<Setting>],
    pub(super) lines: &'a [Line],
    pub(super) def_names: &'a [String],
    pub(super) rec_media_iq: Option<&'a Setting>,
    pub(super) editable: bool,
    pub(super) foreign: bool,
    pub(super) clean_mode: bool,
    pub(super) only_changed: bool,
    pub(super) actions: &'a mut Vec<Action>,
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
            continue;
        };
        let s = &rows.get(*index)?.first()?;
        if App::expert_only(s) {
            continue;
        }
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

pub(crate) struct FocusAreaLimitItem {
    row_idx: usize,
    label: String,
    is_tracking: bool,
    allow_val: i64,
    block_val: i64,
}

pub(crate) struct FocusAreaLimitBlock {
    items: Vec<FocusAreaLimitItem>,
    extra_lines: Vec<usize>,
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
    let mut extra_lines = Vec::new();
    for (li, l) in lines.iter().enumerate().take(end_li).skip(start_li + 1) {
        let Line::Row { index, .. } = l else {
            if !matches!(l, Line::Heading { .. }) {
                extra_lines.push(li);
            }
            continue;
        };
        let Some(s) = rows.get(*index).and_then(|r| r.first()) else {
            continue;
        };
        if App::expert_only(s) {
            continue;
        }
        let Some((allow_val, block_val)) = crate::pages::checklists::checkbox_pair(s) else {
            extra_lines.push(li);
            continue;
        };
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
            "spot: xs" | "flexible spot xs" | "spot xs" => 3,
            "spot: s" | "flexible spot s" | "spot s" => 4,
            "spot: m" | "flexible spot m" | "spot m" => 5,
            "spot: l" | "flexible spot l" | "spot l" => 6,
            "spot: xl" | "flexible spot xl" | "spot xl" => 7,
            "flexible spot" => 7,
            "expand spot" | "expand flexible spot" | "expanded flexible spot" => 8,
            "custom 1" => 9,
            "custom 2" => 10,
            "custom 3" => 11,
            "custom" => 12,
            _ => 99,
        };
        (r, low)
    };
    items.sort_by(|a, b| a.is_tracking.cmp(&b.is_tracking).then_with(|| rank_of(&a.label).cmp(&rank_of(&b.label))));
    Some((end_li, FocusAreaLimitBlock { items, extra_lines }))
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
    RecMedia(usize, crate::pages::image_quality::RecMediaBlock),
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
            | Self::RecMedia(e, _)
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
            Self::RecMedia(_, rm) => rm.row_indices.contains(&row_idx),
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
    } else if let Some((end_li, rm)) = crate::pages::image_quality::rec_media_block(lines, active_rows, li) {
        CustomBlock::RecMedia(end_li, rm)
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
/// defaults to ~50% of remaining workspace (`400..=640` pt comfortable measure), leaving
/// room for the center `Items` list, while letting users drag wider up to `max_w`.
#[cfg(test)]
pub(crate) fn detail_panel_bounds(avail: f32, saved: Option<f32>) -> (f32, f32, f32) {
    detail_panel_bounds_fit(avail, saved, None)
}

/// Right `Detail` inspector bounds, optionally sized around the camera-wide widest middle `Items` pane (`widest_mid`).
pub(crate) fn detail_panel_bounds_fit(avail: f32, saved: Option<f32>, widest_mid: Option<f32>) -> (f32, f32, f32) {
    let min_w = 340.0_f32.min((avail - 220.0).max(220.0));
    let max_w = (avail - 260.0).max(min_w);
    let auto_w = match widest_mid.filter(|w| w.is_finite() && *w > 0.0) {
        Some(mid_w) => (avail - mid_w).clamp(340.0, 640.0),
        None => (avail * 0.50).clamp(400.0, 640.0),
    }
    .clamp(min_w, max_w);
    let default_w = saved.filter(|w| w.is_finite() && *w > 0.0).unwrap_or(auto_w).clamp(min_w, max_w);
    (default_w, min_w, max_w)
}

enum ItemsNavStop {
    CrossView(usize),
    CrossFilter(usize),
    CrossRow { row_indices: Vec<Option<usize>> },
    Row { row_idx: usize, line_idx: Option<usize> },
    NoRecord { label: String, depth: usize, at: i64 },
    Heading(Vec<String>),
}

impl App {
    /// Plain hover explanation for a disabled inline panel control (empty when unlocked).
    pub(crate) fn inline_lock_hover(&self, s: &Setting, editable: bool) -> Option<String> {
        if let Some((short, detail)) = self.locked_why(s, self.target) {
            return Some(if detail.is_empty() { short } else { format!("{short}\n{detail}") });
        }
        if !self.shape_ok(s) {
            return Some("This setting's format in this file does not match the camera definition.".to_string());
        }
        if !editable {
            return Some("View-only file.".to_string());
        }
        None
    }

    /// True when `s` is the camera's live-family switch indicator (`camera.live_mode.key`) and not the row's
    /// own `"Shoot Mode"` setting (for example a separate Still/Movie/S&Q switch-position record).
    pub(crate) fn is_live_family_mirror(&self, s: &Setting) -> bool {
        let d = self.def_of(s);
        self.schema.camera.live_mode.as_ref().is_some_and(|lm| lm.key == d.key)
            && !menu_rows::is_own(d)
    }

    /// Identify redundant internal mode/memory-bookkeeping rows purely from definition metadata
    /// (`camera.live_mode` and `camera.text.memory_register_menu`).
    pub(crate) fn is_internal_mode_row(&self, s: &Setting, target: usize) -> bool {
        if s.expert {
            return true;
        }
        if s.row.len() != 1 {
            return false;
        }
        let mem_reg_row = self.schema.camera.text.memory_register_menu.as_deref().filter(|t| !t.is_empty());
        self.is_live_family_mirror(s)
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
    /// Inline camera menu switcher (`Still | Movie | S&Q`) rendered on top Row 2 so left-rail icons never shift vertically.
    pub(crate) fn top_bar_menu_selector(&mut self, ui: &mut egui::Ui, differences: Option<Vec<usize>>) {
        let menus: Vec<(String, String, String)> = self.menus().iter().map(|m| (m.name.clone(), m.display_label().to_string(), self.menu_hover(&m.name))).collect();
        if menus.is_empty() {
            return;
        }
        let (label, hover) = (self.schema.camera.text.menus_label().to_string(), self.schema.camera.text.menus_hover().to_string());
        let now = self.menu_shown();
        let menu_focused = self.workspace_pane_focused(ui.ctx(), Focus::Tabs) && self.nav_rail.menu_bar_focus;
        let scroll_menu_focus = menu_focused
            && ui.ctx().data_mut(|d| d.remove_temp::<bool>(egui::Id::new("tabs_scroll_focus")).unwrap_or(false));
        let mut pick = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(RichText::new(label).strong()).on_hover_text(&hover);
            for (i, (name, shown_label, tip)) in menus.iter().enumerate() {
                let is_now = now.as_deref() == Some(name.as_str());
                let r = crate::window::widgets::toolbar_toggle_button(ui, is_now, shown_label, None)
                    .on_hover_text(if tip.is_empty() { &hover } else { tip });
                let kbd_act = self.register_top_bar_slot(ui, TopBarRow::Row2, &r);
                if menu_focused && is_now {
                    crate::window::widgets::paint_focus_ring(ui, &r);
                    if scroll_menu_focus {
                        r.scroll_to_me(None);
                    }
                }
                if r.clicked() || kbd_act {
                    pick = Some(name.clone());
                }
                if let Some(&n) = differences.as_ref().and_then(|d| d.get(i)).filter(|n| **n > 0) {
                    Self::diff_badge(ui, n.to_string(), &format!("rows that differ in the {name} menu"));
                }
            }
        });
        if let Some(m) = pick {
            self.nav_rail.menu_bar_focus = false;
            self.set_menu(&m);
            self.cmp_mem.diff_cursor = None;
            self.cmp_mem.cmp_head = None;
        }
    }

    /// Returns `true` when `pane` is the single active workspace pane receiving bright accent focus
    /// (never when a modal, popup/dropdown menu, or roving top-bar focus is active).
    pub(crate) fn workspace_pane_focused(&self, ctx: &egui::Context, pane: Focus) -> bool {
        !self.modal_open()
            && !self.any_popup_or_menu_open(ctx)
            && self.top_bar_focus.is_none()
            && self.focus == pane
    }

    /// Reserve a fixed top strip for a pane's focus bar and paint a crisp 2 px accent rule when active,
    /// keeping column headings at a consistent y-offset with clear breathing room above the text.
    pub(crate) fn pane_focus_bar(ui: &mut egui::Ui, focused: bool) {
        let top = ui.cursor().top();
        let x_range = ui.max_rect().x_range();
        if focused {
            let bar = egui::Rect::from_x_y_ranges(x_range, top..=(top + PANE_FOCUS_BAR_H));
            ui.painter().rect_filled(bar, 1.0, tone::focus(ui.visuals()));
        }
        ui.add_space(PANE_FOCUS_BAR_H + PANE_FOCUS_GAP);
    }

    /// Apply neutral grey breadcrumb selection visuals inside inactive panes while keeping widget IDs intact.
    pub(crate) fn with_muted_selection<R>(ui: &mut egui::Ui, focused: bool, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
        if focused {
            return body(ui);
        }
        let prev = ui.visuals().selection;
        let v = ui.visuals().clone();
        ui.visuals_mut().selection.bg_fill = tone::muted_chosen(&v);
        ui.visuals_mut().selection.stroke = egui::Stroke::new(1.0_f32, tone::muted_chosen_text(&v));
        let out = body(ui);
        ui.visuals_mut().selection = prev;
        out
    }

    /// Finder-column-style pane framing: reserves clear top space for the 2 px active rule and renders
    /// full accent selection when focused, or calm neutral grey breadcrumb selection when inactive.
    pub(crate) fn with_pane_focus<R>(ui: &mut egui::Ui, focused: bool, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
        Self::pane_focus_bar(ui, focused);
        Self::with_muted_selection(ui, focused, body)
    }

    /// One entry of the Menu (`BarEntry`), Edit's or Compare's: its color-tinted clean-room vector icon tile, its words
    /// `text`, chosen or not, its hover, and its badge (Compare's `diff`: the rows that differ; Edit's: the settings
    /// edited, `badge_hover`). True when clicked.
    fn bar_entry_ui(&self, ui: &mut egui::Ui, e: &BarEntry, text: String, selected: bool, diff: bool, badge_hover: &str) -> bool {
        let (icon, tile_col) = self.tab_rail_icon_and_color(&e.key, &e.label, e.color);
        let row_w = ui.available_width().max(28.0);
        ui.allocate_ui_with_layout(egui::vec2(row_w, 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let icon_resp = Self::inline_rail_icon_tile(ui, icon, tile_col, selected);
            let r = ui.selectable_label(selected, RichText::new(text));
            let r = match &e.hover { Some(h) => r.on_hover_text(h), None => r };
            if e.badge > 0 {
                if diff { Self::diff_badge(ui, e.badge.to_string(), badge_hover) } else { Self::badge(ui, e.badge.to_string(), badge_hover) }
            }
            icon_resp.clicked() || r.clicked()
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

    pub(crate) fn cached_compare_sidebar(&self, cols: &[Col], any_mode: bool, bar_menu: Option<&str>) -> (Option<Vec<usize>>, Vec<BarEntry>) {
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
        let is_rec_media_sort = |o: &Setting| {
            o.placed()
                && o.tab == "Shooting"
                && (self.expert_hidden_settings() || !Self::expert_only(o))
                && (self.target == 0 || o.in_sets)
                && o.values.iter().any(|(_, l)| l == "Sort Recording")
        };
        let is_rec_media_still_fallback = |o: &Setting| {
            o.placed()
                && o.tab == "Shooting"
                && (self.expert_hidden_settings() || !Self::expert_only(o))
                && (self.target == 0 || o.in_sets)
                && o.row.first().map(String::as_str) == Some("Rec. Media Settings")
                && !o.name.contains("Movie")
                && !o.name.ends_with("#1")
                && o.values.iter().any(|(_, l)| l == "Slot 1")
                && o.values.iter().any(|(_, l)| l == "Slot 2")
        };
        if let Some((c_sig, opt_idx)) = *self.caches.rec_media_iq_cache.borrow() {
            if c_sig == sig {
                let idx = opt_idx?;
                if let Some(s) = self.schema.settings.get(idx).filter(|s| is_rec_media_sort(s) || is_rec_media_still_fallback(s)) {
                    return Some(match self.menu_shown() {
                        Some(m) => self.listed_record(s, self.target, &m),
                        None => s.clone(),
                    });
                }
            }
        }
        let found = self.schema.settings.iter().position(is_rec_media_sort)
            .or_else(|| self.schema.settings.iter().position(is_rec_media_still_fallback));
        *self.caches.rec_media_iq_cache.borrow_mut() = Some((sig, found));
        found.map(|i| {
            let s = &self.schema.settings[i];
            match self.menu_shown() {
                Some(m) => self.listed_record(s, self.target, &m),
                None => s.clone(),
            }
        })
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
            if !self.blocking_modal_open()
                && !ui.ctx().memory(|m| m.any_popup_open())
                && self.primary_press_in_unobscured_rect(ui, side_rect)
            {
                self.focus = Focus::Tabs;
                self.item_strip = None;
                self.items_has_grid_row.set(false);
            }
            Self::pane_focus_bar(ui, self.workspace_pane_focused(ui.ctx(), Focus::Tabs));
        }
        let focused = self.workspace_pane_focused(ui.ctx(), Focus::Tabs);
        let list_focused = focused && !self.nav_rail.menu_bar_focus;
        let scroll_tabs_focus = list_focused
            && ui.ctx().data_mut(|d| d.remove_temp::<bool>(egui::Id::new("tabs_scroll_focus")).unwrap_or(false));
        let mut next_mode: Option<RailMode> = None;
        self.rail_open_header(ui, "Menu", ui.visuals().strong_text_color(), true, &mut next_mode);
        Self::rail_separator_strip(ui);
        egui::ScrollArea::vertical()
            .id_salt("tabs_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                if self.doc.is_some() {
                    let entries = self.cached_edit_entries();
                    let my_menu = self.schema.camera.text.my_menu_name().to_string();
                    let mut go = None;
                    Self::with_muted_selection(ui, list_focused, |ui| {
                        for e in entries.iter().filter(|e| e.key != BarKey::All) {
                            let selected = self.shows_entry(&e.key);
                            let text = match (&e.key, e.count) {
                                (BarKey::Tab(_), Some(n)) => format!("{}  ({n})", e.label),
                                _ => e.label.clone(),
                            };
                            let hover = match &e.key {
                                BarKey::MyMenu => format!("places and settings edited in {my_menu}"),
                                _ => "settings edited in this tab".to_string(),
                            };
                            let clicked = self.bar_entry_ui(ui, e, text, selected, false, &hover);
                            if selected && scroll_tabs_focus {
                                ui.scroll_to_cursor(None);
                            }
                            if clicked {
                                go = Some(e.key.clone());
                            }
                        }
                    });
                    if go.is_some() {
                        self.nav_rail.menu_bar_focus = false;
                    }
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
                            self.focus = Focus::Items;
                            self.main_row_idx = None;
                            self.ensure_single_pane_selection();
                            self.dismiss_rail_flyouts();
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
                            if self.nav_rail.hover_expand_tabs {
                                self.focus = Focus::Tabs;
                            } else {
                                self.focus = Focus::Groups;
                                self.nav_rail.kbd_expand_tabs = false;
                                if self.groups_rail_mode(ui.ctx()) == RailMode::AutoExpand {
                                    self.nav_rail.kbd_expand_groups = true;
                                }
                            }
                        }
                        None => {}
                    }
                    Self::rail_divider_strip(ui);
                    let mem_hover = if !self.schema.camera.dial().is_empty() {
                        "The memories on the mode dial beside the live settings: recall one into the live settings, or register the live settings into one"
                    } else {
                        "The camera's stored memory presets beside the live settings: load one into the live settings, or save the live settings into one"
                    };
                    let n_changes = self.doc.as_ref().map_or(0, |d| self.doc_edit_lines(d).len());
                    let has_search = !self.search.trim().is_empty();
                    let search_hits = if has_search { self.cached_search_hits_len() } else { 0 };
                    let has_mem = self.has_memories();
                    let mem_title = if has_mem { self.memories_title() } else { String::new() };
                    let rec_pages = self.expert_record_pages();
                    let util_col = egui::Color32::from_rgb(98, 108, 124);
                    let mut special_go: Option<View> = None;
                    let mut all_clicked = false;
                    Self::with_muted_selection(ui, list_focused, |ui| {
                        let util_row = |ui: &mut egui::Ui, icon: RailIcon, sel: bool, text: String, tip: Option<&str>| -> bool {
                            let row_w = ui.available_width().max(28.0);
                            ui.allocate_ui_with_layout(egui::vec2(row_w, 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let ico = Self::inline_rail_icon_tile(ui, icon, util_col, sel);
                                let r = ui.selectable_label(sel, text);
                                let r = if let Some(t) = tip { r.on_hover_text(t) } else { r };
                                if sel && scroll_tabs_focus { r.scroll_to_me(None); }
                                ico.clicked() || r.clicked()
                            }).inner
                        };
                        if has_search && util_row(ui, RailIcon::Sliders, self.view == View::Search, format!("Search results ({search_hits})"), Some("Return to your active search results")) {
                            special_go = Some(View::Search);
                        }
                        if let Some(e) = entries.iter().find(|e| e.key == BarKey::All) {
                            let all_sel = self.view == View::All;
                            let all_text = match e.count {
                                Some(n) => format!("{}  ({n})", e.label),
                                None => e.label.clone(),
                            };
                            let clicked = self.bar_entry_ui(ui, e, all_text, all_sel, false, "edited settings across all tabs");
                            if all_sel && scroll_tabs_focus {
                                ui.scroll_to_cursor(None);
                            }
                            if clicked {
                                all_clicked = true;
                            }
                        }
                        if has_mem && util_row(ui, RailIcon::Memories, self.view == View::Memories, mem_title, Some(mem_hover)) {
                            special_go = Some(View::Memories);
                        }
                        if util_row(ui, RailIcon::Edits, self.view == View::Changes, format!("All edits ({n_changes})"), None) {
                            special_go = Some(View::Changes);
                        }
                        if rec_pages {
                            if util_row(ui, RailIcon::Records, self.view == View::Unmapped, "Unmapped records".to_string(), None) {
                                special_go = Some(View::Unmapped);
                            }
                            if util_row(ui, RailIcon::Records, self.view == View::Records, "Record map".to_string(), Some("Every record of the set in file order, mapped or not, so an unmapped record can be read next to its neighbours")) {
                                special_go = Some(View::Records);
                            }
                        }
                    });
                    if all_clicked {
                        self.nav_rail.menu_bar_focus = false;
                        self.nav_record_before_change();
                        self.sub_view = None;
                        self.item_strip = None;
                        self.items_has_grid_row.set(false);
                        self.view = View::All;
                        self.focus = Focus::Items;
                    } else if let Some(v) = special_go {
                        self.nav_rail.menu_bar_focus = false;
                        self.item_strip = None;
                        self.items_has_grid_row.set(false);
                        self.view = v;
                        self.focus = Focus::Tabs;
                    }
                }
                if self.doc.is_some() || self.ftp.ftp_doc.is_some() {
                    if self.doc.is_some() {
                        Self::rail_divider_strip(ui);
                    }
                    let edits = self.ftp.ftp_doc.as_ref().map_or(0, |f| f.changed_count());
                    let lbl = if edits > 0 { format!("FTP Settings ({edits})") } else { "FTP Settings".to_string() };
                    let util_col = egui::Color32::from_rgb(98, 108, 124);
                    let mut ftp_clicked = false;
                    Self::with_muted_selection(ui, list_focused, |ui| {
                        let row_w = ui.available_width().max(28.0);
                        ftp_clicked = ui.allocate_ui_with_layout(egui::vec2(row_w, 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let ico = Self::inline_rail_icon_tile(ui, RailIcon::Ftp, util_col, self.view == View::Ftp);
                            let r = ui.selectable_label(self.view == View::Ftp, lbl)
                                .on_hover_text("Open or edit encrypted Sony FTP transfer settings (FTPSET.DAT)");
                            if self.view == View::Ftp && scroll_tabs_focus { r.scroll_to_me(None); }
                            ico.clicked() || r.clicked()
                        }).inner;
                    });
                    if ftp_clicked {
                        self.nav_rail.menu_bar_focus = false;
                        self.item_strip = None;
                        self.items_has_grid_row.set(false);
                        self.view = View::Ftp;
                        self.focus = if self.doc.is_some() { Focus::Tabs } else { Focus::Items };
                    }
                }
                if self.doc.is_some() && self.expert_tech_details() {
                    Self::rail_divider_strip(ui);
                    ui.label(RichText::new(format!("{} known settings", self.schema.settings.len())).small().color(tone::weak(ui.visuals())))
                        .on_hover_text("The settings the editor can name for this camera. Where they come from: ⚙ Settings > Camera support & web page");
                }
            });
        if let Some(m) = next_mode {
            self.set_tabs_rail_mode(ui.ctx(), m);
        }
    }

    /// Compare's Menu, the same as Edit's: the camera's menus to pick one of, each with how many rows differ in it, then
    /// "All settings" and Edit's entries in the menu shown (`compare_bar`), each with how many rows it lists and how many
    /// of them differ between the columns. A click shows that entry's rows (`compare_entry`); an entry the menu no longer
    /// lists gives way to All settings.
    pub(crate) fn compare_side_bar(&mut self, ui: &mut egui::Ui) {
        let cols = self.cols.clone();
        let any_mode = self.any_mode_col(&cols);
        let bar_menu = (!any_mode).then(|| self.compare_menu()).flatten();
        let (_differences, entries) = self.cached_compare_sidebar(&cols, any_mode, bar_menu.as_deref());
        let side_rect = ui.max_rect();
        if !self.blocking_modal_open()
            && !ui.ctx().memory(|m| m.any_popup_open())
            && self.primary_press_in_unobscured_rect(ui, side_rect)
        {
            self.focus = Focus::Tabs;
        }
        Self::pane_focus_bar(ui, self.workspace_pane_focused(ui.ctx(), Focus::Tabs));
        let mut next_mode: Option<RailMode> = None;
        self.rail_open_header(ui, "Menu", ui.visuals().strong_text_color(), true, &mut next_mode);
        Self::rail_separator_strip(ui);
        egui::ScrollArea::vertical()
            .id_salt("compare_tabs_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                if !entries.iter().any(|e| e.key == self.compare_key()) {
                    self.cmp_mem.compare_entry = BarKey::All;
                }
                let mut go = None;
                Self::with_muted_selection(ui, self.workspace_pane_focused(ui.ctx(), Focus::Tabs), |ui| {
                    for (idx, e) in entries.iter().enumerate() {
                        if idx > 0 && e.key == BarKey::All {
                            Self::rail_divider_strip(ui);
                        }
                        let selected = e.key == self.compare_key();
                        let text = format!("{}  ({})", e.label, e.count.unwrap_or_default());
                        if self.bar_entry_ui(ui, e, text, selected, true, "rows that differ between the columns") {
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
        if let Some(m) = next_mode {
            self.set_tabs_rail_mode(ui.ctx(), m);
        }
    }

    /// All visible sidebar views in Edit mode in visual top-to-bottom order (camera Menu entries + Search + All settings + Memories + All edits + Expert record pages + FTP Settings).
    pub(crate) fn edit_sidebar_views(&self) -> Vec<View> {
        let mut out = Vec::new();
        if self.doc.is_some() {
            let menu = self.menu_shown();
            for k in self.bar_keys(false, self.target, menu.as_deref(), &self.search, self.only_changed) {
                match k {
                    BarKey::All => {}
                    BarKey::Main => out.push(View::Main),
                    BarKey::MyMenu => out.push(View::MyMenu),
                    BarKey::Tab(t) => out.push(View::Tab(t)),
                }
            }
            if !self.search.trim().is_empty() {
                out.push(View::Search);
            }
            if self.has_memories() {
                out.push(View::Memories);
            }
            out.push(View::Changes);
            if self.expert_record_pages() {
                out.push(View::Unmapped);
                out.push(View::Records);
            }
        }
        if self.doc.is_some() || self.ftp.ftp_doc.is_some() {
            out.push(View::Ftp);
        }
        out
    }

    /// Up and Down while the arrow keys move in the Menu (`Focus::Tabs`, Left from the groups in Edit, a click on an
    /// entry in Compare): steps through every visible sidebar entry (including Memories, All edits, Expert pages, and
    /// FTP Settings) as well as the Camera menu switcher (`Stills` / `Movie` / `S&Q`) at the top.
    /// Only plain arrows: Alt with them steps through Compare's differences.
    pub(crate) fn bar_nav(&mut self, ctx: &egui::Context) {
        if self.focus != Focus::Tabs {
            self.nav_rail.menu_bar_focus = false;
        }
        let no_doc = match self.mode {
            Mode::Edit => self.doc.is_none() && self.ftp.ftp_doc.is_none(),
            Mode::Compare => self.primary_doc().is_none(),
        };
        let single_content_edit = self.mode == Mode::Edit
            && !matches!(self.view, View::Tab(_) | View::All | View::Main | View::MyMenu);
        if no_doc
            || self.modal_open()
            || self.top_bar_focus.is_some()
            || (self.focus != Focus::Tabs && !single_content_edit)
            || typing(ctx)
            || self.any_popup_or_menu_open(ctx)
            || (self.mode == Mode::Compare && self.cmp_mem.compare_records)
        {
            return;
        }
        let has_menus = match self.mode {
            Mode::Edit => self.doc.is_some() && !self.menus().is_empty(),
            Mode::Compare => !self.any_mode_col(&self.cols) && !self.menus().is_empty(),
        };
        if !has_menus {
            self.nav_rail.menu_bar_focus = false;
        }
        let arrow = |k: egui::Key| move |e: &egui::Event| matches!(e, egui::Event::Key { key, pressed: true, modifiers, .. } if *key == k && modifiers.is_none());

        // When keyboard focus sits on the top Camera menu switcher (`Stills | Movie | S&Q`), Left/Right cycle menus
        // and Down steps back into the sidebar entries below.
        if self.focus == Focus::Tabs && self.nav_rail.menu_bar_focus {
            let (left, right, up, down) = ctx.input_mut(|i| {
                let (l, r, u, d) = (
                    i.events.iter().any(arrow(egui::Key::ArrowLeft)),
                    i.events.iter().any(arrow(egui::Key::ArrowRight)),
                    i.events.iter().any(arrow(egui::Key::ArrowUp)),
                    i.events.iter().any(arrow(egui::Key::ArrowDown)),
                );
                i.events.retain(|e| {
                    !arrow(egui::Key::ArrowLeft)(e)
                        && !arrow(egui::Key::ArrowRight)(e)
                        && !arrow(egui::Key::ArrowUp)(e)
                        && !arrow(egui::Key::ArrowDown)(e)
                });
                (l, r, u, d)
            });
            if left || right {
                let menus: Vec<String> = self.menus().iter().map(|m| m.name.clone()).collect();
                if !menus.is_empty() {
                    let cur = self.menu_shown().and_then(|m| menus.iter().position(|x| x == &m)).unwrap_or(0);
                    if right && cur + 1 >= menus.len() && !self.top_row2_ids.borrow().is_empty() {
                        self.nav_rail.menu_bar_focus = false;
                        let r2_len = self.top_row2_ids.borrow().len();
                        self.enter_top_bar(ctx, TopBarRow::Row2, Focus::Tabs, true);
                        if r2_len > menus.len() {
                            if let Some(mut tb) = self.top_bar_focus {
                                tb.idx = menus.len();
                                self.top_bar_focus = Some(tb);
                            }
                        }
                        return;
                    }
                    let next_i = if right {
                        (cur + 1).min(menus.len() - 1)
                    } else {
                        cur.saturating_sub(1)
                    };
                    let next_m = menus[next_i].clone();
                    self.set_menu(&next_m);
                    self.cmp_mem.diff_cursor = None;
                    self.cmp_mem.cmp_head = None;
                    self.keep_or_release_top_mode_focus(ctx);
                    ctx.data_mut(|d| d.insert_temp(egui::Id::new("tabs_scroll_focus"), true));
                }
            } else if down {
                self.nav_rail.menu_bar_focus = false;
                self.keep_or_release_top_mode_focus(ctx);
                ctx.data_mut(|d| d.insert_temp(egui::Id::new("tabs_scroll_focus"), true));
            } else if up {
                self.nav_rail.menu_bar_focus = false;
                self.enter_top_bar(ctx, TopBarRow::Row1, Focus::Tabs, true);
            }
            return;
        }

        let (up, down) = ctx.input_mut(|i| {
            let (up, down) = (i.events.iter().any(arrow(egui::Key::ArrowUp)), i.events.iter().any(arrow(egui::Key::ArrowDown)));
            i.events.retain(|e| !arrow(egui::Key::ArrowUp)(e) && !arrow(egui::Key::ArrowDown)(e));
            (up, down)
        });
        let step = if down { 1 } else if up { -1 } else { return };
        self.focus = Focus::Tabs;
        self.keep_or_release_top_mode_focus(ctx);
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("tabs_scroll_focus"), true));
        match self.mode {
            Mode::Edit => {
                let views = self.edit_sidebar_views();
                let pos = views.iter().position(|v| v == &self.view);
                if step < 0 && pos == Some(0) {
                    if has_menus {
                        self.nav_rail.menu_bar_focus = true;
                    } else {
                        self.enter_top_bar(ctx, TopBarRow::Row2, Focus::Tabs, true);
                    }
                    return;
                }
                let next = match pos {
                    Some(p) => step_in(views.len(), p, step),
                    None => (!views.is_empty()).then_some(0),
                };
                let Some(view) = next.map(|i| views[i].clone()) else { return };
                self.nav_record_before_change();
                self.sub_view = None;
                self.item_strip = None;
                self.items_has_grid_row.set(false);
                // the row chosen stays chosen, as after a click on the entry
                let (item, key) = (self.item.clone(), self.item_key.clone());
                self.select(Some(view), None, item.as_deref().zip(key.as_deref()));
            }
            Mode::Compare => {
                let menu = self.menu_shown();
                let cmp_menu = (!self.any_mode_col(&self.cols)).then_some(menu).flatten();
                let keys = self.bar_keys(true, 0, cmp_menu.as_deref(), &self.search, false);
                let now = self.compare_key();
                let pos = keys.iter().position(|k| k == &now);
                if step < 0 && pos == Some(0) {
                    if has_menus {
                        self.nav_rail.menu_bar_focus = true;
                    } else {
                        self.enter_top_bar(ctx, TopBarRow::Row2, Focus::Tabs, true);
                    }
                    return;
                }
                let next = match pos {
                    Some(p) => step_in(keys.len(), p, step),
                    None => (!keys.is_empty()).then_some(0),
                };
                let Some(key) = next.map(|i| keys[i].clone()) else { return };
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

    /// Humanize internal remembered-orientation, non-Sort, `(box)`, grid-index, and verbose titles for display.
    pub(crate) fn humanize_flat_name(name: &str) -> String {
        match name {
            "Exposure mode stored in the memory (P/A/S/M), the value the camera recalls" => {
                return "Memory Recall Exposure Mode (P/A/S/M)".to_string();
            }
            "Exposure mode last registered to a memory slot (P/A/S/M)" => {
                return "Last Registered Exposure Mode (P/A/S/M)".to_string();
            }
            "Finder Frame Rate (memory sets)" => {
                return "Finder Frame Rate (Memory Recall)".to_string();
            }
            _ => {}
        }
        let mut s = if let Some(rest) = name.strip_prefix("IS Valid Copy Target Image Rating ") {
            format!("Copy: Target Img (Rating) {rest}")
        } else if let Some(rest) = name.strip_prefix("Focus Area remembered (") {
            let mut chs = rest.chars();
            match chs.next() {
                Some(first) => format!("Focus Area ({}{}", first.to_uppercase(), chs.as_str()),
                None => name.to_string(),
            }
        } else if let Some(rest) = name.strip_prefix("Custom area remembered (") {
            let mut chs = rest.chars();
            match chs.next() {
                Some(first) => format!("Registered AF Area ({}{}", first.to_uppercase(), chs.as_str()),
                None => name.to_string(),
            }
        } else if let Some(prefix) = name.strip_suffix(" (one slot)") {
            format!("{prefix} (Single / Simult.)")
        } else if let Some(prefix) = name.strip_suffix(" (one slot, copy)") {
            format!("{prefix} (Single / Simult.)")
        } else {
            name.to_string()
        };
        if s.starts_with("Playback Filter Condition: ") {
            if let Some(prefix) = s.strip_suffix(" (box)") {
                return prefix.to_string();
            }
        }
        if s.contains(" (vertical, orientation 1)") {
            s = s.replace(" (vertical, orientation 1)", " (vertical, grip up)");
        }
        if s.contains(" (vertical, orientation 2)") {
            s = s.replace(" (vertical, orientation 2)", " (vertical, grip down)");
        }
        s = s.replace("; grid index)", ")")
            .replace(", grid index)", ")")
            .replace(" (grid index)", "");
        if let Some(prefix) = s.strip_suffix(", copy)") {
            s = format!("{prefix})");
        }
        if let Some(prefix) = s.strip_suffix(" (copy)") {
            s = prefix.to_string();
        }
        s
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
        let base = Self::humanize_flat_name(&s.name);
        if self.shows_record_ids() {
            format!("{base}  {}", s.record_id_hex())
        } else {
            base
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

    /// True when `s` is a secondary stored-data record belonging to `AF Area Registration`
    /// (orientation tables, registered spot/zone/custom/tracking box coordinates, status flags)
    /// that should stay out of the middle `Items` pane in clean mode across all 16 cameras and
    /// appear in the right `Detail` inspector instead.
    pub(crate) fn is_af_registration_stored_data_row(s: &Setting) -> bool {
        let low = s.name.to_ascii_lowercase();
        if s.row.first().map(String::as_str) == Some("AF Area Registration") {
            return low != "af area registration";
        }
        if s.row.first().map(String::as_str) == Some("Focus Area") {
            return low.contains("(af area reg.")
                || low.starts_with("registered af area")
                || low.starts_with("af area registration");
        }
        false
    }

    /// True when any stored companion record for `AF Area Registration` is edited in `target`.
    pub(crate) fn af_registration_companion_changed(&self, target: usize) -> bool {
        let Some(doc) = &self.doc else { return false };
        self.schema.settings.iter().any(|x| {
            kept_in(x, target)
                && (Self::is_af_registration_stored_data_row(x)
                    || (x.row.is_empty() && x.name.starts_with("AF Area Registration")))
                && Self::setting_changed_in(doc, target, x)
        })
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

        for (li, l) in lines.iter().enumerate() {
            if hidden[li] {
                continue;
            }
            out.push(Item::Line(li));
            let Line::Screen { index, depth } = l else { continue };
            let s = &rows[*index][0];
            let screen_open = (!clean || show_hidden)
                && self.folded.contains(&Self::fold_key(tab, group, &Self::screen_id(s)));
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
            let keep_screen_row = |i: usize| -> bool {
                if !clean {
                    return true;
                }
                let x = &rows[i][0];
                !orient_keys.contains(x.key.as_str())
                    && (show_hidden || (!x.expert && !is_contrast_dup(x) && !Self::is_af_registration_stored_data_row(x)))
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

    /// True when `pos` sits over a floating window (such as Settings) rather than the workspace or a rail flyout.
    pub(crate) fn pointer_over_floating_window(&self, ctx: &egui::Context, pos: egui::Pos2) -> bool {
        let tabs_fly = egui::Id::new("tabs_flyout");
        let grp_fly = egui::Id::new("groups_flyout");
        let grp_cmp_fly = egui::Id::new("groups_compact_flyout");
        ctx.memory(|m| {
            let top = m.layer_ids().filter(|layer| {
                !matches!(layer.order, egui::Order::Background | egui::Order::Tooltip | egui::Order::Debug)
                    && m.area_rect(layer.id).is_some_and(|r| r.contains(pos))
            }).last();
            top.is_some_and(|layer| {
                layer.order == egui::Order::Middle
                    || (layer.order == egui::Order::Foreground
                        && layer.id != tabs_fly
                        && layer.id != grp_fly
                        && layer.id != grp_cmp_fly)
            })
        })
    }

    /// Lock-safe check: drops `ui.input`'s `ContextImpl` write lock before querying `ctx.layer_id_at` (read lock).
    pub(crate) fn primary_press_in_unobscured_rect(&self, ui: &egui::Ui, rect: egui::Rect) -> bool {
        let pt = ui.input(|i| i.pointer.primary_pressed().then(|| i.pointer.interact_pos()).flatten());
        pt.is_some_and(|p| rect.contains(p) && !self.pointer_over_floating_window(ui.ctx(), p))
    }

    /// Lock-safe check: drops `ui.input`'s `ContextImpl` write lock before querying `ctx.layer_id_at` (read lock).
    pub(crate) fn hover_in_unobscured_rect(&self, ui: &egui::Ui, rect: egui::Rect) -> bool {
        let pt = ui.input(|i| i.pointer.hover_pos());
        pt.is_some_and(|p| rect.contains(p) && !self.pointer_over_floating_window(ui.ctx(), p))
    }

    /// Effective 3-mode setting for the left Menu (`Tabs`) column (`None` defaults to `AutoExpand` at all widths).
    pub(crate) fn tabs_rail_mode(&self, _ctx: &egui::Context) -> RailMode {
        self.prefs.tabs_rail_mode.unwrap_or(RailMode::AutoExpand)
    }

    /// Effective 3-mode setting for the left Subgroups (`Groups`) column (`None` defaults to `AutoExpand` at all widths).
    pub(crate) fn groups_rail_mode(&self, _ctx: &egui::Context) -> RailMode {
        self.prefs.groups_rail_mode.unwrap_or(RailMode::AutoExpand)
    }

    /// Whether the viewport is wide enough (`>= 1100 pt`) for `AutoExpand` left rails to push inline
    /// instead of floating over the middle pane.
    pub(crate) fn rail_responsive_push(&self, ctx: &egui::Context) -> bool {
        ctx.screen_rect().width() >= GROUPS_RAIL_AUTO_BREAKPOINT
    }

    /// Whether the left Menu (`Tabs`) column currently occupies full inline width (either `PinnedOpen`,
    /// or `AutoExpand` expanded on a wide viewport `>= 1100 pt`).
    pub(crate) fn tabs_inline_open(&self, ctx: &egui::Context) -> bool {
        self.tabs_rail_docked_open(ctx) || (self.rail_responsive_push(ctx) && self.tabs_flyout_open(ctx))
    }

    /// Whether the left Subgroups (`Groups`) column currently occupies full inline width (either `PinnedOpen`,
    /// or `AutoExpand` expanded on a wide viewport `>= 1100 pt`).
    pub(crate) fn groups_inline_open(&self, ctx: &egui::Context) -> bool {
        self.groups_rail_docked_open(ctx) || (self.rail_responsive_push(ctx) && self.groups_flyout_open(ctx))
    }

    /// Whether the left Menu (`Tabs`) column is permanently docked open inline.
    pub(crate) fn tabs_rail_docked_open(&self, ctx: &egui::Context) -> bool {
        self.tabs_rail_mode(ctx) == RailMode::PinnedOpen
    }

    /// Whether the left Subgroups (`Groups`) column is permanently docked open inline.
    pub(crate) fn groups_rail_docked_open(&self, ctx: &egui::Context) -> bool {
        self.groups_rail_mode(ctx) == RailMode::PinnedOpen
    }

    /// Whether the Menu (`Tabs`) flyout overlay is currently expanded over its compact rail.
    pub(crate) fn tabs_flyout_open(&self, ctx: &egui::Context) -> bool {
        !self.blocking_modal_open()
            && self.tabs_rail_mode(ctx) == RailMode::AutoExpand
            && ((self.nav_rail.kbd_expand_tabs && self.focus == Focus::Tabs) || self.nav_rail.hover_expand_tabs)
    }

    /// Whether the Subgroups (`Groups`) flyout overlay is currently expanded over its compact rail.
    pub(crate) fn groups_flyout_open(&self, ctx: &egui::Context) -> bool {
        !self.blocking_modal_open()
            && self.mode == Mode::Edit
            && matches!(self.view, View::Tab(_))
            && self.groups_rail_mode(ctx) == RailMode::AutoExpand
            && ((self.nav_rail.kbd_expand_groups && self.focus == Focus::Groups)
                || self.nav_rail.hover_expand_groups
                || self.tabs_flyout_open(ctx))
    }

    /// Effective docked-compact state for Tabs (true in both `PinnedCollapsed` and `AutoExpand` so grid tracks never shift).
    #[cfg(test)]
    pub(crate) fn tabs_rail_collapsed(&self, ctx: &egui::Context) -> bool {
        !self.tabs_rail_docked_open(ctx)
    }

    /// Effective docked-compact state for Groups (true in both `PinnedCollapsed` and `AutoExpand` so grid tracks never shift).
    #[cfg(test)]
    pub(crate) fn groups_rail_collapsed(&self, ctx: &egui::Context) -> bool {
        !self.groups_rail_docked_open(ctx)
    }

    /// Explicit 3-mode switch for the left Menu (`Tabs`) column (`PinnedOpen`, `AutoExpand`, `PinnedCollapsed`).
    pub(crate) fn set_tabs_rail_mode(&mut self, ctx: &egui::Context, mode: RailMode) {
        self.prefs.tabs_rail_mode = Some(mode);
        self.nav_rail.kbd_expand_tabs = false;
        self.nav_rail.hover_expand_tabs = false;
        self.nav_rail.tabs_enter_at = None;
        self.nav_rail.tabs_leave_at = None;
        self.nav_rail.tabs_flyout_rect = None;
        self.nav_rail.show_collapsed_pill = false;
        self.reset_detail_auto_width(ctx);
        self.prefs.save();
    }

    /// Explicit 3-mode switch for the left Subgroups (`Groups`) column (`PinnedOpen`, `AutoExpand`, `PinnedCollapsed`).
    pub(crate) fn set_groups_rail_mode(&mut self, ctx: &egui::Context, mode: RailMode) {
        self.prefs.groups_rail_mode = Some(mode);
        self.nav_rail.kbd_expand_groups = false;
        self.nav_rail.hover_expand_groups = false;
        self.nav_rail.groups_enter_at = None;
        self.nav_rail.groups_leave_at = None;
        self.nav_rail.groups_flyout_rect = None;
        self.nav_rail.show_collapsed_pill = false;
        self.reset_detail_auto_width(ctx);
        self.prefs.save();
    }

    /// When the user has not manually dragged the Detail divider, clear egui's cached Detail panel width
    /// so Detail resizes proportionally to the new available space (capped at `640 pt`).
    fn reset_detail_auto_width(&self, ctx: &egui::Context) {
        if self.prefs.detail_width.is_none() {
            ctx.data_mut(|d| {
                d.remove::<egui::containers::panel::PanelState>(egui::Id::new("detail"));
            });
        }
    }

    /// Cached camera-wide natural width for the middle `Items` pane across all tabs & groups
    /// so auto-fit / double-clicking the right-pane divider fits the widest menu page without clipping or jumping.
    pub(crate) fn widest_middle_items_width(&self, ctx: &egui::Context) -> Option<f32> {
        self.doc.as_ref()?;
        let menu = self.menu_shown();
        let flat = self.prefs.flat_list;
        let show_hidden = self.expert_hidden_settings();
        let show_no_rec = self.prefs.show_no_record;
        let style = ctx.style();
        let btn_font = egui::TextStyle::Button.resolve(&style);
        let small_font = egui::TextStyle::Small.resolve(&style);
        let cache_key = (
            self.schema_gen,
            self.target,
            menu.clone(),
            flat,
            show_hidden,
            show_no_rec,
            (ctx.pixels_per_point() * 100.0) as i32,
            (btn_font.size * 10.0) as i32,
        );
        type CacheVal = (
            (u64, usize, Option<String>, bool, bool, bool, i32, i32),
            f32,
        );
        let cache_id = egui::Id::new("widest_middle_items_w_cache");
        if let Some((k, w)) = ctx.data(|d| d.get_temp::<CacheVal>(cache_id)) {
            if k == cache_key {
                return Some(w);
            }
        }
        let camera_layout = self.camera_layout();
        let rec_media_iq = camera_layout.then(|| self.cached_rec_media_iq()).flatten();
        let mut max_w = 340.0_f32;
        ctx.fonts(|f| {
            let text_w = |txt: &str, font: &egui::FontId| -> f32 {
                f.layout_no_wrap(txt.to_string(), font.clone(), Color32::WHITE).size().x
            };
            for bk in self.bar_keys(false, self.target, menu.as_deref(), "", false) {
                let BarKey::Tab(tab) = bk else { continue };
                for (gname, family, rows) in self.tab_groups_in(self.target, menu.as_deref(), &tab, "", false) {
                    if family {
                        continue;
                    }
                    if camera_layout {
                        let lines = self.cached_view_lines(&tab, &gname, &rows);
                        let def_names: Vec<String> = rows.iter().map(|r| self.def_of(&r[0]).name.clone()).collect();
                        let mut li = 0usize;
                        while li < lines.len() {
                            if let Some(entry) = detect_custom_entry(&lines, &rows, &def_names, rec_media_iq.as_ref(), li) {
                                let w = ROW_INDENT * entry.depth as f32 + text_w(&entry.label, &btn_font) + 210.0;
                                max_w = max_w.max(w);
                                li = entry.block.end_li().max(li + 1);
                                continue;
                            }
                            match &lines[li] {
                                Line::NoRecord { label, depth, .. } if show_no_rec && !self.is_memory_register_label(label) => {
                                    let w = ROW_INDENT * *depth as f32
                                        + text_w(label, &btn_font)
                                        + text_w(menu_rows::CAMERA_ONLY, &small_font)
                                        + 56.0;
                                    max_w = max_w.max(w);
                                }
                                Line::Heading { label, depth, .. } => {
                                    let w = ROW_INDENT * *depth as f32 + text_w(label, &btn_font) + 48.0;
                                    max_w = max_w.max(w);
                                }
                                Line::Row { index, depth } | Line::Screen { index, depth } => {
                                    let s0 = &rows[*index][0];
                                    if !show_hidden
                                        && (Self::is_af_registration_stored_data_row(s0)
                                            || self.is_internal_mode_row(s0, self.target))
                                    {
                                        li += 1;
                                        continue;
                                    }
                                    let is_scr = matches!(lines[li], Line::Screen { .. });
                                    let title = if is_scr {
                                        menu_rows::with_words(
                                            s0.row.last().map(String::as_str).unwrap_or(s0.name.as_str()),
                                            s0.row_words(s0.row.len().saturating_sub(1)),
                                        )
                                    } else {
                                        self.setting_title(s0)
                                    };
                                    let w = ROW_INDENT * *depth as f32 + 24.0 + text_w(&title, &btn_font) + 228.0;
                                    max_w = max_w.max(w);
                                }
                                Line::NoRecord { .. } | Line::More | Line::Mode(_) => {}
                            }
                            li += 1;
                        }
                    } else {
                        for r in &rows {
                            let s0 = &r[0];
                            if !show_hidden && s0.not_on_camera() {
                                continue;
                            }
                            let title = Self::flat_setting_name(&gname, s0);
                            let w = text_w(&title, &btn_font) + 236.0;
                            max_w = max_w.max(w);
                        }
                    }
                }
            }
        });
        let clamped = max_w.clamp(340.0, 620.0);
        ctx.data_mut(|d| d.insert_temp::<CacheVal>(cache_id, (cache_key, clamped)));
        Some(clamped)
    }

    /// Keep `PanelState("detail")` synced with `detail_panel_bounds_fit(avail, self.prefs.detail_width, widest_mid)`
    /// whenever the user is not actively dragging the splitter, preventing one-way ratcheting on resize/rails/tab switches.
    pub(crate) fn prepare_detail_panel_bounds(&mut self, ctx: &egui::Context, avail: f32) -> (egui::Id, f32, f32, f32) {
        let detail_id = egui::Id::new("detail");
        let fit_mid = self
            .nav_rail
            .detail_fit_to_mid
            .then(|| self.widest_middle_items_width(ctx))
            .flatten();
        let (def_w, min_w, max_w) = detail_panel_bounds_fit(avail, self.prefs.detail_width, fit_mid);
        let resize_id = detail_id.with("__resize");
        let dragging = ctx.is_being_dragged(resize_id);
        let sig = (
            avail.round() as i32,
            self.prefs.detail_width.map(|w| w.round() as i32),
            fit_mid.map(|w| w.round() as i32),
        );
        if !dragging {
            let state_drifted = ctx
                .data_mut(|d| d.get_persisted::<egui::containers::panel::PanelState>(detail_id))
                .is_some_and(|ps| (ps.rect.width() - def_w).abs() > 1.5);
            if self.nav_rail.last_detail_layout_sig != Some(sig) || state_drifted {
                self.nav_rail.last_detail_layout_sig = Some(sig);
                ctx.data_mut(|d| {
                    d.remove::<egui::containers::panel::PanelState>(detail_id);
                });
            }
        }
        (detail_id, def_w, min_w, max_w)
    }

    /// Handle splitter double-click auto-fit and `>= 2 pt` drag threshold persistence for the right `Detail` pane.
    pub(crate) fn sync_detail_panel_after_show(&mut self, ctx: &egui::Context, detail_id: egui::Id, rect_w: f32, detail_min_w: f32) {
        let Some(r) = ctx.read_response(detail_id.with("__resize")) else { return };
        if crate::window::widgets::splitter_double_clicked(ctx, r.rect) {
            self.prefs.detail_width = None;
            self.nav_rail.detail_fit_to_mid = true;
            self.nav_rail.last_detail_layout_sig = None;
            self.nav_rail.detail_drag_origin_w = None;
            ctx.data_mut(|d| {
                d.remove::<egui::containers::panel::PanelState>(detail_id);
            });
            self.window_changed = Some(std::time::Instant::now());
            ctx.request_repaint();
            return;
        }
        if r.drag_started() {
            self.nav_rail.detail_drag_origin_w = Some(rect_w);
        }
        if r.dragged() || r.drag_stopped() {
            let w = rect_w.round();
            let moved = self
                .nav_rail
                .detail_drag_origin_w
                .map_or(r.drag_delta().x.abs() >= 1.0, |w0| (rect_w - w0).abs() >= 2.0 || r.drag_delta().x.abs() >= 1.0);
            if moved && w >= detail_min_w.floor() && self.prefs.detail_width != Some(w) {
                self.prefs.detail_width = Some(w);
                self.nav_rail.detail_fit_to_mid = false;
                self.nav_rail.last_detail_layout_sig = None;
                self.window_changed = Some(std::time::Instant::now());
            }
            if r.drag_stopped() {
                self.nav_rail.detail_drag_origin_w = None;
            }
        }
        r.on_hover_text("Drag to resize · Double-click to auto-fit widest menu pane");
    }

    /// Toggle the left Menu (`Tabs`) column between `PinnedOpen` and `PinnedCollapsed` (`Cmd/Ctrl+\`).
    pub(crate) fn toggle_tabs_rail(&mut self, ctx: &egui::Context) {
        let next = if self.tabs_rail_docked_open(ctx) {
            RailMode::PinnedCollapsed
        } else {
            RailMode::PinnedOpen
        };
        self.set_tabs_rail_mode(ctx, next);
    }

    /// Toggle the left Subgroups (`Groups`) column between `PinnedOpen` and `PinnedCollapsed` (`Cmd/Ctrl+Shift+\`).
    pub(crate) fn toggle_groups_rail(&mut self, ctx: &egui::Context) {
        let next = if self.groups_rail_docked_open(ctx) {
            RailMode::PinnedCollapsed
        } else {
            RailMode::PinnedOpen
        };
        self.set_groups_rail_mode(ctx, next);
    }

    /// Maintain `AutoExpand` keyboard & 200 ms hover-to-expand flyout state (250 ms exit grace) and proportional
    /// auto-Detail resizing on viewport resize. Opening `Menu` holds `Subgroups` open side-by-side beside it.
    pub(crate) fn update_nav_rail_state(&mut self, ctx: &egui::Context, show_left_nav: bool) {
        let vw = ctx.screen_rect().width();
        if let Some(prev) = self.nav_rail.last_viewport_w {
            if (vw - prev).abs() > 1.0 {
                self.reset_detail_auto_width(ctx);
            }
        }
        self.nav_rail.last_viewport_w = Some(vw);

        if !show_left_nav || self.blocking_modal_open() {
            self.nav_rail.clear_temp();
            return;
        }
        let tabs_mode = self.tabs_rail_mode(ctx);
        let groups_mode = self.groups_rail_mode(ctx);
        if tabs_mode != RailMode::AutoExpand || self.focus != Focus::Tabs {
            self.nav_rail.kbd_expand_tabs = false;
        }
        if groups_mode != RailMode::AutoExpand || self.focus != Focus::Groups {
            self.nav_rail.kbd_expand_groups = false;
        }
        let now = ctx.input(|i| i.time);
        let raw_pos = ctx.input(|i| i.pointer.hover_pos());
        let saw_pointer_move = ctx.input(|i| {
            i.events.iter().any(|e| matches!(e, egui::Event::PointerMoved(_)))
        });
        if saw_pointer_move {
            if let Some(p) = raw_pos {
                if self.nav_rail.last_hover_pos.is_none_or(|prev| (p - prev).length_sq() > 0.25) {
                    self.nav_rail.hover_suppressed_until_move = false;
                }
            }
        }
        self.nav_rail.last_hover_pos = raw_pos;
        let pos = (!self.nav_rail.hover_suppressed_until_move)
            .then_some(raw_pos)
            .flatten()
            .filter(|&p| !self.pointer_over_floating_window(ctx, p));
        let popup_open = ctx.memory(|m| m.any_popup_open());
        let step_hover = |auto_mode: bool,
                          enter_rect: Option<egui::Rect>,
                          keep_rect: Option<egui::Rect>,
                          expanded: &mut bool,
                          enter_at: &mut Option<f64>,
                          leave_at: &mut Option<f64>| {
            if !auto_mode {
                *expanded = false;
                *enter_at = None;
                *leave_at = None;
                return;
            }
            let over = if *expanded {
                pos.is_some_and(|p| keep_rect.is_some_and(|r| r.contains(p))) || popup_open
            } else {
                pos.is_some_and(|p| enter_rect.is_some_and(|r| r.contains(p)))
            };
            if over {
                *leave_at = None;
                if !*expanded {
                    let start = *enter_at.get_or_insert(now);
                    if now - start >= NAV_RAIL_HOVER_OPEN_S {
                        *expanded = true;
                    } else {
                        ctx.request_repaint_after(std::time::Duration::from_millis(40));
                    }
                }
            } else {
                *enter_at = None;
                if *expanded {
                    let left = *leave_at.get_or_insert(now);
                    if now - left >= NAV_RAIL_HOVER_CLOSE_S {
                        *expanded = false;
                        *leave_at = None;
                    } else {
                        ctx.request_repaint_after(std::time::Duration::from_millis(40));
                    }
                }
            }
        };
        let union_rects = |rects: &[Option<egui::Rect>]| -> Option<egui::Rect> {
            rects.iter().copied().flatten().reduce(|a, b| a.union(b))
        };
        let tabs_auto = tabs_mode == RailMode::AutoExpand;
        let has_side_groups = self.mode == Mode::Edit && matches!(self.view, View::Tab(_));
        let groups_auto = groups_mode == RailMode::AutoExpand && has_side_groups;
        let tabs_keep = if has_side_groups {
            union_rects(&[
                self.nav_rail.tabs_rect,
                self.nav_rail.tabs_flyout_rect,
                self.nav_rail.groups_flyout_rect,
                self.nav_rail.groups_rect,
            ])
        } else {
            union_rects(&[self.nav_rail.tabs_rect, self.nav_rail.tabs_flyout_rect])
        };
        let groups_keep = union_rects(&[self.nav_rail.groups_rect, self.nav_rail.groups_flyout_rect]);
        let prev_hover_tabs = self.nav_rail.hover_expand_tabs;
        let prev_hover_groups = self.nav_rail.hover_expand_groups;
        step_hover(
            tabs_auto,
            self.nav_rail.tabs_rect,
            tabs_keep,
            &mut self.nav_rail.hover_expand_tabs,
            &mut self.nav_rail.tabs_enter_at,
            &mut self.nav_rail.tabs_leave_at,
        );
        step_hover(
            groups_auto,
            self.nav_rail.groups_rect,
            groups_keep,
            &mut self.nav_rail.hover_expand_groups,
            &mut self.nav_rail.groups_enter_at,
            &mut self.nav_rail.groups_leave_at,
        );
        if !prev_hover_tabs && self.nav_rail.hover_expand_tabs {
            self.nav_rail.kbd_expand_tabs = false;
            self.nav_rail.hover_saved_focus.get_or_insert(self.focus);
            self.focus = Focus::Tabs;
        } else if !prev_hover_groups && self.nav_rail.hover_expand_groups && !self.nav_rail.hover_expand_tabs {
            self.nav_rail.kbd_expand_groups = false;
            self.nav_rail.hover_saved_focus.get_or_insert(self.focus);
            self.focus = Focus::Groups;
        } else if (prev_hover_tabs || prev_hover_groups)
            && !self.nav_rail.hover_expand_tabs
            && !self.nav_rail.hover_expand_groups
            && !self.nav_rail.kbd_expand_tabs
            && !self.nav_rail.kbd_expand_groups
        {
            if let Some(prev) = self.nav_rail.hover_saved_focus.take() {
                self.focus = prev;
            }
        }
        if self.rail_responsive_push(ctx) {
            let sig_now = (self.tabs_inline_open(ctx), self.groups_inline_open(ctx));
            let sig_id = egui::Id::new("camset_inline_rail_sig");
            let sig_prev = ctx.data(|d| d.get_temp::<(bool, bool)>(sig_id));
            if sig_prev != Some(sig_now) {
                ctx.data_mut(|d| d.insert_temp(sig_id, sig_now));
                self.reset_detail_auto_width(ctx);
            }
        }
    }

    /// Paint zero-shift foreground flyout overlays when either left rail is in `AutoExpand` mode and active.
    /// When `Menu` (`Tabs`) opens, `Subgroups` (`Groups`) projects right beside `Menu`'s right edge so both panes remain visible side-by-side.
    pub(crate) fn draw_rail_flyouts(&mut self, ctx: &egui::Context) {
        if self.rail_responsive_push(ctx) {
            return;
        }
        self.nav_rail.tabs_flyout_rect = None;
        self.nav_rail.groups_flyout_rect = None;
        let has_side_groups = self.mode == Mode::Edit
            && matches!(self.view, View::Tab(_))
            && self.nav_rail.groups_rect.is_some();
        if self.tabs_flyout_open(ctx) {
            if let Some(rail_rect) = self.nav_rail.tabs_rect {
                let v = ctx.style().visuals.clone();
                let area_resp = egui::Area::new(egui::Id::new("tabs_flyout"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(rail_rect.min)
                    .show(ctx, |ui| {
                        let mut frame = egui::Frame::new()
                            .fill(v.panel_fill)
                            .inner_margin(egui::Margin { left: 10, right: 8, top: 8, bottom: 6 });
                        if !has_side_groups {
                            frame = frame.shadow(v.popup_shadow);
                        }
                        frame.show(ui, |ui| {
                            ui.set_width(182.0);
                            ui.set_min_height((rail_rect.height() - 14.0).max(120.0));
                            ui.set_max_height((rail_rect.height() - 14.0).max(120.0));
                            match self.mode {
                                Mode::Edit => self.side_bar(ui),
                                Mode::Compare => self.compare_side_bar(ui),
                            }
                        });
                    });
                let rect = area_resp.response.rect;
                ctx.layer_painter(area_resp.response.layer_id).rect_stroke(
                    rect,
                    0.0,
                    egui::Stroke::new(1.0_f32, v.window_stroke.color),
                    egui::StrokeKind::Inside,
                );
                self.nav_rail.tabs_flyout_rect = Some(rect);
            }
        }
        if self.mode == Mode::Edit {
            if let (View::Tab(tab), Some(rail_rect)) = (self.view.clone(), self.nav_rail.groups_rect) {
                let tabs_open = self.nav_rail.tabs_flyout_rect.is_some();
                let fly_pos = match self.nav_rail.tabs_flyout_rect {
                    Some(tf) => egui::pos2(tf.right(), rail_rect.min.y),
                    None => rail_rect.min,
                };
                if self.groups_flyout_open(ctx) || (tabs_open && self.groups_rail_docked_open(ctx)) {
                    let groups = self.tab_groups(&tab);
                    let mut pick_group = None;
                    let mut focus_groups = false;
                    let mut next_mode = None;
                    let v = ctx.style().visuals.clone();
                    let inner_w = if self.groups_rail_docked_open(ctx) {
                        (rail_rect.width() - 15.0).max(205.0)
                    } else {
                        205.0
                    };
                    let area_resp = egui::Area::new(egui::Id::new("groups_flyout"))
                        .order(egui::Order::Foreground)
                        .fixed_pos(fly_pos)
                        .show(ctx, |ui| {
                            let frame = egui::Frame::new()
                                .fill(v.panel_fill)
                                .shadow(v.popup_shadow)
                                .inner_margin(egui::Margin { left: 7, right: 8, top: 0, bottom: 6 });
                            frame.show(ui, |ui| {
                                ui.set_width(inner_w);
                                ui.set_min_height((rail_rect.height() - 6.0).max(120.0));
                                ui.set_max_height((rail_rect.height() - 6.0).max(120.0));
                                self.menu_group_rail_inner(ui, &tab, &groups, &mut pick_group, &mut focus_groups, &mut next_mode);
                            });
                        });
                    let rect = area_resp.response.rect;
                    ctx.layer_painter(area_resp.response.layer_id).rect_stroke(
                        rect,
                        0.0,
                        egui::Stroke::new(1.0_f32, v.window_stroke.color),
                        egui::StrokeKind::Inside,
                    );
                    self.nav_rail.groups_flyout_rect = Some(rect);
                    if let Some(m) = next_mode {
                        self.set_groups_rail_mode(ctx, m);
                    }
                    if focus_groups {
                        self.focus = Focus::Groups;
                        self.item_strip = None;
                        self.items_has_grid_row.set(false);
                    }
                    if let Some(g) = pick_group {
                        self.sub_view = None;
                        self.item_strip = None;
                        self.items_has_grid_row.set(false);
                        self.select(None, Some(g), None);
                        if !self.nav_rail.hover_expand_tabs && !self.nav_rail.hover_expand_groups {
                            self.focus = Focus::Items;
                            self.nav_rail.kbd_expand_groups = false;
                        }
                    }
                } else if tabs_open && self.groups_rail_mode(ctx) == RailMode::PinnedCollapsed {
                    let groups = self.tab_groups(&tab);
                    let mut pick_group = None;
                    let mut focus_groups = false;
                    let mut next_mode = None;
                    let v = ctx.style().visuals.clone();
                    let area_resp = egui::Area::new(egui::Id::new("groups_compact_flyout"))
                        .order(egui::Order::Foreground)
                        .fixed_pos(fly_pos)
                        .show(ctx, |ui| {
                            let frame = egui::Frame::new()
                                .fill(v.panel_fill)
                                .shadow(v.popup_shadow)
                                .inner_margin(egui::Margin { left: 7, right: 7, top: 0, bottom: 6 });
                            frame.show(ui, |ui| {
                                ui.set_width(28.0);
                                ui.set_min_height((rail_rect.height() - 6.0).max(120.0));
                                ui.set_max_height((rail_rect.height() - 6.0).max(120.0));
                                self.compact_groups_rail(ui, &tab, &groups, &mut pick_group, &mut focus_groups, &mut next_mode);
                            });
                        });
                    let rect = area_resp.response.rect;
                    ctx.layer_painter(area_resp.response.layer_id).rect_stroke(
                        rect,
                        0.0,
                        egui::Stroke::new(1.0_f32, v.window_stroke.color),
                        egui::StrokeKind::Inside,
                    );
                    self.nav_rail.groups_flyout_rect = Some(rect);
                    if let Some(m) = next_mode {
                        self.set_groups_rail_mode(ctx, m);
                    }
                    if focus_groups {
                        self.focus = Focus::Groups;
                        self.item_strip = None;
                        self.items_has_grid_row.set(false);
                    }
                    if let Some(g) = pick_group {
                        self.sub_view = None;
                        self.item_strip = None;
                        self.items_has_grid_row.set(false);
                        self.select(None, Some(g), None);
                        if !self.nav_rail.hover_expand_tabs && !self.nav_rail.hover_expand_groups {
                            self.focus = Focus::Items;
                        }
                    }
                }
            }
        }
    }

    /// Paint non-interactive tooltip pills beside keyboard-focused tiles when a rail is locked in `PinnedCollapsed`.
    pub(crate) fn draw_collapsed_rail_pills(&self, ctx: &egui::Context) {
        if !self.nav_rail.show_collapsed_pill || self.blocking_modal_open() {
            return;
        }
        let paint_pill = |id: &str, tile_rect: egui::Rect, rail_right: f32, label: &str| {
            let v = ctx.style().visuals.clone();
            egui::Area::new(egui::Id::new(id))
                .order(egui::Order::Tooltip)
                .interactable(false)
                .fixed_pos(egui::pos2(rail_right + 6.0, tile_rect.center().y - 11.0))
                .show(ctx, |ui| {
                    egui::Frame::new()
                        .fill(tone::raised(&v))
                        .stroke(egui::Stroke::new(1.0_f32, v.window_stroke.color))
                        .shadow(v.popup_shadow)
                        .corner_radius(2.0)
                        .inner_margin(egui::Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.add(egui::Label::new(RichText::new(label).small().strong().color(v.strong_text_color())).wrap_mode(egui::TextWrapMode::Extend));
                        });
                });
        };
        if self.tabs_rail_mode(ctx) == RailMode::PinnedCollapsed && self.focus == Focus::Tabs {
            if let (Some((tr, lbl)), Some(rr)) = (&self.nav_rail.collapsed_tabs_pill, self.nav_rail.tabs_rect) {
                paint_pill("tabs_collapsed_pill", *tr, rr.right(), lbl);
            }
        }
        if self.groups_rail_mode(ctx) == RailMode::PinnedCollapsed && self.focus == Focus::Groups {
            if let (Some((gr, lbl)), Some(rr)) = (&self.nav_rail.collapsed_groups_pill, self.nav_rail.groups_rect) {
                paint_pill("groups_collapsed_pill", *gr, rr.right(), lbl);
            }
        }
    }
}

/// Clean-room geometric vector icon categories for the compact Sony-style Tabs rail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RailIcon {
    Sliders,
    Home,
    Star,
    CameraStill,
    CameraMovie,
    Exposure,
    Focus,
    Playback,
    Network,
    Setup,
    Memories,
    Edits,
    Ftp,
    Records,
}

fn mix_rgb(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| ((x as f32) * (1.0 - t) + (y as f32) * t).round().clamp(0.0, 255.0) as u8;
    egui::Color32::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}

/// Ensure vivid active tile/badge fills maintain strong white-icon / white-digit contrast (e.g. Setup gold).
fn active_rail_fill(c: egui::Color32) -> egui::Color32 {
    let lum = 0.299 * (c.r() as f32) + 0.587 * (c.g() as f32) + 0.114 * (c.b() as f32);
    if lum > 124.0 {
        let k = 124.0 / lum;
        egui::Color32::from_rgb(
            ((c.r() as f32) * k).round() as u8,
            ((c.g() as f32) * k).round() as u8,
            ((c.b() as f32) * k).round() as u8,
        )
    } else {
        c
    }
}

fn rail_surface_colors(
    v: &egui::Visuals,
    base_col: egui::Color32,
    selected: bool,
    hovered: bool,
) -> (egui::Color32, egui::Color32, egui::Stroke) {
    let vivid = active_rail_fill(base_col);
    if selected {
        return (
            vivid,
            egui::Color32::WHITE,
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 92)),
        );
    }
    let panel = tone::raised(v);
    let (fill_t, line_t) = if v.dark_mode {
        if hovered { (0.42, 0.60) } else { (0.27, 0.38) }
    } else if hovered {
        (0.26, 0.48)
    } else {
        (0.16, 0.30)
    };
    let fill = mix_rgb(panel, base_col, fill_t);
    let fg = if v.dark_mode {
        if hovered { egui::Color32::WHITE } else { egui::Color32::from_rgb(232, 236, 242) }
    } else {
        mix_rgb(v.strong_text_color(), vivid, 0.42)
    };
    let stroke = egui::Stroke::new(1.0_f32, mix_rgb(panel, base_col, line_t));
    (fill, fg, stroke)
}

/// Sony Soft · Set B exact 8-bit HDMI active/inactive surface palette for a left-menu icon tile.
/// Returns `(tile_fill, icon_fg, border_stroke)`. Falls back to `rail_surface_colors` if a non-Sony custom color is needed.
fn sony_rail_surface_colors(
    v: &egui::Visuals,
    icon: RailIcon,
    _base_col: egui::Color32,
    selected: bool,
    hovered: bool,
) -> (egui::Color32, egui::Color32, egui::Stroke) {
    let rgb = egui::Color32::from_rgb;
    // (active_bg, active_fg, dark_in_bg, dark_in_fg, dark_hov_bg, dark_hov_fg, light_in_bg, light_in_fg, light_hov_bg)
    let (act_bg, act_fg, d_bg, d_fg, d_hov, d_hfg, l_bg, l_fg, l_hov) = match icon {
        RailIcon::Home => (
            rgb(0xf0, 0xee, 0xef), rgb(0x00, 0x00, 0x00),
            rgb(0x53, 0x53, 0x53), rgb(0x00, 0x00, 0x00),
            rgb(0x66, 0x66, 0x66), rgb(0x00, 0x00, 0x00),
            rgb(0xd4, 0xd6, 0xda), rgb(0x11, 0x13, 0x17),
            rgb(0xc5, 0xc8, 0xce),
        ),
        RailIcon::Star => (
            rgb(0x75, 0x75, 0x75), egui::Color32::WHITE,
            rgb(0x23, 0x23, 0x23), rgb(0x9a, 0x9a, 0x9a),
            rgb(0x36, 0x36, 0x36), rgb(0xe8, 0xec, 0xf2),
            rgb(0xe4, 0xe4, 0xe6), rgb(0x4a, 0x4a, 0x4e),
            rgb(0xd6, 0xd6, 0xda),
        ),
        RailIcon::CameraStill | RailIcon::CameraMovie => (
            rgb(0xca, 0x0c, 0x35), egui::Color32::WHITE,
            rgb(0x44, 0x0b, 0x12), rgb(0xc4, 0xad, 0xb2),
            rgb(0x63, 0x11, 0x1c), rgb(0xf5, 0xe6, 0xe9),
            rgb(0xf8, 0xdc, 0xe2), rgb(0x9e, 0x09, 0x29),
            rgb(0xf2, 0xc6, 0xd0),
        ),
        RailIcon::Exposure => (
            rgb(0xd1, 0x2c, 0x97), egui::Color32::WHITE,
            rgb(0x44, 0x08, 0x35), rgb(0xc4, 0xac, 0xbf),
            rgb(0x64, 0x10, 0x4e), rgb(0xf5, 0xe6, 0xf1),
            rgb(0xf8, 0xdd, 0xef), rgb(0xa3, 0x1e, 0x74),
            rgb(0xf0, 0xc4, 0xe2),
        ),
        RailIcon::Focus => (
            rgb(0x90, 0x1b, 0xd8), egui::Color32::WHITE,
            rgb(0x35, 0x09, 0x48), rgb(0xbd, 0xae, 0xd0),
            rgb(0x4f, 0x10, 0x6a), rgb(0xef, 0xe8, 0xf6),
            rgb(0xee, 0xdc, 0xfb), rgb(0x70, 0x14, 0xaa),
            rgb(0xe2, 0xc3, 0xf7),
        ),
        RailIcon::Playback => (
            rgb(0x08, 0x71, 0xea), egui::Color32::WHITE,
            rgb(0x02, 0x25, 0x48), rgb(0xa2, 0xb9, 0xcc),
            rgb(0x06, 0x3b, 0x6e), rgb(0xe6, 0xf0, 0xf8),
            rgb(0xdb, 0xea, 0xfe), rgb(0x06, 0x56, 0xb5),
            rgb(0xc3, 0xdc, 0xfb),
        ),
        RailIcon::Network => (
            rgb(0x1a, 0xa8, 0x37), egui::Color32::WHITE,
            rgb(0x14, 0x3d, 0x12), rgb(0xa2, 0xc1, 0xa6),
            rgb(0x1f, 0x59, 0x1c), rgb(0xe6, 0xf5, 0xe8),
            rgb(0xdc, 0xfc, 0xe7), rgb(0x12, 0x7d, 0x28),
            rgb(0xc2, 0xf4, 0xd3),
        ),
        RailIcon::Setup => (
            rgb(0x94, 0x7a, 0x02), egui::Color32::WHITE,
            rgb(0x35, 0x24, 0x00), rgb(0xbf, 0xb1, 0x96),
            rgb(0x52, 0x38, 0x04), rgb(0xf5, 0xee, 0xe0),
            rgb(0xfe, 0xf3, 0xc7), rgb(0x78, 0x62, 0x02),
            rgb(0xfa, 0xe6, 0xa0),
        ),
        RailIcon::Sliders | RailIcon::Memories | RailIcon::Edits | RailIcon::Ftp | RailIcon::Records => (
            rgb(0x55, 0x5c, 0x68), egui::Color32::WHITE,
            rgb(0x26, 0x29, 0x30), rgb(0xa8, 0xb0, 0xbc),
            rgb(0x35, 0x39, 0x44), rgb(0xe8, 0xec, 0xf2),
            rgb(0xe6, 0xe8, 0xec), rgb(0x47, 0x4d, 0x59),
            rgb(0xd7, 0xdc, 0xe3),
        ),
    };
    if selected {
        let border_col = if icon == RailIcon::Home && !v.dark_mode {
            egui::Color32::from_rgba_unmultiplied(15, 23, 42, 64)
        } else {
            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 82)
        };
        return (act_bg, act_fg, egui::Stroke::new(1.0_f32, border_col));
    }
    if v.dark_mode {
        let (fill, fg) = if hovered { (d_hov, d_hfg) } else { (d_bg, d_fg) };
        (fill, fg, egui::Stroke::NONE)
    } else {
        let fill = if hovered { l_hov } else { l_bg };
        (fill, l_fg, egui::Stroke::NONE)
    }
}

/// Paints a Set B solid/knockout vector glyph on a 20×20 coordinate grid centered at `c`
/// (coordinates offset by -10 from SVG space so Desktop, Web, and Proof Viewer match pixel-for-pixel).
fn paint_rail_icon_scaled(
    painter: &egui::Painter,
    c: egui::Pos2,
    icon: RailIcon,
    fg: egui::Color32,
    bg: egui::Color32,
    scale: f32,
) {
    use std::f32::consts::PI;
    let s = scale;
    let pt = |x: f32, y: f32| egui::pos2(c.x + (x - 10.0) * s, c.y + (y - 10.0) * s);
    let r = |x0: f32, y0: f32, x1: f32, y1: f32| egui::Rect::from_min_max(pt(x0, y0), pt(x1, y1));
    let arc_pts = |cx: f32, cy: f32, rad: f32, a0_deg: f32, a1_deg: f32, steps: usize| -> Vec<egui::Pos2> {
        (0..=steps)
            .map(|k| {
                let t = (a0_deg + (a1_deg - a0_deg) * (k as f32 / steps as f32)).to_radians();
                pt(cx + rad * t.cos(), cy + rad * t.sin())
            })
            .collect()
    };
    let fill_poly = |pts: Vec<egui::Pos2>, col: egui::Color32| {
        painter.add(egui::Shape::convex_polygon(pts, col, egui::Stroke::NONE));
    };
    match icon {
        RailIcon::Sliders => {
            for (y, kx) in [(7.0_f32, 7.4_f32), (13.0_f32, 12.6_f32)] {
                painter.rect_filled(r(3.6, y - 0.85, 16.4, y + 0.85), (0.45_f32 * s).max(0.4), fg);
                let kp = pt(kx, y);
                painter.circle_filled(kp, 2.75_f32 * s, bg);
                painter.circle_filled(kp, (1.85_f32 * s).max(1.4), fg);
            }
        }
        RailIcon::Home => {
            // Solid house silhouette (roof triangle + walls rectangle) with knockout doorway
            fill_poly(vec![pt(10.0, 3.0), pt(17.2, 9.6), pt(2.8, 9.6)], fg);
            painter.rect_filled(r(4.8, 9.5, 15.2, 16.8), (0.55_f32 * s).max(0.45), fg);
            painter.rect_filled(r(8.3, 11.8, 11.7, 17.0), (0.4_f32 * s).max(0.35), bg);
        }
        RailIcon::Star => {
            // Solid 5-point star (decomposed into center pentagon + 5 outer triangles for convexity)
            let cy = 10.35_f32;
            let outer: Vec<egui::Pos2> = (0..5)
                .map(|k| {
                    let a = -PI / 2.0 + (k as f32) * (2.0 * PI / 5.0);
                    pt(10.0 + 7.0 * a.cos(), cy + 7.0 * a.sin())
                })
                .collect();
            let inner: Vec<egui::Pos2> = (0..5)
                .map(|k| {
                    let a = -PI / 2.0 + (k as f32) * (2.0 * PI / 5.0) + PI / 5.0;
                    pt(10.0 + 3.25 * a.cos(), cy + 3.25 * a.sin())
                })
                .collect();
            fill_poly(inner.clone(), fg);
            for k in 0..5 {
                let prev = inner[(k + 4) % 5];
                let next = inner[k];
                fill_poly(vec![prev, outer[k], next], fg);
            }
        }
        RailIcon::CameraStill => {
            painter.rect_filled(r(3.2, 6.2, 16.8, 15.8), (1.0_f32 * s).max(0.8), fg);
            fill_poly(vec![pt(6.7, 6.4), pt(7.9, 4.1), pt(12.1, 4.1), pt(13.3, 6.4)], fg);
            let lens = pt(10.0, 11.0);
            painter.circle_filled(lens, 3.15_f32 * s, bg);
            painter.circle_filled(lens, 1.55_f32 * s, fg);
            painter.circle_filled(pt(14.8, 8.2), 0.8_f32 * s, bg);
        }
        RailIcon::CameraMovie => {
            painter.rect_filled(r(2.9, 5.7, 12.2, 14.3), (1.0_f32 * s).max(0.8), fg);
            fill_poly(vec![pt(12.4, 8.6), pt(17.1, 5.9), pt(17.1, 14.1), pt(12.4, 11.4)], fg);
            painter.circle_filled(pt(6.0, 8.7), 1.4_f32 * s, bg);
            painter.line_segment([pt(12.25, 6.6), pt(12.25, 13.4)], egui::Stroke::new((0.95_f32 * s).max(0.8), bg));
        }
        RailIcon::Exposure => {
            // Slightly eased ~60% fill so optical weight matches curved icons beside it
            let box_r = r(4.3, 4.3, 15.7, 15.7);
            let st = egui::Stroke::new((1.35_f32 * s).max(1.1), fg);
            painter.rect_filled(box_r, (0.85_f32 * s).max(0.7), bg);
            // Top-left solid triangle
            fill_poly(vec![pt(4.5, 4.5), pt(15.5, 4.5), pt(4.5, 15.5)], fg);
            painter.rect_stroke(box_r, (0.85_f32 * s).max(0.7), st, egui::StrokeKind::Inside);
            let plus_sw = egui::Stroke::new((1.35_f32 * s).max(1.05), bg);
            let minus_sw = egui::Stroke::new((1.35_f32 * s).max(1.05), fg);
            painter.line_segment([pt(5.9, 7.6), pt(9.2, 7.6)], plus_sw);
            painter.line_segment([pt(7.55, 5.95), pt(7.55, 9.25)], plus_sw);
            painter.line_segment([pt(10.8, 12.7), pt(14.1, 12.7)], minus_sw);
        }
        RailIcon::Focus => {
            let st = egui::Stroke::new((1.75_f32 * s).max(1.3), fg);
            let (x0, x1, y0, y1, arm) = (3.4_f32, 16.6_f32, 4.6_f32, 15.4_f32, 3.1_f32);
            for pts in [
                vec![pt(x0, y0 + arm), pt(x0, y0), pt(x0 + arm, y0)],
                vec![pt(x1 - arm, y0), pt(x1, y0), pt(x1, y0 + arm)],
                vec![pt(x0, y1 - arm), pt(x0, y1), pt(x0 + arm, y1)],
                vec![pt(x1 - arm, y1), pt(x1, y1), pt(x1, y1 - arm)],
            ] {
                painter.add(egui::epaint::PathShape::line(pts, st));
            }
            painter.circle_filled(pt(10.0, 10.0), 2.55_f32 * s, fg);
        }
        RailIcon::Playback => {
            let pts = vec![pt(7.2, 5.0), pt(15.5, 10.0), pt(7.2, 15.0)];
            painter.add(egui::Shape::convex_polygon(pts, fg, egui::Stroke::new((1.0_f32 * s).max(0.8), fg)));
        }
        RailIcon::Network => {
            // Crisp 2-arc Wi-Fi broadcast fan + solid center dot
            let st = egui::Stroke::new((1.65_f32 * s).max(1.25), fg);
            painter.add(egui::epaint::PathShape::line(arc_pts(10.0, 14.3, 8.7, 224.0, 316.0, 14), st));
            painter.add(egui::epaint::PathShape::line(arc_pts(10.0, 14.3, 5.3, 222.0, 318.0, 12), st));
            painter.circle_filled(pt(10.0, 14.2), 1.75_f32 * s, fg);
        }
        RailIcon::Setup => {
            let handle_st = egui::Stroke::new((1.55_f32 * s).max(1.2), fg);
            painter.add(egui::epaint::PathShape::line(
                vec![pt(7.5, 7.1), pt(7.5, 4.3), pt(12.5, 4.3), pt(12.5, 7.1)],
                handle_st,
            ));
            painter.rect_filled(r(3.2, 6.9, 16.8, 15.8), (0.9_f32 * s).max(0.75), fg);
            painter.line_segment([pt(3.2, 10.9), pt(16.8, 10.9)], egui::Stroke::new((1.2_f32 * s).max(0.95), bg));
            painter.rect_filled(r(8.65, 9.45, 11.35, 12.35), (0.4_f32 * s).max(0.35), bg);
        }
        RailIcon::Memories => {
            // Solid SD card silhouette with 3 knockout contact pin slots
            fill_poly(vec![pt(4.9, 3.6), pt(12.0, 3.6), pt(15.1, 6.7), pt(15.1, 16.3), pt(4.9, 16.3)], fg);
            painter.rect_filled(r(6.8, 5.5, 8.15, 8.6), (0.35_f32 * s).max(0.3), bg);
            painter.rect_filled(r(9.1, 5.5, 10.45, 8.6), (0.35_f32 * s).max(0.3), bg);
            painter.rect_filled(r(11.4, 6.4, 12.75, 8.6), (0.35_f32 * s).max(0.3), bg);
        }
        RailIcon::Edits => {
            fill_poly(vec![pt(12.6, 3.7), pt(16.3, 7.4), pt(8.7, 15.0), pt(5.0, 11.3)], fg);
            painter.line_segment([pt(11.1, 5.2), pt(14.8, 8.9)], egui::Stroke::new((1.05_f32 * s).max(0.85), bg));
            fill_poly(vec![pt(4.5, 11.9), pt(8.1, 15.5), pt(3.7, 16.3)], fg);
            painter.line_segment([pt(10.5, 16.0), pt(16.2, 16.0)], egui::Stroke::new((1.45_f32 * s).max(1.15), fg));
        }
        RailIcon::Ftp => {
            // Solid folder silhouette (top-left tab + crisp body) with knockout upward transfer arrow
            fill_poly(
                vec![pt(3.0, 7.0), pt(3.0, 4.8), pt(3.6, 4.2), pt(8.1, 4.2), pt(9.7, 6.3), pt(9.7, 7.0)],
                fg,
            );
            painter.rect_filled(r(3.0, 6.2, 17.0, 15.8), (0.9_f32 * s).max(0.75), fg);
            fill_poly(vec![pt(10.0, 7.5), pt(13.1, 10.8), pt(6.9, 10.8)], bg);
            painter.rect_filled(r(9.05, 10.4, 10.95, 14.2), (0.25_f32 * s).max(0.2), bg);
        }
        RailIcon::Records => {
            // Tightened width (x=4.4..15.6) to balance visual weight with surrounding icons
            for (y, nx) in [(4.4_f32, 7.3_f32), (8.6_f32, 11.9_f32), (12.8_f32, 9.2_f32)] {
                painter.rect_filled(r(4.4, y, 15.6, y + 2.85), (0.55_f32 * s).max(0.45), fg);
                painter.rect_filled(r(nx, y, nx + 1.15, y + 2.85), 0.0, bg);
            }
        }
    }
}

fn paint_rail_icon(painter: &egui::Painter, c: egui::Pos2, icon: RailIcon, fg: egui::Color32, bg: egui::Color32) {
    // 28x28 square tile in both collapsed and expanded states -> scale 1.4 (= 28/20), ~68% fill
    paint_rail_icon_scaled(painter, c, icon, fg, bg, 1.4);
}

impl App {
    pub(crate) fn tab_rail_icon_and_color(&self, key: &BarKey, label: &str, entry_color: Option<egui::Color32>) -> (RailIcon, egui::Color32) {
        let slate_main = egui::Color32::from_rgb(112, 120, 134);
        let slate_util = egui::Color32::from_rgb(98, 108, 124);
        let is_movie_menu = self
            .menu_shown()
            .is_some_and(|m| m.eq_ignore_ascii_case("Movie") || m.eq_ignore_ascii_case("S&Q"));
        match key {
            BarKey::All => (RailIcon::Sliders, slate_util),
            BarKey::Main => (RailIcon::Home, entry_color.unwrap_or(slate_main)),
            BarKey::MyMenu => (RailIcon::Star, entry_color.unwrap_or(egui::Color32::from_rgb(104, 108, 118))),
            BarKey::Tab(t) => {
                let low = t.to_ascii_lowercase();
                let icon = if low.contains("shoot") || low.contains("camera") {
                    if is_movie_menu { RailIcon::CameraMovie } else { RailIcon::CameraStill }
                } else if low.contains("exposure") || low.contains("color") {
                    RailIcon::Exposure
                } else if low.contains("focus") || low.contains("af") {
                    RailIcon::Focus
                } else if low.contains("play") {
                    RailIcon::Playback
                } else if low.contains("net") {
                    RailIcon::Network
                } else if low.contains("setup") {
                    RailIcon::Setup
                } else if low.contains("memor") {
                    RailIcon::Memories
                } else if label.starts_with("My") {
                    RailIcon::Star
                } else {
                    RailIcon::Records
                };
                let col = entry_color.unwrap_or_else(|| {
                    let tc = tab_color(&self.schema.camera, t);
                    if tc == egui::Color32::GRAY { slate_util } else { tc }
                });
                (icon, col)
            }
        }
    }

    /// Standard partially-shaded sidebar rectangle toggle icon (`[█|  ]` when open/pinned, `[░|  ]` when temporarily
    /// Compact sidebar-panel toggle icon (`[█| ]` when open/flyout, `[ | ]` when collapsed).
    fn sidebar_toggle_btn(ui: &mut egui::Ui, expanded: bool, size: egui::Vec2, tip: &str) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
        if ui.is_rect_visible(rect) {
            let v = ui.visuals();
            if resp.hovered() {
                ui.painter().rect_filled(rect, 2.0, v.widgets.hovered.bg_fill);
            }
            let fg = if resp.hovered() { v.strong_text_color() } else { tone::weak(v) };
            let box_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(14.0, 11.0));
            let split_x = box_rect.left() + 4.8;
            if expanded {
                let left_slice = egui::Rect::from_min_max(box_rect.min, egui::pos2(split_x, box_rect.max.y));
                ui.painter().rect_filled(left_slice, egui::CornerRadius { nw: 2, sw: 2, ne: 0, se: 0 }, fg.gamma_multiply(0.75));
            }
            ui.painter().rect_stroke(box_rect, 2.0, egui::Stroke::new(1.2_f32, fg), egui::StrokeKind::Inside);
            ui.painter().line_segment(
                [egui::pos2(split_x, box_rect.top() + 0.5), egui::pos2(split_x, box_rect.bottom() - 0.5)],
                egui::Stroke::new(1.1_f32, fg),
            );
        }
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tip));
        resp.on_hover_text(tip)
    }

    /// Clean-room vector pushpin button: upright filled when `pinned` (`PinnedOpen`), angled outline when `AutoExpand`.
    fn rail_pin_btn(ui: &mut egui::Ui, pinned: bool, size: egui::Vec2, tip: &str) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
        if ui.is_rect_visible(rect) {
            let v = ui.visuals();
            if resp.hovered() {
                ui.painter().rect_filled(rect, 2.0, v.widgets.hovered.bg_fill);
            }
            let fg = if resp.hovered() { v.strong_text_color() } else if pinned { tone::focus(v) } else { tone::weak(v) };
            let c = rect.center();
            let angle: f32 = if pinned { 0.0 } else { std::f32::consts::FRAC_PI_4 };
            let rot = |dx: f32, dy: f32| -> egui::Pos2 {
                let (sa, ca) = angle.sin_cos();
                egui::pos2(c.x + dx * ca - dy * sa, c.y + dx * sa + dy * ca)
            };
            let head = vec![rot(-3.0, -5.0), rot(3.0, -5.0), rot(2.2, -1.0), rot(4.0, 1.0), rot(-4.0, 1.0), rot(-2.2, -1.0)];
            if pinned {
                ui.painter().add(egui::Shape::convex_polygon(head, fg, egui::Stroke::NONE));
            } else {
                ui.painter().add(egui::Shape::closed_line(head, egui::Stroke::new(1.25_f32, fg)));
            }
            ui.painter().line_segment([rot(0.0, 1.0), rot(0.0, 5.5)], egui::Stroke::new(1.35_f32, fg));
        }
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tip));
        resp.on_hover_text(tip)
    }

    /// Context menu letting the user pick any of the 3 rail modes directly on right-click.
    fn rail_mode_context_menu(resp: egui::Response, cur: RailMode, next_mode: &mut Option<RailMode>) {
        focused_context_menu(&resp, |ui| {
            for (m, lbl, tip) in [
                (RailMode::PinnedOpen, "Pinned open", "Keep this column docked open"),
                (RailMode::AutoExpand, "Expandable (flyout)", "Compact rail that pops open on hover or arrow focus"),
                (RailMode::PinnedCollapsed, "Pinned collapsed", "Lock compact icon/number rail without auto-expanding"),
            ] {
                if ui.selectable_label(cur == m, lbl).on_hover_text(tip).clicked() {
                    *next_mode = Some(m);
                    ui.close_menu();
                }
            }
        });
    }

    /// Fixed `6 px` horizontal separator strip matching compact and open rails pixel-for-pixel (`ΔY = 0`).
    fn rail_separator_strip(ui: &mut egui::Ui) {
        let w = ui.available_width().max(24.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 6.0), egui::Sense::hover());
        let y = rect.center().y;
        let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
        ui.painter().hline(rect.x_range(), y, stroke);
    }

    /// Fixed `7 px` horizontal divider strip between rail sections (matching compact and open rails).
    fn rail_divider_strip(ui: &mut egui::Ui) {
        let w = ui.available_width().max(24.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 7.0), egui::Sense::hover());
        let y = rect.center().y;
        let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
        ui.painter().hline(rect.x_range(), y, stroke);
    }

    /// Fixed `24 px` header row for an open or flyout rail (`[█| ]  Title          📌`).
    fn rail_open_header(&self, ui: &mut egui::Ui, title: &str, title_color: egui::Color32, is_tabs: bool, next_mode: &mut Option<RailMode>) {
        let cur = if is_tabs { self.tabs_rail_mode(ui.ctx()) } else { self.groups_rail_mode(ui.ctx()) };
        let pinned = cur == RailMode::PinnedOpen;
        let sc = if is_tabs { format_shortcut(ui.ctx(), &KEY_TOGGLE_RAIL) } else { format_shortcut(ui.ctx(), &KEY_TOGGLE_GROUPS_RAIL) };
        let col_name = if is_tabs { "Menu" } else { "Subgroups" };
        let w = ui.available_width().max(80.0);
        ui.allocate_ui_with_layout(egui::vec2(w, 24.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let collapse_tip = format!("Collapse {col_name} pane to compact rail ({sc})");
            let col_resp = Self::sidebar_toggle_btn(ui, true, egui::vec2(22.0, 22.0), &collapse_tip);
            if col_resp.clicked() {
                *next_mode = Some(RailMode::PinnedCollapsed);
            }
            Self::rail_mode_context_menu(col_resp, cur, next_mode);
            ui.label(RichText::new(title).strong().color(title_color));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let pin_tip = if pinned {
                    format!("Unpin {col_name} pane (switch to expandable flyout)")
                } else {
                    format!("Pin {col_name} pane open")
                };
                let pin_resp = Self::rail_pin_btn(ui, pinned, egui::vec2(22.0, 22.0), &pin_tip);
                if pin_resp.clicked() {
                    *next_mode = Some(if pinned { RailMode::AutoExpand } else { RailMode::PinnedOpen });
                }
                Self::rail_mode_context_menu(pin_resp, cur, next_mode);
            });
        });
    }

    /// Fixed `24 px` centered header row for a compact rail (`📌` angled in `AutoExpand`, `[ | ]` in `PinnedCollapsed`).
    fn rail_compact_header(&self, ui: &mut egui::Ui, is_tabs: bool, next_mode: &mut Option<RailMode>) {
        let cur = if is_tabs { self.tabs_rail_mode(ui.ctx()) } else { self.groups_rail_mode(ui.ctx()) };
        let sc = if is_tabs { format_shortcut(ui.ctx(), &KEY_TOGGLE_RAIL) } else { format_shortcut(ui.ctx(), &KEY_TOGGLE_GROUPS_RAIL) };
        let col_name = if is_tabs { "Menu" } else { "Subgroups" };
        let w = ui.available_width().max(28.0);
        ui.allocate_ui_with_layout(egui::vec2(w, 24.0), egui::Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
            let resp = if cur == RailMode::AutoExpand {
                let tip = format!("Expand & pin {col_name} pane open ({sc}) — hover or arrow to peek");
                let r = Self::rail_pin_btn(ui, false, egui::vec2(28.0, 22.0), &tip);
                if r.clicked() {
                    *next_mode = Some(RailMode::PinnedOpen);
                }
                r
            } else {
                let tip = format!("Expand & pin {col_name} pane open ({sc})");
                let r = Self::sidebar_toggle_btn(ui, false, egui::vec2(28.0, 22.0), &tip);
                if r.clicked() {
                    *next_mode = Some(RailMode::PinnedOpen);
                }
                r
            };
            Self::rail_mode_context_menu(resp, cur, next_mode);
        });
    }

    /// Inline Sony Soft · Set B 1:1 square icon badge (`28×28`, matching the collapsed rail so icons never resize).
    fn inline_rail_icon_tile(
        ui: &mut egui::Ui,
        icon: RailIcon,
        base_color: egui::Color32,
        selected: bool,
    ) -> egui::Response {
        let side = 28.0_f32;
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::click());
        if ui.is_rect_visible(rect) {
            let v = ui.visuals();
            let (fill, fg, border) = sony_rail_surface_colors(v, icon, base_color, selected, resp.hovered());
            ui.painter().rect_filled(rect, 2.0, fill);
            if border != egui::Stroke::NONE {
                ui.painter().rect_stroke(rect, 2.0, border, egui::StrokeKind::Inside);
            }
            paint_rail_icon(ui.painter(), rect.center(), icon, fg, fill);
        }
        resp
    }

    /// Inline tab-tinted numbered badge (`1`..`N`) displayed beside each subgroup name in the expanded/flyout Groups column (`28×22`, matching compact rail).
    fn inline_group_num_badge(
        ui: &mut egui::Ui,
        num: &str,
        tab_base_color: egui::Color32,
        selected: bool,
    ) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(28.0, 22.0), egui::Sense::click());
        if ui.is_rect_visible(rect) {
            let v = ui.visuals();
            let (fill, fg, border) = rail_surface_colors(v, tab_base_color, selected, resp.hovered());
            ui.painter().rect_filled(rect, 2.0, fill);
            ui.painter().rect_stroke(rect, 2.0, border, egui::StrokeKind::Inside);
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                num,
                egui::FontId::proportional(12.5),
                fg,
            );
        }
        resp
    }

    fn rail_tile_btn(
        ui: &mut egui::Ui,
        icon: RailIcon,
        base_color: egui::Color32,
        selected: bool,
        edited: usize,
        tip: &str,
    ) -> egui::Response {
        let size = egui::vec2(28.0, 28.0);
        let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
        if ui.is_rect_visible(rect) {
            let v = ui.visuals();
            let (fill, fg, border) = sony_rail_surface_colors(v, icon, base_color, selected, resp.hovered());
            ui.painter().rect_filled(rect, 2.0, fill);
            if border != egui::Stroke::NONE {
                ui.painter().rect_stroke(rect, 2.0, border, egui::StrokeKind::Inside);
            }
            paint_rail_icon(ui.painter(), rect.center(), icon, fg, fill);
            if edited > 0 {
                let dot = egui::pos2(rect.right() - 2.5, rect.top() + 2.5);
                ui.painter().circle_filled(dot, 3.4, tone::raised(v));
                ui.painter().circle_filled(dot, 2.4, tone::edit(v));
            }
        }
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tip));
        resp.on_hover_text(tip)
    }

    fn rail_group_num_btn(
        ui: &mut egui::Ui,
        num: &str,
        tab_base_color: egui::Color32,
        selected: bool,
        edited: usize,
        tip: &str,
    ) -> egui::Response {
        let size = egui::vec2(28.0, 26.0);
        let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
        if ui.is_rect_visible(rect) {
            let v = ui.visuals();
            let badge_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(28.0, 22.0));
            let (fill, fg, border) = rail_surface_colors(v, tab_base_color, selected, resp.hovered());
            ui.painter().rect_filled(badge_rect, 2.0, fill);
            ui.painter().rect_stroke(badge_rect, 2.0, border, egui::StrokeKind::Inside);
            ui.painter().text(
                badge_rect.center(),
                egui::Align2::CENTER_CENTER,
                num,
                egui::FontId::proportional(12.5),
                fg,
            );
            if edited > 0 {
                let dot = egui::pos2(badge_rect.right() - 2.0, badge_rect.top() + 2.0);
                ui.painter().circle_filled(dot, 3.6, tone::raised(v));
                ui.painter().circle_filled(dot, 2.6, tone::edit(v));
            }
        }
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tip));
        resp.on_hover_text(tip)
    }

    /// Compact Sony-style vertical color-tile icon rail for Edit mode tabs (`48 px`).
    pub(crate) fn compact_tabs_rail(&mut self, ui: &mut egui::Ui) {
        if !self.tabs_flyout_open(ui.ctx()) {
            let rail_rect = ui.max_rect();
            if !self.blocking_modal_open()
                && !ui.ctx().memory(|m| m.any_popup_open())
                && self.primary_press_in_unobscured_rect(ui, rail_rect)
            {
                self.focus = Focus::Tabs;
                self.item_strip = None;
                self.items_has_grid_row.set(false);
            }
        }
        Self::pane_focus_bar(ui, self.focus == Focus::Tabs);
        let util_col = egui::Color32::from_rgb(98, 108, 124);
        let mut next_mode: Option<RailMode> = None;
        self.rail_compact_header(ui, true, &mut next_mode);
        Self::rail_separator_strip(ui);
        let mut pill: Option<(egui::Rect, String)> = None;
        egui::ScrollArea::vertical().id_salt("tabs_rail_scroll").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            if self.doc.is_some() {
                let entries = self.cached_edit_entries();
                let mut go = None;
                for e in entries.iter().filter(|e| e.key != BarKey::All) {
                    let selected = self.shows_entry(&e.key);
                    let (icon, tile_col) = self.tab_rail_icon_and_color(&e.key, &e.label, e.color);
                    let tip = match (&e.key, e.count) {
                        (BarKey::Tab(_), Some(n)) => format!("{}  ({n})", e.label),
                        _ => e.label.clone(),
                    };
                    let resp = Self::rail_tile_btn(ui, icon, tile_col, selected, e.badge, &tip);
                    if selected {
                        pill = Some((resp.rect, tip.clone()));
                    }
                    if resp.clicked() {
                        go = Some(e.key.clone());
                    }
                }
                match go {
                    Some(BarKey::All) => { self.nav_record_before_change(); self.sub_view = None; self.view = View::All; self.focus = Focus::Items; }
                    Some(BarKey::Main) => { self.nav_record_before_change(); self.sub_view = None; self.view = View::Main; self.focus = Focus::Items; }
                    Some(BarKey::MyMenu) => { self.nav_record_before_change(); self.sub_view = None; self.view = View::MyMenu; self.focus = Focus::Items; }
                    Some(BarKey::Tab(t)) => {
                        self.nav_record_before_change();
                        self.sub_view = None;
                        self.view = View::Tab(t);
                        self.focus = Focus::Groups;
                        if self.groups_rail_mode(ui.ctx()) == RailMode::AutoExpand {
                            if ui.input(|i| i.pointer.any_released() || i.pointer.any_pressed()) {
                                self.nav_rail.hover_expand_groups = true;
                                self.nav_rail.groups_leave_at = None;
                                self.nav_rail.kbd_expand_groups = false;
                            } else {
                                self.nav_rail.kbd_expand_groups = true;
                            }
                        }
                    }
                    None => {}
                }
                Self::rail_divider_strip(ui);
                if !self.search.trim().is_empty() {
                    let hits = self.cached_search_hits_len();
                    let lbl = format!("Search results ({hits})");
                    let resp = Self::rail_tile_btn(ui, RailIcon::Sliders, util_col, self.view == View::Search, 0, &lbl);
                    if self.view == View::Search { pill = Some((resp.rect, lbl)); }
                    if resp.clicked() {
                        self.view = View::Search;
                        self.focus = Focus::Items;
                    }
                }
                if let Some(e) = entries.iter().find(|e| e.key == BarKey::All) {
                    let selected = self.view == View::All;
                    let (icon, tile_col) = self.tab_rail_icon_and_color(&e.key, &e.label, e.color);
                    let tip = match e.count {
                        Some(n) => format!("{}  ({n})", e.label),
                        None => e.label.clone(),
                    };
                    let resp = Self::rail_tile_btn(ui, icon, tile_col, selected, e.badge, &tip);
                    if selected {
                        pill = Some((resp.rect, tip.clone()));
                    }
                    if resp.clicked() {
                        self.nav_record_before_change();
                        self.sub_view = None;
                        self.view = View::All;
                        self.focus = Focus::Items;
                    }
                }
                if self.has_memories() {
                    let lbl = self.memories_title();
                    let resp = Self::rail_tile_btn(ui, RailIcon::Memories, util_col, self.view == View::Memories, 0, &lbl);
                    if self.view == View::Memories { pill = Some((resp.rect, lbl)); }
                    if resp.clicked() {
                        self.view = View::Memories;
                        self.focus = Focus::Items;
                    }
                }
                let n_changes = self.doc.as_ref().map_or(0, |d| self.doc_edit_lines(d).len());
                let lbl = format!("All edits ({n_changes})");
                let resp = Self::rail_tile_btn(ui, RailIcon::Edits, util_col, self.view == View::Changes, n_changes, &lbl);
                if self.view == View::Changes { pill = Some((resp.rect, lbl)); }
                if resp.clicked() {
                    self.view = View::Changes;
                    self.focus = Focus::Items;
                }
                if self.expert_record_pages() {
                    let resp = Self::rail_tile_btn(ui, RailIcon::Records, util_col, self.view == View::Unmapped, 0, "Unmapped records");
                    if self.view == View::Unmapped { pill = Some((resp.rect, "Unmapped records".into())); }
                    if resp.clicked() {
                        self.view = View::Unmapped;
                        self.focus = Focus::Items;
                    }
                    let resp = Self::rail_tile_btn(ui, RailIcon::Records, util_col, self.view == View::Records, 0, "Record map");
                    if self.view == View::Records { pill = Some((resp.rect, "Record map".into())); }
                    if resp.clicked() {
                        self.view = View::Records;
                        self.focus = Focus::Items;
                    }
                }
            }
            if self.doc.is_some() || self.ftp.ftp_doc.is_some() {
                if self.doc.is_some() {
                    Self::rail_divider_strip(ui);
                }
                let edits = self.ftp.ftp_doc.as_ref().map_or(0, |f| f.changed_count());
                let lbl = if edits > 0 { format!("FTP Settings ({edits})") } else { "FTP Settings".into() };
                let resp = Self::rail_tile_btn(ui, RailIcon::Ftp, util_col, self.view == View::Ftp, edits, &lbl);
                if self.view == View::Ftp { pill = Some((resp.rect, lbl)); }
                if resp.clicked() {
                    self.view = View::Ftp;
                    self.focus = Focus::Items;
                }
            }
        });
        if pill.is_some() {
            self.nav_rail.collapsed_tabs_pill = pill;
        }
        if let Some(m) = next_mode {
            self.set_tabs_rail_mode(ui.ctx(), m);
        }
    }

    /// Compact vertical color-tile icon rail for Compare mode tabs (`48 px`).
    pub(crate) fn compact_compare_rail(&mut self, ui: &mut egui::Ui) {
        if !self.tabs_flyout_open(ui.ctx()) {
            let rail_rect = ui.max_rect();
            if !self.blocking_modal_open()
                && !ui.ctx().memory(|m| m.any_popup_open())
                && self.primary_press_in_unobscured_rect(ui, rail_rect)
            {
                self.focus = Focus::Tabs;
            }
        }
        Self::pane_focus_bar(ui, self.focus == Focus::Tabs);
        let cols = self.cols.clone();
        let any_mode = self.any_mode_col(&cols);
        let bar_menu = (!any_mode).then(|| self.compare_menu()).flatten();
        let (_differences, entries) = self.cached_compare_sidebar(&cols, any_mode, bar_menu.as_deref());
        let mut next_mode: Option<RailMode> = None;
        self.rail_compact_header(ui, true, &mut next_mode);
        Self::rail_separator_strip(ui);
        let mut pill: Option<(egui::Rect, String)> = None;
        egui::ScrollArea::vertical().id_salt("compare_rail_scroll").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            let mut go = None;
            for (idx, e) in entries.iter().enumerate() {
                if idx > 0 && e.key == BarKey::All {
                    Self::rail_divider_strip(ui);
                }
                let selected = e.key == self.compare_key();
                let (icon, tile_col) = self.tab_rail_icon_and_color(&e.key, &e.label, e.color);
                let tip = format!("{} ({})", e.label, e.count.unwrap_or_default());
                let resp = Self::rail_tile_btn(ui, icon, tile_col, selected, e.badge, &tip);
                if selected {
                    pill = Some((resp.rect, tip.clone()));
                }
                if resp.clicked() {
                    go = Some(e.key.clone());
                }
            }
            if let Some(k) = go {
                self.cmp_mem.compare_entry = k;
                self.cmp_mem.diff_cursor = None;
                self.cmp_mem.cmp_head = None;
            }
        });
        if pill.is_some() {
            self.nav_rail.collapsed_tabs_pill = pill;
        }
        if let Some(m) = next_mode {
            self.set_tabs_rail_mode(ui.ctx(), m);
        }
    }

    /// Compact Sony-style tab-tinted numbered group badge strip (`42 px`) with independent 3-mode header.
    fn compact_groups_rail(
        &mut self,
        ui: &mut egui::Ui,
        tab: &str,
        groups: &[(String, bool, Vec<Vec<Setting>>)],
        pick_group: &mut Option<String>,
        focus_groups: &mut bool,
        next_mode: &mut Option<RailMode>,
    ) {
        if !self.groups_flyout_open(ui.ctx()) {
            let rail_rect = ui.max_rect();
            if !self.blocking_modal_open()
                && !ui.ctx().memory(|m| m.any_popup_open())
                && self.primary_press_in_unobscured_rect(ui, rail_rect)
            {
                *focus_groups = true;
            }
        }
        let raw_tab_col = {
            let tc = tab_color(&self.schema.camera, tab);
            if tc == egui::Color32::GRAY { egui::Color32::from_rgb(98, 108, 124) } else { tc }
        };
        Self::pane_focus_bar(ui, self.focus == Focus::Groups);
        self.rail_compact_header(ui, false, next_mode);
        Self::rail_separator_strip(ui);
        let scroll_groups = ui.ctx().data_mut(|d| d.remove_temp::<bool>(egui::Id::new("groups_scroll_focus")).unwrap_or(false));
        let mut pill: Option<(egui::Rect, String)> = None;
        egui::ScrollArea::vertical().id_salt("groups_scroll").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            for (idx, (name, family, rows)) in groups.iter().enumerate() {
                let all: Vec<&Setting> = if *family { rows[0].iter().collect() } else { rows.iter().flatten().collect() };
                let edited = if *family { all.iter().filter(|s| self.changed(s)).count() } else { rows.iter().filter(|r| r.iter().any(|s| self.changed(s))).count() };
                let selected = Some(name) == self.group.as_ref();
                let num = (idx + 1).to_string();
                let tip = format!("{}. {name}", idx + 1);
                let resp = Self::rail_group_num_btn(ui, &num, raw_tab_col, selected, edited, &tip);
                if selected {
                    pill = Some((resp.rect, tip.clone()));
                    if scroll_groups {
                        resp.scroll_to_me(Some(egui::Align::Center));
                    }
                }
                if resp.clicked() {
                    *pick_group = Some(name.clone());
                    *focus_groups = false;
                }
            }
        });
        if pill.is_some() {
            self.nav_rail.collapsed_groups_pill = pill;
        }
    }

    fn menu_group_rail_inner(
        &self,
        ui: &mut egui::Ui,
        tab: &str,
        groups: &[(String, bool, Vec<Vec<Setting>>)],
        pick_group: &mut Option<String>,
        focus_groups: &mut bool,
        next_mode: &mut Option<RailMode>,
    ) {
        let group_focused = self.workspace_pane_focused(ui.ctx(), Focus::Groups);
        let rail_rect = ui.max_rect();
        if !self.blocking_modal_open()
            && !ui.ctx().memory(|m| m.any_popup_open())
            && self.primary_press_in_unobscured_rect(ui, rail_rect)
        {
            *focus_groups = true;
        }
        Self::with_pane_focus(ui, group_focused, |ui| {
            let tab_col = tab_ink(ui.visuals(), &self.schema.camera, tab);
            self.rail_open_header(ui, tab, tab_col, false, next_mode);
            Self::rail_separator_strip(ui);
            let raw_tab_col = {
                let tc = tab_color(&self.schema.camera, tab);
                if tc == egui::Color32::GRAY { egui::Color32::from_rgb(98, 108, 124) } else { tc }
            };
            let scroll_groups = ui.ctx().data_mut(|d| d.remove_temp::<bool>(egui::Id::new("groups_scroll_focus")).unwrap_or(false));
            egui::ScrollArea::vertical().id_salt("groups_scroll").auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                for (idx, (name, family, rows)) in groups.iter().enumerate() {
                    let all: Vec<&Setting> = if *family { rows[0].iter().collect() } else { rows.iter().flatten().collect() };
                    let n = self.group_visible_row_count_in(self.target, tab, name, *family, rows, &self.search);
                    let edited = if *family { all.iter().filter(|s| self.changed(s)).count() } else { rows.iter().filter(|r| r.iter().any(|s| self.changed(s))).count() };
                    let selected = Some(name) == self.group.as_ref();
                    let page = !*family && self.camera_layout() && all.iter().any(|s| s.on_page())
                        && !all.iter().any(|s| s.placed() && !s.on_page());
                    let text = RichText::new(if page { format!("› {name}  ({n})") } else { format!("{name}  ({n})") });
                    let num = (idx + 1).to_string();
                    let row_w = ui.available_width().max(28.0);
                    ui.allocate_ui_with_layout(egui::vec2(row_w, 26.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let num_resp = Self::inline_group_num_badge(ui, &num, raw_tab_col, selected);
                        let resp = ui.selectable_label(selected, text);
                        let resp = if page { resp.on_hover_text("A page of settings an option opens on the camera (Right on it)") } else { resp };
                        if selected && scroll_groups {
                            resp.scroll_to_me(Some(egui::Align::Center));
                        }
                        if num_resp.clicked() || resp.clicked() {
                            *pick_group = Some(name.clone());
                        }
                        if edited > 0 {
                            Self::badge(ui, edited.to_string(), "settings edited in this group");
                        }
                    });
                }
            });
        });
    }

    /// Left group rail (`groups` panel) for `menu_view`: full list when docked open, compact numbered strip otherwise.
    fn menu_group_rail_ui(
        &mut self,
        ui: &mut egui::Ui,
        tab: &str,
        groups: &[(String, bool, Vec<Vec<Setting>>)],
        pick_group: &mut Option<String>,
        focus_groups: &mut bool,
    ) {
        let mut next_mode: Option<RailMode> = None;
        let inline_open = self.groups_inline_open(ui.ctx());
        let auto_inline = inline_open && !self.groups_rail_docked_open(ui.ctx());
        let hide_docked = !self.rail_responsive_push(ui.ctx()) && self.tabs_flyout_open(ui.ctx());
        let grp_frame = |lx: i8, rx: i8| egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin { left: lx, right: rx, top: 0, bottom: 6 });
        let resp = if inline_open {
            let panel_id = if auto_inline { "groups_auto_inline" } else { "groups" };
            egui::SidePanel::left(panel_id).resizable(!auto_inline).default_width(220.0).frame(grp_frame(7, 8)).show_inside(ui, |ui| {
                if hide_docked {
                    let w = ui.ctx()
                        .data_mut(|d| d.get_persisted::<egui::containers::panel::PanelState>(egui::Id::new("groups")))
                        .map(|s| (s.rect.width() - 15.0).max(120.0))
                        .unwrap_or(205.0);
                    ui.set_min_width(w);
                } else {
                    self.menu_group_rail_inner(ui, tab, groups, pick_group, focus_groups, &mut next_mode);
                }
            })
        } else {
            egui::SidePanel::left("groups_rail")
                .resizable(false)
                .exact_width(42.0)
                .frame(grp_frame(7, 7))
                .show_inside(ui, |ui| {
                    if !hide_docked {
                        self.compact_groups_rail(ui, tab, groups, pick_group, focus_groups, &mut next_mode);
                    }
                })
        };
        self.nav_rail.groups_rect = Some(resp.response.rect);
        if auto_inline {
            self.nav_rail.groups_flyout_rect = Some(resp.response.rect);
        }
        if !hide_docked && !self.blocking_modal_open() && !self.any_popup_or_menu_open(ui.ctx()) {
            let hovered_groups = self.hover_in_unobscured_rect(ui, resp.response.rect);
            if hovered_groups {
                let dy = ui.input(|i| i.raw_scroll_delta.y);
                if dy.abs() > 0.01 {
                    self.nav_rail.groups_wheel_accum += dy;
                    if self.nav_rail.groups_wheel_accum.abs() >= 24.0 {
                        let step = if self.nav_rail.groups_wheel_accum > 0.0 { -1 } else { 1 };
                        self.nav_rail.groups_wheel_accum = 0.0;
                        let cooled = self.nav_rail.groups_wheel_cross_at
                            .is_none_or(|t| t.elapsed() >= std::time::Duration::from_millis(160));
                        let pos = groups.iter().position(|(n, _, _)| Some(n) == self.group.as_ref()).unwrap_or(0);
                        let crossing = (step < 0 && pos == 0) || (step > 0 && pos + 1 >= groups.len());
                        if !crossing || cooled {
                            if self.step_group_in_tab_or_wrap(ui.ctx(), tab, step) && crossing {
                                self.nav_rail.groups_wheel_cross_at = Some(std::time::Instant::now());
                            }
                        }
                    }
                }
            } else {
                self.nav_rail.groups_wheel_accum = 0.0;
            }
        }
        if let Some(m) = next_mode {
            self.set_groups_rail_mode(ui.ctx(), m);
        }
    }

    /// Step within the active tab's `1..N` subgroups, wrapping seamlessly into the previous tab's `N`
    /// or the next tab's `1` across numbered camera tabs (always on, matching Sony BIONZ XR menus).
    pub(crate) fn step_group_in_tab_or_wrap(&mut self, ctx: &egui::Context, tab: &str, step: i32) -> bool {
        if step == 0 {
            return false;
        }
        let groups: Vec<String> = self.tab_groups(tab).into_iter().map(|(n, _, _)| n).collect();
        if groups.is_empty() {
            return false;
        }
        let pos = groups.iter().position(|g| Some(g) == self.group.as_ref()).unwrap_or(0);
        if (step < 0 && pos > 0) || (step > 0 && pos + 1 < groups.len()) {
            let next_i = (pos as i64 + step as i64).clamp(0, (groups.len() - 1) as i64) as usize;
            self.sub_view = None;
            self.item_strip = None;
            self.items_has_grid_row.set(false);
            self.select(None, Some(groups[next_i].clone()), None);
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("groups_scroll_focus"), true));
            return true;
        }
        let cam_tabs: Vec<String> = self.cached_edit_entries().into_iter().filter_map(|e| match e.key {
            BarKey::Tab(t) if self.schema.tabs.iter().any(|st| st == &t) && !self.tab_groups(&t).is_empty() => Some(t),
            _ => None,
        }).collect();
        if cam_tabs.len() < 2 {
            return false;
        }
        let cur_ti = cam_tabs.iter().position(|t| t == tab).unwrap_or(0);
        let next_ti = if step > 0 {
            (cur_ti + 1) % cam_tabs.len()
        } else {
            (cur_ti + cam_tabs.len() - 1) % cam_tabs.len()
        };
        let next_tab = &cam_tabs[next_ti];
        let next_groups: Vec<String> = self.tab_groups(next_tab).into_iter().map(|(n, _, _)| n).collect();
        let next_group = if step > 0 {
            next_groups.first()
        } else {
            next_groups.last()
        };
        let Some(ng) = next_group.cloned() else { return false };
        self.nav_record_before_change();
        self.sub_view = None;
        self.item_strip = None;
        self.items_has_grid_row.set(false);
        self.select(Some(View::Tab(next_tab.clone())), Some(ng), None);
        self.focus = Focus::Groups;
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("groups_scroll_focus"), true));
        true
    }

}

mod items;
mod columns;

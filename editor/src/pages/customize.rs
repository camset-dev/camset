//! Structural detectors and camera-style UI panels for Custom Key/Dial mappings, Fn Menu
//! grids, and categorized long-list function pickers. All detection rules are 100% schema-driven
//! (never referencing model names, keys, or bare record IDs).

use crate::*;

/// Physical surface grouping inferred structurally from a camera control's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Surface {
    Rear,
    DPad,
    Top,
    Front,
    Lens,
    Dials,
}

impl Surface {
    pub(crate) const ALL: &'static [Surface] = &[
        Surface::Rear,
        Surface::DPad,
        Surface::Top,
        Surface::Front,
        Surface::Lens,
        Surface::Dials,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Surface::Rear => "Rear",
            Surface::DPad => "D-Pad",
            Surface::Top => "Top",
            Surface::Front => "Front",
            Surface::Lens => "Lens",
            Surface::Dials => "Dials",
        }
    }

    /// Classify a control strictly from generic physical camera-body nouns.
    pub(crate) fn classify(name: &str) -> Self {
        let tail = name.split_once(": ").map_or(name, |(_, r)| r);
        let low = tail.to_ascii_lowercase();
        if low.contains("dial") || low.contains("wheel") {
            return Surface::Dials;
        }
        if low.contains("focus hold") || low.contains("lens") || low.contains("ring") {
            return Surface::Lens;
        }
        let has_dpad_word = low
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|w| matches!(w, "center" | "up" | "down" | "left" | "right"));
        if low.contains("multi-slc") || low.contains("joystick") || low.contains("d-pad") || has_dpad_word {
            return Surface::DPad;
        }
        if low.contains("custom button 5") || low == "c5" {
            return Surface::Front;
        }
        if low.contains("custom button 1")
            || low.contains("custom button 2")
            || low.contains(" c1")
            || low.contains(" c2")
            || low.starts_with("c1")
            || low.starts_with("c2")
            || low.contains("product showcase")
            || low.contains("background defocus")
            || low.contains("movie")
            || low.contains("rec ")
            || low.contains("shutter")
            || low.contains("top")
        {
            return Surface::Top;
        }
        Surface::Rear
    }
}

/// Structurally refine per-body Rear/Top/Front placement from the panel's camera-ordered sequence
/// (without hardcoding camera models: handles both Rear-MOVIE/Top-C1..C2 and Rear-C1/Top-MOVIE..C2 bodies,
/// as well as Cinema bodies with C1..C6+ buttons).
fn resolve_panel_surfaces(controls: &mut [CustomControl], rows: &[Vec<Setting>]) {
    let tail_of = |row_idx: usize| -> String {
        rows.get(row_idx)
            .and_then(|r| r.first())
            .map_or("", |s| s.name.split_once(": ").map_or(s.name.as_str(), |(_, t)| t))
            .trim()
            .to_ascii_lowercase()
    };
    let has_c6 = controls.iter().any(|c| tail_of(c.row_index).contains("custom button 6"));
    if has_c6 {
        for c in controls.iter_mut() {
            let t = tail_of(c.row_index);
            if t.contains("custom button 5") || t.contains("custom button 6") || t.contains("custom button 7") {
                c.surface = Surface::Top;
            }
        }
        return;
    }
    let idx_ael = controls.iter().position(|c| {
        let t = tail_of(c.row_index);
        t.contains("ael") || t.contains("af-on")
    });
    let idx_c34 = controls.iter().position(|c| {
        let t = tail_of(c.row_index);
        t.contains("custom button 3") || t.contains("custom button 4") || t.contains("fn ")
    });
    if let (Some(ael), Some(c34)) = (idx_ael, idx_c34) {
        if ael < c34 {
            for (i, c) in controls.iter_mut().enumerate() {
                let t = tail_of(c.row_index);
                if t.contains("movie") || t.contains("custom button 1") {
                    c.surface = if i < c34 { Surface::Rear } else { Surface::Top };
                }
            }
        }
    }
}

/// Concise control chip name stripped of redundant `"<Group>: "` prefix and trailing `" Button"`/`" Btn"`.
pub(crate) fn short_control_label(name: &str) -> String {
    let tail = name.split_once(": ").map_or(name, |(_, r)| r).trim();
    let trimmed = tail
        .strip_suffix(" Button")
        .or_else(|| tail.strip_suffix(" Btn"))
        .unwrap_or(tail)
        .trim();
    if let Some(num) = trimmed.strip_prefix("Custom Button ") {
        return format!("C{num}");
    }
    trimmed.to_string()
}

/// Parse an Fn Menu slot name (`"<prefix>: Upper 1"` .. `"<prefix>: Lower 6"` or
/// `"Fn Menu Settings / Still Upper / 1"`), returning `(prefix, is_lower, slot_0..6)`.
pub(crate) fn parse_fn_slot(name: &str, fallback_prefix: &str) -> Option<(String, bool, usize)> {
    let trimmed = name.trim();
    if !trimmed.contains(": ") && trimmed.contains(" / ") {
        let parts: Vec<&str> = trimmed.split(" / ").map(str::trim).collect();
        if parts.len() == 3 {
            let num: usize = parts[2].parse().ok()?;
            if (1..=6).contains(&num) {
                let mid = parts[1];
                let mid_low = mid.to_ascii_lowercase();
                let (is_lower, mode_len) = if mid_low == "upper" {
                    (false, 0)
                } else if mid_low.ends_with(" upper") {
                    (false, mid.len() - " upper".len())
                } else if mid_low == "lower" {
                    (true, 0)
                } else if mid_low.ends_with(" lower") {
                    (true, mid.len() - " lower".len())
                } else {
                    return None;
                };
                let mode_pfx = mid[..mode_len].trim();
                let pfx = if !mode_pfx.is_empty() {
                    mode_pfx
                } else if !parts[0].is_empty() {
                    parts[0]
                } else {
                    fallback_prefix.trim()
                };
                return Some((pfx.to_string(), is_lower, num - 1));
            }
        }
        return None;
    }
    let (prefix, tail) = match trimmed.split_once(": ") {
        Some((p, t)) => (p.trim(), t.trim()),
        None => (fallback_prefix.trim(), trimmed),
    };
    let low = tail.to_ascii_lowercase();
    let (is_lower, rest) = if let Some(r) = low.strip_prefix("upper ") {
        (false, r)
    } else {
        (true, low.strip_prefix("lower ")?)
    };
    let num: usize = rest.trim().parse().ok()?;
    if !(1..=6).contains(&num) {
        return None;
    }
    Some((prefix.to_string(), is_lower, num - 1))
}

fn short_fn_prefix(prefix: &str, head_label: &str) -> String {
    if let (Some(a), Some(b)) = (prefix.rfind('('), prefix.rfind(')')) {
        if a < b {
            let inner = prefix[a + 1..b].trim();
            if !inner.is_empty() {
                return inner.to_string();
            }
        }
    }
    prefix.strip_prefix(head_label).map(str::trim).filter(|s| !s.is_empty()).unwrap_or(prefix).to_string()
}

/// One 2×6 mode bank inside an `Fn Menu Settings` heading (e.g. `Still`, `Movie`, or `Playback`).
pub(crate) struct FnMenuGroup {
    pub(crate) short_label: String,
    pub(crate) upper: [Option<usize>; 6],
    pub(crate) lower: [Option<usize>; 6],
}

/// Structural 2×6 tile layout extracted from a heading (and any adjacent sibling headings with the same base label)
/// containing `<prefix>: Upper/Lower 1..6` rows.
pub(crate) struct FnMenuGrid {
    pub(crate) groups: Vec<FnMenuGroup>,
    pub(crate) extra_lines: Vec<usize>,
    pub(crate) display_label: Option<String>,
    pub(crate) extra_fold_ids: Vec<Vec<String>>,
}

struct SingleFnGrid {
    end_li: usize,
    groups: Vec<(String, FnMenuGroup)>,
    extra_lines: Vec<usize>,
    base_label: String,
}

fn fn_menu_grid_single(lines: &[Line], rows: &[Vec<Setting>], start_li: usize) -> Option<SingleFnGrid> {
    let Line::Heading { depth: head_depth, label: head_label, path: head_path, .. } = lines.get(start_li)? else {
        return None;
    };
    let mut end_li = start_li + 1;
    while end_li < lines.len() {
        match &lines[end_li] {
            Line::More | Line::Mode(_) => break,
            Line::Heading { depth, .. } | Line::Row { depth, .. } | Line::Screen { depth, .. } | Line::NoRecord { depth, .. }
                if *depth <= *head_depth => break,
            _ => end_li += 1,
        }
    }
    let mut groups: Vec<(String, FnMenuGroup)> = Vec::new();
    let mut extra_lines = Vec::new();
    let mut matched = 0usize;

    for (offset, l) in lines[(start_li + 1)..end_li].iter().enumerate() {
        let li = start_li + 1 + offset;
        let Line::Row { index, .. } = l else {
            extra_lines.push(li);
            continue;
        };
        let Some(s) = rows.get(*index).and_then(|r| r.first()) else {
            extra_lines.push(li);
            continue;
        };
        let Some((prefix, is_lower, slot)) = parse_fn_slot(&s.name, head_label) else {
            extra_lines.push(li);
            continue;
        };
        matched += 1;
        let pos = match groups.iter().position(|(p, _)| p == &prefix) {
            Some(p) => p,
            None => {
                groups.push((
                    prefix.clone(),
                    FnMenuGroup {
                        short_label: short_fn_prefix(&prefix, head_label),
                        upper: [None; 6],
                        lower: [None; 6],
                    },
                ));
                groups.len() - 1
            }
        };
        if is_lower {
            groups[pos].1.lower[slot] = Some(*index);
        } else {
            groups[pos].1.upper[slot] = Some(*index);
        }
    }
    if matched < 6 {
        return None;
    }
    let base_label = head_path
        .last()
        .map(|s| crate::menu_rows::drawn(s))
        .filter(|s| !s.is_empty())
        .unwrap_or(head_label.as_str())
        .to_string();
    Some(SingleFnGrid { end_li, groups, extra_lines, base_label })
}

/// Detect `>= 6` Fn Menu slot rows (`Upper 1..6` / `Lower 1..6`) under heading `lines[start_li]`,
/// coalescing immediately following sibling Fn Menu headings that share the same base row label.
pub(crate) fn fn_menu_grid(lines: &[Line], rows: &[Vec<Setting>], start_li: usize) -> Option<(usize, FnMenuGrid)> {
    let Line::Heading { depth: head_depth, label: head_label, .. } = lines.get(start_li)? else {
        return None;
    };
    let SingleFnGrid { mut end_li, mut groups, mut extra_lines, base_label } = fn_menu_grid_single(lines, rows, start_li)?;
    let mut coalesced = 1usize;
    let mut extra_fold_ids = Vec::new();

    while let Some(Line::Heading { depth, label, path, at }) = lines.get(end_li) {
        let sib_base = path
            .last()
            .map(|s| crate::menu_rows::drawn(s))
            .filter(|s| !s.is_empty())
            .unwrap_or(label.as_str());
        if *depth != *head_depth || !sib_base.eq_ignore_ascii_case(&base_label) {
            break;
        }
        let sib_fold_id = crate::menu_rows::fold_id(path, at);
        let Some(SingleFnGrid {
            end_li: next_end,
            groups: next_groups,
            extra_lines: next_extra,
            ..
        }) = fn_menu_grid_single(lines, rows, end_li) else {
            break;
        };
        coalesced += 1;
        extra_fold_ids.push(sib_fold_id);
        for (pfx, ng) in next_groups {
            if let Some((_, existing)) = groups.iter_mut().find(|(p, _)| p == &pfx) {
                for si in 0..6 {
                    if existing.upper[si].is_none() {
                        existing.upper[si] = ng.upper[si];
                    }
                    if existing.lower[si].is_none() {
                        existing.lower[si] = ng.lower[si];
                    }
                }
            } else {
                groups.push((pfx, ng));
            }
        }
        extra_lines.extend(next_extra);
        end_li = next_end;
    }

    // Keep only non-empty subheadings in extra_lines so fully-consumed headings don't leave empty labels.
    extra_lines = filter_nonempty_extra_lines(lines, &extra_lines);
    let display_label = (coalesced > 1 || (groups.len() >= 2 && head_label != &base_label))
        .then_some(base_label);
    let groups = groups.into_iter().map(|(_, g)| g).collect();
    Some((end_li, FnMenuGrid { groups, extra_lines, display_label, extra_fold_ids }))
}

/// One physical control inside a `CustomKeyPanel`.
pub(crate) struct CustomControl {
    pub(crate) row_index: usize,
    pub(crate) surface: Surface,
    pub(crate) short: String,
}

/// Structural camera-surface panel for headings holding `>= 6` high-option custom button or dial assignments.
pub(crate) struct CustomKeyPanel {
    pub(crate) controls: Vec<CustomControl>,
    pub(crate) extra_lines: Vec<usize>,
}

fn is_custom_key_or_dial_heading(head_label: &str) -> bool {
    let low = head_label.to_ascii_lowercase();
    if low.contains("my dial") || low.contains("fn menu") || low.contains("function menu") {
        return false;
    }
    if ["dial setup", "wheel setup", "wheel lock", "dial lock", "ev comp", "av/tv", "z. speed", "zoom speed", "rating set"]
        .iter()
        .any(|k| low.contains(k))
    {
        return false;
    }
    low.contains("custom key") || (low.contains("dial") && low.contains("set"))
}

fn has_physical_control_noun(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    if low.starts_with("my dial") || low.contains("separate m mode") {
        return false;
    }
    if ["dial setup", "wheel setup", "wheel lock", "dial lock", "ev comp", "av/tv"]
        .iter()
        .any(|k| low.contains(k))
    {
        return false;
    }
    if low.starts_with("custom key") {
        return true;
    }
    let tail = low.split_once(": ").map_or(low.as_str(), |(_, r)| r);
    [
        "button", " btn", "dial", "wheel", "ring", "joystick", "multi-slc",
        "af-on", "ael", "shutter", "c1", "c2", "c3", "c4", "c5", "c6", "c7",
    ]
    .iter()
    .any(|w| tail.contains(w))
}

/// Whether `s` behaves like a custom key / dial assignment row rather than a boolean toggle, scale, or My Dial slot.
pub(crate) fn is_custom_control_setting(s: &Setting) -> bool {
    is_custom_control_in_context(s, false)
}

fn is_custom_control_in_context(s: &Setting, under_ck_heading: bool) -> bool {
    let low = s.name.to_ascii_lowercase();
    if low.starts_with("my dial") || s.option_tree().is_some() || crate::pages::detail::is_ordered_scale(s) {
        return false;
    }
    if !has_physical_control_noun(&s.name) {
        return false;
    }
    let n = s.values.len();
    let is_dial = low.contains("dial") || low.contains("wheel");
    if n >= 15 {
        return true;
    }
    if n >= 10 && (is_dial || under_ck_heading) {
        return true;
    }
    under_ck_heading && n == 0 && s.scalar && s.proved.as_ref().is_some_and(|p| p.sampled.is_some())
}

/// Parse `"My Dial {1..3}: {Dial Name}"` or `"My Dial Settings / {Dial Name} / {1..3}"`.
pub(crate) fn parse_my_dial_slot(name: &str) -> Option<(String, usize)> {
    let trimmed = name.trim();
    if let Some((prefix, rest)) = trimmed.split_once(": ") {
        let low_pfx = prefix.trim().to_ascii_lowercase();
        if let Some(num_s) = low_pfx.strip_prefix("my dial ") {
            if let Ok(slot) = num_s.trim().parse::<usize>() {
                if (1..=3).contains(&slot) && !rest.trim().is_empty() {
                    return Some((rest.trim().to_string(), slot - 1));
                }
            }
        }
    }
    let parts: Vec<&str> = trimmed.split(" / ").map(str::trim).collect();
    if parts.len() == 3 && parts[0].to_ascii_lowercase().starts_with("my dial") {
        if let Ok(slot) = parts[2].parse::<usize>() {
            if (1..=3).contains(&slot) && !parts[1].is_empty() {
                return Some((parts[1].to_string(), slot - 1));
            }
        }
    }
    None
}

pub(crate) struct MyDialRow {
    pub(crate) dial_name: String,
    pub(crate) slots: [Option<usize>; 3],
}

pub(crate) struct MyDialGrid {
    pub(crate) rows: Vec<MyDialRow>,
    pub(crate) extra_lines: Vec<usize>,
}

/// Detect a `My Dial Settings` heading with `>= 6` dial slot assignments across My Dial 1–3.
pub(crate) fn my_dial_grid(lines: &[Line], rows: &[Vec<Setting>], start_li: usize) -> Option<(usize, MyDialGrid)> {
    let Line::Heading { depth: head_depth, .. } = lines.get(start_li)? else {
        return None;
    };
    let mut end_li = start_li + 1;
    while end_li < lines.len() {
        match &lines[end_li] {
            Line::More | Line::Mode(_) => break,
            Line::Heading { depth, .. } | Line::Row { depth, .. } | Line::Screen { depth, .. } | Line::NoRecord { depth, .. }
                if *depth <= *head_depth => break,
            _ => end_li += 1,
        }
    }
    let mut dial_rows: Vec<MyDialRow> = Vec::new();
    let mut raw_extra = Vec::new();
    let mut matched = 0usize;
    for (offset, l) in lines[(start_li + 1)..end_li].iter().enumerate() {
        let li = start_li + 1 + offset;
        match l {
            Line::Row { index, .. } => {
                if let Some(s) = rows.get(*index).and_then(|r| r.first()) {
                    if let Some((dial_name, slot)) = parse_my_dial_slot(&s.name) {
                        matched += 1;
                        if let Some(existing) = dial_rows.iter_mut().find(|r| r.dial_name.eq_ignore_ascii_case(&dial_name)) {
                            if existing.slots[slot].is_none() {
                                existing.slots[slot] = Some(*index);
                            }
                        } else {
                            let mut slots = [None, None, None];
                            slots[slot] = Some(*index);
                            dial_rows.push(MyDialRow { dial_name, slots });
                        }
                        continue;
                    }
                }
                raw_extra.push(li);
            }
            Line::Heading { .. } | Line::NoRecord { .. } | Line::Screen { .. } => raw_extra.push(li),
            _ => {}
        }
    }
    if matched < 6 || dial_rows.len() < 2 {
        return None;
    }
    let extra_lines = filter_nonempty_extra_lines(lines, &raw_extra);
    Some((end_li, MyDialGrid { rows: dial_rows, extra_lines }))
}

/// Parse a dial custom setting name into `(base_dial_label, is_other_modes)`.
fn parse_dial_slot(name: &str) -> (String, bool) {
    let tail = name.split_once(": ").map_or(name, |(_, r)| r).trim();
    let low = tail.to_ascii_lowercase();
    let is_other = low.contains("other modes");
    let mut base = tail.to_string();
    for pat in [
        " (M mode, movie)",
        " (M mode, Movie)",
        " (other modes, movie)",
        " (other modes, Movie)",
        " (M mode)",
        " (other modes)",
        " (movie)",
        " (Movie)",
    ] {
        if let Some(idx) = base.find(pat) {
            base.replace_range(idx..idx + pat.len(), "");
        }
    }
    (base.trim().to_string(), is_other)
}

pub(crate) struct DialWheelRow {
    pub(crate) dial_label: String,
    pub(crate) m_row_index: Option<usize>,
    pub(crate) other_row_index: Option<usize>,
}

pub(crate) struct DialWheelPanel {
    pub(crate) mode_label: String,
    pub(crate) separate_toggle: Option<usize>,
    pub(crate) rows: Vec<DialWheelRow>,
    pub(crate) has_other_col: bool,
    pub(crate) controls: Vec<CustomControl>,
    pub(crate) extra_lines: Vec<usize>,
}

/// Detect a dial-only `Custom Key/Dial Set.` section (paired M mode / Other modes dials + Separate checkbox).
pub(crate) fn dial_wheel_panel(lines: &[Line], rows: &[Vec<Setting>], start_li: usize) -> Option<(usize, DialWheelPanel)> {
    let Line::Heading { depth: head_depth, label: head_label, .. } = lines.get(start_li)? else {
        return None;
    };
    if !is_custom_key_or_dial_heading(head_label) {
        return None;
    }
    let mut end_li = start_li + 1;
    while end_li < lines.len() {
        match &lines[end_li] {
            Line::More | Line::Mode(_) => break,
            Line::Heading { depth, .. } | Line::Row { depth, .. } | Line::Screen { depth, .. } | Line::NoRecord { depth, .. }
                if *depth <= *head_depth => break,
            _ => end_li += 1,
        }
    }
    let mut controls = Vec::new();
    let mut dial_rows: Vec<DialWheelRow> = Vec::new();
    let mut separate_toggle: Option<usize> = None;
    let mut raw_extra = Vec::new();
    let mut has_non_dial_ctrl = false;
    for (offset, l) in lines[(start_li + 1)..end_li].iter().enumerate() {
        let li = start_li + 1 + offset;
        match l {
            Line::Row { index, .. } => {
                if let Some(s) = rows.get(*index).and_then(|r| r.first()) {
                    if is_custom_control_in_context(s, true) {
                        let sf = Surface::classify(&s.name);
                        if sf != Surface::Dials {
                            has_non_dial_ctrl = true;
                            break;
                        }
                        controls.push(CustomControl {
                            row_index: *index,
                            surface: Surface::Dials,
                            short: short_control_label(&s.name),
                        });
                        let (dial_label, is_other) = parse_dial_slot(&s.name);
                        if let Some(existing) = dial_rows.iter_mut().find(|r| r.dial_label.eq_ignore_ascii_case(&dial_label)) {
                            if is_other {
                                if existing.other_row_index.is_none() {
                                    existing.other_row_index = Some(*index);
                                }
                            } else if existing.m_row_index.is_none() {
                                existing.m_row_index = Some(*index);
                            }
                        } else {
                            dial_rows.push(DialWheelRow {
                                dial_label,
                                m_row_index: (!is_other).then_some(*index),
                                other_row_index: is_other.then_some(*index),
                            });
                        }
                        continue;
                    }
                    if s.values.len() == 2 && s.name.to_ascii_lowercase().contains("separate m mode") && separate_toggle.is_none() {
                        separate_toggle = Some(*index);
                        continue;
                    }
                }
                raw_extra.push(li);
            }
            Line::Heading { .. } | Line::NoRecord { .. } | Line::Screen { .. } => raw_extra.push(li),
            _ => {}
        }
    }
    let has_rich = controls.iter().any(|c| rows[c.row_index][0].values.len() >= 10);
    if has_non_dial_ctrl || !has_rich || controls.len() < 4 || dial_rows.len() < 2 {
        return None;
    }
    let has_other_col = dial_rows.iter().any(|r| r.other_row_index.is_some());
    let mode_label = mode_label_from_heading(head_label, controls.first().map(|c| c.row_index), rows);
    let extra_lines = filter_nonempty_extra_lines(lines, &raw_extra);
    Some((end_li, DialWheelPanel {
        mode_label,
        separate_toggle,
        rows: dial_rows,
        has_other_col,
        controls,
        extra_lines,
    }))
}

/// Detect `>= 3` button/dial assignment rows under a Custom Key / Dial heading (excluding Fn Menu grids, My Dial, and dial-only sections).
pub(crate) fn custom_key_panel(lines: &[Line], rows: &[Vec<Setting>], start_li: usize) -> Option<(usize, CustomKeyPanel)> {
    let Line::Heading { depth: head_depth, label: head_label, .. } = lines.get(start_li)? else {
        return None;
    };
    if !is_custom_key_or_dial_heading(head_label)
        || dial_wheel_panel(lines, rows, start_li).is_some()
        || my_dial_grid(lines, rows, start_li).is_some()
    {
        return None;
    }
    let mut end_li = start_li + 1;
    while end_li < lines.len() {
        match &lines[end_li] {
            Line::More | Line::Mode(_) => break,
            Line::Heading { depth, .. } | Line::Row { depth, .. } | Line::Screen { depth, .. } | Line::NoRecord { depth, .. }
                if *depth <= *head_depth => break,
            _ => end_li += 1,
        }
    }
    let mut controls = Vec::new();
    let mut raw_extra = Vec::new();
    for (offset, l) in lines[(start_li + 1)..end_li].iter().enumerate() {
        let li = start_li + 1 + offset;
        match l {
            Line::Row { index, .. } => {
                if let Some(s) = rows.get(*index).and_then(|r| r.first()) {
                    if is_custom_control_in_context(s, true) {
                        controls.push(CustomControl {
                            row_index: *index,
                            surface: Surface::classify(&s.name),
                            short: short_control_label(&s.name),
                        });
                        continue;
                    }
                }
                raw_extra.push(li);
            }
            Line::Heading { .. } | Line::NoRecord { .. } | Line::Screen { .. } => raw_extra.push(li),
            _ => {}
        }
    }
    let has_rich = controls.iter().any(|c| rows[c.row_index][0].values.len() >= 15);
    if controls.len() < 3 || !has_rich {
        return None;
    }
    resolve_panel_surfaces(&mut controls, rows);
    let extra_lines = filter_nonempty_extra_lines(lines, &raw_extra);
    Some((end_li, CustomKeyPanel { controls, extra_lines }))
}

/// One physical control row in the cross-mode button/dial comparison matrix (`Operation Customize` Option C).
pub(crate) struct CrossModeRow {
    pub(crate) short: String,
    pub(crate) surface: Surface,
    pub(crate) cells: Vec<Option<usize>>,
    pub(crate) differs: bool,
}

/// Side-by-side matrix aligning custom button/dial sections across shooting modes (`Still | Movie | Playback`).
pub(crate) struct CrossModeMatrix {
    pub(crate) modes: Vec<String>,
    pub(crate) rows: Vec<CrossModeRow>,
    pub(crate) diff_count: usize,
}

/// Normalize `", movie)"` -> `")"` on control labels so Still and Movie dials align in CrossModeMatrix.
fn normalize_cross_short(short: &str) -> String {
    if let Some(i) = short.to_ascii_lowercase().find(", movie)") {
        format!("{}{}", &short[..i], &short[i + ", movie".len()..])
    } else {
        short.to_string()
    }
}

/// Derive a concise mode column title (`Still`, `Movie`, `Playback`, …) from a heading or its first row.
fn mode_label_from_heading(head_label: &str, first_row_idx: Option<usize>, rows: &[Vec<Setting>]) -> String {
    if let (Some(a), Some(b)) = (head_label.rfind('('), head_label.rfind(')')) {
        if a < b {
            let inner = head_label[a + 1..b].trim();
            if !inner.is_empty() {
                return inner.to_string();
            }
        }
    }
    if let Some(first_name) = first_row_idx.and_then(|i| rows.get(i)).and_then(|r| r.first()).map(|s| s.name.as_str()) {
        let prefix = first_name.split_once(": ").map_or(first_name, |(p, _)| p);
        if let (Some(a), Some(b)) = (prefix.rfind('('), prefix.rfind(')')) {
            if a < b {
                let inner = prefix[a + 1..b].trim();
                if !inner.is_empty() {
                    return inner.to_string();
                }
            }
        }
    }
    short_fn_prefix(head_label, "")
}

/// Structurally build a cross-mode button/dial matrix when a group holds `>= 2` custom-key or dial-wheel sections.
pub(crate) fn cross_mode_matrix(app: &App, lines: &[Line], rows: &[Vec<Setting>]) -> Option<CrossModeMatrix> {
    let mut panels: Vec<(String, Vec<CustomControl>)> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if let Line::Heading { label, .. } = &lines[i] {
            if let Some((end_li, _)) = fn_menu_grid(lines, rows, i) {
                i = end_li;
                continue;
            }
            if let Some((end_li, _)) = my_dial_grid(lines, rows, i) {
                i = end_li;
                continue;
            }
            if let Some((end_li, dial)) = dial_wheel_panel(lines, rows, i) {
                panels.push((dial.mode_label, dial.controls));
                i = end_li;
                continue;
            }
            if let Some((end_li, panel)) = custom_key_panel(lines, rows, i) {
                let m = mode_label_from_heading(label, panel.controls.first().map(|c| c.row_index), rows);
                panels.push((m, panel.controls));
                i = end_li;
                continue;
            }
        }
        i += 1;
    }
    if panels.len() < 2 {
        return None;
    }
    let n_modes = panels.len();
    let modes: Vec<String> = panels.iter().map(|(m, _)| m.clone()).collect();
    let mut cross_rows: Vec<CrossModeRow> = Vec::new();
    for (mi, (_, ctrls)) in panels.iter().enumerate() {
        for ctrl in ctrls {
            let short = normalize_cross_short(&ctrl.short);
            let key = short.to_ascii_lowercase();
            let pos = if let Some(p) = cross_rows.iter().position(|r| r.short.to_ascii_lowercase() == key && r.surface == ctrl.surface) {
                p
            } else {
                cross_rows.push(CrossModeRow {
                    short,
                    surface: ctrl.surface,
                    cells: vec![None; n_modes],
                    differs: false,
                });
                cross_rows.len() - 1
            };
            if cross_rows[pos].cells[mi].is_none() {
                cross_rows[pos].cells[mi] = Some(ctrl.row_index);
            }
        }
    }
    let mut diff_count = 0usize;
    for r in &mut cross_rows {
        let mut vals = r.cells.iter().flatten().map(|&idx| app.row_value(&rows[idx][0]));
        if let Some(first) = vals.next() {
            r.differs = vals.any(|v| v != first);
            if r.differs {
                diff_count += 1;
            }
        }
    }
    Some(CrossModeMatrix {
        modes,
        rows: cross_rows,
        diff_count,
    })
}

fn filter_nonempty_extra_lines(lines: &[Line], raw: &[usize]) -> Vec<usize> {
    raw.iter().copied().enumerate().filter_map(|(pos, li)| {
        let Line::Heading { depth, .. } = &lines[li] else { return Some(li) };
        let has_child = raw[pos + 1..].iter().any(|&next_li| match &lines[next_li] {
            Line::Row { depth: d, .. } | Line::Screen { depth: d, .. } | Line::NoRecord { depth: d, .. } => *d > *depth,
            _ => false,
        });
        has_child.then_some(li)
    }).collect()
}

fn line_depth(line: &Line) -> usize {
    line.depth()
}

/// Resolve a semantic role keyword (like `"focus"`, `"expos"`, `"play"`, `"shoot"`, `"net"`, `"setup"`)
/// to this schema's actual tab name, falling back to `fallback`.
fn resolve_schema_tab(tabs: &[String], needle: &str, fallback: &str) -> String {
    tabs.iter()
        .find(|t| t.to_ascii_lowercase().contains(needle))
        .cloned()
        .unwrap_or_else(|| fallback.to_string())
}

impl App {
    fn build_option_tab_map(&self) -> std::collections::HashMap<String, (usize, String)> {
        let mut map: std::collections::HashMap<String, (usize, String)> = Default::default();
        for (i, s) in self.schema.settings.iter().enumerate() {
            let tab = s.row_tab.as_ref().unwrap_or(&s.tab);
            let mut insert_key = |k: &str| {
                let low = k.to_ascii_lowercase();
                map.entry(low).or_insert_with(|| (i, tab.clone()));
            };
            insert_key(&s.name);
            if let Some(last) = s.row.last() {
                insert_key(last);
            }
            if let Some(first) = s.row.first() {
                insert_key(first);
            }
        }
        map
    }

    fn lookup_option_tab(&self, q: &str) -> Option<(usize, String)> {
        let sig = (self.schema_gen, self.schema.settings.len());
        let matches_setting = |idx: usize, expected_tab: &str| {
            self.schema.settings.get(idx).is_some_and(|s| {
                let tab = s.row_tab.as_ref().unwrap_or(&s.tab);
                tab == expected_tab
                    && (s.name.eq_ignore_ascii_case(q)
                        || s.row.last().is_some_and(|r| r.eq_ignore_ascii_case(q))
                        || s.row.first().is_some_and(|r| r.eq_ignore_ascii_case(q)))
            })
        };
        if let Some((cached_sig, ref map)) = *self.caches.option_tab_cache.borrow() {
            if cached_sig == sig {
                match map.get(q) {
                    None => return None,
                    Some((idx, tab)) if matches_setting(*idx, tab) => return Some((*idx, tab.clone())),
                    Some(_) => {}
                }
            }
        }
        let map = self.build_option_tab_map();
        let hit = map.get(q).cloned();
        *self.caches.option_tab_cache.borrow_mut() = Some((sig, map));
        hit
    }

    fn categorize_option_in_tabs(&self, label: &str, tabs: &[String]) -> (String, Option<(usize, String, String)>) {
        let q = label.trim().to_ascii_lowercase();
        if q.is_empty() || matches!(q.as_str(), "not set" | "off" | "follow custom (still)" | "follow custom (movie)") {
            return ("Other".to_string(), None);
        }
        // 1. Exact case-insensitive match against schema setting/menu labels -> uses the camera's own tab!
        if let Some((idx, tab)) = self.lookup_option_tab(q.as_str()) {
            return (tab.clone(), Some((idx, q, tab)));
        }
        // 2. Generic photography domain fallback mapped to the schema's own tab list
        let contains_any = |keys: &[&str]| keys.iter().any(|k| q.contains(k));
        if contains_any(&[
            "wi-fi", "wifi", "bluetooth", "network", "smartphone", "remote", "usb", "stream", "lan", "cloud",
        ]) {
            return (resolve_schema_tab(tabs, "net", "Network"), None);
        }
        if contains_any(&[
            "playback", "protect", "rating", "delete", "ftp", "voice", "iptc", "crop", "clip flag", "send to", "enlarge", "slide",
        ]) {
            return (resolve_schema_tab(tabs, "play", "Playback"), None);
        }
        if contains_any(&[
            "focus", "af", "mf", "peaking", "tracking", "subject", "eye", "dmf", "spot", "zone",
        ]) {
            return (resolve_schema_tab(tabs, "focus", "Focus"), None);
        }
        if contains_any(&[
            "iso", "expos", "exp.", "meter", "flash", "white bal", "wb", "color", "colour", "creative",
            "picture prof", "zebra", "ael", "fel", "aperture", "shutter", "dro", "gamma", "lut",
            "flicker", "anti-flick", "step", "ev", "awb", "iris",
        ]) {
            return (resolve_schema_tab(tabs, "expos", "Exposure/Color"), None);
        }
        if contains_any(&[
            "disp", "monitor", "finder", "bright", "touch", "dial", "wheel", "menu", "power",
            "lock", "beep", "volume", "grid", "level", "custom", "fn", "live view", "panel", "deactivate",
        ]) {
            return (resolve_schema_tab(tabs, "setup", "Setup"), None);
        }
        if contains_any(&[
            "drive", "bracket", "interval", "zoom", "steadyshot", "silent", "shoot", "rec", "movie",
            "s&q", "aspect", "media", "folder", "memory", "pre-capture", "speed boost", "cnt sht",
            "pixel shift", "selftimer", "self-timer", "audio", "mic", "timecode", "marker", "raw",
            "jpeg", "heif", "file format", "aps-c", "recall", "release", "framing", "auto framing",
        ]) {
            return (resolve_schema_tab(tabs, "shoot", "Shooting"), None);
        }
        ("Other".to_string(), None)
    }

    /// Group `offered` `(value, label)` pairs into ordered categories following `menu_tabs`, with `"Other"` last.
    pub(crate) fn option_categories(&self, offered: &[(i64, String)]) -> Vec<(String, Vec<usize>)> {
        let sig = (self.schema_gen, self.schema.settings.len());
        let tabs = self.menu_tabs();
        if let Some((c_sig, ref c_tabs, ref c_offered, ref spots, ref res)) = *self.caches.option_cats_last.borrow() {
            if c_sig == sig
                && c_tabs == &tabs
                && c_offered.as_slice() == offered
                && spots.iter().all(|(idx, q, expected_tab)| {
                    self.schema.settings.get(*idx).is_some_and(|s| {
                        s.row_tab.as_ref().unwrap_or(&s.tab) == expected_tab
                            && (s.name.eq_ignore_ascii_case(q)
                                || s.row.last().is_some_and(|r| r.eq_ignore_ascii_case(q))
                                || s.row.first().is_some_and(|r| r.eq_ignore_ascii_case(q)))
                    })
                })
            {
                return res.clone();
            }
        }
        let mut by_cat: Vec<(String, Vec<usize>)> = Vec::new();
        let mut spots: Vec<(usize, String, String)> = Vec::new();
        for (idx, (_, label)) in offered.iter().enumerate() {
            let (cat, spot) = self.categorize_option_in_tabs(label, &tabs);
            if let Some(sp) = spot {
                if !spots.iter().any(|x| x.0 == sp.0 && x.1 == sp.1) {
                    spots.push(sp);
                }
            }
            match by_cat.iter_mut().find(|(c, _)| c == &cat) {
                Some((_, idxs)) => idxs.push(idx),
                None => by_cat.push((cat, vec![idx])),
            }
        }
        by_cat.sort_by_key(|(cat, _)| {
            if cat == "Other" {
                (2, usize::MAX)
            } else if let Some(pos) = tabs.iter().position(|t| t == cat) {
                (0, pos)
            } else {
                (1, usize::MAX)
            }
        });
        *self.caches.option_cats_last.borrow_mut() = Some((sig, tabs, offered.to_vec(), spots, by_cat.clone()));
        by_cat
    }

    /// Whether a flat choice setting qualifies for the 2-column Categorized Function Picker (`>= 25` options,
    /// or `>= 22` on a physical button/dial control, not a tree or ordered numeric scale).
    pub(crate) fn is_categorized_picker(s: &Setting, offered_count: usize) -> bool {
        (offered_count >= 25 || (offered_count >= 22 && is_custom_control_setting(s)))
            && s.option_tree().is_none()
            && !crate::pages::detail::is_ordered_scale(s)
    }

    /// Whether a coalesced `FnMenuGrid` is closed (only when its primary heading and all coalesced siblings are folded).
    pub(crate) fn fn_menu_grid_is_closed(&self, tab: &str, gname: &str, fold_id: &[String], grid: &FnMenuGrid) -> bool {
        self.folded.contains(&Self::fold_key(tab, gname, fold_id))
            && grid
                .extra_fold_ids
                .iter()
                .all(|eid| self.folded.contains(&Self::fold_key(tab, gname, eid)))
    }

}

/// Display context for `menu_cross_mode_matrix_ui`.
pub(crate) struct CrossModeCtx<'a> {
    pub(crate) tab: &'a str,
    pub(crate) gname: &'a str,
    pub(crate) active_rows: &'a [Vec<Setting>],
    pub(crate) current: Option<usize>,
    pub(crate) moved: bool,
    pub(crate) foreign: bool,
}


mod ui;
#[cfg(test)]
mod tests;

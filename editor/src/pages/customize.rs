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

/// Structural 2×6 tile layout extracted from a heading containing `<prefix>: Upper/Lower 1..6` rows.
pub(crate) struct FnMenuGrid {
    pub(crate) groups: Vec<FnMenuGroup>,
    pub(crate) extra_lines: Vec<usize>,
}

/// Detect `>= 6` Fn Menu slot rows (`Upper 1..6` / `Lower 1..6`) under heading `lines[start_li]`.
pub(crate) fn fn_menu_grid(lines: &[Line], rows: &[Vec<Setting>], start_li: usize) -> Option<(usize, FnMenuGrid)> {
    let Line::Heading { depth: head_depth, label: head_label, .. } = lines.get(start_li)? else {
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
    // Keep only non-empty subheadings in extra_lines so fully-consumed headings don't leave empty labels.
    extra_lines = filter_nonempty_extra_lines(lines, &extra_lines);
    let groups = groups.into_iter().map(|(_, g)| g).collect();
    Some((end_li, FnMenuGrid { groups, extra_lines }))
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
    match line {
        Line::Heading { depth, .. }
        | Line::Row { depth, .. }
        | Line::Screen { depth, .. }
        | Line::NoRecord { depth, .. } => *depth,
        Line::More | Line::Mode(_) => 0,
    }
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
        if let Some((cached_sig, ref map)) = *self.option_tab_cache.borrow() {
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
        *self.option_tab_cache.borrow_mut() = Some((sig, map));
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
        if let Some((c_sig, ref c_tabs, ref c_offered, ref spots, ref res)) = *self.option_cats_last.borrow() {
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
        *self.option_cats_last.borrow_mut() = Some((sig, tabs, offered.to_vec(), spots, by_cat.clone()));
        by_cat
    }

    /// Whether a flat choice setting qualifies for the 2-column Categorized Function Picker (`>= 25` options,
    /// or `>= 22` on a physical button/dial control, not a tree or ordered numeric scale).
    pub(crate) fn is_categorized_picker(s: &Setting, offered_count: usize) -> bool {
        (offered_count >= 25 || (offered_count >= 22 && is_custom_control_setting(s)))
            && s.option_tree().is_none()
            && !crate::pages::detail::is_ordered_scale(s)
    }

    /// Shared collapsible heading renderer with optional right-aligned summary badge. Returns `true` when open.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn menu_collapsible_heading_with_summary_ui(
        &self,
        ui: &mut egui::Ui,
        label: &str,
        summary: Option<(&str, bool)>,
        depth: usize,
        path: &[String],
        at: &[i64],
        tab: &str,
        gname: &str,
        moved: bool,
        fold: &mut Option<Vec<String>>,
    ) -> bool {
        let id = menu_rows::fold_id(path, at);
        let closed = self.folded.contains(&Self::fold_key(tab, gname, &id));
        ui.horizontal_wrapped(|ui| {
            ui.add_space(14.0 * depth as f32);
            let head = RichText::new(format!("{} {label}", if closed { "⏵" } else { "⏷" })).strong();
            let chosen = self.item_head.as_ref() == Some(&id);
            let head = if chosen { head.background_color(ui.visuals().selection.bg_fill) } else { head };
            let r = ui.add(egui::Label::new(head).sense(egui::Sense::click()))
                .on_hover_text(if closed {
                    "A row of the camera's menu that holds the settings under it: click to show them"
                } else {
                    "A row of the camera's menu that holds the settings under it: click to fold them"
                });
            if r.clicked() {
                *fold = Some(id.clone());
            }
            if let Some((text, accent)) = summary {
                let c = if accent { ui.visuals().selection.stroke.color } else { tone::weak(ui.visuals()) };
                let mut rt = RichText::new(text).small().color(c);
                if accent {
                    rt = rt.strong();
                }
                let small_font = egui::TextStyle::Small.resolve(ui.style());
                let text_w = ui.fonts(|f| f.layout_no_wrap(text.to_string(), small_font, Color32::WHITE).size().x);
                let wrap_mode = if text_w <= (ui.max_rect().width() - 8.0).max(0.0) {
                    egui::TextWrapMode::Extend
                } else {
                    egui::TextWrapMode::Truncate
                };
                ui.add(egui::Label::new(rt).wrap_mode(wrap_mode)).on_hover_text(text);
            }
            if chosen && moved {
                r.scroll_to_me(None);
            }
        });
        !closed
    }

    /// Shared collapsible heading renderer used by specialized menu layouts (`custom_hold_matrix`, `fn_menu_grid`,
    /// `custom_key_panel`). Returns `true` when open and its contents should be rendered.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn menu_collapsible_heading_ui(
        &self,
        ui: &mut egui::Ui,
        label: &str,
        depth: usize,
        path: &[String],
        at: &[i64],
        tab: &str,
        gname: &str,
        moved: bool,
        fold: &mut Option<Vec<String>>,
    ) -> bool {
        self.menu_collapsible_heading_with_summary_ui(ui, label, None, depth, path, at, tab, gname, moved, fold)
    }

    /// Render any ungrouped lines (`extra_lines`: headings + non-control rows) below a specialized panel.
    #[allow(clippy::too_many_arguments)]
    fn menu_extra_lines_ui(
        &mut self,
        ui: &mut egui::Ui,
        lines: &[Line],
        extra_lines: &[usize],
        tab: &str,
        gname: &str,
        base_depth: usize,
        active_rows: &[Vec<Setting>],
        current: Option<usize>,
        foreign: bool,
        fold: &mut Option<Vec<String>>,
        pick_item: &mut Option<(String, String)>,
    ) {
        if extra_lines.is_empty() {
            return;
        }
        ui.add_space(4.0);
        egui::Grid::new(("custom_extra", self.target, base_depth, extra_lines[0]))
            .num_columns(2)
            .spacing([16.0, 4.0])
            .show(ui, |ui| {
                let mut hidden_under: Option<usize> = None;
                for &li in extra_lines {
                    let row_depth = line_depth(&lines[li]);
                    if hidden_under.is_some_and(|d| row_depth > d) {
                        continue;
                    }
                    hidden_under = None;
                    let rel_indent = 14.0 * row_depth.saturating_sub(base_depth) as f32;
                    match &lines[li] {
                        Line::Heading { label, depth, path, at } => {
                            let id = menu_rows::fold_id(path, at);
                            let closed = self.folded.contains(&Self::fold_key(tab, gname, &id));
                            if closed {
                                hidden_under = Some(*depth);
                            }
                            ui.horizontal(|ui| {
                                ui.add_space(14.0 * depth.saturating_sub(base_depth) as f32);
                                let chosen = self.item_head.as_ref() == Some(&id);
                                let mut txt = RichText::new(format!("{} {label}", if closed { "⏵" } else { "⏷" })).strong();
                                if chosen {
                                    txt = txt.background_color(ui.visuals().selection.bg_fill);
                                }
                                if ui.add(egui::Label::new(txt).sense(egui::Sense::click())).clicked() {
                                    *fold = Some(id);
                                }
                            });
                            ui.label("");
                            ui.end_row();
                        }
                        Line::NoRecord { label, .. } => {
                            ui.horizontal(|ui| {
                                ui.add_space(rel_indent);
                                ui.label(RichText::new(label).color(tone::weak(ui.visuals())));
                            });
                            ui.label("");
                            ui.end_row();
                        }
                        Line::Row { index, .. } | Line::Screen { index, .. } => {
                            let row = &active_rows[*index];
                            let s = &row[0];
                            let edited = row.iter().any(|l| self.changed(l));
                            let selected = Some(*index) == current;
                            ui.horizontal(|ui| {
                                ui.add_space(rel_indent);
                                let label_txt = self.setting_title(s);
                                let mut txt = RichText::new(if edited { format!("{EDIT_MARK} {label_txt}") } else { label_txt });
                                if foreign && !selected {
                                    txt = txt.weak();
                                } else if edited {
                                    txt = txt.color(tone::edit(ui.visuals())).strong();
                                }
                                if ui.selectable_label(selected, txt).clicked() {
                                    *pick_item = Some((s.name.clone(), s.key.clone()));
                                    self.focus = Focus::Items;
                                }
                            });
                            let mut vtxt = RichText::new(self.row_value(s));
                            if foreign && !selected {
                                vtxt = vtxt.weak();
                            } else if edited {
                                vtxt = vtxt.color(tone::edit(ui.visuals())).strong();
                            }
                            ui.label(vtxt);
                            ui.end_row();
                        }
                        Line::More | Line::Mode(_) => {}
                    }
                }
            });
    }

    /// Render a camera-style 2×6 tile grid for an `Fn Menu Settings` heading (`Upper 1..6` / `Lower 1..6`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn menu_fn_menu_grid_ui(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        depth: usize,
        path: &[String],
        at: &[i64],
        lines: &[Line],
        grid: &FnMenuGrid,
        tab: &str,
        gname: &str,
        active_rows: &[Vec<Setting>],
        current: Option<usize>,
        moved: bool,
        foreign: bool,
        fold: &mut Option<Vec<String>>,
        pick_item: &mut Option<(String, String)>,
    ) {
        if !self.menu_collapsible_heading_ui(ui, label, depth, path, at, tab, gname, moved, fold) {
            return;
        }
        let fold_id = menu_rows::fold_id(path, at);
        let tab_state_id = egui::Id::new(("fn_grid_tab", tab, gname, &fold_id));
        let mut active_idx = ui.ctx().data(|d| d.get_temp::<usize>(tab_state_id)).unwrap_or(0);
        if active_idx >= grid.groups.len() {
            active_idx = 0;
        }
        // Reveal the tile containing `current` when jumping via search or arrow navigation.
        if self.item_strip.is_none() {
            if let Some(cur) = current {
                if let Some(pos) = grid.groups.iter().position(|g| g.upper.contains(&Some(cur)) || g.lower.contains(&Some(cur))) {
                    active_idx = pos;
                    ui.ctx().data_mut(|d| d.insert_temp(tab_state_id, active_idx));
                }
            }
        }
        let mode_strip_idx = match &self.item_strip {
            Some(ItemStrip::FnMode { fold_id: f, idx }) if self.focus == Focus::Items && f == &fold_id => {
                Some((*idx).min(grid.groups.len().saturating_sub(1)))
            }
            _ => None,
        };

        let v = ui.visuals().clone();
        let indent = 14.0 * (depth + 1) as f32;
        let inner_w = (ui.available_width() - indent).max(160.0);
        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 0, bottom: 0 })
            .show(ui, |ui| {
                ui.set_max_width(inner_w);
                if grid.groups.len() >= 2 {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Fn set:").small().color(tone::weak(&v)));
                        for (gi, g) in grid.groups.iter().enumerate() {
                            let r = ui.selectable_label(gi == active_idx, &g.short_label);
                            if mode_strip_idx == Some(gi) {
                                ui.painter().rect_stroke(r.rect, 3.0_f32, egui::Stroke::new(1.5_f32, v.selection.stroke.color), egui::StrokeKind::Inside);
                                if moved {
                                    r.scroll_to_me(None);
                                }
                            }
                            if r.clicked() {
                                active_idx = gi;
                                ui.ctx().data_mut(|d| d.insert_temp(tab_state_id, active_idx));
                                self.focus = Focus::Items;
                                self.item_strip = Some(ItemStrip::FnMode { fold_id: fold_id.clone(), idx: gi });
                                self.item_head = None;
                            }
                        }
                    });
                    ui.add_space(4.0);
                }
                let grp = &grid.groups[active_idx];
                let cols: usize = if inner_w >= 460.0 { 6 } else if inner_w >= 250.0 { 3 } else { 2 };
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new(("fn_grid_cols", tab, gname, &fold_id)), cols));
                // Each tile has 6 px left/right inner margin (12 px total), and cols-1 horizontal gaps of 6 px.
                let outer_tile_w = ((inner_w - (cols.saturating_sub(1) as f32) * 6.0) / cols as f32).max(60.0);
                let tile_w = (outer_tile_w - 12.0).max(48.0);
                egui::Grid::new(("fn_menu_grid", tab, gname, &fold_id, active_idx, cols))
                    .num_columns(cols)
                    .spacing([6.0, 6.0])
                    .show(ui, |ui| {
                        for (row_tag, slots) in [("U", &grp.upper), ("L", &grp.lower)] {
                            for (si, slot_opt) in slots.iter().enumerate() {
                                let slot_tag = format!("{row_tag}{}", si + 1);
                                match slot_opt {
                                    None => {
                                        egui::Frame::new()
                                            .fill(v.faint_bg_color)
                                            .stroke(v.widgets.noninteractive.bg_stroke)
                                            .corner_radius(5.0)
                                            .inner_margin(egui::Margin::symmetric(6, 5))
                                            .show(ui, |ui| {
                                                ui.set_width(tile_w);
                                                ui.set_max_width(tile_w);
                                                ui.label(RichText::new(slot_tag).small().color(tone::weak(&v)));
                                                ui.label(RichText::new("—").small().color(tone::weak(&v)));
                                            });
                                    }
                                    Some(row_idx) => {
                                        let row = &active_rows[*row_idx];
                                        let s = &row[0];
                                        let edited = row.iter().any(|l| self.changed(l));
                                        let selected = Some(*row_idx) == current;
                                        let val = self.row_value(s);
                                        let fill = if selected {
                                            tone::mix(tone::raised(&v), v.selection.bg_fill, 0.24)
                                        } else {
                                            tone::raised(&v)
                                        };
                                        let stroke = if selected {
                                            egui::Stroke::new(1.5_f32, v.selection.stroke.color)
                                        } else if edited {
                                            egui::Stroke::new(1.0_f32, tone::edit(&v).gamma_multiply(0.8))
                                        } else {
                                            v.widgets.noninteractive.bg_stroke
                                        };
                                        let resp = egui::Frame::new()
                                            .fill(fill)
                                            .stroke(stroke)
                                            .corner_radius(5.0)
                                            .inner_margin(egui::Margin::symmetric(6, 5))
                                            .show(ui, |ui| {
                                                ui.set_width(tile_w);
                                                ui.set_max_width(tile_w);
                                                ui.set_min_height(36.0);
                                                ui.horizontal(|ui| {
                                                    let tag_col = if selected { v.selection.stroke.color } else { tone::weak(&v) };
                                                    ui.label(RichText::new(slot_tag).small().strong().color(tag_col));
                                                    if edited {
                                                        ui.label(RichText::new(EDIT_MARK).small().color(tone::edit(&v)));
                                                    }
                                                });
                                                let mut val_txt = RichText::new(if val.is_empty() { "—" } else { &val }).small();
                                                if edited {
                                                    val_txt = val_txt.color(tone::edit(&v)).strong();
                                                } else if foreign && !selected {
                                                    val_txt = val_txt.weak();
                                                }
                                                ui.add(egui::Label::new(val_txt).truncate().selectable(false));
                                            })
                                            .response
                                            .interact(egui::Sense::click())
                                            .on_hover_text(format!("{}\nCurrent: {val}\nClick to choose function", s.name))
                                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                                        if resp.clicked() {
                                            *pick_item = Some((s.name.clone(), s.key.clone()));
                                            self.focus = Focus::Items;
                                            self.item_strip = None;
                                            self.cross_col = si % cols;
                                        }
                                        if selected && moved {
                                            resp.scroll_to_me(None);
                                        }
                                    }
                                }
                                if (si + 1) % cols == 0 {
                                    ui.end_row();
                                }
                            }
                            if slots.len() % cols != 0 {
                                ui.end_row();
                            }
                        }
                    });
                self.menu_extra_lines_ui(ui, lines, &grid.extra_lines, tab, gname, depth + 1, active_rows, current, foreign, fold, pick_item);
            });
        ui.add_space(4.0);
    }

    /// Render the camera's 4×3 My Dial grid (`Front dial`, `Rear Dial L`, `Rear Dial R`, `Control Wheel` × `My Dial 1..3`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn menu_my_dial_grid_ui(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        depth: usize,
        path: &[String],
        at: &[i64],
        lines: &[Line],
        grid: &MyDialGrid,
        tab: &str,
        gname: &str,
        active_rows: &[Vec<Setting>],
        current: Option<usize>,
        moved: bool,
        foreign: bool,
        fold: &mut Option<Vec<String>>,
        pick_item: &mut Option<(String, String)>,
    ) {
        if !self.menu_collapsible_heading_with_summary_ui(
            ui, label, Some(("Shared across Still & Movie", false)), depth, path, at, tab, gname, moved, fold,
        ) {
            return;
        }
        let fold_id = menu_rows::fold_id(path, at);
        let v = ui.visuals().clone();
        let indent = 14.0 * (depth + 1) as f32;
        let inner_w = (ui.available_width() - indent).max(200.0);
        let dial_w = (inner_w * 0.24).clamp(80.0, 140.0);
        let slot_w = ((inner_w - dial_w - 36.0) / 3.0).clamp(72.0, 180.0);
        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 0, bottom: 0 })
            .show(ui, |ui| {
                ui.set_max_width(inner_w);
                ui.label(RichText::new("Temporary dial assignments toggled by a custom key; shared across Still, Movie, and S&Q.").small().color(tone::weak(&v)));
                ui.add_space(4.0);
                egui::Grid::new(("my_dial_grid", tab, gname, &fold_id, self.target))
                    .num_columns(4)
                    .striped(true)
                    .spacing([10.0, 4.0])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Dial / Wheel").strong());
                        for h in ["My Dial 1", "My Dial 2", "My Dial 3"] {
                            ui.label(RichText::new(h).strong());
                        }
                        ui.end_row();
                        for mr in &grid.rows {
                            ui.horizontal(|ui| {
                                ui.set_max_width(dial_w);
                                ui.label(RichText::new(&mr.dial_name).strong());
                            });
                            for cell in mr.slots {
                                let Some(ri) = cell else {
                                    ui.label(RichText::new("—").color(tone::weak(&v)));
                                    continue;
                                };
                                let row = &active_rows[ri];
                                let s = &row[0];
                                let edited = row.iter().any(|l| self.changed(l));
                                let selected = Some(ri) == current;
                                let val_str = self.row_value(s);
                                let shown = if edited { format!("{EDIT_MARK} {val_str}") } else { val_str.clone() };
                                let mut vt = RichText::new(shown);
                                if edited {
                                    vt = vt.color(tone::edit(&v)).strong();
                                } else if foreign && !selected {
                                    vt = vt.weak();
                                }
                                let resp = ui.horizontal(|ui| {
                                    ui.set_max_width(slot_w);
                                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                                    ui.selectable_label(selected, vt).on_hover_text(format!("{}\nCurrent: {val_str}\nClick to choose function", s.name))
                                }).inner;
                                if resp.clicked() {
                                    *pick_item = Some((s.name.clone(), s.key.clone()));
                                    self.focus = Focus::Items;
                                    self.item_strip = None;
                                }
                                if selected && moved {
                                    resp.scroll_to_me(None);
                                }
                            }
                            ui.end_row();
                        }
                    });
                self.menu_extra_lines_ui(ui, lines, &grid.extra_lines, tab, gname, depth + 1, active_rows, current, foreign, fold, pick_item);
            });
        ui.add_space(4.0);
    }

    /// Render a camera-style `Dial/Wheel` card with `[✓] Separate M mode and other modes` checkbox and M / Other grid.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn menu_dial_wheel_panel_ui(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        depth: usize,
        path: &[String],
        at: &[i64],
        lines: &[Line],
        panel: &DialWheelPanel,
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
        let active_menu = self.menu_shown();
        let active_is_movie = active_menu.as_deref().is_some_and(|m| m.eq_ignore_ascii_case("Movie") || m.eq_ignore_ascii_case("S&Q") || m.eq_ignore_ascii_case("S&Q / Time-lapse"));
        let panel_is_movie = panel.mode_label.eq_ignore_ascii_case("Movie");
        let matches_active = active_menu.as_deref().is_some_and(|_| active_is_movie == panel_is_movie);
        let summary_text = if panel_is_movie {
            if matches_active { "Movie & S&Q (Active menu mode)" } else { "Movie & S&Q" }
        } else if active_is_movie {
            "Stills only (Setup lists both Still & Movie)"
        } else {
            "Stills"
        };
        if !self.menu_collapsible_heading_with_summary_ui(
            ui, label, Some((summary_text, matches_active)), depth, path, at, tab, gname, moved, fold,
        ) {
            return;
        }
        let fold_id = menu_rows::fold_id(path, at);
        let v = ui.visuals().clone();
        let indent = 14.0 * (depth + 1) as f32;
        let inner_w = (ui.available_width() - indent).max(200.0);
        let num_cols = if panel.has_other_col { 3 } else { 2 };
        let dial_w = (inner_w * 0.28).clamp(86.0, 150.0);
        let col_w = ((inner_w - dial_w - 28.0) / (num_cols - 1) as f32).clamp(80.0, 210.0);

        let mut separated = true;
        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 0, bottom: 0 })
            .show(ui, |ui| {
                ui.set_max_width(inner_w);
                if let Some(sep_ri) = panel.separate_toggle {
                    let s = &active_rows[sep_ri][0];
                    if let Some((on_v, off_v)) = crate::pages::menu_view::registered_pair(s).or_else(|| {
                        let on = s.values.iter().find(|(_, l)| l.to_ascii_lowercase().starts_with("on")).map(|(val, _)| *val)?;
                        let off = s.values.iter().find(|(_, l)| l.to_ascii_lowercase().starts_with("off")).map(|(val, _)| *val)?;
                        Some((on, off))
                    }) {
                        let cur_v = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
                        separated = cur_v == Some(on_v);
                        let mut chk = separated;
                        let can_toggle = editable && self.shape_ok(s) && self.locked_why(s, self.target).is_none();
                        let edited = active_rows[sep_ri].iter().any(|l| self.changed(l));
                        ui.horizontal_wrapped(|ui| {
                            let lbl = if edited { format!("{EDIT_MARK} Separate M mode and other modes") } else { "Separate M mode and other modes".to_string() };
                            let resp = ui.add_enabled(can_toggle, egui::Checkbox::new(&mut chk, lbl))
                                .on_hover_text("When checked, dials can be customized differently in M mode vs P/A/S modes.");
                            if resp.changed() {
                                actions.push(Action::Set(self.target, s.slot(), if chk { on_v } else { off_v }));
                                *pick_item = Some((s.name.clone(), s.key.clone()));
                            }
                            if !separated {
                                ui.label(RichText::new("(Unchecked: Other modes follow M Mode)").small().color(tone::weak(&v)));
                            }
                        });
                        ui.add_space(4.0);
                    }
                }
                if panel_is_movie {
                    ui.label(RichText::new("Movie dial slots set to \"Follow Custom\" inherit your Stills dial assignment until customized here.").small().color(tone::weak(&v)));
                }
                egui::Grid::new(("dial_wheel_grid", tab, gname, &fold_id, self.target))
                    .num_columns(num_cols)
                    .striped(true)
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Dial / Wheel").strong());
                        if panel.has_other_col {
                            ui.label(RichText::new(if panel_is_movie { "Movie / S&Q M" } else { "M Mode" }).strong());
                            ui.label(RichText::new("Other Modes (P / A / S)").strong());
                        } else {
                            ui.label(RichText::new(if panel_is_movie { "Movie / S&Q Dial" } else { "Assigned Function" }).strong());
                        }
                        ui.end_row();
                        let draw_cell = |app: &mut Self, ui: &mut egui::Ui, cell: Option<usize>, muted: bool, pick_item: &mut Option<(String, String)>| {
                            let Some(ri) = cell else {
                                ui.label(RichText::new("—").color(tone::weak(&v)));
                                return;
                            };
                            let row = &active_rows[ri];
                            let s = &row[0];
                            let edited = row.iter().any(|l| app.changed(l));
                            let selected = Some(ri) == current;
                            let val_str = app.row_value(s);
                            let mut disp = val_str.clone();
                            if panel_is_movie && val_str.eq_ignore_ascii_case("Follow Custom") {
                                disp = "Follow Custom (uses Stills)".to_string();
                            }
                            let shown = if edited { format!("{EDIT_MARK} {disp}") } else { disp };
                            let mut vt = RichText::new(shown);
                            if edited {
                                vt = vt.color(tone::edit(&v)).strong();
                            } else if (foreign || muted) && !selected {
                                vt = vt.weak();
                            }
                            let hover = if muted {
                                format!("{}\nCurrent: {val_str}\nUnchecked \"Separate M mode\": camera uses M Mode setting. Click to view/edit anyway.", s.name)
                            } else {
                                format!("{}\nCurrent: {val_str}\nClick to choose function", s.name)
                            };
                            let resp = ui.horizontal(|ui| {
                                ui.set_max_width(col_w);
                                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                                ui.selectable_label(selected, vt).on_hover_text(hover)
                            }).inner;
                            if resp.clicked() {
                                *pick_item = Some((s.name.clone(), s.key.clone()));
                                app.focus = Focus::Items;
                                app.item_strip = None;
                            }
                            if selected && moved {
                                resp.scroll_to_me(None);
                            }
                        };
                        for dr in &panel.rows {
                            ui.horizontal(|ui| {
                                ui.set_max_width(dial_w);
                                ui.label(RichText::new(&dr.dial_label).strong());
                            });
                            draw_cell(self, ui, dr.m_row_index, false, pick_item);
                            if panel.has_other_col {
                                draw_cell(self, ui, dr.other_row_index, !separated, pick_item);
                            }
                            ui.end_row();
                        }
                    });
                self.menu_extra_lines_ui(ui, lines, &panel.extra_lines, tab, gname, depth + 1, active_rows, current, foreign, fold, pick_item);
            });
        ui.add_space(4.0);
    }

    /// Surface filter pills + width-bounded 2-column control list for Custom Key / Dial sections.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn menu_custom_key_panel_ui(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        depth: usize,
        path: &[String],
        at: &[i64],
        lines: &[Line],
        panel: &CustomKeyPanel,
        tab: &str,
        gname: &str,
        active_rows: &[Vec<Setting>],
        current: Option<usize>,
        moved: bool,
        foreign: bool,
        fold: &mut Option<Vec<String>>,
        pick_item: &mut Option<(String, String)>,
    ) {
        if !self.menu_collapsible_heading_ui(ui, label, depth, path, at, tab, gname, moved, fold) {
            return;
        }
        let fold_id = menu_rows::fold_id(path, at);
        let surf_id = egui::Id::new(("ck_surface", tab, gname, &fold_id));
        let mut active_surf = ui.ctx().data(|d| d.get_temp::<Option<Surface>>(surf_id)).unwrap_or(None);
        if moved && self.item_strip.is_none() {
            if let Some(cur) = current {
                if let Some(ctrl) = panel.controls.iter().find(|c| c.row_index == cur) {
                    if active_surf.is_some_and(|s| s != ctrl.surface) {
                        active_surf = None;
                        ui.ctx().data_mut(|d| d.insert_temp(surf_id, active_surf));
                    }
                }
            }
        }
        let populated: Vec<(Surface, usize)> = Surface::ALL
            .iter()
            .copied()
            .filter_map(|sf| {
                let n = panel.controls.iter().filter(|c| c.surface == sf).count();
                (n > 0).then_some((sf, n))
            })
            .collect();
        let surf_strip_idx = match &self.item_strip {
            Some(ItemStrip::CustomKeySurface { fold_id: f, idx }) if self.focus == Focus::Items && f == &fold_id => {
                Some((*idx).min(populated.len()))
            }
            _ => None,
        };

        let v = ui.visuals().clone();
        let indent = 14.0 * (depth + 1) as f32;
        let inner_w = (ui.available_width() - indent).max(160.0);
        let col1_w = (inner_w * 0.44).clamp(110.0, 220.0);
        let col2_w = (inner_w - col1_w - 14.0).max(90.0);
        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 0, bottom: 0 })
            .show(ui, |ui| {
                ui.set_max_width(inner_w);
                if populated.len() >= 2 {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Surface:").small().color(tone::weak(&v)));
                        let r_all = ui.selectable_label(active_surf.is_none(), format!("All ({})", panel.controls.len()));
                        if surf_strip_idx == Some(0) {
                            ui.painter().rect_stroke(r_all.rect, 3.0_f32, egui::Stroke::new(1.5_f32, v.selection.stroke.color), egui::StrokeKind::Inside);
                            if moved {
                                r_all.scroll_to_me(None);
                            }
                        }
                        if r_all.clicked() {
                            active_surf = None;
                            ui.ctx().data_mut(|d| d.insert_temp(surf_id, active_surf));
                            self.focus = Focus::Items;
                            self.item_strip = Some(ItemStrip::CustomKeySurface { fold_id: fold_id.clone(), idx: 0 });
                            self.item_head = None;
                        }
                        for (pi, &(sf, n)) in populated.iter().enumerate() {
                            let r = ui.selectable_label(active_surf == Some(sf), format!("{} ({n})", sf.label()));
                            if surf_strip_idx == Some(1 + pi) {
                                ui.painter().rect_stroke(r.rect, 3.0_f32, egui::Stroke::new(1.5_f32, v.selection.stroke.color), egui::StrokeKind::Inside);
                                if moved {
                                    r.scroll_to_me(None);
                                }
                            }
                            if r.clicked() {
                                active_surf = Some(sf);
                                ui.ctx().data_mut(|d| d.insert_temp(surf_id, active_surf));
                                self.focus = Focus::Items;
                                self.item_strip = Some(ItemStrip::CustomKeySurface { fold_id: fold_id.clone(), idx: 1 + pi });
                                self.item_head = None;
                            }
                        }
                    });
                    ui.add_space(4.0);
                }

                egui::Grid::new(("ck_list", tab, gname, &fold_id, active_surf.map(|s| s.label())))
                    .num_columns(2)
                    .striped(true)
                    .spacing([14.0, 3.0])
                    .show(ui, |ui| {
                        for ctrl in panel.controls.iter().filter(|c| active_surf.is_none_or(|f| c.surface == f)) {
                            let row = &active_rows[ctrl.row_index];
                            let s = &row[0];
                            let edited = row.iter().any(|l| self.changed(l));
                            let selected = Some(ctrl.row_index) == current;
                            let mut name_rt = RichText::new(if edited { format!("{EDIT_MARK} {}", ctrl.short) } else { ctrl.short.clone() });
                            if edited {
                                name_rt = name_rt.color(tone::edit(&v)).strong();
                            } else if foreign && !selected {
                                name_rt = name_rt.weak();
                            }
                            let r1 = ui.horizontal(|ui| {
                                ui.set_max_width(col1_w);
                                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                                ui.selectable_label(selected, name_rt)
                                    .on_hover_text(&s.name)
                            }).inner;
                            let val_str = self.row_value(s);
                            let mut val_rt = RichText::new(&val_str);
                            if edited {
                                val_rt = val_rt.color(tone::edit(&v)).strong();
                            } else if foreign && !selected {
                                val_rt = val_rt.weak();
                            }
                            let r2 = ui.horizontal(|ui| {
                                ui.set_max_width(col2_w);
                                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                                ui.selectable_label(selected, val_rt)
                                    .on_hover_text(&val_str)
                            }).inner;
                            if r1.clicked() || r2.clicked() {
                                *pick_item = Some((s.name.clone(), s.key.clone()));
                                self.focus = Focus::Items;
                                self.item_strip = None;
                            }
                            if selected && moved {
                                r1.scroll_to_me(None);
                            }
                            ui.end_row();
                        }
                    });

                self.menu_extra_lines_ui(ui, lines, &panel.extra_lines, tab, gname, depth + 1, active_rows, current, foreign, fold, pick_item);
            });
        ui.add_space(4.0);
    }

    /// Side-by-side matrix aligning custom button/dial assignments across modes (Option C inside Option A).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn menu_cross_mode_matrix_ui(
        &mut self,
        ui: &mut egui::Ui,
        matrix: &CrossModeMatrix,
        tab: &str,
        gname: &str,
        active_rows: &[Vec<Setting>],
        current: Option<usize>,
        moved: bool,
        foreign: bool,
        pick_item: &mut Option<(String, String)>,
    ) {
        let surf_id = egui::Id::new(("ck_cross_surf", tab, gname));
        let diff_id = egui::Id::new(("ck_cross_diff", tab, gname));
        let mut active_surf = ui.ctx().data(|d| d.get_temp::<Option<Surface>>(surf_id)).unwrap_or(None);
        let mut diff_only = ui.ctx().data(|d| d.get_temp::<bool>(diff_id)).unwrap_or(false);
        let populated: Vec<(Surface, usize)> = Surface::ALL
            .iter()
            .copied()
            .filter_map(|sf| {
                let n = matrix.rows.iter().filter(|r| r.surface == sf).count();
                (n > 0).then_some((sf, n))
            })
            .collect();
        let filter_count = if populated.len() >= 2 { 1 + populated.len() + 1 } else { 1 };
        let cross_strip_idx = match self.item_strip {
            Some(ItemStrip::CrossFilter { idx }) if self.focus == Focus::Items => Some(idx.min(filter_count - 1)),
            _ => None,
        };
        let v = ui.visuals().clone();
        ui.horizontal_wrapped(|ui| {
            if populated.len() >= 2 {
                ui.label(RichText::new("Surface:").small().color(tone::weak(&v)));
                let r_all = ui.selectable_label(active_surf.is_none(), format!("All ({})", matrix.rows.len()));
                if cross_strip_idx == Some(0) {
                    ui.painter().rect_stroke(r_all.rect, 3.0_f32, egui::Stroke::new(1.5_f32, v.selection.stroke.color), egui::StrokeKind::Inside);
                    if moved {
                        r_all.scroll_to_me(None);
                    }
                }
                if r_all.clicked() {
                    active_surf = None;
                    ui.ctx().data_mut(|d| d.insert_temp(surf_id, active_surf));
                    self.focus = Focus::Items;
                    self.item_strip = Some(ItemStrip::CrossFilter { idx: 0 });
                    self.item_head = None;
                }
                for (pi, &(sf, n)) in populated.iter().enumerate() {
                    let r = ui.selectable_label(active_surf == Some(sf), format!("{} ({n})", sf.label()));
                    if cross_strip_idx == Some(1 + pi) {
                        ui.painter().rect_stroke(r.rect, 3.0_f32, egui::Stroke::new(1.5_f32, v.selection.stroke.color), egui::StrokeKind::Inside);
                        if moved {
                            r.scroll_to_me(None);
                        }
                    }
                    if r.clicked() {
                        active_surf = Some(sf);
                        ui.ctx().data_mut(|d| d.insert_temp(surf_id, active_surf));
                        self.focus = Focus::Items;
                        self.item_strip = Some(ItemStrip::CrossFilter { idx: 1 + pi });
                        self.item_head = None;
                    }
                }
                ui.separator();
            }
            let cb_idx = filter_count - 1;
            let cb = ui.checkbox(&mut diff_only, format!("Only differences ({})", matrix.diff_count));
            if cross_strip_idx == Some(cb_idx) {
                ui.painter().rect_stroke(cb.rect.expand(1.5_f32), 3.0_f32, egui::Stroke::new(1.5_f32, v.selection.stroke.color), egui::StrokeKind::Inside);
                if moved {
                    cb.scroll_to_me(None);
                }
            }
            if cb.changed() {
                ui.ctx().data_mut(|d| d.insert_temp(diff_id, diff_only));
                self.focus = Focus::Items;
                self.item_strip = Some(ItemStrip::CrossFilter { idx: cb_idx });
                self.item_head = None;
            }
        });
        ui.add_space(4.0);

        let avail = ui.available_width().max(260.0);
        let n_modes = matrix.modes.len().max(1);
        let ctrl_w = (avail * 0.24).clamp(90.0, 170.0);
        let col_w = ((avail - ctrl_w - 14.0 * n_modes as f32) / n_modes as f32).clamp(80.0, 220.0);

        let visible: Vec<&CrossModeRow> = matrix
            .rows
            .iter()
            .filter(|r| active_surf.is_none_or(|sf| r.surface == sf))
            .filter(|r| !diff_only || r.differs)
            .collect();
        if visible.is_empty() {
            ui.label(RichText::new("No custom controls match the active filter.").small().color(tone::weak(&v)));
            return;
        }
        egui::Grid::new(("ck_cross_matrix", tab, gname, active_surf.map(|s| s.label()), diff_only))
            .num_columns(1 + n_modes)
            .striped(true)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                ui.label(RichText::new("Control").strong());
                for m in &matrix.modes {
                    ui.label(RichText::new(m).strong());
                }
                ui.end_row();
                for row in visible {
                    ui.horizontal(|ui| {
                        ui.set_max_width(ctrl_w);
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                        let mut rt = RichText::new(&row.short);
                        if row.differs {
                            rt = rt.color(tone::differs_ink(&v)).strong();
                        }
                        ui.label(rt).on_hover_text(format!("{} ({})", row.short, row.surface.label()));
                    });
                    for (col_i, cell) in row.cells.iter().enumerate() {
                        let Some(ri) = *cell else {
                            ui.label(RichText::new("—").color(tone::weak(&v)));
                            continue;
                        };
                        let s = &active_rows[ri][0];
                        let edited = active_rows[ri].iter().any(|l| self.changed(l));
                        let selected = Some(ri) == current;
                        let val_str = self.row_value(s);
                        let shown = if edited { format!("{EDIT_MARK} {val_str}") } else { val_str.clone() };
                        let mut vt = RichText::new(shown);
                        if edited {
                            vt = vt.color(tone::edit(&v)).strong();
                        } else if foreign && !selected {
                            vt = vt.weak();
                        } else if row.differs {
                            vt = vt.color(tone::differs_ink(&v));
                        }
                        let resp = ui.horizontal(|ui| {
                            ui.set_max_width(col_w);
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                            ui.selectable_label(selected, vt)
                                .on_hover_text(format!("{}\nCurrent: {val_str}\nClick to choose function", s.name))
                        }).inner;
                        if resp.clicked() {
                            *pick_item = Some((s.name.clone(), s.key.clone()));
                            self.focus = Focus::Items;
                            self.item_strip = None;
                            self.cross_col = col_i;
                        }
                        if selected && moved {
                            resp.scroll_to_me(None);
                        }
                    }
                    ui.end_row();
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fn_menu_grid_and_custom_key_panel_detect_operation_customize_structurally() {
        let mut app = App::new(vec![], Prefs::default());
        app.open_sample_now();

        let rows = app.tab_groups("Setup").into_iter().find(|(g, _, _)| g == "Operation Customize").unwrap().2;
        let lines = app.group_lines(&rows);

        let mut fn_grids = Vec::new();
        let mut key_panels = Vec::new();
        for (li, l) in lines.iter().enumerate() {
            if let Line::Heading { label, .. } = l {
                if let Some((_, grid)) = fn_menu_grid(&lines, &rows, li) {
                    fn_grids.push((label.clone(), grid));
                } else if let Some((_, panel)) = custom_key_panel(&lines, &rows, li) {
                    key_panels.push((label.clone(), panel));
                }
            }
        }
        assert_eq!(fn_grids.len(), 2, "Still/Movie and Playback Fn Menu Settings grids");
        let still_mv = fn_grids.iter().find(|(lbl, _)| lbl.contains("Still")).unwrap();
        assert_eq!(still_mv.1.groups.len(), 2, "Still + Movie mode tabs inside Fn Menu Settings");
        assert!(still_mv.1.groups.iter().all(|g| g.upper.iter().all(Option::is_some) && g.lower.iter().all(Option::is_some)));

        let pb_grid = fn_grids.iter().find(|(lbl, _)| lbl.contains("Playback")).unwrap();
        assert_eq!(pb_grid.1.groups.len(), 1);
        assert!(pb_grid.1.groups[0].upper.iter().all(Option::is_some));

        let key_panels: Vec<_> = key_panels;
        assert_eq!(key_panels.len(), 3, "Still, Movie, and Playback Custom Key sections");
        let still_keys = key_panels.iter().find(|(lbl, _)| lbl.contains("Still")).unwrap();
        assert_eq!(still_keys.1.controls.len(), 14);
        assert!(still_keys.1.controls.iter().any(|c| c.surface == Surface::Top));
        assert!(still_keys.1.controls.iter().any(|c| c.surface == Surface::Rear));
        assert!(still_keys.1.controls.iter().any(|c| c.surface == Surface::DPad));
        assert!(still_keys.1.controls.iter().any(|c| c.surface == Surface::Front));
        assert!(still_keys.1.controls.iter().any(|c| c.surface == Surface::Lens));

        let pb_keys = key_panels.iter().find(|(lbl, _)| lbl.contains("Setting")).unwrap();
        let pb_shorts: Vec<&str> = pb_keys.1.controls.iter().map(|c| c.short.as_str()).collect();
        assert_eq!(pb_shorts, ["AEL", "AF-ON", "MOVIE", "C3", "Fn", "C4", "C1", "C2", "C5"], "Playback Custom Key Setting matches camera Rear/Top/Front order");

        // Dial Customize holds 4x2 Still/Movie DialWheelPanel (with Separate M mode toggle) + 4x3 MyDialGrid
        let dial_rows = app.tab_groups("Setup").into_iter().find(|(g, _, _)| g == "Dial Customize").unwrap().2;
        let dial_lines = app.group_lines(&dial_rows);
        let mut dial_panels = Vec::new();
        let mut my_dial = None;
        for (li, l) in dial_lines.iter().enumerate() {
            if let Line::Heading { label, .. } = l {
                if let Some((_, dw)) = dial_wheel_panel(&dial_lines, &dial_rows, li) {
                    dial_panels.push((label.clone(), dw));
                } else if let Some((_, md)) = my_dial_grid(&dial_lines, &dial_rows, li) {
                    my_dial = Some(md);
                }
            }
        }
        assert_eq!(dial_panels.len(), 2, "Still and Movie Dial/Wheel sections in Dial Customize");
        assert!(dial_panels.iter().all(|(_, p)| p.rows.len() == 4 && p.separate_toggle.is_some() && p.has_other_col));
        let md = my_dial.expect("My Dial Settings 4x3 grid");
        assert_eq!(md.rows.len(), 4);
        let dial_cross = cross_mode_matrix(&app, &dial_lines, &dial_rows).expect("Dial Customize cross-mode matrix");
        assert_eq!(dial_cross.modes, vec!["Still", "Movie"]);
        assert_eq!(dial_cross.rows.len(), 8, "Still & Movie dials align 1-to-1 without My Dial pollution");

        // Categorized function picker covers Custom Button and Fn Menu options cleanly
        let custom5 = &rows[still_keys.1.controls[0].row_index][0];
        let offered = app.offered_values(custom5, 0);
        assert!(App::is_categorized_picker(custom5, offered.len()));
        let cats = app.option_categories(&offered);
        assert!(cats.len() >= 5, "custom button options span multiple camera tabs: {cats:?}");
        let other_count = cats.iter().find(|(c, _)| c == "Other").map_or(0, |(_, v)| v.len());
        assert!(other_count * 5 < offered.len(), "at least 80% categorized into tabs ({other_count}/{})", offered.len());

        // Cross-mode button matrix aligns controls across Still / Movie / Playback sections
        let matrix = cross_mode_matrix(&app, &lines, &rows).expect("cross-mode custom key matrix");
        assert_eq!(matrix.modes.len(), 3, "expected 3 modes: {:?}", matrix.modes);
        assert!(matrix.rows.len() >= 14, "aligned controls across modes");
        assert!(matrix.diff_count >= 1, "at least one control differs across modes");
    }
}

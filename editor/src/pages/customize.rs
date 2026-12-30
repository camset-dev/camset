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
}

/// Parse a declarative surface name from `camera.ui.panels[*].controls[*].surface`.
fn surface_from_spec(name: &str) -> Option<Surface> {
    match name {
        "rear" => Some(Surface::Rear),
        "dpad" => Some(Surface::DPad),
        "top" => Some(Surface::Top),
        "front" => Some(Surface::Front),
        "lens" => Some(Surface::Lens),
        "dials" => Some(Surface::Dials),
        _ => None,
    }
}

fn key_to_row_map(rows: &[Vec<Setting>]) -> std::collections::HashMap<&str, usize> {
    let mut map = std::collections::HashMap::with_capacity(rows.len());
    for (ri, grp) in rows.iter().enumerate() {
        if let Some(s) = grp.first() {
            map.insert(s.key.as_str(), ri);
        }
    }
    map
}

fn panel_span_keys<'a>(lines: &[Line], rows: &'a [Vec<Setting>], start_li: usize) -> Option<(usize, std::collections::HashSet<&'a str>)> {
    let Line::Heading { depth: head_depth, .. } = lines.get(start_li)? else {
        return None;
    };
    let mut end_li = start_li + 1;
    let mut span_keys = std::collections::HashSet::new();
    while end_li < lines.len() {
        match &lines[end_li] {
            Line::More | Line::Mode(_) => break,
            Line::Heading { depth, .. } | Line::Row { depth, .. } | Line::Screen { depth, .. } | Line::NoRecord { depth, .. }
                if *depth <= *head_depth => break,
            Line::Row { index, .. } => {
                if let Some(s) = rows.get(*index).and_then(|r| r.first()) {
                    span_keys.insert(s.key.as_str());
                }
                end_li += 1;
            }
            _ => end_li += 1,
        }
    }
    Some((end_li, span_keys))
}

fn panel_matches_heading(p: &camset_editor::schema::UiPanelSpec, head_label: &str, base_label: &str) -> bool {
    p.heading.last().is_some_and(|h| {
        h == head_label || h == base_label || crate::menu_rows::drawn(h) == base_label
    })
}

fn heading_base_label(head_label: &str, head_path: &[String]) -> String {
    head_path
        .last()
        .map(|s| crate::menu_rows::drawn(s))
        .filter(|s| !s.is_empty())
        .unwrap_or(head_label)
        .to_string()
}

/// Apply declarative surface assignments from `camera.ui.panels` (`kind == "custom_keys"`) when available.
fn apply_declarative_surfaces(controls: &mut [CustomControl], rows: &[Vec<Setting>], ui_spec: Option<&camset_editor::schema::CameraUi>) {
    let Some(ui) = ui_spec else { return };
    for panel in ui.panels.iter().filter(|p| p.kind == "custom_keys") {
        for c in controls.iter_mut() {
            let Some(key) = rows.get(c.row_index).and_then(|r| r.first()).map(|s| s.key.as_str()) else { continue };
            if let Some(cs) = panel.controls.iter().find(|cs| cs.key == key) {
                if let Some(sf) = surface_from_spec(&cs.surface) {
                    c.surface = sf;
                }
                if !cs.short_label.is_empty() {
                    c.short = cs.short_label.clone();
                }
                if let Some(ref xs) = cs.cross_short_label {
                    if !xs.is_empty() {
                        c.cross_short = xs.clone();
                    }
                }
            }
        }
    }
}

/// One 2×6 mode bank inside an Fn Menu grid.
pub(crate) struct FnMenuGroup {
    pub(crate) short_label: String,
    pub(crate) upper: [Option<usize>; 6],
    pub(crate) lower: [Option<usize>; 6],
}

/// Declarative 2×6 tile layout loaded from `camera.ui.panels` (`kind == "fn_menu"`),
/// coalescing immediately following sibling headings sharing the same base row label.
pub(crate) struct FnMenuGrid {
    pub(crate) groups: Vec<FnMenuGroup>,
    pub(crate) extra_lines: Vec<usize>,
    pub(crate) display_label: Option<String>,
    pub(crate) extra_fold_ids: Vec<Vec<String>>,
}

/// Match a declarative `fn_menu` panel under heading `lines[start_li]`, coalescing adjacent
/// sibling headings whose rows belong to the same panel.
pub(crate) fn fn_menu_grid(
    lines: &[Line],
    rows: &[Vec<Setting>],
    start_li: usize,
    ui_spec: Option<&camset_editor::schema::CameraUi>,
) -> Option<(usize, FnMenuGrid)> {
    let Line::Heading { depth: head_depth, label: head_label, path: head_path, .. } = lines.get(start_li)? else {
        return None;
    };
    let base_label = heading_base_label(head_label, head_path);
    let panel = ui_spec?.panels.iter().find(|p| {
        p.kind == "fn_menu" && !p.fn_groups.is_empty() && panel_matches_heading(p, head_label, &base_label)
    })?;
    let (mut end_li, mut span_keys) = panel_span_keys(lines, rows, start_li)?;
    let panel_keys: std::collections::HashSet<&str> = panel
        .fn_groups
        .iter()
        .flat_map(|g| g.upper.iter().chain(&g.lower).filter_map(Option::as_deref))
        .collect();
    if span_keys.iter().filter(|k| panel_keys.contains(**k)).count() == 0 {
        return None;
    }

    let mut coalesced = 1usize;
    let mut extra_fold_ids = Vec::new();
    while let Some(Line::Heading { depth, label, path, at }) = lines.get(end_li) {
        let sib_base = heading_base_label(label, path);
        if *depth != *head_depth || !sib_base.eq_ignore_ascii_case(&base_label) {
            break;
        }
        let Some((next_end, next_keys)) = panel_span_keys(lines, rows, end_li) else {
            break;
        };
        if !next_keys.iter().any(|k| panel_keys.contains(*k)) {
            break;
        }
        coalesced += 1;
        extra_fold_ids.push(crate::menu_rows::fold_id(path, at));
        span_keys.extend(next_keys);
        end_li = next_end;
    }

    let row_by_key = key_to_row_map(rows);
    let mut used_rows = std::collections::HashSet::new();
    let mut groups = Vec::new();
    for fg in &panel.fn_groups {
        let mut upper = [None; 6];
        let mut lower = [None; 6];
        let mut any_in_span = false;
        for (si, key_opt) in fg.upper.iter().take(6).enumerate() {
            if let Some(k) = key_opt.as_deref().filter(|k| span_keys.contains(*k)) {
                if let Some(&ri) = row_by_key.get(k) {
                    upper[si] = Some(ri);
                    used_rows.insert(ri);
                    any_in_span = true;
                }
            }
        }
        for (si, key_opt) in fg.lower.iter().take(6).enumerate() {
            if let Some(k) = key_opt.as_deref().filter(|k| span_keys.contains(*k)) {
                if let Some(&ri) = row_by_key.get(k) {
                    lower[si] = Some(ri);
                    used_rows.insert(ri);
                    any_in_span = true;
                }
            }
        }
        if any_in_span {
            let short = fg
                .short_label
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(fg.label.as_str())
                .to_string();
            groups.push(FnMenuGroup { short_label: short, upper, lower });
        }
    }
    if groups.is_empty() {
        return None;
    }

    let raw_extra: Vec<usize> = ((start_li + 1)..end_li)
        .filter(|&li| match &lines[li] {
            Line::Row { index, .. } => !used_rows.contains(index),
            Line::Heading { .. } | Line::NoRecord { .. } | Line::Screen { .. } => true,
            _ => false,
        })
        .collect();
    let extra_lines = filter_nonempty_extra_lines(lines, &raw_extra);
    let display_label = panel
        .display_label
        .clone()
        .or_else(|| (coalesced > 1 || (groups.len() >= 2 && head_label != &base_label)).then_some(base_label));
    Some((end_li, FnMenuGrid { groups, extra_lines, display_label, extra_fold_ids }))
}

/// One physical control inside a `CustomKeyPanel`.
pub(crate) struct CustomControl {
    pub(crate) row_index: usize,
    pub(crate) surface: Surface,
    pub(crate) short: String,
    pub(crate) cross_short: String,
}

/// Declarative camera-surface panel loaded from `camera.ui.panels` (`kind == "custom_keys"`).
pub(crate) struct CustomKeyPanel {
    pub(crate) controls: Vec<CustomControl>,
    pub(crate) extra_lines: Vec<usize>,
}

pub(crate) struct MyDialRow {
    pub(crate) dial_name: String,
    pub(crate) slots: [Option<usize>; 3],
}

pub(crate) struct MyDialGrid {
    pub(crate) set_labels: Vec<String>,
    pub(crate) rows: Vec<MyDialRow>,
    pub(crate) extra_lines: Vec<usize>,
}

/// Match a declarative `my_dial` panel under heading `lines[start_li]`.
pub(crate) fn my_dial_grid(
    lines: &[Line],
    rows: &[Vec<Setting>],
    start_li: usize,
    ui_spec: Option<&camset_editor::schema::CameraUi>,
) -> Option<(usize, MyDialGrid)> {
    let Line::Heading { label: head_label, path: head_path, .. } = lines.get(start_li)? else {
        return None;
    };
    let base_label = heading_base_label(head_label, head_path);
    let panel = ui_spec?.panels.iter().find(|p| {
        p.kind == "my_dial" && !p.my_dial_sets.is_empty() && panel_matches_heading(p, head_label, &base_label)
    })?;
    let (end_li, span_keys) = panel_span_keys(lines, rows, start_li)?;
    let row_by_key = key_to_row_map(rows);

    let mut used_rows = std::collections::HashSet::new();
    let mut dial_rows: Vec<MyDialRow> = Vec::new();
    let set_labels: Vec<String> = panel.my_dial_sets.iter().take(3).map(|s| s.label.clone()).collect();
    for (si, set) in panel.my_dial_sets.iter().take(3).enumerate() {
        for slot in &set.slots {
            if !span_keys.contains(slot.key.as_str()) {
                continue;
            }
            let Some(&ri) = row_by_key.get(slot.key.as_str()) else { continue };
            used_rows.insert(ri);
            if let Some(existing) = dial_rows.iter_mut().find(|r| r.dial_name.eq_ignore_ascii_case(&slot.slot_label)) {
                if existing.slots[si].is_none() {
                    existing.slots[si] = Some(ri);
                }
            } else {
                let mut slots = [None, None, None];
                slots[si] = Some(ri);
                dial_rows.push(MyDialRow { dial_name: slot.slot_label.clone(), slots });
            }
        }
    }
    if dial_rows.is_empty() {
        return None;
    }
    let raw_extra: Vec<usize> = ((start_li + 1)..end_li)
        .filter(|&li| match &lines[li] {
            Line::Row { index, .. } => !used_rows.contains(index),
            Line::Heading { .. } | Line::NoRecord { .. } | Line::Screen { .. } => true,
            _ => false,
        })
        .collect();
    let extra_lines = filter_nonempty_extra_lines(lines, &raw_extra);
    Some((end_li, MyDialGrid { set_labels, rows: dial_rows, extra_lines }))
}

pub(crate) struct DialWheelRow {
    pub(crate) dial_label: String,
    pub(crate) m_row_index: Option<usize>,
    pub(crate) other_row_index: Option<usize>,
}

pub(crate) struct DialWheelPanel {
    pub(crate) mode_label: String,
    pub(crate) separate_toggle: Option<usize>,
    pub(crate) separate_pair: Option<(i64, i64)>,
    pub(crate) follow_custom_values: Vec<i64>,
    pub(crate) rows: Vec<DialWheelRow>,
    pub(crate) has_other_col: bool,
    pub(crate) controls: Vec<CustomControl>,
    pub(crate) extra_lines: Vec<usize>,
}

/// Match a declarative `dial_wheel` panel under heading `lines[start_li]`.
pub(crate) fn dial_wheel_panel(
    lines: &[Line],
    rows: &[Vec<Setting>],
    start_li: usize,
    ui_spec: Option<&camset_editor::schema::CameraUi>,
) -> Option<(usize, DialWheelPanel)> {
    let Line::Heading { label: head_label, path: head_path, .. } = lines.get(start_li)? else {
        return None;
    };
    let base_label = heading_base_label(head_label, head_path);
    let (end_li, span_keys) = panel_span_keys(lines, rows, start_li)?;
    let panel = ui_spec?.panels.iter().filter(|p| {
        p.kind == "dial_wheel" && !p.slots.is_empty() && panel_matches_heading(p, head_label, &base_label)
    }).max_by_key(|p| {
        p.slots
            .iter()
            .filter(|sl| {
                sl.m_key.as_deref().is_some_and(|k| span_keys.contains(k))
                    || sl.other_key.as_deref().is_some_and(|k| span_keys.contains(k))
                    || span_keys.contains(sl.key.as_str())
            })
            .count()
    })?;
    let row_by_key = key_to_row_map(rows);
    let mut used_rows = std::collections::HashSet::new();
    let mut dial_rows = Vec::new();
    for sl in &panel.slots {
        let m_row_index = sl
            .m_key
            .as_deref()
            .or((!sl.key.is_empty()).then_some(sl.key.as_str()))
            .filter(|k| span_keys.contains(*k))
            .and_then(|k| row_by_key.get(k).copied());
        let other_row_index = sl
            .other_key
            .as_deref()
            .filter(|k| span_keys.contains(*k))
            .and_then(|k| row_by_key.get(k).copied());
        if m_row_index.is_none() && other_row_index.is_none() {
            continue;
        }
        if let Some(ri) = m_row_index {
            used_rows.insert(ri);
        }
        if let Some(ri) = other_row_index {
            used_rows.insert(ri);
        }
        dial_rows.push(DialWheelRow { dial_label: sl.label.clone(), m_row_index, other_row_index });
    }
    if dial_rows.is_empty() {
        return None;
    }
    let separate_toggle = panel
        .separate_key
        .as_deref()
        .filter(|k| span_keys.contains(*k))
        .and_then(|k| row_by_key.get(k).copied());
    if let Some(si) = separate_toggle {
        used_rows.insert(si);
    }
    let mut controls = Vec::new();
    for cs in &panel.controls {
        if !span_keys.contains(cs.key.as_str()) {
            continue;
        }
        if let Some(&ri) = row_by_key.get(cs.key.as_str()) {
            let short = if cs.short_label.is_empty() { rows[ri][0].name.clone() } else { cs.short_label.clone() };
            let cross_short = cs.cross_short_label.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| short.clone());
            controls.push(CustomControl {
                row_index: ri,
                surface: surface_from_spec(&cs.surface).unwrap_or(Surface::Dials),
                short,
                cross_short,
            });
            used_rows.insert(ri);
        }
    }
    let has_other_col = dial_rows.iter().any(|r| r.other_row_index.is_some());
    let mode_label = panel
        .display_label
        .clone()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| mode_label_from_heading(head_label, controls.first().map(|c| c.row_index), rows));
    let raw_extra: Vec<usize> = ((start_li + 1)..end_li)
        .filter(|&li| match &lines[li] {
            Line::Row { index, .. } => !used_rows.contains(index),
            Line::Heading { .. } | Line::NoRecord { .. } | Line::Screen { .. } => true,
            _ => false,
        })
        .collect();
    let extra_lines = filter_nonempty_extra_lines(lines, &raw_extra);
    Some((
        end_li,
        DialWheelPanel {
            mode_label,
            separate_toggle,
            separate_pair: panel.separate_on_value.zip(panel.separate_off_value),
            follow_custom_values: panel.follow_custom_values.clone(),
            rows: dial_rows,
            has_other_col,
            controls,
            extra_lines,
        },
    ))
}

/// Match a declarative `custom_keys` panel under heading `lines[start_li]`.
pub(crate) fn custom_key_panel(
    lines: &[Line],
    rows: &[Vec<Setting>],
    start_li: usize,
    ui_spec: Option<&camset_editor::schema::CameraUi>,
) -> Option<(usize, CustomKeyPanel)> {
    let Line::Heading { label: head_label, path: head_path, .. } = lines.get(start_li)? else {
        return None;
    };
    let base_label = heading_base_label(head_label, head_path);
    let (end_li, span_keys) = panel_span_keys(lines, rows, start_li)?;
    let panel = ui_spec?.panels.iter().filter(|p| {
        p.kind == "custom_keys" && !p.controls.is_empty() && panel_matches_heading(p, head_label, &base_label)
    }).max_by_key(|p| {
        p.controls.iter().filter(|c| span_keys.contains(c.key.as_str())).count()
    })?;
    let row_by_key = key_to_row_map(rows);
    let mut used_rows = std::collections::HashSet::new();
    let mut controls = Vec::new();
    for cs in &panel.controls {
        if !span_keys.contains(cs.key.as_str()) {
            continue;
        }
        if let Some(&ri) = row_by_key.get(cs.key.as_str()) {
            let short = if cs.short_label.is_empty() { rows[ri][0].name.clone() } else { cs.short_label.clone() };
            let cross_short = cs.cross_short_label.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| short.clone());
            controls.push(CustomControl {
                row_index: ri,
                surface: surface_from_spec(&cs.surface).unwrap_or(Surface::Rear),
                short,
                cross_short,
            });
            used_rows.insert(ri);
        }
    }
    if controls.is_empty() {
        return None;
    }
    apply_declarative_surfaces(&mut controls, rows, ui_spec);
    let raw_extra: Vec<usize> = ((start_li + 1)..end_li)
        .filter(|&li| match &lines[li] {
            Line::Row { index, .. } => !used_rows.contains(index),
            Line::Heading { .. } | Line::NoRecord { .. } | Line::Screen { .. } => true,
            _ => false,
        })
        .collect();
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
    short_fn_prefix_generic(head_label)
}

fn short_fn_prefix_generic(prefix: &str) -> String {
    if let (Some(a), Some(b)) = (prefix.rfind('('), prefix.rfind(')')) {
        if a < b {
            let inner = prefix[a + 1..b].trim();
            if !inner.is_empty() {
                return inner.to_string();
            }
        }
    }
    prefix.to_string()
}

/// Structurally build a cross-mode button/dial matrix when a group holds `>= 2` custom-key or dial-wheel sections.
pub(crate) fn cross_mode_matrix(app: &App, lines: &[Line], rows: &[Vec<Setting>]) -> Option<CrossModeMatrix> {
    let ui_spec = app.schema.camera.ui.as_ref();
    let mut panels: Vec<(String, Vec<CustomControl>)> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if let Line::Heading { label, .. } = &lines[i] {
            if let Some((end_li, _)) = fn_menu_grid(lines, rows, i, ui_spec) {
                i = end_li;
                continue;
            }
            if let Some((end_li, _)) = my_dial_grid(lines, rows, i, ui_spec) {
                i = end_li;
                continue;
            }
            if let Some((end_li, dial)) = dial_wheel_panel(lines, rows, i, ui_spec) {
                panels.push((dial.mode_label, dial.controls));
                i = end_li;
                continue;
            }
            if let Some((end_li, panel)) = custom_key_panel(lines, rows, i, ui_spec) {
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
            let short = ctrl.cross_short.clone();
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

impl App {
    /// Group `offered` `(value, label)` pairs using declarative `s.picker_categories`.
    pub(crate) fn option_categories_for(&self, s: &Setting, offered: &[(i64, String)]) -> Vec<(String, Vec<usize>)> {
        let mut out: Vec<(String, Vec<usize>)> = Vec::new();
        for (cat, codes) in &s.picker_categories {
            let idxs: Vec<usize> = offered.iter().enumerate()
                .filter_map(|(i, (code, _))| codes.contains(code).then_some(i))
                .collect();
            if !idxs.is_empty() {
                out.push((cat.clone(), idxs));
            }
        }
        out
    }

    /// Whether a flat choice setting qualifies for the 2-column Categorized Function Picker.
    pub(crate) fn is_categorized_picker(s: &Setting, _offered_count: usize) -> bool {
        !s.picker_categories.is_empty()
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

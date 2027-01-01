use super::*;
use serde_json::{json, Value};

pub(super) enum UntickPlan {
    Direct(Vec<Action>),
    Resolved { acts: Vec<Action>, ask: Box<UntickAsk>, like_camera: bool },
}

impl App {
    /// The Main page for `target`, as the window's: the definition's pages (Stills, Movie, …),
    /// the tiles of page `set` with their values and, for a tile holding one setting that can be
    /// changed, that setting as a row; then every setting the tiles show, as rows. In a camera's menu that names its
    /// tiles (`menu_tile_set`), those, and no buttons of the Main page's own for the others (`sets` empty).
    pub(super) fn web_main(&self, target: usize, set: usize, menu: Option<&str>) -> Value {
        let pages = self.schema.camera.main_tiles.as_ref().map_or(&[][..], |m| m.0.as_slice());
        let tied = menu.map(|m| self.menu_tile_sets(m)).unwrap_or_default();
        let (active_idx, names, set_ids): (usize, Vec<&str>, Vec<usize>) = if tied.len() == 1 {
            (tied[0], Vec::new(), Vec::new())
        } else if tied.len() > 1 {
            let active = if tied.contains(&set) {
                set
            } else {
                self.set_mode(target)
                    .and_then(|mode| tied.iter().copied().find(|&i| pages.get(i).is_some_and(|p| p.name == mode)))
                    .unwrap_or(tied[0])
            };
            let names = tied.iter().filter_map(|&i| pages.get(i).map(|p| p.name.as_str())).collect();
            (active, names, tied)
        } else {
            let clamped = if set < pages.len() { set } else { 0 };
            let names = pages.iter().map(|p| p.name.as_str()).collect();
            (clamped, names, (0..pages.len()).collect())
        };
        let Some(doc) = &self.doc else { return json!({ "sets": names, "set_ids": set_ids, "set": active_idx, "tiles": [], "rows": [] }) };
        let editable = self.editable();
        let (mut tiles, mut rows) = (Vec::new(), Vec::new());
        let active_set_name = pages.get(active_idx).map(|p| p.name.as_str());
        for tile in pages.get(active_idx).map_or(&[][..], |p| p.tiles.as_slice()) {
            let caption = tile.caption.as_str();
            let (resolved, badge_override) = self.main_tile_resolved(doc, target, active_set_name, tile);
            let settings: Vec<&Setting> = resolved.iter().map(|(s, _)| s).collect();
            let changed = settings.iter().any(|s| Self::setting_changed_in(doc, target, s));
            let shoot_info = crate::pages::main_page::is_shoot_mode_tile(tile)
                .then(|| self.shoot_mode_tile_info(doc, target, active_set_name, tile));
            let compact_other = if shoot_info.is_none() && badge_override.is_none() {
                self.compact_non_shoot_tile_info(doc, target, tile)
            } else {
                None
            };
            // every record holding the setting, this one first, as a change on the page sets them all
            let linked = |s: &Setting| self.web_linked(target, &s.key).map(|mut l| {
                l.sort_by_key(|o| o.key != s.key);
                l
            });
            let tile_txt = if let Some(info) = &shoot_info {
                info.tile_badge.clone()
            } else if let Some((badge, _)) = &badge_override {
                badge.clone()
            } else if let Some((short, _)) = &compact_other {
                short.clone()
            } else {
                self.web_tile_text(doc, target, tile, &settings)
            };
            let mut t = json!({
                "caption": caption,
                "text": tile_txt,
                "changed": changed,
                "col_span": tile.span(),
            });
            if let Some(page) = tile.page.as_deref().filter(|p| !p.is_empty()) {
                t["page"] = json!(page);
            }
            // a number with no name yet says why on hover, and a value the camera keeps in more than one record what
            // changing it changes (`copy_note`), as the window's tile does; Shoot Mode & compact badges add full details
            let mut why: Vec<String> = Vec::new();
            if let Some(info) = &shoot_info {
                if !info.hover_details.is_empty() {
                    why.push(info.hover_details.clone());
                }
            } else if let Some((_, ov_hover)) = &badge_override {
                if !ov_hover.is_empty() {
                    why.push(ov_hover.clone());
                }
            } else if let Some((_, full_hover)) = &compact_other {
                if !full_hover.is_empty() {
                    why.push(full_hover.clone());
                }
            } else if tile.kind == TileKind::Fraction && target > 0 && !self.expert_tech_details() {
                why.push(crate::main_page::FRACTION_MEMORY_HOVER.to_string());
            } else if target > 0 && !settings.is_empty() && settings.iter().all(|s| !kept_in(s, target)) {
                why.push(crate::main_page::LIVE_ONLY_MEMORY_HOVER.to_string());
            }
            why.extend(settings.iter().filter_map(|s| self.unnamed_why(s, doc.value(target, s.slot()))));
            why.extend(settings.iter().filter_map(|s| self.copy_note(s, target).map(|(w, _)| w)));
            if !why.is_empty() {
                t["why"] = json!(why.join("\n\n"));
            }
            // a tile with one plain setting (a list of values or a number) can be changed in place, unless it is view only
            // outside Expert mode (`locked_why`), as the window's tile
            if let [s] = settings.as_slice() {
                if editable && self.tile_changes_in_place(s, target) {
                    if let Some(l) = linked(s) {
                        t["edit"] = self.web_row_in(target, menu, &l);
                    }
                }
            }
            if t.get("edit").is_none() {
                if let Some(info) = &shoot_info {
                    let dial_lock = settings.first().and_then(|s| self.shoot_mode_dial_state(doc, s, target));
                    let reason = if dial_lock.as_ref().is_some_and(|dl| dl.locked_by_dial) {
                        if let Some(ds) = dial_lock.as_ref().and_then(|dl| dl.setup_dial_setting.as_ref()) {
                            let ov_lbl = self.schema.camera.ui.as_ref()
                                .and_then(|u| u.shoot_mode_dial.as_ref())
                                .and_then(|sm| sm.menu_override_label.as_deref())
                                .unwrap_or("menu control");
                            format!("Controlled by the physical Mode Dial on top of the camera when loading a settings file. Set {} to '{ov_lbl}' in {} to control modes from menus and settings files.", ds.name, ds.tab)
                        } else {
                            "Controlled by the physical Mode Dial on top of the camera when loading a settings file.".to_string()
                        }
                    } else if let Some((why, _)) = settings.first().and_then(|s| self.locked_why(s, target)) {
                        why
                    } else {
                        let rng = self.schema.camera.recall_range_label(info.mr_slots.len());
                        format!("Switch to {rng} to edit the P/A/S/M mode saved in a memory slot.")
                    };
                    let setup_link = dial_lock.as_ref().and_then(|dl| dl.setup_dial_setting.as_ref()).map(|ds| {
                        json!({
                            "tab": self.layout_tab(ds),
                            "group": menu_rows::camera_group(ds),
                            "key": ds.key,
                            "name": ds.name,
                            "now": dial_lock.as_ref().and_then(|dl| dl.setup_dial_label.as_deref()),
                        })
                    });
                    t["dial_popover"] = json!({
                        "full_mode": info.full_mode,
                        "reason": reason,
                        "setup_link": setup_link,
                        "target": target,
                        "has_memories": self.has_memories(),
                        "bank": info.bank_label,
                        "range_label": self.schema.camera.recall_range_label(info.mr_slots.len()),
                        "slots": info.mr_slots.iter().map(|sl| json!({
                            "section": sl.section,
                            "mr": sl.mr_code,
                            "name": sl.slot_name,
                            "badge": sl.exp_badge,
                            "registered": sl.registered,
                        })).collect::<Vec<_>>(),
                    });
                }
            }
            tiles.push(t);
            if !self.expert_tech_details() && !self.prefs.flat_list && tile.kind == TileKind::Fraction && !settings.is_empty() {
                let mut row = match linked(settings[0]) {
                    Some(l) => self.web_row_in(target, menu, &l),
                    None => self.web_row_in(target, menu, std::slice::from_ref(settings[0])),
                };
                row["name"] = json!(caption);
                row["caption"] = json!(caption);
                row["kind"] = json!("fixed");
                row["editable"] = json!(false);
                row["changed"] = json!(changed);
                row["label"] = json!(self.web_tile_text(doc, target, tile, &settings));
                row["why"] = json!(if target == 0 {
                    crate::main_page::ON_CAMERA_HOVER
                } else {
                    crate::main_page::FRACTION_MEMORY_HOVER
                });
                if changed {
                    let orig_num = doc.original_value(target, settings[0].slot());
                    let orig_den = settings.get(1).and_then(|d| doc.original_value(target, d.slot()));
                    row["original"] = json!(Self::format_fraction(orig_num, orig_den));
                }
                rows.push(row);
                continue;
            }
            let multi = resolved.len() > 1;
            for (s, custom_lbl) in &resolved {
                // several settings under one tile: each one's own name, without repeating the tile's
                let label = if let Some(lbl) = custom_lbl {
                    lbl.clone()
                } else if multi {
                    let n = s.name.trim_start_matches(&format!("{caption}: ")).replace(&format!(" ({caption})"), "");
                    if n.to_lowercase().starts_with(&caption.to_lowercase()) { n } else { format!("{caption} – {n}") }
                } else {
                    caption.to_string()
                };
                let mut row = match linked(s) {
                    Some(l) => self.web_row_in(target, menu, &l),
                    None => {
                        let mut r = self.web_row_in(target, menu, std::slice::from_ref(s));
                        r["editable"] = json!(false);
                        r
                    }
                };
                row["name"] = json!(label);
                row["caption"] = json!(caption);
                if target > 0 && !kept_in(s, target) {
                    row["kind"] = json!("fixed");
                    row["editable"] = json!(false);
                    row["label"] = json!("—");
                    row["why"] = json!(crate::main_page::LIVE_ONLY_MEMORY_HOVER);
                }
                if let Some(info) = &shoot_info {
                    if row["kind"] == json!("fixed") && row["label"] == json!(s.slot().0.to_string()) || row["label"].as_str().is_some_and(|l| l.chars().all(|c| c.is_ascii_digit())) {
                        row["label"] = json!(Self::describe_shoot_mode_setting(s, doc.value(target, s.slot())));
                    }
                    if let Some(dl) = self.shoot_mode_dial_state(doc, s, target).filter(|d| d.locked_by_dial) {
                        let setup_link = dl.setup_dial_setting.as_ref().map(|ds| {
                            json!({
                                "tab": self.layout_tab(ds),
                                "group": menu_rows::camera_group(ds),
                                "key": ds.key,
                                "name": ds.name,
                                "now": dl.setup_dial_label,
                            })
                        });
                        row["dial_lock"] = json!({
                            "badge": info.tile_badge,
                            "hover": info.hover_details,
                            "setup_link": setup_link,
                        });
                    }
                    if !info.mr_slots.is_empty() {
                        row["mr_recall"] = json!({
                            "bank": info.bank_label,
                            "range_label": self.schema.camera.recall_range_label(info.mr_slots.len()),
                            "dedicated": info.has_dedicated_banks,
                            "has_dial": !self.schema.camera.dial().is_empty(),
                            "target": target,
                            "has_memories": self.has_memories(),
                            "full_mode": info.full_mode,
                            "hover": info.hover_details,
                            "card_presets_note": self.schema.camera.ui.as_ref().and_then(|u| u.card_presets_note.as_deref()),
                            "slots": info.mr_slots.iter().map(|sl| json!({
                                "section": sl.section,
                                "mr": sl.mr_code,
                                "name": sl.slot_name,
                                "badge": sl.exp_badge,
                                "registered": sl.registered,
                                "summary": sl.summary,
                            })).collect::<Vec<_>>(),
                        });
                    }
                }
                rows.push(row);
            }
        }
        json!({ "sets": names, "set_ids": set_ids, "set": active_idx, "tiles": tiles, "rows": rows, "editable": editable })
    }

    /// A tile's value as the window's Main page shows it (`tile_text`), for the set `target`.
    pub(super) fn web_tile_text(&self, doc: &Doc, target: usize, tile: &Tile, settings: &[&Setting]) -> String {
        if tile.kind == TileKind::Fraction {
            if target == 0 {
                return Self::live_text(tile).into();
            }
            let f = |k: &Option<String>| k.as_ref().and_then(|k| self.schema.settings.iter().find(|s| s.key == *k)).and_then(|s| doc.value(target, s.slot()));
            return Self::format_fraction(f(&tile.numerator_key), f(&tile.denominator_key));
        }
        if settings.is_empty() {
            return Self::live_text(tile).into();
        }
        let parts: Vec<String> = settings.iter().filter_map(|s| {
            if !kept_in(s, target) {
                return Some("—".into());
            }
            match s.text {
                Some(_) => {
                    let txt = doc.edited.sections.get(target).and_then(|sec| sec.get(s.id)).and_then(|r| r.text()).unwrap_or_default();
                    if txt.is_empty() {
                        (settings.len() == 1).then(|| "(empty)".into())
                    } else {
                        Some(txt)
                    }
                }
                None => Some(Self::describe(s, doc.value(target, s.slot()))),
            }
        }).collect();
        if parts.is_empty() { "(empty)".into() } else { parts.join(" · ") }
    }

    /// The page's JSON of a screen's line (`Line::Screen`): its master record's key and depth, each pane the rail
    /// shows with its rows' keys (an empty pane left out: the rail itself is the master's `option_tree`, which its
    /// detail answer lists), the also-kept rows' keys (`menu_rows::also_kept`) and the section's words. The page
    /// draws it as the window's split view: a rail of the panes' labels, the records of one pane beside it, the
    /// also-kept section folded until opened.
    pub(super) fn web_screen_line(&self, rows: &[Vec<Setting>], index: usize, depth: usize) -> Value {
        let s = &rows[index][0];
        json!({
            "screen": s.key,
            "depth": depth,
            "panes": menu_rows::screen_panes(s, rows).into_iter().filter(|p| !p.rows.is_empty())
                .map(|p| json!({ "label": p.label, "rows": p.rows.into_iter().map(|i| rows[i][0].key.clone()).collect::<Vec<_>>() }))
                .collect::<Vec<_>>(),
            "also": menu_rows::also_kept(s, rows).into_iter().map(|i| rows[i][0].key.clone()).collect::<Vec<_>>(),
            "also_words": self.schema.camera.ui.as_ref().and_then(|u| u.also_kept_label.as_deref()).unwrap_or(menu_rows::ALSO_KEPT),
        })
    }

    /// The laid-out rows' indexes in the drawn order, a screen's pane rows and also-kept rows right after its
    /// master's row (`menu_rows::order` alone leaves them out: they are no lines of their own, and the page must
    /// lose no record the window walks).
    pub(super) fn web_row_order(rows: &[Vec<Setting>], lines: &[Line]) -> Vec<usize> {
        let mut out = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut push = |i: usize| {
            if seen.insert(i) {
                out.push(i);
            }
        };
        for l in lines {
            match l {
                Line::Row { index, .. } => push(*index),
                Line::Screen { index, .. } => {
                    push(*index);
                    for p in menu_rows::screen_panes(&rows[*index][0], rows) {
                        for ri in p.rows {
                            push(ri);
                        }
                    }
                    for ri in menu_rows::also_kept(&rows[*index][0], rows) {
                        push(ri);
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// The option a group is marked with as the page an option opens, as the window's group column marks it
    /// (`pages/menu_view.rs`): where the group holds no row of the camera's own, only the rows of a page
    /// (`Setting::on_page`). A group of the camera's own that holds such a page - Color/Tone, whose Picture Profile
    /// row opens a profile's parameters - is the camera's group, not a page, and is not marked.
    pub(super) fn page_group_option(rows: &[Vec<Setting>]) -> Option<String> {
        let all: Vec<&Setting> = rows.iter().flatten().collect();
        if all.iter().any(|s| s.placed() && !s.on_page()) {
            return None;
        }
        all.into_iter().find(|s| s.on_page()).and_then(|s| s.under_option.clone())
    }

    /// The rows of one Menu entry for `target` in the camera's menu `menu` (None: as before menus), by group, as the
    /// window lists them (`web_entry_groups`); with `q`, the settings of every entry that match it, where the definition
    /// lists menus of every menu (`web_search`).
    pub(super) fn web_tab(&self, target: usize, menu: Option<&str>, tab: Option<&str>, q: &str) -> Value {
        let q = q.trim().to_lowercase();
        match (tab, menu) {
            (Some(t), _) if q.is_empty() => self.web_entry_groups(target, menu, t),
            // a search: the window's (`search_hits_in`), with menus or without, in the scope the window keeps -
            // "This tab" (the entry the page shows, sent with the search) while the preference says so, else every
            // tab; a search that names no entry falls back to every tab, as a window with no tab context
            _ if !q.is_empty() => {
                let scope = (!self.prefs.search_all_tabs).then_some(tab).flatten();
                self.web_search(target, menu, &q, scope)
            }
            _ => self.web_tab_any(target, tab, &q),
        }
    }

    /// The groups of Menu entry `tab` for set `target` in menu `menu` (None: as before menus), from the window's own
    /// listing (`tab_groups_in`), so the page cannot drift from it: a family as one table first, then each group in its
    /// tab's colour, as on the camera its rows in the camera's order with the lines the window draws (`layout`), the
    /// page an option opens marked with its option (`page`), the sub-choices beside their options (`beside`); in a menu,
    /// each row titled as the camera draws it there, showing the record for that menu (`listed`).
    pub(crate) fn web_layout_json(&self, tab: &str, group: &str, _target: usize, rows: &[Vec<Setting>], lines: &[Line]) -> Option<Vec<Value>> {
        lines.iter().any(|l| !matches!(l, Line::Row { depth: 0, .. })).then(|| {
            lines.iter().enumerate().map(|(li, l)| match l {
                Line::Heading { label, depth, path, at } => {
                    let mut child_settings: Vec<&Setting> = Vec::new();
                    let mut seen = std::collections::HashSet::new();
                    for nl in &lines[(li + 1)..] {
                        match nl {
                            Line::More | Line::Mode(_) => break,
                            Line::Heading { depth: d, .. } | Line::NoRecord { depth: d, .. } | Line::Row { depth: d, .. } | Line::Screen { depth: d, .. } if *d <= *depth => break,
                            Line::Row { index, .. } | Line::Screen { index, .. } => {
                                if let Some(s) = rows.get(*index).and_then(|r| r.first()) {
                                    if seen.insert(s.key.as_str()) {
                                        child_settings.push(s);
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    let guide = crate::pages::guides::submenu_photographer_guide(&self.schema.menu_guides, tab, group, label, &child_settings);
                    let mut obj = json!({ "head": label, "depth": depth, "path": path, "at": at, "guide": guide.to_json() });
                    if *depth == 0 && self.is_memory_register_label(label) {
                        obj["open_memories"] = json!(true);
                        obj["open_label"] = json!(format!("Open {} ›", self.memories_title()));
                    }
                    obj
                }
                Line::Row { index, depth } => {
                    let s = &rows[*index][0];
                    let mut fold_id = menu_rows::own_row_fold_id(lines, rows, li);
                    if fold_id.is_some() && !self.expert_hidden_settings() {
                        let any_vis = lines[(li + 1)..].iter().take_while(|nl| match nl {
                            Line::More | Line::Mode(_) => false,
                            Line::Heading { depth: d, .. } | Line::NoRecord { depth: d, .. } | Line::Row { depth: d, .. } | Line::Screen { depth: d, .. } => *d > *depth,
                        }).any(|nl| match nl {
                            Line::Row { index: ci, .. } => {
                                let cs = &rows[*ci][0];
                                !self.is_af_registration_stored_data_row(cs) && !self.is_internal_mode_row(cs, _target)
                            }
                            Line::Screen { .. } => true,
                            _ => false,
                        });
                        if !any_vis {
                            fold_id = None;
                        }
                    }
                    let mut obj = json!({ "key": s.key, "depth": depth });
                    if *depth == 0 && s.row.len() == 1 && self.is_memory_register_label(&s.row[0]) {
                        obj["open_memories"] = json!(true);
                        obj["menu_label"] = json!(s.row[0]);
                        obj["open_label"] = json!(format!("Open {} ›", self.memories_title()));
                    }
                    if let Some(id) = fold_id { obj["fold_id"] = json!(id); }
                    obj
                }
                Line::Mode(mode) => json!({ "mode": menu_rows::mode_words(mode), "name": mode }),
                Line::Screen { index, depth } => self.web_screen_line(rows, *index, *depth),
                Line::More => json!({ "more": menu_rows::MORE }),
                // a camera menu row the file does not hold: static text on the page, nothing to open, unless it opens dial memories directly
                Line::NoRecord { label, depth, at } => {
                    let guide = crate::pages::guides::no_record_photographer_guide(&self.schema.menu_guides, tab, group, label);
                    if self.is_memory_register_label(label) {
                        json!({ "no_record": label, "depth": depth, "at": at, "guide": guide.to_json(), "open_memories": true, "open_label": format!("Open {} ›", self.memories_title()) })
                    } else {
                        json!({ "no_record": label, "depth": depth, "at": at, "guide": guide.to_json() })
                    }
                },
            }).collect()
        })
    }

}

#[derive(Clone, Copy)]
pub(super) struct NormalGroupOpts {
    pub(super) camera: bool,
    pub(super) with_layout: bool,
}

impl App {
    pub(super) fn web_normal_group(&self, target: usize, menu: Option<&str>, name: &str, mut rows: Vec<Vec<Setting>>, tab: &str, opts: NormalGroupOpts) -> Value {
        let NormalGroupOpts { camera, with_layout } = opts;
        let group_fams = if camera && with_layout { self.group_families(&rows) } else { Vec::new() };
        let fam_summaries: Vec<Value> = group_fams.iter().map(|(title, pp)| {
            let edited = pp.iter().filter(|s| self.changed_in(target, s)).count();
            json!({ "title": title, "count": pp.len(), "edited": edited })
        }).collect();
        let visible_count = with_layout.then(|| self.group_visible_row_count_in(target, tab, name, false, &rows, ""));
        let mut drill_count = 0usize;
        let mut drill_edited = 0usize;
        let mut layout = None;
        let mut memories_banner = None;
        if camera && with_layout {
            let lines = self.view_lines(tab, name, &rows);
            let has_memory_opener = lines.iter().any(|l| match l {
                Line::NoRecord { label, .. } | Line::Heading { label, .. } => self.is_memory_register_label(label),
                Line::Row { index, .. } => rows.get(*index).and_then(|r| r.first()).is_some_and(|s| s.row.len() == 1 && self.is_memory_register_label(&s.row[0])),
                _ => false,
            });
            if has_memory_opener && !self.dial_sets().is_empty() {
                let reg_menu = self.schema.camera.text.memory_register_menu.as_deref().filter(|t| !t.is_empty()).unwrap_or("Memory slots");
                let slots: Vec<String> = self.dial_sets().iter().map(|&s| self.schema.camera.short_name(s)).collect();
                memories_banner = Some(json!({
                    "text": format!("{reg_menu} ({}) holds {} settings per slot.", slots.join(", "), self.memory_rows().len()),
                    "button": format!("Open {}", self.memories_title()),
                    "hover": format!("View, edit and compare all settings stored in {}", self.memories_title()),
                }));
            }
            layout = self.web_layout_json(tab, name, target, &rows, &lines);
            let order = Self::web_row_order(&rows, &lines);
            let shown_set: std::collections::HashSet<usize> = order.iter().copied().collect();
            for (idx, r) in rows.iter().enumerate() {
                if !shown_set.contains(&idx) && r[0].placed() && self.is_family(&r[0]) {
                    drill_count += 1;
                    if r.iter().any(|s| self.changed_in(target, s)) {
                        drill_edited += 1;
                    }
                }
            }
            rows = order.into_iter().map(|i| rows[i].clone()).collect();
        } else if camera {
            let at = self.menu_at();
            rows.sort_by_key(|r| at(&r[0]));
        }
        let mut g = json!({
            "name": name,
            "color": css_color(tab_color(&self.schema.camera, tab)),
            "tab": tab,
            "rows": rows.iter().map(|r| self.web_row_in(target, menu, r)).collect::<Vec<_>>(),
        });
        if let Some(n) = visible_count {
            g["count"] = json!(n);
        }
        if let Some(layout) = layout {
            g["layout"] = json!(layout);
        }
        let iq_spec = self.schema.camera.ui.as_ref().and_then(|u| u.image_quality.as_ref());
        let iq_head = iq_spec.and_then(|iq| iq.heading.as_deref());
        let rm_head = iq_spec.and_then(|iq| iq.rec_media_heading.as_deref());
        if camera && with_layout {
            if let Some((iq_link, rm_link)) = self.web_rec_media_iq_links(target, menu) {
                if iq_head.is_some_and(|ih| rows.iter().any(|r| r[0].row.first().is_some_and(|h| h == ih))) {
                    g["rec_media_link"] = rm_link;
                }
                if rm_head.is_some_and(|rh| rows.iter().any(|r| r[0].row.first().is_some_and(|h| h == rh))) {
                    g["image_quality_link"] = iq_link;
                }
            }
        }
        if camera && with_layout
            && iq_head.is_some_and(|ih| rows.iter().any(|r| r[0].row.first().is_some_and(|h| h == ih)))
        {
            let among: Vec<Setting> = match menu.filter(|m| self.menu_named(m).is_some()) {
                Some(m) => self.settings_in_menu(target, m, None),
                None => self.settings_in(target, None).cloned().collect(),
            };
            if let Some(lead) = iq_spec
                .and_then(|iq| iq.rec_media_still_key.as_deref())
                .and_then(|k| among.iter().find(|o| o.key == k))
            {
                let rm_linked: Vec<Setting> = among.iter().filter(|x| x.links_with(lead)).cloned().collect();
                if !rm_linked.is_empty() {
                    g["recording_media"] = self.web_row_in(target, menu, &rm_linked);
                }
            }
        }
        if camera && with_layout {
            g["clean_mode"] = json!(!self.prefs.flat_list);
            if let Some(ui) = &self.schema.camera.ui {
                g["ui"] = json!(ui);
            }
            if let Some(banner) = memories_banner {
                g["memories_banner"] = banner;
            }
            // a group that is only the page an option opens, marked with that option, as the window's group
            // column marks it (`page_group_option`)
            if let Some(o) = Self::page_group_option(&rows) {
                g["page"] = json!(o);
            }
            // the sub-choices are no rows here, only beside their owner's options: the page counts them in the
            // group's number, as the window counts its settings
            g["beside"] = json!(true);
        }
        if !fam_summaries.is_empty() {
            g["group_families"] = json!(fam_summaries);
            g["drill_count"] = json!(drill_count);
            g["drill_edited"] = json!(drill_edited);
        }
        g
    }

    fn web_rec_media_iq_links(&self, target: usize, menu: Option<&str>) -> Option<(Value, Value)> {
        if !self.camera_layout() || !self.has_rec_media_iq_link() {
            return None;
        }
        let iq_spec = self.schema.camera.ui.as_ref().and_then(|u| u.image_quality.as_ref())?;
        let iq_head = iq_spec.heading.as_deref()?;
        let rm_head = iq_spec.rec_media_heading.as_deref()?;
        let iq_lead = self.find_dual_slot_iq_lead()?;
        let (iq_menu, iq_tab, iq_grp) = self.jump_place(iq_lead, target, menu);
        let mut iq_link = json!({
            "tab": iq_lead.tab,
            "open_tab": iq_tab,
            "group": iq_lead.group,
            "open_group": iq_grp,
            "key": iq_lead.key,
            "md_head": iq_head,
            "name": iq_head,
        });
        if let Some(m) = iq_menu {
            iq_link["open_menu"] = json!(m);
        }
        let rm_lead = self.find_stills_recording_media()?;
        let (rm_menu, rm_tab, rm_grp) = self.jump_place(rm_lead, target, menu);
        let rm_shown = match &rm_menu {
            Some(m) => self.listed_record(rm_lead, target, m),
            None => rm_lead.clone(),
        };
        let mut rm_link = json!({
            "tab": rm_shown.tab,
            "open_tab": rm_tab,
            "group": rm_shown.group,
            "open_group": rm_grp,
            "key": rm_shown.key,
            "md_head": rm_head,
            "name": rm_head,
        });
        if let Some(m) = rm_menu {
            rm_link["open_menu"] = json!(m);
        }
        Some((iq_link, rm_link))
    }

    fn web_tab_groups_vec(&self, target: usize, menu: Option<&str>, tab: &str) -> Vec<Value> {
        let camera = self.camera_layout();
        self.tab_groups_in(target, menu, tab, "", false)
            .into_iter()
            .map(|(name, family, rows)| {
                let mut g = if family {
                    let pp: Vec<Setting> = rows.into_iter().flatten().collect();
                    self.web_family(target, menu, &name, &pp)
                } else {
                    let grp_tab = rows.first().map(|r| self.layout_tab(&r[0]).to_string()).unwrap_or_else(|| tab.to_string());
                    self.web_normal_group(target, menu, &name, rows, &grp_tab, NormalGroupOpts { camera, with_layout: true })
                };
                g["menu_tab"] = json!(tab);
                g["tab_color"] = json!(css_color(tab_color(&self.schema.camera, tab)));
                g
            })
            .collect()
    }

    pub(super) fn web_entry_groups(&self, target: usize, menu: Option<&str>, tab: &str) -> Value {
        let groups = self.web_tab_groups_vec(target, menu, tab);
        // "places": the definition says where its settings sit on the camera, so the page offers the layout switch
        json!({ "groups": groups, "editable": self.editable(), "places": self.places(), "flat": self.prefs.flat_list })
    }

    /// All groups across every Menu tab in order, matching `web_state`'s listed tabs for `target` and `menu`.
    pub(super) fn web_all_settings(&self, target: usize, menu: Option<&str>) -> Value {
        let tabs: Vec<String> = match menu.filter(|m| self.menu_named(m).is_some()) {
            Some(m) => self
                .edit_entries(target, Some(m), "", false)
                .into_iter()
                .filter_map(|e| match e.key {
                    BarKey::Tab(t) => Some(t),
                    _ => None,
                })
                .collect(),
            None => {
                let sections = self.shown_sections();
                self.menu_tabs()
                    .into_iter()
                    .filter(|t| sections.iter().any(|&si| self.settings_in(si, Some(t.as_str())).next().is_some()))
                    .collect()
            }
        };
        let groups: Vec<Value> = tabs
            .into_iter()
            .flat_map(|t| self.web_tab_groups_vec(target, menu, &t))
            .filter(|g| g["family"] == true || g["rows"].as_array().is_some_and(|r| !r.is_empty()))
            .collect();
        json!({ "groups": groups, "editable": self.editable(), "places": self.places(), "flat": self.prefs.flat_list })
    }

    /// Drill-down view for one option's parameter page inside a camera group (e.g., Picture Profile -> PP1
    /// or Creative Look -> ST(Standard)). Falls back to the resting group list if the owner/option is absent.
    pub(super) fn web_option_page(&self, target: usize, menu: Option<&str>, body: &Value) -> Value {
        let Some(tab) = body["tab"].as_str() else { return json!({ "groups": [] }) };
        let group = body["group"].as_str().unwrap_or("");
        let owner_key = body["owner_key"].as_str().unwrap_or("");
        let owner_name = body["owner_name"].as_str().unwrap_or("");
        let want_opt = body["option"].as_str().unwrap_or("");
        let groups = self.tab_groups_in(target, menu, tab, "", false);
        let Some((gname, false, rows)) = groups.into_iter().find(|(n, f, _)| !*f && n == group) else {
            return self.web_entry_groups(target, menu, tab);
        };
        let Some(own) = self.find_owner_in(&rows, owner_key, owner_name).cloned() else {
            return self.web_entry_groups(target, menu, tab);
        };
        let drill = self.drill_pages_in(target, menu, &own);
        if drill.is_empty() {
            return self.web_entry_groups(target, menu, tab);
        }
        let dp = drill.iter().find(|d| d.option == want_opt).unwrap_or(&drill[0]).clone();
        let mut sub_rows = self.option_page_rows(&rows, &own, &dp.option);
        let lines = self.option_page_lines(&sub_rows);
        let layout = self.web_layout_json(tab, &gname, target, &sub_rows, &lines);
        let order = Self::web_row_order(&sub_rows, &lines);
        sub_rows = order.into_iter().map(|i| sub_rows[i].clone()).collect();
        let options: Vec<Value> = drill.iter().map(|d| json!({
            "option": d.option,
            "count": d.count,
            "edited": d.edited,
            "family_title": d.family_title,
        })).collect();
        let fams: Vec<Value> = self.group_families(&rows).into_iter().map(|(title, pp)| json!({
            "title": title,
            "count": pp.len(),
            "edited": pp.iter().filter(|s| self.changed_in(target, s)).count(),
        })).collect();
        json!({
            "sub_kind": "option",
            "tab": tab,
            "group": gname,
            "color": css_color(tab_color(&self.schema.camera, tab)),
            "owner_key": own.key,
            "owner_name": own.name,
            "option": dp.option,
            "options": options,
            "family_title": dp.family_title,
            "families": fams,
            "rows": sub_rows.iter().map(|r| self.web_row_in(target, menu, r)).collect::<Vec<_>>(),
            "layout": layout,
            "pp_actions": if self.schema.camera.families.iter().any(|f| f.copy_reset && f.owner_row == own.row) {
                let targets: Vec<String> = self.pp_profile_options(&own).into_iter().filter(|p| p != &dp.option).collect();
                let reset_plan = self.pp_reset_actions(&rows, &own, &dp.option);
                json!({
                    "profile": dp.option,
                    "owner_key": own.key,
                    "owner_name": own.name,
                    "tab": tab,
                    "group": gname,
                    "targets": targets,
                    "can_copy": self.editable() && !targets.is_empty(),
                    "has_reset": reset_plan.is_some(),
                    "can_reset": self.editable() && reset_plan.as_ref().is_some_and(|a| !a.is_empty()),
                    "at_default": reset_plan.as_ref().is_some_and(Vec::is_empty),
                })
            } else {
                Value::Null
            },
            "ui": self.schema.camera.ui.as_ref().map(|u| json!(u)).unwrap_or(Value::Null),
            "editable": self.editable(),
            "places": self.places(),
            "flat": self.prefs.flat_list,
        })
    }

    /// Drill-down view for a side-by-side family comparison table launched from inside its hosting group.
    pub(super) fn web_family_table(&self, target: usize, menu: Option<&str>, body: &Value) -> Value {
        let Some(tab) = body["tab"].as_str() else { return json!({ "groups": [] }) };
        let group = body["group"].as_str().unwrap_or("");
        let want_title = body["title"].as_str().unwrap_or("");
        let groups = self.tab_groups_in(target, menu, tab, "", false);
        let Some((gname, false, rows)) = groups.into_iter().find(|(n, f, _)| !*f && n == group) else {
            return self.web_entry_groups(target, menu, tab);
        };
        let fams = self.group_families(&rows);
        let Some((title, pp)) = fams.iter().find(|(t, _)| t == want_title).or_else(|| fams.first()).cloned() else {
            return self.web_entry_groups(target, menu, tab);
        };
        let fams_meta: Vec<Value> = fams.iter().map(|(t, items)| json!({
            "title": t,
            "count": items.len(),
            "edited": items.iter().filter(|s| self.changed_in(target, s)).count(),
        })).collect();
        json!({
            "sub_kind": "table",
            "tab": tab,
            "group": gname,
            "color": css_color(tab_color(&self.schema.camera, tab)),
            "title": title,
            "families": fams_meta,
            "family": self.web_family(target, menu, &title, &pp),
            "editable": self.editable(),
            "places": self.places(),
            "flat": self.prefs.flat_list,
        })
    }

    /// The page's search where the definition lists the camera's menus: the live settings that match `q` (lower case)
    /// in the scope `tab` (None: every tab), in every menu, each once, in the menu a click on it opens for set
    /// `target` while the page shows menu `now` (`search_hits_in`, in its order), as that menu's row shows it, under
    /// its menu, tab and group ("Movie › Shooting › Audio Recording"); each row says where it opens (`open`:
    /// `web_place`, and `where_in`'s words). The answer says the scope drawn ("all_tabs", "scope_tab"), for the
    /// page's switch of the two states.
    pub(crate) fn web_search(&self, target: usize, now: Option<&str>, q: &str, tab: Option<&str>) -> Value {
        // the window's search page, in its one grouping (`search_groups_in`): each hit one row, titled as the window
        // titles it (the definition's name), under the words the window gives its place (`where_in`, ">" between
        // them), the consecutive hits of one place under one heading; its row the one its menu shows, as that menu
        // lays it out, with the link a click on it follows (`web_place`)
        let mut groups: Vec<Value> = Vec::new();
        let mut taken = 0;
        let mut capped = false;
        for (at, hits) in self.search_groups_in(target, now, q, tab) {
            let mut rows: Vec<Value> = Vec::new();
            let (mut tab_of, mut menu_of) = (String::new(), None);
            for (s, m) in hits {
                if taken >= MAX_HITS { capped = true; break; }
                taken += 1;
                let shown = match &m { Some(m) => self.listed_record(&s, target, m), None => s.clone() };
                if rows.is_empty() {
                    (tab_of, menu_of) = (self.layout_tab(&shown).to_string(), m.clone());
                }
                let linked = match &m { Some(m) => self.web_linked_in(target, Some(m), &shown.key), None => self.web_linked(target, &s.key) }.unwrap_or_else(|| vec![shown.clone()]);
                let mut row = self.web_row_in(target, m.as_deref(), &linked);
                row["name"] = json!(if self.expert_tech_details() { s.name.clone() } else { s.display_title() });
                let mut place = self.web_place(&s, target, m.as_deref());
                place.insert("key".into(), json!(s.key));
                place.insert("where".into(), json!(at));
                row["open"] = Value::Object(place);
                rows.push(row);
            }
            if !rows.is_empty() {
                groups.push(json!({ "name": at, "color": css_color(tab_color(&self.schema.camera, &tab_of)), "tab": tab_of, "menu": menu_of, "rows": rows }));
            }
            if capped { break; }
        }
        json!({ "groups": groups, "editable": self.editable(), "places": self.places(), "flat": self.prefs.flat_list,
            "all_tabs": self.prefs.search_all_tabs, "scope_tab": tab, "memory_note": self.edit_memory_note(q, target) })
    }

    /// The rows of one tab for `target`, by group; with `q`, the settings of every tab that match it: the page's own
    /// grouping of a search without menus, and of every entry at once.
    pub(crate) fn web_tab_any(&self, target: usize, tab: Option<&str>, q: &str) -> Value {
        let tab_pos = |t: &str| self.schema.tabs.iter().position(|x| x == t).unwrap_or(usize::MAX);
        // groups in menu order (a group sorts by its first setting), rows by name within a group;
        // each group headed in its tab's colour
        let mut keys: BTreeMap<String, (usize, i64, String)> = BTreeMap::new();
        let mut tab_of: BTreeMap<String, String> = BTreeMap::new();
        let mut groups: BTreeMap<(usize, i64, String), Vec<Vec<Setting>>> = BTreeMap::new();
        let show_noc = self.expert_hidden_settings();
        let list = self.settings_in(target, if q.is_empty() { tab } else { None })
            .filter(|s| (show_noc || !s.not_on_camera() || self.changed_in(target, s)) && (q.is_empty() || Self::matches_query(s, q)));
        // the entry for what the camera's menus do not hold names its groups by their tab too, as the window (`off_group`)
        let off = q.is_empty() && self.camera_layout() && tab == Some(self.schema.camera.text.off_menu_name());
        let camera = self.camera_layout();
        let mut memo: std::collections::HashMap<String, String> = std::collections::HashMap::new();
        for s in list.take(if q.is_empty() { usize::MAX } else { MAX_HITS }) {
            // in the group that shows it in the layout in use, as the window has it (`layout_group`, whose family
            // look-up `camera_group_memo` makes once per family group), and in the tab that shows it (`layout_tab`)
            let group = if camera { self.camera_group_memo(s, &mut memo) } else { s.group.clone() };
            let tab = self.layout_tab(s);
            let title = if off { App::off_group(s) } else if q.is_empty() { group } else { format!("{tab} › {group}") };
            tab_of.entry(title.clone()).or_insert_with(|| tab.to_string());
            let key = keys.entry(title.clone()).or_insert((tab_pos(tab), s.order, title)).clone();
            let rows = groups.entry(key).or_default();
            // one setting kept in several records: the same name in the same place on the camera, as the window has it
            match rows.iter_mut().find(|r| self.same_row(&r[0], s)) {
                Some(r) => r.push(s.clone()),
                None => rows.push(vec![s.clone()]),
            }
        }
        // Picture Profiles and Creative Looks as one table, first, as the window's tab has them - where a table is
        // shown at all (`family_table`: the flat list and Expert mode). As on the camera a family's settings are the
        // rows of the group whose row opens them, so a table beside them would list every one of them twice.
        let mut families: Vec<Value> = Vec::new();
        if q.is_empty() && self.family_table() {
            for f in self.schema.camera.families.iter().filter(|f| !f.prefix.is_empty()) {
                let list = self.settings_in(target, tab);
                if let Some(pp) = App::family_settings(list, &f.prefix) {
                    families.push(self.web_family(target, None, &f.title, &pp));
                }
            }
        }
        let camera = self.camera_layout();
        // as on the camera, a tab's groups in the camera's order, as the window's (`menu_rows::group_key`)
        let mut groups: Vec<_> = groups.into_iter().collect();
        if camera {
            groups.sort_by_cached_key(|((t, order, name), rows)| (*t, menu_rows::group_key(*order, name, rows.iter().map(|r| &r[0]))));
        }
        let groups: Vec<Value> = groups.into_iter().map(|((_, _, name), rows)| {
            let tab = tab_of.get(&name).cloned().unwrap_or_default();
            self.web_normal_group(target, None, &name, rows, &tab, NormalGroupOpts { camera, with_layout: q.is_empty() })
        }).collect();
        let groups: Vec<Value> = families.into_iter().chain(groups).collect();
        // "places": the definition says where its settings sit on the camera, so the page offers the layout switch
        json!({ "groups": groups, "editable": self.editable(), "places": self.places(), "flat": self.prefs.flat_list, "memory_note": self.edit_memory_note(q, target) })
    }

    /// Every record that stores the setting `key` in `target`, the leading one first.
    pub(crate) fn web_linked(&self, target: usize, key: &str) -> Option<Vec<Setting>> {
        let s = self.settings_in(target, None).find(|s| s.key == key)?;
        // of its own tab, whichever Menu entry shows it (a setting the camera's menus do not hold is under one of its own)
        Some(self.settings_in(target, None).filter(|o| self.same_row(o, s)).cloned().collect())
    }

    /// The camera's menu a page request lists its rows in: the one it names (`menu`, one of `menus`), else the one set
    /// `target` opens on (`opening_menu`), so the page follows the set edited and a file opened until a menu is picked
    /// on it. None without menus (fewer than two in the definition, or the flat list): every answer as before menus.
    pub(super) fn web_menu(&self, body: &Value, target: usize) -> Option<String> {
        body["menu"].as_str().filter(|m| self.menu_named(m).is_some()).map(str::to_string).or_else(|| self.opening_menu(target))
    }

    /// The entry of the Menu a request of the page's Compare names (`entry`: "all", "main", "mymenu" or "tab:<name>",
    /// `web_entry_key`); "All settings" when it names none.
    pub(super) fn web_entry(body: &Value) -> BarKey {
        match body["entry"].as_str().unwrap_or("all") {
            "main" => BarKey::Main,
            "mymenu" => BarKey::MyMenu,
            e => e.strip_prefix("tab:").map_or(BarKey::All, |t| BarKey::Tab(t.to_string())),
        }
    }

    /// An entry of the Menu as the page names it (`web_entry`).
    pub(super) fn web_entry_key(key: &BarKey) -> String {
        match key {
            BarKey::All => "all".into(),
            BarKey::Main => "main".into(),
            BarKey::MyMenu => "mymenu".into(),
            BarKey::Tab(t) => format!("tab:{t}"),
        }
    }

    /// Where a link of the page to setting `s` lands for set `target`, the page showing the camera's menu `now`, as every
    /// jump of the window goes (`jump_place`): `open_tab` and `open_group`; where the definition lists menus also
    /// `open_menu`, the menu to show, and `open_key` where the row there that shows `s` is another's (a copy shown in its
    /// setting's row: `listed_record`).
    pub(super) fn web_place(&self, s: &Setting, target: usize, now: Option<&str>) -> serde_json::Map<String, Value> {
        let (menu, tab, group) = self.jump_place(s, target, now);
        let mut out = serde_json::Map::new();
        out.insert("open_tab".into(), json!(tab));
        out.insert("open_group".into(), json!(group));
        let mut shown = s.clone();
        if let Some(m) = &menu {
            shown = self.listed_record(s, target, m);
            if shown.key != s.key {
                out.insert("open_key".into(), json!(shown.key));
            }
            out.insert("open_menu".into(), json!(m));
        }
        if self.camera_layout() && self.is_family(&shown) {
            if let (true, Some(opt), Some(own)) = (
                shown.placed(),
                shown.under_option.as_deref(),
                self.owner_of_family_setting(target, menu.as_deref(), &shown),
            ) {
                out.insert("open_sub".into(), json!({
                    "kind": "option",
                    "group": group,
                    "owner_key": own.key,
                    "owner_name": own.name,
                    "option": opt,
                }));
            } else if let Some(title) = self.family_title_of(&shown) {
                out.insert("open_sub".into(), json!({
                    "kind": "table",
                    "group": group,
                    "family_title": title,
                }));
            }
        }
        out
    }

    /// `v`, an object, with the link to setting `s` that `web_place` gives.
    pub(super) fn with_place(&self, mut v: Value, s: &Setting, target: usize, now: Option<&str>) -> Value {
        if let Some(o) = v.as_object_mut() {
            o.extend(self.web_place(s, target, now));
        }
        v
    }

    /// Whether set `target` holds `s` as `settings_in` lists it (the memory sets their settings, the live settings the
    /// global ones; Expert mode's own settings in Expert mode only).
    pub(super) fn web_kept(&self, target: usize, s: &Setting) -> bool {
        (if target != 0 { s.in_sets } else { s.area == "global" }) && (self.expert_hidden_settings() || !Self::expert_only(s))
    }

    /// `web_linked` in the camera's menu `menu` (None: as before menus): the records of the row that menu shows for
    /// setting `key` in set `target`, as it lays them out (`listed`: titled as the camera draws the row, showing the
    /// record for that menu), the leading one first; a key the menu shows in another's row (a copy in its setting's
    /// row) finds that row. A key the menu does not list: `web_linked`.
    pub(crate) fn web_linked_in(&self, target: usize, menu: Option<&str>, key: &str) -> Option<Vec<Setting>> {
        self.web_linked_in_bind(target, menu, &self.bind_for(target), key)
    }

    pub(crate) fn web_linked_in_bind(&self, target: usize, menu: Option<&str>, bind: &Bind, key: &str) -> Option<Vec<Setting>> {
        let Some(m) = menu.filter(|m| self.menu_named(m).is_some()) else { return self.web_linked(target, key) };
        let listed = self.listed(m, bind);
        let row = listed.rows.iter().find(|s| s.key == key).or_else(|| listed.by_key.get(key).map(|&i| &listed.rows[i]));
        let Some(s) = row.filter(|s| self.web_kept(target, s)) else { return self.web_linked(target, key) };
        Some(listed.rows.iter().filter(|o| self.web_kept(target, o) && self.same_row(o, s)).cloned().collect())
    }

    /// Resolve a setting key inside a shooting-mode column of Compare using the same mode-record binding as `col_record`.
    pub(crate) fn web_mode_linked(&self, target: usize, mode: &str, key: &str) -> Option<Vec<Setting>> {
        let resolved = self.schema.settings.iter()
            .find(|s| s.key == key)
            .map(|s| self.mode_record_in(Src::A, target, self.def_of(s), mode).key.clone());
        let lookup = resolved.as_deref().unwrap_or(key);
        self.web_linked_in(target, Some(mode), lookup)
    }

    /// The settings of `s`'s camera group (`menu_rows::camera_group`) on its tab's page (`layout_tab`), for set `target`,
    /// where its row's sub-choices and owner are (`beside_in` lists the same): as the menu that laid `s` out lists them
    /// (`Setting::shown_in`), else as before menus.
    pub(super) fn web_camera_group(&self, target: usize, s: &Setting) -> Vec<Setting> {
        let (tab, group) = (self.layout_tab(s), menu_rows::camera_group(s));
        match s.shown_in.as_deref().filter(|m| self.menu_named(m).is_some()) {
            // the tab's entry (`settings_in_menu(.., Some(tab))`), without copying the menu's other rows
            Some(m) => self.listed(m, &self.bind_for(target)).rows.iter()
                .filter(|o| menu_rows::camera_group(o) == group && self.layout_tab(o) == tab && self.web_kept(target, o) && !self.off_menu(o))
                .cloned().collect(),
            None => self.settings_in(target, Some(tab)).filter(|o| menu_rows::camera_group(o) == group).cloned().collect(),
        }
    }

    /// One setting as the page draws it: its value, how it may be changed, and what stands in the way (`web_row_in`, its
    /// links in the menu set `target` opens on).
    #[cfg(test)]
    pub(crate) fn web_row(&self, target: usize, linked: &[Setting]) -> Value {
        self.web_row_in(target, None, linked)
    }

    /// `web_row` on a page showing the camera's menu `menu` (None: the one a link opens): its links land where a jump
    /// of the window does from there (`web_place`). A row a menu laid out (`Setting::shown_in`) is titled as the camera
    /// draws it there, with the setting's full name (`full_name`) where that is other; its sub-choices, owner and pages
    /// are that menu's.
    pub(crate) fn web_row_in(&self, target: usize, menu: Option<&str>, linked: &[Setting]) -> Value {
        let s = &linked[0];
        let Some(doc) = &self.doc else { return Value::Null };
        let now = menu.or(s.shown_in.as_deref());
        let (cur, orig) = (doc.value(target, s.slot()), doc.original_value(target, s.slot()));
        // every record in its mapped shape, and none view only outside Expert mode (a setting no menu writes:
        // `locked_why`, whose words the row carries)
        let locked = linked.iter().find_map(|l| self.locked_why(l, target));
        let shapes = linked.iter().all(|l| self.shape_ok_in(l, target)) && locked.is_none();
        let editable = self.editable();
        let eff_scalar = self.effective_scalar_in(s, target);
        let non_scalar = !eff_scalar && s.index.is_none() && s.text.is_none();
        let row_changed = if non_scalar {
            doc.edited.sections.get(target).and_then(|sec| sec.get(s.id)).map(|r| &r.value)
                != doc.original.sections.get(target).and_then(|sec| sec.get(s.id)).map(|r| &r.value)
        } else {
            cur != orig
        };
        let label_str = if non_scalar && cur.is_none() {
            Self::describe_in_set(&doc.edited, target, s)
        } else {
            Self::describe(s, cur)
        };
        let orig_str = if non_scalar && orig.is_none() {
            Self::describe_in_set(&doc.original, target, s)
        } else {
            Self::describe(s, orig)
        };
        let mut row = json!({
            "key": s.key, "name": s.name,
            // the set the row shows and changes (the My Menu page's rows are the live settings', whatever set the page edits)
            "target": target,
            "changed": row_changed,
            "label": label_str, "original": orig_str,
        });
        // in a camera's menu, the row is titled as the camera draws it: the setting's own name, for its details;
        // flat lists show parent submenu context + humanized name when different (`flat_name`).
        let full = self.full_name(s);
        if full != s.name {
            row["full_name"] = json!(full);
            if !self.expert_tech_details() {
                let full_disp = self.def_of(s).display_title();
                if full_disp != full {
                    row["full_display_name"] = json!(full_disp);
                }
            }
        }
        if !self.expert_tech_details() {
            let disp = s.display_title();
            if disp != s.name {
                row["display_name"] = json!(disp);
            }
        }
        let flat = Self::flat_setting_name(menu_rows::camera_group(s), s);
        if flat != s.name {
            row["flat_name"] = json!(flat);
        }
        // what puts it back where the camera keeps it, where the plain Revert changes nothing, in the window's words
        // (`put_back_choice`) and with its hover (`put_back_hover`), for the page's button ("restore")
        if let Some((words, _)) = self.put_back_choice(linked, target) {
            row["put_back_why"] = json!(Self::put_back_hover(&words));
            row["put_back"] = json!(words);
        }
        // a value the camera keeps in more than one record: compact summary badge + full note + optional share toggle
        if let Some(badge) = linked.iter().find_map(|l| self.copy_badge(l, target)) {
            row["copy_note"] = json!(badge.full);
            row["copy_note_why"] = json!(badge.hover);
            row["copy_badge"] = json!({ "kind": badge.kind.as_str(), "short": badge.short });
        }
        if let Some(sw) = linked.iter().find_map(|l| self.share_switch_of(l, target)) {
            row["share_switch"] = json!({
                "key": sw.key,
                "name": sw.name,
                "separate": sw.separate,
                "separate_val": sw.separate_val,
                "shared_val": sw.shared_val,
                "now_label": sw.now_label,
                "next_label": sw.next_label,
                "editable": sw.editable,
            });
        }
        // a number with no name yet: why, for the value's hover and the row's details (`unnamed_why`)
        if let Some(why) = self.unnamed_why(s, cur) {
            row["unnamed"] = json!(why);
        }
        // the note is the mapping team's words, sent in Expert mode only
        if self.expert_tech_details() {
            row["note"] = json!(s.note);
        }
        // a setting whose proofs disagree, in Expert mode, in place of the proof line
        if self.expert_tech_details() && s.disputed {
            row["disputed"] = json!(DISPUTED);
        }
        // the line saying whether it was proved on the camera, unless Settings turns it off
        if self.shows_proof() {
            let (proof, proof_kind) = s.proof_badge_in(target);
            row["proof"] = json!(proof);
            row["proof_kind"] = json!(proof_kind);
            // its hover: why no proof reaches it, or what a proof is (`proved_hover`: a list proved partly on another
            // setting says so), as the window's proof line says
            row["proof_why"] = json!(s.unproved_in(target).map(|u| u.why.clone())
                .or_else(|| s.proved.as_ref().map(|p| {
                    if p.is_unverified() {
                        "Draft definition entry: not yet proved by choosing each option in the camera's own menu.".to_string()
                    } else {
                        proved_hover(s).to_string()
                    }
                }))
                .or_else(|| s.unproved_reason.as_ref().map(|u| u.why.clone())).unwrap_or_default());
        } else if s.not_on_camera() {
            // with the proof line off, the one plain fact it carries: the camera's menu has no row for it
            row["not_on_camera"] = json!(true);
        }
        // view only outside Expert mode, and why, in the window's words (`locked_why`), with its hover
        if let Some((why, hover)) = &locked {
            row["locked"] = json!(why);
            row["locked_why"] = json!(hover);
        }
        if s.proved.as_ref().is_some_and(|p| p.sampled.is_some()) {
            row["sampled"] = json!(true);
        }
        if let Some(dl) = self.shoot_mode_dial_state(doc, s, target) {
            let override_label = self.schema.camera.ui.as_ref()
                .and_then(|u| u.shoot_mode_dial.as_ref())
                .and_then(|d| d.menu_override_label.as_deref());
            row["dial_control"] = json!({
                "locked": dl.locked_by_dial,
                "now": dl.setup_dial_label,
                "override_label": override_label,
                "setup_link": dl.setup_dial_setting.as_ref().map(|ds| json!({
                    "tab": self.layout_tab(ds),
                    "group": menu_rows::camera_group(ds),
                    "key": ds.key,
                    "name": ds.name,
                })),
            });
        }
        if let Some(leaf) = s.row.last() {
            row["row_leaf"] = json!(leaf);
        }
        if self.schema.camera.ui.as_ref().is_some_and(|u| u.orientation_groups.iter().any(|og| og.switch_key.as_deref() == Some(s.key.as_str()))) {
            row["is_orientation_switch"] = json!(true);
        }
        if let Some(g2) = &s.grid_2d {
            row["grid_2d"] = json!(g2);
        }
        if let Some(bg) = &s.bracket_grid {
            row["bracket_grid"] = json!(bg);
        }
        if let Some(tp) = self.schema.camera.ui.as_ref().and_then(|u| u.panels.iter().find(|p| p.kind == "touch_pad_zones" && p.keys.contains(&s.key))) {
            row["touch_pad_zones"] = json!(tp.zones);
        }
        if let Some(rule) = &s.text {
            let text_of = |c: &CamSet| c.sections.get(target).and_then(|sec| sec.get(s.id)).and_then(|r| r.text());
            let rec = doc.edited.sections.get(target).and_then(|sec| sec.get(s.id));
            let (text, orig_text) = (text_of(&doc.edited).unwrap_or_default(), text_of(&doc.original).unwrap_or_default());
            row["kind"] = json!("text");
            row["changed"] = json!(text != orig_text);
            row["label"] = json!(text);
            row["original"] = json!(orig_text);
            row["max_len"] = json!(rule.max_len);
            row["uppercase"] = json!(rule.uppercase);
            row["editable"] = json!(editable && rec.is_some() && shapes);
        } else {
            let can_edit = editable && eff_scalar && cur.is_some() && shapes;
            let eff_cur = cur.and_then(|v| crate::pages::detail::clamped_scale_floor(s, v).map(|(fv, _)| fv)).or(cur);
            row["editable"] = json!(can_edit);
            row["value"] = json!(eff_cur);
            if let (Some((lo, hi)), Some(_)) = (self.edit_range_in(target, s), cur) {
                row["kind"] = json!("range");
                row["lo"] = json!(lo);
                row["hi"] = json!(hi);
                row["step"] = json!(s.step.unwrap_or(1).max(1));
                row["unit"] = json!(s.unit);
                // shown other than as stored (`shown_as`): the page shows and takes value / divide, as the window
                if let Some(a) = s.effective_shown_as() {
                    row["shown_as"] = json!({ "divide": a.divide, "decimals": a.decimals });
                }
            } else if eff_scalar && s.values.len() >= 2 {
                // [value, label (with the raw code when Settings shows them), established by a proof on the camera
                // (`Setting::established`), its help]; null for a value the menus never offer (listed only while the
                // file holds it): the window draws it as the value held now with no mark, its hover saying why, and so
                // does the page; never another video system's than the file's (`offered_values`)
                let offered = self.offered_values(s, target);
                let label = |v: i64, l: String| if self.show_raw { format!("{l}  [{v}]") } else { l };
                let seen = |v: i64| if s.never_offered(v).is_some() { Value::Null } else { json!(s.established(v)) };
                let mut options: Vec<Value> = offered.iter().map(|(v, l)| json!([v, label(*v, l.clone()), seen(*v), self.web_option_help(s, *v)])).collect();
                if let Some(v) = eff_cur.filter(|v| !options.iter().any(|o| o[0] == json!(v))) {
                    options.push(json!([v, label(v, Self::describe(s, eff_cur)), seen(v), self.web_option_help(s, v)]));
                }
                row["kind"] = json!("choice");
                row["options"] = json!(options);
                if let Some((lo, hi)) = s.range {
                    row["lo"] = json!(lo);
                    row["hi"] = json!(hi);
                    row["step"] = json!(s.step.unwrap_or(1).max(1));
                }
                if Self::is_categorized_picker(s, offered.len()) {
                    let cats = self.option_categories_for(s, &offered);
                    if cats.len() >= 2 {
                        let cats_json: Vec<Value> = cats.into_iter().map(|(cat, idxs)| {
                            let color = if cat == "Other" {
                                "#8a8a8a".to_string()
                            } else {
                                css_color(tab_color(&self.schema.camera, &cat))
                            };
                            let vals: Vec<i64> = idxs.into_iter().map(|i| offered[i].0).collect();
                            json!({ "name": cat, "color": color, "values": vals })
                        }).collect();
                        row["categories"] = json!(cats_json);
                    }
                }
                // the values the camera refuses, which the page marks as the window does (`REFUSED_HOVER`)
                if s.refused.iter().any(|v| offered.iter().any(|(o, _)| o == v) || Some(*v) == cur) {
                    row["refused"] = json!(s.refused);
                    row["refused_why"] = json!(REFUSED_HOVER);
                }
                row["hidden"] = json!(s.hidden_unproved(self.allow_unobserved));
                // Expert mode's line for them in the window's words (`hidden_words`), which the page draws under the
                // setting and in Compare's in-place choice, as the window does
                if s.hidden_unproved(self.allow_unobserved) > 0 {
                    row["hidden_words"] = json!(hidden_words(s.hidden_unproved(self.allow_unobserved)));
                }
                // as the camera lays them out, when it nests them (`option_tree`): the main options, each one value or
                // the choices of its own axis ([value, label under the option, seen, help]), the values offered only
                if let Some(tree) = s.option_tree() {
                    let shown = |v: i64| offered.iter().any(|(o, _)| *o == v) || Some(v) == cur;
                    let nodes: Vec<Value> = tree.iter().filter_map(|n| match n.value {
                        Some(v) => shown(v).then(|| json!({ "label": label(v, s.label_for(v).unwrap_or(&n.label).to_string()), "value": v })),
                        None => {
                            let subs: Vec<Value> = n.options.iter().filter(|(v, _)| shown(*v))
                                .map(|(v, l)| json!([v, label(*v, l.clone()), seen(*v), self.web_option_help(s, *v)])).collect();
                            (!subs.is_empty()).then(|| json!({ "label": n.label, "options": subs }))
                        }
                    }).collect();
                    row["tree"] = json!(nodes);
                }
                if !s.option_inactive.is_empty() {
                    let mut og = serde_json::Map::new();
                    for v in offered.iter().map(|(v, _)| *v).chain(cur.into_iter().filter(|v| !offered.iter().any(|(o, _)| o == v))) {
                        if let Some((text, dim)) = self.option_grey(s, v, target, now) {
                            og.insert(v.to_string(), json!({ "text": text, "dim": dim }));
                        }
                    }
                    if !og.is_empty() {
                        row["option_grey"] = Value::Object(og);
                    }
                }
            } else if non_scalar {
                let cur_rec = doc.edited.sections.get(target).and_then(|sec| sec.get(s.id));
                let orig_rec = doc.original.sections.get(target).and_then(|sec| sec.get(s.id));
                let is_pfz = self.schema.camera.ui.as_ref().is_some_and(|u| {
                    u.panels.iter().any(|p| p.kind == "preset_focus_zoom" && p.keys.contains(&s.key))
                });
                let hide_raw_pfz = is_pfz && !self.expert_tech_details();
                if let Some(rec) = cur_rec.filter(|r| !hide_raw_pfz && r.count > 1 && matches!(r.elem_size, 1 | 2 | 4 | 8)) {
                    let count = rec.count as usize;
                    let slot_indices: Vec<usize> = if !s.expert_indices.is_empty() && !self.expert_tech_details() {
                        (0..count).filter(|i| !s.expert_indices.contains(i)).collect()
                    } else {
                        (0..count).collect()
                    };
                    let offered = if s.values.len() >= 2 { self.offered_values(s, target) } else { Vec::new() };
                    let raw_bounds = if offered.len() < 2 && self.prefs.expert && self.allow_raw_edits {
                        web_elem_bounds(rec.elem_size)
                    } else {
                        None
                    };
                    let range = if s.prefers_named_values() { None } else { s.range.or(raw_bounds).filter(|(lo, hi)| lo <= hi) };
                    let can_edit_slots = editable && shapes && (offered.len() >= 2 || range.is_some());
                    let label = |v: i64, l: String| if self.show_raw { format!("{l}  [{v}]") } else { l };
                    let seen = |v: i64| if s.never_offered(v).is_some() { Value::Null } else { json!(s.established(v)) };
                    let slots: Vec<Value> = slot_indices.iter().map(|&i| {
                        let cur_i = rec.elem(i);
                        let orig_i = orig_rec.and_then(|r| r.elem(i));
                        let slot_label = if let Some(lbl) = s.slot_labels.get(i).filter(|l| !l.is_empty()) {
                            lbl.clone()
                        } else if !s.expert_indices.is_empty() && s.expert_indices.contains(&i) {
                            self.schema.camera.ui.as_ref()
                                .and_then(|u| u.custom_holds.as_ref())
                                .and_then(|ch| ch.working_copy_label.as_deref())
                                .unwrap_or("Working slot")
                                .to_string()
                        } else if is_pfz {
                            format!("Preset {}", i + 1)
                        } else {
                            format!("Item {}", i + 1)
                        };
                        json!({
                            "index": i,
                            "label": slot_label,
                            "value": cur_i,
                            "value_label": Self::describe(s, cur_i),
                            "original": orig_i,
                            "original_label": Self::describe(s, orig_i),
                            "changed": cur_i != orig_i,
                        })
                    }).collect();
                    row["kind"] = json!("slots");
                    row["slots"] = json!(slots);
                    row["editable"] = json!(can_edit_slots);
                    if offered.len() >= 2 {
                        let mut options: Vec<Value> = offered.iter().map(|(v, l)| json!([v, label(*v, l.clone()), seen(*v), self.web_option_help(s, *v)])).collect();
                        for &i in &slot_indices {
                            if let Some(v) = rec.elem(i).filter(|v| !offered.iter().any(|(o, _)| o == v)) {
                                if !options.iter().any(|o| o[0] == json!(v)) {
                                    options.push(json!([v, label(v, Self::describe(s, Some(v))), seen(v), self.web_option_help(s, v)]));
                                }
                            }
                        }
                        row["options"] = json!(options);
                    } else if let Some((lo, hi)) = range {
                        row["lo"] = json!(lo);
                        row["hi"] = json!(hi);
                        row["step"] = json!(s.step.unwrap_or(1).max(1));
                        row["unit"] = json!(s.unit);
                        if let Some(a) = s.effective_shown_as() {
                            row["shown_as"] = json!({ "divide": a.divide, "decimals": a.decimals });
                        }
                    }
                } else {
                    row["kind"] = json!("fixed");
                    row["editable"] = json!(false);
                }
            } else {
                row["kind"] = json!("fixed");
                row["editable"] = json!(false);
            }
            if cur != orig {
                row["warn"] = json!(cur.and_then(|v| s.acceptance(v)));
            }
            // a value of another video system than the file's, edited or not, as the window's detail panel says it
            if let Some(why) = cur.and_then(|v| self.other_system_words(s, v, target)) {
                row["warn"] = json!(match row["warn"].as_str() { Some(w) => format!("{w}. {why}"), None => why });
            }
        }
        if s.text.is_none() {
            if let Some(af) = self.resolve_af_frame_pair(doc, target, s) {
                row["af_frame"] = json!({
                    "focus_is_x": af.focus_is_x,
                    "x_key": af.x_key,
                    "y_key": af.y_key,
                    "x": af.x,
                    "y": af.y,
                    "x_lo": af.x_lo,
                    "x_hi": af.x_hi,
                    "y_lo": af.y_lo,
                    "y_hi": af.y_hi,
                    "box_w": af.box_w,
                    "box_h": af.box_h,
                    "canvas_w": af.canvas_w,
                    "canvas_h": af.canvas_h,
                    "editable": editable && shapes && af.x_editable && af.y_editable,
                });
            }
        }
        if self.schema.camera.ui.as_ref().is_some_and(|u| u.panels.iter().any(|p| p.kind == "preset_focus_zoom" && p.keys.contains(&s.key))) {
            let pslots = self.web_preset_focus_zoom_slots(doc, target);
            if !pslots.as_array().is_some_and(Vec::is_empty) {
                row["preset_slots"] = pslots;
            }
        }
        if self.has_orientation_owner_row(s) {
            let orients = self.web_focus_area_orientations(doc, target, s);
            if !orients.as_array().is_some_and(Vec::is_empty) {
                row["orientations"] = orients;
            }
            if let Some((sw_label, is_off, switches_area)) = self.switch_vh_af_status(doc, target) {
                let sw_name = self.schema.camera.ui.as_ref()
                    .and_then(|u| u.orientation_groups.iter().find_map(|g| g.switch_key.as_deref()))
                    .and_then(|k| self.index_of_key(k))
                    .map_or("Orientation switch", |i| self.schema.settings[i].name.as_str());
                row["switch_vh_switches_area"] = json!(switches_area);
                row["switch_vh_name"] = json!(sw_name);
                row["switch_vh_note"] = json!(if is_off {
                    format!("{sw_name} is {sw_label} — camera uses Horizontal for all orientations (Vertical values stay stored in the file).")
                } else if !switches_area {
                    format!("{sw_name} is {sw_label} — camera switches AF point position vertically, but uses Horizontal's Focus Area mode for all orientations.")
                } else {
                    format!("{sw_name} is {sw_label} — camera switches Horizontal, Grip Up (shutter on top), and Grip Down (shutter on bottom) automatically.")
                });
            }
        }
        let companions = self.web_hold_companions(doc, target, now, s);
        if !companions.is_empty() {
            row["hold_companions"] = json!(companions);
            if let Some(ch_row) = self.schema.camera.ui.as_ref()
                .and_then(|u| u.custom_holds.as_ref())
                .and_then(|ch| {
                    let dk = self.def_of(s).key.as_str();
                    ch.rows.iter().find(|r| !r.subs.is_empty() && r.cells.iter().any(|c| c.reg_key == dk || c.val_key.as_deref() == Some(dk)))
                })
            {
                if let Some(h) = ch_row.companion_heading.as_deref() {
                    row["hold_companions_heading"] = json!(h);
                }
                if let Some(sub) = ch_row.companion_subtitle.as_deref() {
                    row["hold_companions_subtitle"] = json!(sub);
                }
            }
        }
        let is_dial_panel = self.schema.camera.ui.as_ref().is_some_and(|u| {
            u.panels.iter().any(|p| {
                (p.kind == "dial_wheel" && p.controls.iter().any(|c| c.key == s.key))
                    || (p.kind == "my_dial" && p.my_dial_sets.iter().any(|ms| ms.slots.iter().any(|sl| sl.key == s.key)))
            })
        });
        if is_dial_panel
            && s.copy_of.is_none()
            && s.copies.is_empty()
            && s.row_icons.iter().flatten().next().is_none()
            && s.row_menus.len() >= 2
        {
            let joined = match s.row_menus.as_slice() {
                [a, b] => format!("{a} and {b}"),
                many => format!("{}, and {}", many[..many.len() - 1].join(", "), many[many.len() - 1]),
            };
            row["camera_wide"] = json!(true);
            row["camera_wide_note"] = json!(format!("Camera-wide setting: applies across {joined} modes."));
        }
        if let Some(role) = self.image_quality_role_note(s) {
            row["iq_role_note"] = json!(role);
        }
        if self.camera_layout() {
            if let Some((iq_link, rm_link)) = self.web_rec_media_iq_links(target, menu) {
                let iq_spec = self.schema.camera.ui.as_ref().and_then(|u| u.image_quality.as_ref());
                let head0 = s.row.first().map(String::as_str);
                if head0.is_some() && head0 == iq_spec.and_then(|iq| iq.rec_media_heading.as_deref()) {
                    row["image_quality_link"] = iq_link;
                    row["rec_media_link"] = rm_link;
                } else if head0.is_some() && head0 == iq_spec.and_then(|iq| iq.heading.as_deref()) {
                    row["rec_media_link"] = rm_link;
                }
            }
        }
        let lines = self.active_grey_rules(s, target, now);
        let to_json = |clause: usize, l: &crate::pages::detail::GreyLine| {
            let act = l.activate.as_ref().filter(|_| editable);
            let unlock = act.map(|(_, _, _, name, label)| format!("Activate (set {name} to {label})"));
            let unlock_why = act.and_then(|(sec, slot, unlock, _, _)| self.activate_blocked_why(*sec, *slot, *unlock));
            json!({
                "text": l.text, "unlock": unlock, "unlock_why": unlock_why,
                "muted": l.muted, "cable": l.cable, "menu": now, "clause": clause,
            })
        };
        if let Some((first, rest)) = lines.split_first() {
            row["inactive"] = to_json(0, first);
            if !rest.is_empty() {
                row["inactive_extra"] = json!(rest.iter().enumerate().map(|(i, l)| to_json(i + 1, l)).collect::<Vec<_>>());
            }
        }
        // as the menu shown stands for it (`grey`): dimmed, or as usual with the words beside it; and where the camera
        // greys it whatever the file holds (`grey_in`), for the details
        let grey = self.grey(s, target, now);
        row["dim"] = json!(grey.dim);
        row["grey_note"] = json!(grey.note);
        row["grey_in"] = json!(self.grey_in_words(s));
        // the rest of the window's detail panel: help, where it applies and is kept, how it was mapped, what the camera
        // writes with it and refuses, the records it lives in, its raw value, My Menu, and file B's text
        row["help"] = json!(s.help);
        row["help_from_file"] = json!(s.help_from_file);
        if !s.ai_brief().is_empty() {
            row["ai_brief"] = json!(s.ai_brief());
        }
        if !s.guide.is_empty() {
            row["guide"] = json!(s.guide);
        }
        if !s.affects.is_empty() {
            row["affects"] = json!(s.affects);
        }
        row["modes"] = json!(s.modes);
        if let Some(ml) = s.modes_label.as_deref() {
            row["modes_label"] = json!(ml);
        }
        row["stored"] = json!(if s.in_sets { Some("sets") } else if s.area == "global" { Some("live") } else { None });
        // where it sits on the camera (the name's hover), and, as the window's detail panel has them, the options that
        // have a choice of their own and the choice of the option chosen now, a row of its own to change it with
        if let Some(w) = menu_rows::place_words(s) {
            row["place"] = json!(w);
        }
        // its camera group, in the menu that laid it out (`web_camera_group`)
        let in_menu = s.shown_in.as_deref().filter(|m| self.menu_named(m).is_some());
        if menu_rows::is_own(s) {
            // every choice beside its options (`menu_rows::sub_choices`), each a row of its own to change it with; in
            // the camera layout, family choices drill down cleanly via `pages` instead of stacked inline boxes
            let group = self.web_camera_group(target, s);
            let show_expert = self.expert_tech_details();
            let mut subs: Vec<_> = menu_rows::sub_choices(s, group.iter())
                .into_iter()
                .filter(|(sub, _)| !self.camera_layout() || !self.is_family(sub))
                .collect();
            let mut mirror_gm_by_sub_key: std::collections::HashMap<String, String> = Default::default();
            if target > 0 {
                let mut drop_global = std::collections::HashSet::new();
                for (sub, opt) in &subs {
                    if sub.area == "set" && crate::pages::detail::grid_2d_axis(sub) == Some("y") {
                        if let Some(sync_k) = sub.grid_2d.as_ref().and_then(|g| g.sync_global_key.as_deref()) {
                            if let Some((g_sub, _)) = subs.iter().find(|(g, opt2)| opt2 == opt && g.key == sync_k) {
                                if g_sub.key != sub.key {
                                    mirror_gm_by_sub_key.insert(sub.key.clone(), g_sub.key.clone());
                                }
                                if !show_expert
                                    && doc.value(target, g_sub.slot()) == doc.value(target, sub.slot())
                                    && (doc.value(target, g_sub.slot()) != doc.original_value(target, g_sub.slot()))
                                        == (doc.value(target, sub.slot()) != doc.original_value(target, sub.slot()))
                                {
                                    drop_global.insert(g_sub.key.clone());
                                }
                            }
                        }
                    }
                }
                if !drop_global.is_empty() {
                    subs.retain(|(sub, _)| !drop_global.contains(&sub.key));
                }
            }
            if !subs.is_empty() {
                let mut options: Vec<&str> = subs.iter().map(|(_, o)| o.as_str()).collect();
                options.dedup();
                let rows: Vec<Value> = subs.iter().filter_map(|(sub, o)| {
                    let mut r = self.web_row_in(target, now, &self.web_linked_in(target, in_menu, &sub.key)?);
                    r["option"] = json!(o);
                    if let Some(mkey) = mirror_gm_by_sub_key.get(&sub.key) {
                        r["mirror_gm_key"] = json!(mkey);
                    }
                    // a family's setting (a look's parameter) is counted in its family's table, not again beside
                    // its row, in the flat list alone
                    if !self.camera_layout() && self.is_family(sub) {
                        r["family"] = json!(true);
                    }
                    if let Some(m) = r.as_object_mut() {
                        m.remove("beside");
                    }
                    Some(r)
                }).collect();
                let edited = rows.iter().filter(|r| r["changed"] == json!(true)).count();
                row["subs"] = json!({ "options": options, "now": cur.and_then(|v| s.label_for(v)), "rows": rows, "edited": edited });
            }
            if let Some(summary) = self.wb_ctemp_inline_summary(target, s) {
                row["wb_ctemp_summary"] = json!(summary);
            }
            // In camera layout, family options (both `on_page` profiles and `beside` looks) drill down uniformly.
            let drill = if self.camera_layout() { self.drill_pages_in(target, in_menu, s) } else { Vec::new() };
            let pages: Vec<Value> = if !drill.is_empty() {
                let all_in: Vec<Setting> = match in_menu {
                    Some(m) => self.settings_in_menu(target, m, None),
                    None => self.settings_in(target, None).cloned().collect(),
                };
                drill.into_iter().map(|dp| {
                    let on = all_in.iter().find(|o| o.key == dp.first_key).unwrap_or(s);
                    self.with_place(json!({
                        "option": dp.option,
                        "count": dp.count,
                        "edited": dp.edited,
                        "key": dp.first_key,
                        "owner_key": s.key,
                        "owner_name": s.name,
                        "group": menu_rows::camera_group(s),
                        "family_title": dp.family_title,
                        "drill": true,
                        "words": format!("Edit {} parameters ›", dp.option),
                    }), on, target, now)
                }).collect()
            } else {
                let page = |p: menu_rows::Page, on: &Setting| self.with_place(json!({ "option": p.option, "count": p.count, "key": p.key,
                    "words": App::page_link_words(&p.option, self.camera_layout()) }), on, target, now);
                match in_menu {
                    Some(m) => {
                        let listed = self.listed(m, &self.bind_for(target));
                        let among = || listed.rows.iter().filter(|o| self.web_kept(target, o));
                        menu_rows::pages(s, among()).into_iter().filter_map(|p| { let on = among().find(|o| o.key == p.key)?; Some(page(p, on)) }).collect()
                    }
                    None => menu_rows::pages(s, self.settings_in(target, None)).into_iter().filter_map(|p| {
                        let on = self.settings_in(target, None).find(|o| o.key == p.key)?;
                        Some(page(p, on))
                    }).collect(),
                }
            };
            if !pages.is_empty() {
                row["pages"] = json!(pages);
            }
        } else if self.camera_layout() && s.under_option.is_some() {
            // as on the camera a sub-choice is no row of its own: its owner's row ("beside") opens it, where the Menu
            // shows it (a search lists it as a row, with a link there)
            let group = self.web_camera_group(target, s);
            if let Some(own) = menu_rows::beside_owner(group.iter(), s) {
                let mut beside = self.with_place(json!({ "owner": own.key, "name": own.name, "option": s.under_option, "tab": s.tab, "group": s.group }), own, target, now);
                if self.is_family(s) {
                    if let Some(opt) = &s.under_option {
                        if let Some(o) = beside.as_object_mut() {
                            o.insert("open_sub".into(), json!({
                                "kind": "option",
                                "group": menu_rows::camera_group(s),
                                "owner_key": own.key,
                                "owner_name": own.name,
                                "option": opt,
                            }));
                        }
                    }
                }
                row["beside"] = beside;
            }
        }
        if self.expert_tech_details() {
            row["record"] = json!(format!("record 0x{:04x}", s.id));
        }
        if self.shows_record_ids() {
            row["record_id"] = json!(s.record_id_hex());
        }
        // the values its menus never offer, and a factory value the camera writes itself, in the window's words and hovers
        row["not_offered"] = json!(self.not_offered_lines(s).into_iter().map(|(text, title)| json!({ "text": text, "title": title })).collect::<Vec<_>>());
        row["display_rule"] = json!(s.display_rule);
        if self.expert_tech_details() {
            let ids: Vec<String> = linked.iter().map(|l| format!("0x{:04x}", l.id)).collect();
            row["records"] = json!(format!("{} {} ({}){}", if linked.len() > 1 { "Records" } else { "Record" }, ids.join(", "), s.area,
                if linked.len() > 1 { " · changing this updates all linked records together" } else { "" }));
        }
        row["record_hex"] = json!(format!("0x{:04x}", s.id));
        if self.show_raw {
            if s.text.is_some() {
                if let Some(rec) = doc.edited.sections.get(target).and_then(|sec| sec.get(s.id)) {
                    let bytes: Vec<String> = rec.value.iter().map(|b| format!("{b:02x}")).collect();
                    row["raw"] = json!(bytes.join(" "));
                }
            } else if let Some(v) = cur {
                row["raw"] = json!(v);
            }
        }
        if self.web_has_mymenu() {
            row["mymenu_on"] = json!(true);
            row["menu_code"] = json!(s.menu_code.is_some());
            match s.menu_code {
                Some(c) => row["mymenu"] = json!(self.mymenu_find(c).map(|(p, i)| json!({ "page": p + 1, "item": i + 1 }))),
                None => {
                    let txt = &self.schema.camera.text;
                    let why = match txt.mymenu_excluded_tab.as_deref().filter(|t| !t.is_empty()) {
                        Some(t) if s.tab == t => txt.mymenu_excluded_reason.clone().filter(|w| !w.is_empty()).unwrap_or_else(|| format!("This camera does not allow {t} items in {}", txt.my_menu_name())),
                        _ => format!("This item has no {} entry on the camera (it is part of another item's screen)", txt.my_menu_name()),
                    };
                    row["mymenu_why"] = json!(why);
                }
            }
        }
        if let Some(t) = s.text.as_ref().and(self.compare.as_ref()).and_then(|d| d.edited.sections.get(target)?.get(s.id)?.text()) {
            row["compare_text"] = json!(t);
        }
        if self.is_internal_mode_row(s, target) || self.is_af_registration_stored_data_row(s) {
            row["internal"] = json!(true);
        }
        let is_af_reg_master = self.is_af_registration_master_row(s);
        if is_af_reg_master {
            row["collapse_orient_children"] = json!(true);
        }
        if !self.expert_hidden_settings()
            && is_af_reg_master
            && self.af_registration_companion_changed(target)
        {
            row["changed"] = json!(true);
        }
        row
    }

    /// Change one setting: a value from its list or range, or its text. Checked as the window
    /// checks it: editing on, the record's shape as mapped, and a value the setting offers. A refusal
    /// carries the row as it still is ("row", and "value"), so the page puts its control back; a change
    /// answers the row ("row"), every row it changes on the page ("rows": that one, then those it greys
    /// out or brings back), the new "rev" and the edit counts, so the page patches them in place. In the page's camera
    /// menu (`menu`) the rows are that menu's (`web_linked_in`: titled as the camera draws them, showing the record for
    /// it); from Compare (`col`), the cell's own records.
    pub(super) fn web_set(&mut self, target: usize, body: &Value, from: &str, col_check: Result<(), (u16, &str)>) -> WebReply {
        let key = body["key"].as_str().unwrap_or("");
        let col_mode = body.get("col").and_then(|c| c.get(2)).and_then(Value::as_str).filter(|m| self.menu_named(m).is_some()).map(str::to_string);
        let has_col_mode = col_mode.is_some();
        let menu = col_mode.or_else(|| self.web_menu(body, target));
        let menu = menu.as_deref();
        let has_col = body.get("col").is_some_and(|c| !c.is_null());
        let in_menu = if let Some(m) = menu.filter(|_| has_col_mode) {
            self.web_mode_linked(target, m, key)
        } else if has_col {
            None
        } else {
            self.web_linked_in(target, menu, key).filter(|l| l.iter().any(|o| o.key == key))
        };
        let Some(mut linked) = in_menu.or_else(|| self.web_linked(target, key)) else { return WebReply::error(404, "No such setting here.") };
        // the record asked for first, as the page drew it (a Main tile keyed to another record of the row than its
        // first): the value is that record's own number, and its other records follow it (`apply`)
        linked.sort_by_key(|o| o.key != key);
        let s = &linked[0];
        let cur = self.doc.as_ref().and_then(|d| d.value(target, s.slot()));
        let refuse = |app: &Self, status: u16, why: &str| WebReply::refused(status, why, json!({ "row": app.web_row_in(target, menu, &linked), "value": cur }));
        if !self.editable() {
            return refuse(self, 409, &self.view_only_why(true));
        }
        // from the compare: the cell's column was checked against the unswapped file before `with_active_src`
        if let Err((status, why)) = col_check {
            return refuse(self, status, why);
        }
        if !linked.iter().all(|l| self.shape_ok_in(l, target)) {
            return refuse(self, 409, "This record does not have the shape it was mapped with, so it cannot be changed.");
        }
        // view only outside Expert mode: a setting no menu writes (`locked_why`)
        if let Some((why, _)) = self.locked_why(s, target) {
            return refuse(self, 409, &why);
        }
        // the records the camera keeps these settings' values in too (`copies`; for a copy, its setting and that
        // setting's other copies), and what they hold before the change: the reply carries the rows of those that move
        // with it, so the page shows them moved
        let mains: Vec<&Setting> = linked.iter().filter_map(|l| if l.copies.is_empty() { self.main_of(l) } else { Some(l) }).collect();
        let copies: Vec<(String, Slot, Option<i64>)> = mains.iter().flat_map(|m| std::iter::once(m.key.clone()).chain(m.copies.iter().cloned()))
            .filter_map(|k| self.schema.settings.iter().find(|c| c.key == k && kept_in(c, target)))
            .map(|c| (c.key.clone(), c.slot(), self.doc.as_ref().and_then(|d| d.value(target, c.slot())))).collect();
        // the settings an untick as the camera does sets besides the switch (`web_untick`), whose rows the reply carries
        let mut also: Vec<String> = Vec::new();
        let shown;
        let mut message = None;
        if let Some(text) = body["text"].as_str() {
            let Some(rule) = &s.text else { return refuse(self, 400, "This setting is not a text.") };
            let text = if rule.uppercase { text.to_uppercase() } else { text.to_string() };
            if let Err(e) = rule.check(&text) {
                return refuse(self, 400, &e);
            }
            if let Some(why) = self.apply(vec![Action::SetText(target, s.id, text.clone())]) {
                return refuse(self, 409, &why);
            }
            shown = text;
        } else if let Some(idx_u64) = body["index"].as_u64() {
            let Some(v) = body["value"].as_i64() else { return refuse(self, 400, "No value given.") };
            if s.scalar || s.index.is_some() || s.text.is_some() {
                return refuse(self, 409, "This setting cannot be changed by slot index.");
            }
            let Some(rec) = self.doc.as_ref().and_then(|d| d.edited.sections.get(target)).and_then(|sec| sec.get(s.id)) else {
                return refuse(self, 409, "This setting's record is missing in this file.");
            };
            if idx_u64 >= rec.count as u64 || !matches!(rec.elem_size, 1 | 2 | 4 | 8) {
                return refuse(self, 400, "Invalid slot index.");
            }
            if !s.expert_indices.is_empty() && !self.expert_tech_details() && s.expert_indices.contains(&(idx_u64 as usize)) {
                return refuse(self, 409, "That slot is available in Expert mode only.");
            }
            let cur_i = rec.elem(idx_u64 as usize);
            if Some(v) != cur_i {
                if let Some(why) = self.other_system_words(s, v, target) {
                    return refuse(self, 400, &format!("Not changed: {why} Choose one of the values offered."));
                }
            }
            let raw_bounds = if s.values.len() < 2 && self.prefs.expert && self.allow_raw_edits {
                web_elem_bounds(rec.elem_size)
            } else {
                None
            };
            let range = if s.prefers_named_values() { None } else { s.range.or(raw_bounds).filter(|(lo, hi)| lo <= hi) };
            let ok = match range {
                Some((lo, hi)) => (lo..=hi).contains(&v) && (v as i128 - lo as i128).rem_euclid(s.step.unwrap_or(1).max(1) as i128) == 0,
                None => self.offered_values(s, target).iter().any(|(o, _)| *o == v) || Some(v) == cur_i,
            };
            if !ok {
                return refuse(self, 400, "Not a value this setting offers.");
            }
            let acts = vec![Action::Set(target, (s.id, Some(idx_u64 as u16)), v)];
            let why = match self.web_untick(&acts, body) {
                Ok(None) => self.apply(acts),
                Ok(Some((ask, like_camera))) => {
                    if like_camera {
                        also = ask.keys.clone();
                    }
                    self.apply_untick(acts, &ask, like_camera)
                }
                Err(Ok(ask)) => return WebReply::json(json!({ "ask": ask, "row": self.web_row_in(target, menu, &linked), "value": cur_i })),
                Err(Err(why)) => return refuse(self, 409, &why),
            };
            if let Some(why) = why {
                return refuse(self, 409, &why);
            }
            shown = format!("slot {} = {}", idx_u64 + 1, Self::describe(s, Some(v)));
        } else {
            let Some(v) = body["value"].as_i64() else { return refuse(self, 400, "No value given.") };
            if !self.effective_scalar_in(s, target) || cur.is_none() || s.text.is_some() {
                return refuse(self, 409, "This setting cannot be changed here.");
            }
            // a value the menus offer only under another video system than the file was saved under: why, and what to do
            if Some(v) != cur {
                if let Some(why) = self.other_system_words(s, v, target) {
                    return refuse(self, 400, &format!("Not changed: {why} Choose one of the values offered."));
                }
            }
            let ok = match self.edit_range_in(target, s) {
                Some((lo, hi)) => (lo..=hi).contains(&v) && (v as i128 - lo as i128).rem_euclid(s.step.unwrap_or(1).max(1) as i128) == 0,
                None => self.offered_values(s, target).iter().any(|(o, _)| *o == v) || Some(v) == cur,
            };
            if !ok {
                return refuse(self, 400, "Not a value this setting offers.");
            }
            let acts = vec![Action::Set(target, s.slot(), v)];
            // a switch that keeps copies apart, unticked: the window's question first (`untick_ask`), answered in
            // `untick` ("camera": the families too, as one step; "box": the switch alone); nothing changed until then.
            // A step that would leave a setting held by none of its copies is refused, with why (`apply`)
            let why = match self.web_untick(&acts, body) {
                Ok(None) => self.apply(acts),
                Ok(Some((ask, like_camera))) => {
                    if like_camera {
                        also = ask.keys.clone();
                    }
                    self.apply_untick(acts, &ask, like_camera)
                }
                Err(Ok(ask)) => return WebReply::json(json!({ "ask": ask, "row": self.web_row_in(target, menu, &linked), "value": cur })),
                Err(Err(why)) => return refuse(self, 409, &why),
            };
            if let Some(why) = why {
                return refuse(self, 409, &why);
            }
            shown = Self::describe(s, Some(v));
            // another record of the setting with no value of that name, left as it was: said, as the window says it; and
            // a limit moved to keep two in order (`limit_moves`), as the window's status says it. Worked out for the
            // definition's own setting (`def_of`): a menu's row is the setting as that menu lays it out, which no record
            // of the definition is a twin of
            message = self.twins_left(self.def_of(s), v, target);
            if let Some(m) = &self.copy_txn.limits_moved.1 {
                message = Some(message.map_or_else(|| m.clone(), |t| format!("{t} {m}")));
            }
        }
        // by the setting's own name, as the window's status names it, not the camera's title of a menu's row
        self.status = format!("{} set to {shown} {from}", self.def_of(s).name);
        if let Some(m) = &message {
            self.status = format!("{} {m}", self.status);
        }
        let row = self.web_row_in(target, menu, &linked);
        // the rows greyed out (or no longer) by a record this change wrote, each once
        let mut keys: Vec<String> = Vec::new();
        let hits = |r: &camset_editor::schema::InactiveRule| {
            let (sec, slot) = self.blocker_target_in_for_codes(Src::A, target, r.record, r.index, menu, &r.values);
            sec == target && linked.iter().any(|l| l.id == slot.0 && (slot.1.is_none() || l.index.is_none() || l.index == slot.1))
        };
        for o in self.settings_in(target, None) {
            if (o.inactive_when.as_ref().is_some_and(hits)
                || o.inactive_if.as_ref().is_some_and(|r| hits(&r.rule))
                || o.inactive_rules.iter().any(|c| c.all.iter().any(hits))
                || o.option_inactive.iter().any(|e| e.all.iter().any(hits)))
                && !linked.iter().any(|l| l.key == o.key)
            {
                let first = self.web_linked_in(target, menu, &o.key).and_then(|l| l.first().map(|f| f.key.clone()));
                if let Some(k) = first.filter(|k| !keys.contains(k)) {
                    keys.push(k);
                }
            }
        }
        // the row whose option this setting is the choice for: its detail shows the choice
        if let Some(own) = menu_rows::owner(self.web_camera_group(target, s).iter(), s) {
            let first = self.web_linked_in(target, menu, &own.key).and_then(|l| l.first().map(|f| f.key.clone()));
            if let Some(k) = first.filter(|k| !keys.contains(k)) {
                keys.push(k);
            }
        }
        // every copy that moved with it
        for (k, slot, was) in &copies {
            if self.doc.as_ref().and_then(|d| d.value(target, *slot)) != *was && !keys.contains(k) && !linked.iter().any(|l| &l.key == k) {
                keys.push(k.clone());
            }
        }
        // every limit moved to keep two in order (`limit_moves`), with its copies
        for &(si, i) in &self.copy_txn.limits_moved.0 {
            let m = &self.schema.settings[i];
            for k in std::iter::once(&m.key).chain(&m.copies) {
                if si == target && !keys.contains(k) && !linked.iter().any(|l| &l.key == k) {
                    keys.push(k.clone());
                }
            }
        }
        // every setting an untick as the camera does set with it
        for k in also {
            if !keys.contains(&k) && !linked.iter().any(|l| l.key == k) {
                keys.push(k);
            }
        }
        // in a menu, each row once as the page shows it (a copy in its setting's row is that row)
        let mut drawn = vec![linked[0].key.clone()];
        let once = menu.is_some();
        let rows: Vec<Value> = std::iter::once(row.clone())
            .chain(keys.iter().filter_map(|k| self.web_linked_in(target, menu, k)).filter(|l| {
                let first = l[0].key.clone();
                !once || (!drawn.contains(&first) && { drawn.push(first); true })
            }).map(|l| self.web_row_in(target, menu, &l)))
            .collect();
        let (na, nb) = self.true_docs();
        let edits = na.map_or(0, |d| d.changes().len());
        let edits_b = nb.map_or(0, |d| d.changes().len());
        WebReply::json(json!({ "row": row, "rows": rows, "rev": self.web_rev(), "edits": edits, "edits_b": edits_b, "total_edits": edits + edits_b,
            "can_undo": !self.undo.is_empty(), "can_redo": !self.redo.is_empty(), "message": message }))
    }

    /// The page's side of the window's question before a switch that keeps copies apart leaves the values that keep a
    /// family apart (`untick_ask`), for the changes `acts`: Ok(None) where nothing is asked; the question and whether
    /// the answer the request carries (`untick`) is "camera" (true: the families too, `apply_untick` then makes the step
    /// and refuses a choice that is blocked) or "box" (false: the switch alone), Ok(Some); the question as the page draws
    /// it (`UntickAsk::web`, with the file's state, `rev`, which the answer must carry back), Err(Ok), while there is no
    /// answer; or, Err(Err), why an answer is not taken: one to a file since changed, or one the question does not
    /// offer.
    pub(super) fn web_untick_plan(&self, acts: Vec<Action>, body: &Value, expected_rev: Option<&str>) -> Result<UntickPlan, Result<Value, String>> {
        let rev_now = expected_rev.map(str::to_string).unwrap_or_else(|| self.ask_rev());
        // an answer is to the question asked of the file as it was then (its `rev`, `ask_rev`, which the page sends
        // back as `ask_rev`): one to a file since changed (another edit, the history moved) is refused, as the window
        // refuses it
        if body["untick"].is_string() && body["ask_rev"].as_str() != Some(rev_now.as_str()) {
            return Err(Err("Not changed: the file changed while the question was open. Make the change again to see the question as the file stands now.".into()));
        }
        let Some(ask) = self.untick_ask(&acts) else { return Ok(UntickPlan::Direct(acts)) };
        match body["untick"].as_str() {
            None => {
                let mut q = ask.web();
                q["rev"] = json!(rev_now);
                Err(Ok(q))
            }
            Some("box") => Ok(UntickPlan::Resolved { acts, ask: Box::new(ask), like_camera: false }),
            Some("camera") => Ok(UntickPlan::Resolved { acts, ask: Box::new(ask), like_camera: true }),
            Some(_) => Err(Err(format!("Not changed: the question before setting {} to {} has no such answer.", ask.switch, ask.to_label))),
        }
    }

    pub(super) fn web_untick(&self, acts: &[Action], body: &Value) -> Result<Option<(UntickAsk, bool)>, Result<Value, String>> {
        match self.web_untick_plan(acts.to_vec(), body, None)? {
            UntickPlan::Direct(_) => Ok(None),
            UntickPlan::Resolved { ask, like_camera, .. } => Ok(Some((*ask, like_camera))),
        }
    }

    pub(super) fn web_untick_exec(&mut self, plan: UntickPlan) -> Result<(), Result<Value, String>> {
        let made = match plan {
            UntickPlan::Direct(acts) => self.apply(acts),
            UntickPlan::Resolved { acts, ask, like_camera } => self.apply_untick(acts, &ask, like_camera),
        };
        if let Some(why) = made {
            self.copy_txn.rows_copied.take();
            self.copy_txn.rows_set.take();
            self.copy_txn.copy_skipped.take();
            return Err(Err(why));
        }
        Ok(())
    }

    /// `acts` made for a page request that may change a switch as `untick_ask` asks about (`web_untick`): its question
    /// as the answer (`ask`), or the step made (`apply`, `apply_untick`), Err with why it was refused. What a copy of
    /// several rows at once told `apply` is let go with a question or a refusal of the answer, so nothing is left for
    /// the next step.
    pub(super) fn web_untick_apply(&mut self, acts: Vec<Action>, body: &Value) -> Result<(), Result<Value, String>> {
        let plan = match self.web_untick_plan(acts, body, None) {
            Ok(p) => p,
            Err(e) => {
                self.copy_txn.rows_copied.take();
                self.copy_txn.rows_set.take();
                self.copy_txn.copy_skipped.take();
                return Err(e);
            }
        };
        self.web_untick_exec(plan)
    }

    /// The hover texts of a row's detail lines, the same for every row, so they are sent once.
    pub(super) fn web_row_hovers(&self) -> Value {
        json!({
            // the window's hover of a setting's help (`help_hover`): the camera's own, or the project's own words
            "help": self.help_hover(true, &self.schema.help_file_name()),
            "help_own": self.help_hover(false, ""),
            "modes": self.modes_hover(),
            "sets": self.memories_hover(),
            "live": "The memories don't keep it",
            "record": "How the meaning was established: SDK (a Camera Remote SDK property), Menu (stepped on the camera), Derived (from file comparisons), User",
            "record_map": "The record and its neighbours in file order",
        })
    }

    /// An option's hover text in the window's list: its help and whose words it is (the camera's own or Camset's,
    /// value by value, as the window's), and the window's warning when no proof on the camera established it.
    pub(super) fn web_option_help(&self, s: &Setting, v: i64) -> Option<String> {
        let whose = |h: &str| format!("{h}\n\n{}", self.help_hover(s.option_help_from_file.contains(&v), &self.schema.help_file_name()));
        // a value the menus never offer, listed while the file holds it, says why, as the window's option does
        let never = s.never_offered(v).map(|n| format!("The camera's menus never offer this value: {}", n.why));
        let unseen = never.clone().unwrap_or_else(|| UNPROVED_HOVER.to_string());
        match (s.option_help(v), s.established(v) && never.is_none()) {
            (Some(h), true) => Some(whose(h)),
            (Some(h), false) => Some(format!("{}\n\n{unseen}", whose(h))),
            (None, true) => None,
            (None, false) => Some(unseen),
        }
    }

    /// The open file holds this camera's My Menu (`mymenu_pages`), so its items can be added and removed.
    pub(super) fn web_has_mymenu(&self) -> bool {
        let Some(mm) = self.schema.camera.my_menu.as_ref().filter(|m| !m.records.is_empty()) else { return false };
        self.doc.as_ref().and_then(|d| d.edited.sections.first()).is_some_and(|sec| {
            mm.records.iter().all(|&id| sec.get(id).is_some_and(|r| r.count > 0 && matches!(r.elem_size, 1 | 2 | 4 | 8)))
        })
    }

    /// The My Menu page as the window's (`mymenu_view`), always for the live settings (`target` names the set the page
    /// edits, for its note only): each page's places in order, an item by the camera's name for it, with the setting
    /// it opens (where to open it, and its value), the others it holds, whether the place was edited and what it held,
    /// and whether it can move up or down, and whether it has the item picker (an item's place, and the place a new
    /// item goes to: on a packed page its first empty one); every item a place can hold (`mymenu_items`), with the
    /// tab of the setting that carries it and where it is in My Menu, and what the picker says of the items it leaves
    /// out; then the settings of My Menu's own tab by group, as rows. An item's setting opens where Edit shows it in the
    /// page's camera menu `menu` (`web_place`), and says so (`where_in`).
    pub(super) fn web_mymenu(&self, target: usize, menu: Option<&str>) -> Value {
        let name = self.schema.camera.text.my_menu_name();
        let doc = self.doc.as_ref();
        let packed = self.schema.camera.my_menu.as_ref().is_some_and(|m| m.packed);
        let place = |p: usize, i: usize, x: &MyMenuPlace, first_empty: Option<usize>| {
            let opens = x.settings.first().map(|s| {
                let held = s.text.is_some() || doc.is_some_and(|d| d.value(0, s.slot()).is_some());
                let at = self.web_place(s, 0, menu);
                let mut o = json!({ "key": s.key, "name": s.name, "tab": s.tab, "group": at["open_group"].clone(), "where": self.where_in(s, 0, menu),
                    "value": if held { self.row_value_in(0, s) } else { "not held in this file".to_string() }, "held": held });
                if let Some(m) = o.as_object_mut() { m.extend(at); }
                o
            });
            // the place's own key, which Compare's Open in Edit opens it by (the page marks it, as the window does)
            let key = self.schema.camera.my_menu.as_ref().and_then(|mm| self.schema.settings.iter().find(|s| self.is_mymenu_place(s) && Some(&s.id) == mm.records.get(p) && s.index == u16::try_from(i).ok()))
                .map(|s| s.key.clone());
            json!({ "key": key, "code": x.code, "empty": x.empty, "name": x.name, "edited": x.edited, "was": x.edited.then_some(&x.was), "opens": opens,
                "more": x.settings.iter().skip(1).map(|s| format!("{} > {} > {}", s.tab, s.group, s.name)).collect::<Vec<_>>(),
                "up": self.mymenu_move(p, i, -1).is_some(), "down": self.mymenu_move(p, i, 1).is_some(),
                "pick": !x.empty || !packed || first_empty == Some(i) })
        };
        let pages = self.mymenu_places().map(|pages| pages.iter().enumerate().map(|(p, places)| {
            let first_empty = places.iter().position(|x| x.empty);
            json!({
                "name": format!("{name} {}", p + 1),
                "held": places.iter().filter(|x| !x.empty).count(),
                "places": places.iter().enumerate().map(|(i, x)| place(p, i, x, first_empty)).collect::<Vec<_>>(),
            })
        }).collect::<Vec<_>>());
        let at = |code: i64| self.mymenu_find(code).map(|(p, i)| json!({ "page": p + 1, "item": i + 1 }));
        let items: Vec<Value> = self.mymenu_items().into_iter().map(|x| json!({ "code": x.code, "name": x.name, "tab": x.tab, "in": at(x.code) })).collect();
        let groups: Vec<Value> = self.mymenu_groups().into_iter().map(|(g, rows)| json!({
            "name": g, "color": css_color(tab_color(&self.schema.camera, name)), "tab": name,
            "rows": rows.iter().map(|r| self.web_row_in(0, menu, r)).collect::<Vec<_>>(),
        })).collect();
        json!({
            "name": name, "pages": pages, "groups": groups, "editable": self.editable(),
            "items": items, "excluded": self.mymenu_excluded_words(),
            "lead": self.mymenu_lead(false), "memory": self.mymenu_memory_note(target),
            "missing": self.mymenu_missing(),
        })
    }

    /// One family (Picture Profiles, Creative Looks) as the window's table (`pp_table`): a row per parameter, a
    /// column per profile; each cell is a row of the page (`rows`), named by its key, its links in the page's camera
    /// menu `menu`.
    pub(crate) fn web_family(&self, target: usize, menu: Option<&str>, title: &str, pp: &[Setting]) -> Value {
        let show_noc = self.expert_hidden_settings();
        let fam = self.family_of(pp);
        let visible_pp: Vec<&Setting> = pp.iter()
            .filter(|s| show_noc || (!s.not_on_camera() && !Self::hidden_family_cell(fam, s)))
            .collect();
        let mut params: Vec<&str> = Vec::new();
        for s in &visible_pp {
            if !params.contains(&s.name.as_str()) {
                params.push(&s.name);
            }
        }
        let mut indices: Vec<usize> = visible_pp.iter()
            .filter_map(|s| s.index)
            .filter(|i| i & camset::FIELD == 0)
            .map(|i| i as usize)
            .collect();
        indices.sort_unstable();
        indices.dedup();
        // column titles from the group names, as the family says ("Picture Profile PP3" -> "PP3" with group_suffix)
        let profiles: Vec<String> = indices.iter().map(|&i| visible_pp.iter().find(|s| s.index == Some(i as u16)).map(|s| self.family_column(pp, &s.group)).unwrap_or_default()).collect();
        let (mut rows, mut cells) = (Vec::new(), Vec::new());
        for name in &params {
            let line: Vec<Option<String>> = indices.iter().enumerate().map(|(ci, &i)| {
                let linked: Vec<Setting> = visible_pp.iter().copied().filter(|s| s.name == *name && s.index == Some(i as u16)).cloned().collect();
                let (id, key) = linked.first().map(|s| (s.id, s.key.clone()))?;
                let mut row = self.web_row_in(target, menu, &linked);
                row["cell_title"] = json!(format!("{} {name}: record 0x{id:04x}[{i}]", profiles[ci]));
                rows.push(row);
                Some(key)
            }).collect();
            cells.push(line);
        }
        let tab = pp.first().map_or("", |s| s.tab.as_str());
        json!({ "name": title, "family": true, "tab": tab, "color": css_color(tab_color(&self.schema.camera, tab)),
            "note": format!("{}Values the camera never produces are not offered.", self.family_note(pp)),
            "params": params, "profiles": profiles, "cells": cells, "rows": rows })
    }

    fn web_preset_focus_zoom_slots(&self, doc: &Doc, target: usize) -> Value {
        json!(self.preset_focus_zoom_slots(doc, target).into_iter().map(|sl| json!({
            "slot": sl.slot + 1,
            "registered": sl.registered,
            "status": sl.status,
            "lens": sl.lens,
            "serial": sl.serial,
            "focal_length": sl.focal_length,
            "focus_pos": sl.focus_pos,
            "zoom_pos": sl.zoom_pos,
        })).collect::<Vec<_>>())
    }

    fn web_focus_area_orientations(&self, doc: &Doc, target: usize, s: &Setting) -> Value {
        let Some(row_lbl) = s.row.first().map(String::as_str) else {
            return json!([]);
        };
        let rows = self.collect_orientation_rows(row_lbl, target, self.expert_tech_details());
        json!(rows.into_iter().map(|(base, cols)| {
            let cell = |opt: Option<&Setting>| opt.map(|x| Self::describe(x, doc.value(target, x.slot())));
            json!({
                "name": base,
                "h": cell(cols[0]),
                "up": cell(cols[1]),
                "down": cell(cols[2]),
                "h_key": cols[0].map(|x| x.key.as_str()),
                "up_key": cols[1].map(|x| x.key.as_str()),
                "down_key": cols[2].map(|x| x.key.as_str()),
                "current": cols.iter().flatten().any(|x| x.key == s.key),
            })
        }).collect::<Vec<_>>())
    }

    fn web_hold_companions(&self, doc: &Doc, target: usize, now: Option<&str>, s: &Setting) -> Vec<Value> {
        let Some(ch) = self.schema.camera.ui.as_ref().and_then(|u| u.custom_holds.as_ref()) else {
            return Vec::new();
        };
        let def_key = self.def_of(s).key.as_str();
        let Some(parent_row) = ch.rows.iter().find(|r| {
            !r.subs.is_empty()
                && r.cells.iter().any(|c| c.reg_key == def_key || c.val_key.as_deref() == Some(def_key))
        }) else {
            return Vec::new();
        };
        let show_expert = self.expert_tech_details();
        let in_menu = s.shown_in.as_deref().filter(|m| self.menu_named(m).is_some()).or(now);
        let mut out = Vec::new();
        let mut seen_keys = std::collections::HashSet::new();
        for sub in &parent_row.subs {
            let sub_label = sub.label.as_str();
            for sl in &sub.slots {
                let Some(idx) = self.index_of_key(&sl.key) else { continue };
                let x = &self.schema.settings[idx];
                if !kept_in(x, target) {
                    continue;
                }
                let is_array = !x.scalar && x.index.is_none();
                let edited = if is_array {
                    doc.edited.sections.get(target).and_then(|sec| sec.get(x.id)).is_some_and(|rec| {
                        (0..rec.count as usize).any(|i| {
                            doc.value(target, (x.id, Some(i as u16))) != doc.original_value(target, (x.id, Some(i as u16)))
                        })
                    })
                } else {
                    doc.value(target, x.slot()) != doc.original_value(target, x.slot())
                };
                if x.expert && !show_expert && !edited {
                    continue;
                }
                if !is_array && !show_expert && x.index.is_some_and(|idx| x.expert_indices.contains(&(idx as usize))) && !edited {
                    continue;
                }
                if !seen_keys.insert(x.key.clone()) {
                    continue;
                }
                let linked = self.web_linked_in(target, in_menu, &x.key).unwrap_or_else(|| vec![x.clone()]);
                let mut row = self.web_row_in(target, now, &linked);
                row["sub_label"] = json!(sub_label);
                out.push(row);
            }
        }
        out
    }
}

fn web_elem_bounds(elem_size: u16) -> Option<(i64, i64)> {
    match elem_size {
        1 => Some((i8::MIN as i64, u8::MAX as i64)),
        2 => Some((i16::MIN as i64, u16::MAX as i64)),
        4 => Some((i32::MIN as i64, u32::MAX as i64)),
        8 => Some((i32::MIN as i64, i32::MAX as i64)),
        _ => None,
    }
}

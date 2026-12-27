use super::*;

impl App {
    /// Navigation toolbar for Edit mode: persistent Back / Forward history buttons and clickable breadcrumbs.
    pub(super) fn edit_nav_bar_ui(&mut self, ui: &mut egui::Ui, tab: &str, group: Option<&str>) {
        if self.nav_back.is_empty() && self.nav_forward.is_empty() && group.is_none() {
            return;
        }
        let mut go_back = false;
        let mut go_forward = false;
        let mut jump_to_group = false;
        let mut jump_to_owner: Option<(String, String)> = None;
        let cur_sub = self.sub_view.clone();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if ui.add_enabled(!self.nav_back.is_empty(), egui::Button::new("◀").small())
                .on_hover_text("Back (Cmd+[ or Alt+Left)")
                .clicked()
            {
                go_back = true;
            }
            if ui.add_enabled(!self.nav_forward.is_empty(), egui::Button::new("▶").small())
                .on_hover_text("Forward (Cmd+] or Alt+Right)")
                .clicked()
            {
                go_forward = true;
            }
            if !tab.is_empty() {
                ui.add_space(4.0);
                if ui.selectable_label(false, RichText::new(tab).small().color(tab_ink(ui.visuals(), &self.schema.camera, tab)))
                    .on_hover_text("Jump to tab")
                    .clicked()
                {
                    jump_to_group = true;
                }
                if let Some(g) = group {
                    ui.label(RichText::new("›").small().color(tone::weak(ui.visuals())));
                    if cur_sub.is_some() {
                        if ui.selectable_label(false, RichText::new(g).small())
                            .on_hover_text(format!("Back to {g}"))
                            .clicked()
                        {
                            jump_to_group = true;
                        }
                    } else {
                        ui.label(RichText::new(g).small().strong());
                    }
                }
                match &cur_sub {
                    Some(GroupSubView::OptionPage { owner_key, owner_name, option, .. }) => {
                        ui.label(RichText::new("›").small().color(tone::weak(ui.visuals())));
                        if ui.selectable_label(false, RichText::new(owner_name).small())
                            .on_hover_text(format!("Back to {owner_name}"))
                            .clicked()
                        {
                            jump_to_owner = Some((owner_name.clone(), owner_key.clone()));
                        }
                        ui.label(RichText::new("›").small().color(tone::weak(ui.visuals())));
                        ui.label(RichText::new(option).small().strong());
                    }
                    Some(GroupSubView::FamilyTable { family_title, .. }) => {
                        ui.label(RichText::new("›").small().color(tone::weak(ui.visuals())));
                        ui.label(RichText::new(family_title).small().strong());
                    }
                    None => {}
                }
            }
        });
        if go_back {
            self.nav_go_back();
        } else if go_forward {
            self.nav_go_forward();
        } else if let Some((own_name, own_key)) = jump_to_owner {
            self.nav_record_before_change();
            self.sub_view = None;
            self.select(None, group.map(str::to_string), Some((&own_name, &own_key)));
            self.focus = Focus::Items;
        } else if jump_to_group {
            if self.sub_view.is_some() {
                self.nav_record_before_change();
                self.sub_view = None;
                self.focus = Focus::Items;
            } else {
                self.focus = Focus::Groups;
                if self.groups_rail_base_compact(ui.ctx()) {
                    self.nav_rail.kbd_expand_groups = true;
                }
            }
        }
    }

    /// Family-group side-by-side table view (e.g., dedicated Picture Profile / Creative Look group).
    pub(super) fn menu_family_group_ui(&mut self, ui: &mut egui::Ui, gname: &str, rows: &[Vec<Setting>], editable: bool, actions: &mut Vec<Action>) {
        let mut fold_every = None;
        let mut set_flat = None;
        let cur_tab = match &self.view {
            View::Tab(t) => t.clone(),
            _ => String::new(),
        };
        let items_focused = self.focus == Focus::Items;
        let outer_clip = ui.clip_rect();
        egui::CentralPanel::default().show_inside(ui, |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(outer_clip));
            Self::with_pane_focus(ui, items_focused, |ui| {
                self.focus_items_on_click(ui);
                self.edit_nav_bar_ui(ui, &cur_tab, Some(gname));
                let mut drew_switch = false;
                let rail_collapsed = !cur_tab.is_empty() && (self.tabs_rail_collapsed(ui.ctx()) || self.groups_rail_collapsed(ui.ctx()));
                ui.horizontal(|ui| {
                    if rail_collapsed {
                        ui.label(RichText::new(&cur_tab).strong().color(tab_ink(ui.visuals(), &self.schema.camera, &cur_tab)));
                        ui.label(RichText::new("›").color(tone::weak(ui.visuals())));
                    }
                    ui.label(RichText::new(gname).strong());
                    let ctx = ui.ctx().clone();
                    let keys = |s: &egui::KeyboardShortcut| format_shortcut(&ctx, s);
                    if ui.small_button("Collapse all").on_hover_text(format!("Fold the table ({})", keys(&KEY_COLLAPSE_ALL))).clicked() { fold_every = Some(true); }
                    if ui.small_button("Expand all").on_hover_text(format!("Open the table ({})", keys(&KEY_EXPAND_ALL))).clicked() { fold_every = Some(false); }
                    drew_switch = self.layout_switch_in_header(ui, &mut set_flat);
                });
                if !drew_switch {
                    ui.horizontal_wrapped(|ui| self.layout_switch_ltr(ui, &mut set_flat));
                }
                ui.separator();
                if let Some(collapse) = fold_every.take() {
                    self.fold_all(collapse);
                }
                egui::ScrollArea::both().id_salt("family_scroll").auto_shrink([false, false]).show(ui, |ui| {
                    self.pp_table(ui, gname, &rows[0], editable, actions);
                });
            });
        });
        if let Some(flat) = set_flat {
            self.set_flat_list(flat);
        }
    }

    /// Drilled-in FamilyTable sub-view opened from a group header or inline detail panel.
    pub(super) fn menu_drilled_family_ui(
        &mut self,
        ui: &mut egui::Ui,
        ctx: DrilledFamilyCtx<'_>,
        actions: &mut Vec<Action>,
    ) {
        let DrilledFamilyCtx { tab, gname, group_fams, active_fam_table, editable } = ctx;
        let fam_idx = group_fams.iter().position(|(t, _)| t == active_fam_table).unwrap_or(0);
        let (active_title, active_settings) = &group_fams[fam_idx];
        let mut fold_every = None;
        let mut set_flat = None;
        let mut next_sub: Option<Option<GroupSubView>> = None;
        let items_focused = self.focus == Focus::Items;
        let outer_clip = ui.clip_rect();
        egui::CentralPanel::default().show_inside(ui, |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(outer_clip));
            Self::with_pane_focus(ui, items_focused, |ui| {
                self.focus_items_on_click(ui);
                self.edit_nav_bar_ui(ui, tab, Some(gname));
                let mut drew_switch = false;
                ui.horizontal(|ui| {
                    ui.label(RichText::new(active_title).strong());
                    drew_switch = self.layout_switch_in_header(ui, &mut set_flat);
                });
                if !drew_switch {
                    ui.horizontal_wrapped(|ui| self.layout_switch_ltr(ui, &mut set_flat));
                }
                ui.horizontal_wrapped(|ui| {
                    if group_fams.len() > 1 {
                        for (title, _) in group_fams {
                            let on = title == active_title;
                            if ui.selectable_label(on, title).clicked() && !on {
                                next_sub = Some(Some(GroupSubView::FamilyTable {
                                    tab: tab.to_string(),
                                    group: gname.to_string(),
                                    family_title: title.clone(),
                                }));
                            }
                        }
                    }
                    let ctx = ui.ctx().clone();
                    let keys = |s: &egui::KeyboardShortcut| format_shortcut(&ctx, s);
                    if ui.small_button("Collapse all").on_hover_text(format!("Fold the table ({})", keys(&KEY_COLLAPSE_ALL))).clicked() { fold_every = Some(true); }
                    if ui.small_button("Expand all").on_hover_text(format!("Open the table ({})", keys(&KEY_EXPAND_ALL))).clicked() { fold_every = Some(false); }
                });
                ui.separator();
                if let Some(collapse) = fold_every.take() {
                    self.fold_all(collapse);
                }
                egui::ScrollArea::both().id_salt(("group_family_scroll", tab, gname, active_title)).auto_shrink([false, false]).show(ui, |ui| {
                    self.pp_table(ui, active_title, active_settings, editable, actions);
                });
            });
        });
        if let Some(sv) = next_sub {
            self.nav_record_before_change();
            self.sub_view = sv;
        }
        if let Some(flat) = set_flat {
            self.set_flat_list(flat);
        }
    }

    /// Keep selection valid within `active_rows`/`lines`, promoting sub-choices to owner and unfolding ancestors.
    pub(crate) fn menu_sync_selection(&mut self, active_rows: &[Vec<Setting>], lines: &[Line], tab: &str, gname: &str, in_option_page: bool) {
        let fold_key = |path: &[String]| Self::fold_key(tab, gname, path);
        if !in_option_page {
            if let Some(i) = Self::pick_row(active_rows, self.item.as_ref(), self.item_key.as_ref()).filter(|i| !menu_rows::order(lines).contains(i)) {
                if let Some(o) = menu_rows::beside_owner(active_rows.iter().map(|r| &r[0]), &active_rows[i][0]) {
                    self.select(None, self.group.clone(), Some((&o.name, &o.key)));
                    self.sub_focus = Some(active_rows[i][0].key.clone());
                    self.sub_scroll.set(true);
                }
            }
        }
        match Self::pick_row(active_rows, self.item.as_ref(), self.item_key.as_ref()) {
            None => {
                let hidden = menu_rows::hidden(lines, active_rows, |p| self.folded.contains(&fold_key(p)));
                let head_shown = self.item_head.as_ref().is_some_and(|p| lines.iter().zip(&hidden).any(|(l, h)| !h && matches!(l, Line::Heading { path, at, .. } if menu_rows::fold_id(path, at) == *p)));
                let norec_shown = self.item_no_record.as_ref().is_some_and(|(nl, nd, na)| {
                    lines.iter().zip(&hidden).any(|(l, h)| !*h && matches!(l, Line::NoRecord { label, depth, at } if label == nl && depth == nd && at == na))
                });
                let iq_rm_shown = !in_option_page
                    && self.camera_layout()
                    && lines.iter().any(|l| matches!(l, Line::Heading { label, depth: 0, .. } if label == "Image Quality Settings"))
                    && self.cached_rec_media_iq().is_some_and(|rm| self.item_key.as_deref() == Some(rm.key.as_str()));
                if iq_rm_shown {
                    let mut unfolded = false;
                    for l in lines {
                        if let Line::Heading { label, path, at, depth: 0, .. } = l {
                            if label == "Image Quality Settings" {
                                unfolded |= self.folded.remove(&fold_key(&menu_rows::fold_id(path, at)));
                            }
                        }
                    }
                    if unfolded {
                        self.remember_folds();
                    }
                } else if !head_shown && !norec_shown && self.item_strip.is_none() {
                    self.item_no_record = None;
                    let first_line = lines.iter().zip(&hidden).find(|(l, h)| {
                        !*h && match l {
                            Line::Heading { .. } | Line::Row { .. } | Line::Screen { .. } => true,
                            Line::NoRecord { label, .. } => !self.is_memory_register_label(label),
                            _ => false,
                        }
                    });
                    match first_line {
                        Some((Line::Heading { path, at, .. }, _)) => {
                            self.select(None, self.group.clone(), None);
                            self.item_head = Some(menu_rows::fold_id(path, at));
                        }
                        Some((Line::Row { index, .. } | Line::Screen { index, .. }, _)) => {
                            let s = &active_rows[*index][0];
                            self.select(None, self.group.clone(), Some((s.name.as_str(), s.key.as_str())));
                        }
                        Some((Line::NoRecord { label, depth, at }, _)) => {
                            self.select(None, self.group.clone(), None);
                            self.item_no_record = Some((label.clone(), *depth, *at));
                        }
                        _ => self.select(None, self.group.clone(), None),
                    }
                }
            }
            Some(i) => {
                let hidden = menu_rows::hidden(lines, active_rows, |p| self.folded.contains(&fold_key(p)));
                let mut unfolded = false;
                let direct_matches: Vec<usize> = lines.iter().enumerate()
                    .filter_map(|(at, l)| matches!(l, Line::Row { index, .. } | Line::Screen { index, .. } if *index == i).then_some(at))
                    .collect();
                if !direct_matches.is_empty() {
                    // Only unfold collapsed ancestors if EVERY occurrence of this setting (e.g. `also_rows` copies)
                    // is currently hidden; clicking a visible copy must never force-open another collapsed branch.
                    if !direct_matches.iter().any(|&at| !hidden[at]) {
                        let primary_row = &active_rows[i][0].row;
                        let target_at = direct_matches.iter().copied()
                            .find(|&at| {
                                let above = menu_rows::headings_above(lines, active_rows, at);
                                primary_row.len() >= above.len() && above.iter().zip(primary_row.iter()).all(|(a, b)| a.first().map(String::as_str) == Some(b.as_str()) || a.last().map(String::as_str) == Some(b.as_str()))
                            })
                            .unwrap_or(direct_matches[0]);
                        for p in menu_rows::headings_above(lines, active_rows, target_at) {
                            unfolded |= self.folded.remove(&fold_key(&p));
                        }
                    }
                } else if let Some(at) = lines.iter().position(|l| {
                    matches!(l, Line::Screen { index, .. } if menu_rows::screen_panes(&active_rows[*index][0], active_rows).iter().any(|p| p.rows.contains(&i)))
                }) {
                    for p in menu_rows::headings_above(lines, active_rows, at) {
                        unfolded |= self.folded.remove(&fold_key(&p));
                    }
                    if let Line::Screen { index, .. } = &lines[at] {
                        unfolded |= self.folded.insert(fold_key(&Self::screen_id(&active_rows[*index][0])));
                    }
                } else if let Some(at) = lines.iter().position(|l| matches!(l, Line::Screen { index, .. } if menu_rows::also_kept(&active_rows[*index][0], active_rows).contains(&i))) {
                    for p in menu_rows::headings_above(lines, active_rows, at) {
                        unfolded |= self.folded.remove(&fold_key(&p));
                    }
                    if let Line::Screen { index, .. } = &lines[at] {
                        unfolded |= self.folded.insert(fold_key(&Self::screen_id(&active_rows[*index][0])));
                        unfolded |= self.folded.insert(fold_key(&Self::also_id(&active_rows[*index][0])));
                    }
                }
                if unfolded {
                    self.remember_folds();
                }
            }
        }
    }

    /// Step Up/Down through focusable `items` when `Focus::Items` is active; returns whether selection moved.
    pub(super) fn line_depth(l: &Line) -> usize {
        l.depth()
    }

    pub(super) fn items_extra_stops(&self, lines: &[Line], extra_lines: &[usize], tab: &str, gname: &str, stops: &mut Vec<ItemsNavStop>) {
        let mut hidden_under: Option<usize> = None;
        for &li in extra_lines {
            let row_depth = Self::line_depth(&lines[li]);
            if hidden_under.is_some_and(|d| row_depth > d) {
                continue;
            }
            hidden_under = None;
            match &lines[li] {
                Line::Heading { depth, path, at, .. } => {
                    let id = menu_rows::fold_id(path, at);
                    if self.folded.contains(&Self::fold_key(tab, gname, &id)) {
                        hidden_under = Some(*depth);
                    }
                    stops.push(ItemsNavStop::Heading(id));
                }
                Line::Row { index, .. } | Line::Screen { index, .. } => {
                    stops.push(ItemsNavStop::Row { row_idx: *index, line_idx: Some(li) });
                }
                Line::NoRecord { label, depth, at } if !self.is_memory_register_label(label) => {
                    stops.push(ItemsNavStop::NoRecord { label: label.clone(), depth: *depth, at: *at });
                }
                _ => {}
            }
        }
    }

    pub(super) fn items_enter_detail(&mut self, stops: &[ItemsNavStop], from_pos: usize, active_rows: &[Vec<Setting>]) {
        let cur = Self::pick_row(active_rows, self.item.as_ref(), self.item_key.as_ref());
        let cur_ext = cur.is_none()
            && self.item_key.as_deref().is_some_and(|k| {
                stops.iter().any(|st| matches!(st, ItemsNavStop::ExternalSetting { key, .. } if key == k))
            });
        let cur_visible = cur_ext || cur.is_some_and(|c| {
            stops.iter().any(|st| match st {
                ItemsNavStop::Row { row_idx: i, .. } => *i == c,
                ItemsNavStop::FnTile { slots } | ItemsNavStop::CrossRow { row_indices: slots } => slots.contains(&Some(c)),
                _ => false,
            })
        });
        if !cur_visible {
            let first_row = |st: &ItemsNavStop| -> Option<(Option<usize>, usize, Option<usize>)> {
                match st {
                    ItemsNavStop::Row { row_idx: i, line_idx } => Some((None, *i, *line_idx)),
                    ItemsNavStop::FnTile { slots } | ItemsNavStop::CrossRow { row_indices: slots } => {
                        slots.iter().enumerate().find_map(|(c, o)| o.map(|ri| (Some(c), ri, None)))
                    }
                    _ => None,
                }
            };
            if let Some((col_opt, ri, line_idx)) = stops[from_pos..].iter().find_map(first_row).or_else(|| stops.iter().find_map(first_row)) {
                if let Some(c) = col_opt {
                    self.cross_col = c;
                }
                self.select(None, self.group.clone(), Some((&active_rows[ri][0].name, &active_rows[ri][0].key)));
                self.item_line = line_idx;
            }
        }
        if self.item.is_some() {
            self.focus = Focus::Detail;
            self.item_strip = None;
            self.item_head = None;
            self.detail_nav.detail_cursor.set(None);
            self.detail_nav.detail_sub_cursor.set(None);
            self.detail_nav.detail_scroll_cursor.set(true);
            self.detail_nav.detail_pane_sub.set(false);
        }
    }

    pub(super) fn menu_step_items_nav(&mut self, ui: &egui::Ui, ctx: ItemsNavCtx<'_>) -> bool {
        let ItemsNavCtx {
            tab,
            gname,
            clean_mode,
            only_changed,
            cross_mat,
            cross_id,
            cross_active,
            active_rows,
            def_names,
            rec_media_iq,
            lines,
            items,
        } = ctx;
        if self.focus != Focus::Items || typing(ui.ctx()) || ui.input(|i| i.modifiers.alt || i.modifiers.command || i.modifiers.ctrl) {
            if self.focus != Focus::Items {
                self.items_has_grid_row.set(false);
            }
            return false;
        }
        let horiz = std::mem::take(&mut self.items_horiz_step);
        let activate = std::mem::take(&mut self.items_activate);
        let (up, down) = ui.input(|i| (i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown)));
        if (!clean_mode || only_changed) && horiz == 0 && !activate && !up && !down {
            self.items_has_grid_row.set(false);
            return false;
        }
        let cur = Self::pick_row(active_rows, self.item.as_ref(), self.item_key.as_ref());

        struct FnMeta {
            fold_id: Vec<String>,
            tab_state_id: egui::Id,
            count: usize,
            active_idx: usize,
        }
        struct KeyMeta {
            fold_id: Vec<String>,
            surf_id: egui::Id,
            populated: Vec<crate::pages::customize::Surface>,
            active_idx: usize,
        }

        let mut stops: Vec<ItemsNavStop> = Vec::new();
        let mut fn_metas: Vec<FnMeta> = Vec::new();
        let mut key_metas: Vec<KeyMeta> = Vec::new();
        let mut cross_populated: Vec<crate::pages::customize::Surface> = Vec::new();
        let cross_surf_id = egui::Id::new(("ck_cross_surf", tab, gname));
        let cross_diff_id = egui::Id::new(("ck_cross_diff", tab, gname));
        let mut cross_filter_count = 1usize;
        let mut cross_filter_active = 0usize;

        if cross_mat.is_some() {
            stops.push(ItemsNavStop::CrossView(2));
        }

        if let (true, Some(mat)) = (*cross_active, cross_mat) {
            cross_populated = crate::pages::customize::Surface::ALL
                .iter()
                .copied()
                .filter(|&sf| mat.rows.iter().any(|r| r.surface == sf))
                .collect();
            cross_filter_count = if cross_populated.len() >= 2 { 1 + cross_populated.len() + 1 } else { 1 };
            let mut active_surf = ui.ctx().data(|d| d.get_temp::<Option<crate::pages::customize::Surface>>(cross_surf_id)).unwrap_or(None);
            if let Some(sf) = active_surf {
                if !cross_populated.contains(&sf) {
                    active_surf = None;
                }
            }
            let diff_only = ui.ctx().data(|d| d.get_temp::<bool>(cross_diff_id)).unwrap_or(false);
            cross_filter_active = if cross_populated.len() >= 2 {
                active_surf.and_then(|sf| cross_populated.iter().position(|&p| p == sf)).map_or(0, |i| i + 1)
            } else {
                0
            };
            stops.push(ItemsNavStop::CrossFilter(cross_filter_count));
            for r in &mat.rows {
                if active_surf.is_none_or(|sf| r.surface == sf)
                    && (!diff_only || r.differs)
                    && r.cells.iter().any(|c| c.is_some())
                {
                    stops.push(ItemsNavStop::CrossRow { row_indices: r.cells.clone() });
                }
            }
        } else {
            let mut pos = 0usize;
            while pos < items.len() {
                if clean_mode && !only_changed {
                    if let Item::Line(li) = &items[pos] {
                        if let Line::Heading { path, at, .. } = &lines[*li] {
                            let fold_id = menu_rows::fold_id(path, at);
                            let closed = self.folded.contains(&Self::fold_key(tab, gname, &fold_id));
                            if let Some((end_li, grid)) = crate::pages::customize::fn_menu_grid(lines, active_rows, *li) {
                                let closed = self.fn_menu_grid_is_closed(tab, gname, &fold_id, &grid);
                                stops.push(ItemsNavStop::Heading(fold_id.clone()));
                                if !closed && !grid.groups.is_empty() {
                                    let tab_state_id = egui::Id::new(("fn_grid_tab", tab, gname, &fold_id));
                                    let mut active_idx = ui.ctx().data(|d| d.get_temp::<usize>(tab_state_id)).unwrap_or(0);
                                    if active_idx >= grid.groups.len() {
                                        active_idx = 0;
                                    }
                                    if self.item_strip.is_none() {
                                        if let Some(cur_row) = cur {
                                            if let Some(gpos) = grid.groups.iter().position(|g| g.upper.contains(&Some(cur_row)) || g.lower.contains(&Some(cur_row))) {
                                                active_idx = gpos;
                                            }
                                        }
                                    }
                                    if grid.groups.len() >= 2 {
                                        stops.push(ItemsNavStop::FnMode { fold_id: fold_id.clone(), count: grid.groups.len() });
                                    }
                                    fn_metas.push(FnMeta { fold_id: fold_id.clone(), tab_state_id, count: grid.groups.len(), active_idx });
                                    let grp = &grid.groups[active_idx];
                                    let cols = ui.ctx().data(|d| d.get_temp::<usize>(egui::Id::new(("fn_grid_cols", tab, gname, &fold_id)))).unwrap_or(6).max(1);
                                    for chunk in grp.upper.chunks(cols) {
                                        if chunk.iter().any(|s| s.is_some()) {
                                            stops.push(ItemsNavStop::FnTile { slots: chunk.to_vec() });
                                        }
                                    }
                                    for chunk in grp.lower.chunks(cols) {
                                        if chunk.iter().any(|s| s.is_some()) {
                                            stops.push(ItemsNavStop::FnTile { slots: chunk.to_vec() });
                                        }
                                    }
                                    self.items_extra_stops(lines, &grid.extra_lines, tab, gname, &mut stops);
                                }
                                pos += 1;
                                while let Some(Item::Line(next_li)) = items.get(pos) {
                                    if *next_li < end_li { pos += 1; } else { break; }
                                }
                                continue;
                            } else if let Some((end_li, grid)) = crate::pages::customize::my_dial_grid(lines, active_rows, *li) {
                                stops.push(ItemsNavStop::Heading(fold_id.clone()));
                                if !closed {
                                    for mr in &grid.rows {
                                        for ri in mr.slots.into_iter().flatten() {
                                            stops.push(ItemsNavStop::Row { row_idx: ri, line_idx: None });
                                        }
                                    }
                                    self.items_extra_stops(lines, &grid.extra_lines, tab, gname, &mut stops);
                                }
                                pos += 1;
                                while let Some(Item::Line(next_li)) = items.get(pos) {
                                    if *next_li < end_li { pos += 1; } else { break; }
                                }
                                continue;
                            } else if let Some((end_li, panel)) = crate::pages::customize::dial_wheel_panel(lines, active_rows, *li) {
                                stops.push(ItemsNavStop::Heading(fold_id.clone()));
                                if !closed {
                                    if let Some(sep_ri) = panel.separate_toggle {
                                        stops.push(ItemsNavStop::Row { row_idx: sep_ri, line_idx: None });
                                    }
                                    for dr in &panel.rows {
                                        if let Some(ri) = dr.m_row_index {
                                            stops.push(ItemsNavStop::Row { row_idx: ri, line_idx: None });
                                        }
                                        if let Some(ri) = dr.other_row_index {
                                            stops.push(ItemsNavStop::Row { row_idx: ri, line_idx: None });
                                        }
                                    }
                                    self.items_extra_stops(lines, &panel.extra_lines, tab, gname, &mut stops);
                                }
                                pos += 1;
                                while let Some(Item::Line(next_li)) = items.get(pos) {
                                    if *next_li < end_li { pos += 1; } else { break; }
                                }
                                continue;
                            } else if let Some((end_li, primary_idx)) = preset_focus_zoom_block(lines, active_rows, *li) {
                                stops.push(ItemsNavStop::Heading(fold_id.clone()));
                                if !closed {
                                    stops.push(ItemsNavStop::Row { row_idx: primary_idx, line_idx: None });
                                }
                                pos += 1;
                                while let Some(Item::Line(next_li)) = items.get(pos) {
                                    if *next_li < end_li { pos += 1; } else { break; }
                                }
                                continue;
                            } else if let Some((end_li, fal)) = focus_area_limit_block(lines, active_rows, *li) {
                                stops.push(ItemsNavStop::Heading(fold_id.clone()));
                                if !closed {
                                    for it in &fal.items {
                                        stops.push(ItemsNavStop::Row { row_idx: it.row_idx, line_idx: None });
                                    }
                                    self.items_extra_stops(lines, &fal.extra_lines, tab, gname, &mut stops);
                                }
                                pos += 1;
                                while let Some(Item::Line(next_li)) = items.get(pos) {
                                    if *next_li < end_li { pos += 1; } else { break; }
                                }
                                continue;
                            } else if let Some((end_li, iq)) = crate::pages::image_quality::image_quality_block(lines, active_rows, def_names, rec_media_iq.clone(), *li) {
                                stops.push(ItemsNavStop::Heading(fold_id.clone()));
                                if !closed {
                                    if let Some(ref rm) = iq.rec_media {
                                        stops.push(ItemsNavStop::ExternalSetting { name: rm.name.clone(), key: rm.key.clone() });
                                    }
                                    let all_id = egui::Id::new(("iq_show_all", tab, gname, &fold_id, self.target));
                                    let show_all = ui.ctx().data(|d| d.get_temp::<bool>(all_id)).unwrap_or(false);
                                    let (is_sort, _, vis_rows) = self.image_quality_visible_rows(&iq, active_rows, show_all);
                                    for r in vis_rows {
                                        let cand = if show_all {
                                            [r.std_idx, r.s1_idx, r.s2_idx]
                                        } else if is_sort {
                                            [r.s1_idx, r.s2_idx, None]
                                        } else {
                                            [r.std_idx, None, None]
                                        };
                                        if let Some(ri) = cand.into_iter().flatten().next() {
                                            stops.push(ItemsNavStop::Row { row_idx: ri, line_idx: None });
                                        }
                                    }
                                    self.items_extra_stops(lines, &iq.extra_lines, tab, gname, &mut stops);
                                }
                                pos += 1;
                                while let Some(Item::Line(next_li)) = items.get(pos) {
                                    if *next_li < end_li { pos += 1; } else { break; }
                                }
                                continue;
                            } else if let Some((end_li, cb)) = crate::pages::image_quality::codec_settings_block(lines, active_rows, def_names, *li) {
                                stops.push(ItemsNavStop::Heading(fold_id.clone()));
                                if !closed {
                                    let all_id = egui::Id::new(("codec_show_all", tab, gname, &fold_id, self.target));
                                    let show_all = ui.ctx().data(|d| d.get_temp::<bool>(all_id)).unwrap_or(false);
                                    let (_, _, _, visible) = cb.resolve_visible_indices(self, active_rows, show_all);
                                    for ri in visible {
                                        stops.push(ItemsNavStop::Row { row_idx: ri, line_idx: None });
                                    }
                                    self.items_extra_stops(lines, &cb.extra_lines, tab, gname, &mut stops);
                                }
                                pos += 1;
                                while let Some(Item::Line(next_li)) = items.get(pos) {
                                    if *next_li < end_li { pos += 1; } else { break; }
                                }
                                continue;
                            } else if let Some((end_li, panel)) = crate::pages::customize::custom_key_panel(lines, active_rows, *li) {
                                stops.push(ItemsNavStop::Heading(fold_id.clone()));
                                if !closed {
                                    let surf_id = egui::Id::new(("ck_surface", tab, gname, &fold_id));
                                    let active_surf = ui.ctx().data(|d| d.get_temp::<Option<crate::pages::customize::Surface>>(surf_id)).unwrap_or(None);
                                    let populated: Vec<crate::pages::customize::Surface> = crate::pages::customize::Surface::ALL
                                        .iter()
                                        .copied()
                                        .filter(|&sf| panel.controls.iter().any(|c| c.surface == sf))
                                        .collect();
                                    if populated.len() >= 2 {
                                        let active_idx = active_surf.and_then(|sf| populated.iter().position(|&p| p == sf)).map_or(0, |i| i + 1);
                                        stops.push(ItemsNavStop::CustomKeySurface { fold_id: fold_id.clone(), count: 1 + populated.len() });
                                        key_metas.push(KeyMeta { fold_id: fold_id.clone(), surf_id, populated, active_idx });
                                    }
                                    for ctrl in panel.controls.iter().filter(|c| active_surf.is_none_or(|sf| c.surface == sf)) {
                                        stops.push(ItemsNavStop::Row { row_idx: ctrl.row_index, line_idx: None });
                                    }
                                    self.items_extra_stops(lines, &panel.extra_lines, tab, gname, &mut stops);
                                }
                                pos += 1;
                                while let Some(Item::Line(next_li)) = items.get(pos) {
                                    if *next_li < end_li { pos += 1; } else { break; }
                                }
                                continue;
                            } else if let Some((end_li, tcub)) = crate::pages::camera_panels::time_code_user_bit_block(lines, active_rows, *li) {
                                stops.push(ItemsNavStop::Heading(fold_id.clone()));
                                if !closed {
                                    for &ri in &tcub.slots {
                                        stops.push(ItemsNavStop::Row { row_idx: ri, line_idx: None });
                                    }
                                    self.items_extra_stops(lines, &tcub.extra_lines, tab, gname, &mut stops);
                                }
                                pos += 1;
                                while let Some(Item::Line(next_li)) = items.get(pos) {
                                    if *next_li < end_li { pos += 1; } else { break; }
                                }
                                continue;
                            } else if let Some((end_li, iv)) = crate::pages::camera_panels::interval_bulb_block(lines, active_rows, *li) {
                                stops.push(ItemsNavStop::Heading(fold_id.clone()));
                                if !closed {
                                    for &(ri, _) in &iv.rows {
                                        stops.push(ItemsNavStop::Row { row_idx: ri, line_idx: None });
                                    }
                                    self.items_extra_stops(lines, &iv.extra_lines, tab, gname, &mut stops);
                                }
                                pos += 1;
                                while let Some(Item::Line(next_li)) = items.get(pos) {
                                    if *next_li < end_li { pos += 1; } else { break; }
                                }
                                continue;
                            } else if let Some((end_li, rf)) = crate::pages::camera_panels::reg_flash_block(lines, active_rows, *li) {
                                stops.push(ItemsNavStop::Heading(fold_id.clone()));
                                if !closed {
                                    for ri in [rf.ss_toggle, rf.ss_min, rf.ss_max, rf.iso_toggle, rf.flash_iso, rf.iso_min, rf.iso_max].into_iter().flatten() {
                                        stops.push(ItemsNavStop::Row { row_idx: ri, line_idx: None });
                                    }
                                    for &ri in &rf.extra_rows {
                                        stops.push(ItemsNavStop::Row { row_idx: ri, line_idx: None });
                                    }
                                }
                                pos += 1;
                                while let Some(Item::Line(next_li)) = items.get(pos) {
                                    if *next_li < end_li { pos += 1; } else { break; }
                                }
                                continue;
                            } else if let Some((end_li, zb)) = crate::pages::camera_panels::zebra_custom_block(lines, active_rows, *li) {
                                stops.push(ItemsNavStop::Heading(fold_id.clone()));
                                if !closed {
                                    for ri in zb.visible_rows(self, active_rows) {
                                        stops.push(ItemsNavStop::Row { row_idx: ri, line_idx: None });
                                    }
                                }
                                pos += 1;
                                while let Some(Item::Line(next_li)) = items.get(pos) {
                                    if *next_li < end_li { pos += 1; } else { break; }
                                }
                                continue;
                            } else if let Some((end_li, cf)) = crate::pages::checklists::copy_form_block(lines, active_rows, *li) {
                                stops.push(ItemsNavStop::Heading(fold_id.clone()));
                                if !closed {
                                    for ri in cf.visible_rows() {
                                        stops.push(ItemsNavStop::Row { row_idx: ri, line_idx: None });
                                    }
                                }
                                pos += 1;
                                while let Some(Item::Line(next_li)) = items.get(pos) {
                                    if *next_li < end_li { pos += 1; } else { break; }
                                }
                                continue;
                            } else if let Some((end_li, br)) = crate::pages::camera_panels::brightness_block(lines, active_rows, *li) {
                                stops.push(ItemsNavStop::Heading(fold_id.clone()));
                                if !closed {
                                    for ri in br.visible_rows(self, active_rows) {
                                        stops.push(ItemsNavStop::Row { row_idx: ri, line_idx: None });
                                    }
                                }
                                pos += 1;
                                while let Some(Item::Line(next_li)) = items.get(pos) {
                                    if *next_li < end_li { pos += 1; } else { break; }
                                }
                                continue;
                            } else if let Some((end_li, fp)) = crate::pages::camera_panels::file_preview_block(lines, active_rows, *li) {
                                stops.push(ItemsNavStop::Heading(fold_id.clone()));
                                if !closed {
                                    for it in &fp.items {
                                        match it {
                                            crate::pages::camera_panels::FilePreviewItem::Row(ri) => stops.push(ItemsNavStop::Row { row_idx: *ri, line_idx: None }),
                                            crate::pages::camera_panels::FilePreviewItem::NoRecord { label, depth, at } => {
                                                stops.push(ItemsNavStop::NoRecord { label: label.clone(), depth: *depth, at: *at });
                                            }
                                        }
                                    }
                                }
                                pos += 1;
                                while let Some(Item::Line(next_li)) = items.get(pos) {
                                    if *next_li < end_li { pos += 1; } else { break; }
                                }
                                continue;
                            }
                        } else if let Line::Row { index, depth: 0 } = &lines[*li] {
                            if let Some((end_li, iq)) = crate::pages::image_quality::single_slot_image_quality_block(lines, active_rows, def_names, *li) {
                                let path = vec!["Image Quality Settings".to_string()];
                                let at = active_rows[*index][0].row_at.clone();
                                let fold_id = menu_rows::fold_id(&path, &at);
                                let closed = self.folded.contains(&Self::fold_key(tab, gname, &fold_id));
                                stops.push(ItemsNavStop::Heading(fold_id.clone()));
                                if !closed {
                                    let all_id = egui::Id::new(("iq_show_all", tab, gname, &fold_id, self.target));
                                    let show_all = ui.ctx().data(|d| d.get_temp::<bool>(all_id)).unwrap_or(false);
                                    let (_, _, vis_rows) = self.image_quality_visible_rows(&iq, active_rows, show_all);
                                    for r in vis_rows {
                                        if let Some(ri) = r.std_idx {
                                            stops.push(ItemsNavStop::Row { row_idx: ri, line_idx: None });
                                        }
                                    }
                                }
                                pos += 1;
                                while let Some(Item::Line(next_li)) = items.get(pos) {
                                    if *next_li < end_li { pos += 1; } else { break; }
                                }
                                continue;
                            }
                        }
                    }
                }
                match &items[pos] {
                    Item::Line(li) => match &lines[*li] {
                        Line::Heading { path, at, .. } => stops.push(ItemsNavStop::Heading(menu_rows::fold_id(path, at))),
                        Line::Row { index, .. } | Line::Screen { index, .. } => stops.push(ItemsNavStop::Row { row_idx: *index, line_idx: Some(*li) }),
                        Line::NoRecord { label, depth, at } if !self.is_memory_register_label(label) => {
                            stops.push(ItemsNavStop::NoRecord { label: label.clone(), depth: *depth, at: *at });
                        }
                        _ => {}
                    },
                    Item::Member(i, _) => stops.push(ItemsNavStop::Row { row_idx: *i, line_idx: None }),
                    _ => {}
                }
                pos += 1;
            }
        }

        let find_cur_stop = |c: usize, want_line: Option<usize>| -> Option<usize> {
            if let Some(wl) = want_line {
                if let Some(p) = stops.iter().position(|st| matches!(st, ItemsNavStop::Row { row_idx, line_idx: Some(li) } if *row_idx == c && *li == wl)) {
                    return Some(p);
                }
            }
            stops.iter().position(|st| match st {
                ItemsNavStop::Row { row_idx: i, .. } => *i == c,
                ItemsNavStop::FnTile { slots } | ItemsNavStop::CrossRow { row_indices: slots } => slots.contains(&Some(c)),
                _ => false,
            })
        };

        let mut at_pos = if let Some(ref strip) = self.item_strip {
            let found = stops.iter().position(|st| match (strip, st) {
                (crate::window::ItemStrip::CrossView { .. }, ItemsNavStop::CrossView(_)) => true,
                (crate::window::ItemStrip::CrossFilter { .. }, ItemsNavStop::CrossFilter(_)) => true,
                (crate::window::ItemStrip::FnMode { fold_id: f1, .. }, ItemsNavStop::FnMode { fold_id: f2, .. }) => f1 == f2,
                (crate::window::ItemStrip::CustomKeySurface { fold_id: f1, .. }, ItemsNavStop::CustomKeySurface { fold_id: f2, .. }) => f1 == f2,
                _ => false,
            });
            if found.is_none() {
                self.item_strip = None;
            }
            found
        } else if let Some(ref head) = self.item_head {
            stops.iter().position(|st| matches!(st, ItemsNavStop::Heading(id) if id == head))
        } else if let Some((ref nl, nd, na)) = self.item_no_record {
            stops.iter().position(|st| matches!(st, ItemsNavStop::NoRecord { label, depth, at } if label == nl && *depth == nd && *at == na))
        } else if let Some(ext_pos) = cur.is_none().then_some(self.item_key.as_deref()).flatten().and_then(|k| {
            stops.iter().position(|st| matches!(st, ItemsNavStop::ExternalSetting { key, .. } if key == k))
        }) {
            Some(ext_pos)
        } else {
            cur.and_then(|c| find_cur_stop(c, self.item_line))
        };
        if at_pos.is_none() && self.item_strip.is_none() && self.item_head.is_none() {
            at_pos = cur.and_then(|c| find_cur_stop(c, self.item_line));
        }

        let finish_grid = |app: &App, stops: &[ItemsNavStop], active_rows: &[Vec<Setting>]| {
            let final_cur = Self::pick_row(active_rows, app.item.as_ref(), app.item_key.as_ref());
            let on_grid = app.focus == Focus::Items
                && app.item_strip.is_none()
                && app.item_head.is_none()
                && stops.iter().any(|st| match st {
                    ItemsNavStop::FnTile { slots } | ItemsNavStop::CrossRow { row_indices: slots } => {
                        final_cur.is_some_and(|c| slots.contains(&Some(c)))
                    }
                    _ => false,
                });
            app.items_has_grid_row.set(on_grid);
        };

        if let Some(strip) = self.item_strip.clone() {
            let pos = at_pos.unwrap_or(0);
            if horiz != 0 {
                match &strip {
                    crate::window::ItemStrip::CrossView { idx } => {
                        let next = *idx as i32 + horiz;
                        if next < 0 {
                            self.focus = Focus::Groups;
                            self.item_strip = None;
                        } else if next >= 2 {
                            self.items_enter_detail(&stops, pos, active_rows);
                        } else {
                            let ni = next as usize;
                            self.item_strip = Some(crate::window::ItemStrip::CrossView { idx: ni });
                            *cross_active = ni == 1;
                            ui.ctx().data_mut(|d| d.insert_temp(cross_id, *cross_active));
                        }
                        finish_grid(self, &stops, active_rows);
                        return true;
                    }
                    crate::window::ItemStrip::CrossFilter { idx } => {
                        let next = *idx as i32 + horiz;
                        if next < 0 {
                            self.focus = Focus::Groups;
                            self.item_strip = None;
                        } else if next >= cross_filter_count as i32 {
                            self.items_enter_detail(&stops, pos, active_rows);
                        } else {
                            let ni = next as usize;
                            self.item_strip = Some(crate::window::ItemStrip::CrossFilter { idx: ni });
                            if cross_populated.len() >= 2 && ni <= cross_populated.len() {
                                let sf = if ni == 0 { None } else { Some(cross_populated[ni - 1]) };
                                ui.ctx().data_mut(|d| d.insert_temp(cross_surf_id, sf));
                            }
                        }
                        finish_grid(self, &stops, active_rows);
                        return true;
                    }
                    crate::window::ItemStrip::FnMode { fold_id, idx } => {
                        if let Some(meta) = fn_metas.iter().find(|m| &m.fold_id == fold_id) {
                            let next = *idx as i32 + horiz;
                            if next < 0 {
                                self.focus = Focus::Groups;
                                self.item_strip = None;
                            } else if next >= meta.count as i32 {
                                self.items_enter_detail(&stops, pos, active_rows);
                            } else {
                                let ni = next as usize;
                                self.item_strip = Some(crate::window::ItemStrip::FnMode { fold_id: fold_id.clone(), idx: ni });
                                ui.ctx().data_mut(|d| d.insert_temp(meta.tab_state_id, ni));
                            }
                            finish_grid(self, &stops, active_rows);
                            return true;
                        }
                    }
                    crate::window::ItemStrip::CustomKeySurface { fold_id, idx } => {
                        if let Some(meta) = key_metas.iter().find(|m| &m.fold_id == fold_id) {
                            let count = 1 + meta.populated.len();
                            let next = *idx as i32 + horiz;
                            if next < 0 {
                                self.focus = Focus::Groups;
                                self.item_strip = None;
                            } else if next >= count as i32 {
                                self.items_enter_detail(&stops, pos, active_rows);
                            } else {
                                let ni = next as usize;
                                self.item_strip = Some(crate::window::ItemStrip::CustomKeySurface { fold_id: fold_id.clone(), idx: ni });
                                let sf = if ni == 0 { None } else { Some(meta.populated[ni - 1]) };
                                ui.ctx().data_mut(|d| d.insert_temp(meta.surf_id, sf));
                            }
                            finish_grid(self, &stops, active_rows);
                            return true;
                        }
                    }
                }
            }
            if activate {
                match &strip {
                    crate::window::ItemStrip::CrossView { idx } => {
                        *cross_active = *idx == 1;
                        ui.ctx().data_mut(|d| d.insert_temp(cross_id, *cross_active));
                        finish_grid(self, &stops, active_rows);
                        return true;
                    }
                    crate::window::ItemStrip::CrossFilter { idx } => {
                        let cb_idx = cross_filter_count - 1;
                        if *idx == cb_idx {
                            let cur_diff = ui.ctx().data(|d| d.get_temp::<bool>(cross_diff_id)).unwrap_or(false);
                            ui.ctx().data_mut(|d| d.insert_temp(cross_diff_id, !cur_diff));
                        } else if cross_populated.len() >= 2 && *idx <= cross_populated.len() {
                            let sf = if *idx == 0 { None } else { Some(cross_populated[*idx - 1]) };
                            ui.ctx().data_mut(|d| d.insert_temp(cross_surf_id, sf));
                        }
                        finish_grid(self, &stops, active_rows);
                        return true;
                    }
                    crate::window::ItemStrip::FnMode { .. } | crate::window::ItemStrip::CustomKeySurface { .. } => {
                        finish_grid(self, &stops, active_rows);
                        return true;
                    }
                }
            }
        } else if horiz > 0 && self.item_head.is_some() {
            if let Some(pos) = at_pos {
                match stops.get(pos + 1) {
                    Some(ItemsNavStop::CustomKeySurface { fold_id, .. }) => {
                        let idx = key_metas.iter().find(|m| &m.fold_id == fold_id).map_or(0, |m| m.active_idx);
                        self.item_strip = Some(crate::window::ItemStrip::CustomKeySurface { fold_id: fold_id.clone(), idx });
                        self.item_head = None;
                    }
                    Some(ItemsNavStop::FnMode { fold_id, .. }) => {
                        let idx = fn_metas.iter().find(|m| &m.fold_id == fold_id).map_or(0, |m| m.active_idx);
                        self.item_strip = Some(crate::window::ItemStrip::FnMode { fold_id: fold_id.clone(), idx });
                        self.item_head = None;
                    }
                    Some(ItemsNavStop::FnTile { slots }) => {
                        if let Some((c, ri)) = slots.iter().enumerate().find_map(|(c, o)| o.map(|ri| (c, ri))) {
                            self.item_head = None;
                            self.item_strip = None;
                            self.cross_col = c;
                            self.select(None, self.group.clone(), Some((&active_rows[ri][0].name, &active_rows[ri][0].key)));
                        } else {
                            self.items_enter_detail(&stops, pos, active_rows);
                        }
                    }
                    Some(ItemsNavStop::Row { row_idx: ri, line_idx }) => {
                        self.item_head = None;
                        self.item_strip = None;
                        self.select(None, self.group.clone(), Some((&active_rows[*ri][0].name, &active_rows[*ri][0].key)));
                        self.item_line = *line_idx;
                    }
                    Some(ItemsNavStop::ExternalSetting { name, key }) => {
                        self.item_head = None;
                        self.item_strip = None;
                        self.select(None, self.group.clone(), Some((name.as_str(), key.as_str())));
                    }
                    Some(ItemsNavStop::NoRecord { label, depth, at }) => {
                        self.item_strip = None;
                        self.select(None, self.group.clone(), None);
                        self.item_no_record = Some((label.clone(), *depth, *at));
                    }
                    _ => self.items_enter_detail(&stops, pos, active_rows),
                }
                finish_grid(self, &stops, active_rows);
                return true;
            }
        } else if horiz != 0 {
            if let Some(pos) = at_pos {
                if let Some(ItemsNavStop::FnTile { slots } | ItemsNavStop::CrossRow { row_indices: slots }) = stops.get(pos) {
                    let col = cur.and_then(|c| slots.iter().position(|o| *o == Some(c))).unwrap_or(0);
                    let next_slot = if horiz < 0 {
                        (0..col).rev().find_map(|c| slots[c].map(|ri| (c, ri)))
                    } else {
                        ((col + 1)..slots.len()).find_map(|c| slots[c].map(|ri| (c, ri)))
                    };
                    if let Some((nc, ri)) = next_slot {
                        self.cross_col = nc;
                        self.select(None, self.group.clone(), Some((&active_rows[ri][0].name, &active_rows[ri][0].key)));
                    } else if horiz < 0 {
                        self.focus = Focus::Groups;
                    } else {
                        self.items_enter_detail(&stops, pos, active_rows);
                    }
                    finish_grid(self, &stops, active_rows);
                    return true;
                }
            }
        }

        let pos = at_pos.unwrap_or(0);
        let to = if at_pos.is_none() && (up || down) && !stops.is_empty() {
            Some(0)
        } else if down && pos + 1 < stops.len() {
            Some(pos + 1)
        } else if up && pos > 0 {
            Some(pos - 1)
        } else {
            None
        };
        let mut moved = false;
        if let Some(ti) = to {
            moved = true;
            match &stops[ti] {
                ItemsNavStop::CrossView(n) => {
                    self.item_strip = Some(crate::window::ItemStrip::CrossView {
                        idx: usize::from(*cross_active).min(n.saturating_sub(1)),
                    });
                    self.item_head = None;
                }
                ItemsNavStop::CrossFilter(n) => {
                    self.item_strip = Some(crate::window::ItemStrip::CrossFilter {
                        idx: cross_filter_active.min(n.saturating_sub(1)),
                    });
                    self.item_head = None;
                }
                ItemsNavStop::FnMode { fold_id, count } => {
                    let idx = fn_metas
                        .iter()
                        .find(|m| &m.fold_id == fold_id)
                        .map_or(0, |m| m.active_idx)
                        .min(count.saturating_sub(1));
                    self.item_strip = Some(crate::window::ItemStrip::FnMode { fold_id: fold_id.clone(), idx });
                    self.item_head = None;
                }
                ItemsNavStop::CustomKeySurface { fold_id, count } => {
                    let idx = key_metas
                        .iter()
                        .find(|m| &m.fold_id == fold_id)
                        .map_or(0, |m| m.active_idx)
                        .min(count.saturating_sub(1));
                    self.item_strip = Some(crate::window::ItemStrip::CustomKeySurface { fold_id: fold_id.clone(), idx });
                    self.item_head = None;
                }
                ItemsNavStop::Heading(id) => {
                    self.item_strip = None;
                    self.select(None, self.group.clone(), None);
                    self.item_head = Some(id.clone());
                }
                ItemsNavStop::Row { row_idx: ri, line_idx } => {
                    self.item_strip = None;
                    self.select(None, self.group.clone(), Some((&active_rows[*ri][0].name, &active_rows[*ri][0].key)));
                    self.item_line = *line_idx;
                }
                ItemsNavStop::ExternalSetting { name, key } => {
                    self.item_strip = None;
                    self.select(None, self.group.clone(), Some((name.as_str(), key.as_str())));
                }
                ItemsNavStop::NoRecord { label, depth, at } => {
                    self.item_strip = None;
                    self.select(None, self.group.clone(), None);
                    self.item_no_record = Some((label.clone(), *depth, *at));
                }
                ItemsNavStop::FnTile { slots } | ItemsNavStop::CrossRow { row_indices: slots } => {
                    self.item_strip = None;
                    let col = self.cross_col.min(slots.len().saturating_sub(1));
                    if let Some(ri) = slots.get(col).and_then(|o| *o).or_else(|| slots.iter().copied().flatten().next()) {
                        self.select(None, self.group.clone(), Some((&active_rows[ri][0].name, &active_rows[ri][0].key)));
                    }
                }
            }
        }
        finish_grid(self, &stops, active_rows);
        moved
    }

    /// Compact shooting-mode custom hold checkbox + value matrix for Recall Camera Hold sections.
    pub(super) fn menu_custom_hold_matrix_ui(
        &mut self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        matrix: &CustomHoldMatrix,
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        if !self.menu_collapsible_heading_ui(ui, heading, ctx) {
            return;
        }
        let HeadingSpec { depth, .. } = heading;
        let MenuPanelCtx { tab, gname, active_rows, current, moved, editable, foreign, actions, pick_item, .. } = &mut *ctx;
        let (tab, gname, current, _moved, editable, foreign) = (*tab, *gname, *current, *moved, *editable, *foreign);
        let actions: &mut Vec<Action> = actions;
        let pick_item: &mut Option<(String, String)> = pick_item;
        let show_expert = self.expert_tech_details();
        let short_titles = hold_short_titles(&matrix.holds);
        ui.horizontal(|ui| {
            ui.add_space(ROW_INDENT * (depth + 1) as f32);
            egui::Grid::new(("custom_hold_matrix", self.target)).num_columns(1 + matrix.holds.len()).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                ui.label(RichText::new("Setting").strong());
                for (h, title) in matrix.holds.iter().zip(&short_titles) {
                    ui.label(RichText::new(title).strong()).on_hover_text(h);
                }
                ui.end_row();
                for mr in &matrix.rows {
                    let row_selected = current.is_some_and(|c| {
                        mr.cells.iter().flatten().any(|cell| cell.reg_idx == c || cell.val_idx == Some(c))
                            || mr.subs.iter().flat_map(|sub| sub.slots.iter().flatten()).any(|sl| match *sl {
                                HoldSubSlot::ArrayElem { row_idx, .. } | HoldSubSlot::IndexedRow { row_idx } => row_idx == c,
                            })
                    });
                    let sub_open_id = egui::Id::new(("hold_sub_open", tab, gname, &mr.canon));
                    let manual_open = ui.ctx().data(|d| d.get_temp::<bool>(sub_open_id));
                    let vis_subs: Vec<(&HoldSubRow, bool)> = mr.subs.iter().filter_map(|sub| {
                        let any_visible = sub.slots.iter().flatten().any(|sl| {
                            let (row_idx, elem) = match *sl {
                                HoldSubSlot::ArrayElem { row_idx, elem } => (row_idx, Some(elem)),
                                HoldSubSlot::IndexedRow { row_idx } => (row_idx, None),
                            };
                            let s_sub = &active_rows[row_idx][0];
                            let edited = self.doc.as_ref().is_some_and(|d| {
                                let slot = elem.map_or_else(|| s_sub.slot(), |e| (s_sub.id, Some(e)));
                                d.value(self.target, slot) != d.original_value(self.target, slot)
                            });
                            !s_sub.expert || show_expert || edited
                        });
                        if !any_visible {
                            return None;
                        }
                        let sub_selected = current.is_some_and(|c| {
                            sub.slots.iter().flatten().any(|sl| match *sl {
                                HoldSubSlot::ArrayElem { row_idx, .. } | HoldSubSlot::IndexedRow { row_idx } => row_idx == c,
                            })
                        });
                        let any_edited = sub.slots.iter().flatten().any(|sl| {
                            let (row_idx, elem) = match *sl {
                                HoldSubSlot::ArrayElem { row_idx, elem } => (row_idx, Some(elem)),
                                HoldSubSlot::IndexedRow { row_idx } => (row_idx, None),
                            };
                            let s_sub = &active_rows[row_idx][0];
                            self.doc.as_ref().is_some_and(|d| {
                                let slot = elem.map_or_else(|| s_sub.slot(), |e| (s_sub.id, Some(e)));
                                d.value(self.target, slot) != d.original_value(self.target, slot)
                            })
                        });
                        let trigger_matched = (0..matrix.holds.len()).any(|hi| {
                            mr.cells.get(hi).and_then(|c| c.as_ref()).and_then(|c| c.val_idx).is_some_and(|vi| {
                                sub.trigger.matches_parent_label(&self.row_value(&active_rows[vi][0]))
                            })
                        });
                        let default_open = trigger_matched || any_edited;
                        Some((sub, sub_selected || manual_open.unwrap_or(default_open)))
                    }).collect();
                    let any_sub_open = vis_subs.iter().any(|(_, open)| *open);
                    let lbl_text = if vis_subs.is_empty() {
                        mr.name.clone()
                    } else if any_sub_open {
                        format!("⏷ {}", mr.name)
                    } else {
                        format!("⏵ {}", mr.name)
                    };
                    if let Some(first_cell) = mr.cells.iter().flatten().next() {
                        let first_idx = first_cell.val_idx.unwrap_or(first_cell.reg_idx);
                        let first_s = &active_rows[first_idx][0];
                        let mut name_btn = ui.selectable_label(row_selected, lbl_text);
                        if !vis_subs.is_empty() {
                            name_btn = name_btn.on_hover_text("Click to show or hide saved sub-options across Custom Holds");
                        }
                        if name_btn.clicked() {
                            if !vis_subs.is_empty() {
                                ui.ctx().data_mut(|d| d.insert_temp(sub_open_id, !any_sub_open));
                            }
                            *pick_item = Some((first_s.name.clone(), first_s.key.clone()));
                            self.focus = Focus::Items;
                        }
                    } else {
                        ui.label(&mr.name);
                    }
                    for cell in &mr.cells {
                        let Some(cell) = cell else {
                            ui.label(RichText::new("—").color(tone::weak(ui.visuals())));
                            continue;
                        };
                        let reg = &active_rows[cell.reg_idx][0];
                        let Some((reg_v, unreg_v)) = registered_pair(reg) else {
                            ui.label(RichText::new("—").color(tone::weak(ui.visuals())));
                            continue;
                        };
                        let reg_slot = cell.reg_elem.map_or_else(|| reg.slot(), |e| (reg.id, Some(e)));
                        let cur_reg = self.doc.as_ref().and_then(|d| d.value(self.target, reg_slot));
                        let mut checked = cur_reg == Some(reg_v);
                        let reg_ok = editable && self.shape_ok(reg) && self.locked_why(reg, self.target).is_none();
                        let reg_lock_tip = self.inline_lock_hover(reg, editable);
                        ui.horizontal(|ui| {
                            let mut cb = ui.add_enabled(reg_ok, egui::Checkbox::without_text(&mut checked))
                                .on_hover_text("Include this setting when recalling this Custom Hold");
                            if let Some(tip) = reg_lock_tip.as_deref() {
                                cb = cb.on_disabled_hover_text(tip);
                            }
                            if cb.changed() {
                                let next = if checked { reg_v } else { unreg_v };
                                actions.push(Action::Set(self.target, reg_slot, next));
                                *pick_item = Some((reg.name.clone(), reg.key.clone()));
                            }
                            if let Some(vi) = cell.val_idx {
                                let v_row = &active_rows[vi];
                                let v_s = &v_row[0];
                                let reg_edited = if cell.reg_elem.is_some() {
                                    self.doc.as_ref().is_some_and(|d| d.value(self.target, reg_slot) != d.original_value(self.target, reg_slot))
                                } else {
                                    active_rows[cell.reg_idx].iter().any(|l| self.changed(l))
                                };
                                let edited = v_row.iter().any(|l| self.changed(l)) || reg_edited;
                                let selected = Some(vi) == current;
                                let mut txt = RichText::new(if edited { format!("{EDIT_MARK} {}", self.row_value(v_s)) } else { self.row_value(v_s) });
                                if foreign && !selected {
                                    txt = txt.weak();
                                } else if edited {
                                    txt = txt.color(tone::edit(ui.visuals())).strong();
                                } else if !checked {
                                    txt = txt.weak();
                                }
                                if ui.selectable_label(selected, txt).on_hover_text("Click to edit this hold's registered value").clicked() {
                                    *pick_item = Some((v_s.name.clone(), v_s.key.clone()));
                                    self.focus = Focus::Items;
                                }
                            }
                        });
                    }
                    ui.end_row();
                    for (sub, open) in vis_subs {
                        if !open {
                            continue;
                        }
                        ui.label(RichText::new(format!("   ↳ {}", sub.label)).small().color(tone::weak(ui.visuals())));
                        for (hi, hold_name) in matrix.holds.iter().enumerate() {
                            let Some(sl) = sub.slots.get(hi).copied().flatten() else {
                                ui.label(RichText::new("—").small().color(tone::weak(ui.visuals())));
                                continue;
                            };
                            let (row_idx, elem) = match sl {
                                HoldSubSlot::ArrayElem { row_idx, elem } => (row_idx, Some(elem)),
                                HoldSubSlot::IndexedRow { row_idx } => (row_idx, None),
                            };
                            let s_sub = &active_rows[row_idx][0];
                            let (cur_v, orig_v) = self.doc.as_ref().map_or((None, None), |d| {
                                let slot = elem.map_or_else(|| s_sub.slot(), |e| (s_sub.id, Some(e)));
                                (d.value(self.target, slot), d.original_value(self.target, slot))
                            });
                            let cell_edited = cur_v != orig_v;
                            if !show_expert && s_sub.expert && !cell_edited {
                                ui.label(RichText::new("—").small().color(tone::weak(ui.visuals())));
                                continue;
                            }
                            let val_str = match elem {
                                Some(_) => Self::describe(s_sub, cur_v),
                                None => self.row_value(s_sub),
                            };
                            let parent_checked = mr.cells.get(hi).and_then(|c| c.as_ref()).is_some_and(|c| {
                                let reg = &active_rows[c.reg_idx][0];
                                let reg_slot = c.reg_elem.map_or_else(|| reg.slot(), |e| (reg.id, Some(e)));
                                registered_pair(reg).is_some_and(|(rv, _)| {
                                    self.doc.as_ref().and_then(|d| d.value(self.target, reg_slot)) == Some(rv)
                                })
                            });
                            let parent_matches = mr.cells.get(hi).and_then(|c| c.as_ref()).and_then(|c| c.val_idx).is_some_and(|vi| {
                                sub.trigger.matches_parent_label(&self.row_value(&active_rows[vi][0]))
                            });
                            let selected_sub = Some(row_idx) == current;
                            let mut sub_txt = RichText::new(if cell_edited { format!("{EDIT_MARK} {val_str}") } else { val_str }).small();
                            if foreign && !selected_sub {
                                sub_txt = sub_txt.weak();
                            } else if cell_edited {
                                sub_txt = sub_txt.color(tone::edit(ui.visuals())).strong();
                            } else if !parent_checked || (!parent_matches && sub.trigger != HoldSubTrigger::ExpertAlways) {
                                sub_txt = sub_txt.weak();
                            }
                            let hover = if elem.is_some() {
                                format!("Click to edit {} across Custom Holds", s_sub.name)
                            } else {
                                format!("Click to edit {} for {hold_name}", s_sub.name)
                            };
                            if ui.selectable_label(selected_sub, sub_txt).on_hover_text(hover).clicked() {
                                *pick_item = Some((s_sub.name.clone(), s_sub.key.clone()));
                                self.focus = Focus::Items;
                            }
                        }
                        ui.end_row();
                    }
                }
            });
        });
        let visible_extras: Vec<(usize, usize)> = matrix.extra_rows.iter().copied()
            .filter(|&(index, _)| {
                let row = &active_rows[index];
                show_expert || !self.is_internal_mode_row(&row[0], self.target) || Some(index) == current || row.iter().any(|l| self.changed(l))
            })
            .collect();
                if !visible_extras.is_empty() {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_space(ROW_INDENT * (depth + 1) as f32);
                egui::CollapsingHeader::new(format!("Additional companion settings ({})", visible_extras.len()))
                    .id_salt(("hold_extra", tab, gname, self.target))
                    .default_open(false)
                    .open(if tab.starts_with("__detail:") { self.detail_nav.inline_fold_cmd.get() } else { None })
                    .show(ui, |ui| {
                        egui::Grid::new(("custom_hold_extra", self.target)).num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
                            for &(index, row_depth) in &visible_extras {
                                let row = &active_rows[index];
                                let s = &row[0];
                                let edited = row.iter().any(|l| self.changed(l));
                                let selected = Some(index) == current;
                                ui.horizontal(|ui| {
                                    ui.add_space(ROW_INDENT * row_depth.saturating_sub(depth + 1) as f32);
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
                        });
                    });
            });
        }
        ui.add_space(4.0);
    }

    pub(crate) fn render_custom_entry_ui(
        &mut self,
        ui: &mut egui::Ui,
        entry: CustomEntry,
        lines: &[Line],
        ctx: &mut MenuPanelCtx<'_>,
    ) -> usize {
        let heading = HeadingSpec { label: &entry.label, depth: entry.depth, path: &entry.path, at: &entry.at };
        match entry.block {
            CustomBlock::Hold(end_li, matrix) => {
                self.menu_custom_hold_matrix_ui(ui, heading, &matrix, ctx);
                end_li
            }
            CustomBlock::FnGrid(end_li, grid) => {
                self.menu_fn_menu_grid_ui(ui, heading, lines, &grid, ctx);
                end_li
            }
            CustomBlock::MyDials(end_li, grid) => {
                self.menu_my_dial_grid_ui(ui, heading, lines, &grid, ctx);
                end_li
            }
            CustomBlock::DialWheel(end_li, panel) => {
                self.menu_dial_wheel_panel_ui(ui, heading, lines, &panel, ctx);
                end_li
            }
            CustomBlock::PresetFocusZoom(end_li, primary_idx) => {
                self.menu_preset_focus_zoom_ui(ui, heading, primary_idx, ctx);
                end_li
            }
            CustomBlock::FocusAreaLimit(end_li, fal) => {
                self.menu_focus_area_limit_ui(ui, heading, &fal, lines, ctx);
                end_li
            }
            CustomBlock::Keys(end_li, panel) => {
                self.menu_custom_key_panel_ui(ui, heading, lines, &panel, ctx);
                end_li
            }
            CustomBlock::Stars(end_li, stars) => {
                self.menu_star_rating_ui(ui, heading, &stars, lines, ctx);
                end_li
            }
            CustomBlock::CopyForm(end_li, cf) => {
                self.menu_copy_form_ui(ui, heading, &cf, ctx);
                end_li
            }
            CustomBlock::Checklist(end_li, chk) => {
                self.menu_checklist_ui(ui, heading, &chk, lines, ctx);
                end_li
            }
            CustomBlock::Disp(end_li, disp) => {
                self.menu_disp_block_ui(ui, heading, &disp, lines, ctx);
                end_li
            }
            CustomBlock::PlaybackFilter(end_li, pfc) => {
                self.menu_playback_filter_ui(ui, heading, &pfc, ctx);
                end_li
            }
            CustomBlock::ImageQuality(end_li, iq) => {
                self.menu_image_quality_ui(ui, heading, &iq, lines, ctx);
                end_li
            }
            CustomBlock::CodecSettings(end_li, cb) => {
                self.menu_codec_settings_ui(ui, heading, &cb, lines, ctx);
                end_li
            }
            CustomBlock::TimeCodeUserBit(end_li, tcub) => {
                self.menu_time_code_user_bit_ui(ui, heading, &tcub, lines, ctx);
                end_li
            }
            CustomBlock::IntervalBulb(end_li, iv) => {
                self.menu_interval_bulb_ui(ui, heading, &iv, lines, ctx);
                end_li
            }
            CustomBlock::RegFlash(end_li, rf) => {
                self.menu_reg_flash_ui(ui, heading, &rf, ctx);
                end_li
            }
            CustomBlock::ZebraCustom(end_li, zb) => {
                self.menu_zebra_custom_ui(ui, heading, &zb, ctx);
                end_li
            }
            CustomBlock::FilePreview(end_li, fp) => {
                self.menu_file_preview_ui(ui, heading, &fp, ctx);
                end_li
            }
            CustomBlock::Brightness(end_li, br) => {
                self.menu_brightness_ui(ui, heading, &br, ctx);
                end_li
            }
        }
    }

    pub(super) fn menu_preset_focus_zoom_ui(
        &mut self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        primary_idx: usize,
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let HeadingSpec { depth, path, at, .. } = heading;
        let slots = self.doc.as_ref().map(|d| self.preset_focus_zoom_slots(d, self.target)).unwrap_or_default();
        let reg_count = slots.iter().filter(|sl| sl.registered).count();
        let summary = if slots.is_empty() {
            "Read-only lens presets".to_string()
        } else if reg_count == 0 {
            "None registered".to_string()
        } else {
            format!("{reg_count} of {} registered", slots.len())
        };
        if !self.menu_collapsible_heading_with_summary_ui(ui, heading, Some((&summary, reg_count > 0)), ctx) {
            return;
        }
        let MenuPanelCtx { tab, gname, active_rows, current, moved: _, pick_item, .. } = &mut *ctx;
        let (tab, gname) = (*tab, *gname);
        let current = *current;
        let pick_item: &mut Option<(String, String)> = pick_item;
        let fold_id = menu_rows::fold_id(path, at);
        let indent = ROW_INDENT * (depth + 1) as f32;
        let primary = &active_rows[primary_idx][0];
        let selected = current == Some(primary_idx);
        let pfz_sel_id = egui::Id::new(("pfz_slot_focus", tab, gname, &fold_id, self.target));
        let active_slot = ui.ctx().data(|d| d.get_temp::<usize>(pfz_sel_id)).unwrap_or(0);
        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 0, bottom: 0 })
            .show(ui, |ui| {
                ui.label(RichText::new("Lens focus/zoom presets stored on the camera body (read-only in settings files; click a slot to inspect details).").small().color(tone::weak(ui.visuals())));
                ui.add_space(4.0);
                egui::Grid::new(("menu_pfz_grid", tab, gname, &fold_id, self.target))
                    .num_columns(6)
                    .striped(true)
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        for h in ["Slot", "Status", "Lens", "Serial", "Focal length", "Focus / Zoom"] {
                            ui.label(RichText::new(h).strong());
                        }
                        ui.end_row();
                        for sl in &slots {
                            let r = ui.selectable_label(selected && sl.slot == active_slot, format!("Preset {}", sl.slot + 1));
                            if r.clicked() {
                                ui.ctx().data_mut(|d| d.insert_temp(pfz_sel_id, sl.slot));
                                *pick_item = Some((primary.name.clone(), primary.key.clone()));
                                self.focus = Focus::Items;
                            }
                            if r.hovered() {
                                r.on_hover_text("Click to open full Preset Focus/Zoom details.");
                            }
                            ui.label(if sl.registered { RichText::new(&sl.status).strong() } else { RichText::new(&sl.status).color(tone::weak(ui.visuals())) });
                            ui.label(&sl.lens);
                            ui.label(&sl.serial);
                            ui.label(&sl.focal_length);
                            let fz = match (sl.focus_pos.as_str(), sl.zoom_pos.as_str()) {
                                ("—", "—") => "—".to_string(),
                                (f, "—") => f.to_string(),
                                ("—", z) => format!("Zoom {z}"),
                                (f, z) => format!("{f} · Zoom {z}"),
                            };
                            ui.label(fz);
                            ui.end_row();
                        }
                    });
            });
        ui.add_space(4.0);
    }

    pub(super) fn menu_focus_area_limit_ui(
        &mut self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        fal: &FocusAreaLimitBlock,
        lines: &[Line],
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let HeadingSpec { depth, path, at, .. } = heading;
        let total = fal.items.len();
        let allowed_count = fal.items.iter().filter(|it| {
            let s = &ctx.active_rows[it.row_idx][0];
            self.doc.as_ref().and_then(|d| d.value(self.target, s.slot())) == Some(it.allow_val)
        }).count();
        let summary = format!("{allowed_count} of {total} allowed");
        if !self.menu_collapsible_heading_with_summary_ui(ui, heading, Some((&summary, false)), ctx) {
            return;
        }
        let (current, moved, editable, foreign) = (ctx.current, ctx.moved, ctx.editable, ctx.foreign);
        let fold_id = menu_rows::fold_id(path, at);
        let indent = ROW_INDENT * (depth + 1) as f32;
        let std_items: Vec<&FocusAreaLimitItem> = fal.items.iter().filter(|i| !i.is_tracking).collect();
        let trk_items: Vec<&FocusAreaLimitItem> = fal.items.iter().filter(|i| i.is_tracking).collect();
        let nrows = std_items.len().max(trk_items.len());
        let has_tracking = !trk_items.is_empty();
        let v = ui.visuals().clone();
        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 0, bottom: 0 })
            .show(ui, |ui| {
                {
                    let MenuPanelCtx { tab, gname, active_rows, actions, pick_item, .. } = &mut *ctx;
                    let (tab, gname) = (*tab, *gname);
                    egui::Grid::new(("menu_fal_grid", tab, gname, &fold_id, self.target))
                        .num_columns(if has_tracking { 2 } else { 1 })
                        .striped(true)
                        .spacing([24.0, 4.0])
                        .show(ui, |ui| {
                            ui.label(RichText::new("Standard AF Areas").strong());
                            if has_tracking {
                                ui.label(RichText::new("Tracking AF Areas").strong());
                            }
                            ui.end_row();
                            let mut draw_item = |app: &mut Self, ui: &mut egui::Ui, item: Option<&&FocusAreaLimitItem>, pick_item: &mut Option<(String, String)>| {
                                let Some(it) = item else {
                                    ui.label("");
                                    return;
                                };
                                let row = &active_rows[it.row_idx];
                                let s = &row[0];
                                let cur = app.doc.as_ref().and_then(|d| d.value(app.target, s.slot()));
                                let mut checked = cur == Some(it.allow_val);
                                let can_edit = editable && app.shape_ok(s) && app.locked_why(s, app.target).is_none();
                                let lock_tip = app.inline_lock_hover(s, editable);
                                let edited = row.iter().any(|l| app.changed(l));
                                let selected = current == Some(it.row_idx);
                                ui.horizontal(|ui| {
                                    let mut cb = ui.add_enabled(can_edit, egui::Checkbox::without_text(&mut checked));
                                    if let Some(tip) = lock_tip.as_deref() {
                                        cb = cb.on_disabled_hover_text(tip);
                                    }
                                    if cb.changed() {
                                        actions.push(Action::Set(app.target, s.slot(), if checked { it.allow_val } else { it.block_val }));
                                        *pick_item = Some((s.name.clone(), s.key.clone()));
                                    }
                                    let lbl = if edited { format!("{EDIT_MARK} {}", it.label) } else { it.label.clone() };
                                    let mut rt = RichText::new(lbl);
                                    if edited {
                                        rt = rt.color(tone::edit(&v)).strong();
                                    } else if (!checked || foreign) && !selected {
                                        rt = rt.weak();
                                    }
                                    let r = ui.selectable_label(selected, rt).on_hover_text(&s.name);
                                    if r.clicked() {
                                        *pick_item = Some((s.name.clone(), s.key.clone()));
                                        app.focus = Focus::Items;
                                    }
                                    if selected && moved {
                                        r.scroll_to_me(None);
                                    }
                                });
                            };
                            for ri in 0..nrows {
                                draw_item(self, ui, std_items.get(ri), pick_item);
                                if has_tracking {
                                    draw_item(self, ui, trk_items.get(ri), pick_item);
                                }
                                ui.end_row();
                            }
                        });
                }
                for &li in &fal.extra_lines {
                    if let Line::Row { index, .. } = lines[li] {
                        let (s_expert, s_name, s_key) = {
                            let s = &ctx.active_rows[index][0];
                            (App::expert_only(s), s.name.clone(), s.key.clone())
                        };
                        if s_expert && !self.expert_hidden_settings() {
                            continue;
                        }
                        ui.horizontal(|ui| {
                            if ui.selectable_label(current == Some(index), &s_name).clicked() {
                                *ctx.pick_item = Some((s_name.clone(), s_key.clone()));
                                self.focus = Focus::Items;
                            }
                            self.draw_panel_choice_cell(ui, ("fal_ext", index, 0), index, foreign, ctx);
                        });
                    }
                }
            });
        ui.add_space(4.0);
    }

    pub(super) fn no_record_detail_ui(&self, ui: &mut egui::Ui, tab: &str, gname: &str, label: &str, open_ftp: &mut bool) {
        ui.heading(label);
        let chip = egui::Frame::new().corner_radius(8.0).inner_margin(egui::Margin::symmetric(6, 2))
            .fill(ui.visuals().widgets.inactive.bg_fill);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("{tab} > {gname}")).small().color(tone::weak(ui.visuals())));
            chip.show(ui, |ui| {
                ui.label(RichText::new(menu_rows::CAMERA_ONLY).small().color(tone::weak(ui.visuals())));
            });
        });
        ui.separator();

        let n_lbl = menu_rows::norm(label);
        let n_grp = menu_rows::norm(gname);
        let n_tab = menu_rows::norm(tab);

        if n_lbl == "version" {
            let fw = self.doc.as_ref()
                .map(|d| d.edited.firmware())
                .filter(|s| !s.is_empty())
                .or_else(|| self.schema.layouts.first().map(|l| l.firmware.clone()))
                .unwrap_or_default();
            let model = self.doc.as_ref().map(|d| d.edited.model()).unwrap_or_else(|| self.schema.model.clone());
            egui::Grid::new("norec_version").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                if !model.is_empty() {
                    ui.label(RichText::new("Body").color(tone::weak(ui.visuals())));
                    ui.label(RichText::new(model).strong());
                    ui.end_row();
                }
                if !fw.is_empty() {
                    ui.label(RichText::new("Version").color(tone::weak(ui.visuals())));
                    ui.label(RichText::new(format!("Ver. {fw}")).strong());
                    ui.end_row();
                }
            });
            ui.add_space(6.0);
            ui.add(egui::Label::new("Reported from the active camera file / loaded definition. Firmware updates run directly on the camera body.").wrap());
            return;
        }

        if n_lbl.contains("ntscpalselector") {
            let sys = self.doc.as_ref()
                .and_then(|_| self.system_in_src(Src::A, self.target))
                .unwrap_or_else(|| "Unknown".to_string());
            egui::Grid::new("norec_ntsc_pal").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                ui.label(RichText::new("Video system").color(tone::weak(ui.visuals())));
                ui.label(RichText::new(sys).strong());
                ui.end_row();
            });
            ui.add_space(6.0);
            ui.add(egui::Label::new("Shown from the open settings file header. Switching between NTSC and PAL reboots the camera and requires compatible cards on the camera body.").wrap());
            return;
        }

        if n_grp.contains("ftp") || n_lbl.contains("ftp") || n_lbl.contains("serversetting") {
            ui.add(egui::Label::new("Sony stores FTP servers, usernames, passwords, and certificates in an encrypted FTP settings file (FTPSET.DAT), separate from camera settings files.").wrap());
            ui.add_space(8.0);
            if ui.button("Open FTP Settings ›").clicked() {
                *open_ftp = true;
            }
            return;
        }

        let why = if n_lbl.contains("copyright") || n_lbl.contains("iptc") || n_lbl.contains("photographer") {
            "Camera-body metadata entry or display (photographer/copyright text strings are stored on the camera body outside camera settings files, or edited by hand via on-screen keyboard)."
        } else if n_tab == "shooting" && n_lbl.contains("zoom") {
            "Live lens/clear-image/digital zoom control operated on the camera during shooting (only the Zoom Range selector is stored in camera settings files)."
        } else if n_lbl.contains("focusmagnifier") || n_lbl.contains("focusmagnif") {
            "Live-view Focus Magnifier trigger/zoom action operated on the camera body; Focus Magnif. Time and Initial Focus Mag. are stored separately in camera settings files."
        } else if n_lbl == "varshutterset" || n_lbl == "variableshutterset" {
            "Live exposure high-resolution shutter speed adjusted directly on the camera when Var. Shutter is On. Like live dial shutter speed, Var. Shutter Set. is not saved in camera settings files (only the Var. Shutter On/Off switch above and any Camera Set. Memory shutter snapshots are saved)."
        } else if n_grp.contains("wifi") || n_grp.contains("wiredlan") || n_grp.contains("networkstreaming") || n_lbl.contains("ipaddress") || n_lbl.contains("ssid") {
            "Network identity, credentials, pairing, or connection state kept privately on the camera body (never stored in plain camera settings files for security)."
        } else if n_lbl.contains("serialnumber") || n_lbl.contains("deviceaddress") || n_lbl.contains("certif") {
            "Read-only hardware identity or regulatory screen displayed on the camera body."
        } else if n_lbl.contains("sensorclean") || n_lbl.contains("pixelmapping") {
            "Active hardware sensor action executed immediately on the camera body; blocked remotely for camera safety."
        } else if n_grp.contains("areadate") || n_lbl.contains("datetime") {
            "Camera clock and region setup configured directly on the camera body."
        } else if n_lbl == "forcedfilenumberreset" {
            "One-shot camera action that creates a new folder on the active memory card and resets still-image file numbering to 0001 for the next shot—even while File Number is set to Series. Executed directly on the camera body (not stored in camera settings files)."
        } else if n_lbl == "seriescounterreset" {
            "One-shot camera action that resets the movie clip counter back to 0001 on the active memory card (not stored in camera settings files)."
        } else if n_lbl == "createnewfolder" || n_lbl == "selectrecfolder" {
            "Card-specific folder action executed directly on the active memory card in the camera body (not stored in camera settings files)."
        } else {
            "The camera's menu displays this row, but camera settings files do not hold an editable setting for it (or it performs an immediate camera action)."
        };
        ui.add(egui::Label::new(why).wrap());
    }

    pub(super) fn heading_detail_ui(
        &mut self,
        ui: &mut egui::Ui,
        tab: &str,
        gname: &str,
        label: &str,
        rec_media_iq: Option<&Setting>,
        pick_out: &mut Option<(String, String)>,
    ) {
        let guide_info: Option<(&str, &str, &str)> = match label {
            "Image Quality Settings" => Some((
                "RAW & JPEG/HEIF",
                "Sets still-image file format (RAW, JPEG, HEIF), compression, quality, and pixel dimensions—either shared across cards or split per slot.",
                "Use Slot 1, Slot 2, or Simult. Recording when shooting to a single card or mirroring backups, or switch Recording Media to Sort Recording to unlock separate Slot 1 and Slot 2 columns (for example lossless RAW on Slot 1 and lightweight JPEG/HEIF on Slot 2 for instant transfer).",
            )),
            "Movie Settings" => Some((
                "Movie",
                "Configures recording frame rate and bitrate/color sampling for the active Movie File Format.",
                "Pick frame rate first (24p/25p for cinema cadence, 30p for web, 60p/120p for smooth motion or slow-motion retiming), then choose a 10-bit 4:2:2 Record Setting when grading Log/HLG or 8-bit/lower bitrate for long unattended takes.",
            )),
            "S&Q Settings" => Some((
                "S&Q",
                "Sets output playback frame rate and sensor capture rate for in-camera Slow & Quick motion video (recorded without audio).",
                "Capturing faster than the playback rate produces smooth slow motion (e.g. 120 fps into 24p = 5× slower), while slower capture produces time-compressed quick motion.",
            )),
            "Time-lapse Settings" => Some((
                "Time-lapse",
                "Configures interval capture timing and output frame rate for in-camera time-lapse movies.",
                "Shorter intervals (1–2 s) smooth clouds and traffic; longer intervals (5–30 s) suit stars, shadows, and construction.",
            )),
            "Custom Key/Dial Set." => Some((
                "Controls & Dials",
                "Assigns physical buttons and dials separately for Stills, Movie/S&Q, and Playback.",
                "Keep critical actions (Tracking On, Eye AF, White Balance, Focus Magnifier) on identical buttons across Stills and Movie, or toggle Compare across modes to audit all modes side by side.",
            )),
            "Fn Menu Settings" => Some((
                "Controls & Dials",
                "Configures the 12 quick-access Function (Fn) menu tiles for Stills and Movie/S&Q.",
                "Reserve Fn slots for settings you adjust between scenes—Audio Rec Level, SteadyShot, Silent Mode, Peaking, Zebra, or Recording Media—leaving moment-to-moment controls on physical buttons.",
            )),
            "My Dial Settings" => Some((
                "Controls & Dials",
                "Registers up to three alternate dial-assignment banks recalled via a custom button.",
                "Handy for temporarily remapping control dials to Kelvin White Balance, ISO, or Audio Level without leaving the viewfinder.",
            )),
            "Rec. Media Settings" => Some((
                "Cards & Files",
                "Configures dual-slot card selection, simultaneous backup, sort routing, and automatic card overflow.",
                "Pair matching speed-rated cards when using Simult. Recording so burst buffer clearing and high-bitrate video are not bottlenecked by a slower card.",
            )),
            "File/Folder Settings" => Some((
                "Cards & Files",
                "Configures still-image file numbering (Series vs Reset), custom 3-character filename prefix, and Standard vs Date folder naming.",
                "Keep File Number on Series and assign each camera body a unique 3-character prefix (such as A1A / A1B) so filenames from multi-body shoots or swapped cards never collide in post.",
            )),
            "File Settings" => Some((
                "Movie & S&Q",
                "Configures movie clip numbering, filename format (Standard, Title, Date, or Cam ID + Reel#), and custom clip title prefix.",
                "Use Title + Date or Cam ID + Reel# on multi-camera productions so dailies sort chronologically and identify which body shot each clip without renaming on ingest.",
            )),
            _ => None,
        };

        let mut clicked_mode = None;
        egui::ScrollArea::vertical()
            .id_salt(("head_detail", tab, gname, label))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.label(RichText::new(format!("{tab} > {gname}")).small().color(tab_ink(ui.visuals(), &self.schema.camera, tab)));
                ui.heading(label);
                if let Some((affects, brief, detailed)) = guide_info {
                    ui.add_space(4.0);
                    let mode = self.prefs.clean_ai_help_mode();
                    let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
                    let active_col = ui.visuals().selection.stroke.color;
                    let weak_col = tone::weak(ui.visuals());
                    let strong_col = ui.visuals().strong_text_color();
                    let faint = ui.visuals().faint_bg_color;
                    egui::Frame::NONE
                        .fill(faint)
                        .stroke(stroke)
                        .corner_radius(4.0)
                        .inner_margin(egui::Margin::symmetric(8, 6))
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.label(RichText::new("Photographer guide (AI)").small().strong().color(weak_col))
                                    .on_hover_text("Camset's AI-assisted photography guide (separate from the camera's own guide)");
                                if mode != AiHelpMode::Off {
                                    egui::Frame::NONE
                                        .fill(ui.visuals().window_fill())
                                        .stroke(stroke)
                                        .corner_radius(3.0)
                                        .inner_margin(egui::Margin::symmetric(5, 1))
                                        .show(ui, |ui| {
                                            ui.label(RichText::new(format!("Affects: {affects}")).small().color(weak_col));
                                        });
                                }
                                for (m, tab_lbl, tip) in [
                                    (AiHelpMode::Brief, "Brief", "Show concise 1-sentence summary"),
                                    (AiHelpMode::Detailed, "Detailed", "Show summary plus full photographer tips"),
                                    (AiHelpMode::Off, "Off", "Hide AI photographer guide (keeps real camera help)"),
                                ] {
                                    let is_on = mode == m;
                                    let txt = RichText::new(tab_lbl)
                                        .small()
                                        .color(if is_on { strong_col } else { weak_col });
                                    let resp = ui.add(egui::SelectableLabel::new(is_on, txt)).on_hover_text(tip);
                                    if is_on {
                                        ui.painter().hline(
                                            resp.rect.x_range(),
                                            resp.rect.bottom() - 1.0,
                                            egui::Stroke::new(2.0_f32, active_col),
                                        );
                                    }
                                    if resp.clicked() {
                                        clicked_mode = Some(m);
                                    }
                                }
                            });
                            if mode != AiHelpMode::Off {
                                ui.add_space(3.0);
                                ui.separator();
                                ui.add_space(2.0);
                                ui.add(egui::Label::new(RichText::new(brief)).wrap());
                                if mode == AiHelpMode::Detailed {
                                    ui.add_space(4.0);
                                    ui.add(egui::Label::new(RichText::new(detailed)).wrap());
                                }
                            }
                        });
                    if label == "Image Quality Settings" && mode != AiHelpMode::Off {
                        if let Some(rm) = rec_media_iq {
                            ui.add_space(10.0);
                            ui.label(RichText::new("Recording Media options").strong());
                            ui.add_space(2.0);
                            for &(val, ref ol) in &self.offered_values(rm, self.target) {
                                ui.label(RichText::new(ol).strong());
                                if let Some(h) = rm.option_help(val).filter(|h| !h.is_empty()) {
                                    ui.indent(("hd_rm_opt", &rm.key, val), |ui| {
                                        ui.add(egui::Label::new(RichText::new(h).small().color(tone::weak(ui.visuals()))).wrap());
                                    });
                                }
                            }
                            ui.add_space(6.0);
                            if ui.small_button("Inspect Recording Media ›").clicked() {
                                *pick_out = Some((rm.name.clone(), rm.key.clone()));
                            }
                        }
                    }
                    ui.add_space(10.0);
                }
                ui.add(
                    egui::Label::new(
                        RichText::new("A row of the camera's menu that holds the settings under it (Enter or Space folds or shows them; Left folds, Right shows).")
                            .small()
                            .color(tone::weak(ui.visuals())),
                    )
                    .wrap(),
                );
            });
        if let Some(m) = clicked_mode {
            self.set_ai_help_mode(m);
        }
    }

}

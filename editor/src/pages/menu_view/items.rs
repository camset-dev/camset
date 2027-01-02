use super::*;

impl App {
    /// Compact Back / Forward history buttons rendered inline inside the middle-pane header row.
    pub(super) fn edit_nav_history_btns(&mut self, ui: &mut egui::Ui) {
        if self.nav_back.is_empty() && self.nav_forward.is_empty() {
            return;
        }
        let mut go_back = false;
        let mut go_forward = false;
        ui.spacing_mut().item_spacing.x = 4.0;
        let is_mac = is_mac_os(ui.ctx());
        let (back_tip, fwd_tip) = if is_mac {
            ("Back (⌥← or ⌘[)", "Forward (⌥→ or ⌘])")
        } else {
            ("Back (Alt+←)", "Forward (Alt+→)")
        };
        if ui.add_enabled(!self.nav_back.is_empty(), egui::Button::new("◀").small())
            .on_hover_text(back_tip)
            .clicked()
        {
            go_back = true;
        }
        if ui.add_enabled(!self.nav_forward.is_empty(), egui::Button::new("▶").small())
            .on_hover_text(fwd_tip)
            .clicked()
        {
            go_forward = true;
        }
        if go_back {
            self.nav_go_back();
        } else if go_forward {
            self.nav_go_forward();
        }
    }

    /// Clickable tab / group breadcrumb segment used inside a merged middle-pane header row.
    pub(super) fn edit_header_crumb_ui(&mut self, ui: &mut egui::Ui, tab: &str, group: Option<&str>, sub: Option<&str>) {
        let mut jump_to_group = false;
        let mut jump_to_owner: Option<(String, String)> = None;
        let show_tab = !tab.is_empty()
            && (sub.is_some() || !self.tabs_rail_docked_open(ui.ctx()) || !self.groups_rail_docked_open(ui.ctx()));
        if show_tab {
            if ui.selectable_label(false, RichText::new(tab).strong().color(tab_ink(ui.visuals(), &self.schema.camera, tab)))
                .on_hover_text("Jump to tab subgroups")
                .clicked()
            {
                jump_to_group = true;
            }
            ui.label(RichText::new("›").color(tone::weak(ui.visuals())));
        }
        if let Some(g) = group {
            if let Some(owner_cur) = self.sub_view.clone() {
                if ui.selectable_label(false, RichText::new(g).strong())
                    .on_hover_text(format!("Back to {g}"))
                    .clicked()
                {
                    jump_to_group = true;
                }
                ui.label(RichText::new("›").color(tone::weak(ui.visuals())));
                if let GroupSubView::OptionPage { owner_key, owner_name, .. } = owner_cur {
                    if sub.is_some() && !owner_name.is_empty() {
                        if ui.selectable_label(false, RichText::new(&owner_name).strong())
                            .on_hover_text(format!("Back to {owner_name}"))
                            .clicked()
                        {
                            jump_to_owner = Some((owner_name, owner_key));
                        }
                        ui.label(RichText::new("›").color(tone::weak(ui.visuals())));
                    }
                }
            } else {
                ui.label(RichText::new(g).strong());
            }
        }
        if let Some((own_name, own_key)) = jump_to_owner {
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
                if self.groups_rail_mode(ui.ctx()) == RailMode::AutoExpand {
                    self.nav_rail.kbd_expand_groups = true;
                }
            }
        }
    }

    /// Family-group side-by-side table view (e.g., dedicated Picture Profile / Creative Look group).
    pub(super) fn menu_family_group_ui(&mut self, ui: &mut egui::Ui, gname: &str, rows: &[Vec<Setting>], editable: bool, actions: &mut Vec<Action>) {
        let mut fold_every = None;
        let cur_tab = match &self.view {
            View::Tab(t) => t.clone(),
            _ => String::new(),
        };
        let items_focused = self.workspace_pane_focused(ui.ctx(), Focus::Items);
        let outer_clip = ui.clip_rect();
        egui::CentralPanel::default().show(ui, |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(outer_clip));
            Self::with_pane_focus(ui, items_focused, |ui| {
                self.focus_items_on_click(ui);
                ui.horizontal(|ui| {
                    self.edit_nav_history_btns(ui);
                    self.edit_header_crumb_ui(ui, &cur_tab, Some(gname), None);
                    let ctx = ui.ctx().clone();
                    let keys = |s: &egui::KeyboardShortcut| format_shortcut(&ctx, s);
                    if ui.small_button("Collapse all").on_hover_text(format!("Fold the table ({})", keys(&KEY_COLLAPSE_ALL))).clicked() { fold_every = Some(true); }
                    if ui.small_button("Expand all").on_hover_text(format!("Open the table ({})", keys(&KEY_EXPAND_ALL))).clicked() { fold_every = Some(false); }
                });
                ui.separator();
                if let Some(collapse) = fold_every.take() {
                    self.fold_all(collapse);
                }
                egui::ScrollArea::both().id_salt("family_scroll").auto_shrink([false, false]).show(ui, |ui| {
                    self.pp_table(ui, gname, &rows[0], editable, actions);
                });
            });
        });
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
        let mut next_sub: Option<Option<GroupSubView>> = None;
        let items_focused = self.workspace_pane_focused(ui.ctx(), Focus::Items);
        let outer_clip = ui.clip_rect();
        egui::CentralPanel::default().show(ui, |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(outer_clip));
            Self::with_pane_focus(ui, items_focused, |ui| {
                self.focus_items_on_click(ui);
                ui.horizontal(|ui| {
                    self.edit_nav_history_btns(ui);
                    self.edit_header_crumb_ui(ui, tab, Some(gname), Some(active_title));
                    ui.label(RichText::new(active_title).strong());
                });
                ui.horizontal_wrapped(|ui| {
                    if group_fams.len() > 1 {
                        for (title, _) in group_fams {
                            let on = title == active_title;
                            if crate::window::widgets::toolbar_toggle_button(ui, on, title, None).clicked() && !on {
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
                let allow_custom = !in_option_page && self.camera_layout() && !self.only_changed;
                let (def_names, rec_media_iq): (Vec<String>, Option<Setting>) = if allow_custom {
                    (active_rows.iter().map(|r| self.def_of(&r[0]).name.clone()).collect(), self.cached_rec_media_iq())
                } else {
                    (Vec::new(), None)
                };
                let head_shown = self.item_head.as_ref().is_some_and(|p| {
                    lines.iter().enumerate().zip(&hidden).any(|((li, l), h)| {
                        !*h && match l {
                            Line::Heading { path, at, .. } => menu_rows::fold_id(path, at) == *p,
                            Line::Row { depth: 0, .. } if allow_custom => {
                                detect_custom_entry(lines, active_rows, &def_names, rec_media_iq.as_ref(), li, self.schema.camera.ui.as_ref())
                                    .is_some_and(|e| menu_rows::fold_id(&e.path, &e.at) == *p)
                            }
                            _ => false,
                        }
                    })
                });
                let norec_shown = self.item_no_record.as_ref().is_some_and(|(nl, nd, na)| {
                    lines.iter().zip(&hidden).any(|(l, h)| !*h && matches!(l, Line::NoRecord { label, depth, at } if label == nl && depth == nd && at == na))
                });
                let iq_head = self.schema.camera.ui.as_ref().and_then(|u| u.image_quality.as_ref()).and_then(|iq| iq.heading.as_deref());
                let iq_rm_shown = !in_option_page
                    && self.camera_layout()
                    && iq_head.is_some_and(|ih| lines.iter().any(|l| matches!(l, Line::Heading { label, depth: 0, .. } if label == ih)))
                    && rec_media_iq.as_ref().is_some_and(|rm| self.item_key.as_deref() == Some(rm.key.as_str()));
                if iq_rm_shown {
                    let mut unfolded = false;
                    for l in lines {
                        if let Line::Heading { label, path, at, depth: 0, .. } = l {
                            if iq_head == Some(label.as_str()) {
                                unfolded |= self.folded.remove(&fold_key(&menu_rows::fold_id(path, at)));
                            }
                        }
                    }
                    if unfolded {
                        self.remember_folds();
                    }
                } else if !head_shown && !norec_shown && self.item_strip.is_none() {
                    self.item_no_record = None;
                    let first_line = lines.iter().enumerate().zip(&hidden).find(|((_, l), h)| {
                        !*h && match l {
                            Line::Heading { .. } | Line::Row { .. } | Line::Screen { .. } => true,
                            Line::NoRecord { label, .. } => !self.is_memory_register_label(label),
                            _ => false,
                        }
                    });
                    match first_line {
                        Some(((li, _), _)) if allow_custom && detect_custom_entry(lines, active_rows, &def_names, rec_media_iq.as_ref(), li, self.schema.camera.ui.as_ref()).is_some() => {
                            let e = detect_custom_entry(lines, active_rows, &def_names, rec_media_iq.as_ref(), li, self.schema.camera.ui.as_ref()).unwrap();
                            self.select(None, self.group.clone(), None);
                            self.item_head = Some(menu_rows::fold_id(&e.path, &e.at));
                        }
                        Some(((_, Line::Heading { path, at, .. }), _)) => {
                            self.select(None, self.group.clone(), None);
                            self.item_head = Some(menu_rows::fold_id(path, at));
                        }
                        Some(((_, Line::Row { index, .. } | Line::Screen { index, .. }), _)) => {
                            let s = &active_rows[*index][0];
                            self.select(None, self.group.clone(), Some((s.name.as_str(), s.key.as_str())));
                        }
                        Some(((_, Line::NoRecord { label, depth, at }), _)) => {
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

    /// Returns whether `Line::Row` at `li` has at least one child line visible in clean mode
    /// (so rows whose children are all hidden never intercept `ArrowRight` or draw a dead caret).
    pub(crate) fn own_row_has_visible_clean_children(&self, lines: &[Line], rows: &[Vec<Setting>], li: usize) -> bool {
        let Some(Line::Row { depth, .. }) = lines.get(li) else {
            return false;
        };
        if self.expert_hidden_settings() {
            return lines.get(li + 1).is_some_and(|nl| match nl {
                Line::More | Line::Mode(_) => false,
                _ => nl.depth() > *depth,
            });
        }
        let cur = Self::pick_row(rows, self.item.as_ref(), self.item_key.as_ref());
        for nl in &lines[(li + 1)..] {
            match nl {
                Line::More | Line::Mode(_) => break,
                l if l.depth() <= *depth => break,
                Line::Row { index: ci, .. } => {
                    let cs = &rows[*ci][0];
                    let hidden = self.is_af_registration_stored_data_row(cs)
                        || (self.is_internal_mode_row(cs, self.target)
                            && Some(*ci) != cur
                            && !rows[*ci].iter().any(|l| self.changed(l)));
                    if !hidden {
                        return true;
                    }
                }
                Line::Screen { .. } => return true,
                _ => {}
            }
        }
        false
    }

    /// Returns whether `item_head` path identifies a Master–Detail `CustomEntry` in the active camera-layout group.
    pub(crate) fn head_is_custom_entry(&self, tab: &str, path: &[String]) -> bool {
        if !self.camera_layout() || self.only_changed || self.sub_view.is_some() {
            return false;
        }
        let groups = self.tab_groups_shared(tab);
        let Some(gname) = self.group.as_deref().or_else(|| groups.first().map(|(g, _, _)| g.as_str())) else {
            return false;
        };
        let Some((_, false, rows)) = groups.iter().find(|(n, _, _)| n == gname) else {
            return false;
        };
        let lines = self.cached_view_lines(tab, gname, rows);
        let def_names: Vec<String> = rows.iter().map(|r| self.def_of(&r[0]).name.clone()).collect();
        let rec_media_iq = self.cached_rec_media_iq();
        (0..lines.len()).any(|li| {
            detect_custom_entry(&lines, rows, &def_names, rec_media_iq.as_ref(), li, self.schema.camera.ui.as_ref())
                .is_some_and(|e| menu_rows::fold_id(&e.path, &e.at) == path)
        })
    }

    pub(super) fn items_enter_detail(&mut self, stops: &[ItemsNavStop], from_pos: usize, active_rows: &[Vec<Setting>]) {
        let cur = Self::pick_row(active_rows, self.item.as_ref(), self.item_key.as_ref());
        let cur_visible = cur.is_some_and(|c| {
            stops.iter().any(|st| match st {
                ItemsNavStop::Row { row_idx: i, .. } => *i == c,
                ItemsNavStop::CrossRow { row_indices: slots } => slots.contains(&Some(c)),
                _ => false,
            })
        });
        if !cur_visible {
            let first_row = |st: &ItemsNavStop| -> Option<(Option<usize>, usize, Option<usize>)> {
                match st {
                    ItemsNavStop::Row { row_idx: i, line_idx } => Some((None, *i, *line_idx)),
                    ItemsNavStop::CrossRow { row_indices: slots } => {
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

    #[allow(clippy::too_many_arguments)]
    fn collect_items_stops(
        &self,
        ctx: &egui::Context,
        tab: &str,
        gname: &str,
        clean_mode: bool,
        only_changed: bool,
        cross_mat: Option<&crate::pages::customize::CrossModeMatrix>,
        cross_active: bool,
        active_rows: &[Vec<Setting>],
        def_names: &[String],
        rec_media_iq: &Option<Setting>,
        lines: &[Line],
        items: &[Item],
        cur: Option<usize>,
    ) -> (Vec<ItemsNavStop>, Vec<crate::pages::customize::Surface>, usize, usize) {
        let mut stops: Vec<ItemsNavStop> = Vec::new();
        let mut cross_populated: Vec<crate::pages::customize::Surface> = Vec::new();
        let cross_surf_id = egui::Id::unique(("ck_cross_surf", tab, gname));
        let cross_diff_id = egui::Id::unique(("ck_cross_diff", tab, gname));
        let mut cross_filter_count = 1usize;
        let mut cross_filter_active = 0usize;

        if cross_mat.is_some() {
            stops.push(ItemsNavStop::CrossView(2));
        }

        if let (true, Some(mat)) = (cross_active, cross_mat) {
            cross_populated = crate::pages::customize::Surface::ALL
                .iter()
                .copied()
                .filter(|&sf| mat.rows.iter().any(|r| r.surface == sf))
                .collect();
            cross_filter_count = if cross_populated.len() >= 2 { 1 + cross_populated.len() + 1 } else { 1 };
            let mut active_surf = ctx.data(|d| d.get_temp::<Option<crate::pages::customize::Surface>>(cross_surf_id)).unwrap_or(None);
            if let Some(sf) = active_surf {
                if !cross_populated.contains(&sf) {
                    active_surf = None;
                }
            }
            let diff_only = ctx.data(|d| d.get_temp::<bool>(cross_diff_id)).unwrap_or(false);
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
                        if let Some(entry) = detect_custom_entry(lines, active_rows, def_names, rec_media_iq.as_ref(), *li, self.schema.camera.ui.as_ref()) {
                            let fold_id = menu_rows::fold_id(&entry.path, &entry.at);
                            let end_li = entry.block.end_li();
                            stops.push(ItemsNavStop::Heading(fold_id));
                            pos += 1;
                            while let Some(Item::Line(next_li)) = items.get(pos) {
                                if *next_li < end_li { pos += 1; } else { break; }
                            }
                            continue;
                        }
                    }
                }
                match &items[pos] {
                    Item::Line(li) => match &lines[*li] {
                        Line::Heading { path, at, depth, .. } => {
                            let all_hidden = clean_mode && !self.expert_hidden_settings() && {
                                let mut any_vis = false;
                                for nl in &lines[(*li + 1)..] {
                                    match nl {
                                        Line::More | Line::Mode(_) => break,
                                        Line::Heading { depth: d, .. } | Line::NoRecord { depth: d, .. } | Line::Row { depth: d, .. } | Line::Screen { depth: d, .. } if *d <= *depth => break,
                                        Line::Row { index, .. } => {
                                            let s0 = &active_rows[*index][0];
                                            let hid = self.is_af_registration_stored_data_row(s0)
                                                || (self.is_internal_mode_row(s0, self.target)
                                                    && Some(*index) != cur
                                                    && !active_rows[*index].iter().any(|l| self.changed(l)));
                                            if !hid { any_vis = true; break; }
                                        }
                                        Line::Screen { .. } => { any_vis = true; break; }
                                        _ => {}
                                    }
                                }
                                !any_vis
                            };
                            if !all_hidden {
                                stops.push(ItemsNavStop::Heading(menu_rows::fold_id(path, at)));
                            }
                        }
                        Line::Row { index, .. } | Line::Screen { index, .. } => {
                            let s0 = &active_rows[*index][0];
                            let hid = clean_mode && !self.expert_hidden_settings() && (
                                self.is_af_registration_stored_data_row(s0)
                                    || (self.is_internal_mode_row(s0, self.target)
                                        && Some(*index) != cur
                                        && !active_rows[*index].iter().any(|l| self.changed(l)))
                            );
                            if !hid {
                                stops.push(ItemsNavStop::Row { row_idx: *index, line_idx: Some(*li) });
                            }
                        }
                        Line::NoRecord { label, depth, at } if !self.is_memory_register_label(label) => {
                            stops.push(ItemsNavStop::NoRecord { label: label.clone(), depth: *depth, at: *at });
                        }
                        _ => {}
                    },
                    Item::Member(i, _) => {
                        let s0 = &active_rows[*i][0];
                        let hid = clean_mode && !self.expert_hidden_settings() && (
                            self.is_af_registration_stored_data_row(s0)
                                || (self.is_internal_mode_row(s0, self.target)
                                    && Some(*i) != cur
                                    && !active_rows[*i].iter().any(|l| self.changed(l)))
                        );
                        if !hid {
                            stops.push(ItemsNavStop::Row { row_idx: *i, line_idx: None });
                        }
                    }
                    _ => {}
                }
                pos += 1;
            }
        }
        (stops, cross_populated, cross_filter_count, cross_filter_active)
    }

    fn apply_items_nav_stop(
        &mut self,
        stop: &ItemsNavStop,
        active_rows: &[Vec<Setting>],
        cross_active: bool,
        cross_filter_active: usize,
    ) {
        match stop {
            ItemsNavStop::CrossView(n) => {
                self.item_strip = Some(crate::window::ItemStrip::CrossView {
                    idx: usize::from(cross_active).min(n.saturating_sub(1)),
                });
                self.item_head = None;
            }
            ItemsNavStop::CrossFilter(n) => {
                self.item_strip = Some(crate::window::ItemStrip::CrossFilter {
                    idx: cross_filter_active.min(n.saturating_sub(1)),
                });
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
            ItemsNavStop::NoRecord { label, depth, at } => {
                self.item_strip = None;
                self.select(None, self.group.clone(), None);
                self.item_no_record = Some((label.clone(), *depth, *at));
            }
            ItemsNavStop::CrossRow { row_indices: slots } => {
                self.item_strip = None;
                let col = self.cross_col.min(slots.len().saturating_sub(1));
                if let Some(ri) = slots.get(col).and_then(|o| *o).or_else(|| slots.iter().copied().flatten().next()) {
                    self.select(None, self.group.clone(), Some((&active_rows[ri][0].name, &active_rows[ri][0].key)));
                }
            }
        }
    }

    /// Step past the top or bottom of the middle `Items` pane into the adjacent subgroup's last or first
    /// item, wrapping seamlessly across numbered camera tabs (always on, matching `step_group_in_tab_or_wrap`).
    pub(crate) fn step_items_group_or_wrap(&mut self, ctx: &egui::Context, tab: &str, step: i32) -> bool {
        if step == 0 || self.sub_view.is_some() || !self.search.trim().is_empty() {
            return false;
        }
        let groups: Vec<String> = self.tab_groups(tab).into_iter().map(|(n, _, _)| n).collect();
        if groups.is_empty() {
            return false;
        }
        let pos = groups.iter().position(|g| Some(g) == self.group.as_ref()).unwrap_or(0);
        let (next_tab, next_group) = if (step < 0 && pos > 0) || (step > 0 && pos + 1 < groups.len()) {
            let next_i = (pos as i64 + step as i64).clamp(0, (groups.len() - 1) as i64) as usize;
            (tab.to_string(), groups[next_i].clone())
        } else {
            let cam_tabs: Vec<String> = self.cached_edit_entries().into_iter().filter_map(|e| match e.key {
                BarKey::Tab(t) if self.schema.tabs.iter().any(|st| st == &t) && !self.tab_groups(&t).is_empty() => Some(t),
                _ => None,
            }).collect();
            if cam_tabs.len() < 2 {
                return false;
            }
            let Some(cur_ti) = cam_tabs.iter().position(|t| t == tab) else {
                return false;
            };
            let next_ti = if step > 0 {
                (cur_ti + 1) % cam_tabs.len()
            } else {
                (cur_ti + cam_tabs.len() - 1) % cam_tabs.len()
            };
            let nt = cam_tabs[next_ti].clone();
            let next_groups: Vec<String> = self.tab_groups(&nt).into_iter().map(|(n, _, _)| n).collect();
            let next_group = if step > 0 { next_groups.first() } else { next_groups.last() };
            let Some(ng) = next_group.cloned() else { return false };
            (nt, ng)
        };
        if next_tab != tab {
            self.nav_record_before_change();
        }
        self.sub_view = None;
        self.item_strip = None;
        self.item_head = None;
        self.item_no_record = None;
        self.items_has_grid_row.set(false);
        self.select(
            (next_tab != tab).then(|| View::Tab(next_tab.clone())),
            Some(next_group.clone()),
            None,
        );
        if let Some((_, false, target_rows)) = self.tab_groups(&next_tab).into_iter().find(|(n, _, _)| n == &next_group) {
            let fold_key = |p: &[String]| Self::fold_key(&next_tab, &next_group, p);
            let lines = self.cached_view_lines(&next_tab, &next_group, &target_rows);
            let hidden = menu_rows::hidden(&lines, &target_rows, |p| self.folded.contains(&fold_key(p)));
            let items = self.screen_items(&lines, &hidden, &target_rows, &next_tab, &next_group);
            let clean_mode = !self.prefs.flat_list;
            let only_changed = self.only_changed;
            let cross_mat = (clean_mode && !only_changed)
                .then(|| crate::pages::customize::cross_mode_matrix(self, &lines, &target_rows))
                .flatten();
            let cross_id = egui::Id::unique(("ck_cross_mode", next_tab.as_str(), next_group.as_str()));
            let cross_active = cross_mat.is_some()
                && ctx.data(|d| d.get_temp::<bool>(cross_id)).unwrap_or(false);
            let def_names: Vec<String> = if clean_mode {
                target_rows.iter().map(|r| self.def_of(&r[0]).name.clone()).collect()
            } else {
                Vec::new()
            };
            let rec_media_iq: Option<Setting> = if clean_mode {
                self.cached_rec_media_iq()
            } else {
                None
            };
            let (target_stops, _, _, cross_filter_active) = self.collect_items_stops(
                ctx,
                &next_tab,
                &next_group,
                clean_mode,
                only_changed,
                cross_mat.as_ref(),
                cross_active,
                &target_rows,
                &def_names,
                &rec_media_iq,
                &lines,
                &items,
                None,
            );
            let edge = if step > 0 { target_stops.first() } else { target_stops.last() };
            if let Some(stop) = edge {
                self.apply_items_nav_stop(stop, &target_rows, cross_active, cross_filter_active);
            }
        }
        self.focus = Focus::Items;
        ctx.data_mut(|d| {
            d.insert_temp(egui::Id::unique("groups_scroll_focus"), true);
            d.insert_temp(egui::Id::unique("items_scroll_focus"), true);
        });
        ctx.request_repaint();
        true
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
        if self.focus != Focus::Items || self.modal_open() || self.any_popup_or_menu_open(ui.ctx()) || typing(ui.ctx()) || ui.input(|i| i.modifiers.alt || i.modifiers.command || i.modifiers.ctrl) {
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
        let cross_surf_id = egui::Id::unique(("ck_cross_surf", tab, gname));
        let cross_diff_id = egui::Id::unique(("ck_cross_diff", tab, gname));
        let (stops, cross_populated, cross_filter_count, cross_filter_active) = self.collect_items_stops(
            ui.ctx(),
            tab,
            gname,
            clean_mode,
            only_changed,
            cross_mat,
            *cross_active,
            active_rows,
            def_names,
            rec_media_iq,
            lines,
            items,
            cur,
        );

        let find_cur_stop = |c: usize, want_line: Option<usize>| -> Option<usize> {
            if let Some(wl) = want_line {
                if let Some(p) = stops.iter().position(|st| matches!(st, ItemsNavStop::Row { row_idx, line_idx: Some(li) } if *row_idx == c && *li == wl)) {
                    return Some(p);
                }
            }
            stops.iter().position(|st| match st {
                ItemsNavStop::Row { row_idx: i, .. } => *i == c,
                ItemsNavStop::CrossRow { row_indices: slots } => slots.contains(&Some(c)),
                _ => false,
            })
        };

        let mut at_pos = if let Some(ref strip) = self.item_strip {
            let found = stops.iter().position(|st| {
                matches!(
                    (strip, st),
                    (crate::window::ItemStrip::CrossView { .. }, ItemsNavStop::CrossView(_))
                        | (crate::window::ItemStrip::CrossFilter { .. }, ItemsNavStop::CrossFilter(_))
                )
            });
            if found.is_none() {
                self.item_strip = None;
            }
            found
        } else if let Some(ref head) = self.item_head {
            stops.iter().position(|st| matches!(st, ItemsNavStop::Heading(id) if id == head))
        } else if let Some((ref nl, nd, na)) = self.item_no_record {
            stops.iter().position(|st| matches!(st, ItemsNavStop::NoRecord { label, depth, at } if label == nl && *depth == nd && *at == na))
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
                    ItemsNavStop::CrossRow { row_indices: slots } => {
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
                    crate::window::ItemStrip::FnMode { .. } | crate::window::ItemStrip::CustomKeySurface { .. } => {
                        self.item_strip = None;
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
                    Some(ItemsNavStop::Row { row_idx: ri, line_idx }) => {
                        self.item_head = None;
                        self.item_strip = None;
                        self.select(None, self.group.clone(), Some((&active_rows[*ri][0].name, &active_rows[*ri][0].key)));
                        self.item_line = *line_idx;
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
                if let Some(ItemsNavStop::CrossRow { row_indices: slots }) = stops.get(pos) {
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
        if ((down && (stops.is_empty() || (at_pos.is_some() && pos + 1 >= stops.len())))
            || (up && (stops.is_empty() || (at_pos.is_some() && pos == 0))))
            && self.step_items_group_or_wrap(ui.ctx(), tab, if down { 1 } else { -1 })
        {
            return true;
        }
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
            self.apply_items_nav_stop(&stops[ti], active_rows, *cross_active, cross_filter_active);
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
        let hold_summary = format!("{} holds · {} settings", matrix.holds.len(), matrix.rows.len());
        if !self.menu_collapsible_heading_with_summary_ui(ui, heading, Some((&hold_summary, false)), ctx) {
            return;
        }
        let HeadingSpec { depth, .. } = heading;
        let MenuPanelCtx { tab, gname, active_rows, current, moved, editable, foreign, actions, pick_item, .. } = &mut *ctx;
        let (tab, gname, current, moved, editable, foreign) = (*tab, *gname, *current, *moved, *editable, *foreign);
        let actions: &mut Vec<Action> = actions;
        let pick_item: &mut Option<(String, String)> = pick_item;
        let show_expert = self.expert_tech_details();
        let short_titles = hold_short_titles(&matrix.holds);
        let in_detail = tab.starts_with("__detail");
        ui.horizontal(|ui| {
            if !in_detail {
                ui.add_space(ROW_INDENT * (depth + 1) as f32);
            }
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
                    let sub_open_id = egui::Id::unique(("hold_sub_open", tab, gname, &mr.canon));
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
                                let vs = &active_rows[vi][0];
                                let vv = self.doc.as_ref().and_then(|d| d.value(self.target, vs.slot()));
                                sub.trigger.matches_parent_value(vv)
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
                        if row_selected && moved {
                            name_btn.scroll_to_me(None);
                        }
                        crate::window::widgets::record_detail_custom_widget(ui, in_detail, &name_btn);
                        if name_btn.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, name_btn.id) {
                            if !vis_subs.is_empty() {
                                ui.ctx().data_mut(|d| d.insert_temp(sub_open_id, !any_sub_open));
                            }
                            if !in_detail || vis_subs.is_empty() {
                                *pick_item = Some((first_s.name.clone(), first_s.key.clone()));
                            }
                            if !in_detail {
                                self.focus = Focus::Items;
                            }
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
                        let Some((reg_v, unreg_v)) = cell.on_value.zip(cell.off_value) else {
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
                            crate::window::widgets::record_detail_custom_widget(ui, in_detail, &cb);
                            if cb.changed() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, cb.id) {
                                if !cb.changed() {
                                    checked = !checked;
                                }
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
                                let r = ui.add_enabled(checked, egui::Button::selectable(selected, txt))
                                    .on_hover_text("Click to edit this hold's registered value")
                                    .on_disabled_hover_text("Check this Custom Hold slot to edit its value");
                                crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
                                if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id) {
                                    *pick_item = Some((v_s.name.clone(), v_s.key.clone()));
                                    if !in_detail {
                                        self.focus = Focus::Items;
                                    }
                                }
                                if selected && moved {
                                    r.scroll_to_me(None);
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
                                c.on_value.is_some_and(|rv| {
                                    self.doc.as_ref().and_then(|d| d.value(self.target, reg_slot)) == Some(rv)
                                })
                            });
                            let parent_matches = mr.cells.get(hi).and_then(|c| c.as_ref()).and_then(|c| c.val_idx).is_some_and(|vi| {
                                let vs = &active_rows[vi][0];
                                let vv = self.doc.as_ref().and_then(|d| d.value(self.target, vs.slot()));
                                sub.trigger.matches_parent_value(vv)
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
                            let sr = ui.selectable_label(selected_sub, sub_txt).on_hover_text(hover);
                            crate::window::widgets::record_detail_custom_widget(ui, in_detail, &sr);
                            if sr.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, sr.id) {
                                *pick_item = Some((s_sub.name.clone(), s_sub.key.clone()));
                                if !in_detail {
                                    self.focus = Focus::Items;
                                }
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
                if !in_detail {
                    ui.add_space(ROW_INDENT * (depth + 1) as f32);
                }
                egui::CollapsingHeader::new(format!("Additional companion settings ({})", visible_extras.len()))
                    .id_salt(("hold_extra", tab, gname, self.target))
                    .default_open(false)
                    .open(if tab.starts_with("__detail") { self.detail_nav.inline_fold_cmd.get() } else { None })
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
                                    let er = ui.selectable_label(selected, txt);
                                    crate::window::widgets::record_detail_custom_widget(ui, in_detail, &er);
                                    if er.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, er.id) {
                                        *pick_item = Some((s.name.clone(), s.key.clone()));
                                        if !in_detail {
                                            self.focus = Focus::Items;
                                        }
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
            CustomBlock::RecMedia(end_li, rm) => {
                self.menu_rec_media_ui(ui, heading, &rm, ctx);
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
            CustomBlock::Submenu(end_li, sm) => {
                self.menu_submenu_ui(ui, heading, &sm, lines, ctx);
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
        let in_detail = tab.starts_with("__detail");
        let indent = if in_detail { 0.0 } else { ROW_INDENT * (depth + 1) as f32 };
        let primary = &active_rows[primary_idx][0];
        let selected = current == Some(primary_idx);
        let pfz_sel_id = egui::Id::unique(("pfz_slot_focus", tab, gname, &fold_id, self.target));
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
                            crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
                            if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id) {
                                ui.ctx().data_mut(|d| d.insert_temp(pfz_sel_id, sl.slot));
                                *pick_item = Some((primary.name.clone(), primary.key.clone()));
                                if !in_detail {
                                    self.focus = Focus::Items;
                                }
                            }
                            if r.hovered() {
                                let head = primary.row.first().map(String::as_str).unwrap_or(primary.name.as_str());
                                r.on_hover_text(format!("Click to open full {head} details."));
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
        let indent = if ctx.tab.starts_with("__detail") { 0.0 } else { ROW_INDENT * (depth + 1) as f32 };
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
                                    let in_detail_fal = tab.starts_with("__detail");
                                    crate::window::widgets::record_detail_custom_widget(ui, in_detail_fal, &cb);
                                    if cb.changed() || crate::window::widgets::take_detail_custom_activate(ui, in_detail_fal, cb.id) {
                                        if !cb.changed() {
                                            checked = !checked;
                                        }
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
                                    crate::window::widgets::record_detail_custom_widget(ui, in_detail_fal, &r);
                                    if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail_fal, r.id) {
                                        *pick_item = Some((s.name.clone(), s.key.clone()));
                                        if !in_detail_fal {
                                            app.focus = Focus::Items;
                                        }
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
                            let in_detail_fal = ctx.tab.starts_with("__detail");
                            let er = ui.selectable_label(current == Some(index), &s_name);
                            crate::window::widgets::record_detail_custom_widget(ui, in_detail_fal, &er);
                            if er.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail_fal, er.id) {
                                *ctx.pick_item = Some((s_name.clone(), s_key.clone()));
                                if !in_detail_fal {
                                    self.focus = Focus::Items;
                                }
                            }
                            let _ = self.draw_panel_choice_cell(ui, ("fal_ext", index, 0), index, foreign, ctx);
                        });
                    }
                }
            });
        ui.add_space(4.0);
    }

    /// Shared focus-ring, scrolling, focus locking, and activation finisher for right-pane `CustomPanel` surfaces
    /// (custom menu headings, multi-slot arrays, locked/action-only settings, and interactive camera-only rows).
    pub(crate) fn detail_custom_focus_finisher(&self, ui: &mut egui::Ui, entered_via_key: bool) {
        if !self.workspace_pane_focused(ui.ctx(), Focus::Detail) {
            return;
        }
        if typing(ui.ctx()) || self.any_popup_or_menu_open(ui.ctx()) {
            return;
        }
        const ALL_LOCKED: egui::EventFilter = egui::EventFilter {
            tab: true,
            horizontal_arrows: true,
            vertical_arrows: true,
            escape: true,
        };
        let widgets = crate::window::widgets::detail_custom_widgets(ui.ctx());
        let rows = crate::window::widgets::group_detail_custom_rows(&widgets, self.detail_nav.detail_panel_rect.get());
        if rows.is_empty() {
            self.detail_nav.detail_custom_cursor.set(None);
            self.detail_nav.detail_first_widget.set(None);
            crate::window::widgets::set_detail_custom_activate(ui.ctx(), None);
            return;
        }
        let first_w = rows[0][0];
        self.detail_nav.detail_first_widget.set(Some(first_w.id));
        let cur_id = if entered_via_key {
            Some(first_w.id)
        } else {
            self.detail_nav.detail_custom_cursor.get()
        };
        let active = cur_id
            .and_then(|cid| rows.iter().flat_map(|r| r.iter()).copied().find(|w| w.id == cid))
            .unwrap_or(first_w);
        self.detail_nav.detail_custom_cursor.set(Some(active.id));
        crate::window::widgets::paint_focus_ring_rect(ui, active.rect);
        if entered_via_key || self.detail_nav.detail_prev_widget.get() != Some(active.id) {
            ui.scroll_to_rect(active.rect, None);
            self.detail_nav.detail_prev_widget.set(Some(active.id));
        }
        let pending_act = crate::window::widgets::peek_detail_custom_activate(ui.ctx());
        if pending_act == Some(active.id) {
            match active.kind {
                crate::window::widgets::DetailCustomWidgetKind::EditOnActivate => {
                    crate::window::widgets::set_detail_custom_activate(ui.ctx(), None);
                    ui.memory_mut(|m| m.request_focus(active.id));
                    ui.ctx().request_repaint();
                    return;
                }
                crate::window::widgets::DetailCustomWidgetKind::FocusDirect if active.is_combo => {
                    crate::window::widgets::set_detail_custom_activate(ui.ctx(), None);
                    ui.memory_mut(|m| {
                        m.request_focus(active.id);
                        m.set_focus_lock_filter(active.id, ALL_LOCKED);
                    });
                    egui::Popup::open_id(ui.ctx(), active.id.with("popup"));
                    ui.ctx().request_repaint();
                    return;
                }
                crate::window::widgets::DetailCustomWidgetKind::FocusDirect => {
                    // Handled by `take_detail_custom_activate` on the next frame if not already consumed this frame.
                    ui.ctx().request_repaint();
                }
            }
        }
        if active.kind == crate::window::widgets::DetailCustomWidgetKind::FocusDirect {
            let arrow_pressed = self.detail_nav.detail_custom_arrow_frame.get();
            if !arrow_pressed {
                ui.memory_mut(|m| {
                    if !m.has_focus(active.id) {
                        m.request_focus(active.id);
                    }
                    m.set_focus_lock_filter(active.id, ALL_LOCKED);
                });
            } else {
                ui.ctx().request_repaint();
            }
        }
    }

    pub(super) fn no_record_detail_ui(&mut self, ui: &mut egui::Ui, tab: &str, gname: &str, label: &str, open_ftp: &mut bool) {
        self.detail_nav.detail_ctx_custom_head.borrow_mut().take();
        let guide = guides::no_record_photographer_guide(&self.schema.menu_guides, tab, gname, label);
        let mut clicked_mode = None;
        let head_cap = (ui.available_height() * 0.35).max(68.0);
        let head_wrap_w = (ui.available_width() - 8.0).max(64.0);
        egui::ScrollArea::vertical()
            .id_salt(("norec_pin_head", tab, gname, label))
            .max_height(head_cap)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.set_max_width(head_wrap_w);
                clicked_mode = self.detail_header_top_row_ui(
                    ui,
                    &format!("{tab} > {gname}"),
                    tab_ink(ui.visuals(), &self.schema.camera, tab),
                    false,
                );
                ui.heading(label);
                let chip = egui::Frame::new().corner_radius(2.0).inner_margin(egui::Margin::symmetric(5, 1))
                    .fill(ui.visuals().widgets.inactive.bg_fill);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    chip.show(ui, |ui| {
                        ui.label(RichText::new(menu_rows::CAMERA_ONLY).small().color(tone::weak(ui.visuals())));
                    });
                    if self.prefs.clean_ai_help_mode() != AiHelpMode::Off && !guide.affects.is_empty() {
                        Self::affects_chip_ui(ui, &guide.affects);
                    }
                });
                ui.add_space(2.0);
                self.photographer_guide_body_ui(ui, None, &guide.brief, &guide.detailed, false, None);
            });
        if let Some(m) = clicked_mode {
            self.set_ai_help_mode(m);
        }
        ui.separator();

        let n_lbl = menu_rows::norm(label);
        let n_grp = menu_rows::norm(gname);
        let ui_spec = self.schema.camera.ui.as_ref();
        let notes = ui_spec.and_then(|u| u.no_record_notes.as_ref());

        let is_version = notes
            .and_then(|n| n.version_row.as_deref())
            .is_some_and(|vr| n_lbl == menu_rows::norm(vr));
        if is_version {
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
            return;
        }

        let is_video_sys = ui_spec
            .and_then(|u| u.video_system_row.as_deref())
            .is_some_and(|vr| label.trim().eq_ignore_ascii_case(vr));
        if is_video_sys {
            let sys = self.doc.as_ref()
                .and_then(|_| self.system_in_src(Src::A, self.target))
                .unwrap_or_else(|| "Unknown".to_string());
            egui::Grid::new("norec_ntsc_pal").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                ui.label(RichText::new("Video system").color(tone::weak(ui.visuals())));
                ui.label(RichText::new(sys).strong());
                ui.end_row();
            });
            return;
        }

        let is_ftp = notes.is_some_and(|n| {
            n.ftp_rows.iter().any(|r| menu_rows::norm(r) == n_lbl)
                || n.ftp_groups.iter().any(|g| {
                    let ng = menu_rows::norm(g);
                    !ng.is_empty() && (n_grp.contains(&ng) || n_lbl.contains(&ng))
                })
        });
        if is_ftp {
            self.detail_nav.detail_sub_kind.set(DetailSubKind::CustomPanel);
            let entered_via_key = self.detail_nav.detail_scroll_cursor.replace(false);
            crate::window::widgets::clear_detail_custom_widgets(ui.ctx());
            let btn = ui.button("Open FTP Settings ›");
            crate::window::widgets::record_detail_custom_widget(ui, true, &btn);
            if btn.clicked() || crate::window::widgets::take_detail_custom_activate(ui, true, btn.id) {
                *open_ftp = true;
            }
            self.detail_custom_focus_finisher(ui, entered_via_key);
        }
    }

    pub(super) fn heading_detail_ui(&mut self, ui: &mut egui::Ui, ctx: HeadingDetailCtx<'_>) {
        self.detail_nav.detail_ctx_custom_head.borrow_mut().take();
        let HeadingDetailCtx {
            tab,
            gname,
            label,
            active_rows,
            lines,
            def_names,
            rec_media_iq,
            editable,
            foreign,
            clean_mode,
            only_changed,
            actions,
        } = ctx;
        let custom_entry = if clean_mode && !only_changed {
            self.item_head.as_ref().and_then(|head| {
                (0..lines.len()).find_map(|li| {
                    detect_custom_entry(lines, active_rows, def_names, rec_media_iq, li, self.schema.camera.ui.as_ref())
                        .filter(|e| menu_rows::fold_id(&e.path, &e.at) == *head)
                })
            })
        } else {
            None
        };
        let is_custom = custom_entry.is_some();
        self.detail_nav.detail_sub_kind.set(if is_custom { DetailSubKind::CustomPanel } else { DetailSubKind::None });
        let child_settings: Vec<&Setting> = {
            let mut out = Vec::new();
            let mut seen = std::collections::HashSet::new();
            if let Some(ref head) = self.item_head {
                if let Some(start_li) = lines.iter().position(|l| {
                    matches!(l, Line::Heading { path, at, .. } if menu_rows::fold_id(path, at) == *head)
                }) {
                    let hdepth = lines[start_li].depth();
                    let end_li = custom_entry.as_ref().map(|e| e.block.end_li()).unwrap_or(lines.len());
                    for l in &lines[(start_li + 1)..end_li.min(lines.len())] {
                        if custom_entry.is_none() && l.depth() <= hdepth && !matches!(l, Line::More | Line::Mode(_)) {
                            break;
                        }
                        if let Line::Row { index, .. } | Line::Screen { index, .. } = l {
                            if let Some(s) = active_rows.get(*index).and_then(|r| r.first()) {
                                if seen.insert(s.key.as_str()) {
                                    out.push(s);
                                }
                            }
                        }
                    }
                }
            }
            if out.is_empty() && custom_entry.is_some() {
                for ri in 0..active_rows.len() {
                    if custom_entry.as_ref().is_some_and(|e| e.block.contains_row(ri)) {
                        if let Some(s) = active_rows.get(ri).and_then(|r| r.first()) {
                            if seen.insert(s.key.as_str()) {
                                out.push(s);
                            }
                        }
                    }
                }
            }
            out
        };
        let guide = guides::submenu_photographer_guide(&self.schema.menu_guides, tab, gname, label, &child_settings);

        let mut clicked_mode = None;
        let mut picked_child_item: Option<(String, String)> = None;
        let head_cap = (ui.available_height() * 0.35).max(68.0);
        let head_wrap_w = (ui.available_width() - 8.0).max(64.0);
        egui::ScrollArea::vertical()
            .id_salt(("head_pin_head", tab, gname, label))
            .max_height(head_cap)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.set_max_width(head_wrap_w);
                clicked_mode = self.detail_header_top_row_ui(
                    ui,
                    &format!("{tab} > {gname}"),
                    tab_ink(ui.visuals(), &self.schema.camera, tab),
                    false,
                );
                ui.heading(label);
                if self.prefs.clean_ai_help_mode() != AiHelpMode::Off && !guide.affects.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        Self::affects_chip_ui(ui, &guide.affects);
                    });
                }
                ui.add_space(2.0);
                self.photographer_guide_body_ui(ui, None, &guide.brief, &guide.detailed, false, None);
            });
        ui.separator();
        let scroll_max_w = (ui.available_width() - 4.0).max(64.0);
        egui::ScrollArea::vertical()
            .id_salt(("head_detail", tab, gname, label))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(scroll_max_w);
                let is_iq_head = self.schema.camera.ui.as_ref().and_then(|u| u.image_quality.as_ref()).and_then(|iq| iq.heading.as_deref()) == Some(label);
                if is_iq_head && self.prefs.clean_ai_help_mode() != AiHelpMode::Off && !is_custom {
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
                    }
                }
                ui.add_space(10.0);
                if let Some(entry) = custom_entry {
                    let detail_tab = format!("__detail_md:{tab}");
                    let entered_via_key = self.detail_nav.detail_scroll_cursor.replace(false);
                    let mut md_fold: Option<Vec<String>> = None;
                    let mut md_pick_item: Option<(String, String)> = None;
                    let mut md_pick_line: Option<usize> = None;
                    let mut md_pick_norec: Option<(String, usize, i64)> = None;
                    let mut md_pick_head: Option<Vec<String>> = None;
                    let mut panel_ctx = MenuPanelCtx {
                        tab: &detail_tab,
                        gname,
                        active_rows,
                        current: None,
                        active_line: None,
                        moved: false,
                        editable,
                        foreign,
                        actions,
                        fold: &mut md_fold,
                        pick_item: &mut md_pick_item,
                        pick_line: &mut md_pick_line,
                        pick_norec: &mut md_pick_norec,
                        pick_head: &mut md_pick_head,
                        summary_row: None,
                    };
                    crate::window::widgets::clear_detail_custom_widgets(ui.ctx());
                    // Surface Draft / Unverified unlock buttons inside custom panels so locked definitions stay keyboard-unlockable.
                    if self.doc.as_ref().is_some_and(|d| self.offers_edit_draft(d))
                        && child_settings.iter().any(|s| self.is_draft_unlockable(s, self.target))
                    {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("Draft definition — view only until unlocked.").small().color(tone::note(ui.visuals())));
                            let btn = ui.small_button("Edit draft anyway…")
                                .on_hover_text("Unlock draft definition settings in this file for editing outside Expert mode");
                            crate::window::widgets::record_detail_custom_widget(ui, true, &btn);
                            if btn.clicked() || crate::window::widgets::take_detail_custom_activate(ui, true, btn.id) {
                                self.open_draft_unlock.set(true);
                            }
                        });
                        ui.add_space(4.0);
                    } else if editable
                        && !foreign
                        && !matches!(entry.block, CustomBlock::RegFlash(..))
                        && child_settings.iter().any(|s| self.is_unproved_unlockable(s, self.target))
                    {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("Some settings in this panel are unverified (view only by default).").small().color(tone::note(ui.visuals())));
                            let btn = ui.small_button("Unlock unverified settings")
                                .on_hover_text("Allow editing settings not yet verified on a camera body");
                            crate::window::widgets::record_detail_custom_widget(ui, true, &btn);
                            if btn.clicked() || crate::window::widgets::take_detail_custom_activate(ui, true, btn.id) {
                                self.unlock_unproved_req.set(true);
                            }
                        });
                        ui.add_space(4.0);
                    }
                    let prev_head = self.item_head.clone();
                    let _ = self.render_custom_entry_ui(ui, entry, lines, &mut panel_ctx);
                    if md_pick_norec.is_none() && md_pick_item.is_none() && self.focus != Focus::Detail {
                        if self.item_head.is_none() {
                            self.item_head = prev_head;
                        }
                        self.item_strip = None;
                    }
                    self.detail_custom_focus_finisher(ui, entered_via_key);
                    if let Some(nr) = md_pick_norec {
                        self.select(None, self.group.clone(), None);
                        self.item_no_record = Some(nr);
                    } else if let Some(pi) = md_pick_item {
                        picked_child_item = Some(pi);
                    }
                    if is_iq_head && self.prefs.clean_ai_help_mode() != AiHelpMode::Off {
                        if let Some(rm) = rec_media_iq {
                            ui.add_space(10.0);
                            ui.separator();
                            ui.add_space(6.0);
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
                        }
                    }
                } else {
                    ui.add(
                        egui::Label::new(
                            RichText::new("A row of the camera's menu that holds the settings under it (Enter or Space folds or shows them; Left folds, Right shows).")
                                .small()
                                .color(tone::weak(ui.visuals())),
                        )
                        .wrap(),
                    );
                }
            });
        if let Some((name, key)) = picked_child_item {
            self.release_non_text_focus(ui.ctx());
            self.detail_nav.detail_custom_cursor.set(None);
            self.detail_nav.detail_prev_widget.set(None);
            self.detail_nav.detail_cursor.set(None);
            self.detail_nav.detail_sub_cursor.set(None);
            self.detail_nav.detail_action_focus.set(None);
            self.detail_nav.detail_pane_sub.set(false);
            self.detail_nav.detail_scroll_cursor.set(true);
            self.nav_record_before_change();
            self.item_head = None;
            self.select(None, self.group.clone(), Some((&name, &key)));
            self.focus = Focus::Detail;
        }
        if let Some(m) = clicked_mode {
            self.set_ai_help_mode(m);
        }
    }

}

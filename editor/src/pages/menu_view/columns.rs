use super::*;

impl App {
    /// The camera-menu layout: groups of the tab | items of the group | the selected item.
    pub(crate) fn menu_view(&mut self, ui: &mut egui::Ui, tab: &str) -> Vec<Action> {
        let mut actions = Vec::new();
        let groups = self.tab_groups_shared(tab);
        if groups.is_empty() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(tab).strong().color(tab_ink(ui.visuals(), &self.schema.camera, tab)));
            });
            ui.separator();
            ui.label("No settings match.");
            return actions;
        }
        // keep the selection valid after a tab switch, a search or a filter
        if !self.group.as_ref().is_some_and(|g| groups.iter().any(|(n, _, _)| n == g)) {
            self.select(None, Some(groups[0].0.clone()), None);
        }
        let gi = groups.iter().position(|(n, _, _)| Some(n) == self.group.as_ref()).unwrap_or(0);
        let (gname, family, rows) = &groups[gi];
        // Clear any sub-view that no longer matches the active camera layout or (tab, group).
        let sub_matches = matches!(&self.sub_view,
            Some(GroupSubView::OptionPage { tab: t, group: g, .. })
            | Some(GroupSubView::FamilyTable { tab: t, group: g, .. }) if t == tab && g == gname);
        if !self.camera_layout() || *family || !sub_matches {
            self.sub_view = None;
        }
        let no_modal = !self.modal_open();
        if self.sub_view.is_some()
            && no_modal
            && !typing(ui.ctx())
            && !self.any_popup_or_menu_open(ui.ctx())
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.nav_record_before_change();
            if let Some(GroupSubView::OptionPage { owner_key, owner_name, .. }) = self.sub_view.take() {
                if let Some(own) = self.find_owner_in(rows, &owner_key, &owner_name) {
                    self.select(None, Some(gname.clone()), Some((&own.name, &own.key)));
                }
            }
        }
        let group_fams = if !*family && self.camera_layout() { self.group_families(rows) } else { Vec::new() };
        let fold_key = |path: &[String]| Self::fold_key(tab, gname, path);

        // Determine whether we are in a drilled-in FamilyTable, a drilled-in OptionPage, or the resting group view.
        let mut active_sub_opt: Option<(String, String, String, Vec<DrillPage>, usize)> = None;
        let mut active_sub_rows: Option<Vec<Vec<Setting>>> = None;
        let mut active_fam_table: Option<String> = None;
        match self.sub_view.clone() {
            Some(GroupSubView::FamilyTable { family_title, .. }) if !group_fams.is_empty() => {
                active_fam_table = Some(family_title);
            }
            Some(GroupSubView::OptionPage { owner_key, owner_name, option, .. }) => {
                if let Some(own) = self.find_owner_in(rows, &owner_key, &owner_name).cloned() {
                    let drill_opts = self.drill_pages(&own);
                    if let Some(dp_idx) = drill_opts.iter().position(|d| d.option == option).or_else(|| (!drill_opts.is_empty()).then_some(0)) {
                        let chosen_opt = drill_opts[dp_idx].option.clone();
                        let sub = self.option_page_rows(rows, &own, &chosen_opt);
                        active_sub_opt = Some((own.key.clone(), own.name.clone(), chosen_opt, drill_opts, dp_idx));
                        active_sub_rows = Some(sub);
                    } else {
                        self.sub_view = None;
                    }
                } else {
                    self.sub_view = None;
                }
            }
            _ => {
                if self.sub_view.is_some() {
                    self.sub_view = None;
                }
            }
        }

        let in_table = *family || active_fam_table.is_some();
        let active_rows: &[Vec<Setting>] = active_sub_rows.as_deref().unwrap_or(rows.as_slice());
        let lines = if in_table {
            std::rc::Rc::new(Vec::new())
        } else if active_sub_rows.is_some() {
            std::rc::Rc::new(self.option_page_lines(active_rows))
        } else {
            self.cached_view_lines(tab, gname, active_rows)
        };
        if !in_table {
            self.menu_sync_selection(active_rows, &lines, tab, gname, active_sub_rows.is_some());
        }
        let hidden = menu_rows::hidden(&lines, active_rows, |p| self.folded.contains(&fold_key(p)));
        let items = if in_table { Vec::new() } else { self.screen_items(&lines, &hidden, active_rows, tab, gname) };
        let clean_mode = active_sub_opt.is_none() && !self.prefs.flat_list;
        let only_changed = self.only_changed;
        let cross_mat = (!in_table && clean_mode && !only_changed)
            .then(|| crate::pages::customize::cross_mode_matrix(self, &lines, active_rows))
            .flatten();
        let cross_id = egui::Id::new(("ck_cross_mode", tab, gname));
        let mut cross_active = cross_mat.is_some()
            && ui.ctx().data(|d| d.get_temp::<bool>(cross_id)).unwrap_or(false);
        let def_names: Vec<String> = if !in_table && clean_mode {
            active_rows.iter().map(|r| self.def_of(&r[0]).name.clone()).collect()
        } else {
            Vec::new()
        };
        let rec_media_iq: Option<Setting> = if !in_table && clean_mode {
            self.cached_rec_media_iq()
        } else {
            None
        };
        let scroll_items = ui.ctx().data_mut(|d| d.remove_temp::<bool>(egui::Id::new("items_scroll_focus")).unwrap_or(false));
        let moved = if in_table {
            self.items_has_grid_row.set(false);
            if *family && active_fam_table.is_none()
                && self.focus == Focus::Items
                && !self.modal_open()
                && !self.any_popup_or_menu_open(ui.ctx())
                && !typing(ui.ctx())
                && ui.ctx().memory(|m| m.focused().is_none())
                && !ui.input(|i| i.modifiers.alt || i.modifiers.command || i.modifiers.ctrl)
            {
                let (up, down) = ui.input(|i| (i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown)));
                if up || down {
                    self.step_items_group_or_wrap(ui.ctx(), tab, if down { 1 } else { -1 })
                } else {
                    false
                }
            } else {
                false
            }
        } else {
            self.menu_step_items_nav(ui, ItemsNavCtx {
                tab,
                gname,
                clean_mode,
                only_changed,
                cross_mat: cross_mat.as_ref(),
                cross_id,
                cross_active: &mut cross_active,
                active_rows,
                def_names: &def_names,
                rec_media_iq: &rec_media_iq,
                lines: &lines,
                items: &items,
            })
        } || scroll_items;
        let current = if in_table { None } else { Self::pick_row(active_rows, self.item.as_ref(), self.item_key.as_ref()) };
        let active_line: Option<usize> = current.and_then(|c| {
            let matches_c = |li: usize| {
                !hidden[li] && matches!(lines.get(li), Some(Line::Row { index, .. } | Line::Screen { index, .. }) if *index == c)
            };
            if let Some(wl) = self.item_line.filter(|&wl| matches_c(wl)) {
                return Some(wl);
            }
            let vis: Vec<usize> = (0..lines.len()).filter(|&li| matches_c(li)).collect();
            if vis.len() <= 1 {
                return vis.first().copied();
            }
            let primary_row = &active_rows[c][0].row;
            vis.iter()
                .copied()
                .find(|&at| {
                    let above = menu_rows::headings_above(&lines, active_rows, at);
                    primary_row.len() >= above.len()
                        && above.iter().zip(primary_row.iter()).all(|(a, b)| {
                            a.first().map(|x| x.split('@').next().unwrap_or(x)) == Some(b.as_str())
                        })
                })
                .or_else(|| vis.first().copied())
        });
        let editable = self.editable();
        let foreign = self.foreign_a().is_some();

        // column 2: groups
        let mut pick_group = None;
        let mut focus_groups = false;
        self.menu_group_rail_ui(ui, tab, &groups, &mut pick_group, &mut focus_groups);
        if focus_groups {
            self.focus = Focus::Groups;
            self.item_strip = None;
            self.items_has_grid_row.set(false);
        }

        let mut open_ftp_view = false;
        if *family {
            self.menu_family_group_ui(ui, gname, rows, editable, &mut actions);
        } else if let Some(fam_title) = active_fam_table {
            self.menu_drilled_family_ui(ui, DrilledFamilyCtx { tab, gname, group_fams: &group_fams, active_fam_table: &fam_title, editable }, &mut actions);
        } else {
            // column 4: the selected item
            let outer_clip = ui.clip_rect();
            let detail_focused = self.workspace_pane_focused(ui.ctx(), Focus::Detail);
            let mut detail_card_pick: Option<(String, String)> = None;
            let (detail_id, detail_def_w, detail_min_w, detail_max_w) =
                self.prepare_detail_panel_bounds(ui.ctx(), ui.available_width());
            let detail_resp = egui::SidePanel::right(detail_id)
                .resizable(true)
                .default_width(detail_def_w)
                .min_width(detail_min_w)
                .max_width(detail_max_w)
                .show_inside(ui, |ui| {
                    let panel_inner_w = ui.available_width().max(1.0);
                    ui.set_max_width(panel_inner_w);
                    if !self.modal_open() && !self.any_popup_or_menu_open(ui.ctx()) {
                        let p = ui.input(|i| i.pointer.primary_pressed().then(|| i.pointer.interact_pos()).flatten());
                        if p.is_some_and(|pt| ui.max_rect().contains(pt) && !self.pointer_in_active_flyout(ui.ctx(), pt)) {
                            self.dismiss_rail_flyouts();
                            if matches!(self.focus, Focus::Tabs | Focus::Groups) {
                                self.focus = Focus::Detail;
                            }
                        }
                    }
                    let drill_owner = active_sub_opt.is_none() && self.camera_layout();
                    if let Some(cur) = current.filter(|&i| drill_owner && !self.drill_pages(&active_rows[i][0]).is_empty()) {
                        self.hybrid_detail_panel(ui, crate::pages::detail::DetailTarget { tab, group: gname, linked: &active_rows[cur], group_rows: Some(active_rows), editable }, &mut actions);
                    } else if let Some(row) = current.map(|i| &active_rows[i]) {
                        self.detail_panel_with_context(
                            ui,
                            crate::pages::detail::DetailTarget {
                                tab,
                                group: gname,
                                linked: row,
                                group_rows: Some(active_rows),
                                editable,
                            },
                            &mut actions,
                            Some(&mut detail_card_pick),
                        );
                    } else if let Some(rm) = rec_media_iq.as_ref().filter(|rm| self.item_key.as_deref() == Some(rm.key.as_str())) {
                        let mut rm_linked: Vec<Setting> = self.settings_in(self.target, None).filter(|x| x.links_with(rm)).cloned().collect();
                        if rm_linked.is_empty() {
                            rm_linked.push(rm.clone());
                        }
                        self.detail_panel_with_context(
                            ui,
                            crate::pages::detail::DetailTarget {
                                tab,
                                group: gname,
                                linked: &rm_linked,
                                group_rows: Some(active_rows),
                                editable,
                            },
                            &mut actions,
                            Some(&mut detail_card_pick),
                        );
                    } else {
                        self.detail_nav.detail_sub_kind.set(DetailSubKind::None);
                        Self::with_pane_focus(ui, detail_focused, |ui| {
                            if let Some(label) = self.item_no_record.as_ref().map(|(l, _, _)| l.clone()) {
                                self.no_record_detail_ui(ui, tab, gname, &label, &mut open_ftp_view);
                            } else if let Some(label) = self.item_head.as_ref().and_then(|p| {
                                lines.iter().enumerate().find_map(|(li, l)| {
                                    if clean_mode && !only_changed {
                                        if let Some(e) = detect_custom_entry(&lines, active_rows, &def_names, rec_media_iq.as_ref(), li, self.schema.camera.ui.as_ref()) {
                                            if menu_rows::fold_id(&e.path, &e.at) == *p {
                                                return Some(e.label);
                                            }
                                        }
                                    }
                                    match l {
                                        Line::Heading { label, path, at, .. } if menu_rows::fold_id(path, at) == *p => Some(label.clone()),
                                        _ => None,
                                    }
                                })
                            }) {
                                self.heading_detail_ui(ui, HeadingDetailCtx {
                                    tab,
                                    gname,
                                    label: &label,
                                    active_rows,
                                    lines: &lines,
                                    def_names: &def_names,
                                    rec_media_iq: rec_media_iq.as_ref(),
                                    editable,
                                    foreign,
                                    clean_mode,
                                    only_changed,
                                    actions: &mut actions,
                                });
                            }
                        });
                    }
                });
            self.detail_nav.detail_panel_rect.set(Some(detail_resp.response.rect));
            self.sync_detail_panel_after_show(ui.ctx(), detail_id, detail_resp.response.rect.width(), detail_min_w);
            if let Some((f, sub)) = self.detail_nav.detail_next_focus.take() {
                self.focus = f;
                self.item_strip = None;
                self.detail_nav.detail_pane_sub.set(sub);
                if matches!(f, Focus::Items | Focus::Detail) {
                    self.dismiss_rail_flyouts();
                }
                if f != Focus::Detail {
                    self.detail_nav.detail_cursor.set(None);
                    self.detail_nav.detail_sub_cursor.set(None);
                }
            }
            // column 3: items and their values
            let mut pick_item = None;
            let mut pick_line: Option<usize> = None;
            let mut pick_norec: Option<(String, usize, i64)> = None;
            let mut pick_head: Option<Vec<String>> = None;
            let mut fold = None;
            let mut also_toggle = None;
            let mut fold_every = None;
            let mut next_sub: Option<Option<GroupSubView>> = None;
            let items_focused = self.workspace_pane_focused(ui.ctx(), Focus::Items);
            egui::CentralPanel::default().show_inside(ui, |ui| {
                ui.set_clip_rect(ui.clip_rect().intersect(outer_clip));
                Self::with_pane_focus(ui, items_focused, |ui| {
                self.focus_items_on_click(ui);
                let has_folds = {
                    let mut scan_li = 0usize;
                    let mut found = false;
                    while scan_li < lines.len() {
                        if clean_mode && !only_changed {
                            if let Some(e) = detect_custom_entry(&lines, active_rows, &def_names, rec_media_iq.as_ref(), scan_li, self.schema.camera.ui.as_ref()) {
                                scan_li = e.block.end_li().max(scan_li + 1);
                                continue;
                            }
                        }
                        let l = &lines[scan_li];
                        let is_foldable = matches!(l, Line::Heading { .. })
                            || matches!(l, Line::Row { .. } if menu_rows::own_row_fold_id(&lines, active_rows, scan_li).is_some()
                                && (!clean_mode || self.own_row_has_visible_clean_children(&lines, active_rows, scan_li)))
                            || matches!(l, Line::Screen { .. } if !clean_mode || self.expert_hidden_settings());
                        if is_foldable {
                            found = true;
                            break;
                        }
                        scan_li += 1;
                    }
                    found
                };
                if let Some((own_key, own_name, chosen_opt, drill_opts, dp_idx)) = &active_sub_opt {
                    ui.horizontal(|ui| {
                        self.edit_nav_history_btns(ui);
                        self.edit_header_crumb_ui(ui, tab, Some(gname), Some(chosen_opt));
                        let mut next_opt = chosen_opt.clone();
                        egui::ComboBox::from_id_salt(("sub_opt_pick", tab, gname, own_key.as_str()))
                            .selected_text(chosen_opt.as_str())
                            .show_ui(ui, |ui| {
                                full_width_combo_menu(ui, |ui| {
                                    for dp in drill_opts {
                                        let lbl = if dp.edited > 0 {
                                            format!("{}  ({} edited)", dp.option, dp.edited)
                                        } else {
                                            dp.option.clone()
                                        };
                                        ui.selectable_value(&mut next_opt, dp.option.clone(), lbl);
                                    }
                                });
                            });
                        if &next_opt != chosen_opt {
                            next_sub = Some(Some(GroupSubView::OptionPage {
                                tab: tab.to_string(),
                                group: gname.clone(),
                                owner_key: own_key.clone(),
                                owner_name: own_name.clone(),
                                option: next_opt.clone(),
                            }));
                            // Clear stale `item_key` from previous option so `pick_row` picks the matching parameter in `next_opt`.
                            self.item_key = None;
                        }
                    });
                    let active_fam = &drill_opts[*dp_idx].family_title;
                    ui.horizontal_wrapped(|ui| {
                        if ui.small_button("Compare all in table")
                            .on_hover_text(format!("Compare all columns side by side in {active_fam}"))
                            .clicked()
                        {
                            next_sub = Some(Some(GroupSubView::FamilyTable {
                                tab: tab.to_string(),
                                group: gname.clone(),
                                family_title: active_fam.clone(),
                            }));
                        }
                        if has_folds {
                            let ctx = ui.ctx().clone();
                            let keys = |s: &egui::KeyboardShortcut| format_shortcut(&ctx, s);
                            if ui.small_button("Collapse all").on_hover_text(format!("Fold every row of the camera's menu here that holds others ({})", keys(&KEY_COLLAPSE_ALL))).clicked() { fold_every = Some(true); }
                            if ui.small_button("Expand all").on_hover_text(format!("Show every row of the camera's menu here ({})", keys(&KEY_EXPAND_ALL))).clicked() { fold_every = Some(false); }
                        }
                    });
                } else {
                    ui.horizontal(|ui| {
                        self.edit_nav_history_btns(ui);
                        self.edit_header_crumb_ui(ui, tab, Some(gname), None);
                        if has_folds {
                            let ctx = ui.ctx().clone();
                            let keys = |s: &egui::KeyboardShortcut| format_shortcut(&ctx, s);
                            if ui.small_button("Collapse all").on_hover_text(format!("Fold every row of the camera's menu here that holds others ({})", keys(&KEY_COLLAPSE_ALL))).clicked() { fold_every = Some(true); }
                            if ui.small_button("Expand all").on_hover_text(format!("Show every row of the camera's menu here ({})", keys(&KEY_EXPAND_ALL))).clicked() { fold_every = Some(false); }
                        }
                    });
                }
                ui.separator();
                let has_memory_opener = lines.iter().any(|l| match l {
                    Line::NoRecord { label, .. } | Line::Heading { label, .. } => self.is_memory_register_label(label),
                    Line::Row { index, .. } => active_rows.get(*index).and_then(|r| r.first()).is_some_and(|s| s.row.len() == 1 && self.is_memory_register_label(&s.row[0])),
                    _ => false,
                });
                if clean_mode && has_memory_opener && !self.dial_sets().is_empty() {
                    let mut open_memories = false;
                    let reg_menu = self.schema.camera.text.memory_register_menu.as_deref().filter(|t| !t.is_empty()).unwrap_or("Memory slots");
                    let slots: Vec<String> = self.dial_sets().iter().map(|&s| self.schema.camera.short_name(s)).collect();
                    let banner = format!("{reg_menu} ({}) holds {} settings per slot.", slots.join(", "), self.memory_rows().len());
                    egui::Frame::new()
                        .corner_radius(2.0)
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .fill(ui.visuals().faint_bg_color)
                        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(&banner).small().color(tone::weak(ui.visuals())));
                                if ui.small_button(format!("Open {}", self.memories_title()))
                                    .on_hover_text(format!("View, edit and compare all settings stored in {}", self.memories_title()))
                                    .clicked()
                                {
                                    open_memories = true;
                                }
                            });
                        });
                    ui.add_space(4.0);
                    if open_memories {
                        self.cmp_mem.mem_bank = memories::MemBank::Dial;
                        self.cmp_mem.mem_cols = None;
                        self.cmp_mem.mem_selected_slot = None;
                        self.cmp_mem.mem_selected_slots = None;
                        self.view = View::Memories;
                        self.mode = Mode::Edit;
                        self.enter_memories_pane(ui.ctx());
                    }
                }
                if let Some(ref mat) = cross_mat {
                    let view_strip_idx = match self.item_strip {
                        Some(crate::window::ItemStrip::CrossView { idx }) if self.workspace_pane_focused(ui.ctx(), Focus::Items) => Some(idx.min(1)),
                        _ => None,
                    };
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("View:").small().color(tone::weak(ui.visuals())));
                        let r0 = crate::window::widgets::toolbar_toggle_button(ui, !cross_active, "By section", None);
                        if view_strip_idx == Some(0) {
                            ui.painter().rect_stroke(r0.rect, 2.0_f32, egui::Stroke::new(1.5_f32, tone::focus(ui.visuals())), egui::StrokeKind::Inside);
                            if moved { r0.scroll_to_me(None); }
                        }
                        if r0.clicked() {
                            cross_active = false;
                            ui.ctx().data_mut(|d| d.insert_temp(cross_id, false));
                            self.focus = Focus::Items;
                            self.item_strip = Some(crate::window::ItemStrip::CrossView { idx: 0 });
                            self.item_head = None;
                        }
                        let cmp_lbl = if mat.diff_count > 0 {
                            format!("Compare across modes ({} differ)", mat.diff_count)
                        } else {
                            "Compare across modes".to_string()
                        };
                        let r1 = crate::window::widgets::toolbar_toggle_button(ui, cross_active, cmp_lbl, None)
                            .on_hover_text("Compare each button and dial side by side across shooting modes");
                        if view_strip_idx == Some(1) {
                            ui.painter().rect_stroke(r1.rect, 2.0_f32, egui::Stroke::new(1.5_f32, tone::focus(ui.visuals())), egui::StrokeKind::Inside);
                            if moved { r1.scroll_to_me(None); }
                        }
                        if r1.clicked() {
                            cross_active = true;
                            ui.ctx().data_mut(|d| d.insert_temp(cross_id, true));
                            self.focus = Focus::Items;
                            self.item_strip = Some(crate::window::ItemStrip::CrossView { idx: 1 });
                            self.item_head = None;
                        }
                    });
                    ui.add_space(4.0);
                }
                let hidden_clean: Vec<bool> = (0..active_rows.len()).map(|index| {
                    if !clean_mode || self.expert_hidden_settings() {
                        return false;
                    }
                    let s0 = &active_rows[index][0];
                    if self.is_af_registration_stored_data_row(s0) {
                        return true;
                    }
                    self.is_internal_mode_row(s0, self.target)
                        && Some(index) != current
                        && !active_rows[index].iter().any(|l| self.changed(l))
                }).collect();
                let active_sub_zebra = active_sub_opt.as_ref().and_then(|(_, own_name, opt, _, _)| {
                    self.doc.as_ref().and_then(|doc| self.zebra_inline_meta(doc, own_name, opt, active_rows))
                });
                let heading_all_hidden = |start_li: usize, depth: usize| -> bool {
                    if !clean_mode {
                        return false;
                    }
                    let mut any_visible = false;
                    for l in &lines[(start_li + 1)..] {
                        match l {
                            Line::More | Line::Mode(_) => break,
                            Line::Heading { depth: d, .. } | Line::NoRecord { depth: d, .. } if *d <= depth => break,
                            Line::Row { depth: d, .. } | Line::Screen { depth: d, .. } if *d <= depth => break,
                            Line::Row { index, .. } => if !hidden_clean[*index] { any_visible = true; break; },
                            Line::Screen { .. } => { any_visible = true; break; }
                            _ => {}
                        }
                    }
                    !any_visible
                };
                let items_wrap_w = (ui.available_width() - 10.0).max(64.0);
                egui::ScrollArea::both().id_salt(("items_scroll", active_sub_opt.as_ref().map(|x| x.2.as_str()).unwrap_or(""))).auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_max_width(items_wrap_w);
                    if cross_active {
                        if let Some(ref mat) = cross_mat {
                            self.menu_cross_mode_matrix_ui(ui, mat, crate::pages::customize::CrossModeCtx { tab, gname, active_rows, current, moved, foreign }, &mut pick_item);
                        }
                        return;
                    }
                    let ui_spec_for_custom = self.schema.camera.ui.clone();
                    let custom_cache: std::cell::RefCell<std::collections::HashMap<usize, Option<CustomEntry>>> = Default::default();
                    let ensure_custom = |pos: usize| {
                        if !clean_mode || only_changed || custom_cache.borrow().contains_key(&pos) {
                            return;
                        }
                        let val = match items.get(pos) {
                            Some(Item::Line(li)) => detect_custom_entry(&lines, active_rows, &def_names, rec_media_iq.as_ref(), *li, ui_spec_for_custom.as_ref()),
                            _ => None,
                        };
                        custom_cache.borrow_mut().insert(pos, val);
                    };
                    let custom_edited_map: std::collections::HashMap<usize, bool> = if clean_mode && !only_changed {
                        let mut m = std::collections::HashMap::new();
                        for (pos_i, it) in items.iter().enumerate() {
                            if let Item::Line(li) = it {
                                if let Some(entry) = detect_custom_entry(&lines, active_rows, &def_names, rec_media_iq.as_ref(), *li, ui_spec_for_custom.as_ref()) {
                                    let end_li = entry.block.end_li();
                                    let ed = lines.get((*li + 1)..end_li.min(lines.len())).is_some_and(|slice| {
                                        slice.iter().any(|l| match l {
                                            Line::Row { index, .. } | Line::Screen { index, .. } => {
                                                active_rows.get(*index).is_some_and(|r| r.iter().any(|s| self.changed(s)))
                                            }
                                            _ => false,
                                        })
                                    }) || (0..active_rows.len()).any(|ri| {
                                        entry.block.contains_row(ri) && active_rows[ri].iter().any(|s| self.changed(s))
                                    }) || (matches!(entry.block, CustomBlock::ImageQuality(..))
                                        && rec_media_iq.as_ref().is_some_and(|rm| self.changed(rm)));
                                    m.insert(pos_i, ed);
                                }
                            }
                        }
                        m
                    } else {
                        std::collections::HashMap::new()
                    };
                    let custom_end_li = |pos: usize| -> Option<usize> {
                        ensure_custom(pos);
                        custom_cache.borrow().get(&pos)?.as_ref().map(|e| e.block.end_li())
                    };
                    let custom_take = |pos: usize| -> Option<CustomEntry> {
                        ensure_custom(pos);
                        custom_cache.borrow_mut().remove(&pos).flatten()
                    };
                    if let Some((is_lower, sv, rv, lv, ire_max)) = active_sub_zebra {
                        crate::pages::camera_panels::paint_zebra_ire_card(ui, is_lower, sv, rv, lv, ire_max);
                        ui.add_space(4.0);
                    }
                    let btn_font = egui::TextStyle::Button.resolve(ui.style());
                    let small_font = egui::TextStyle::Small.resolve(ui.style());
                    let row_h = ui.spacing().interact_size.y
                        .max(ui.fonts(|f| f.row_height(&btn_font)) + 2.0 * ui.spacing().button_padding.y);
                    // Share one Column 1 width across any primary `items` grids split by tables/panels in the same group
                    // so value columns always align vertically; rows under `More settings in this group` get their own
                    // grid and width so long hidden/internal names never push primary rows apart.
                    let avail_items_w = ui.available_width();
                    let more_col1_cap = (avail_items_w - 120.0).clamp(110.0, (avail_items_w * 0.48).clamp(110.0, 320.0));
                    let btn_pad_x = ui.spacing().button_padding.x * 2.0;
                    let gap_x = ui.spacing().item_spacing.x;
                    let measure_col1 = |from_pos: usize, to_pos: usize| -> f32 {
                        let mut min_w: f32 = 0.0;
                        let mut scan = from_pos;
                        while scan < to_pos {
                            if let Some(end_li) = custom_end_li(scan) {
                                if let Some(Some(entry)) = custom_cache.borrow().get(&scan) {
                                    let prefix = if custom_edited_map.get(&scan).copied().unwrap_or(false) {
                                        format!("{EDIT_MARK} {}", entry.label)
                                    } else {
                                        entry.label.clone()
                                    };
                                    let w = ROW_INDENT * entry.depth as f32
                                        + ui.fonts(|f| f.layout_no_wrap(prefix, btn_font.clone(), Color32::WHITE).size().x)
                                        + btn_pad_x
                                        + 4.0;
                                    min_w = min_w.max(w);
                                }
                                scan += 1;
                                while scan < to_pos {
                                    if let Some(Item::Line(next_li)) = items.get(scan) {
                                        if *next_li < end_li { scan += 1; continue; }
                                    }
                                    break;
                                }
                                continue;
                            }
                            match &items[scan] {
                                Item::Line(li) => match &lines[*li] {
                                    Line::NoRecord { label, depth, .. } if !self.is_memory_register_label(label) => {
                                        let w = ROW_INDENT * *depth as f32
                                            + ui.fonts(|f| f.layout_no_wrap(label.clone(), btn_font.clone(), Color32::WHITE).size().x)
                                            + btn_pad_x
                                            + gap_x
                                            + ui.fonts(|f| f.layout_no_wrap(menu_rows::CAMERA_ONLY.into(), small_font.clone(), Color32::WHITE).size().x)
                                            + 12.0;
                                        min_w = min_w.max(w);
                                    }
                                    Line::Heading { label, depth, .. } if !heading_all_hidden(*li, *depth) => {
                                        let w = ROW_INDENT * *depth as f32
                                            + ui.fonts(|f| f.layout_no_wrap(format!("⏷ {label}"), btn_font.clone(), Color32::WHITE).size().x)
                                            + 4.0;
                                        min_w = min_w.max(w);
                                    }
                                    Line::Row { index, depth } | Line::Screen { index, depth } if !hidden_clean[*index] => {
                                        let is_scr = matches!(lines[*li], Line::Screen { .. });
                                        let caret_has = (is_scr && (!clean_mode || self.expert_hidden_settings()))
                                            || menu_rows::own_row_fold_id(&lines, active_rows, *li).is_some_and(|_| !heading_all_hidden(*li, *depth));
                                        let s = &active_rows[*index][0];
                                        let title = if is_scr {
                                            menu_rows::with_words(s.row.last().map(String::as_str).unwrap_or(s.name.as_str()), s.row_words(s.row.len().saturating_sub(1)))
                                        } else {
                                            self.setting_title(s)
                                        };
                                        let caret_w = if caret_has { 12.0 + gap_x } else { 0.0 };
                                        let w = ROW_INDENT * *depth as f32
                                            + caret_w
                                            + ui.fonts(|f| f.layout_no_wrap(title, btn_font.clone(), Color32::WHITE).size().x)
                                            + btn_pad_x;
                                        min_w = min_w.max(w);
                                    }
                                    _ => {}
                                },
                                Item::Member(index, depth) if !hidden_clean[*index] => {
                                    let s = &active_rows[*index][0];
                                    let w = ROW_INDENT * *depth as f32
                                        + ui.fonts(|f| f.layout_no_wrap(self.setting_title(s), btn_font.clone(), Color32::WHITE).size().x)
                                        + btn_pad_x;
                                    min_w = min_w.max(w);
                                }
                                _ => {}
                            }
                            scan += 1;
                        }
                        min_w
                    };
                    let more_pos = items.iter().position(|it| matches!(it, Item::Line(li) if matches!(lines[*li], Line::More)));
                    let primary_col1_w = measure_col1(0, more_pos.unwrap_or(items.len()));
                    let more_col1_w = more_pos.map_or(primary_col1_w, |mp| measure_col1(mp + 1, items.len()).min(more_col1_cap));
                    let mut drew_mem_reg_row = false;
                    let mut pos = 0;
                    while pos < items.len() {
                        if matches!(items[pos], Item::Line(li) if matches!(lines[li], Line::More)) {
                            ui.add_space(6.0);
                            ui.label(RichText::new(menu_rows::MORE).strong().color(tone::weak(ui.visuals())))
                                .on_hover_text("Camset doesn't know which menu row shows these.");
                            pos += 1;
                            continue;
                        }
                        let mut end_pos = pos + 1;
                        while end_pos < items.len()
                            && !matches!(items[end_pos], Item::Line(li) if matches!(lines[li], Line::More))
                        {
                            end_pos += 1;
                        }
                        let in_more = more_pos.is_some_and(|mp| pos > mp);
                        let col1_min_w = if in_more { more_col1_w } else { primary_col1_w };
                        let col1_cap = if in_more { more_col1_cap } else { primary_col1_w.max(more_col1_cap) };
                        egui::Grid::new(("items", tab, gname, self.target, pos)).num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
                            let mut scan = pos;
                            while scan < end_pos {
                            if let Some(entry) = custom_take(scan) {
                                let edited = custom_edited_map.get(&scan).copied().unwrap_or(false);
                                let mut panel_ctx = MenuPanelCtx {
                                    tab, gname, active_rows, current, active_line, moved, editable, foreign,
                                    actions: &mut actions, fold: &mut fold, pick_item: &mut pick_item,
                                    pick_line: &mut pick_line, pick_norec: &mut pick_norec,
                                    pick_head: &mut pick_head,
                                    summary_row: Some(SummaryRowSpec { col1_min_w, col1_cap, row_h, edited }),
                                };
                                let end_li = self.render_custom_entry_ui(ui, entry, &lines, &mut panel_ctx);
                                scan += 1;
                                while scan < end_pos {
                                    if let Some(Item::Line(next_li)) = items.get(scan) {
                                        if *next_li < end_li { scan += 1; continue; }
                                    }
                                    break;
                                }
                                continue;
                            }
                            let item = &items[scan];
                            scan += 1;
                            // a screen's line draws its master's row (the rail's selection edits that record: its
                            // detail panel is the master's own edit path), and a screen's members draw as rows under it;
                            // an own row of the camera's menu with records under it draws its folding caret (`caret`)
                            let (index, depth, is_screen, caret, row_line_idx) = match item {
                                Item::Line(li) => {
                                    let line = &lines[*li];
                                    match line {
                                        Line::Mode(mode) => {
                                            ui.label(RichText::new(menu_rows::mode_words(mode)).strong().color(tone::weak(ui.visuals())))
                                                .on_hover_text(format!("The rows below are in the camera's menu in {mode} mode only"));
                                            ui.label("");
                                            ui.end_row();
                                            continue;
                                        }
                                        Line::More => {
                                            ui.label(RichText::new(menu_rows::MORE).strong().color(tone::weak(ui.visuals())))
                                                .on_hover_text("Camset doesn't know which menu row shows these.");
                                            ui.label("");
                                            ui.end_row();
                                            continue;
                                        }
                                        Line::NoRecord { label, depth, at } => {
                                            if self.is_memory_register_label(label) {
                                                ui.horizontal(|ui| {
                                                    ui.set_min_width(col1_min_w);
                                                    ui.set_max_width(col1_cap);
                                                    ui.add_space(ROW_INDENT * *depth as f32);
                                                    ui.label(RichText::new(label).strong())
                                                        .on_hover_text(format!("Opens {} side by side so you can adjust every slot item directly.", self.memories_title()));
                                                });
                                                if ui.button(format!("Open {} ›", self.memories_title()))
                                                    .on_hover_text(format!("Pull up {} and adjust every item per slot", self.memories_title()))
                                                    .clicked()
                                                {
                                                    self.cmp_mem.mem_bank = memories::MemBank::Dial;
                                                    self.cmp_mem.mem_cols = None;
                                                    self.cmp_mem.mem_selected_slot = None;
                                                    self.cmp_mem.mem_selected_slots = None;
                                                    self.view = View::Memories;
                                                    self.mode = Mode::Edit;
                                                    self.enter_memories_pane(ui.ctx());
                                                }
                                                ui.end_row();
                                                continue;
                                            }
                                            let selected_norec = self.item_no_record.as_ref().is_some_and(|(nl, nd, na)| nl == label && nd == depth && na == at);
                                            let nr = ui.horizontal(|ui| {
                                                ui.set_min_width(col1_min_w);
                                                ui.set_max_width(col1_cap);
                                                ui.add_space(ROW_INDENT * *depth as f32);
                                                let lbl_resp = ui.selectable_label(selected_norec, RichText::new(label).color(if selected_norec { tone::chosen_text(ui.visuals()) } else { tone::weak(ui.visuals()) }))
                                                    .on_hover_text(menu_rows::NO_RECORD_HOVER);
                                                let chip = egui::Frame::new().corner_radius(8.0).inner_margin(egui::Margin::symmetric(6, 1))
                                                    .fill(ui.visuals().widgets.inactive.bg_fill)
                                                    .show(ui, |ui| { ui.label(RichText::new(menu_rows::CAMERA_ONLY).small().color(tone::weak(ui.visuals()))); })
                                                    .response;
                                                chip.on_hover_text(menu_rows::NO_RECORD_HOVER);
                                                lbl_resp
                                            });
                                            let r = nr.inner;
                                            if r.clicked() {
                                                pick_norec = Some((label.clone(), *depth, *at));
                                                self.focus = Focus::Items;
                                            }
                                            if selected_norec && moved {
                                                r.scroll_to_me(None);
                                            }
                                            ui.label("");
                                            ui.end_row();
                                            continue;
                                        }
                                        Line::Heading { label, depth, path, at } => {
                                            if heading_all_hidden(*li, *depth) {
                                                continue;
                                            }
                                            // a row of the camera's menu that holds the settings under it: its caret
                                            // folds or shows them inline, the parent rows still around them
                                            let id = menu_rows::fold_id(path, at);
                                            let closed = self.folded.contains(&fold_key(&id));
                                            ui.horizontal(|ui| {
                                                ui.set_min_width(col1_min_w);
                                                ui.set_max_width(col1_cap);
                                                ui.add_space(ROW_INDENT * *depth as f32);
                                                let head = RichText::new(format!("{} {label}", if closed { "⏵" } else { "⏷" })).strong();
                                                // chosen by the keys (`item_head`): marked as a chosen row is
                                                let chosen = self.item_head.as_ref() == Some(&id);
                                                let head = if chosen { head.background_color(ui.visuals().selection.bg_fill) } else { head };
                                                let r = ui.add(egui::Label::new(head).sense(egui::Sense::click()))
                                                    .on_hover_text(if closed { "A row of the camera's menu that holds the settings under it: click to show them" } else { "A row of the camera's menu that holds the settings under it: click to fold them" });
                                                if r.clicked() {
                                                    fold = Some(id.clone());
                                                }
                                                if chosen && moved {
                                                    r.scroll_to_me(None);
                                                }
                                            });
                                            ui.label("");
                                            ui.end_row();
                                            continue;
                                        }
                                        Line::Row { index, depth } => (*index, *depth, false, menu_rows::own_row_fold_id(&lines, active_rows, *li).filter(|_| !heading_all_hidden(*li, *depth)), Some(*li)),
                                        Line::Screen { index, depth } => (*index, *depth, true, None, Some(*li)),
                                    }
                                }
                                Item::Pane(label, depth) => {
                                    // a rail entry of the screen above: the records its pane shows are the rows under it
                                    let pr = ui.horizontal(|ui| {
                                        ui.set_min_width(col1_min_w);
                                        ui.set_max_width(col1_cap);
                                        ui.add_space(ROW_INDENT * *depth as f32);
                                        ui.label(RichText::new(label).strong().color(tone::weak(ui.visuals())));
                                    });
                                    pr.response.on_hover_text("A left-column category of the screen above: choosing it on the camera shows these settings in its pane");
                                    ui.label("");
                                    ui.end_row();
                                    continue;
                                }
                                Item::Also(count, depth, id) => {
                                    // the screen's also-kept section: folded until opened (the one inversion of `folded`)
                                    let key = fold_key(id);
                                    let open = self.folded.contains(&key);
                                    let also_title = self.schema.camera.ui.as_ref()
                                        .and_then(|u| u.also_kept_label.as_deref())
                                        .unwrap_or(menu_rows::ALSO_KEPT);
                                    ui.horizontal(|ui| {
                                        ui.set_min_width(col1_min_w);
                                        ui.set_max_width(col1_cap);
                                        ui.add_space(ROW_INDENT * *depth as f32);
                                        let head = RichText::new(format!("{} {also_title} ({count})", if open { "⏷" } else { "⏵" })).strong().color(tone::weak(ui.visuals()));
                                        let r = ui.add(egui::Label::new(head).sense(egui::Sense::click()))
                                            .on_hover_text(if open { "Settings stored under this screen that do not appear in a left-column category: click to hide them" } else { "Settings stored under this screen that do not appear in a left-column category: click to show them" });
                                        if r.clicked() {
                                            also_toggle = Some(key.clone());
                                        }
                                    });
                                    ui.label("");
                                    ui.end_row();
                                    continue;
                                }
                                Item::Member(index, depth) => (*index, *depth, false, None, None),
                            };
                            if hidden_clean[index] {
                                let s = &active_rows[index][0];
                                if !drew_mem_reg_row && s.row.len() == 1 && self.is_memory_register_label(&s.row[0]) {
                                    drew_mem_reg_row = true;
                                    ui.horizontal(|ui| {
                                        ui.set_min_width(col1_min_w);
                                        ui.set_max_width(col1_cap);
                                        ui.label(RichText::new(&s.row[0]).strong())
                                            .on_hover_text(format!("Opens {} side by side so you can adjust every slot item directly.", self.memories_title()));
                                    });
                                    if ui.button(format!("Open {} ›", self.memories_title()))
                                        .on_hover_text(format!("Pull up {} and adjust every item per slot", self.memories_title()))
                                        .clicked()
                                    {
                                        self.cmp_mem.mem_bank = memories::MemBank::Dial;
                                        self.cmp_mem.mem_cols = None;
                                        self.cmp_mem.mem_selected_slot = None;
                                        self.cmp_mem.mem_selected_slots = None;
                                        self.view = View::Memories;
                                        self.mode = Mode::Edit;
                                        self.enter_memories_pane(ui.ctx());
                                    }
                                    ui.end_row();
                                }
                                continue;
                            }
                            let row = &active_rows[index];
                            let s = &row[0];
                            let selected = Some(index) == current && match (row_line_idx, active_line) {
                                (Some(li), Some(al)) => li == al,
                                _ => true,
                            };
                            let is_af_reg_master = self.is_af_registration_master_row(&active_rows[index][0]);
                            let edited = row.iter().any(|l| self.changed(l))
                                || (clean_mode && !self.expert_hidden_settings() && is_af_reg_master && self.af_registration_companion_changed(self.target));
                            // greyed on the camera as the menu shown stands for it (`grey`): dimmed, or as usual with
                            // the words beside it
                            let grey = self.grey(s, self.target, self.menu_shown().as_deref());
                            let inactive = grey.dim;
                            // a screen's row is named as the camera names it (its row's label, its icon's words), not
                            // as the definition names its master record
                            let mut name = RichText::new(if is_screen {
                                menu_rows::with_words(s.row.last().map(String::as_str).unwrap_or(s.name.as_str()), s.row_words(s.row.len().saturating_sub(1)))
                            } else {
                                self.setting_title(s)
                            });
                            if is_screen {
                                name = name.strong();
                            }
                            let shown_val = match self.wb_ctemp_inline_summary(self.target, s) {
                                Some(sum) => format!("{}  ({sum})", self.row_value(s)),
                                None => self.row_value(s),
                            };
                            let mut value = RichText::new(if edited { format!("{EDIT_MARK} {shown_val}") } else { shown_val });
                            if foreign && !selected { value = value.weak(); }
                            if edited {
                                let c = if selected {
                                    tone::chosen_text(ui.visuals())
                                } else {
                                    tone::edit(ui.visuals())
                                };
                                name = name.color(c).strong();
                                value = value.color(c).strong();
                            } else if inactive {
                                // a greyed row still reads when it is the selection: the selection's own text colour,
                                // not weak grey on the blue fill (which is hard to read)
                                if selected {
                                    let c = tone::chosen_text(ui.visuals());
                                    name = name.color(c);
                                    value = value.color(c);
                                } else {
                                    name = name.weak();
                                    value = value.weak();
                                }
                            }
                            let col3_grey_note = grey.note.as_deref().filter(|n| !n.contains("HDMI device"));
                            let full_title = name.text().to_string();
                            let r1_wrap = ui.allocate_ui_with_layout(
                                egui::vec2(col1_min_w, row_h),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.set_min_width(col1_min_w);
                                    ui.set_max_width(col1_cap);
                                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                                    if depth > 0 {
                                        ui.add_space(ROW_INDENT * depth as f32);
                                    }
                                    if is_screen && (!clean_mode || self.expert_hidden_settings()) {
                                        let sc_key = fold_key(&Self::screen_id(s));
                                        let open = self.folded.contains(&sc_key);
                                        let c = ui.add_sized(
                                            [12.0, row_h],
                                            egui::Label::new(RichText::new(if open { "⏷" } else { "⏵" })).sense(egui::Sense::click()),
                                        ).on_hover_text(if open { "Click to hide the screen panes and saved positions" } else { "Click to show the screen panes and saved positions" });
                                        if c.clicked() {
                                            also_toggle = Some(sc_key);
                                        }
                                    } else if let Some(id) = &caret {
                                        // an own row of the camera's menu holding the records it stores under it
                                        // (`caret` rows): its caret folds them inline, as a
                                        // heading's does, the parent rows still around them
                                        let closed = self.folded.contains(&fold_key(id));
                                        let c = ui.add_sized(
                                            [12.0, row_h],
                                            egui::Label::new(RichText::new(if closed { "⏵" } else { "⏷" })).sense(egui::Sense::click()),
                                        ).on_hover_text(if closed { "A camera menu row with nested settings underneath: click to show them" } else { "A camera menu row with nested settings underneath: click to fold them" });
                                        if c.clicked() {
                                            fold = Some(id.clone());
                                        }
                                    }
                                    ui.selectable_label(selected, name)
                                },
                            );
                            let r1 = r1_wrap.inner;
                            // where it sits on the camera ("On the camera: Pre-Capture Settings > Pre-Captr. Start Trigger")
                            let hover_parts: Vec<String> = [
                                Some(full_title).filter(|t| {
                                    ui.fonts(|f| f.layout_no_wrap(t.clone(), btn_font.clone(), Color32::WHITE).size().x) > col1_cap - btn_pad_x
                                }),
                                col3_grey_note.map(str::to_string),
                                menu_rows::place_words(s),
                            ].into_iter().flatten().collect();
                            let r1 = if hover_parts.is_empty() {
                                r1
                            } else {
                                r1.on_hover_text(hover_parts.join("\n\n"))
                            };
                            // the value is cut short at the panel's edge (in full on hover), never under the detail panel
                            let full = value.text().to_string();
                            let room = ui.available_width() - 2.0 * ui.spacing().button_padding.x;
                            let wide = ui.fonts(|f| f.layout_no_wrap(full.clone(), egui::TextStyle::Button.resolve(ui.style()), Color32::WHITE).size().x) > room + 0.5;
                            let drill = if active_sub_opt.is_none() && self.camera_layout() { self.drill_pages(s) } else { Vec::new() };
                            let mut drill_clicked = false;
                            let mut open_mem_row = false;
                            let show_open_mem = clean_mode && s.row.len() == 1 && self.is_memory_register_label(&s.row[0]);
                            let r2 = ui.allocate_ui_with_layout(
                                egui::vec2(ui.available_size_before_wrap().x, row_h),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                                    let r = if drill.is_empty() {
                                        ui.selectable_label(selected, value)
                                    } else {
                                        let r = ui.selectable_label(selected, value);
                                        let active_opt = self.row_value(s);
                                        let target_dp = drill.iter().find(|d| d.option == active_opt).unwrap_or(&drill[0]);
                                        let edited_sum: usize = drill.iter().map(|d| d.edited).sum();
                                        let btn_lbl = if edited_sum > 0 { format!("› ({edited_sum})") } else { "›".to_string() };
                                        if ui.small_button(btn_lbl)
                                            .on_hover_text(format!("Edit {} parameters ({} settings)", target_dp.option, target_dp.count))
                                            .clicked()
                                        {
                                            drill_clicked = true;
                                        }
                                        r
                                    };
                                    if show_open_mem
                                        && ui.small_button(format!("Open {} ›", self.memories_title()))
                                            .on_hover_text(format!("Pull up {} and adjust every item per slot", self.memories_title()))
                                            .clicked()
                                    {
                                        open_mem_row = true;
                                    }
                                    if let Some(note) = col3_grey_note {
                                        ui.label(RichText::new(note).small().color(tone::weak(ui.visuals())));
                                    }
                                    r
                                },
                            ).inner;
                            if open_mem_row {
                                self.cmp_mem.mem_bank = memories::MemBank::Dial;
                                self.cmp_mem.mem_cols = None;
                                self.cmp_mem.mem_selected_slot = None;
                                self.cmp_mem.mem_selected_slots = None;
                                self.view = View::Memories;
                                self.mode = Mode::Edit;
                                self.enter_memories_pane(ui.ctx());
                            }
                            if drill_clicked {
                                let active_opt = self.row_value(s);
                                let target_opt = drill.iter().find(|d| d.option == active_opt).unwrap_or(&drill[0]).option.clone();
                                next_sub = Some(Some(GroupSubView::OptionPage {
                                    tab: tab.to_string(),
                                    group: gname.clone(),
                                    owner_key: s.key.clone(),
                                    owner_name: s.name.clone(),
                                    option: target_opt,
                                }));
                                self.item_key = None;
                            }
                            // a number with no name yet says why on hover, after the full text when that is cut short
                            let why = self.doc.as_ref().and_then(|d| self.unnamed_why(s, d.value(self.target, s.slot())));
                            let r2 = match (wide, why) {
                                (true, Some(w)) => r2.on_hover_text(format!("{full}\n\n{w}")),
                                (true, None) => r2.on_hover_text(full),
                                (false, Some(w)) => r2.on_hover_text(w),
                                (false, None) => r2,
                            };
                            self.mymenu_context(&r1, s, &mut actions);
                            self.mymenu_context(&r2, s, &mut actions);
                            if r1.clicked() || r2.clicked() {
                                pick_item = Some((s.name.clone(), s.key.clone()));
                                pick_line = row_line_idx;
                                self.focus = Focus::Items;
                            }
                            if selected && moved {
                                r1.scroll_to_me(None);
                            }
                            ui.end_row();
                            }
                        });
                        pos = end_pos;
                    }
                    if let Some((own_key, own_name, chosen_opt, _, _)) = &active_sub_opt {
                        if !only_changed {
                            if let Some(own) = self.find_owner_in(rows, own_key, own_name) {
                                if let Some(fam) = self.schema.camera.families.iter().find(|f| f.copy_reset && f.owner_row == own.row) {
                                    let is_slot = self.schema.settings.iter().any(|s| {
                                        s.group.starts_with(&fam.prefix) && fam.column_title(&s.group) == *chosen_opt
                                    });
                                    if is_slot {
                                        ui.add_space(6.0);
                                        ui.separator();
                                        self.pp_copy_reset_ui(ui, rows, own, chosen_opt, editable, ("center_pp", own.key.as_str()), &mut actions);
                                    }
                                }
                            }
                        }
                    }
                    // dead code clean: zero extra borrow issues!
                });
            });
                });
            let normalize_in_group_pick = |app: &App, name: String, key: String| -> (String, String) {
                if active_rows.iter().any(|r| r[0].key == key && r[0].name == name) {
                    return (name, key);
                }
                if let Some(m) = app.menu_shown() {
                    if let Some(i) = app.index_of_key(&key) {
                        let shown = app.listed_record(&app.schema.settings[i], app.target, &m);
                        return (shown.name, shown.key);
                    }
                }
                (name, key)
            };
            if let Some((name, key)) = pick_item {
                let (rname, rkey) = normalize_in_group_pick(self, name, key);
                self.select(None, self.group.clone(), Some((&rname, &rkey)));
                self.item_line = pick_line;
            } else if let Some((name, key)) = detail_card_pick {
                let (rname, rkey) = normalize_in_group_pick(self, name, key);
                self.select(None, self.group.clone(), Some((&rname, &rkey)));
            }
            if let Some(norec) = pick_norec {
                self.select(None, self.group.clone(), None);
                self.item_no_record = Some(norec);
            }
            if let Some(h) = pick_head {
                self.select(None, self.group.clone(), None);
                self.item_head = Some(h);
                self.focus = Focus::Items;
            }
            if open_ftp_view {
                self.item_strip = None;
                self.items_has_grid_row.set(false);
                self.view = View::Ftp;
                self.focus = Focus::Tabs;
            }
            self.apply_pending_cross_jump();
            if let Some(path) = fold {
                let fold_ids = self.heading_fold_ids(&lines, active_rows, &path);
                let keys: Vec<String> = fold_ids.iter().map(|fid| fold_key(fid)).collect();
                let was_folded = keys.iter().all(|k| self.folded.contains(k));
                if was_folded {
                    for k in &keys {
                        self.folded.remove(k);
                    }
                } else {
                    for k in keys {
                        self.folded.insert(k);
                    }
                    // the row chosen goes out of sight with it: the nearest row still shown is chosen instead
                    let hidden = menu_rows::hidden(&lines, active_rows, |p| self.folded.contains(&fold_key(p)));
                    let shown: Vec<(usize, usize)> = lines.iter().enumerate().zip(&hidden).filter_map(|((at, l), h)| match l { Line::Row { index, .. } | Line::Screen { index, .. } if !h => Some((at, *index)), _ => None }).collect();
                    let folded_sel_line = active_line.filter(|&al| hidden[al]);
                    let still_shown = folded_sel_line.is_none() && current.is_some_and(|cur| shown.iter().any(|&(_, idx)| idx == cur));
                    let at = folded_sel_line.or_else(|| (!still_shown).then(|| lines.iter().position(|l| matches!(l, Line::Row { index, .. } | Line::Screen { index, .. } if Some(*index) == current))).flatten());
                    if let Some(at) = at.filter(|&a| hidden[a]) {
                        let near = shown.iter().find(|(a, _)| *a > at).or(shown.iter().rev().find(|(a, _)| *a < at));
                        match near {
                            Some(&(near_li, i)) => {
                                self.select(None, self.group.clone(), Some((&active_rows[i][0].name, &active_rows[i][0].key)));
                                self.item_line = Some(near_li);
                            }
                            // none left shown: the row of the camera's menu just folded
                            None => {
                                self.select(None, self.group.clone(), None);
                                self.item_head = Some(path.clone());
                            }
                        }
                    }
                }
                // a fold by a click on the row: kept for the next start, as one by the keys is
                self.remember_folds();
            }
            if let Some(key) = also_toggle {
                // a screen's also-kept section: open while `folded` holds its key (the one inversion), so a click
                // takes it out to hide the rows and puts it in to show them
                if !self.folded.remove(&key) {
                    self.folded.insert(key);
                }
                self.remember_folds();
            }
            if let Some(collapse) = fold_every {
                self.fold_all(collapse);
            }
            if let Some(sv) = next_sub {
                self.nav_record_before_change();
                self.sub_view = sv;
            }
        }
        if let Some(g) = pick_group {
            self.nav_record_before_change();
            self.sub_view = None;
            self.item_strip = None;
            self.items_has_grid_row.set(false);
            self.select(None, Some(g), None);
            self.focus = Focus::Groups;
        }
        actions
    }

    /// Collapse all (`collapse`) or expand all, by the buttons or by Cmd/Ctrl+Shift+↑ / ↓ (`KEY_COLLAPSE_ALL`,
    /// `KEY_EXPAND_ALL`), the page's alike: in Compare its tabs and groups, as its Collapse all and Expand all have always
    /// done; in a tab of Edit the camera's rows that hold others in the group shown (the group column picks one group at a
    /// time; the Menu's entries are pages, not folds), or a family group's table; on the exposure page its "What decides"
    /// sections, on the record map its records' bytes (`head_fold`), on the Memories page its groups (`mem_closed`). A row
    /// chosen that a fold hides gives way to the nearest row still shown, as a click on its heading does, or to none where
    /// every row is under a folded one. The rule: every foldable group of the view in front, as on the page.
    pub(crate) fn fold_all(&mut self, collapse: bool) {
        match (self.mode, self.view.clone()) {
            (Mode::Compare, _) if !self.cmp_mem.compare_records => {
                if collapse {
                    let rows = self.compare_rows(self.compare_menu().as_deref(), &self.compare_key(), &self.search);
                    let mut group_slice: Vec<crate::pages::compare::Row> = Vec::new();
                    let mut last_tg: Option<(String, String)> = None;
                    let ui_ref = self.schema.camera.ui.as_ref();
                    fn flush_subs(
                        closed: &mut std::collections::HashSet<(String, String)>,
                        slice: &mut Vec<crate::pages::compare::Row>,
                        tg: Option<(String, String)>,
                        ui_spec: Option<&camset_editor::schema::CameraUi>,
                    ) {
                        if let Some((t, g)) = tg.filter(|(_, g)| !g.is_empty()) {
                            for sub in App::resolve_rows_sub_sections(slice, ui_spec).into_iter().flatten() {
                                closed.insert((t.clone(), format!("{g}\0{sub}")));
                            }
                        }
                        slice.clear();
                    }
                    for row in rows.iter() {
                        let (t, g, _) = row;
                        self.cmp_mem.matrix_closed.insert((t.clone(), String::new()));
                        if !g.is_empty() {
                            self.cmp_mem.matrix_closed.insert((t.clone(), g.clone()));
                        }
                        let cur_tg = (t.clone(), g.clone());
                        if last_tg.as_ref() != Some(&cur_tg) {
                            flush_subs(&mut self.cmp_mem.matrix_closed, &mut group_slice, last_tg.replace(cur_tg), ui_ref);
                        }
                        group_slice.push(row.clone());
                    }
                    flush_subs(&mut self.cmp_mem.matrix_closed, &mut group_slice, last_tg, ui_ref);
                } else {
                    self.cmp_mem.matrix_closed.clear();
                }
            }
            (Mode::Edit, View::Tab(tab)) => {
                let groups = self.tab_groups_shared(&tab);
                let Some((gname, family, rows)) = groups.iter().find(|(n, _, _)| Some(n) == self.group.as_ref()).or(groups.first()) else { return };
                // a family's table (standalone in flat list, or drilled in via "Compare all in table"): its one collapsing header
                if *family || matches!(&self.sub_view, Some(GroupSubView::FamilyTable { tab: t, group: g, .. }) if t == &tab && g == gname) {
                    self.head_fold = Some(collapse);
                    return;
                }
                let sub_rows_opt = if let Some(GroupSubView::OptionPage { tab: t, group: g, owner_key, owner_name, option }) = &self.sub_view {
                    if t == &tab && g == gname {
                        self.find_owner_in(rows, owner_key, owner_name)
                            .map(|own| self.option_page_rows(rows, own, option))
                    } else {
                        None
                    }
                } else {
                    None
                };
                let active_rows: &[Vec<Setting>] = sub_rows_opt.as_deref().unwrap_or(rows.as_slice());
                let lines = if sub_rows_opt.is_some() {
                    std::rc::Rc::new(self.option_page_lines(active_rows))
                } else {
                    self.cached_view_lines(&tab, gname, active_rows)
                };
                let clean_mode = !self.prefs.flat_list;
                let ui_spec = self.schema.camera.ui.as_ref();
                for (li, l) in lines.iter().enumerate() {
                    // a camera row that holds others: a heading over its rows, or an own row over the records it
                    // stores under it (`own_row_fold_id`). A screen's also-kept section folds the other way round
                    // (`folded` holds it OPEN), so collapsing takes its key and expanding puts it in.
                    let (ins, rem): (Vec<Vec<String>>, Vec<Vec<String>>) = match l {
                        Line::Heading { path, at, .. } => {
                            let id = menu_rows::fold_id(path, at);
                            if collapse { (vec![id], Vec::new()) } else { (Vec::new(), vec![id]) }
                        }
                        Line::Row { index, depth } => {
                            let mut ids: Vec<Vec<String>> = menu_rows::own_row_fold_id(&lines, active_rows, li).into_iter().collect();
                            if clean_mode && !self.only_changed && *depth == 0
                                && crate::pages::image_quality::single_slot_image_quality_block(&lines, active_rows, li, ui_spec).is_some()
                            {
                                let iq_lbl = ui_spec.and_then(|u| u.image_quality.as_ref()).and_then(|q| q.heading.as_deref()).unwrap_or("Image Quality");
                                ids.push(menu_rows::fold_id(&[iq_lbl.into()], &active_rows[*index][0].row_at));
                            }
                            if collapse { (ids, Vec::new()) } else { (Vec::new(), ids) }
                        }
                        Line::Screen { index, .. } => {
                            let s = &active_rows[*index][0];
                            let ids = vec![Self::screen_id(s), Self::also_id(s)];
                            if collapse { (Vec::new(), ids) } else { (ids, Vec::new()) }
                        }
                        _ => (Vec::new(), Vec::new()),
                    };
                    for id in ins {
                        self.folded.insert(Self::fold_key(&tab, gname, &id));
                    }
                    for id in rem {
                        self.folded.remove(&Self::fold_key(&tab, gname, &id));
                    }
                }
                // the whole group's folds changed at once: kept for the next start, as one by a click is
                self.remember_folds();
                let hidden = menu_rows::hidden(&lines, active_rows, |p| self.folded.contains(&Self::fold_key(&tab, gname, p)));
                let cur = Self::pick_row(active_rows, self.item.as_ref(), self.item_key.as_ref());
                if self.item_line.is_some_and(|li| li >= lines.len() || hidden[li]) {
                    self.item_line = None;
                }
                let cur_still_shown = cur.is_some_and(|c| {
                    lines.iter().enumerate().any(|(a, l)| !hidden[a] && matches!(l, Line::Row { index, .. } | Line::Screen { index, .. } if *index == c))
                });
                if !cur_still_shown {
                if let Some(at) = lines.iter().position(|l| matches!(l, Line::Row { index, .. } | Line::Screen { index, .. } if Some(*index) == cur)).filter(|&a| hidden[a]) {
                    let shown = |a: &usize| !hidden[*a] && matches!(lines[*a], Line::Row { .. } | Line::Screen { .. });
                    let near = (0..at).rev().find(shown).or_else(|| (at..lines.len()).find(shown));
                    let row = near.and_then(|a| match lines[a] { Line::Row { index, .. } | Line::Screen { index, .. } => Some(active_rows[index][0].clone()), _ => None });
                    self.select(None, Some(gname.clone()), row.as_ref().map(|s| (s.name.as_str(), s.key.as_str())));
                    self.item_line = near;
                    // none left shown: the row of the camera's menu, still shown, that holds it, so the keys have somewhere to be
                    if row.is_none() {
                        self.item_head = (0..at).rev().find_map(|a| match &lines[a] { Line::Heading { path, at: places, .. } if !hidden[a] => Some(menu_rows::fold_id(path, places)), _ => None });
                    }
                }
                }
            }
            (Mode::Edit, View::Records) => self.head_fold = Some(collapse),
            // the Memories page's groups, those the search shows
            (Mode::Edit, View::Memories) => {
                if collapse {
                    let groups: Vec<String> = self.matrix_rows_shared(&self.search, None).iter().filter(|r| r.2[0].in_sets).map(|(t, g, _)| format!("{t} > {g}")).collect();
                    self.cmp_mem.mem_closed.extend(groups);
                } else {
                    self.cmp_mem.mem_closed.clear();
                }
            }
            (Mode::Edit, View::All) => {
                self.detail_nav.inline_fold_cmd.set(Some(!collapse));
                let groups = self.all_edit_groups_shared();
                if collapse {
                    for g in groups.iter() {
                        self.all_closed.insert((g.tab.clone(), String::new()));
                        self.all_closed.insert((g.tab.clone(), g.group.clone()));
                        let lead_refs: Vec<&Setting> = g.rows.iter().map(|r| &r[0]).collect();
                        for sub in Self::resolve_group_sub_sections(&g.group, &lead_refs, self.schema.camera.ui.as_ref()).into_iter().flatten() {
                            self.all_closed.insert((g.tab.clone(), format!("{}\0{sub}", g.group)));
                        }
                        if self.camera_layout() {
                            let lines = self.cached_view_lines(&g.tab, &g.group, &g.group_rows);
                            for l in lines.iter() {
                                if let Line::Heading { path, at, .. } = l {
                                    self.all_closed.insert((g.tab.clone(), format!("{}\0{}", g.group, menu_rows::fold_id(path, at).join("/"))));
                                }
                            }
                        }
                    }
                    if self.all_head.is_none() {
                        let active_tab = groups.iter().find(|g| {
                            g.rows.iter().any(|r| {
                                self.item_key.as_deref().is_some_and(|k| r[0].key == k)
                                    || (Some(&g.group) == self.group.as_ref() && self.item.as_ref() == Some(&r[0].name))
                            })
                        }).or_else(|| groups.first()).map(|g| g.tab.clone());
                        if let Some(t) = active_tab {
                            self.all_head = Some((t, String::new()));
                            self.item = None;
                            self.item_key = None;
                            self.all_scroll_to = true;
                        }
                    }
                } else {
                    self.all_closed.clear();
                }
            }
            _ => {}
        }
    }

    /// Edit mode's `All settings` view (`View::All`): a continuous virtualized scrollable list of every setting
    /// across all tabs under collapsible Tab and Group headings, paired with the right `Detail` inspector pane.
    pub(crate) fn all_settings_view(&mut self, ui: &mut egui::Ui) -> Vec<Action> {
        enum AllDisplayItem {
            TabHead { tab: String, count: usize, edited: usize },
            GroupHead { tab: String, group: String, num: Option<usize>, count: usize, edited: usize },
            SubHead { tab: String, group: String, sub: String, sub_key: String, depth: usize, count: usize, edited: usize },
            Custom { gi: usize, fold_id: Vec<String>, label: String, edited: bool, start_li: usize, end_li: usize },
            GroupRow { gi: usize, row_idx: usize, line_idx: usize, depth: usize },
            NoRecord { gi: usize, label: String, depth: usize, at: i64 },
            Row { gi: usize, ri: usize, in_sub: bool },
        }

        let mut actions = Vec::new();
        let groups = self.all_edit_groups_shared();
        let group_has_edit: Vec<bool> = groups.iter().map(|g| g.group_rows.iter().flatten().any(|s| self.changed(s))).collect();
        let camera_layout = self.camera_layout();
        let camera_md_mode = camera_layout && self.search.trim().is_empty() && !self.only_changed;
        let rec_media_iq = if camera_md_mode { self.cached_rec_media_iq() } else { None };
        let hide_clean = camera_md_mode && !self.expert_hidden_settings();
        let row_edited: Vec<Vec<bool>> = groups
            .iter()
            .enumerate()
            .map(|(gi, g)| {
                let any_grp = group_has_edit[gi];
                let firsts: Vec<&Setting> = if any_grp && camera_layout {
                    g.group_rows.iter().map(|r| &r[0]).collect()
                } else {
                    Vec::new()
                };
                g.rows
                    .iter()
                    .map(|r| {
                        r.iter().any(|s| self.changed(s))
                            || (any_grp
                                && camera_layout
                                && menu_rows::sub_choices(&r[0], firsts.iter().copied()).into_iter().any(|(sub, _)| {
                                    g.group_rows.iter().find(|gr| gr[0].key == sub.key).into_iter().flatten().any(|s| self.changed(s))
                                }))
                    })
                    .collect()
            })
            .collect();

        let total_rows: usize = groups.iter().map(|g| g.rows.len()).sum();
        let mut tab_tally: std::collections::HashMap<String, (usize, usize)> = Default::default();
        for (gi, g) in groups.iter().enumerate() {
            let e_cnt = row_edited[gi].iter().filter(|&&e| e).count();
            let entry = tab_tally.entry(g.tab.clone()).or_default();
            entry.0 += g.rows.len();
            entry.1 += e_cnt;
        }
        let group_def_names: Vec<Vec<String>> = if camera_md_mode {
            groups
                .iter()
                .map(|g| g.group_rows.iter().map(|r| self.def_of(&r[0]).name.clone()).collect())
                .collect()
        } else {
            Vec::new()
        };
        let group_lines_cache: Vec<Option<std::rc::Rc<Vec<Line>>>> = if camera_md_mode {
            groups
                .iter()
                .map(|g| Some(self.cached_view_lines(&g.tab, &g.group, &g.group_rows)))
                .collect()
        } else {
            Vec::new()
        };

        let mut display = Vec::new();
        let mut last_tab = String::new();
        let mut grp_num_in_tab = 0usize;
        for (gi, g) in groups.iter().enumerate() {
            if g.tab != last_tab {
                let (tc, te) = tab_tally.get(&g.tab).copied().unwrap_or_default();
                display.push(AllDisplayItem::TabHead { tab: g.tab.clone(), count: tc, edited: te });
                last_tab = g.tab.clone();
                grp_num_in_tab = 0;
            }
            let is_cam_tab = camera_layout && self.schema.tabs.iter().any(|t| t == &g.tab);
            let g_num = if is_cam_tab {
                grp_num_in_tab += 1;
                Some(grp_num_in_tab)
            } else {
                None
            };
            if self.all_closed.contains(&(g.tab.clone(), String::new())) {
                continue;
            }
            let gc = g.rows.len();
            let ge = row_edited[gi].iter().filter(|&&e| e).count();
            display.push(AllDisplayItem::GroupHead { tab: g.tab.clone(), group: g.group.clone(), num: g_num, count: gc, edited: ge });
            if self.all_closed.contains(&(g.tab.clone(), g.group.clone())) {
                continue;
            }
            if camera_md_mode {
                let lines = group_lines_cache[gi].as_ref().unwrap();
                let def_names = &group_def_names[gi];
                let row_clean_hidden = |ri: usize| -> bool {
                    if !hide_clean {
                        return false;
                    }
                    let s0 = &g.group_rows[ri][0];
                    self.is_af_registration_stored_data_row(s0)
                        || (self.is_internal_mode_row(s0, self.target)
                            && self.item_key.as_deref() != Some(s0.key.as_str())
                            && !g.group_rows[ri].iter().any(|l| self.changed(l)))
                };
                let mut closed_depths: Vec<usize> = Vec::new();
                let mut li = 0usize;
                while li < lines.len() {
                    let cur_depth = match &lines[li] {
                        Line::Heading { depth, .. }
                        | Line::NoRecord { depth, .. }
                        | Line::Row { depth, .. }
                        | Line::Screen { depth, .. } => *depth,
                        Line::More | Line::Mode(_) => 0,
                    };
                    while let Some(&cd) = closed_depths.last() {
                        if matches!(lines[li], Line::More | Line::Mode(_)) || cur_depth <= cd {
                            closed_depths.pop();
                        } else {
                            break;
                        }
                    }
                    if !closed_depths.is_empty() {
                        li += 1;
                        continue;
                    }
                    if let Some(entry) = detect_custom_entry(lines, &g.group_rows, def_names, rec_media_iq.as_ref(), li, self.schema.camera.ui.as_ref()) {
                        let end_li = entry.block.end_li();
                        let ed = lines.get((li + 1)..end_li.min(lines.len())).is_some_and(|slice| {
                            slice.iter().any(|l| match l {
                                Line::Row { index, .. } | Line::Screen { index, .. } => {
                                    g.group_rows.get(*index).is_some_and(|r| r.iter().any(|s| self.changed(s)))
                                }
                                _ => false,
                            })
                        }) || (0..g.group_rows.len()).any(|ri| {
                            entry.block.contains_row(ri) && g.group_rows[ri].iter().any(|s| self.changed(s))
                        }) || (matches!(entry.block, CustomBlock::ImageQuality(..))
                            && rec_media_iq.as_ref().is_some_and(|rm| self.changed(rm)));
                        display.push(AllDisplayItem::Custom {
                            gi,
                            fold_id: menu_rows::fold_id(&entry.path, &entry.at),
                            label: entry.label,
                            edited: ed,
                            start_li: li,
                            end_li,
                        });
                        li = end_li.max(li + 1);
                        continue;
                    }
                    match &lines[li] {
                        Line::Heading { label, path, at, depth, .. } => {
                            let mut sub_count = 0usize;
                            let mut sub_edited = 0usize;
                            for nl in &lines[(li + 1)..] {
                                match nl {
                                    Line::More | Line::Mode(_) => break,
                                    Line::Heading { depth: d, .. } | Line::NoRecord { depth: d, .. } | Line::Row { depth: d, .. } | Line::Screen { depth: d, .. } if *d <= *depth => break,
                                    Line::Row { index, .. } => {
                                        if !row_clean_hidden(*index) {
                                            sub_count += 1;
                                            if g.group_rows[*index].iter().any(|s| self.changed(s)) {
                                                sub_edited += 1;
                                            }
                                        }
                                    }
                                    Line::Screen { index, .. } => {
                                        sub_count += 1;
                                        if g.group_rows[*index].iter().any(|s| self.changed(s)) {
                                            sub_edited += 1;
                                        }
                                    }
                                    _ => {}
                                }
                            }
                            if sub_count > 0 {
                                let sub_key = menu_rows::fold_id(path, at).join("/");
                                let is_closed = self.all_closed.contains(&(g.tab.clone(), format!("{}\0{sub_key}", g.group)));
                                display.push(AllDisplayItem::SubHead {
                                    tab: g.tab.clone(),
                                    group: g.group.clone(),
                                    sub: label.clone(),
                                    sub_key,
                                    depth: *depth,
                                    count: sub_count,
                                    edited: sub_edited,
                                });
                                if is_closed {
                                    closed_depths.push(*depth);
                                }
                            } else if hide_clean {
                                closed_depths.push(*depth);
                            }
                        }
                        Line::Row { index, depth } | Line::Screen { index, depth } => {
                            if !row_clean_hidden(*index) {
                                display.push(AllDisplayItem::GroupRow {
                                    gi,
                                    row_idx: *index,
                                    line_idx: li,
                                    depth: *depth,
                                });
                            }
                        }
                        Line::NoRecord { label, depth, at } if self.prefs.show_no_record && !self.is_memory_register_label(label) => {
                            display.push(AllDisplayItem::NoRecord {
                                gi,
                                label: label.clone(),
                                depth: *depth,
                                at: *at,
                            });
                        }
                        _ => {}
                    }
                    li += 1;
                }
                continue;
            }
            let lead_refs: Vec<&Setting> = g.rows.iter().map(|r| &r[0]).collect();
            let group_subs = Self::resolve_group_sub_sections(&g.group, &lead_refs, self.schema.camera.ui.as_ref());
            let mut sub_tally: std::collections::HashMap<&str, (usize, usize)> = Default::default();
            for (ri, sub_opt) in group_subs.iter().enumerate() {
                if let Some(sub) = sub_opt.as_deref() {
                    let e = sub_tally.entry(sub).or_default();
                    e.0 += 1;
                    e.1 += usize::from(row_edited[gi][ri]);
                }
            }
            let mut last_sub = String::new();
            for (ri, sub_opt) in group_subs.iter().enumerate() {
                if let Some(sub) = sub_opt.as_deref() {
                    if sub != last_sub {
                        let (sc, se) = sub_tally.get(sub).copied().unwrap_or_default();
                        display.push(AllDisplayItem::SubHead {
                            tab: g.tab.clone(),
                            group: g.group.clone(),
                            sub: sub.to_string(),
                            sub_key: sub.to_string(),
                            depth: 0,
                            count: sc,
                            edited: se,
                        });
                        last_sub = sub.to_string();
                    }
                    if self.all_closed.contains(&(g.tab.clone(), format!("{}\0{sub}", g.group))) {
                        continue;
                    }
                    display.push(AllDisplayItem::Row { gi, ri, in_sub: true });
                } else {
                    last_sub.clear();
                    display.push(AllDisplayItem::Row { gi, ri, in_sub: false });
                }
            }
        }

        let ui_spec_for_owns = self.schema.camera.ui.clone();
        let custom_owns_key = |gi: usize, start_li: usize, end_li: usize, key: &str| -> bool {
            let g = &groups[gi];
            let Some(lines) = group_lines_cache.get(gi).and_then(|o| o.as_ref()) else {
                return false;
            };
            let in_slice = lines.get((start_li + 1)..end_li.min(lines.len())).is_some_and(|sl| {
                sl.iter().any(|l| match l {
                    Line::Row { index, .. } | Line::Screen { index, .. } => {
                        g.group_rows.get(*index).is_some_and(|r| r.iter().any(|s| s.key == key))
                    }
                    _ => false,
                })
            });
            if in_slice {
                return true;
            }
            if let Some(entry) = detect_custom_entry(lines, &g.group_rows, &group_def_names[gi], rec_media_iq.as_ref(), start_li, ui_spec_for_owns.as_ref()) {
                if (0..g.group_rows.len()).any(|ri| entry.block.contains_row(ri) && g.group_rows[ri].iter().any(|s| s.key == key)) {
                    return true;
                }
                if matches!(entry.block, CustomBlock::ImageQuality(..)) && rec_media_iq.as_ref().is_some_and(|rm| rm.key == key) {
                    return true;
                }
            }
            false
        };

        let find_sel = |all_head: &Option<(String, String)>,
                        item_head: &Option<Vec<String>>,
                        item_no_record: &Option<(String, usize, i64)>,
                        item_key: &Option<String>,
                        item: &Option<String>,
                        group: &Option<String>|
         -> Option<usize> {
            if all_head.is_some() {
                return display.iter().position(|it| match (it, all_head) {
                    (AllDisplayItem::TabHead { tab, .. }, Some((ht, hg))) => hg.is_empty() && tab == ht,
                    (AllDisplayItem::GroupHead { tab, group: gg, .. }, Some((ht, hg))) => tab == ht && gg == hg,
                    (AllDisplayItem::SubHead { tab, group: gg, sub_key, .. }, Some((ht, hg))) => tab == ht && format!("{gg}\0{sub_key}") == *hg,
                    _ => false,
                });
            }
            if let Some(ih) = item_head.as_ref() {
                if let Some(pos) = display.iter().position(|it| {
                    matches!(it, AllDisplayItem::Custom { gi, fold_id, .. } if fold_id == ih && group.as_ref().is_none_or(|gn| gn == &groups[*gi].group))
                }) {
                    return Some(pos);
                }
            }
            if let Some((nl, nd, na)) = item_no_record.as_ref() {
                if let Some(pos) = display.iter().position(|it| {
                    matches!(it, AllDisplayItem::NoRecord { gi, label, depth, at } if label == nl && depth == nd && at == na && group.as_ref().is_none_or(|gn| gn == &groups[*gi].group))
                }) {
                    return Some(pos);
                }
            }
            let row_match = |it: &AllDisplayItem, match_grp: bool| -> bool {
                match it {
                    AllDisplayItem::GroupRow { gi, row_idx, .. } => {
                        let g = &groups[*gi];
                        let s = &g.group_rows[*row_idx][0];
                        (!match_grp || group.as_ref() == Some(&g.group))
                            && (item_key.as_deref().is_some_and(|k| s.key == k)
                                || (item_key.is_none() && group.as_ref() == Some(&g.group) && item.as_ref() == Some(&s.name)))
                    }
                    AllDisplayItem::Row { gi, ri, .. } => {
                        let g = &groups[*gi];
                        let s = &g.rows[*ri][0];
                        (!match_grp || group.as_ref() == Some(&g.group))
                            && (item_key.as_deref().is_some_and(|k| s.key == k)
                                || (item_key.is_none() && group.as_ref() == Some(&g.group) && item.as_ref() == Some(&s.name)))
                    }
                    _ => false,
                }
            };
            if let Some(pos) = display.iter().position(|it| row_match(it, true)) {
                return Some(pos);
            }
            if let Some(pos) = display.iter().position(|it| row_match(it, false)) {
                return Some(pos);
            }
            if camera_md_mode {
                if let Some(k) = item_key.as_deref() {
                    if let Some(pos) = display.iter().position(|it| match it {
                        AllDisplayItem::Custom { gi, start_li, end_li, .. } => {
                            group.as_ref().is_none_or(|gn| gn == &groups[*gi].group) && custom_owns_key(*gi, *start_li, *end_li, k)
                        }
                        _ => false,
                    }) {
                        return Some(pos);
                    }
                    return display.iter().position(|it| match it {
                        AllDisplayItem::Custom { gi, start_li, end_li, .. } => custom_owns_key(*gi, *start_li, *end_li, k),
                        _ => false,
                    });
                }
            }
            None
        };

        let mut scroll_to = std::mem::take(&mut self.all_scroll_to);
        if self.all_nav_y != 0 && !display.is_empty() {
            let step = std::mem::take(&mut self.all_nav_y);
            let cur_pos = find_sel(&self.all_head, &self.item_head, &self.item_no_record, &self.item_key, &self.item, &self.group);
            let to = match step {
                i32::MIN => 0,
                i32::MAX => display.len() - 1,
                1 if cur_pos == Some(display.len() - 1) => 0,
                -1 if cur_pos == Some(0) => display.len() - 1,
                d => match cur_pos {
                    Some(p) => (p as i64 + d as i64).clamp(0, (display.len() - 1) as i64) as usize,
                    None => if d < 0 { display.len() - 1 } else { 0 },
                },
            };
            match &display[to] {
                AllDisplayItem::TabHead { tab, .. } => {
                    self.all_head = Some((tab.clone(), String::new()));
                    self.item = None;
                    self.item_key = None;
                    self.item_head = None;
                    self.item_no_record = None;
                }
                AllDisplayItem::GroupHead { tab, group, .. } => {
                    self.all_head = Some((tab.clone(), group.clone()));
                    self.item = None;
                    self.item_key = None;
                    self.item_head = None;
                    self.item_no_record = None;
                }
                AllDisplayItem::SubHead { tab, group, sub_key, .. } => {
                    self.all_head = Some((tab.clone(), format!("{group}\0{sub_key}")));
                    self.item = None;
                    self.item_key = None;
                    self.item_head = None;
                    self.item_no_record = None;
                }
                AllDisplayItem::Custom { gi, fold_id, .. } => {
                    self.all_head = None;
                    self.item_no_record = None;
                    self.select(None, Some(groups[*gi].group.clone()), None);
                    self.item_head = Some(fold_id.clone());
                }
                AllDisplayItem::NoRecord { gi, label, depth, at } => {
                    self.all_head = None;
                    self.item_head = None;
                    self.select(None, Some(groups[*gi].group.clone()), None);
                    self.item_no_record = Some((label.clone(), *depth, *at));
                }
                AllDisplayItem::GroupRow { gi, row_idx, line_idx, .. } => {
                    self.all_head = None;
                    self.item_head = None;
                    self.item_no_record = None;
                    let g = &groups[*gi];
                    let s = &g.group_rows[*row_idx][0];
                    self.select(None, Some(g.group.clone()), Some((&s.name, &s.key)));
                    self.item_line = Some(*line_idx);
                }
                AllDisplayItem::Row { gi, ri, .. } => {
                    self.all_head = None;
                    self.item_head = None;
                    self.item_no_record = None;
                    let g = &groups[*gi];
                    let s = &g.rows[*ri][0];
                    self.select(None, Some(g.group.clone()), Some((&s.name, &s.key)));
                }
            }
            scroll_to = true;
        }

        if !display.is_empty() && find_sel(&self.all_head, &self.item_head, &self.item_no_record, &self.item_key, &self.item, &self.group).is_none() {
            if let Some(first_row) = display.iter().find(|it| matches!(it, AllDisplayItem::GroupRow { .. } | AllDisplayItem::Row { .. } | AllDisplayItem::Custom { .. })) {
                match first_row {
                    AllDisplayItem::Custom { gi, fold_id, .. } => {
                        self.all_head = None;
                        self.item_no_record = None;
                        self.select(None, Some(groups[*gi].group.clone()), None);
                        self.item_head = Some(fold_id.clone());
                    }
                    AllDisplayItem::GroupRow { gi, row_idx, line_idx, .. } => {
                        self.all_head = None;
                        self.item_head = None;
                        self.item_no_record = None;
                        let g = &groups[*gi];
                        let s = &g.group_rows[*row_idx][0];
                        self.select(None, Some(g.group.clone()), Some((&s.name, &s.key)));
                        self.item_line = Some(*line_idx);
                    }
                    AllDisplayItem::Row { gi, ri, .. } => {
                        self.all_head = None;
                        self.item_head = None;
                        self.item_no_record = None;
                        let g = &groups[*gi];
                        let s = &g.rows[*ri][0];
                        self.select(None, Some(g.group.clone()), Some((&s.name, &s.key)));
                    }
                    _ => unreachable!(),
                }
            } else if let Some(first) = display.first() {
                let hk = match first {
                    AllDisplayItem::TabHead { tab, .. } => (tab.clone(), String::new()),
                    AllDisplayItem::GroupHead { tab, group, .. } => (tab.clone(), group.clone()),
                    AllDisplayItem::SubHead { tab, group, sub_key, .. } => (tab.clone(), format!("{group}\0{sub_key}")),
                    AllDisplayItem::NoRecord { gi, label, depth, at } => {
                        self.all_head = None;
                        self.item_head = None;
                        self.select(None, Some(groups[*gi].group.clone()), None);
                        self.item_no_record = Some((label.clone(), *depth, *at));
                        (String::new(), String::new())
                    }
                    _ => unreachable!(),
                };
                if !hk.0.is_empty() {
                    self.all_head = Some(hk);
                    self.item = None;
                    self.item_key = None;
                    self.item_head = None;
                    self.item_no_record = None;
                }
            }
        } else if display.is_empty() {
            self.all_head = None;
        }

        let selected_idx = find_sel(&self.all_head, &self.item_head, &self.item_no_record, &self.item_key, &self.item, &self.group);
        if let Some(AllDisplayItem::Custom { gi, fold_id, .. }) = selected_idx.and_then(|idx| display.get(idx)) {
            if self.all_head.is_none() && (self.item_head.as_ref() != Some(fold_id) || self.group.as_deref() != Some(groups[*gi].group.as_str())) {
                self.item_head = Some(fold_id.clone());
                self.group = Some(groups[*gi].group.clone());
            }
        }
        let editable = self.editable();
        let foreign = self.foreign_a().is_some();
        let detail_focused = self.workspace_pane_focused(ui.ctx(), Focus::Detail);
        let outer_clip = ui.clip_rect();
        let (detail_id, detail_def_w, detail_min_w, detail_max_w) =
            self.prepare_detail_panel_bounds(ui.ctx(), ui.available_width());
        let mut detail_pick: Option<(String, String, String, String)> = None;
        let mut open_ftp_view = false;
        let detail_resp = egui::SidePanel::right(detail_id)
            .resizable(true)
            .default_width(detail_def_w)
            .min_width(detail_min_w)
            .max_width(detail_max_w)
            .show_inside(ui, |ui| {
                let panel_inner_w = ui.available_width().max(1.0);
                ui.set_max_width(panel_inner_w);
                ui.set_clip_rect(ui.clip_rect().intersect(outer_clip));
                if !self.modal_open() && !self.any_popup_or_menu_open(ui.ctx()) {
                    let p = ui.input(|i| i.pointer.primary_pressed().then(|| i.pointer.interact_pos()).flatten());
                    if p.is_some_and(|pt| ui.max_rect().contains(pt) && !self.pointer_in_active_flyout(ui.ctx(), pt)) {
                        self.dismiss_rail_flyouts();
                        if matches!(self.focus, Focus::Tabs | Focus::Groups) {
                            self.focus = Focus::Detail;
                        }
                    }
                }
                match selected_idx.and_then(|idx| display.get(idx)) {
                    Some(AllDisplayItem::Custom { gi, label, .. }) => {
                        let g = &groups[*gi];
                        let lines = group_lines_cache[*gi].as_ref().unwrap();
                        let def_names = &group_def_names[*gi];
                        Self::with_pane_focus(ui, detail_focused, |ui| {
                            self.heading_detail_ui(ui, HeadingDetailCtx {
                                tab: &g.tab,
                                gname: &g.group,
                                label,
                                active_rows: &g.group_rows,
                                lines,
                                def_names,
                                rec_media_iq: rec_media_iq.as_ref(),
                                editable,
                                foreign,
                                clean_mode: true,
                                only_changed: self.only_changed,
                                actions: &mut actions,
                            });
                        });
                    }
                    Some(AllDisplayItem::NoRecord { gi, label, .. }) => {
                        let g = &groups[*gi];
                        self.detail_nav.detail_sub_kind.set(DetailSubKind::None);
                        Self::with_pane_focus(ui, detail_focused, |ui| {
                            self.no_record_detail_ui(ui, &g.tab, &g.group, label, &mut open_ftp_view);
                        });
                    }
                    Some(AllDisplayItem::GroupRow { gi, row_idx, .. }) => {
                        let g = &groups[*gi];
                        let row = &g.group_rows[*row_idx];
                        if camera_layout && !self.drill_pages(&row[0]).is_empty() {
                            self.hybrid_detail_panel(ui, crate::pages::detail::DetailTarget { tab: &g.tab, group: &g.group, linked: row, group_rows: Some(&g.group_rows), editable }, &mut actions);
                        } else {
                            let mut card_pick = None;
                            self.detail_panel_with_context(ui, crate::pages::detail::DetailTarget { tab: &g.tab, group: &g.group, linked: row, group_rows: Some(&g.group_rows), editable }, &mut actions, Some(&mut card_pick));
                            if let Some((pname, pkey)) = card_pick {
                                let iq_head = self.schema.camera.ui.as_ref().and_then(|u| u.image_quality.as_ref()).and_then(|iq| iq.heading.as_deref());
                                let is_iq_rm = iq_head.is_some() && g.group_rows.iter().any(|r| {
                                    r[0].row.first().map(String::as_str) == iq_head
                                }) && self.cached_rec_media_iq().is_some_and(|rm| rm.key == pkey);
                                let (ptab, pgrp) = if is_iq_rm {
                                    (g.tab.clone(), g.group.clone())
                                } else {
                                    self.schema
                                        .settings
                                        .iter()
                                        .find(|s| s.key == pkey)
                                        .map(|s| (s.tab.clone(), s.group.clone()))
                                        .unwrap_or_else(|| (g.tab.clone(), g.group.clone()))
                                };
                                detail_pick = Some((ptab, pgrp, pname, pkey));
                            }
                        }
                    }
                    Some(AllDisplayItem::Row { gi, ri, .. }) => {
                        let g = &groups[*gi];
                        let row = &g.rows[*ri];
                        if camera_layout && !self.drill_pages(&row[0]).is_empty() {
                            self.hybrid_detail_panel(ui, crate::pages::detail::DetailTarget { tab: &g.tab, group: &g.group, linked: row, group_rows: Some(&g.group_rows), editable }, &mut actions);
                        } else {
                            let mut card_pick = None;
                            self.detail_panel_with_context(ui, crate::pages::detail::DetailTarget { tab: &g.tab, group: &g.group, linked: row, group_rows: Some(&g.group_rows), editable }, &mut actions, Some(&mut card_pick));
                            if let Some((pname, pkey)) = card_pick {
                                let iq_head = self.schema.camera.ui.as_ref().and_then(|u| u.image_quality.as_ref()).and_then(|iq| iq.heading.as_deref());
                                let is_iq_rm = iq_head.is_some() && g.rows.iter().any(|r| {
                                    r[0].row.first().map(String::as_str) == iq_head
                                }) && self.cached_rec_media_iq().is_some_and(|rm| rm.key == pkey);
                                let (ptab, pgrp) = if is_iq_rm {
                                    (g.tab.clone(), g.group.clone())
                                } else {
                                    self.schema
                                        .settings
                                        .iter()
                                        .find(|s| s.key == pkey)
                                        .map(|s| (s.tab.clone(), s.group.clone()))
                                        .unwrap_or_else(|| (g.tab.clone(), g.group.clone()))
                                };
                                detail_pick = Some((ptab, pgrp, pname, pkey));
                            }
                        }
                    }
                    _ => {
                        self.detail_nav.detail_sub_kind.set(DetailSubKind::None);
                        Self::with_pane_focus(ui, detail_focused, |ui| {
                            if let Some((tab, grp)) = &self.all_head {
                                let title = if grp.is_empty() {
                                    tab.as_str()
                                } else {
                                    grp.split_once('\0').map_or(grp.as_str(), |(_, sub)| {
                                        display.iter().find_map(|it| match it {
                                            AllDisplayItem::SubHead { tab: st, group: sg, sub: lbl, sub_key, .. }
                                                if st == tab && format!("{sg}\0{sub_key}") == *grp =>
                                            {
                                                Some(lbl.as_str())
                                            }
                                            _ => None,
                                        }).unwrap_or(sub)
                                    })
                                };
                                ui.heading(title);
                                ui.label("A heading in All settings. Enter or Space folds or expands it, Left folds it and Right expands it; Up and Down move through the rows.");
                            }
                        });
                    }
                }
            });
        self.detail_nav.detail_panel_rect.set(Some(detail_resp.response.rect));
        self.sync_detail_panel_after_show(ui.ctx(), detail_id, detail_resp.response.rect.width(), detail_min_w);
        if let Some((f, sub)) = self.detail_nav.detail_next_focus.take() {
            self.focus = f;
            self.item_strip = None;
            self.detail_nav.detail_pane_sub.set(sub);
            if f != Focus::Detail {
                self.detail_nav.detail_cursor.set(None);
                self.detail_nav.detail_sub_cursor.set(None);
            }
        }

        let mut fold_every: Option<bool> = None;
        let mut toggle_head: Option<(String, String)> = None;
        let mut pick_row: Option<(String, String, String, Option<usize>)> = None;
        let mut pick_custom: Option<(String, Vec<String>)> = None;
        let mut pick_norec: Option<(String, String, usize, i64)> = None;
        let mut queue_drill: Option<(String, String, String)> = None;
        let items_focused = self.workspace_pane_focused(ui.ctx(), Focus::Items);
        let head_stroke = egui::Stroke::new(
            1.5_f32,
            if items_focused { tone::focus(ui.visuals()) } else { tone::weak(ui.visuals()) },
        );

        egui::CentralPanel::default().show_inside(ui, |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(outer_clip));
            Self::with_pane_focus(ui, items_focused, |ui| {
                self.focus_items_on_click(ui);
                ui.horizontal(|ui| {
                    self.edit_nav_history_btns(ui);
                    ui.label(RichText::new(ALL_SETTINGS).strong());
                    ui.label(RichText::new(format!("{total_rows} settings")).small().color(tone::weak(ui.visuals())));
                    if !groups.is_empty() {
                        let ctx = ui.ctx().clone();
                        let keys = |s: &egui::KeyboardShortcut| format_shortcut(&ctx, s);
                        if ui.small_button("Collapse all").on_hover_text(format!("Fold every tab and group here ({})", keys(&KEY_COLLAPSE_ALL))).clicked() {
                            fold_every = Some(true);
                        }
                        if ui.small_button("Expand all").on_hover_text(format!("Show every tab and group here ({})", keys(&KEY_EXPAND_ALL))).clicked() {
                            fold_every = Some(false);
                        }
                    }
                });
                ui.separator();

                if display.is_empty() {
                    ui.label("No settings match.");
                    return;
                }

                let body_h = ui.fonts(|f| f.row_height(&egui::TextStyle::Body.resolve(ui.style())));
                let row_h = ui.spacing().interact_size.y.max(body_h + 6.0);
                let target_menu = self.menu_shown();

                egui::ScrollArea::vertical()
                    .id_salt("all_settings_scroll")
                    .auto_shrink([false, false])
                    .show_rows(ui, row_h, display.len(), |ui, range| {
                        if scroll_to {
                            if let Some(ti) = selected_idx.filter(|ti| !range.contains(ti)) {
                                let stride = row_h + ui.spacing().item_spacing.y;
                                let list_top = ui.cursor().top() - (range.start as f32) * stride;
                                let rect = egui::Rect::from_min_size(
                                    egui::pos2(ui.cursor().left(), list_top + (ti as f32) * stride),
                                    egui::vec2(ui.available_width(), row_h),
                                );
                                ui.scroll_to_rect(rect, None);
                            }
                        }
                        for idx in range {
                            let is_sel = selected_idx == Some(idx);
                            let need_scroll = scroll_to && is_sel;
                            ui.push_id(("all_item", idx), |ui| {
                                match &display[idx] {
                                    AllDisplayItem::TabHead { tab, count, edited } => {
                                        let closed = self.all_closed.contains(&(tab.clone(), String::new()));
                                        let key = (tab.clone(), String::new());
                                        let r = ui.allocate_ui_with_layout(
                                            egui::vec2(ui.available_width(), row_h),
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                let chev = if closed { "⏵" } else { "⏷" };
                                                let head = RichText::new(format!("{chev} {tab}"))
                                                    .strong()
                                                    .size(15.0)
                                                    .color(tab_ink(ui.visuals(), &self.schema.camera, tab));
                                                let lbl = ui.add(egui::Label::new(head).sense(egui::Sense::click()))
                                                    .on_hover_text("Click to fold or expand this tab");
                                                ui.label(RichText::new(format!("({count})")).small().color(tone::weak(ui.visuals())));
                                                if *edited > 0 {
                                                    Self::badge(ui, edited.to_string(), "settings edited in this tab");
                                                }
                                                lbl
                                            },
                                        );
                                        if need_scroll {
                                            r.response.scroll_to_me(None);
                                        }
                                        if is_sel {
                                            ui.painter().rect_stroke(r.response.rect, 2.0_f32, head_stroke, egui::StrokeKind::Inside);
                                        }
                                        if r.inner.clicked() {
                                            toggle_head = Some(key);
                                        }
                                    }
                                    AllDisplayItem::GroupHead { tab, group, num, count, edited } => {
                                        let closed = self.all_closed.contains(&(tab.clone(), group.clone()));
                                        let key = (tab.clone(), group.clone());
                                        let r = ui.allocate_ui_with_layout(
                                            egui::vec2(ui.available_width(), row_h),
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                ui.add_space(12.0);
                                                let chev = if closed { "⏵" } else { "⏷" };
                                                let tc = tab_ink(ui.visuals(), &self.schema.camera, tab);
                                                if let Some(n) = num {
                                                    let badge_bg = tone::mix(ui.visuals().panel_fill, tc, if ui.visuals().dark_mode { 0.24 } else { 0.16 });
                                                    let badge_bd = tone::mix(ui.visuals().panel_fill, tc, if ui.visuals().dark_mode { 0.42 } else { 0.28 });
                                                    let (br, _) = ui.allocate_exact_size(egui::vec2(22.0, 18.0), egui::Sense::hover());
                                                    ui.painter().rect(br, 2.0_f32, badge_bg, egui::Stroke::new(1.0_f32, badge_bd), egui::StrokeKind::Inside);
                                                    ui.painter().text(br.center(), egui::Align2::CENTER_CENTER, n.to_string(), egui::FontId::proportional(11.0), ui.visuals().text_color());
                                                }
                                                let head = RichText::new(format!("{chev} {group}"))
                                                    .strong()
                                                    .color(tc);
                                                let lbl = ui.add(egui::Label::new(head).sense(egui::Sense::click()))
                                                    .on_hover_text("Click to fold or expand this group");
                                                ui.label(RichText::new(format!("({count})")).small().color(tone::weak(ui.visuals())));
                                                if *edited > 0 {
                                                    Self::badge(ui, edited.to_string(), "settings edited in this group");
                                                }
                                                lbl
                                            },
                                        );
                                        if need_scroll {
                                            r.response.scroll_to_me(None);
                                        }
                                        if is_sel {
                                            ui.painter().rect_stroke(r.response.rect, 2.0_f32, head_stroke, egui::StrokeKind::Inside);
                                        }
                                        if r.inner.clicked() {
                                            toggle_head = Some(key);
                                        }
                                    }
                                    AllDisplayItem::SubHead { tab, group, sub, sub_key, depth, count, edited } => {
                                        let key = (tab.clone(), format!("{group}\0{sub_key}"));
                                        let closed = self.all_closed.contains(&key);
                                        let r = ui.allocate_ui_with_layout(
                                            egui::vec2(ui.available_width(), row_h),
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                ui.add_space(22.0 + *depth as f32 * 12.0);
                                                let chev = if closed { "⏵" } else { "⏷" };
                                                let head = RichText::new(format!("{chev} {sub}"))
                                                    .strong()
                                                    .color(tab_ink(ui.visuals(), &self.schema.camera, tab));
                                                let lbl = ui.add(egui::Label::new(head).sense(egui::Sense::click()))
                                                    .on_hover_text("Click to fold or expand this section");
                                                ui.label(RichText::new(format!("({count})")).small().color(tone::weak(ui.visuals())));
                                                if *edited > 0 {
                                                    Self::badge(ui, edited.to_string(), "settings edited in this section");
                                                }
                                                lbl
                                            },
                                        );
                                        if need_scroll {
                                            r.response.scroll_to_me(None);
                                        }
                                        if is_sel {
                                            ui.painter().rect_stroke(r.response.rect, 2.0_f32, head_stroke, egui::StrokeKind::Inside);
                                        }
                                        if r.inner.clicked() {
                                            toggle_head = Some(key);
                                        }
                                    }
                                    AllDisplayItem::Custom { gi, fold_id, edited, start_li, .. } => {
                                        let g = &groups[*gi];
                                        let lines = group_lines_cache[*gi].as_ref().unwrap();
                                        let def_names = &group_def_names[*gi];
                                        if let Some(entry) = detect_custom_entry(lines, &g.group_rows, def_names, rec_media_iq.as_ref(), *start_li, self.schema.camera.ui.as_ref()) {
                                            let saved_head = if !is_sel { self.item_head.take() } else { None };
                                            let mut dummy_fold = None;
                                            let mut dummy_pick_item = None;
                                            let mut dummy_pick_line = None;
                                            let mut dummy_pick_norec = None;
                                            let mut picked_head = None;
                                            let mut dummy_actions = Vec::new();
                                            let entry_depth = entry.depth;
                                            ui.allocate_ui_with_layout(
                                                egui::vec2(ui.available_width(), row_h),
                                                egui::Layout::left_to_right(egui::Align::Center),
                                                |ui| {
                                                    ui.add_space(24.0 + entry_depth as f32 * 12.0);
                                                    let avail = ui.available_width();
                                                    let name_w = (avail * 0.54).clamp(110.0, (avail - 90.0).max(110.0));
                                                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                                                    let mut panel_ctx = MenuPanelCtx {
                                                        tab: &g.tab,
                                                        gname: &g.group,
                                                        active_rows: &g.group_rows,
                                                        current: None,
                                                        active_line: None,
                                                        moved: need_scroll,
                                                        editable,
                                                        foreign,
                                                        actions: &mut dummy_actions,
                                                        fold: &mut dummy_fold,
                                                        pick_item: &mut dummy_pick_item,
                                                        pick_line: &mut dummy_pick_line,
                                                        pick_norec: &mut dummy_pick_norec,
                                                        pick_head: &mut picked_head,
                                                        summary_row: Some(SummaryRowSpec {
                                                            col1_min_w: name_w,
                                                            col1_cap: name_w,
                                                            row_h,
                                                            edited: *edited,
                                                        }),
                                                    };
                                                    let mut zero_depth_entry = entry;
                                                    zero_depth_entry.depth = 0;
                                                    egui::Grid::new(("all_custom", idx)).num_columns(2).spacing([8.0, 0.0]).show(ui, |ui| {
                                                        let _ = self.render_custom_entry_ui(ui, zero_depth_entry, lines, &mut panel_ctx);
                                                    });
                                                },
                                            );
                                            if !is_sel {
                                                self.item_head = saved_head;
                                            }
                                            if picked_head.is_some() {
                                                pick_custom = Some((g.group.clone(), fold_id.clone()));
                                            }
                                        }
                                    }
                                    AllDisplayItem::NoRecord { gi, label, depth, at } => {
                                        let g = &groups[*gi];
                                        let row_resp = ui.allocate_ui_with_layout(
                                            egui::vec2(ui.available_width(), row_h),
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                ui.add_space(24.0 + *depth as f32 * 12.0);
                                                let avail = ui.available_width();
                                                let name_w = (avail * 0.54).clamp(110.0, (avail - 90.0).max(110.0));
                                                let r1 = ui.allocate_ui_with_layout(
                                                    egui::vec2(name_w, row_h),
                                                    egui::Layout::left_to_right(egui::Align::Center),
                                                    |ui| {
                                                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                                                        ui.selectable_label(
                                                            is_sel,
                                                            RichText::new(label).color(if is_sel { tone::chosen_text(ui.visuals()) } else { tone::weak(ui.visuals()) }),
                                                        ).on_hover_text(menu_rows::NO_RECORD_HOVER)
                                                    },
                                                ).inner;
                                                ui.label(RichText::new(menu_rows::CAMERA_ONLY).small().color(tone::weak(ui.visuals())))
                                                    .on_hover_text(menu_rows::NO_RECORD_HOVER);
                                                r1.clicked()
                                            },
                                        );
                                        if need_scroll {
                                            row_resp.response.scroll_to_me(None);
                                        }
                                        if row_resp.inner {
                                            pick_norec = Some((g.group.clone(), label.clone(), *depth, *at));
                                        }
                                    }
                                    AllDisplayItem::GroupRow { gi, row_idx, line_idx, depth } => {
                                        let g = &groups[*gi];
                                        let row = &g.group_rows[*row_idx];
                                        let s = &row[0];
                                        let direct_edit = row.iter().any(|l| self.changed(l));
                                        let grey = self.grey(s, self.target, target_menu.as_deref());
                                        let inactive = grey.dim;
                                        let mut name = RichText::new(self.setting_title(s));
                                        let val_str = self.row_value(s);
                                        let mut value = RichText::new(if direct_edit {
                                            format!("{EDIT_MARK} {val_str}")
                                        } else {
                                            val_str.clone()
                                        });
                                        if foreign && !is_sel {
                                            value = value.weak();
                                        }
                                        if direct_edit {
                                            let c = if is_sel {
                                                tone::chosen_text(ui.visuals())
                                            } else {
                                                tone::edit(ui.visuals())
                                            };
                                            name = name.color(c).strong();
                                            value = value.color(c).strong();
                                        } else if inactive {
                                            if is_sel {
                                                let c = tone::chosen_text(ui.visuals());
                                                name = name.color(c);
                                                value = value.color(c);
                                            } else {
                                                name = name.weak();
                                                value = value.weak();
                                            }
                                        }
                                        let tip = {
                                            let mut parts = vec![format!("{} › {} › {}", g.tab, g.group, s.name), format!("Value: {val_str}")];
                                            if let Some(p) = menu_rows::place_words(s) {
                                                parts.push(p);
                                            }
                                            let help_tip = self.setting_hover_help(s);
                                            if !help_tip.is_empty() {
                                                parts.push(help_tip);
                                            }
                                            parts.join("\n")
                                        };
                                        let drill = if camera_layout { self.drill_pages(s) } else { Vec::new() };
                                        let mut drill_clicked = false;
                                        let row_resp = ui.allocate_ui_with_layout(
                                            egui::vec2(ui.available_width(), row_h),
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                ui.add_space(24.0 + *depth as f32 * 12.0);
                                                let avail = ui.available_width();
                                                let drill_w = if drill.is_empty() { 0.0 } else { 42.0 };
                                                let name_w = ((avail - drill_w) * 0.54).clamp(110.0, (avail - 90.0 - drill_w).max(110.0));
                                                let r1 = ui.allocate_ui_with_layout(
                                                    egui::vec2(name_w, row_h),
                                                    egui::Layout::left_to_right(egui::Align::Center),
                                                    |ui| {
                                                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                                                        ui.selectable_label(is_sel, name).on_hover_text(&tip)
                                                    },
                                                ).inner;
                                                let val_w = (ui.available_width() - drill_w).max(40.0);
                                                let r2 = ui.allocate_ui_with_layout(
                                                    egui::vec2(val_w, row_h),
                                                    egui::Layout::left_to_right(egui::Align::Center),
                                                    |ui| {
                                                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                                                        ui.selectable_label(is_sel, value).on_hover_text(&tip)
                                                    },
                                                ).inner;
                                                if !drill.is_empty() {
                                                    let target_dp = drill.iter().find(|d| d.option == val_str).unwrap_or(&drill[0]);
                                                    let edited_sum: usize = drill.iter().map(|d| d.edited).sum();
                                                    let btn_lbl = if edited_sum > 0 { format!("› ({edited_sum})") } else { "›".to_string() };
                                                    if ui.small_button(btn_lbl)
                                                        .on_hover_text(format!("Edit {} parameters ({} settings)", target_dp.option, target_dp.count))
                                                        .clicked()
                                                    {
                                                        drill_clicked = true;
                                                    }
                                                }
                                                r1.clicked() || r2.clicked()
                                            },
                                        );
                                        if need_scroll {
                                            row_resp.response.scroll_to_me(None);
                                        }
                                        if drill_clicked {
                                            let target_opt = drill.iter().find(|d| d.option == val_str).unwrap_or(&drill[0]).option.clone();
                                            queue_drill = Some((s.key.clone(), s.name.clone(), target_opt));
                                            pick_row = Some((g.group.clone(), s.name.clone(), s.key.clone(), Some(*line_idx)));
                                        } else if row_resp.inner {
                                            pick_row = Some((g.group.clone(), s.name.clone(), s.key.clone(), Some(*line_idx)));
                                        }
                                    }
                                    AllDisplayItem::Row { gi, ri, in_sub } => {
                                        let g = &groups[*gi];
                                        let row = &g.rows[*ri];
                                        let s = &row[0];
                                        let direct_edit = row.iter().any(|l| self.changed(l));
                                        let edited = direct_edit || row_edited[*gi][*ri];
                                        let grey = self.grey(s, self.target, target_menu.as_deref());
                                        let inactive = grey.dim;
                                        let mut name = RichText::new(self.flat_setting_title(&g.group, s));
                                        let val_str = self.row_value(s);
                                        let mut value = RichText::new(if direct_edit {
                                            format!("{EDIT_MARK} {val_str}")
                                        } else {
                                            val_str.clone()
                                        });
                                        if foreign && !is_sel {
                                            value = value.weak();
                                        }
                                        if edited {
                                            let c = if is_sel {
                                                tone::chosen_text(ui.visuals())
                                            } else {
                                                tone::edit(ui.visuals())
                                            };
                                            name = name.color(c).strong();
                                            value = value.color(c).strong();
                                        } else if inactive {
                                            if is_sel {
                                                let c = tone::chosen_text(ui.visuals());
                                                name = name.color(c);
                                                value = value.color(c);
                                            } else {
                                                name = name.weak();
                                                value = value.weak();
                                            }
                                        }
                                        let tip = {
                                            let mut parts = vec![format!("{} › {} › {}", g.tab, g.group, s.name), format!("Value: {val_str}")];
                                            if let Some(p) = menu_rows::place_words(s) {
                                                parts.push(p);
                                            }
                                            let help_tip = self.setting_hover_help(s);
                                            if !help_tip.is_empty() {
                                                parts.push(help_tip);
                                            }
                                            parts.join("\n")
                                        };
                                        let drill = if camera_layout { self.drill_pages(s) } else { Vec::new() };
                                        let mut drill_clicked = false;
                                        let row_resp = ui.allocate_ui_with_layout(
                                            egui::vec2(ui.available_width(), row_h),
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                ui.add_space(if *in_sub { 34.0 } else { 24.0 });
                                                let avail = ui.available_width();
                                                let drill_w = if drill.is_empty() { 0.0 } else { 42.0 };
                                                let name_w = ((avail - drill_w) * 0.54).clamp(110.0, (avail - 90.0 - drill_w).max(110.0));
                                                let r1 = ui.allocate_ui_with_layout(
                                                    egui::vec2(name_w, row_h),
                                                    egui::Layout::left_to_right(egui::Align::Center),
                                                    |ui| {
                                                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                                                        ui.selectable_label(is_sel, name).on_hover_text(&tip)
                                                    },
                                                ).inner;
                                                let val_w = (ui.available_width() - drill_w).max(40.0);
                                                let r2 = ui.allocate_ui_with_layout(
                                                    egui::vec2(val_w, row_h),
                                                    egui::Layout::left_to_right(egui::Align::Center),
                                                    |ui| {
                                                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                                                        ui.selectable_label(is_sel, value).on_hover_text(&tip)
                                                    },
                                                ).inner;
                                                if !drill.is_empty() {
                                                    let target_dp = drill.iter().find(|d| d.option == val_str).unwrap_or(&drill[0]);
                                                    let edited_sum: usize = drill.iter().map(|d| d.edited).sum();
                                                    let btn_lbl = if edited_sum > 0 { format!("› ({edited_sum})") } else { "›".to_string() };
                                                    if ui.small_button(btn_lbl)
                                                        .on_hover_text(format!("Edit {} parameters ({} settings)", target_dp.option, target_dp.count))
                                                        .clicked()
                                                    {
                                                        drill_clicked = true;
                                                    }
                                                }
                                                r1.clicked() || r2.clicked()
                                            },
                                        );
                                        if need_scroll {
                                            row_resp.response.scroll_to_me(None);
                                        }
                                        if drill_clicked {
                                            let target_opt = drill.iter().find(|d| d.option == val_str).unwrap_or(&drill[0]).option.clone();
                                            queue_drill = Some((s.key.clone(), s.name.clone(), target_opt));
                                            pick_row = Some((g.group.clone(), s.name.clone(), s.key.clone(), None));
                                        } else if row_resp.inner {
                                            pick_row = Some((g.group.clone(), s.name.clone(), s.key.clone(), None));
                                        }
                                    }
                                }
                            });
                        }
                    });
            });
        });

        if open_ftp_view {
            self.nav_record_before_change();
            self.view = View::Ftp;
            self.focus = Focus::Tabs;
        }
        if let Some(collapse) = fold_every {
            self.fold_all(collapse);
        }
        if let Some(key) = toggle_head {
            if !self.all_closed.remove(&key) {
                self.all_closed.insert(key.clone());
            }
            self.all_head = Some(key);
            self.item = None;
            self.item_key = None;
            self.item_head = None;
            self.item_no_record = None;
            self.focus = Focus::Items;
        }
        if let Some((grp, fold_id)) = pick_custom {
            self.nav_record_before_change();
            self.all_head = None;
            self.item_no_record = None;
            self.select(None, Some(grp), None);
            self.item_head = Some(fold_id);
            self.focus = Focus::Items;
        }
        if let Some((grp, label, depth, at)) = pick_norec {
            self.nav_record_before_change();
            self.all_head = None;
            self.item_head = None;
            self.select(None, Some(grp), None);
            self.item_no_record = Some((label, depth, at));
            self.focus = Focus::Items;
        }
        if let Some((grp, name, key, line_opt)) = pick_row {
            self.nav_record_before_change();
            self.all_head = None;
            self.item_head = None;
            self.item_no_record = None;
            self.select(None, Some(grp), Some((&name, &key)));
            self.item_line = line_opt;
            self.focus = Focus::Items;
        }
        if let Some((tab_name, grp, name, key)) = detail_pick {
            let sub_pfx = format!("{grp}\0");
            self.all_closed.remove(&(tab_name.clone(), String::new()));
            self.all_closed.remove(&(tab_name.clone(), grp.clone()));
            self.all_closed.retain(|(t, gsub)| !(t == &tab_name && gsub.starts_with(&sub_pfx)));
            self.nav_record_before_change();
            self.all_head = None;
            self.item_head = None;
            self.item_no_record = None;
            self.select(None, Some(grp), Some((&name, &key)));
            self.all_scroll_to = true;
        }
        self.apply_pending_cross_jump();
        if let Some(d) = queue_drill {
            *self.open_drill.borrow_mut() = Some(d);
        }
        actions
    }

    pub(crate) fn search_view(&mut self, ui: &mut egui::Ui) -> Vec<Action> {
        let scope = self.search_scope_tab().map(str::to_string);
        let mut groups = self.search_groups_in(self.target, self.menu_shown().as_deref(), &self.search, scope.as_deref());
        if !self.expert_hidden_settings() {
            for (_, hits) in &mut groups {
                hits.retain(|(s, _)| !s.not_on_camera());
            }
            groups.retain(|(_, hits)| !hits.is_empty());
        }
        let n_hits: usize = groups.iter().map(|(_, h)| h.len()).sum();
        let memory_note = self.edit_memory_note(&self.search, self.target);
        ui.heading(format!("Search: \"{}\"", self.search.trim()));
        // the scope's switch: both of its states shown, the current one marked; "This tab" only while the window
        // showed a tab before the search (without one, the search falls back to every tab, `search_scope_tab`)
        let tab_ctx = self.search_tab_context().map(str::to_string);
        let mut want_all: Option<bool> = None;
        ui.horizontal(|ui| {
            let all = self.prefs.search_all_tabs;
            if crate::window::widgets::toolbar_toggle_button(ui, all, "All tabs", None).on_hover_text("The search lists the hits of every tab").clicked() && !all {
                want_all = Some(true);
            }
            let this = ui.add_enabled_ui(tab_ctx.is_some(), |ui| {
                crate::window::widgets::toolbar_toggle_button(ui, !all, "This tab", None)
            }).inner
                .on_hover_text(match &tab_ctx {
                    Some(t) => format!("The search lists the hits of the {t} tab shown before it"),
                    None => match self.schema.tabs.as_slice() {
                        [a, b, ..] => format!("Open a camera tab (such as {a} or {b}) before searching to filter within that tab"),
                        [a] => format!("Open a camera tab (such as {a}) before searching to filter within that tab"),
                        [] => "Open a camera tab before searching to filter within that tab".to_string(),
                    },
                });
            if this.clicked() && all && tab_ctx.is_some() {
                want_all = Some(false);
            }
            if let (false, Some(t)) = (all, &scope) {
                ui.label(RichText::new(format!("({t})")).small().color(tone::weak(ui.visuals())));
            }
        });
        if let Some(all) = want_all {
            self.set_search_all_tabs(all);
        }
        if n_hits == 0 {
            ui.label(match &scope {
                Some(t) => format!("Nothing matches in the {t} tab. The search looks at setting names, groups, value labels and the camera's rows as drawn."),
                None => "Nothing matches. The search looks at setting names, groups, value labels and the camera's rows as drawn.".to_string(),
            });
            if let Some(note) = &memory_note {
                ui.label(RichText::new(note).small().color(tone::weak(ui.visuals())));
            }
            return Vec::new();
        }
        ui.label(RichText::new(format!("{} setting(s). Click one to open it in its menu.", n_hits)).small().color(tone::weak(ui.visuals())));
        if let Some(note) = &memory_note {
            ui.label(RichText::new(note).small().color(tone::weak(ui.visuals())));
        }
        ui.add_space(6.0);
        let mut go: Option<Setting> = None;
        let mut my_actions: Vec<Action> = Vec::new();
        let has_mymenu = self.mymenu_pages().is_some();
        // the hits grouped by their places ("Search (c)", as the page's search groups them): each group under a
        // heading of the words its old Where column repeated per row, its hits in a table of their own - each
        // column starts at its own hits' width, and a width the person drags is kept for the session (egui_extras'
        // own ui.data temp storage); the page's own scroll area scrolls them (`vscroll(false)`)
        let row_h = ui.spacing().interact_size.y;
        // a new search has hits of its own widths, so the stored ones are dropped and re-measured, as the grid
        // re-measured them every frame (the Memories page does this for its room)
        let fit = self.search.trim().to_string();
        let fit_key = egui::Id::new("search_hits_fit");
        let refit = ui.data(|d| d.get_temp::<String>(fit_key)).as_deref() != Some(fit.as_str());
        if refit { ui.data_mut(|d| d.insert_temp(fit_key, fit)); }
        for (gi, (at, hits)) in groups.iter().enumerate() {
            if gi > 0 {
                ui.add_space(10.0);
            }
            // the heading carries the Where words, in the tab's colour the column had
            let ink = tab_ink(ui.visuals(), &self.schema.camera, &hits[0].0.tab);
            ui.label(RichText::new(at).strong().color(ink));
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(18.0, 6.0);
                let t = TableBuilder::new(ui)
                    .id_salt(egui::Id::new("search_hits").with(gi))
                    .striped(true)
                    .resizable(true)
                    .vscroll(false)
                    .columns(Column::auto().resizable(true), 2);
                if refit { t.reset(); }
                t.header(row_h, |mut h| {
                    h.col(|ui| { ui.strong("Setting"); });
                    h.col(|ui| { ui.strong("Value"); });
                })
                    .body(|mut body| {
                        for (s, m) in hits {
                            body.row(row_h, |mut tr| {
                                // greyed on the camera as the menu it opens in stands for it (`grey`), as the page's search says
                                let grey = self.grey(s, self.target, m.as_deref());
                                tr.col(|ui| {
                                    let hit_label = if self.expert_tech_details() { s.name.clone() } else { s.display_title() };
                                    let r = ui.link(hit_label).on_hover_text(if has_mymenu { format!("Click to open it in its menu; right-click to add it to {}", self.schema.camera.text.my_menu_name()) } else { "Click to open it in its menu".to_string() });
                                    if r.clicked() { go = Some(s.clone()); }
                                    self.mymenu_context(&r, s, &mut my_actions);
                                });
                                tr.col(|ui| {
                                    let v = ui.horizontal(|ui| {
                                        let value = RichText::new(self.row_value(s));
                                        let v = ui.label(if grey.dim { value.weak() } else { value });
                                        if let Some(note) = &grey.note {
                                            ui.label(RichText::new(note).small().color(tone::weak(ui.visuals())));
                                        }
                                        v
                                    }).inner;
                                    if let Some(why) = self.doc.as_ref().and_then(|d| self.unnamed_why(s, d.value(self.target, s.slot()))) { v.on_hover_text(why); }
                                });
                            });
                        }
                    });
            });
        }
        if let Some(s) = go {
            // as every jump: the camera's menu that shows it (this one if it does, else the file's, else the first);
            // keep the search query alive so users can step back to the remaining matches with "← Back to search".
            self.go_to(&s);
        }
        my_actions
    }
}

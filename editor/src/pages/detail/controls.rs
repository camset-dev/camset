use super::*;

impl App {
    /// A setting's named values as the detail panel lists them, like the camera's picker: each option with how it was
    /// proved (a value no proof on the camera established in italics, one the camera refuses in the caution colour,
    /// each saying so on hover with the option's help), the value held now marked (in the edit colour when it is an
    /// edit) and "↑ original" beside the one it was; as the camera nests them when the definition's option tree fits
    /// (the main options, and under the one the value belongs to, its choices). Values no proof established are listed
    /// only when the person asks for them (`allow_unobserved`), or when held now. The option clicked, if any, with whether
    /// it is final: false for a main option with choices of its own, whose choices it then shows. The detail panel
    /// and Compare's picker (`compare_picker`) both draw it, for set `section`, so a value is chosen the same way in each.
    pub(crate) fn option_choice_ui(&self, ui: &mut egui::Ui, section: usize, s: &Setting, (cur, orig): (Option<i64>, Option<i64>), can_edit: bool, weak: bool) -> Option<(i64, bool)> {
        self.option_choice_ui_for(ui, Src::A, section, s, ChoiceOpts { cur, orig, can_edit, weak })
    }

    pub(crate) fn has_categorized_picker(&self, src: Src, section: usize, s: &Setting, cur: Option<i64>) -> bool {
        let sys = self.system_in_src(src, section);
        let shown_vals: Vec<(i64, String)> = s
            .values
            .iter()
            .filter(|(v, _)| {
                Some(*v) == cur
                    || (s.offerable(*v)
                        && (s.established(*v) || self.allow_unobserved)
                        && s.other_system(*v, sys.as_deref()).is_none())
            })
            .cloned()
            .collect();
        Self::is_categorized_picker(s, shown_vals.len()) && self.option_categories(&shown_vals).len() >= 2
    }

    pub(crate) fn option_choice_ui_for(&self, ui: &mut egui::Ui, src: Src, section: usize, s: &Setting, opts: ChoiceOpts) -> Option<(i64, bool)> {
        let ChoiceOpts { cur, orig, can_edit, weak } = opts;
        let changed = cur != orig;
        let cur = cur.and_then(|v| clamped_scale_floor(s, v).map(|(fv, _)| fv)).or(cur);
        let orig = orig.and_then(|v| clamped_scale_floor(s, v).map(|(fv, _)| fv)).or(orig);
        let mut pick: Option<(i64, bool)> = None;
        // the options that open a choice of their own on the camera (`menu_rows::sub_choices`), marked "›"
        // (when in camera layout, family sub-choices drill down via `drill_pages` just like page-based families)
        let drill = if self.mode == Mode::Edit && self.camera_layout() { self.drill_pages(s) } else { Vec::new() };
        let beside: Vec<(Setting, String)> = if self.camera_layout() {
            self.beside(s).into_iter().filter(|(x, _)| !self.is_family(x)).collect()
        } else {
            self.beside(s)
        };
        let opens = |label: &str| -> Vec<&str> { beside.iter().filter(|(_, o)| o == label).map(|(x, _)| x.name.as_str()).collect() };
        // the options that open a whole page of rows (`menu_rows::pages`), marked "›" too, with a link to the page when
        // chosen or under the pointer (non-family pages in Edit; family pages use `drill_pages`)
        let pages = if self.mode == Mode::Edit && drill.is_empty() { self.option_pages(s) } else { Vec::new() };
        // one option: its label (and code), how it was seen, its help on hover, "original" beside it; true on a click
        let sys = self.system_in_src(src, section);
        let shown = |v: i64| Some(v) == cur || (s.offerable(v) && (s.established(v) || self.allow_unobserved) && s.other_system(v, sys.as_deref()).is_none());
        let shown_vals: Vec<(i64, String)> = s.values.iter().filter(|(v, _)| shown(*v)).cloned().collect();
        let offered_total = shown_vals.len();
        let in_edit_detail = self.mode == Mode::Edit && !ui.ctx().memory(|m| m.any_popup_open());
        let in_cmp_popup = self.cmp_mem.cmp_picker_id.get().is_some_and(|id| ui.ctx().memory(|m| m.is_popup_open(id)));
        let use_categorized = (in_edit_detail || in_cmp_popup) && Self::is_categorized_picker(s, offered_total);
        let cats = if use_categorized { self.option_categories(&shown_vals) } else { Vec::new() };
        let use_categorized = use_categorized && cats.len() >= 2;
        let cat_id = egui::Id::new(("detail_opt_cat", s.key.as_str()));
        let mut cat_sel: Option<String> = if use_categorized {
            ui.ctx().data(|d| d.get_temp::<Option<String>>(cat_id)).flatten().filter(|c| cats.iter().any(|(x, _)| x == c))
        } else {
            None
        };
        let cat_focused = in_edit_detail && self.workspace_pane_focused(ui.ctx(), Focus::Detail) && !self.detail_nav.detail_pane_sub.get() && use_categorized;
        if cat_focused {
            let total_cats = 1 + cats.len();
            let cur_cat = cat_sel.as_ref().and_then(|c| cats.iter().position(|(x, _)| x == c)).map_or(0, |i| i + 1);
            let step = self.detail_nav.detail_key_step.replace(0);
            let act = self.detail_nav.detail_key_activate.replace(false);
            self.detail_nav.detail_key_x.set(0);
            self.detail_nav.detail_key_val_step.set(0);
            if step != 0 {
                if let Some(next_i) = crate::window::keys::step_in(total_cats, cur_cat, step) {
                    cat_sel = if next_i == 0 { None } else { Some(cats[next_i - 1].0.clone()) };
                    ui.ctx().data_mut(|d| d.insert_temp(cat_id, cat_sel.clone()));
                    self.detail_nav.detail_cursor.set(None);
                }
            } else if act {
                self.detail_nav.detail_next_focus.set(Some((Focus::Detail, true)));
                self.detail_nav.detail_cursor.set(Some(0));
            }
        } else if in_cmp_popup && use_categorized && !typing(ui.ctx()) {
            let dx = self.cmp_mem.cmp_picker_x_step.replace(0);
            if dx != 0 {
                let total_cats = 1 + cats.len();
                let cur_cat = cat_sel.as_ref().and_then(|c| cats.iter().position(|(x, _)| x == c)).map_or(0, |i| i + 1);
                if let Some(next_i) = crate::window::keys::step_in(total_cats, cur_cat, dx) {
                    cat_sel = if next_i == 0 { None } else { Some(cats[next_i - 1].0.clone()) };
                    ui.ctx().data_mut(|d| d.insert_temp(cat_id, cat_sel.clone()));
                    self.detail_nav.detail_cursor.set(None);
                }
            }
        }
        let opt_query = if offered_total > 20 {
            let filter_id = egui::Id::new(("detail_opt_filter", s.key.as_str()));
            let mut filt = ui.ctx().data_mut(|d| d.get_temp::<String>(filter_id).unwrap_or_default());
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut filt).hint_text("Filter options…").desired_width(180.0));
                if !filt.is_empty() && ui.small_button("×").on_hover_text("Clear option filter").clicked() {
                    filt.clear();
                }
            });
            ui.ctx().data_mut(|d| d.insert_temp(filter_id, filt.clone()));
            filt.trim().to_ascii_lowercase()
        } else {
            String::new()
        };
        let allowed_vals: Option<std::collections::HashSet<i64>> = if use_categorized {
            cat_sel.as_ref().and_then(|c| cats.iter().find(|(name, _)| name == c)).map(|(_, idxs)| {
                idxs.iter().map(|&i| shown_vals[i].0).collect()
            })
        } else {
            None
        };
        let matches_opt = |v: i64, lab: &str| {
            let cat_ok = allowed_vals.as_ref().is_none_or(|set| set.contains(&v));
            let query_ok = opt_query.is_empty() || lab.to_ascii_lowercase().contains(&opt_query)
                || (allowed_vals.is_none() && Some(v) == cur);
            cat_ok && query_ok
        };
        let branch_cnt = if in_edit_detail {
            s.option_tree().map_or(0, |t| {
                t.iter().filter(|n| n.value.is_none() && n.options.iter().any(|(v, _)| shown(*v))).count()
            })
        } else {
            0
        };
        let tree_all_id = egui::Id::new(("detail_opt_tree_all", s.key.as_str()));
        let mut tree_expand_all = in_edit_detail
            && branch_cnt >= 2
            && ui.ctx().data(|d| d.get_temp::<bool>(tree_all_id)).unwrap_or(false);
        if in_edit_detail && branch_cnt >= 2 && (self.focus == Focus::Detail || self.view == View::All) {
            if let Some(cmd) = self.detail_nav.inline_fold_cmd.get() {
                tree_expand_all = cmd;
                ui.ctx().data_mut(|d| d.insert_temp(tree_all_id, cmd));
                ui.ctx().request_repaint();
            }
        }
        let mut vis_count = 0usize;
        let mut active_pos: Option<usize> = None;
        if let Some(tree) = s.option_tree() {
            for node in tree {
                if let Some(v) = node.value {
                    let lab = s.label_for(v).unwrap_or(&node.label);
                    if shown(v) && matches_opt(v, lab) {
                        if Some(v) == cur && active_pos.is_none() {
                            active_pos = Some(vis_count);
                        }
                        vis_count += 1;
                    }
                    continue;
                }
                let subs: Vec<&(i64, String)> = node.options.iter().filter(|(v, _)| shown(*v)).collect();
                if subs.is_empty() {
                    continue;
                }
                let here = cur.is_some_and(|c| node.holds(c));
                let node_match = opt_query.is_empty() || here || node.label.to_ascii_lowercase().contains(&opt_query)
                    || subs.iter().any(|(v, l)| matches_opt(*v, l));
                if !node_match {
                    continue;
                }
                if here && active_pos.is_none() {
                    active_pos = Some(vis_count);
                }
                vis_count += 1;
                if here || tree_expand_all {
                    for (v, label) in &subs {
                        if matches_opt(*v, label) {
                            if Some(*v) == cur {
                                active_pos = Some(vis_count);
                            }
                            vis_count += 1;
                        }
                    }
                }
            }
        } else {
            for (v, label) in &s.values {
                if shown(*v) && matches_opt(*v, label) {
                    if Some(*v) == cur && active_pos.is_none() {
                        active_pos = Some(vis_count);
                    }
                    vis_count += 1;
                }
            }
        }
        let in_cmp_picker = self.cmp_mem.cmp_picker_id.get().is_some_and(|id| ui.ctx().memory(|m| m.is_popup_open(id)))
            && !typing(ui.ctx());
        let opts_pane_focused = in_edit_detail
            && self.workspace_pane_focused(ui.ctx(), Focus::Detail)
            && if use_categorized { self.detail_nav.detail_pane_sub.get() } else { !self.detail_nav.detail_pane_sub.get() };
        let focus_opts = (opts_pane_focused || in_cmp_picker) && vis_count > 0;
        let cursor_pos = if focus_opts {
            let base = self.detail_nav.detail_cursor.get().map(|i| i.min(vis_count - 1)).or(active_pos).unwrap_or(0);
            let step = self.detail_nav.detail_key_step.replace(0);
            if !use_categorized
                && in_edit_detail
                && matches!(self.detail_nav.detail_sub_kind.get(), DetailSubKind::SubChoices | DetailSubKind::Orientations)
                && step > 0
                && base + 1 >= vis_count
            {
                self.detail_nav.detail_next_focus.set(Some((Focus::Detail, true)));
                self.detail_nav.detail_sub_cursor.set(Some(0));
                self.detail_nav.detail_sub_scroll.set(true);
                Some(base)
            } else {
                let next = crate::window::keys::step_in(vis_count, base, step);
                self.detail_nav.detail_cursor.set(next);
                next
            }
        } else {
            None
        };
        let activate_cursor = focus_opts && self.detail_nav.detail_key_activate.replace(false);
        let scroll_cursor = focus_opts && self.detail_nav.detail_scroll_cursor.replace(false);
        let popup_open = !in_edit_detail && ui.ctx().memory(|m| m.any_popup_open());
        let pop_scroll_key = ui.id().with(("opt_pop_scroll", section, s.key.as_str()));
        let cur_frame = ui.ctx().cumulative_pass_nr();
        let need_pop_scroll = popup_open && {
            let (last_frame, scrolled) = ui.ctx().data(|d| d.get_temp::<(u64, bool)>(pop_scroll_key)).unwrap_or((0, false));
            last_frame + 1 < cur_frame || !scrolled
        };
        let option_line = |ui: &mut egui::Ui, v: i64, label: &str, opt_idx: usize| -> bool {
            // a value the menus never offer is listed only while the file holds it, and says why
            let never = s.never_offered(v);
            let seen = s.established(v) && never.is_none();
            let refused = s.refused.contains(&v);
            let opt_grey = self.option_grey_for(src, s, v, section, self.menu_shown().as_deref());
            let limit_blocked = can_edit.then(|| self.limit_move_blocked_why_for(src, section, s, v)).flatten();
            let subs = opens(label);
            let dp = drill.iter().find(|d| d.option == label);
            let page = menu_rows::page_for(&pages, label);
            let named = if subs.is_empty() && page.is_none() { label.to_string() } else { format!("{label}  ›") };
            let shown = if opt_grey.is_some() { format!("{named} (greyed)") } else { named };
            let mut text = RichText::new(if self.show_raw { format!("{shown}  [{v}]") } else { shown });
            if Some(v) == cur {
                text = text.strong().color(ui.visuals().selection.stroke.color);
            } else if refused {
                text = text.color(tone::caution(ui.visuals()));
            } else if opt_grey.is_some() || limit_blocked.is_some() || !seen {
                text = text.color(tone::weak(ui.visuals()));
                if !seen { text = text.italics(); }
            }
            if weak { text = text.weak(); }
            // the option's help, and whose words it is, value by value (`option_help_from_file`)
            let whose = |h: &str| format!("{h}\n\n{}", self.help_hover(s.option_help_from_file.contains(&v), &self.schema.help_src));
            let unseen = match never {
                Some(n) => format!("The camera's menus never offer this value: {}", n.why),
                None => UNPROVED_HOVER.to_string(),
            };
            let hover = match (s.option_help(v), seen) {
                (Some(h), true) => whose(h),
                (Some(h), false) => format!("{}\n\n{unseen}", whose(h)),
                (None, true) => String::new(),
                (None, false) => unseen,
            };
            let hover = match &opt_grey {
                Some((why, _)) => if hover.is_empty() { why.clone() } else { format!("{hover}\n\n{why}") },
                None => hover,
            };
            let hover = match &limit_blocked {
                Some(why) => if hover.is_empty() { why.clone() } else { format!("{hover}\n\n{why}") },
                None => hover,
            };
            let hover = if !refused { hover } else if hover.is_empty() { REFUSED_HOVER.to_string() } else { format!("{hover}\n\n{REFUSED_HOVER}") };
            // an option not chosen says what choosing it opens beside it, as Right does on the camera
            let hover = match (subs.is_empty() || Some(v) == cur, hover.is_empty()) {
                (true, _) => hover,
                (false, true) => format!("Has a choice of its own: {}", subs.join(", ")),
                (false, false) => format!("{hover}\n\nHas a choice of its own: {}", subs.join(", ")),
            };
            let hover = match dp {
                Some(d) => format!("{}Click option to select it; click › to edit {} parameters ({} settings) without changing the active selection.",
                    if hover.is_empty() { String::new() } else { format!("{hover}\n\n") }, d.option, d.count),
                None => match page.filter(|_| Some(v) != cur) {
                    Some(p) => format!("{}Opens a page of {} settings on the camera (Right on it).", if hover.is_empty() { String::new() } else { format!("{hover}\n\n") }, p.count),
                    None => hover,
                },
            };
            let (resp, drill_clicked) = if let Some(d) = dp {
                let mut clicked = false;
                let r = ui.horizontal(|ui| {
                    let resp = ui.add_enabled(can_edit, egui::SelectableLabel::new(Some(v) == cur, text)).on_hover_text(&hover);
                    if changed && Some(v) == orig {
                        ui.label(RichText::new("   ↑ original").small().color(tone::note(ui.visuals())));
                    }
                    let btn_lbl = if d.edited > 0 { format!("› ({})", d.edited) } else { "›".to_string() };
                    let tip = format!("Edit {} parameters ({} settings) without changing the active selection", d.option, d.count);
                    if ui.small_button(btn_lbl).on_hover_text(tip).clicked() {
                        clicked = true;
                    }
                    resp
                }).inner;
                (r, clicked)
            } else {
                let resp = ui.add_enabled(can_edit, egui::SelectableLabel::new(Some(v) == cur, text)).on_hover_text(hover);
                if changed && Some(v) == orig {
                    ui.label(RichText::new("   ↑ original").small().color(tone::note(ui.visuals())));
                }
                (resp, false)
            };
            let is_cursor = Some(opt_idx) == cursor_pos;
            if is_cursor {
                ui.painter().rect_stroke(resp.rect, 2.0, egui::Stroke::new(1.5_f32, tone::focus(ui.visuals())), egui::StrokeKind::Inside);
                if scroll_cursor {
                    resp.scroll_to_me(None);
                }
            }
            if Some(v) == cur {
                if in_edit_detail && !self.detail_nav.detail_scrolled.get() {
                    resp.scroll_to_me(Some(egui::Align::Center));
                    self.detail_nav.detail_scrolled.set(true);
                } else if need_pop_scroll {
                    resp.scroll_to_me(Some(egui::Align::Center));
                }
            }
            if drill_clicked {
                *self.open_drill.borrow_mut() = Some((s.key.clone(), s.name.clone(), label.to_string()));
            }
            // the link to the page the option opens: under it while it is chosen or under the pointer (non-family pages)
            if let Some(p) = page {
                let id = ui.id().with(("page_link", &s.key, v));
                let was = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
                let mut near = resp.hovered();
                if Some(v) == cur || was {
                    let words = Self::page_link_words(&p.option, self.camera_layout());
                    let link = ui.indent(("page_link", v), |ui| ui.link(RichText::new(words).small())).inner
                        .on_hover_text(format!("The {} settings the camera lists on the page {} opens", p.count, p.option));
                    near |= link.hovered() || ui.rect_contains_pointer(resp.rect.union(link.rect).expand(4.0));
                    if link.clicked() {
                        *self.open_page.borrow_mut() = Some(p.key.clone());
                    }
                }
                ui.ctx().data_mut(|d| d.insert_temp(id, near));
            }
            resp.clicked() || (can_edit && activate_cursor && is_cursor)
        };
        let mut opt_idx = 0usize;
        if let Some(tree) = s.option_tree() {
            // as the camera lays them out: the main options, and under the one the value belongs to, its choices
            if in_edit_detail && branch_cnt >= 2 {
                ui.horizontal_wrapped(|ui| {
                    if ui.small_button("Expand options").on_hover_text("Show nested option choices below").clicked() {
                        tree_expand_all = true;
                        ui.ctx().data_mut(|d| d.insert_temp(tree_all_id, true));
                        self.detail_nav.inline_fold_cmd.set(Some(true));
                        ui.ctx().request_repaint();
                    }
                    if ui.small_button("Collapse options").on_hover_text("Hide nested option choices below").clicked() {
                        tree_expand_all = false;
                        ui.ctx().data_mut(|d| d.insert_temp(tree_all_id, false));
                        self.detail_nav.inline_fold_cmd.set(Some(false));
                        ui.ctx().request_repaint();
                    }
                });
            }
            let offered: Vec<i64> = s.values.iter().map(|(v, _)| *v).filter(|&v| shown(v)).collect();
            for node in tree {
                if let Some(v) = node.value {
                    let lab = s.label_for(v).unwrap_or(&node.label);
                    if shown(v) && matches_opt(v, lab) {
                        let idx = opt_idx;
                        opt_idx += 1;
                        if option_line(ui, v, lab, idx) {
                            pick = Some((v, true));
                        }
                    }
                    continue;
                }
                let subs: Vec<&(i64, String)> = node.options.iter().filter(|(v, _)| shown(*v)).collect();
                if subs.is_empty() {
                    continue;
                }
                let here = cur.is_some_and(|c| node.holds(c));
                let node_match = opt_query.is_empty() || here || node.label.to_ascii_lowercase().contains(&opt_query)
                    || subs.iter().any(|(v, l)| matches_opt(*v, l));
                if !node_match {
                    continue;
                }
                let idx = opt_idx;
                opt_idx += 1;
                let mut text = RichText::new(&node.label);
                if here {
                    text = text.strong().color(if changed { tone::edit(ui.visuals()) } else { ui.visuals().selection.stroke.color });
                }
                if weak { text = text.weak(); }
                let hover = if here { String::new() } else {
                    format!("Has a choice of its own: {}", subs.iter().map(|(_, l)| l.as_str()).collect::<Vec<_>>().join(", "))
                };
                let resp = ui.add_enabled(can_edit, egui::SelectableLabel::new(here, text)).on_hover_text(hover);
                let is_cursor = Some(idx) == cursor_pos;
                if is_cursor {
                    ui.painter().rect_stroke(resp.rect, 2.0, egui::Stroke::new(1.5_f32, tone::focus(ui.visuals())), egui::StrokeKind::Inside);
                    if scroll_cursor {
                        resp.scroll_to_me(None);
                    }
                }
                if here && !subs.iter().any(|(v, _)| Some(*v) == cur && matches_opt(*v, s.label_for(*v).unwrap_or(""))) {
                    if in_edit_detail && !self.detail_nav.detail_scrolled.get() {
                        resp.scroll_to_me(Some(egui::Align::Center));
                        self.detail_nav.detail_scrolled.set(true);
                    } else if need_pop_scroll {
                        resp.scroll_to_me(Some(egui::Align::Center));
                    }
                }
                if let Some(o) = orig.filter(|&o| changed && !here && node.holds(o)) {
                    let was = node.options.iter().find(|(v, _)| *v == o).map_or(String::new(), |(_, l)| format!(": {l}"));
                    ui.label(RichText::new(format!("   ↑ original{was}")).small().color(tone::note(ui.visuals())));
                }
                if resp.clicked() || (can_edit && activate_cursor && is_cursor) {
                    pick = node.pick(cur, &offered).map(|v| (v, false));
                }
                if here || tree_expand_all {
                    ui.indent(("option_tree", &node.label), |ui| {
                        for (v, label) in &subs {
                            if matches_opt(*v, label) {
                                let sub_idx = opt_idx;
                                opt_idx += 1;
                                if option_line(ui, *v, label, sub_idx) {
                                    pick = Some((*v, true));
                                }
                            }
                        }
                    });
                }
            }
        } else if use_categorized {
            let list_h = if in_edit_detail && self.view == View::All {
                220.0
            } else if in_edit_detail {
                ui.available_height().clamp(210.0, 380.0)
            } else {
                300.0
            };
            let mut next_cat = cat_sel.clone();
            let v = ui.visuals().clone();
            ui.horizontal_top(|ui| {
                let left_r = Self::with_pane_focus(ui, cat_focused, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(126.0);
                        let all_r = ui.selectable_label(cat_sel.is_none(), format!("All ({offered_total})"));
                        if cat_focused && cat_sel.is_none() {
                            ui.painter().rect_stroke(all_r.rect, 2.0_f32, egui::Stroke::new(1.5_f32, tone::focus(ui.visuals())), egui::StrokeKind::Inside);
                        }
                        if all_r.clicked() {
                            next_cat = None;
                            self.detail_nav.detail_cursor.set(None);
                            if in_edit_detail {
                                self.detail_nav.detail_next_focus.set(Some((Focus::Detail, false)));
                            }
                        }
                        for (cat, idxs) in &cats {
                            let has_cur = cur.is_some_and(|cv| idxs.iter().any(|&i| shown_vals[i].0 == cv));
                            let ink = if cat == "Other" { tone::weak(&v) } else { tab_ink(&v, &self.schema.camera, cat) };
                            let suffix = if has_cur { " ●" } else { "" };
                            let lbl = RichText::new(format!("{cat} ({}){suffix}", idxs.len())).small().color(ink);
                            let selected = cat_sel.as_deref() == Some(cat.as_str());
                            let r = ui.selectable_label(selected, lbl);
                            if cat_focused && selected {
                                ui.painter().rect_stroke(r.rect, 2.0_f32, egui::Stroke::new(1.5_f32, tone::focus(ui.visuals())), egui::StrokeKind::Inside);
                            }
                            if r.clicked() {
                                next_cat = Some(cat.clone());
                                self.detail_nav.detail_cursor.set(None);
                                if in_edit_detail {
                                    self.detail_nav.detail_next_focus.set(Some((Focus::Detail, false)));
                                }
                            }
                        }
                    })
                });
                let sep_h = left_r.response.rect.height().max(list_h);
                let (sep_rect, _) = ui.allocate_exact_size(egui::vec2(6.0, sep_h), egui::Sense::hover());
                ui.painter().vline(
                    sep_rect.center().x,
                    sep_rect.y_range(),
                    ui.visuals().widgets.noninteractive.bg_stroke,
                );
                let right_focused = in_edit_detail && self.focus == Focus::Detail && self.detail_nav.detail_pane_sub.get();
                let right_r = Self::with_pane_focus(ui, right_focused, |ui| {
                ui.vertical(|ui| {
                    ui.set_min_width(170.0);
                    egui::ScrollArea::both()
                        .id_salt(("detail_opt_cat_list", s.key.as_str()))
                        .max_height(list_h)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                            let mut drawn = 0usize;
                            for (v_opt, label) in &s.values {
                                if shown(*v_opt) && matches_opt(*v_opt, label) {
                                    let idx = opt_idx;
                                    opt_idx += 1;
                                    drawn += 1;
                                    if option_line(ui, *v_opt, label, idx) {
                                        pick = Some((*v_opt, true));
                                    }
                                }
                            }
                            if drawn == 0 {
                                ui.label(RichText::new("No matching options in this category.").small().color(tone::weak(&v)));
                            }
                        });
                })
                });
                if in_edit_detail && ui.rect_contains_pointer(right_r.response.rect) && ui.ctx().input(|i| i.pointer.primary_clicked()) {
                    self.detail_nav.detail_next_focus.set(Some((Focus::Detail, true)));
                }
            });
            if next_cat != cat_sel {
                cat_sel = next_cat;
                ui.ctx().data_mut(|d| d.insert_temp(cat_id, cat_sel));
            }
        } else {
            for (v, label) in &s.values {
                if shown(*v) && matches_opt(*v, label) {
                    let idx = opt_idx;
                    opt_idx += 1;
                    if option_line(ui, *v, label, idx) {
                        pick = Some((*v, true));
                    }
                }
            }
        }
        if popup_open {
            ui.ctx().data_mut(|d| d.insert_temp(pop_scroll_key, (cur_frame, true)));
        }
        if !drill.is_empty() {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if let Some(d) = cur.and_then(|v| s.label_for(v)).and_then(|cur_lbl| drill.iter().find(|d| d.option == cur_lbl)) {
                    let words = format!("Edit {} parameters ›", d.option);
                    if ui.small_button(words).on_hover_text(format!("Open {} ({} settings)", d.option, d.count)).clicked() {
                        *self.open_drill.borrow_mut() = Some((s.key.clone(), s.name.clone(), d.option.clone()));
                    }
                }
                if ui.small_button("Compare all in table").on_hover_text(format!("Compare all columns side by side in {}", drill[0].family_title)).clicked() {
                    *self.open_table.borrow_mut() = Some(drill[0].family_title.clone());
                }
            });
        }
        pick
    }

    /// The words of the link to the page an option opens: "Open the PP1 page" as on the camera; in the flat list, where
    /// the page is no group, its settings in their table.
    pub(crate) fn page_link_words(option: &str, camera: bool) -> String {
        if camera { format!("Open the {option} page") } else { format!("Open the {option} settings") }
    }

    /// The settings shown beside `s`'s options in the detail panel (`menu_rows::sub_choices`), with their option, from
    /// its camera group in the set being edited, and of a row a camera menu laid out (`shown_in`) as that menu lays
    /// them out (`beside_in`); none unless `s` is its row's own setting.
    pub(crate) fn beside(&self, s: &Setting) -> Vec<(Setting, String)> {
        self.beside_in(self.target, s.shown_in.as_deref(), s)
    }

    /// The settings of `s`'s camera group in the set being edited, as the camera menu that laid `s` out lists them
    /// (`settings_in_menu`), or as before menus: where the detail panel finds the records of a choice shown beside an
    /// option.
    pub(super) fn camera_group_of(&self, s: &Setting) -> Vec<Setting> {
        let tab = self.layout_tab(s).to_string();
        let group = menu_rows::camera_group(s);
        match s.shown_in.as_deref().filter(|m| self.menu_named(m).is_some()) {
            Some(m) => {
                let listed = self.listed(m, &self.bind_for(self.target));
                let in_set = self.target != 0;
                let in_entry = self.in_entry(Some(&tab));
                listed.rows.iter()
                    .filter(|o| self.listed_row_visible(o, in_set, &in_entry) && menu_rows::camera_group(o) == group)
                    .cloned()
                    .collect()
            }
            None => self.settings_in(self.target, Some(&tab))
                .filter(|o| menu_rows::camera_group(o) == group)
                .cloned()
                .collect(),
        }
    }

    /// Under a setting's options in the detail panel: which of its options have a choice of their own on the camera,
    /// and every choice of the option chosen now (Drive Mode on Continuous Shooting: the continuous shooting speed;
    /// a look's parameters), in the order the definition lists them, each changed with the same control and rules as
    /// on a row, with its own Revert. As on the camera these are no rows of the middle panel (`menu_rows::lay_out`),
    /// so a sub-choice opened from elsewhere (`sub_focus`) is shown too, marked, whatever its option, and scrolled
    /// to. From the definition's `under_option` places; nothing when it has none for this setting, nor for an option
    /// whose choices the option tree shows already.
    pub(super) fn sub_choice_ui(&self, ui: &mut egui::Ui, s: &Setting, cur: Option<i64>, editable: bool, actions: &mut Vec<Action>) {
        let mut subs = self.beside(s);
        if self.camera_layout() {
            // Family sub-choices use the unified drill-down sub-page in camera layout instead of stacked inline boxes.
            subs.retain(|(x, _)| !self.is_family(x));
        }
        if subs.is_empty() {
            return;
        }
        let Some(doc) = &self.doc else { return };
        let group = self.camera_group_of(s);
        let mut options: Vec<&str> = subs.iter().map(|(_, o)| o.as_str()).collect();
        options.dedup();
        ui.add_space(6.0);
        if self.expert_tech_details() {
            ui.label(RichText::new(format!("These options have a choice of their own on the camera: {}", options.join(", "))).small().color(tone::weak(ui.visuals())));
        }
        let now = cur.and_then(|v| s.label_for(v));
        let row_too = !self.camera_layout();
        // the chosen option's, and any other edited or opened from elsewhere, so an edit is never out of sight
        let visible: Vec<&(Setting, String)> = subs
            .iter()
            .filter(|(x, o)| {
                let is_redundant_global_gm = self.target > 0
                    && !self.expert_tech_details()
                    && self.sub_focus.as_ref() != Some(&x.key)
                    && x.area == "global"
                    && wb_fine_tune_axis(&x.name) == Some("G-M")
                    && subs.iter().any(|(set_gm, o2)| {
                        o2 == o
                            && set_gm.area == "set"
                            && wb_fine_tune_axis(&set_gm.name) == Some("G-M")
                            && doc.value(self.target, x.slot()) == doc.value(self.target, set_gm.slot())
                            && self.changed(x) == self.changed(set_gm)
                    });
                !is_redundant_global_gm
                    && (Some(o.as_str()) == now || self.changed(x) || self.sub_focus.as_ref() == Some(&x.key))
            })
            .collect();
        let bot_focused = self.mode == Mode::Edit && self.workspace_pane_focused(ui.ctx(), Focus::Detail) && self.detail_nav.detail_pane_sub.get();
        let key_cursor = if bot_focused && !visible.is_empty() {
            let base = self.detail_nav.detail_sub_cursor.get().map(|i| i.min(visible.len() - 1)).unwrap_or(0);
            let step = self.detail_nav.detail_key_step.replace(0);
            if step < 0 && base == 0 {
                self.detail_nav.detail_next_focus.set(Some((Focus::Detail, false)));
                self.detail_nav.detail_scroll_cursor.set(true);
                Some(base)
            } else {
                let next = crate::window::keys::step_in(visible.len(), base, step);
                self.detail_nav.detail_sub_cursor.set(next);
                next
            }
        } else {
            if bot_focused {
                self.detail_nav.detail_key_step.set(0);
            }
            None
        };
        let key_act = if bot_focused { self.detail_nav.detail_key_activate.replace(false) } else { false };
        let key_val = if bot_focused { self.detail_nav.detail_key_val_step.replace(0) } else { 0 };
        let do_scroll = bot_focused && self.detail_nav.detail_sub_scroll.replace(false);
        self.wb_fine_tune_pads_ui(ui, doc, &group, &visible, editable, actions);
        for (idx, (sub, option)) in visible.iter().enumerate() {
            // every record of that setting, as its own row has them
            let linked: Vec<Setting> = group.iter().filter(|o| o.links_with(sub)).cloned().collect();
            let (sv, so) = (doc.value(self.target, sub.slot()), doc.original_value(self.target, sub.slot()));
            let focused = self.sub_focus.as_ref() == Some(&sub.key);
            let key_selected = key_cursor == Some(idx);
            let mut frame = egui::Frame::new().fill(tone::boxed(ui.visuals())).inner_margin(8.0).corner_radius(2.0);
            if key_selected {
                frame = frame.stroke(egui::Stroke::new(1.5_f32, tone::focus(ui.visuals())));
            } else if focused {
                frame = frame.stroke(ui.visuals().widgets.hovered.bg_stroke);
            }
            let r = frame.show(ui, |ui| {
                let sub_lbl = sub.name
                    .strip_prefix(option.as_str())
                    .and_then(|rest| rest.strip_prefix(':'))
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                    .unwrap_or(sub.name.as_str());
                let mut title = RichText::new(format!("For {option}: {sub_lbl}")).strong();
                if sv != so {
                    title = title.color(tone::edit(ui.visuals()));
                }
                let hover = match (Some(option.as_str()) == now, row_too) {
                    (false, _) => format!("The camera shows this choice beside {option} when {option} is chosen; it is shown here as it is edited or was opened."),
                    (true, true) => "The choice the camera shows beside this option. It is also a row of its own in this group.".to_string(),
                    (true, false) => "The choice the camera shows beside this option (Right opens it on the camera).".to_string(),
                };
                ui.label(title).on_hover_text(hover);
                // its records move together, as on its own row (`apply`)
                let (activate, val_step) = if key_selected { (key_act, key_val) } else { (false, 0) };
                let act_start = actions.len();
                ui.horizontal(|ui| {
                    self.compact_editor_nav(ui, self.target, sub, CompactNavOpts { editable: editable && linked.iter().all(|l| self.shape_ok(l)), combo_width: 220.0, key_activate: activate, key_val_step: val_step }, actions)
                });
                if let (Some((lo, hi)), Some(cur_sub)) = (self.edit_range(sub), sv) {
                    let step = sub.step.unwrap_or(1).max(1);
                    if let Some(bipolar) = gauge_geometry(lo, hi, step) {
                        let sub_can = editable && sub.scalar && linked.iter().all(|l| self.shape_ok(l)) && self.locked_why(sub, self.target).is_none();
                        let gw = ui.available_width().clamp(90.0, 190.0);
                        if let Some(next_v) = paint_range_gauge(ui, ("sub_g", &sub.key, self.target), RangeGaugeSpec { cur_val: cur_sub, lo, hi, step, bipolar, width: gw, editable: sub_can, edited: sv != so }) {
                            actions.push(Action::Set(self.target, sub.slot(), next_v));
                        }
                    }
                } else if sub.scalar && sub.values.len() >= 12 {
                    let sub_can = editable && linked.iter().all(|l| self.shape_ok(l)) && self.locked_why(sub, self.target).is_none();
                    let offered = self.offered_values(sub, self.target);
                    if let Some(next_v) = crate::pages::camera_panels::bracket_2d_matrix_ui(ui, &format!("sub_{}", sub.key), &offered, sv, sub_can) {
                        actions.push(Action::Set(self.target, sub.slot(), next_v));
                    }
                }
                let act_mid = actions.len();
                let mut reverted = false;
                if sv != so {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("was {}", Self::describe(sub, so))).small().color(tone::weak(ui.visuals())));
                        if ui.small_button("Revert").clicked() {
                            actions.extend(self.revert_actions(std::slice::from_ref(sub), self.target));
                            reverted = true;
                        }
                    });
                }
                if let Some(comp) = companion_global_wb_gm(self.target, sub, option, &group)
                    .filter(|c| c.slot() != sub.slot() && self.locked_why(c, self.target).is_none() && self.shape_ok(c))
                {
                    let extra_sets: Vec<Action> = (act_start..act_mid)
                        .filter_map(|i| match &actions[i] {
                            Action::Set(t, sl, v) if *t == self.target && *sl == sub.slot() => {
                                Some(Action::Set(*t, comp.slot(), *v))
                            }
                            _ => None,
                        })
                        .collect();
                    actions.extend(extra_sets);
                    if reverted {
                        actions.extend(self.revert_actions(std::slice::from_ref(comp), self.target));
                    }
                }
            });
            if self.mode == Mode::Edit
                && ui.rect_contains_pointer(r.response.rect)
                && ui.ctx().input(|i| i.pointer.primary_clicked())
            {
                self.detail_nav.detail_sub_cursor.set(Some(idx));
                self.detail_nav.detail_next_focus.set(Some((Focus::Detail, true)));
            }
            if (focused && self.sub_scroll.take()) || (key_selected && do_scroll) {
                r.response.scroll_to_me(Some(egui::Align::Center));
            }
            ui.add_space(4.0);
        }
    }

    pub(crate) fn preset_focus_zoom_slots(&self, doc: &Doc, target: usize) -> Vec<PresetFocusZoomSlot> {
        let Some(sec) = doc.edited.sections.get(target) else {
            return Vec::new();
        };
        let siblings: Vec<&Setting> = self.schema.settings.iter()
            .filter(|x| x.row.first().map(String::as_str) == Some("Preset Focus/Zoom") && kept_in(x, target))
            .collect();
        let tail_of = |name: &str| -> String {
            name.rsplit(": ").next().unwrap_or(name).trim().to_ascii_lowercase()
        };
        let find_sib = |pred: &dyn Fn(&str) -> bool| -> Option<&camset::Record> {
            siblings.iter()
                .find(|x| pred(&tail_of(&x.name)))
                .and_then(|x| sec.get(x.id))
        };
        let reg_rec = find_sib(&|t| t == "slot registered" || t == "preset focus zoom enable");
        let name_rec = find_sib(&|t| t.ends_with("lens name"));
        let ser_rec = find_sib(&|t| t.ends_with("lens serial number") || t.ends_with("lens serial"));
        let fl_mm_rec = find_sib(&|t| t == "focal length (mm)" || t == "preset zoom focal length");
        let fl_num_rec = find_sib(&|t| t.ends_with("focal length x 10") || t.ends_with("focal length numerator"));
        let fl_den_rec = find_sib(&|t| t.ends_with("focal length divisor") || t.ends_with("focal length denominator"));
        let focus_rec = find_sib(&|t| t.ends_with("focus position") && !t.contains("normalized"));
        let nfocus_rec = find_sib(&|t| t.ends_with("normalized focus position") || t.ends_with("focus normalized position"));
        let nzoom_rec = find_sib(&|t| t.ends_with("normalized zoom position") || t.ends_with("zoom normalized position"));
        let count = [reg_rec, name_rec, ser_rec, fl_mm_rec, fl_num_rec, fl_den_rec, focus_rec, nfocus_rec, nzoom_rec]
            .into_iter()
            .flatten()
            .map(|r| r.count as usize)
            .max()
            .unwrap_or(0);

        (0..count).map(|slot| {
            let lens_raw = name_rec.and_then(|r| r.slot_text(slot)).unwrap_or_default().trim().to_string();
            let reg_val = reg_rec.and_then(|r| r.elem(slot));
            let registered = reg_val.map_or(!lens_raw.is_empty(), |v| v != 0);
            if !registered {
                return PresetFocusZoomSlot {
                    slot,
                    registered: false,
                    status: "Empty".to_string(),
                    lens: "—".to_string(),
                    serial: "—".to_string(),
                    focal_length: "—".to_string(),
                    focus_pos: "—".to_string(),
                    zoom_pos: "—".to_string(),
                };
            }
            let status = match reg_val {
                Some(1) | None => "Registered".to_string(),
                Some(v) => format!("Registered ({v})"),
            };
            let lens = if lens_raw.is_empty() { "—".to_string() } else { lens_raw };
            let serial = ser_rec
                .and_then(|r| r.slot_text(slot))
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| "—".to_string());
            let focal_length = match (
                fl_num_rec.and_then(|r| r.elem(slot)),
                fl_den_rec.and_then(|r| r.elem(slot)),
                fl_mm_rec.and_then(|r| r.elem(slot)),
            ) {
                (Some(num), Some(den), _) if den > 0 && num > 0 => {
                    if num % den == 0 {
                        format!("{} mm", num / den)
                    } else {
                        format!("{:.1} mm", (num as f64) / (den as f64))
                    }
                }
                (_, _, Some(mm)) if mm > 0 => format!("{mm} mm"),
                _ => "—".to_string(),
            };
            let raw_focus = focus_rec.and_then(|r| r.elem(slot)).filter(|&v| (0..65_536_000).contains(&v));
            let norm_focus = nfocus_rec.and_then(|r| r.elem(slot)).filter(|&v| v >= 0);
            let focus_pos = match (raw_focus, norm_focus) {
                (Some(raw), Some(norm)) => format!("{norm} (step {raw})"),
                (Some(raw), None) => format!("step {raw}"),
                (None, Some(0)) => "Saved".to_string(),
                (None, Some(norm)) => norm.to_string(),
                (None, None) => "—".to_string(),
            };
            let zoom_pos = match nzoom_rec.and_then(|r| r.elem(slot)) {
                Some(v) if v > 0 => v.to_string(),
                _ => "—".to_string(),
            };
            PresetFocusZoomSlot {
                slot,
                registered: true,
                status,
                lens,
                serial,
                focal_length,
                focus_pos,
                zoom_pos,
            }
        }).collect()
    }

    pub(super) fn preset_focus_zoom_ui(&self, ui: &mut egui::Ui, doc: &Doc, s: &Setting, rec: &camset::Record, can_edit: bool, actions: &mut Vec<Action>) {
        let slots = self.preset_focus_zoom_slots(doc, self.target);
        let count = rec.count as usize;
        let reg_count = slots.iter().filter(|sl| sl.registered).count();
        let summary = if slots.is_empty() {
            "Preset slots stored in this file (1–6):".to_string()
        } else if reg_count == 0 {
            format!("None registered (0 of {} slots used) — record or clear presets on the camera body.", slots.len())
        } else {
            format!("{reg_count} of {} slots registered — recorded per lens on the camera body.", slots.len())
        };
        ui.label(RichText::new(summary).small().color(tone::weak(ui.visuals())));
        egui::ScrollArea::horizontal().id_salt(("preset_fz_scroll", s.key.as_str(), self.target)).show(ui, |ui| {
            egui::Grid::new(("preset_fz_grid", s.key.as_str(), self.target))
                .striped(true)
                .spacing([10.0, 4.0])
                .show(ui, |ui| {
                    for h in ["Slot", "Status", "Lens", "Serial", "Focal length", "Focus pos.", "Zoom pos."] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for sl in &slots {
                        ui.strong(format!("Preset {}", sl.slot + 1));
                        ui.label(&sl.status);
                        ui.label(&sl.lens);
                        ui.label(&sl.serial);
                        ui.label(&sl.focal_length);
                        ui.label(&sl.focus_pos);
                        ui.label(&sl.zoom_pos);
                        ui.end_row();
                    }
                });
        });
        if self.expert_tech_details() {
            ui.add_space(6.0);
            if matches!(rec.elem_size, 1 | 2 | 4 | 8) {
                self.array_slots_ui(ui, doc, s, rec, (can_edit, Some("Preset")), actions);
            } else {
                egui::Grid::new(("preset_fz_str_slots", s.key.as_str(), self.target))
                    .num_columns(2)
                    .spacing([10.0, 4.0])
                    .show(ui, |ui| {
                        for slot in 0..count {
                            ui.label(format!("Preset {}", slot + 1));
                            let txt = rec.slot_text(slot).unwrap_or_else(|| "(empty)".into());
                            ui.label(RichText::new(txt).strong());
                            ui.end_row();
                        }
                    });
                ui.label(RichText::new("Stored per lens preset slot (1–6); record or clear presets on the camera.").small().color(tone::weak(ui.visuals())));
            }
        } else {
            ui.add_space(4.0);
            ui.label(RichText::new("Can't be changed here: presets are saved directly on the camera when you register a lens focus/zoom position.").small().color(tone::weak(ui.visuals())));
        }
    }

    pub(super) fn array_slots_ui(&self, ui: &mut egui::Ui, doc: &Doc, s: &Setting, rec: &camset::Record, opts: (bool, Option<&str>), actions: &mut Vec<Action>) {
        let (can_edit, prefix) = opts;
        let count = rec.count as usize;
        let is_hold4 = count == 4 && s.name.starts_with("Recall Custom hold");
        let slot_indices: Vec<usize> = if is_hold4 {
            if self.expert_tech_details() { (0..4).collect() } else { (0..3).collect() }
        } else if count > 12 {
            let exp_id = egui::Id::new(("array_slots_all", s.key.as_str(), self.target));
            let show_all = ui.ctx().data(|d| d.get_temp::<bool>(exp_id).unwrap_or(false));
            let n = if show_all { count } else { 12 };
            (0..n).collect()
        } else {
            (0..count).collect()
        };
        let offered = if s.values.len() >= 2 { self.offered_values(s, self.target) } else { Vec::new() };
        let raw_bounds = if offered.len() < 2 && self.prefs.expert && self.allow_raw_edits {
            match rec.elem_size {
                1 => Some((i8::MIN as i64, u8::MAX as i64)),
                2 => Some((i16::MIN as i64, u16::MAX as i64)),
                4 => Some((i32::MIN as i64, u32::MAX as i64)),
                8 => Some((i32::MIN as i64, i32::MAX as i64)),
                _ => None,
            }
        } else {
            None
        };
        let range = if s.prefers_named_values() { None } else { s.range.or(raw_bounds).filter(|(lo, hi)| lo <= hi) };
        let slot_editable = can_edit && (offered.len() >= 2 || range.is_some());
        let in_custom = self.detail_nav.detail_sub_kind.get() == DetailSubKind::CustomPanel;
        let any_changed = slot_indices.iter().any(|&i| doc.value(self.target, (s.id, Some(i as u16))) != doc.original_value(self.target, (s.id, Some(i as u16))));
        if any_changed && slot_editable {
            let rb = ui.button("Revert all items");
            crate::window::widgets::record_detail_custom_widget(ui, in_custom, &rb);
            if rb.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_custom, rb.id) {
                for &i in &slot_indices {
                    if let Some(ov) = doc.original_value(self.target, (s.id, Some(i as u16))) {
                        if doc.value(self.target, (s.id, Some(i as u16))) != Some(ov) {
                            actions.push(Action::Set(self.target, (s.id, Some(i as u16)), ov));
                        }
                    }
                }
            }
        }
        let step = s.step.unwrap_or(1).max(1);
        egui::Grid::new(("array_slots_grid", s.key.as_str(), self.target))
            .num_columns(3)
            .spacing([10.0, 4.0])
            .show(ui, |ui| {
                for &i in &slot_indices {
                    let cur_i = doc.value(self.target, (s.id, Some(i as u16)));
                    let orig_i = doc.original_value(self.target, (s.id, Some(i as u16)));
                    let slot_changed = cur_i != orig_i;
                    let slot_label = if is_hold4 {
                        match i {
                            0..=2 => format!("Custom hold {}", i + 1),
                            _ => "Registration working copy".to_string(),
                        }
                    } else if let Some(p) = prefix {
                        format!("{p} {}", i + 1)
                    } else {
                        format!("Item {}", i + 1)
                    };
                    let mut lbl = RichText::new(&slot_label);
                    if slot_changed {
                        lbl = lbl.strong().color(tone::edit(ui.visuals()));
                    }
                    ui.label(lbl);
                    if offered.len() >= 2 {
                        let mut opts = offered.clone();
                        if let Some(cv) = cur_i {
                            if !opts.iter().any(|(v, _)| *v == cv) {
                                opts.push((cv, Self::describe(s, Some(cv))));
                            }
                        }
                        let mut chosen = cur_i;
                        ui.horizontal(|ui| {
                            ui.add_enabled_ui(slot_editable, |ui| {
                                let cb = egui::ComboBox::from_id_salt(("arr_slot", s.key.as_str(), self.target, i))
                                    .width(190.0)
                                    .selected_text(Self::describe(s, cur_i))
                                    .show_ui(ui, |ui| {
                                        full_width_combo_menu(ui, |ui| {
                                            for &(v, ref label) in &opts {
                                                let text = if self.show_raw { format!("{label}  [{v}]") } else { label.clone() };
                                                ui.selectable_value(&mut chosen, Some(v), text);
                                            }
                                        });
                                    });
                                crate::window::widgets::record_detail_custom_combo(ui, in_custom, &cb.response);
                            });
                        });
                        if chosen != cur_i {
                            if let Some(v) = chosen {
                                actions.push(Action::Set(self.target, (s.id, Some(i as u16)), v));
                            }
                        }
                    } else if let (Some((lo, hi)), Some(mut v)) = (range, cur_i) {
                        if slot_editable {
                            let nr = ui.add(number_box(s, &mut v, lo, hi, step));
                            crate::window::widgets::record_detail_custom_edit(ui, in_custom, &nr);
                            let snapped = snap_to_step(v, lo, hi, step);
                            if nr.changed() && Some(snapped) != cur_i {
                                actions.push(Action::Set(self.target, (s.id, Some(i as u16)), snapped));
                            }
                        } else {
                            ui.label(RichText::new(Self::describe(s, cur_i)).strong());
                        }
                    } else {
                        ui.label(RichText::new(Self::describe(s, cur_i)).strong());
                    }
                    if slot_changed {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("was {}", Self::describe(s, orig_i))).small().color(tone::weak(ui.visuals())));
                            if slot_editable {
                                if let Some(ov) = orig_i {
                                    let rb = ui.small_button("↺").on_hover_text(format!("Revert to {}", Self::describe(s, orig_i)));
                                    crate::window::widgets::record_detail_custom_widget(ui, in_custom, &rb);
                                    if rb.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_custom, rb.id) {
                                        actions.push(Action::Set(self.target, (s.id, Some(i as u16)), ov));
                                    }
                                }
                            }
                        });
                    } else {
                        ui.label("");
                    }
                    ui.end_row();
                }
            });
        if count > 12 {
            let exp_id = egui::Id::new(("array_slots_all", s.key.as_str(), self.target));
            let show_all = ui.ctx().data(|d| d.get_temp::<bool>(exp_id).unwrap_or(false));
            let btn_lbl = if show_all { "Show first 12 items".to_string() } else { format!("Show all {count} items") };
            let btn = ui.small_button(btn_lbl);
            crate::window::widgets::record_detail_custom_widget(ui, in_custom, &btn);
            if btn.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_custom, btn.id) {
                ui.ctx().data_mut(|d| d.insert_temp(exp_id, !show_all));
            }
        }
        if !slot_editable {
            let msg = if range.is_none() && offered.is_empty() {
                "View only: this multi-part setting cannot be edited individually here."
            } else {
                "View only: unlock or open an editable file to change items."
            };
            ui.label(RichText::new(msg).small().color(tone::weak(ui.visuals())));
        }
    }

    pub(crate) fn collect_orientation_rows(&self, row_label: &str, target: usize, include_expert: bool) -> Vec<(String, [Option<&Setting>; 3])> {
        let mut rows: Vec<(String, [Option<&Setting>; 3])> = Vec::new();
        for x in &self.schema.settings {
            if x.row.first().map(String::as_str) != Some(row_label) || !kept_in(x, target) {
                continue;
            }
            if !include_expert && (x.expert || x.values.len() < 2) {
                continue;
            }
            if !include_expert && row_label == "Focus Area" && (x.name.contains("Contrast-detect") || x.name.contains("Contrast Detect")) {
                continue;
            }
            if !include_expert
                && row_label == "AF Area Registration"
                && x.name.ends_with(" SET")
                && (x.name.contains("Flexible Spot") || x.name.contains("Custom") || x.name.contains("Tracking AF"))
            {
                continue;
            }
            let Some((base, col)) = focus_orientation_slot(&x.name) else { continue };
            if let Some(entry) = rows.iter_mut().find(|(b, _)| b == &base) {
                if entry.1[col].is_none() {
                    entry.1[col] = Some(x);
                }
            } else {
                let mut cols = [None, None, None];
                cols[col] = Some(x);
                rows.push((base, cols));
            }
        }
        if row_label == "Focus Area" && !rows.iter().any(|(b, _)| b == "Focus Area") {
            let mut cands: Vec<&Setting> = self.schema.settings.iter()
                .filter(|x| {
                    x.row.first().map(String::as_str) == Some("Focus Area")
                        && kept_in(x, target)
                        && !x.expert
                        && x.copy_of.is_none()
                        && x.copies.len() == 2
                        && x.values.len() >= 14
                        && x.name.starts_with("Focus Area")
                })
                .collect();
            cands.sort_by_key(|x| x.id);
            for w in cands.windows(3) {
                if w[1].id.saturating_sub(w[0].id) == w[2].id.saturating_sub(w[1].id)
                    && w[0].values.len() == w[1].values.len()
                    && w[1].values.len() == w[2].values.len()
                {
                    rows.insert(0, ("Focus Area".to_string(), [Some(w[0]), Some(w[2]), Some(w[1])]));
                    break;
                }
            }
        }
        if row_label == "AF Area Registration" && rows.is_empty() {
            let mut cands: Vec<&Setting> = self.schema.settings.iter()
                .filter(|x| {
                    x.row.is_empty()
                        && kept_in(x, target)
                        && x.name.starts_with("AF Area Registration")
                        && x.values.len() >= 3
                })
                .collect();
            cands.sort_by_key(|x| x.id);
            let mut i = 0;
            while i + 2 < cands.len() {
                let (s0, s1, s2) = (cands[i], cands[i + 1], cands[i + 2]);
                let nv = s0.values.len();
                if s1.id.saturating_sub(s0.id) == s2.id.saturating_sub(s1.id)
                    && nv == s1.values.len()
                    && nv == s2.values.len()
                {
                    let first_lbl = s0.values.first().map(|(_, l)| l.as_str()).unwrap_or("");
                    let lbl = if first_lbl.starts_with("Tracking") {
                        "Registered AF area: Tracking start area"
                    } else if nv <= 10 {
                        "Registered AF area: Kind"
                    } else {
                        "Registered AF area: Area"
                    };
                    if !rows.iter().any(|(b, _)| b == lbl) {
                        rows.push((lbl.to_string(), [Some(s0), Some(s2), Some(s1)]));
                    }
                    i += 3;
                } else {
                    i += 1;
                }
            }
        }
        rows.retain(|(_, cols)| cols.iter().filter(|c| c.is_some()).count() >= 2);
        if row_label == "AF Area Registration" {
            let rank = |b: &str| match b {
                "Registered AF area: Kind" => 0,
                "Registered AF area: Area" => 1,
                "Registered AF area: Spot Size" => 2,
                "Registered AF area: Custom Area" => 3,
                "Registered AF area: Zone Position" => 4,
                "Registered AF area: Tracking start area" => 5,
                _ => 6,
            };
            rows.sort_by_key(|(b, _)| rank(b.as_str()));
        }
        rows
    }

    fn switch_vh_af_setting(&self, target: usize) -> Option<&Setting> {
        self.schema.settings.iter().find(|x| {
            crate::menu_rows::norm(&x.name) == "switchvhafarea" && kept_in(x, target)
        })
    }

    /// `(label, is_off, switches_area)` for `Switch V/H AF Area`:
    /// `Off` shares point and mode; `AF Point Only` switches point only (NOT Focus Area mode);
    /// `AF Point + AF Area` switches both point and Focus Area mode columns.
    pub(crate) fn switch_vh_af_status(&self, doc: &Doc, target: usize) -> Option<(String, bool, bool)> {
        let sw = self.switch_vh_af_setting(target)?;
        let val = doc.value(target, sw.slot());
        let label = Self::describe(sw, val);
        let low = label.trim().to_ascii_lowercase();
        let is_off = low == "off";
        let switches_area = !is_off && !low.contains("point only");
        Some((label, is_off, switches_area))
    }

    pub(crate) fn orientation_grid_ui(
        &self,
        ui: &mut egui::Ui,
        doc: &Doc,
        ctx: OrientGridCtx<'_>,
        actions: &mut Vec<Action>,
        pick_item: &mut Option<(String, String)>,
    ) {
        let OrientGridCtx { salt, rows, focus_key, editable, show_vh_note } = ctx;
        if rows.is_empty() {
            return;
        }
        let vh_status = self.switch_vh_af_status(doc, self.target);
        let switches_area = vh_status.as_ref().is_none_or(|(_, _, sa)| *sa);
        if show_vh_note {
            if let Some((ref sw_label, is_off, sa)) = vh_status {
                let note = if is_off {
                    format!("Switch V/H AF Area is {sw_label} — camera uses Horizontal for all orientations (Vertical values stay stored in the file).")
                } else if !sa {
                    format!("Switch V/H AF Area is {sw_label} — camera switches AF point position vertically, but uses Horizontal's Focus Area mode for all orientations.")
                } else {
                    format!("Switch V/H AF Area is {sw_label} — camera switches Horizontal, Grip Up (shutter on top), and Grip Down (shutter on bottom) automatically.")
                };
                ui.label(RichText::new(note).small().color(tone::weak(ui.visuals())));
            } else {
                ui.label(RichText::new("What this file keeps for each holding orientation (Horizontal, Vertical grip up, Vertical grip down).").small().color(tone::weak(ui.visuals())));
            }
        }
        let mut can_sync_vh = false;
        let mut sync_actions: Vec<Action> = Vec::new();
        for (_, cols) in rows {
            if let Some(h) = cols[0] {
                if let Some(hv) = doc.value(self.target, h.slot()) {
                    for vert in [&cols[1], &cols[2]].into_iter().flatten() {
                        if editable
                            && self.locked_why(vert, self.target).is_none()
                            && doc.value(self.target, vert.slot()) != Some(hv)
                        {
                            can_sync_vh = true;
                            sync_actions.push(Action::Set(self.target, vert.slot(), hv));
                        }
                    }
                }
            }
        }
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum OrientStopKind {
            SwitchVh,
            SyncBtn,
            Cell { row_idx: usize, col_idx: usize },
        }
        let sw_info = if show_vh_note {
            self.switch_vh_af_setting(self.target).and_then(|sw| {
                let sw_cur = doc.value(self.target, sw.slot());
                let sw_edit = editable && self.locked_why(sw, self.target).is_none();
                let sw_opts = self.offered_values(sw, self.target);
                (sw_edit && sw_opts.len() >= 2).then_some((sw, sw_cur, sw_opts))
            })
        } else {
            None
        };
        let mut stops: Vec<(OrientStopKind, usize, usize)> = Vec::new();
        if sw_info.is_some() {
            stops.push((OrientStopKind::SwitchVh, 0, 0));
        }
        if editable && can_sync_vh {
            stops.push((OrientStopKind::SyncBtn, 0, 1));
        }
        for (row_idx, (_, cols)) in rows.iter().enumerate() {
            for (col_idx, cell) in cols.iter().enumerate() {
                let dim_vert = col_idx >= 1 && !switches_area;
                if let Some(x) = cell {
                    let cell_edit = editable && !dim_vert && self.locked_why(x, self.target).is_none();
                    if cell_edit && self.offered_values(x, self.target).len() >= 2 {
                        stops.push((OrientStopKind::Cell { row_idx, col_idx }, 1 + row_idx, col_idx));
                    }
                }
            }
        }
        let stop_idx_of = |k: OrientStopKind| stops.iter().position(|(sk, _, _)| *sk == k);
        let in_detail_orient = salt.0 == "detail"
            && self.mode == Mode::Edit
            && self.focus == Focus::Detail
            && self.detail_nav.detail_sub_kind.get() == DetailSubKind::Orientations;
        let bot_focused = in_detail_orient
            && self.detail_nav.detail_pane_sub.get()
            && !ui.ctx().memory(|m| m.any_popup_open());
        let (mut active_stop, mut key_act, mut key_val, mut do_scroll) = (None, false, 0, false);
        if bot_focused {
            let dy = self.detail_nav.detail_key_step.replace(0);
            let dx = self.detail_nav.detail_key_x.replace(0);
            key_act = self.detail_nav.detail_key_activate.replace(false);
            key_val = self.detail_nav.detail_key_val_step.replace(0);
            do_scroll = self.detail_nav.detail_sub_scroll.replace(false);
            if stops.is_empty() {
                if dy < 0 || dx < 0 {
                    self.detail_nav.detail_next_focus.set(Some((Focus::Detail, false)));
                    self.detail_nav.detail_scroll_cursor.set(true);
                }
            } else {
                let mut cur = self.detail_nav.detail_sub_cursor.get().unwrap_or(0).min(stops.len() - 1);
                let (cur_rg, cur_col) = (stops[cur].1, stops[cur].2);
                if dy < 0 {
                    if let Some(prev_rg) = stops.iter().filter(|(_, rg, _)| *rg < cur_rg).map(|(_, rg, _)| *rg).max() {
                        if let Some((ni, _)) = stops.iter().enumerate()
                            .filter(|(_, (_, rg, _))| *rg == prev_rg)
                            .min_by_key(|(_, (_, _, c))| c.abs_diff(cur_col))
                        {
                            cur = ni;
                        }
                    } else {
                        self.detail_nav.detail_next_focus.set(Some((Focus::Detail, false)));
                        self.detail_nav.detail_scroll_cursor.set(true);
                    }
                } else if dy > 0 {
                    if let Some(next_rg) = stops.iter().filter(|(_, rg, _)| *rg > cur_rg).map(|(_, rg, _)| *rg).min() {
                        if let Some((ni, _)) = stops.iter().enumerate()
                            .filter(|(_, (_, rg, _))| *rg == next_rg)
                            .min_by_key(|(_, (_, _, c))| c.abs_diff(cur_col))
                        {
                            cur = ni;
                        }
                    }
                } else if dx < 0 {
                    if cur > 0 && stops[cur - 1].1 == cur_rg {
                        cur -= 1;
                    } else {
                        self.detail_nav.detail_next_focus.set(Some((Focus::Detail, false)));
                        self.detail_nav.detail_scroll_cursor.set(true);
                    }
                } else if dx > 0 && cur + 1 < stops.len() && stops[cur + 1].1 == cur_rg {
                    cur += 1;
                }
                self.detail_nav.detail_sub_cursor.set(Some(cur));
                active_stop = Some(cur);
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if let Some((sw, sw_cur, sw_opts)) = sw_info {
                let mut next_sw = sw_cur;
                let si = stop_idx_of(OrientStopKind::SwitchVh);
                let is_active = si.is_some() && active_stop == si;
                ui.label(RichText::new("Switch V/H AF Area:").small().color(tone::weak(ui.visuals())));
                let cb_resp = egui::ComboBox::from_id_salt(("orient_sw_vh", salt.0, salt.1, self.target))
                    .width(155.0)
                    .selected_text(Self::describe(sw, sw_cur))
                    .show_ui(ui, |ui| {
                        full_width_combo_menu(ui, |ui| {
                            for (ov, ol) in &sw_opts {
                                ui.selectable_value(&mut next_sw, Some(*ov), ol.as_str());
                            }
                        });
                    }).response;
                if cb_resp.clicked() && salt.0 == "detail" {
                    if let Some(idx) = si {
                        self.detail_nav.detail_sub_cursor.set(Some(idx));
                        self.detail_nav.detail_next_focus.set(Some((Focus::Detail, true)));
                    }
                }
                if is_active {
                    paint_focus_ring(ui, &cb_resp);
                    if do_scroll {
                        cb_resp.scroll_to_me(Some(egui::Align::Center));
                        do_scroll = false;
                    }
                    if key_act {
                        ui.memory_mut(|m| m.open_popup(cb_resp.id.with("popup")));
                        key_act = false;
                    } else if key_val != 0 {
                        let cur_pos = sw_cur.and_then(|c| sw_opts.iter().position(|(ov, _)| *ov == c)).unwrap_or(0);
                        if let Some(ni) = crate::window::keys::step_in(sw_opts.len(), cur_pos, key_val) {
                            next_sw = Some(sw_opts[ni].0);
                        }
                        key_val = 0;
                    }
                }
                if next_sw != sw_cur {
                    if let Some(nv) = next_sw {
                        actions.push(Action::Set(self.target, sw.slot(), nv));
                    }
                }
            }
            if editable {
                let si = stop_idx_of(OrientStopKind::SyncBtn);
                let is_active = si.is_some() && active_stop == si;
                let btn = ui.add_enabled(can_sync_vh, egui::Button::new("Copy Horizontal to Grip Up & Down").small())
                    .on_hover_text("Copy each row's Horizontal value into Vertical (Grip Up) and Vertical (Grip Down) in one undoable step")
                    .on_disabled_hover_text("Grip Up and Grip Down already match Horizontal");
                if btn.clicked() && salt.0 == "detail" {
                    if let Some(idx) = si {
                        self.detail_nav.detail_sub_cursor.set(Some(idx));
                        self.detail_nav.detail_next_focus.set(Some((Focus::Detail, true)));
                    }
                }
                if is_active {
                    paint_focus_ring(ui, &btn);
                    if do_scroll {
                        btn.scroll_to_me(Some(egui::Align::Center));
                        do_scroll = false;
                    }
                }
                if btn.clicked() || (can_sync_vh && is_active && key_act) {
                    actions.extend(sync_actions);
                    if is_active {
                        key_act = false;
                    }
                }
            }
        });
        let vert_unused_tip = "Stored in file, but unused on the camera until Switch V/H AF Area is set to AF Point + AF Area";
        let avail = ui.available_width().max(300.0);
        let label_w = 108.0_f32.min((avail * 0.24).max(84.0));
        let cb_w = ((avail - label_w - 24.0) / 3.0).clamp(92.0, 140.0);
        egui::ScrollArea::horizontal().id_salt(("orient_scroll", salt.0, salt.1, self.target)).show(ui, |ui| {
            egui::Grid::new(("orient_grid", salt.0, salt.1, self.target))
                .striped(true)
                .spacing([8.0, 4.0])
                .show(ui, |ui| {
                    for (hi, h) in ["Setting", "Horizontal", "Vertical (Grip Up)", "Vertical (Grip Down)"].into_iter().enumerate() {
                        if hi >= 2 && !switches_area {
                            ui.label(RichText::new(h).strong().color(tone::weak(ui.visuals()))).on_hover_text(vert_unused_tip);
                        } else {
                            ui.strong(h);
                        }
                    }
                    ui.end_row();
                    for (row_idx, (base, cols)) in rows.iter().enumerate() {
                        let is_cur_row = focus_key.is_some_and(|fk| cols.iter().flatten().any(|x| x.key == fk));
                        let short_base = base
                            .strip_prefix("Registered AF area: ")
                            .unwrap_or(base.as_str())
                            .strip_suffix(" start area")
                            .unwrap_or_else(|| base.strip_prefix("Registered AF area: ").unwrap_or(base.as_str()));
                        let lbl_rt = if is_cur_row { RichText::new(short_base).strong() } else { RichText::new(short_base) };
                        ui.add_sized([label_w, ui.spacing().interact_size.y], egui::Label::new(lbl_rt).wrap())
                            .on_hover_text(base);
                        for (col_idx, cell) in cols.iter().enumerate() {
                            let dim_vert = col_idx >= 1 && !switches_area;
                            match cell {
                                Some(x) => {
                                    let v = doc.value(self.target, x.slot());
                                    let txt = Self::describe(x, v);
                                    let edited = self.changed(x);
                                    let cell_edit = editable && !dim_vert && self.locked_why(x, self.target).is_none();
                                    let offered = if cell_edit || dim_vert { self.offered_values(x, self.target) } else { Vec::new() };
                                    if offered.len() >= 2 && (cell_edit || dim_vert) {
                                        let mut chosen = v;
                                        let mut opts = offered.clone();
                                        if let Some(cv) = v {
                                            if !opts.iter().any(|(ov, _)| *ov == cv) {
                                                opts.push((cv, Self::describe(x, Some(cv))));
                                            }
                                        }
                                        let si = cell_edit.then(|| stop_idx_of(OrientStopKind::Cell { row_idx, col_idx })).flatten();
                                        let is_active = si.is_some() && active_stop == si;
                                        let cb_txt = if edited {
                                            RichText::new(format!("{EDIT_MARK} {txt}")).color(tone::edit(ui.visuals())).strong()
                                        } else if dim_vert {
                                            RichText::new(&txt).color(tone::weak(ui.visuals()))
                                        } else {
                                            RichText::new(&txt)
                                        };
                                        let resp = ui.horizontal(|ui| {
                                            ui.add_enabled_ui(cell_edit, |ui| {
                                                let r = egui::ComboBox::from_id_salt(("orient_cb", salt.0, x.key.as_str(), col_idx, self.target))
                                                    .width(cb_w)
                                                    .selected_text(cb_txt)
                                                    .show_ui(ui, |ui| {
                                                        full_width_combo_menu(ui, |ui| {
                                                            for (ov, label) in &opts {
                                                                let disp = if self.show_raw { format!("{label}  [{ov}]") } else { label.clone() };
                                                                ui.selectable_value(&mut chosen, Some(*ov), disp);
                                                            }
                                                        });
                                                    }).response;
                                                if is_active {
                                                    paint_focus_ring(ui, &r);
                                                }
                                                r
                                            }).inner
                                        }).inner;
                                        if resp.clicked() && salt.0 == "detail" {
                                            if let Some(idx) = si {
                                                self.detail_nav.detail_sub_cursor.set(Some(idx));
                                                self.detail_nav.detail_next_focus.set(Some((Focus::Detail, true)));
                                            }
                                        }
                                        if is_active {
                                            if do_scroll {
                                                resp.scroll_to_me(Some(egui::Align::Center));
                                                do_scroll = false;
                                            }
                                            if key_act {
                                                ui.memory_mut(|m| m.open_popup(resp.id.with("popup")));
                                                key_act = false;
                                            } else if cell_edit && key_val != 0 && !opts.is_empty() {
                                                let cur_pos = v.and_then(|cv| opts.iter().position(|(ov, _)| *ov == cv)).unwrap_or(0);
                                                if let Some(ni) = crate::window::keys::step_in(opts.len(), cur_pos, key_val) {
                                                    chosen = Some(opts[ni].0);
                                                }
                                                key_val = 0;
                                            }
                                        }
                                        if dim_vert {
                                            resp.on_disabled_hover_text(format!("{}\n\n{vert_unused_tip}", x.name));
                                        } else {
                                            resp.on_hover_text(&x.name);
                                        }
                                        if cell_edit && chosen != v {
                                            if let Some(nv) = chosen {
                                                actions.push(Action::Set(self.target, x.slot(), nv));
                                                if col_idx == 0 && !switches_area {
                                                    for vert in [&cols[1], &cols[2]].into_iter().flatten() {
                                                        if self.locked_why(vert, self.target).is_none()
                                                            && doc.value(self.target, vert.slot()) != Some(nv)
                                                        {
                                                            actions.push(Action::Set(self.target, vert.slot(), nv));
                                                        }
                                                    }
                                                }
                                                *pick_item = Some((x.name.clone(), x.key.clone()));
                                            }
                                        }
                                    } else {
                                        let mut rt = if edited {
                                            RichText::new(format!("{EDIT_MARK} {txt}")).color(tone::edit(ui.visuals())).strong()
                                        } else if focus_key == Some(x.key.as_str()) {
                                            RichText::new(&txt).strong()
                                        } else {
                                            RichText::new(&txt)
                                        };
                                        if (!cell_edit || dim_vert) && !edited {
                                            rt = rt.color(tone::weak(ui.visuals()));
                                        }
                                        let tip = if dim_vert { format!("{}\n\n{vert_unused_tip}", x.name) } else { x.name.clone() };
                                        if ui.selectable_label(focus_key == Some(x.key.as_str()), rt).on_hover_text(tip).clicked() {
                                            *pick_item = Some((x.name.clone(), x.key.clone()));
                                        }
                                    }
                                }
                                None => {
                                    ui.label(RichText::new("—").color(tone::weak(ui.visuals())));
                                }
                            }
                        }
                        ui.end_row();
                    }
                });
        });
    }

    pub(super) fn focus_area_orientations_ui(&self, ui: &mut egui::Ui, doc: &Doc, s: &Setting, editable: bool, actions: &mut Vec<Action>) {
        let Some(row_lbl) = s.row.first().map(String::as_str) else {
            return;
        };
        let rows = self.collect_orientation_rows(row_lbl, self.target, self.expert_tech_details());
        if rows.is_empty() {
            return;
        }
        let default_open = focus_orientation_slot(&s.name).is_some() || row_lbl == "AF Area Registration";
        let hdr = if row_lbl == "AF Area Registration" {
            "Registered AF area by camera orientation"
        } else {
            "Focus Area by camera orientation"
        };
        let mut ignored_pick = None;
        let open_override = if self.focus == Focus::Detail || self.view == View::All {
            if self.mode == Mode::Edit
                && self.focus == Focus::Detail
                && self.detail_nav.detail_sub_kind.get() == DetailSubKind::Orientations
                && self.detail_nav.detail_pane_sub.get()
            {
                Some(true)
            } else {
                self.detail_nav.inline_fold_cmd.get()
            }
        } else {
            None
        };
        egui::CollapsingHeader::new(RichText::new(hdr).strong())
            .id_salt(("af_orient_hdr", s.key.as_str(), self.target))
            .default_open(default_open)
            .open(open_override)
            .show(ui, |ui| {
                self.orientation_grid_ui(
                    ui,
                    doc,
                    OrientGridCtx {
                        salt: ("detail", s.id as usize),
                        rows: &rows,
                        focus_key: Some(s.key.as_str()),
                        editable,
                        show_vh_note: matches!(row_lbl, "Focus Area" | "AF Area Registration"),
                    },
                    actions,
                    &mut ignored_pick,
                );
            });
    }

    pub(super) fn hold_companion_detail_ui(&self, ui: &mut egui::Ui, doc: &Doc, s: &Setting, editable: bool, actions: &mut Vec<Action>) {
        if s.row.len() < 2 {
            return;
        }
        let def_name = self.def_of(s).name.as_str();
        if crate::pages::menu_view::classify_hold_companion(def_name).is_some() {
            return;
        }
        let parent_param = def_name.strip_suffix(": registered").unwrap_or(def_name);
        if !matches!(parent_param, "ISO" | "Metering Mode" | "Drive Mode" | "Exposure Comp.") {
            return;
        }
        let Some(top_row) = s.row.first() else {
            return;
        };
        let has_reg_siblings = self.schema.settings.iter().any(|x| {
            x.row.first() == Some(top_row) && x.name.ends_with(": registered")
        });
        if !has_reg_siblings {
            return;
        }
        let show_expert = self.expert_tech_details();
        let companions: Vec<(&Setting, &'static str)> = self.schema.settings.iter().filter_map(|x| {
            if x.row.first() != Some(top_row) || !kept_in(x, self.target) {
                return None;
            }
            let (p, sub_label, _) = crate::pages::menu_view::classify_hold_companion(&x.name)?;
            if p != parent_param {
                return None;
            }
            let is_array = !x.scalar && x.index.is_none();
            let edited = if is_array {
                doc.edited.sections.get(self.target).and_then(|sec| sec.get(x.id)).is_some_and(|rec| {
                    (0..rec.count as usize).any(|i| {
                        doc.value(self.target, (x.id, Some(i as u16))) != doc.original_value(self.target, (x.id, Some(i as u16)))
                    })
                })
            } else {
                doc.value(self.target, x.slot()) != doc.original_value(self.target, x.slot())
            };
            if x.expert && !show_expert && !edited {
                return None;
            }
            if !is_array && !show_expert && (x.index == Some(3) || x.row.get(1).is_some_and(|h| h.ends_with('4'))) && !edited {
                return None;
            }
            Some((x, sub_label))
        }).collect();
        if companions.is_empty() {
            return;
        }
        let (heading, subtitle) = match parent_param {
            "ISO" => ("ISO AUTO range saved per Custom Hold", "Used when a Custom Hold's ISO is set to AUTO."),
            "Metering Mode" => ("Spot Metering size saved per Custom Hold", "Used when a Custom Hold's Metering Mode is set to Spot."),
            "Drive Mode" => ("Bracket settings saved per Custom Hold", "Used when a Custom Hold's Drive Mode is set to a Bracket mode."),
            _ => ("Exposure step saved per Custom Hold", "Stored with each Custom Hold registration."),
        };
        ui.add_space(10.0);
        ui.label(RichText::new(heading).strong());
        ui.label(RichText::new(subtitle).small().color(tone::weak(ui.visuals())));
        ui.add_space(4.0);

        let mut indexed_groups: Vec<(&'static str, Vec<&Setting>)> = Vec::new();
        for &(x, sub_label) in &companions {
            let is_array = !x.scalar && x.index.is_none();
            if is_array {
                if let Some(rec) = doc.edited.sections.get(self.target).and_then(|sec| sec.get(x.id))
                    .filter(|rec| rec.count > 1 && matches!(rec.elem_size, 1 | 2 | 4 | 8))
                {
                    ui.label(RichText::new(sub_label).strong());
                    let x_linked: Vec<Setting> = self.schema.settings.iter().filter(|o| o.links_with(x)).cloned().collect();
                    let x_can_edit = editable && self.locked_why(x, self.target).is_none() && x_linked.iter().all(|l| self.shape_ok(l));
                    self.array_slots_ui(ui, doc, x, rec, (x_can_edit, None), actions);
                    ui.add_space(4.0);
                }
            } else if let Some((_, list)) = indexed_groups.iter_mut().find(|(lbl, _)| *lbl == sub_label) {
                list.push(x);
            } else {
                indexed_groups.push((sub_label, vec![x]));
            }
        }
        for (sub_label, items) in indexed_groups {
            ui.label(RichText::new(sub_label).strong());
            egui::Grid::new(("hold_comp_indexed", sub_label, s.key.as_str(), self.target))
                .num_columns(3)
                .spacing([10.0, 4.0])
                .show(ui, |ui| {
                    for x in items {
                        let slot_label = if let Some(idx) = x.index {
                            match idx {
                                0..=2 => format!("Custom hold {}", idx + 1),
                                _ => "Registration working copy".to_string(),
                            }
                        } else if let Some(h) = x.row.get(1) {
                            h.clone()
                        } else {
                            x.name.clone()
                        };
                        let cur_v = doc.value(self.target, x.slot());
                        let orig_v = doc.original_value(self.target, x.slot());
                        let slot_changed = cur_v != orig_v;
                        let mut lbl = RichText::new(&slot_label);
                        if slot_changed {
                            lbl = lbl.strong().color(tone::edit(ui.visuals()));
                        }
                        ui.label(lbl);
                        let x_linked: Vec<Setting> = self.schema.settings.iter().filter(|o| o.links_with(x)).cloned().collect();
                        let offered = self.offered_values(x, self.target);
                        let x_can_edit = editable && self.locked_why(x, self.target).is_none() && x_linked.iter().all(|l| self.shape_ok(l)) && offered.len() >= 2;
                        if offered.len() >= 2 {
                            let mut opts = offered;
                            if let Some(cv) = cur_v {
                                if !opts.iter().any(|(v, _)| *v == cv) {
                                    opts.push((cv, Self::describe(x, Some(cv))));
                                }
                            }
                            let mut chosen = cur_v;
                            ui.horizontal(|ui| {
                                ui.add_enabled_ui(x_can_edit, |ui| {
                                    egui::ComboBox::from_id_salt(("hold_comp_cmb", x.key.as_str(), self.target))
                                        .width(190.0)
                                        .selected_text(Self::describe(x, cur_v))
                                        .show_ui(ui, |ui| {
                                            full_width_combo_menu(ui, |ui| {
                                                for &(v, ref label) in &opts {
                                                    let text = if self.show_raw { format!("{label}  [{v}]") } else { label.clone() };
                                                    ui.selectable_value(&mut chosen, Some(v), text);
                                                }
                                            });
                                        });
                                });
                            });
                            if chosen != cur_v {
                                if let Some(v) = chosen {
                                    actions.push(Action::Set(self.target, x.slot(), v));
                                }
                            }
                        } else {
                            ui.label(RichText::new(Self::describe(x, cur_v)).strong());
                        }
                        if slot_changed {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("was {}", Self::describe(x, orig_v))).small().color(tone::weak(ui.visuals())));
                                if x_can_edit {
                                    if let Some(ov) = orig_v {
                                        if ui.small_button("↺").on_hover_text(format!("Revert to {}", Self::describe(x, orig_v))).clicked() {
                                            actions.push(Action::Set(self.target, x.slot(), ov));
                                        }
                                    }
                                }
                            });
                        } else {
                            ui.label("");
                        }
                        ui.end_row();
                    }
                });
            ui.add_space(4.0);
        }
    }

    pub(super) fn wb_fine_tune_pads_ui(&self, ui: &mut egui::Ui, doc: &Doc, group: &[Setting], visible: &[&(Setting, String)], editable: bool, actions: &mut Vec<Action>) {
        let mut pads: Vec<(Option<&Setting>, &Setting, &str)> = Vec::new();
        let mut drawn_pairs: std::collections::HashSet<String> = Default::default();
        let mut paired_opts: std::collections::HashSet<&str> = Default::default();
        for (ab_sub, option) in visible {
            if wb_fine_tune_axis(&ab_sub.name) != Some("A-B") {
                continue;
            }
            let gm_exact = ab_sub.name.replacen("A-B", "G-M", 1);
            let gm_match = visible
                .iter()
                .find(|(g, opt)| opt == option && g.name == gm_exact)
                .or_else(|| {
                    visible.iter().find(|(g, opt)| {
                        opt == option && g.area == ab_sub.area && wb_fine_tune_axis(&g.name) == Some("G-M")
                    })
                })
                .or_else(|| {
                    visible.iter().find(|(g, opt)| opt == option && wb_fine_tune_axis(&g.name) == Some("G-M"))
                });
            let Some((gm_sub, _)) = gm_match else {
                continue;
            };
            let pair_id = format!("{option}::{}", ab_sub.name);
            if !drawn_pairs.insert(pair_id) {
                continue;
            }
            paired_opts.insert(option.as_str());
            pads.push((Some(ab_sub), gm_sub, option.as_str()));
        }
        for (gm_sub, option) in visible {
            if wb_fine_tune_axis(&gm_sub.name) != Some("G-M") {
                continue;
            }
            if !paired_opts.insert(option.as_str()) {
                continue;
            }
            pads.push((None, gm_sub, option.as_str()));
        }

        for (ab_opt, gm_sub, option) in pads {
            let gm_val = doc.value(self.target, gm_sub.slot()).unwrap_or(0);
            let (gm_lo, gm_hi) = wb_pad_bounds(gm_sub.range, gm_val);
            if gm_hi <= gm_lo {
                continue;
            }
            let gm_step = gm_sub.step.unwrap_or(250).max(1);
            let gm_linked: Vec<Setting> = group.iter().filter(|o| o.links_with(gm_sub)).cloned().collect();
            let comp_gm = companion_global_wb_gm(self.target, gm_sub, option, group)
                .filter(|c| c.slot() != gm_sub.slot() && self.locked_why(c, self.target).is_none() && self.shape_ok(c));

            let has_ab = ab_opt.is_some();
            let (ab_lo, ab_hi, ab_step, ab_val, ab_can_edit) = if let Some(ab_sub) = ab_opt {
                let ab_val = doc.value(self.target, ab_sub.slot()).unwrap_or(0);
                let (ab_lo, ab_hi) = wb_pad_bounds(ab_sub.range, ab_val);
                if ab_hi <= ab_lo {
                    continue;
                }
                let ab_step = ab_sub.step.unwrap_or(500).max(1);
                let ab_linked: Vec<Setting> = group.iter().filter(|o| o.links_with(ab_sub)).cloned().collect();
                let ab_ok = self.locked_why(ab_sub, self.target).is_none() && ab_linked.iter().all(|l| self.shape_ok(l));
                (ab_lo, ab_hi, ab_step, ab_val, ab_ok)
            } else {
                (-7000, 7000, 500, 0, true)
            };

            let can_edit = editable
                && ab_can_edit
                && self.locked_why(gm_sub, self.target).is_none()
                && gm_linked.iter().all(|l| self.shape_ok(l));

            let kelvin_sub = visible
                .iter()
                .find(|(k, opt)| opt == option && is_wb_kelvin_sub(k))
                .map(|(k, _)| k);
            let k_cur = kelvin_sub.and_then(|k| doc.value(self.target, k.slot()));
            let k_offered = kelvin_sub.map(|k| self.offered_values(k, self.target)).unwrap_or_default();
            let k_idx = k_cur.and_then(|v| k_offered.iter().position(|(ov, _)| *ov == v));
            let k_label = kelvin_sub.map(|k| Self::describe(k, k_cur)).unwrap_or_default();
            let k_can_edit = kelvin_sub.is_some_and(|k| {
                editable
                    && self.locked_why(k, self.target).is_none()
                    && group.iter().filter(|o| o.links_with(k)).all(|l| self.shape_ok(l))
            });

            let frame = egui::Frame::new().fill(tone::boxed(ui.visuals())).inner_margin(8.0).corner_radius(2.0);
            let card_w = 276.0_f32.min(ui.available_width().max(228.0));
            let base_coord = if has_ab {
                format!("({}, {})", format_wb_offset(ab_val, 'B', 'A', ab_hi), format_wb_offset(gm_val, 'M', 'G', gm_hi))
            } else {
                format!("(G-M: {}; A-B kept on camera)", format_wb_offset(gm_val, 'M', 'G', gm_hi))
            };
            let coord_txt = if !k_label.is_empty() {
                format!("{k_label} · {base_coord}")
            } else {
                base_coord
            };
            let push_gm = |next_gm: i64, actions: &mut Vec<Action>| {
                if next_gm != gm_val {
                    actions.push(Action::Set(self.target, gm_sub.slot(), next_gm));
                    if let Some(comp) = comp_gm {
                        actions.push(Action::Set(self.target, comp.slot(), next_gm));
                    }
                }
            };

            frame.show(ui, |ui| {
                ui.set_min_width(card_w);
                ui.set_max_width(card_w);
                ui.add(egui::Label::new(RichText::new(format!("For {option}: White Balance Fine-Tune Grid")).strong()).truncate());
                ui.allocate_ui_with_layout(egui::vec2(card_w, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.label(RichText::new(&coord_txt).monospace().strong().color(ui.visuals().selection.stroke.color));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add_enabled(can_edit && (ab_val != 0 || gm_val != 0), egui::Button::new("Pos. Reset").small()).clicked() {
                            if let Some(ab_sub) = ab_opt {
                                if ab_val != 0 {
                                    actions.push(Action::Set(self.target, ab_sub.slot(), 0));
                                }
                            }
                            push_gm(0, actions);
                        }
                    });
                });
                if let Some(k_sub) = kelvin_sub {
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Color Temp.").small().strong());
                        let can_down = k_can_edit && k_idx.is_some_and(|i| i > 0);
                        if ui.add_enabled(can_down, egui::Button::new("−").small()).clicked() {
                            if let Some(i) = k_idx.filter(|&i| i > 0) {
                                actions.push(Action::Set(self.target, k_sub.slot(), k_offered[i - 1].0));
                            }
                        }
                        let mut next_k = k_cur;
                        ui.add_enabled_ui(k_can_edit, |ui| {
                            egui::ComboBox::from_id_salt(("wb_kelvin", &k_sub.key, self.target))
                                .width(88.0)
                                .selected_text(&k_label)
                                .show_ui(ui, |ui| {
                                    full_width_combo_menu(ui, |ui| {
                                        for &(v, ref lbl) in &k_offered {
                                            let txt = if self.show_raw { format!("{lbl}  [{v}]") } else { lbl.clone() };
                                            ui.selectable_value(&mut next_k, Some(v), txt);
                                        }
                                    });
                                });
                        });
                        if next_k != k_cur {
                            if let Some(v) = next_k {
                                actions.push(Action::Set(self.target, k_sub.slot(), v));
                            }
                        }
                        let can_up = k_can_edit && k_idx.is_some_and(|i| i + 1 < k_offered.len());
                        if ui.add_enabled(can_up, egui::Button::new("+").small()).clicked() {
                            if let Some(i) = k_idx.filter(|&i| i + 1 < k_offered.len()) {
                                actions.push(Action::Set(self.target, k_sub.slot(), k_offered[i + 1].0));
                            }
                        }
                    });
                    let bar_sense = if k_can_edit && k_offered.len() >= 2 { egui::Sense::click_and_drag() } else { egui::Sense::hover() };
                    let (bar_rect, bar_resp) = ui.allocate_exact_size(egui::vec2(card_w, 12.0), bar_sense);
                    if ui.is_rect_visible(bar_rect) {
                        let p = ui.painter_at(bar_rect);
                        let mut gmesh = egui::epaint::Mesh::default();
                        let alpha = if k_can_edit { 255 } else { 140 };
                        let c_warm = egui::Color32::from_rgba_unmultiplied(0xFF, 0x9E, 0x44, alpha);
                        let c_mid = egui::Color32::from_rgba_unmultiplied(0xF4, 0xF6, 0xF8, alpha);
                        let c_cool = egui::Color32::from_rgba_unmultiplied(0x6A, 0xA8, 0xFF, alpha);
                        let mid_x = bar_rect.left() + 0.45 * bar_rect.width();
                        for (pos, col) in [
                            (bar_rect.left_top(), c_warm),
                            (bar_rect.left_bottom(), c_warm),
                            (egui::pos2(mid_x, bar_rect.top()), c_mid),
                            (egui::pos2(mid_x, bar_rect.bottom()), c_mid),
                            (bar_rect.right_top(), c_cool),
                            (bar_rect.right_bottom(), c_cool),
                        ] {
                            gmesh.vertices.push(egui::epaint::Vertex { pos, uv: egui::epaint::WHITE_UV, color: col });
                        }
                        gmesh.add_triangle(0, 2, 3);
                        gmesh.add_triangle(0, 3, 1);
                        gmesh.add_triangle(2, 4, 5);
                        gmesh.add_triangle(2, 5, 3);
                        p.add(egui::Shape::mesh(gmesh));
                        p.rect_stroke(bar_rect, 2.0, egui::Stroke::new(1.0_f32, tone::weak(ui.visuals())), egui::StrokeKind::Inside);
                        if let Some(i) = k_idx {
                            let denom = (k_offered.len().saturating_sub(1)).max(1) as f32;
                            let tx = bar_rect.left() + ((i as f32) / denom) * bar_rect.width();
                            let tc = egui::pos2(tx.clamp(bar_rect.left() + 4.0, bar_rect.right() - 4.0), bar_rect.center().y);
                            p.circle_filled(tc, 4.5, egui::Color32::from_rgb(0xDD, 0x55, 0x33));
                            p.circle_stroke(tc, 5.0, egui::Stroke::new(1.5_f32, egui::Color32::WHITE));
                        }
                    }
                    if k_can_edit && k_offered.len() >= 2 && (bar_resp.clicked() || bar_resp.dragged()) {
                        if let Some(pos) = bar_resp.interact_pointer_pos() {
                            let t = ((pos.x - bar_rect.left()) / bar_rect.width()).clamp(0.0, 1.0);
                            let next_i = (t * ((k_offered.len() - 1) as f32)).round() as usize;
                            if let Some(&(next_v, _)) = k_offered.get(next_i) {
                                if Some(next_v) != k_cur {
                                    actions.push(Action::Set(self.target, k_sub.slot(), next_v));
                                }
                            }
                        }
                    }
                    ui.add_space(4.0);
                }
                let pad_side = 180.0_f32;
                let left_pad = ((card_w - (16.0 + pad_side + 16.0 + 2.0 * ui.spacing().item_spacing.x)) * 0.5).max(0.0);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.add_space(left_pad + 16.0 + ui.spacing().item_spacing.x + pad_side * 0.5 - 5.0);
                        ui.label(RichText::new("G").small().strong().color(egui::Color32::from_rgb(0x00, 0xBB, 0x44)));
                    });
                    ui.horizontal(|ui| {
                        if left_pad > 0.0 {
                            ui.add_space(left_pad);
                        }
                        ui.allocate_ui_with_layout(egui::vec2(16.0, pad_side), egui::Layout::centered_and_justified(egui::Direction::TopDown), |ui| {
                            ui.label(RichText::new("B").small().strong().color(egui::Color32::from_rgb(0x22, 0x44, 0xBB)));
                        });
                        let sense = if can_edit { egui::Sense::click_and_drag() } else { egui::Sense::hover() };
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(pad_side, pad_side), sense);
                        if ui.is_rect_visible(rect) {
                            let painter = ui.painter_at(rect);
                            let fade = |c: [u8; 3]| -> egui::Color32 {
                                if can_edit {
                                    egui::Color32::from_rgb(c[0], c[1], c[2])
                                } else {
                                    egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], 140)
                                }
                            };
                            let mut mesh = egui::epaint::Mesh::default();
                            let tl = rect.left_top();
                            let tr = rect.right_top();
                            let bl = rect.left_bottom();
                            let br = rect.right_bottom();
                            let ctr = rect.center();
                            for (pos, rgb) in [
                                (tl, [0x00, 0xBB, 0x44]),
                                (tr, [0xCC, 0xBB, 0x00]),
                                (bl, [0x22, 0x44, 0xBB]),
                                (br, [0xCC, 0x00, 0x88]),
                                (ctr, [0xC4, 0xCC, 0xCC]),
                            ] {
                                mesh.vertices.push(egui::epaint::Vertex { pos, uv: egui::epaint::WHITE_UV, color: fade(rgb) });
                            }
                            mesh.add_triangle(0, 1, 4);
                            mesh.add_triangle(1, 3, 4);
                            mesh.add_triangle(3, 2, 4);
                            mesh.add_triangle(2, 0, 4);
                            painter.add(egui::Shape::mesh(mesh));
                            let grid_col = egui::Color32::from_rgba_unmultiplied(0, 0, 0, 48);
                            for k in 1..14 {
                                let t = (k as f32) / 14.0;
                                let x = rect.left() + t * rect.width();
                                let y = rect.top() + t * rect.height();
                                painter.line_segment([egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())], egui::Stroke::new(1.0_f32, grid_col));
                                painter.line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)], egui::Stroke::new(1.0_f32, grid_col));
                            }
                            let axis_col = egui::Color32::from_rgba_unmultiplied(20, 20, 20, 140);
                            if !has_ab {
                                painter.line_segment(
                                    [egui::pos2(ctr.x, rect.top()), egui::pos2(ctr.x, rect.bottom())],
                                    egui::Stroke::new(3.2_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 125)),
                                );
                            }
                            painter.line_segment([egui::pos2(ctr.x, rect.top()), egui::pos2(ctr.x, rect.bottom())], egui::Stroke::new(if has_ab { 1.2_f32 } else { 1.8_f32 }, axis_col));
                            painter.line_segment([egui::pos2(rect.left(), ctr.y), egui::pos2(rect.right(), ctr.y)], egui::Stroke::new(1.2_f32, axis_col));
                            painter.rect_stroke(rect, 2.0, egui::Stroke::new(1.0_f32, tone::weak(ui.visuals())), egui::StrokeKind::Inside);

                            let nx = if has_ab {
                                (((ab_val - ab_lo) as f64) / ((ab_hi - ab_lo) as f64)).clamp(0.0, 1.0) as f32
                            } else {
                                0.5
                            };
                            let ny = (1.0 - ((gm_val - gm_lo) as f64) / ((gm_hi - gm_lo) as f64)).clamp(0.0, 1.0) as f32;
                            let pt = egui::pos2(rect.left() + nx * rect.width(), rect.top() + ny * rect.height());
                            let mark_col = egui::Color32::from_rgb(0xDD, 0x55, 0x33);
                            painter.line_segment([egui::pos2(pt.x - 7.0, pt.y), egui::pos2(pt.x + 7.0, pt.y)], egui::Stroke::new(2.0_f32, egui::Color32::WHITE));
                            painter.line_segment([egui::pos2(pt.x, pt.y - 7.0), egui::pos2(pt.x, pt.y + 7.0)], egui::Stroke::new(2.0_f32, egui::Color32::WHITE));
                            painter.circle_filled(pt, 5.0, mark_col);
                            painter.circle_stroke(pt, 5.5, egui::Stroke::new(1.5_f32, egui::Color32::WHITE));
                        }
                        if can_edit && (resp.clicked() || resp.dragged()) {
                            if let Some(pos) = resp.interact_pointer_pos() {
                                if let Some(ab_sub) = ab_opt {
                                    let nx = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0) as f64;
                                    let raw_ab = (ab_lo as f64 + nx * ((ab_hi - ab_lo) as f64)).round() as i64;
                                    let next_ab = snap_to_step(raw_ab, ab_lo, ab_hi, ab_step);
                                    if next_ab != ab_val {
                                        actions.push(Action::Set(self.target, ab_sub.slot(), next_ab));
                                    }
                                }
                                let ny = (1.0 - (pos.y - rect.top()) / rect.height()).clamp(0.0, 1.0) as f64;
                                let raw_gm = (gm_lo as f64 + ny * ((gm_hi - gm_lo) as f64)).round() as i64;
                                let next_gm = snap_to_step(raw_gm, gm_lo, gm_hi, gm_step);
                                push_gm(next_gm, actions);
                            }
                        }
                        ui.allocate_ui_with_layout(egui::vec2(16.0, pad_side), egui::Layout::centered_and_justified(egui::Direction::TopDown), |ui| {
                            ui.label(RichText::new("A").small().strong().color(egui::Color32::from_rgb(0xCC, 0xBB, 0x00)));
                        });
                    });
                    ui.horizontal(|ui| {
                        ui.add_space(left_pad + 16.0 + ui.spacing().item_spacing.x + pad_side * 0.5 - 5.0);
                        ui.label(RichText::new("M").small().strong().color(egui::Color32::from_rgb(0xCC, 0x00, 0x88)));
                    });
                });
                if !has_ab {
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new("For Custom WB 1–3, Live settings in a settings file store only the G–M shift (the A–B shift stays with the custom WB reading on the camera body; Memory slots store both axes). Base Kelvin (K) is captured optically via [Custom Setup] — choose C.Temp./Filter to dial a K value.")
                                .small()
                                .color(tone::weak(ui.visuals())),
                        )
                        .wrap(),
                    );
                }
            });
            ui.add_space(4.0);
        }
    }
}

pub(crate) fn is_wb_kelvin_sub(s: &Setting) -> bool {
    if !s.scalar || s.values.len() < 50 {
        return false;
    }
    let is_kelvin_lbl = |lbl: &str| -> bool {
        let t = lbl.trim();
        t.len() >= 5
            && (t.ends_with('K') || t.ends_with('k'))
            && t[..t.len() - 1].trim().len() == 4
            && t[..t.len() - 1].trim().bytes().all(|b| b.is_ascii_digit())
    };
    is_kelvin_lbl(&s.values[0].1) && is_kelvin_lbl(&s.values[s.values.len() - 1].1)
}

pub(crate) fn wb_fine_tune_axis(name: &str) -> Option<&'static str> {
    let low = name.to_ascii_lowercase();
    if !low.contains("wb fine-tune")
        && !low.contains("white balance adjustment")
        && !low.contains("white balance:")
    {
        return None;
    }
    if name.contains("A-B") {
        Some("A-B")
    } else if name.contains("G-M") {
        Some("G-M")
    } else {
        None
    }
}

pub(super) fn wb_pad_bounds(range: Option<(i64, i64)>, cur_val: i64) -> (i64, i64) {
    let (lo, hi) = range.unwrap_or((-7000, 7000));
    if (lo, hi) == (-14000, 14000) && cur_val.abs() <= 7000 {
        (-7000, 7000)
    } else {
        (lo, hi)
    }
}

pub(crate) fn companion_global_wb_gm<'a>(
    target: usize,
    set_gm: &Setting,
    option: &str,
    group: &'a [Setting],
) -> Option<&'a Setting> {
    if target == 0 || set_gm.area != "set" || wb_fine_tune_axis(&set_gm.name) != Some("G-M") {
        return None;
    }
    group.iter().find(|o| {
        o.area == "global"
            && o.in_sets
            && o.under_option.as_deref() == Some(option)
            && wb_fine_tune_axis(&o.name) == Some("G-M")
    })
}

pub(super) fn stepper_height(ui: &egui::Ui) -> f32 {
    ui.spacing().interact_size.y
        .max(ui.text_style_height(&egui::TextStyle::Button) + 2.0 * ui.spacing().button_padding.y)
}

pub(crate) fn format_wb_offset(v: i64, neg_ch: char, pos_ch: char, hi: i64) -> String {
    if v == 0 {
        return "0".to_string();
    }
    let ch = if v < 0 { neg_ch } else { pos_ch };
    let mag = v.unsigned_abs();
    if hi.abs() >= 1000 {
        let whole = mag / 1000;
        let rem = mag % 1000;
        if rem == 0 {
            format!("{ch}{whole}")
        } else {
            let frac = format!("{rem:03}").trim_end_matches('0').to_string();
            format!("{ch}{whole}.{frac}")
        }
    } else {
        format!("{ch}{mag}")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PresetFocusZoomSlot {
    pub(crate) slot: usize,
    pub(crate) registered: bool,
    pub(crate) status: String,
    pub(crate) lens: String,
    pub(crate) serial: String,
    pub(crate) focal_length: String,
    pub(crate) focus_pos: String,
    pub(crate) zoom_pos: String,
}

pub(crate) fn focus_orientation_slot(name: &str) -> Option<(String, usize)> {
    for (pat, rep, col) in [
        (" (vertical, grip up, grid index)", " (grid index)", 1usize),
        (" (vertical, grip down, grid index)", " (grid index)", 2usize),
        (" (horizontal, grid index)", " (grid index)", 0usize),
        (" (AF Area Reg., vertical, grip up)", " (AF Area Reg.)", 1usize),
        (" (AF Area Reg., vertical, grip down)", " (AF Area Reg.)", 2usize),
        (" (AF Area Reg., horizontal)", " (AF Area Reg.)", 0usize),
        (" (vertical, grip up)", "", 1usize),
        (" (vertical, grip down)", "", 2usize),
        (" (vertical, orientation 1)", "", 1usize),
        (" (vertical, orientation 2)", "", 2usize),
        (" (horizontal)", "", 0usize),
        (" 270 Degrees SET", " SET", 1usize),
        (" 90 Degrees SET", " SET", 2usize),
        (" 0 Degrees SET", " SET", 0usize),
        (" 270 Degrees (stills)", " (stills)", 1usize),
        (" 90 Degrees (stills)", " (stills)", 2usize),
        (" 0 Degrees (stills)", " (stills)", 0usize),
        (" 270 Degrees (movie)", " (movie)", 1usize),
        (" 90 Degrees (movie)", " (movie)", 2usize),
        (" 0 Degrees (movie)", " (movie)", 0usize),
        (" 270 Degrees", "", 1usize),
        (" 90 Degrees", "", 2usize),
        (" 0 Degrees", "", 0usize),
    ] {
        if let Some(stem) = name.strip_suffix(pat) {
            let clean_stem = match format!("{stem}{rep}").as_str() {
                "Focus Area memory" => "Focus Area".to_string(),
                "Spot size memory" => "Spot Size".to_string(),
                "Tracking start area memory" | "Tracking focus area" => "Tracking Start Area".to_string(),
                "Autofocus Area Zone" => "Zone Position".to_string(),
                "Registered AF area: kind" | "Registration Autofocus Area Contrast Detect AF" => {
                    "Registered AF area: Kind".to_string()
                }
                "Registered AF area: area" | "Registration Autofocus Area Contrast Detect AF SET" => {
                    "Registered AF area: Area".to_string()
                }
                "Registration Autofocus Area Contrast Detect AF Flexible Spot" => {
                    "Registered AF area: Spot Size".to_string()
                }
                "Registration Autofocus Area Contrast Detect AF Custom" => {
                    "Registered AF area: Custom Area".to_string()
                }
                "Registered AF area: Tracking start area"
                | "Registration Autofocus Area Contrast Detect AF Tracking AF" => {
                    "Registered AF area: Tracking start area".to_string()
                }
                "Registration Autofocus Area Zone" => "Registered AF area: Zone Position".to_string(),
                other => other.to_string(),
            };
            return Some((clean_stem, col));
        }
    }
    None
}

/// What a row of a view of one menu shows of the greys the file does not decide alone (`App::grey`): whether it is
/// dimmed, and the words beside it ("grey in S&Q"). Never hidden, never view only.
pub(crate) struct Grey {
    pub(crate) dim: bool,
    pub(crate) note: Option<String>,
}

/// A line of the detail panel about a grey (`App::grey_lines`): its words; whether it represents a conditional rule
/// (`is_rule`, vs `grey_in` badge text); the Activate it offers (section, slot, unlock value, name, unlock_label);
/// why it offers none where its modes are none of the view's (`muted`); and, for an HDMI condition, `cable`.
pub(crate) struct GreyLine {
    pub(crate) text: String,
    pub(crate) is_rule: bool,
    pub(crate) activate: Option<(usize, Slot, i64, String, String)>,
    pub(crate) muted: Option<String>,
    pub(crate) cable: Option<String>,
}

/// "S&Q", "S&Q and Time-lapse", "Stills, Movie and S&Q".
pub(super) fn modes_words(list: &[String]) -> String {
    match list {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}


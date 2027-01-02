use super::*;

enum DetailContextCard {
    WbFineTune {
        opt: String,
        vis: Vec<(Setting, String)>,
        group_flat: Vec<Setting>,
    },
    Custom {
        entry: Box<crate::pages::menu_view::CustomEntry>,
        lines: std::rc::Rc<Vec<Line>>,
        sel_idx: Option<usize>,
    },
}

impl App {
    /// Right-pane hybrid inspector for drillable family rows (`Picture Profile`, `Creative Look`, ...):
    /// top scroll region holds the compact active-value pill grid + status notices; bottom region holds
    /// a sticky `Parameters: [option] [Open in center pane] [Compare all]` bar above an independently scrollable inline
    /// parameter editor so parameters can be adjusted without losing place in the resting group list.
    pub(crate) fn hybrid_detail_panel(
        &mut self,
        ui: &mut egui::Ui,
        target: DetailTarget<'_>,
        actions: &mut Vec<Action>,
    ) {
        let DetailTarget { tab, group, linked, group_rows, editable } = target;
        self.detail_nav.detail_ctx_custom_head.borrow_mut().take();
        let group_rows = group_rows.unwrap_or(&[]);
        let s = &linked[0];
        let drill = self.drill_pages(s);
        let Some(doc) = &self.doc else {
            self.detail_panel(ui, tab, group, linked, editable, actions);
            return;
        };
        if drill.is_empty() {
            self.detail_panel(ui, tab, group, linked, editable, actions);
            return;
        }
        let cur = doc.value(self.target, s.slot());
        let orig = doc.original_value(self.target, s.slot());
        let changed = cur != orig;
        let foreign = self.foreign_model(&doc.edited);
        let locked = linked.iter().find_map(|l| self.locked_why(l, self.target));
        let can_edit = editable && self.effective_scalar_in(s, self.target) && cur.is_some() && linked.iter().all(|l| self.shape_ok(l)) && locked.is_none();

        self.detail_nav.detail_sub_kind.set(DetailSubKind::HybridParams);
        let detail_focused = self.workspace_pane_focused(ui.ctx(), Focus::Detail);
        let top_focused = detail_focused && !self.detail_nav.detail_pane_sub.get();
        let bot_focused = detail_focused && self.detail_nav.detail_pane_sub.get();

        let avail = ui.available_height();
        let min_h = 80.0_f32.min((avail * 0.35).max(40.0));
        let max_h = (avail - 100.0).max(min_h);
        let auto_cap = (avail * 0.60).clamp(min_h, max_h);
        let split_id = ui.scope_id().with("detail_split_top");
        self.nav_rail.detail_split_top_id = Some(split_id);
        let nat_id = egui::Id::unique(("detail_top_nat_h", s.key.as_str(), self.prefs.clean_ai_help_mode().slug()));
        let manual_id = egui::Id::unique(("detail_split_manual", s.key.as_str()));
        let manual = ui.ctx().data(|d| d.get_temp::<bool>(manual_id)).unwrap_or(false);
        let prev_nat = ui.ctx().data(|d| d.get_temp::<f32>(nat_id));
        let def_h = prev_nat
            .map_or((avail * 0.48).clamp(min_h, auto_cap), |nh| (nh + 10.0).clamp(min_h, auto_cap));
        if !manual {
            if let Some(mut ps) = egui::containers::panel::PanelState::load(ui.ctx(), split_id) {
                if (ps.outer_rect.height() - def_h).abs() > 1.5 {
                    ps.outer_rect.max.y = ps.outer_rect.min.y + def_h;
                    ui.ctx().data_mut(|d| d.insert_persisted(split_id, ps));
                }
            }
        }
        let mut chosen = cur;
        let mut next_ai_mode: Option<AiHelpMode> = None;
        Self::with_pane_focus(ui, top_focused, |ui| {
            let head_rect = ui.max_rect();
            let head_cap = (avail * 0.32).max(68.0);
            let head_wrap_w = (ui.available_width() - 8.0).max(64.0);
            egui::ScrollArea::vertical()
                .id_salt(("detail_hybrid_pin_head", s.key.as_str()))
                .max_height(head_cap)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.set_max_width(head_wrap_w);
                    if let Some(m) = self.detail_heading_inner_ui(ui, tab, group, s, true, false, |_| {}) {
                        next_ai_mode = Some(m);
                    }
                });
            if !self.modal_open() && !egui::Popup::is_any_open(ui.ctx()) {
                let press_pos = ui.input(|i| i.pointer.primary_pressed().then(|| i.pointer.interact_pos()).flatten());
                if press_pos.is_some_and(|p| head_rect.contains(p) && !self.pointer_in_active_flyout(ui.ctx(), p)) {
                    self.detail_nav.detail_next_focus.set(Some((Focus::Detail, false)));
                }
            }
            ui.separator();
        });
        let avail = ui.available_height();
        let min_h = 64.0_f32.min((avail * 0.35).max(40.0));
        let max_h = (avail - 100.0).max(min_h);
        let auto_cap = (avail * 0.52).clamp(min_h, max_h);
        let def_h = prev_nat
            .map_or((avail * 0.42).clamp(min_h, auto_cap), |nh| (nh + 10.0).clamp(min_h, auto_cap));
        if !manual {
            if let Some(mut ps) = egui::containers::panel::PanelState::load(ui.ctx(), split_id) {
                if (ps.outer_rect.height() - def_h).abs() > 1.5 {
                    ps.outer_rect.max.y = ps.outer_rect.min.y + def_h;
                    ui.ctx().data_mut(|d| d.insert_persisted(split_id, ps));
                }
            }
        }
        egui::Panel::top("detail_split_top")
            .resizable(true)
            .default_size(def_h)
            .min_size(min_h)
            .max_size(max_h)
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                Self::with_muted_selection(ui, top_focused, |ui| {
                let top_rect = ui.max_rect();
                if !self.modal_open() && !egui::Popup::is_any_open(ui.ctx()) {
                    let press_pos = ui.input(|i| i.pointer.primary_pressed().then(|| i.pointer.interact_pos()).flatten());
                    if press_pos.is_some_and(|p| top_rect.contains(p) && !self.pointer_in_active_flyout(ui.ctx(), p)) {
                        self.detail_nav.detail_next_focus.set(Some((Focus::Detail, false)));
                    }
                }
                let top_wrap_w = (ui.available_width() - 10.0).max(64.0);
                egui::ScrollArea::both()
                    .id_salt(("detail_top", s.key.as_str()))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_max_width(top_wrap_w);
                        self.detail_access_notices_ui(ui, linked, DetailAccessCtx { editable, foreign: foreign.as_deref(), locked: locked.as_ref(), space_after_locked: false }, actions);
                        self.detail_grey_notices_ui(ui, s, editable, false, actions);
                        self.not_offered_ui(ui, s);
                        self.unnamed_line(ui, s, cur);
                        ui.add_space(4.0);
                        // Compact active-value pill grid
                        let sys = self.system_in(self.target);
                        let shown = |v: i64| Some(v) == cur || (s.offerable(v) && (s.established(v) || self.allow_unobserved) && s.other_system(v, sys.as_deref()).is_none());
                        let pill_opts: Vec<(i64, String)> = s.values.iter().filter(|(v, _)| shown(*v)).cloned().collect();
                        let rects_id = egui::Id::unique(("detail_pill_centers", s.key.as_str(), self.target));
                        let prev_centers: Vec<(f32, f32)> = ui.ctx().data(|d| d.get_temp::<Vec<(f32, f32)>>(rects_id)).unwrap_or_default();
                        let pill_cursor = if top_focused && !pill_opts.is_empty() {
                            let cur_pos = cur.and_then(|c| pill_opts.iter().position(|(v, _)| *v == c));
                            let mut next = self.detail_nav.detail_cursor.get().map(|i| i.min(pill_opts.len() - 1)).or(cur_pos).unwrap_or(0);
                            let dx = self.detail_nav.detail_key_x.replace(0);
                            let dy = self.detail_nav.detail_key_step.replace(0);
                            if dx < 0 {
                                if next == 0 {
                                    self.detail_nav.detail_next_focus.set(Some((Focus::Items, false)));
                                } else {
                                    next -= 1;
                                    self.detail_nav.detail_scroll_cursor.set(true);
                                }
                            } else if dx > 0 {
                                if next + 1 >= pill_opts.len() {
                                    self.detail_nav.detail_next_focus.set(Some((Focus::Detail, true)));
                                    self.detail_nav.detail_sub_cursor.set(Some(0));
                                    self.detail_nav.detail_sub_scroll.set(true);
                                } else {
                                    next += 1;
                                    self.detail_nav.detail_scroll_cursor.set(true);
                                }
                            }
                            if dy != 0 {
                                if prev_centers.len() == pill_opts.len() {
                                    let (cx, cy) = prev_centers[next];
                                    if dy > 0 {
                                        let min_y = prev_centers.iter().filter(|(_, py)| *py > cy + 8.0).map(|(_, py)| *py).fold(f32::INFINITY, f32::min);
                                        if min_y.is_finite() {
                                            if let Some((best, _)) = prev_centers.iter().enumerate()
                                                .filter(|(_, (_, py))| (*py - min_y).abs() <= 10.0)
                                                .min_by(|(_, (ax, _)), (_, (bx, _))| (ax - cx).abs().total_cmp(&(bx - cx).abs()))
                                            {
                                                next = best;
                                                self.detail_nav.detail_scroll_cursor.set(true);
                                            }
                                        } else {
                                            self.detail_nav.detail_next_focus.set(Some((Focus::Detail, true)));
                                            self.detail_nav.detail_sub_cursor.set(Some(0));
                                            self.detail_nav.detail_sub_scroll.set(true);
                                        }
                                    } else {
                                        let max_y = prev_centers.iter().filter(|(_, py)| *py < cy - 8.0).map(|(_, py)| *py).fold(f32::NEG_INFINITY, f32::max);
                                        if max_y.is_finite() {
                                            if let Some((best, _)) = prev_centers.iter().enumerate()
                                                .filter(|(_, (_, py))| (max_y - *py).abs() <= 10.0)
                                                .min_by(|(_, (ax, _)), (_, (bx, _))| (ax - cx).abs().total_cmp(&(bx - cx).abs()))
                                            {
                                                next = best;
                                                self.detail_nav.detail_scroll_cursor.set(true);
                                            }
                                        }
                                    }
                                } else if dy > 0 && next + 1 >= pill_opts.len() {
                                    self.detail_nav.detail_next_focus.set(Some((Focus::Detail, true)));
                                    self.detail_nav.detail_sub_cursor.set(Some(0));
                                    self.detail_nav.detail_sub_scroll.set(true);
                                } else if let Some(ni) = crate::window::keys::step_in(pill_opts.len(), next, dy) {
                                    next = ni;
                                    self.detail_nav.detail_scroll_cursor.set(true);
                                }
                            }
                            self.detail_nav.detail_cursor.set(Some(next));
                            Some(next)
                        } else {
                            if top_focused {
                                let dx = self.detail_nav.detail_key_x.replace(0);
                                let dy = self.detail_nav.detail_key_step.replace(0);
                                if dx < 0 {
                                    self.detail_nav.detail_next_focus.set(Some((Focus::Items, false)));
                                } else if dx > 0 || dy > 0 {
                                    self.detail_nav.detail_next_focus.set(Some((Focus::Detail, true)));
                                    self.detail_nav.detail_sub_cursor.set(Some(0));
                                    self.detail_nav.detail_sub_scroll.set(true);
                                }
                            } else if !bot_focused {
                                let _ = self.detail_nav.detail_key_x.replace(0);
                            }
                            None
                        };
                        let activate_pill = top_focused && self.detail_nav.detail_key_activate.replace(false);
                        let mut centers: Vec<(f32, f32)> = Vec::with_capacity(pill_opts.len());
                        ui.horizontal_wrapped(|ui| {
                            for (pi, &(v, ref label)) in pill_opts.iter().enumerate() {
                                let never = s.never_offered(v);
                                let seen = s.established(v) && never.is_none();
                                let refused = s.refused.contains(&v);
                                let opt_grey = self.option_grey(s, v, self.target, self.menu_shown().as_deref());
                                let dp = drill.iter().find(|d| d.option == *label);
                                let base = match dp {
                                    Some(d) if d.edited > 0 => format!("{label} ·{}", d.edited),
                                    _ => label.clone(),
                                };
                                let base = if opt_grey.is_some() { format!("{base} (greyed)") } else { base };
                                let shown_lbl = if self.show_raw { format!("{base} [{v}]") } else { base };
                                let mut text = RichText::new(shown_lbl);
                                if Some(v) == cur {
                                    text = text.strong().color(if changed { tone::edit(ui.visuals()) } else { tone::chosen_text(ui.visuals()) });
                                } else if refused {
                                    text = text.color(tone::caution(ui.visuals()));
                                } else if opt_grey.is_some() || !seen {
                                    text = text.color(tone::weak(ui.visuals()));
                                    if !seen { text = text.italics(); }
                                }
                                if foreign.is_some() { text = text.weak(); }
                                let mut hover = s.option_help(v)
                                    .map(|h| format!("{h}\n\n{}", self.help_hover(s.option_help_from_file.contains(&v), &self.schema.help_src)))
                                    .unwrap_or_default();
                                if let Some((why, _)) = &opt_grey {
                                    hover = if hover.is_empty() { why.clone() } else { format!("{hover}\n\n{why}") };
                                }
                                if !seen {
                                    let unseen = match never {
                                        Some(n) => format!("The camera's menus never offer this value: {}", n.why),
                                        None => UNPROVED_HOVER.to_string(),
                                    };
                                    hover = if hover.is_empty() { unseen } else { format!("{hover}\n\n{unseen}") };
                                }
                                if refused {
                                    hover = if hover.is_empty() { REFUSED_HOVER.to_string() } else { format!("{hover}\n\n{REFUSED_HOVER}") };
                                }
                                if let Some(d) = dp {
                                    let hint = format!("Click to set active to {label}; edit its {} parameters below", d.count);
                                    hover = if hover.is_empty() { hint } else { format!("{hover}\n\n{hint}") };
                                }
                                let resp = ui.add_enabled(can_edit, egui::Button::selectable(Some(v) == cur, text)).on_hover_text(hover);
                                centers.push((resp.rect.center().x, resp.rect.center().y));
                                if Some(pi) == pill_cursor {
                                    ui.painter().rect_stroke(resp.rect, 2.0, egui::Stroke::new(1.5_f32, tone::focus(ui.visuals())), egui::StrokeKind::Inside);
                                    if self.detail_nav.detail_scroll_cursor.replace(false) {
                                        resp.scroll_to_me(None);
                                    }
                                }
                                if resp.clicked() {
                                    self.detail_nav.detail_cursor.set(Some(pi));
                                    self.detail_nav.detail_next_focus.set(Some((Focus::Detail, false)));
                                }
                                if resp.clicked() || (can_edit && activate_pill && Some(pi) == pill_cursor) {
                                    chosen = Some(v);
                                    if dp.is_some() {
                                        self.inspect_opt.borrow_mut().insert(s.key.clone(), label.clone());
                                    }
                                }
                            }
                        });
                        ui.ctx().data_mut(|d| d.insert_temp(rects_id, centers));
                        if changed {
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(format!("Original: {}", Self::describe(s, orig))).small().color(tone::weak(ui.visuals())));
                                ui.add_enabled_ui(editable, |ui| {
                                    if ui.small_button("Revert")
                                        .on_hover_text(format!("Revert to {}", Self::describe(s, orig)))
                                        .on_disabled_hover_text("View only: this file cannot be edited, so nothing is reverted.")
                                        .clicked()
                                    {
                                        actions.extend(self.revert_actions(std::slice::from_ref(s), self.target));
                                    }
                                });
                            });
                        }
                        if let Some((words, fix)) = self.put_back_choice(linked, self.target) {
                            let hover = Self::put_back_hover(&words);
                            ui.add_enabled_ui(editable, |ui| {
                                if ui.small_button(words).on_hover_text(hover).clicked() {
                                    actions.extend(fix);
                                }
                            });
                        }
                        ui.add_space(4.0);
                        let used_h = ui.min_rect().height();
                        if prev_nat.is_none_or(|p| (p - used_h).abs() > 1.5) {
                            ui.ctx().data_mut(|d| d.insert_temp(nat_id, used_h));
                            if !manual {
                                ui.ctx().request_repaint();
                            }
                        }
                    });
                });
            });
        if let Some(resize_resp) = ui.ctx().read_response(split_id.with("__resize")) {
            if crate::window::widgets::splitter_double_clicked(ui.ctx(), resize_resp.rect) {
                ui.ctx().data_mut(|d| d.insert_temp(manual_id, false));
                ui.ctx().request_repaint();
            } else if resize_resp.dragged() {
                ui.ctx().data_mut(|d| d.insert_temp(manual_id, true));
            }
        }
        if chosen != cur {
            if let Some(v) = chosen {
                actions.push(Action::Set(self.target, s.slot(), v));
            }
        }

        let mut inspected_opt = self.inspect_opt.borrow().get(&s.key).cloned()
            .filter(|opt| drill.iter().any(|d| d.option == *opt))
            .or_else(|| cur.and_then(|v| s.label_for(v)).filter(|lbl| drill.iter().any(|d| d.option == *lbl)).map(str::to_string))
            .unwrap_or_else(|| drill[0].option.clone());
        let fam_title = drill[0].family_title.clone();
        let dy = if bot_focused { self.detail_nav.detail_key_step.replace(0) } else { 0 };
        let dx = if bot_focused { self.detail_nav.detail_key_x.replace(0) } else { 0 };
        let mut bot_activate = bot_focused && self.detail_nav.detail_key_activate.replace(false);
        let mut bot_val_step = if bot_focused { self.detail_nav.detail_key_val_step.replace(0) } else { 0 };
        let mut bot_scroll = bot_focused && self.detail_nav.detail_sub_scroll.replace(false);
        if bot_focused && self.detail_nav.detail_sub_cursor.get().unwrap_or(0) == 0 && bot_val_step != 0 && !drill.is_empty() {
            let pos = drill.iter().position(|d| d.option == inspected_opt).unwrap_or(0);
            if let Some(ni) = crate::window::keys::step_in(drill.len(), pos, bot_val_step) {
                inspected_opt = drill[ni].option.clone();
                self.inspect_opt.borrow_mut().insert(s.key.clone(), inspected_opt.clone());
            }
            bot_val_step = 0;
        }

        let sub_rows = self.option_page_rows(group_rows, s, &inspected_opt);
        let sub_lines = self.option_page_lines(&sub_rows);
        let has_inline_folds = sub_lines.iter().any(|l| matches!(l, Line::Heading { depth: 0, .. }));
        let stops = self.collect_inline_stops(ui.ctx(), doc, InlineOwner { owner_name: &s.name, owner_key: &s.key, option: &inspected_opt, sub_rows: &sub_rows, sub_lines: &sub_lines }, self.detail_nav.inline_fold_cmd.get());
        let mut active_stop: Option<usize> = None;
        let mut open_opt_combo = false;
        if bot_focused {
            let mut cur_stop = self.detail_nav.detail_sub_cursor.get().unwrap_or(0).min(stops.len().saturating_sub(1));
            if dy < 0 && cur_stop == 0 {
                self.detail_nav.detail_next_focus.set(Some((Focus::Detail, false)));
                self.detail_nav.detail_scroll_cursor.set(true);
            } else if dy != 0 {
                cur_stop = crate::window::keys::step_in(stops.len(), cur_stop, dy).unwrap_or(0);
            }
            self.detail_nav.detail_sub_cursor.set(Some(cur_stop));
            match stops.get(cur_stop) {
                Some(InlineStop::OptCombo) => {
                    if dx < 0 {
                        self.detail_nav.detail_next_focus.set(Some((Focus::Detail, false)));
                        self.detail_nav.detail_scroll_cursor.set(true);
                    } else if bot_activate {
                        open_opt_combo = true;
                        bot_activate = false;
                    }
                }
                Some(InlineStop::Heading { head_id, default_open }) => {
                    let mut st = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), *head_id, *default_open);
                    let open = self.detail_nav.inline_fold_cmd.get().unwrap_or_else(|| st.is_open());
                    if bot_activate || (dx > 0 && !open) || (dx < 0 && open) {
                        st.set_open(!open);
                        st.store(ui.ctx());
                        ui.ctx().request_repaint();
                        bot_activate = false;
                    } else if dx < 0 {
                        self.detail_nav.detail_next_focus.set(Some((Focus::Detail, false)));
                        self.detail_nav.detail_scroll_cursor.set(true);
                    }
                }
                Some(InlineStop::Row) if dx < 0 => {
                    self.detail_nav.detail_next_focus.set(Some((Focus::Detail, false)));
                    self.detail_nav.detail_scroll_cursor.set(true);
                }
                Some(InlineStop::Row) | None => {}
            }
            active_stop = Some(cur_stop);
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                Self::with_pane_focus(ui, bot_focused, |ui| {
                let bot_rect = ui.max_rect();
                if !self.modal_open() && !egui::Popup::is_any_open(ui.ctx()) {
                    let press_pos = ui.input(|i| i.pointer.primary_pressed().then(|| i.pointer.interact_pos()).flatten());
                    if press_pos.is_some_and(|p| bot_rect.contains(p) && !self.pointer_in_active_flyout(ui.ctx(), p)) {
                        self.detail_nav.detail_next_focus.set(Some((Focus::Detail, true)));
                    }
                }
                let hdr_resp = ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Parameters:").strong());
                    let mut picked_opt = inspected_opt.clone();
                    let cb_resp = egui::ComboBox::from_id_salt(("inline_drill_opt", s.key.as_str(), self.target))
                        .width(120.0)
                        .selected_text(inspected_opt.as_str())
                        .show_ui(ui, |ui| {
                            full_width_combo_menu(ui, |ui| {
                                for d in &drill {
                                    let lbl = if d.edited > 0 {
                                        format!("{} ({} edited)", d.option, d.edited)
                                    } else {
                                        d.option.clone()
                                    };
                                    ui.selectable_value(&mut picked_opt, d.option.clone(), lbl);
                                }
                            });
                        });
                    if cb_resp.response.clicked() {
                        self.detail_nav.detail_next_focus.set(Some((Focus::Detail, true)));
                        self.detail_nav.detail_sub_cursor.set(Some(0));
                    }
                    if open_opt_combo {
                        egui::Popup::open_id(ui.ctx(), cb_resp.response.id.with("popup"));
                    }
                    if picked_opt != inspected_opt {
                        inspected_opt = picked_opt.clone();
                        self.inspect_opt.borrow_mut().insert(s.key.clone(), picked_opt);
                    }
                    if ui.small_button("Open in center pane").on_hover_text("Open all parameters in the center list with full help text").clicked() {
                        *self.open_drill.borrow_mut() = Some((s.key.clone(), s.name.clone(), inspected_opt.clone()));
                    }
                    if ui.small_button("Compare all").on_hover_text(format!("Compare all columns side by side in {fam_title}")).clicked() {
                        *self.open_table.borrow_mut() = Some(fam_title);
                    }
                    cb_resp.response.rect
                });
                if active_stop == Some(0) {
                    ui.painter().rect_stroke(hdr_resp.inner, 2.0, egui::Stroke::new(1.5_f32, tone::focus(ui.visuals())), egui::StrokeKind::Inside);
                }
                if has_inline_folds {
                    ui.horizontal_wrapped(|ui| {
                        if ui.small_button("Expand all").on_hover_text("Expand all parameter sections below").clicked() {
                            self.detail_nav.inline_fold_cmd.set(Some(true));
                            ui.ctx().request_repaint();
                        }
                        if ui.small_button("Collapse all").on_hover_text("Collapse all parameter sections below").clicked() {
                            self.detail_nav.inline_fold_cmd.set(Some(false));
                            ui.ctx().request_repaint();
                        }
                    });
                }
                ui.add_space(4.0);

                let params_wrap_w = (ui.available_width() - 10.0).max(64.0);
                egui::ScrollArea::both()
                    .id_salt(("detail_params", s.key.as_str(), inspected_opt.as_str()))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_max_width(params_wrap_w);
                        if sub_rows.is_empty() {
                            ui.label(RichText::new("No parameters stored for this option.").small().color(tone::weak(ui.visuals())));
                        } else {
                            let mut nav = InlineParamNav {
                                active_stop,
                                activate: bot_activate,
                                val_step: bot_val_step,
                                scroll: &mut bot_scroll,
                                next_cursor: None,
                            };
                            self.inline_param_lines(ui, doc, InlineOwner { owner_name: &s.name, owner_key: &s.key, option: &inspected_opt, sub_rows: &sub_rows, sub_lines: &sub_lines }, editable, actions, &mut nav);
                            if let Some(idx) = nav.next_cursor {
                                self.detail_nav.detail_next_focus.set(Some((Focus::Detail, true)));
                                self.detail_nav.detail_sub_cursor.set(Some(idx));
                            }
                        }
                        if self.schema.camera.families.iter().any(|f| f.copy_reset && f.owner_row == s.row) {
                            ui.add_space(6.0);
                            ui.separator();
                            self.pp_copy_reset_ui(ui, group_rows, s, &inspected_opt, editable, ("hybrid_pp", s.key.as_str()), actions);
                        }
                        if self.expert_tech_details() || self.expert_record_pages() || self.show_raw || cur.is_some_and(|v| (changed && s.acceptance(v).is_some()) || self.other_system_words(s, v, self.target).is_some()) {
                            ui.add_space(8.0);
                            ui.separator();
                            self.detail_expert_footer_ui(ui, doc, linked, FooterState { cur, changed, mention_linked: false }, actions);
                        }
                    });
                });
            });
        if let Some(m) = next_ai_mode {
            self.set_ai_help_mode(m);
        }
    }

    pub(super) fn inline_param_row(
        &self,
        ui: &mut egui::Ui,
        doc: &Doc,
        row: &[Setting],
        ctx: InlineRowCtx<'_>,
        actions: &mut Vec<Action>,
    ) -> bool {
        let InlineRowCtx { label_w, editable, focused, key_activate, key_val_step, scroll } = ctx;
        let p = &row[0];
        let edited = row.iter().any(|l| self.changed(l));
        let orig_val = doc.original_value(self.target, p.slot());
        let mut lbl = RichText::new(self.setting_title(p));
        if edited {
            lbl = lbl.strong().color(tone::edit(ui.visuals()));
        }
        let mut hover_parts: Vec<String> = vec![p.name.clone()];
        let help_tip = self.setting_hover_help(p);
        if !help_tip.is_empty() {
            hover_parts.push(help_tip);
        }
        if edited {
            hover_parts.push(format!("Original: {}", Self::describe(p, orig_val)));
        }
        if let Some((why, _)) = self.locked_why(p, self.target) {
            hover_parts.push(why);
        }
        let gauge = self.edit_range(p).and_then(|(lo, hi)| {
            let step = p.step.unwrap_or(1).max(1);
            let cur = doc.value(self.target, p.slot())?;
            gauge_geometry(lo, hi, step).map(|bipolar| (cur, lo, hi, step, bipolar))
        });
        let can_drag_gauge = editable && p.scalar && row.iter().all(|l| self.shape_ok(l)) && self.locked_why(p, self.target).is_none();
        let lbl_resp = ui.allocate_ui_with_layout(
            egui::vec2(label_w, ui.spacing().interact_size.y + if gauge.is_some() { 11.0 } else { 0.0 }),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(label_w);
                ui.spacing_mut().item_spacing.y = 2.0;
                let r = ui.add(egui::Label::new(lbl).wrap().sense(egui::Sense::click())).on_hover_text(hover_parts.join("\n\n"));
                if let Some((cur, lo, hi, step, bipolar)) = gauge {
                    let gw = (label_w - 6.0).clamp(48.0, 128.0);
                    if let Some(next_v) = paint_range_gauge(ui, ("in_g", &p.key, self.target), RangeGaugeSpec { cur_val: cur, lo, hi, step, bipolar, width: gw, editable: can_drag_gauge, edited }) {
                        actions.push(Action::Set(self.target, p.slot(), next_v));
                    }
                }
                r
            },
        ).inner;
        let ctrl_resp = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            self.compact_editor_nav(ui, self.target, p, CompactNavOpts { editable, combo_width: 120.0, key_activate, key_val_step }, actions);
            if edited {
                ui.add_enabled_ui(editable, |ui| {
                    if ui.small_button("↺")
                        .on_hover_text(format!("Revert to {}", Self::describe(p, orig_val)))
                        .on_disabled_hover_text("View only: this file cannot be edited.")
                        .clicked()
                    {
                        actions.extend(self.revert_actions(row, self.target));
                    }
                });
            }
        }).response;
        let row_rect = lbl_resp.rect.union(ctrl_resp.rect);
        if focused {
            ui.painter().rect_stroke(row_rect, 2.0, egui::Stroke::new(1.5_f32, tone::focus(ui.visuals())), egui::StrokeKind::Inside);
            if *scroll {
                *scroll = false;
                lbl_resp.scroll_to_me(None);
            }
        }
        lbl_resp.clicked() || ui.input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|pt| row_rect.contains(pt)))
    }

    pub(super) fn collect_inline_stops(
        &self,
        ctx: &egui::Context,
        doc: &Doc,
        owner: InlineOwner<'_>,
        fold_cmd: Option<bool>,
    ) -> Vec<InlineStop> {
        let InlineOwner { owner_name, owner_key, option, sub_rows, sub_lines } = owner;
        let mut stops = vec![InlineStop::OptCombo];
        let mut i = 0usize;
        while i < sub_lines.len() {
            match &sub_lines[i] {
                Line::Heading { label, depth: 0, .. } => {
                    let mut end = i + 1;
                    while end < sub_lines.len() {
                        match &sub_lines[end] {
                            Line::Heading { depth: 0, .. } | Line::Row { depth: 0, .. } | Line::Screen { depth: 0, .. } | Line::More | Line::Mode(_) => break,
                            _ => end += 1,
                        }
                    }
                    let slice = &sub_lines[(i + 1)..end];
                    let total = slice.iter().filter(|l| matches!(l, Line::Row { .. })).count();
                    let edited_cnt = slice.iter().filter(|l| matches!(l, Line::Row { index, .. } if sub_rows[*index].iter().any(|x| self.changed(x)))).count();
                    if total > 0 {
                        let head_id = egui::Id::unique(("inline_head", owner_key, option, label.as_str(), i));
                        stops.push(InlineStop::Heading { head_id, default_open: edited_cnt > 0 });
                        let open = fold_cmd.unwrap_or_else(|| egui::collapsing_header::CollapsingState::load_with_default_open(ctx, head_id, edited_cnt > 0).is_open());
                        if open {
                            for l in slice {
                                if let Line::Row { index, .. } = l {
                                    if !self.zebra_inline_skip(doc, owner_name, option, sub_rows, &sub_rows[*index]) {
                                        stops.push(InlineStop::Row);
                                    }
                                }
                            }
                        }
                    }
                    i = end;
                }
                Line::Row { index, .. } => {
                    if !self.zebra_inline_skip(doc, owner_name, option, sub_rows, &sub_rows[*index]) {
                        stops.push(InlineStop::Row);
                    }
                    i += 1;
                }
                _ => i += 1,
            }
        }
        stops
    }

    pub(super) fn inline_param_lines(
        &self,
        ui: &mut egui::Ui,
        doc: &Doc,
        owner: InlineOwner<'_>,
        editable: bool,
        actions: &mut Vec<Action>,
        nav: &mut InlineParamNav<'_>,
    ) {
        let InlineOwner { owner_name, owner_key, option, sub_rows, sub_lines } = owner;
        if let Some((is_lower, sv, rv, lv, ire_max)) = self.zebra_inline_meta(doc, owner_name, option, sub_rows) {
            crate::pages::camera_panels::paint_zebra_ire_card(ui, is_lower, sv, rv, lv, ire_max);
            ui.add_space(4.0);
        }
        let mut grid_seq = 0usize;
        let mut stop_idx = 1usize;
        let flush_grid = |ui: &mut egui::Ui, rows_buf: &mut Vec<(usize, usize)>, seq: &mut usize, actions: &mut Vec<Action>, nav: &mut InlineParamNav<'_>| {
            if rows_buf.is_empty() {
                return;
            }
            let has_choice = rows_buf.iter().any(|&(idx, _)| {
                let p = &sub_rows[idx][0];
                self.edit_range(p).is_none() && p.values.len() >= 2
            });
            let has_edited = rows_buf.iter().any(|&(idx, _)| sub_rows[idx].iter().any(|l| self.changed(l)));
            let ctrl_w = (if has_choice { 132.0 } else { 104.0 }) + if has_edited { 28.0 } else { 0.0 };
            let label_w = (ui.available_width() - ctrl_w - 14.0).max(110.0);
            let id = ("inline_grid", owner_key, option, *seq);
            *seq += 1;
            egui::Grid::new(id).num_columns(2).striped(true).spacing([8.0, 4.0]).show(ui, |ui| {
                for &(idx, s_idx) in rows_buf.iter() {
                    let focused = nav.active_stop == Some(s_idx);
                    if self.inline_param_row(
                        ui,
                        doc,
                        &sub_rows[idx],
                        InlineRowCtx {
                            label_w,
                            editable,
                            focused,
                            key_activate: focused && nav.activate,
                            key_val_step: if focused { nav.val_step } else { 0 },
                            scroll: nav.scroll,
                        },
                        actions,
                    ) {
                        nav.next_cursor = Some(s_idx);
                    }
                    ui.end_row();
                }
            });
            rows_buf.clear();
        };

        let mut i = 0usize;
        let mut flat_buf: Vec<(usize, usize)> = Vec::new();
        while i < sub_lines.len() {
            match &sub_lines[i] {
                Line::Row { index, depth: 0 } => {
                    if !self.zebra_inline_skip(doc, owner_name, option, sub_rows, &sub_rows[*index]) {
                        flat_buf.push((*index, stop_idx));
                        stop_idx += 1;
                    }
                    i += 1;
                }
                Line::Heading { label, depth: 0, .. } => {
                    flush_grid(ui, &mut flat_buf, &mut grid_seq, actions, nav);
                    let mut end = i + 1;
                    while end < sub_lines.len() {
                        match &sub_lines[end] {
                            Line::Heading { depth: 0, .. } | Line::Row { depth: 0, .. } | Line::Screen { depth: 0, .. } | Line::More | Line::Mode(_) => break,
                            _ => end += 1,
                        }
                    }
                    let slice = &sub_lines[(i + 1)..end];
                    let total = slice.iter().filter(|l| matches!(l, Line::Row { .. })).count();
                    let edited_cnt = slice.iter().filter(|l| matches!(l, Line::Row { index, .. } if sub_rows[*index].iter().any(|x| self.changed(x)))).count();
                    if total > 0 {
                        let head_stop = stop_idx;
                        stop_idx += 1;
                        let head_text = if edited_cnt > 0 {
                            RichText::new(format!("{label} ({edited_cnt} edited)")).strong().color(tone::edit(ui.visuals()))
                        } else {
                            RichText::new(format!("{label} ({total})")).strong()
                        };
                        let head_id = egui::Id::unique(("inline_head", owner_key, option, label.as_str(), i));
                        let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), head_id, edited_cnt > 0);
                        if let Some(open_cmd) = self.detail_nav.inline_fold_cmd.get() {
                            if open_cmd != state.is_open() {
                                state.toggle(ui);
                            }
                        }
                        let open_now = state.is_open();
                        let row_slots: Vec<(usize, usize)> = if open_now {
                            slice.iter().filter_map(|l| match l {
                                Line::Row { index, .. } => {
                                    if self.zebra_inline_skip(doc, owner_name, option, sub_rows, &sub_rows[*index]) {
                                        return None;
                                    }
                                    let s_idx = stop_idx;
                                    stop_idx += 1;
                                    Some((*index, s_idx))
                                }
                                _ => None,
                            }).collect()
                        } else {
                            Vec::new()
                        };
                        let hdr = state.show_header(ui, |ui| {
                            ui.add(egui::Label::new(head_text).selectable(false))
                        });
                        let (toggle_resp, header_inner, _) = hdr.body(|ui| {
                            let mut slot_pos = 0usize;
                            let mut sub_buf: Vec<(usize, usize)> = Vec::new();
                            for l in slice {
                                match l {
                                    Line::Heading { label: sub_lbl, .. } => {
                                        flush_grid(ui, &mut sub_buf, &mut grid_seq, actions, nav);
                                        ui.label(RichText::new(sub_lbl).small().strong().color(tone::weak(ui.visuals())));
                                    }
                                    Line::Row { index, .. } => {
                                        if self.zebra_inline_skip(doc, owner_name, option, sub_rows, &sub_rows[*index]) {
                                            continue;
                                        }
                                        let s_idx = row_slots.get(slot_pos).map_or(usize::MAX, |(_, s)| *s);
                                        slot_pos += 1;
                                        sub_buf.push((*index, s_idx));
                                    }
                                    _ => {}
                                }
                            }
                            flush_grid(ui, &mut sub_buf, &mut grid_seq, actions, nav);
                        });
                        if nav.active_stop == Some(head_stop) {
                            let hrect = toggle_resp.rect.union(header_inner.response.rect);
                            ui.painter().rect_stroke(hrect, 2.0_f32, egui::Stroke::new(1.5_f32, tone::focus(ui.visuals())), egui::StrokeKind::Inside);
                            if *nav.scroll {
                                *nav.scroll = false;
                                header_inner.response.scroll_to_me(None);
                            }
                        }
                        if toggle_resp.clicked() || header_inner.response.clicked() {
                            nav.next_cursor = Some(head_stop);
                        }
                    }
                    i = end;
                }
                Line::Row { index, .. } => {
                    flat_buf.push((*index, stop_idx));
                    stop_idx += 1;
                    i += 1;
                }
                _ => i += 1,
            }
        }
        flush_grid(ui, &mut flat_buf, &mut grid_seq, actions, nav);
    }

    /// Compact stepped dropdown (`[ − ] [ ComboBox ▾ ] [ + ]`) for ordered numeric/stop enums (`is_ordered_scale`),
    /// centering the active value on popup open and supporting `Focus::Detail` stepping + Enter/Space commit.
    pub(super) fn stepped_scale_ui(
        &self,
        ui: &mut egui::Ui,
        section: usize,
        s: &Setting,
        (cur, orig): (Option<i64>, Option<i64>),
        can_edit: bool,
        weak: bool,
    ) -> Option<i64> {
        let raw_cur = cur;
        let changed = cur != orig;
        let cur = cur.and_then(|v| clamped_scale_floor(s, v).map(|(fv, _)| fv)).or(cur);
        let orig = orig.and_then(|v| clamped_scale_floor(s, v).map(|(fv, _)| fv)).or(orig);
        let sys = self.system_in(section);
        let shown = |v: i64| {
            Some(v) == cur
                || (s.offerable(v)
                    && (s.established(v) || self.allow_unobserved)
                    && s.other_system(v, sys.as_deref()).is_none())
        };
        let opts: Vec<(i64, String)> = s.values.iter().filter(|(v, _)| shown(*v)).cloned().collect();
        if opts.is_empty() {
            return None;
        }
        let cur_idx = cur.and_then(|c| opts.iter().position(|(v, _)| *v == c));
        let in_focus = self.mode == Mode::Edit
            && self.workspace_pane_focused(ui.ctx(), Focus::Detail)
            && !self.detail_nav.detail_pane_sub.get()
            && !egui::Popup::is_any_open(ui.ctx());
        let cursor_idx = if in_focus {
            let base = self.detail_nav.detail_cursor.get().map(|i| i.min(opts.len() - 1)).or(cur_idx).unwrap_or(0);
            let step = self.detail_nav.detail_key_step.replace(0);
            let next = crate::window::keys::step_in(opts.len(), base, step);
            self.detail_nav.detail_cursor.set(next);
            self.detail_nav.detail_scroll_cursor.set(false);
            next
        } else {
            None
        };
        let activate = in_focus && self.detail_nav.detail_key_activate.replace(false);
        let mut chosen: Option<i64> = None;
        let step_down_ok = can_edit && cur_idx.is_some_and(|i| i > 0);
        let step_up_ok = can_edit && cur_idx.is_some_and(|i| i + 1 < opts.len());
        let selected_label = cur_idx
            .map(|i| {
                let l = &opts[i].1;
                if self.show_raw { format!("{l} [{}]", raw_cur.unwrap_or(opts[i].0)) } else { l.clone() }
            })
            .unwrap_or_else(|| Self::describe(s, cur));

        let h = stepper_height(ui);
        let resp = ui.scope(|ui| {
            ui.spacing_mut().interact_size.y = h;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.set_min_height(h);
                if named(ui.add_enabled(step_down_ok, egui::Button::new(" − ").min_size(egui::vec2(h, h))), &format!("{}: previous value", s.name)).clicked() {
                    if let Some(i) = cur_idx.filter(|&i| i > 0) {
                        chosen = Some(opts[i - 1].0);
                    }
                }
            let pop_key = ui.scope_id().with(("scale_pop_open", section, s.key.as_str()));
            let need_scroll = !ui.ctx().data(|d| d.get_temp::<bool>(pop_key)).unwrap_or(false);
            let combo_w = (ui.available_width() - 72.0).clamp(130.0, 230.0);
            ui.add_enabled_ui(can_edit, |ui| {
                let ir = egui::ComboBox::from_id_salt(("scale_combo", s.key.as_str(), section))
                    .width(combo_w)
                    .selected_text(selected_label.as_str())
                    .show_ui(ui, |ui| {
                        full_width_combo_menu(ui, |ui| {
                            for &(v, ref label) in &opts {
                                let never = s.never_offered(v);
                                let seen = s.established(v) && never.is_none();
                                let refused = s.refused.contains(&v);
                                let disp = if self.show_raw { format!("{label}  [{v}]") } else { label.clone() };
                                let widget_text: egui::WidgetText = if changed && Some(v) == orig {
                                    let btn_font = egui::TextStyle::Button.resolve(ui.style());
                                    let small_font = egui::TextStyle::Small.resolve(ui.style());
                                    let mut base_color = if Some(v) == cur {
                                        if changed { tone::edit(ui.visuals()) } else { tone::chosen_text(ui.visuals()) }
                                    } else if refused {
                                        tone::caution(ui.visuals())
                                    } else if !seen {
                                        tone::weak(ui.visuals())
                                    } else {
                                        ui.visuals().text_color()
                                    };
                                    if weak { base_color = base_color.gamma_multiply(0.6); }
                                    let mut job = egui::text::LayoutJob::default();
                                    let mut fmt = egui::TextFormat::simple(btn_font, base_color);
                                    if !seen && Some(v) != cur && !refused {
                                        fmt.italics = true;
                                    }
                                    job.append(&disp, 0.0, fmt);
                                    job.append("   ↑ original", 0.0, egui::TextFormat::simple(small_font, tone::note(ui.visuals())));
                                    job.into()
                                } else {
                                    let mut text = RichText::new(disp);
                                    if Some(v) == cur {
                                        text = text.strong().color(if changed { tone::edit(ui.visuals()) } else { tone::chosen_text(ui.visuals()) });
                                    } else if refused {
                                        text = text.color(tone::caution(ui.visuals()));
                                    } else if !seen {
                                        text = text.color(tone::weak(ui.visuals())).italics();
                                    }
                                    if weak { text = text.weak(); }
                                    text.into()
                                };
                                let r = ui.selectable_label(Some(v) == cur, widget_text);
                                if need_scroll && Some(v) == cur {
                                    r.scroll_to_me(Some(egui::Align::Center));
                                }
                                if r.clicked() && Some(v) != cur {
                                    chosen = Some(v);
                                }
                            }
                        });
                    });
                ui.ctx().data_mut(|d| d.insert_temp(pop_key, ir.inner.is_some()));
            });
                if named(ui.add_enabled(step_up_ok, egui::Button::new(" + ").min_size(egui::vec2(h, h))), &format!("{}: next value", s.name)).clicked() {
                    if let Some(i) = cur_idx.filter(|&i| i + 1 < opts.len()) {
                        chosen = Some(opts[i + 1].0);
                    }
                }
            }).response
        }).inner;
        if in_focus {
            ui.painter().rect_stroke(resp.rect, 2.0, egui::Stroke::new(1.5_f32, tone::focus(ui.visuals())), egui::StrokeKind::Inside);
            if let Some(ci) = cursor_idx {
                if Some(ci) != cur_idx {
                    ui.label(RichText::new(format!("Preview: {}  (Enter/Space to apply)", opts[ci].1)).small().color(tone::note(ui.visuals())));
                }
                if activate && can_edit && Some(opts[ci].0) != cur {
                    chosen = Some(opts[ci].0);
                }
            }
        }
        ui.label(RichText::new(format!("{} values (use − / + or dropdown)", opts.len())).small().color(tone::weak(ui.visuals())));
        chosen
    }

    /// The selected setting: where it is, its options (listed like the camera's picker),
    /// and the original / compare values. `linked` holds every record that stores this
    /// setting; the first one drives the display and the others follow it.
    pub(crate) fn detail_panel(&mut self, ui: &mut egui::Ui, tab: &str, group: &str, linked: &[Setting], editable: bool, actions: &mut Vec<Action>) {
        self.detail_panel_with_context(ui, DetailTarget { tab, group, linked, group_rows: None, editable }, actions, None);
    }

    pub(crate) fn detail_panel_with_context(
        &mut self,
        ui: &mut egui::Ui,
        target: DetailTarget<'_>,
        actions: &mut Vec<Action>,
        mut pick_out: Option<&mut Option<(String, String)>>,
    ) {
        let DetailTarget { tab, group, linked, group_rows, editable } = target;
        self.detail_nav.detail_ctx_custom_head.borrow_mut().take();
        let s = &linked[0];
        let cur_probe = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
        let mut all_subs = self.beside(s);
        if self.camera_layout() {
            all_subs.retain(|(x, _)| !self.is_family(x));
        }
        let has_subs = self.doc.is_some()
            && s.text.is_none()
            && self.edit_range_in(self.target, s).is_none()
            && s.values.len() >= 2
            && !self.visible_sub_choices(s, cur_probe, &all_subs).is_empty();
        let is_cat = !has_subs && self.doc.is_some() && s.text.is_none() && self.is_detail_categorized(self.target, s, cur_probe);
        let has_orients = !has_subs
            && !is_cat
            && self.doc.is_some()
            && self.has_orientation_owner_row(s)
            && !self.collect_orientation_rows(s.row[0].as_str(), self.target, self.expert_tech_details()).is_empty();
        let eff_scalar_probe = self.effective_scalar_in(s, self.target);
        let locked_probe = linked.iter().any(|l| self.locked_why(l, self.target).is_some());
        let shapes_ok_probe = linked.iter().all(|l| self.shape_ok(l));
        let arr_probe = (!eff_scalar_probe && s.index.is_none() && s.text.is_none())
            .then(|| self.doc.as_ref()?.edited.sections.get(self.target)?.get(s.id))
            .flatten()
            .is_some_and(|rec| rec.count > 1);
        let has_range_probe = self.edit_range_in(self.target, s).is_some() && cur_probe.is_some();
        let has_choices_probe = eff_scalar_probe && s.values.len() >= 2;
        let is_locked_range = has_range_probe && !(editable && eff_scalar_probe && shapes_ok_probe && !locked_probe);
        let is_locked_text = s.text.is_some()
            && !(editable
                && self.doc.as_ref().is_some_and(|d| d.edited.sections.get(self.target).and_then(|sec| sec.get(s.id)).is_some())
                && shapes_ok_probe
                && !locked_probe);
        let is_custom_widgets = self.doc.is_some()
            && !has_subs
            && !is_cat
            && !has_orients
            && (arr_probe || is_locked_range || is_locked_text || (s.text.is_none() && !has_range_probe && !has_choices_probe));
        let sub_kind = if has_subs {
            DetailSubKind::SubChoices
        } else if is_cat {
            DetailSubKind::Categorized
        } else if has_orients {
            DetailSubKind::Orientations
        } else if is_custom_widgets {
            DetailSubKind::CustomPanel
        } else {
            DetailSubKind::None
        };
        self.detail_nav.detail_sub_kind.set(sub_kind);
        if matches!(sub_kind, DetailSubKind::None | DetailSubKind::CustomPanel) && self.detail_nav.detail_pane_sub.get() {
            self.detail_nav.detail_pane_sub.set(false);
        }
        let detail_focused = self.workspace_pane_focused(ui.ctx(), Focus::Detail);
        let top_focused = match sub_kind {
            DetailSubKind::None | DetailSubKind::CustomPanel => detail_focused,
            DetailSubKind::SubChoices | DetailSubKind::Orientations => detail_focused && !self.detail_nav.detail_pane_sub.get(),
            DetailSubKind::Categorized => detail_focused && self.detail_nav.detail_pane_sub.get(),
            DetailSubKind::HybridParams => detail_focused && !self.detail_nav.detail_pane_sub.get(),
        };
        let prev_has_custom_widgets = !crate::window::widgets::detail_custom_widgets(ui.ctx()).is_empty();
        let has_nav_controls = (sub_kind != DetailSubKind::None && (sub_kind != DetailSubKind::CustomPanel || prev_has_custom_widgets))
            || s.text.is_some()
            || self.edit_range_in(self.target, s).is_some()
            || s.values.len() >= 2;

        let ctx_card = self.resolve_detail_context_card(tab, group, s, group_rows);
        if let Some(card) = ctx_card {
            Self::pane_focus_bar(ui, sub_kind != DetailSubKind::Categorized && top_focused);
            if sub_kind == DetailSubKind::CustomPanel {
                crate::window::widgets::clear_detail_custom_widgets(ui.ctx());
            }
            self.detail_pinned_setting_head_ui(
                ui,
                DetailTarget { tab, group, linked, group_rows, editable },
                sub_kind,
                top_focused,
                0.30,
                actions,
            );
            let ctx_tag = match &card {
                DetailContextCard::WbFineTune { opt, .. } => format!("wb:{opt}"),
                DetailContextCard::Custom { entry, .. } => format!("custom:{}", menu_rows::fold_id(&entry.path, &entry.at).join("/")),
            };
            let avail = ui.available_height();
            let min_h = 76.0_f32.min((avail * 0.28).max(48.0));
            let max_h = (avail - 140.0).max(min_h);
            let cap_frac = if avail < 620.0 { 0.38 } else { 0.45 };
            let auto_cap = (avail * cap_frac).clamp(min_h, max_h);
            let split_id = ui.scope_id().with("detail_ctx_split_top");
            self.nav_rail.detail_ctx_split_top_id = Some(split_id);
            let nat_id = egui::Id::unique(("detail_ctx_nat_h", tab, group, ctx_tag.as_str()));
            let manual_id = egui::Id::unique(("detail_ctx_manual", tab, group, ctx_tag.as_str()));
            let manual = ui.ctx().data(|d| d.get_temp::<bool>(manual_id)).unwrap_or(false);
            let prev_nat = ui.ctx().data(|d| d.get_temp::<f32>(nat_id));
            let def_h = prev_nat
                .map_or((avail * 0.42).clamp(min_h, auto_cap), |nh| (nh + 10.0).clamp(min_h, auto_cap));
            if !manual {
                if let Some(mut ps) = egui::containers::panel::PanelState::load(ui.ctx(), split_id) {
                    if (ps.outer_rect.height() - def_h).abs() > 1.5 {
                        ps.outer_rect.max.y = ps.outer_rect.min.y + def_h;
                        ui.ctx().data_mut(|d| d.insert_persisted(split_id, ps));
                    }
                }
            }
            let last_sel_id = egui::Id::unique(("detail_ctx_last_sel", tab, group));
            let scroll_left_id = egui::Id::unique(("detail_ctx_scroll_left", tab, group));
            let last_sel = ui.ctx().data(|d| d.get_temp::<String>(last_sel_id));
            let mut scroll_left = ui.ctx().data(|d| d.get_temp::<u8>(scroll_left_id)).unwrap_or(0);
            if last_sel.as_deref() != Some(s.key.as_str()) {
                ui.ctx().data_mut(|d| d.insert_temp(last_sel_id, s.key.clone()));
                scroll_left = 2;
            }
            let moved_sel = scroll_left > 0;
            let next_scroll_left = scroll_left.saturating_sub(1);
            ui.ctx().data_mut(|d| d.insert_temp(scroll_left_id, next_scroll_left));
            if scroll_left > 1 {
                ui.ctx().request_repaint();
            }

            egui::Panel::top("detail_ctx_split_top")
                .resizable(true)
                .default_size(def_h)
                .min_size(min_h)
                .max_size(max_h)
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    Self::with_muted_selection(ui, false, |ui| {
                        let mut closed_opts = false;
                        let hdr_top = ui.cursor().top();
                        match &card {
                            DetailContextCard::WbFineTune { opt, .. } => {
                                if self.doc.is_some() {
                                    ui.label(RichText::new(format!("{opt} fine-tune")).strong());
                                }
                            }
                            DetailContextCard::Custom { entry, .. } => {
                                let entry_fold_id = menu_rows::fold_id(&entry.path, &entry.at);
                                *self.detail_nav.detail_ctx_custom_head.borrow_mut() = Some(entry_fold_id.clone());
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(&entry.label).strong());
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.small_button("Close options").on_hover_text("Collapse options and return to the panel view").clicked() {
                                            self.release_non_text_focus(ui.ctx());
                                            self.item = None;
                                            self.item_key = None;
                                            self.item_line = None;
                                            self.item_no_record = None;
                                            self.item_head = Some(entry_fold_id.clone());
                                            self.detail_nav.detail_pane_sub.set(false);
                                            self.detail_nav.detail_custom_cursor.set(None);
                                            self.detail_nav.detail_prev_widget.set(None);
                                            self.detail_nav.detail_scroll_cursor.set(true);
                                            closed_opts = true;
                                            ui.ctx().request_repaint();
                                        }
                                    });
                                });
                            }
                        }
                        let hdr_h = (ui.cursor().top() - hdr_top).max(0.0);
                        let wrap_w = (ui.available_width() - 6.0).max(64.0);
                        egui::ScrollArea::vertical()
                            .id_salt(("detail_ctx_scroll", tab, group, ctx_tag.as_str()))
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.set_max_width(wrap_w);
                                match card {
                                    DetailContextCard::WbFineTune { vis, group_flat, .. } => {
                                        if let Some(doc) = &self.doc {
                                            let vis_refs: Vec<&(Setting, String)> = vis.iter().collect();
                                            self.wb_fine_tune_pads_ui(ui, doc, &group_flat, &vis_refs, editable, actions);
                                        }
                                    }
                                    DetailContextCard::Custom { entry, lines, sel_idx } => {
                                        let entry_fold_id = menu_rows::fold_id(&entry.path, &entry.at);
                                        let detail_tab = format!("__detail_md:{tab}");
                                        if let Some(open) = self.detail_nav.inline_fold_cmd.get() {
                                            if let Some(grp_rows) = group_rows {
                                                for id in self.heading_fold_ids(&lines, grp_rows, &entry_fold_id) {
                                                    let fk = Self::fold_key(&detail_tab, group, &id);
                                                    if open {
                                                        self.folded.remove(&fk);
                                                    } else {
                                                        self.folded.insert(fk);
                                                    }
                                                }
                                            }
                                        }
                                        if let Some(grp_rows) = group_rows {
                                            let foreign = self.foreign_a().is_some();
                                            let prev_focus = self.focus;
                                            let mut fold_click: Option<Vec<String>> = None;
                                            let mut card_pick: Option<(String, String)> = None;
                                            let mut card_line: Option<usize> = None;
                                            let mut card_norec: Option<(String, usize, i64)> = None;
                                            let mut card_pick_head: Option<Vec<String>> = None;
                                            let mut panel_ctx = crate::pages::menu_view::MenuPanelCtx {
                                                tab: &detail_tab, gname: group, active_rows: grp_rows, current: sel_idx, active_line: self.item_line,
                                                moved: moved_sel, editable, foreign, actions, fold: &mut fold_click, pick_item: &mut card_pick,
                                                pick_line: &mut card_line, pick_norec: &mut card_norec, pick_head: &mut card_pick_head, summary_row: None,
                                            };
                                            self.render_custom_entry_ui(ui, *entry, &lines, &mut panel_ctx);
                                            self.focus = prev_focus;
                                            if let Some(path) = fold_click {
                                                let keys: Vec<String> = self
                                                    .heading_fold_ids(&lines, grp_rows, &path)
                                                    .into_iter()
                                                    .map(|fid| Self::fold_key(&detail_tab, group, &fid))
                                                    .collect();
                                                let was_folded = keys.iter().all(|k| self.folded.contains(k));
                                                if was_folded {
                                                    for k in &keys {
                                                        self.folded.remove(k);
                                                    }
                                                } else {
                                                    for k in keys {
                                                        self.folded.insert(k);
                                                    }
                                                }
                                                ui.ctx().request_repaint();
                                            }
                                            if !closed_opts {
                                                if let Some(nr) = card_norec {
                                                    self.select(None, Some(group.to_string()), None);
                                                    self.item_no_record = Some(nr);
                                                }
                                                if let (Some(out), Some(p)) = (pick_out.take(), card_pick) {
                                                    *out = Some(p);
                                                }
                                            }
                                        }
                                    }
                                }
                                ui.add_space(4.0);
                                let used_h = hdr_h + ui.min_rect().height();
                                if prev_nat.is_none_or(|p| (p - used_h).abs() > 1.5) {
                                    ui.ctx().data_mut(|d| d.insert_temp(nat_id, used_h));
                                    if !manual {
                                        ui.ctx().request_repaint();
                                    }
                                }
                            });
                    });
                });
            if let Some(resize_resp) = ui.ctx().read_response(split_id.with("__resize")) {
                if crate::window::widgets::splitter_double_clicked(ui.ctx(), resize_resp.rect) {
                    ui.ctx().data_mut(|d| d.insert_temp(manual_id, false));
                    ui.ctx().request_repaint();
                } else if resize_resp.dragged() {
                    ui.ctx().data_mut(|d| d.insert_temp(manual_id, true));
                }
            }
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    let lower_rect = ui.max_rect();
                    if has_nav_controls
                        && sub_kind != DetailSubKind::Categorized
                        && !self.modal_open()
                        && !egui::Popup::is_any_open(ui.ctx())
                    {
                        let press_pos = ui.input(|i| i.pointer.primary_pressed().then(|| i.pointer.interact_pos()).flatten());
                        if press_pos.is_some_and(|p| lower_rect.contains(p) && !self.pointer_in_active_flyout(ui.ctx(), p)) {
                            self.detail_nav.detail_next_focus.set(Some((Focus::Detail, false)));
                        }
                    }
                    ui.add_space(4.0);
                    self.detail_setting_editor_body(
                        ui,
                        DetailTarget { tab, group, linked, group_rows, editable },
                        sub_kind,
                        has_subs,
                        detail_focused,
                        top_focused,
                        false,
                        actions,
                    );
                });
            return;
        }

        let detail_rect = ui.max_rect();
        if has_nav_controls
            && sub_kind != DetailSubKind::Categorized
            && !self.modal_open()
            && !egui::Popup::is_any_open(ui.ctx())
        {
            let press_pos = ui.input(|i| i.pointer.primary_pressed().then(|| i.pointer.interact_pos()).flatten());
            if press_pos.is_some_and(|p| detail_rect.contains(p) && !self.pointer_in_active_flyout(ui.ctx(), p)) {
                self.detail_nav.detail_next_focus.set(Some((Focus::Detail, false)));
            }
        }
        Self::pane_focus_bar(ui, sub_kind != DetailSubKind::Categorized && top_focused);
        self.detail_setting_editor_body(
            ui,
            DetailTarget { tab, group, linked, group_rows, editable },
            sub_kind,
            has_subs,
            detail_focused,
            top_focused,
            true,
            actions,
        );
    }

    fn detail_pinned_setting_head_ui(
        &mut self,
        ui: &mut egui::Ui,
        target: DetailTarget<'_>,
        sub_kind: DetailSubKind,
        top_focused: bool,
        cap_frac: f32,
        actions: &mut Vec<Action>,
    ) {
        let DetailTarget { tab, group, linked, editable, .. } = target;
        let s = &linked[0];
        let in_custom_body = sub_kind == DetailSubKind::CustomPanel;
        let has_interactive_ctl = self.doc.as_ref().is_some_and(|doc| {
            let eff_scalar = self.effective_scalar_in(s, self.target);
            let cur = doc.value(self.target, s.slot());
            let arr_rec = (!eff_scalar && s.index.is_none() && s.text.is_none())
                && doc.edited.sections.get(self.target).and_then(|sec| sec.get(s.id)).is_some_and(|r| r.count > 1);
            s.text.is_some()
                || (self.edit_range_in(self.target, s).is_some() && cur.is_some())
                || (eff_scalar && s.values.len() >= 2)
                || arr_rec
        });
        let compact_help = cap_frac < 0.34;
        let head_cap = (ui.available_height() * cap_frac).max(68.0);
        let head_wrap_w = (ui.available_width() - 8.0).max(64.0);
        let sticky_state = self.doc.as_ref().map(|doc| {
            let cur = doc.value(self.target, s.slot());
            let orig = doc.original_value(self.target, s.slot());
            (cur, orig, cur != orig)
        });
        egui::ScrollArea::vertical()
            .id_salt(("detail_pin_head", s.key.as_str(), cap_frac.to_bits()))
            .max_height(head_cap)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.set_max_width(head_wrap_w);
                Self::with_muted_selection(ui, top_focused, |ui| {
                    if let Some(m) = self.detail_heading_inner_ui(ui, tab, group, s, compact_help, false, |ui| {
                        if self.expert_tech_details() {
                            ui.label(RichText::new(format!("record 0x{:04x}", s.id)).small().color(tone::weak(ui.visuals())));
                        }
                        if self.expert_tech_details() && s.disputed {
                            ui.label(RichText::new(DISPUTED).small().color(tone::caution(ui.visuals())))
                                .on_hover_text("The proofs of this setting disagree: what the editor shows is not counted as proved");
                        } else if self.shows_proof() {
                            match (&s.proved, s.unproved_in(self.target)) {
                                (_, Some(u)) => {
                                    ui.label(RichText::new(s.proof_badge_in(self.target).0).small().color(tone::note(ui.visuals()))).on_hover_text(&u.why);
                                }
                                (Some(p), None) if p.is_unverified() => {
                                    ui.label(RichText::new(s.proof_badge().0).small().color(tone::caution(ui.visuals())))
                                        .on_hover_text("Draft definition entry: the meaning comes from firmware extraction and has not yet been proved by choosing each option in the camera's own menu");
                                }
                                (Some(_), None) => {
                                    ui.label(RichText::new(s.proof_badge().0).small().color(tone::ok(ui.visuals())))
                                        .on_hover_text(proved_hover(s));
                                }
                                (None, None) => match &s.unproved_reason {
                                    Some(u) => {
                                        ui.label(RichText::new(s.proof_badge().0).small().color(tone::note(ui.visuals()))).on_hover_text(&u.why);
                                    }
                                    None => {
                                        ui.label(RichText::new(s.proof_badge().0).small().color(tone::weak(ui.visuals())))
                                            .on_hover_text("The meaning comes from the mapping work but has not been checked by choosing each option in the camera's own menu");
                                    }
                                },
                            }
                        } else if s.not_on_camera() {
                            ui.label(RichText::new("Not on this camera's menu").small().color(tone::weak(ui.visuals())));
                        }
                    }) {
                        self.set_ai_help_mode(m);
                    }
                });
                if let (Some(doc), Some((cur, orig, changed))) = (&self.doc, sticky_state) {
                    Self::with_muted_selection(ui, top_focused, |ui| {
                        if let Some(_rule) = &s.text {
                            let cur_text = doc.edited.sections.get(self.target).and_then(|sec| sec.get(s.id)).and_then(|r| r.text()).unwrap_or_default();
                            let orig_text = doc.original.sections.get(self.target).and_then(|sec| sec.get(s.id)).and_then(|r| r.text()).unwrap_or_default();
                            let text_changed = cur_text != orig_text;
                            if text_changed || !has_interactive_ctl {
                                ui.add_space(2.0);
                                ui.horizontal_wrapped(|ui| {
                                    if !has_interactive_ctl {
                                        ui.label(RichText::new("Current:").small().color(tone::weak(ui.visuals())));
                                        let mut t = RichText::new(if cur_text.is_empty() { "—" } else { cur_text.as_str() }).strong();
                                        if text_changed {
                                            t = t.color(tone::edit(ui.visuals()));
                                        }
                                        ui.label(t);
                                    } else {
                                        ui.label(RichText::new(format!("Original: {}", if orig_text.is_empty() { "—" } else { orig_text.as_str() })).small().color(tone::weak(ui.visuals())));
                                    }
                                    if text_changed {
                                        let rb = ui.add_enabled(editable, egui::Button::new("Revert").small())
                                            .on_hover_text(format!("Revert to {orig_text}"))
                                            .on_disabled_hover_text("View only: this file cannot be edited, so nothing is reverted.");
                                        crate::window::widgets::record_detail_custom_widget(ui, in_custom_body, &rb);
                                        if rb.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_custom_body, rb.id) {
                                            actions.push(Action::Revert(self.target, (s.id, None)));
                                        }
                                    }
                                });
                            }
                        } else if changed || !has_interactive_ctl {
                            ui.add_space(2.0);
                            ui.horizontal_wrapped(|ui| {
                                if !has_interactive_ctl {
                                    ui.label(RichText::new("Current:").small().color(tone::weak(ui.visuals())));
                                    let cur_shown = if !self.effective_scalar_in(s, self.target) && s.index.is_none() && cur.is_none() {
                                        Self::describe_in_set(&doc.edited, self.target, s)
                                    } else {
                                        Self::describe(s, cur)
                                    };
                                    let mut t = RichText::new(cur_shown).strong();
                                    if changed {
                                        t = t.color(tone::edit(ui.visuals()));
                                    }
                                    ui.label(t);
                                } else {
                                    ui.label(RichText::new(format!("Original: {}", Self::describe(s, orig))).small().color(tone::weak(ui.visuals())));
                                }
                                if changed {
                                    let rb = ui.add_enabled(editable, egui::Button::new("Revert").small())
                                        .on_hover_text(format!("Revert to {}", Self::describe(s, orig)))
                                        .on_disabled_hover_text("View only: this file cannot be edited, so nothing is reverted.");
                                    crate::window::widgets::record_detail_custom_widget(ui, in_custom_body, &rb);
                                    if rb.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_custom_body, rb.id) {
                                        actions.extend(self.revert_actions(std::slice::from_ref(s), self.target));
                                    }
                                }
                            });
                        }
                    });
                }
            });
        ui.separator();
    }

    #[allow(clippy::too_many_arguments)]
    fn detail_setting_editor_body(
        &mut self,
        ui: &mut egui::Ui,
        target: DetailTarget<'_>,
        sub_kind: DetailSubKind,
        has_subs: bool,
        detail_focused: bool,
        top_focused: bool,
        show_pinned_head: bool,
        actions: &mut Vec<Action>,
    ) {
        let DetailTarget { tab, group, linked, group_rows, editable } = target;
        let s = &linked[0];
        let in_custom_body = sub_kind == DetailSubKind::CustomPanel;
        let entered_via_key = if in_custom_body {
            if show_pinned_head {
                crate::window::widgets::clear_detail_custom_widgets(ui.ctx());
            }
            self.detail_nav.detail_scroll_cursor.replace(false)
        } else {
            false
        };
        if show_pinned_head {
            self.detail_pinned_setting_head_ui(
                ui,
                DetailTarget { tab, group, linked, group_rows, editable },
                sub_kind,
                top_focused,
                0.35,
                actions,
            );
        }
        if self.doc.is_none() {
            Self::with_muted_selection(ui, top_focused, |ui| {
                self.not_offered_ui(ui, s);
                if !s.display_rule.is_empty() {
                    ui.label(RichText::new(format!("Shown differently on the camera: {}", s.display_rule)).small().color(tone::weak(ui.visuals())));
                }
            });
            ui.label("Open a settings file to see and edit this value.");
            return;
        }
        let sticky_state = self.doc.as_ref().map(|doc| {
            let cur = doc.value(self.target, s.slot());
            let orig = doc.original_value(self.target, s.slot());
            (cur, orig, cur != orig)
        });
        let Some(sticky_state) = sticky_state else {
            return;
        };
        let mut pending_go_to: Option<Setting> = None;
        // Scrollable bottom editor
        let detail_wrap_w = (ui.available_width() - 10.0).max(64.0);
        egui::ScrollArea::both()
            .id_salt(("detail_scroll", s.key.as_str()))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(detail_wrap_w);
                let (cur, orig, changed) = sticky_state;
                if let Some(doc) = &self.doc {
                    let foreign = self.foreign_model(&doc.edited);
                    let locked = linked.iter().find_map(|l| self.locked_why(l, self.target));
                    Self::with_muted_selection(ui, top_focused, |ui| {
                    // the values its menus never offer, and a factory value the camera writes itself, one line per reason
                    self.not_offered_ui(ui, s);
                    if !s.display_rule.is_empty() {
                        ui.label(RichText::new(format!("Shown differently on the camera: {}", s.display_rule)).small().color(tone::weak(ui.visuals())));
                    }
                    self.detail_grey_notices_ui(ui, s, editable, true, actions);
                    self.detail_access_notices_ui(ui, linked, DetailAccessCtx { editable, foreign: foreign.as_deref(), locked: locked.as_ref(), space_after_locked: true }, actions);
                    self.unnamed_line(ui, s, cur);
                });
                if let Some(rule) = &s.text {
                    Self::with_muted_selection(ui, top_focused, |ui| {
                    let rec = doc.edited.sections.get(self.target).and_then(|sec| sec.get(s.id));
                    let cur_text = rec.and_then(|r| r.text()).unwrap_or_default();
                    let editable_text = editable && rec.is_some() && linked.iter().all(|l| self.shape_ok(l)) && locked.is_none();
                    // what is typed belongs to this file as opened and to the text it held: another file, an undo, a revert
                    // or an edit from the page starts the field afresh, so it never applies text typed over something else
                    let id = egui::Id::unique(("text", s.key.as_str(), self.target, doc.opened, cur_text.as_str()));
                    let mut buf = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| cur_text.clone());
                    ui.add_enabled_ui(editable_text, |ui| {
                        let resp = named(ui.add(egui::TextEdit::singleline(&mut buf).desired_width(160.0).char_limit(rule.max_len)), &s.name);
                        if detail_focused && top_focused && editable_text && !typing(ui.ctx()) {
                            crate::window::widgets::paint_focus_ring(ui, &resp);
                            if self.detail_nav.detail_scroll_cursor.replace(false) {
                                resp.scroll_to_me(None);
                            }
                            if self.detail_nav.detail_key_activate.replace(false) {
                                ui.memory_mut(|m| m.request_focus(resp.id));
                                ui.ctx().request_repaint();
                            }
                        }
                        if rule.uppercase {
                            buf = buf.to_uppercase();
                        }
                        let enter_pressed = resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        match rule.check(&buf) {
                            Ok(()) if buf != cur_text => {
                                if resp.lost_focus() || enter_pressed {
                                    actions.push(Action::SetText(self.target, s.id, buf.clone()));
                                    if enter_pressed {
                                        ui.memory_mut(|m| m.surrender_focus(resp.id));
                                    }
                                } else {
                                    ui.label(RichText::new("press Enter to apply").small().color(tone::weak(ui.visuals())));
                                }
                            }
                            Ok(()) => {
                                if enter_pressed {
                                    ui.memory_mut(|m| m.surrender_focus(resp.id));
                                }
                            }
                            Err(e) => {
                                ui.label(RichText::new(e).small().color(tone::bad(ui.visuals())));
                            }
                        }
                    });
                    ui.data_mut(|d| d.insert_temp(id, buf));
                    let orig_text = doc.original.sections.get(self.target).and_then(|sec| sec.get(s.id)).and_then(|r| r.text()).unwrap_or_default();
                    ui.add_space(8.0);
                    egui::Grid::new("text_info").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                        ui.label(RichText::new("Original").color(tone::weak(ui.visuals())));
                        ui.label(&orig_text);
                        ui.end_row();
                        if let Some(c) = self.compare.as_ref().and_then(|d| d.edited.sections.get(self.target)?.get(s.id)?.text()) {
                            ui.label(RichText::new("Compare file").color(Src::B.tone(ui.visuals())));
                            ui.label(RichText::new(c).color(Src::B.tone(ui.visuals())));
                            ui.end_row();
                        }
                    });
                    if cur_text != orig_text {
                        let rb = ui.add_enabled(editable, egui::Button::new(format!("Revert to {orig_text}")))
                            .on_disabled_hover_text("View only: this file cannot be edited, so nothing is reverted.");
                        crate::window::widgets::record_detail_custom_widget(ui, in_custom_body, &rb);
                        if rb.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_custom_body, rb.id) {
                            actions.push(Action::Revert(self.target, (s.id, None)));
                            ui.data_mut(|d| d.remove::<String>(id));
                        }
                    }
                    });
                } else {
                    let mut chosen = cur;
                    let eff_scalar = self.effective_scalar_in(s, self.target);
                    let can_edit = editable && eff_scalar && cur.is_some() && linked.iter().all(|l| self.shape_ok(l)) && locked.is_none();
                    if let (Some((lo, hi)), Some(mut v)) = (self.edit_range_in(self.target, s), cur) {
                        Self::with_muted_selection(ui, top_focused, |ui| {
                        // numeric setting with a known range: only values the camera can produce
                        let step = s.step.unwrap_or(1).max(1);
                        let mut activate_num = false;
                        let mut num_changed = false;
                        if can_edit && self.mode == Mode::Edit && self.workspace_pane_focused(ui.ctx(), Focus::Detail) && !egui::Popup::is_any_open(ui.ctx()) && !typing(ui.ctx()) {
                            let d = self.detail_nav.detail_key_step.replace(0);
                            let vd = self.detail_nav.detail_key_val_step.replace(0);
                            if d != 0 {
                                let next = (v as i128).saturating_sub((d as i128) * (step as i128));
                                v = next.clamp(lo as i128, hi as i128) as i64;
                                num_changed = true;
                            }
                            if vd != 0 {
                                let next = (v as i128).saturating_add((vd as i128) * (step as i128));
                                v = next.clamp(lo as i128, hi as i128) as i64;
                                num_changed = true;
                            }
                            activate_num = self.detail_nav.detail_key_activate.replace(false);
                        }
                        let mut num_resp = None;
                        let mut scroll_num = false;
                        ui.add_enabled_ui(can_edit, |ui| {
                            let h = stepper_height(ui);
                            ui.scope(|ui| {
                                ui.spacing_mut().interact_size.y = h;
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    ui.set_min_height(h);
                                    if named(ui.add_enabled(v.saturating_sub(step) >= lo, egui::Button::new(" − ").min_size(egui::vec2(h, h))), &format!("{}: one step down", s.name)).clicked() {
                                        v = v.saturating_sub(step);
                                        num_changed = true;
                                    }
                                    let nr = named(ui.add(number_box(s, &mut v, lo, hi, step)), &s.name);
                                    num_changed |= nr.changed();
                                    if can_edit && detail_focused && top_focused && !typing(ui.ctx()) {
                                        crate::window::widgets::paint_focus_ring(ui, &nr);
                                        scroll_num = self.detail_nav.detail_scroll_cursor.replace(false);
                                    }
                                    num_resp = Some(nr);
                                    if named(ui.add_enabled(v.saturating_add(step) <= hi, egui::Button::new(" + ").min_size(egui::vec2(h, h))), &format!("{}: one step up", s.name)).clicked() {
                                        v = v.saturating_add(step);
                                        num_changed = true;
                                    }
                                });
                            });
                        });
                        if let Some(nr) = num_resp {
                            if scroll_num {
                                nr.scroll_to_me(None);
                            }
                            if activate_num {
                                ui.memory_mut(|m| m.request_focus(nr.id));
                                ui.ctx().request_repaint();
                            }
                        }
                        ui.label(RichText::new(range_words(s, lo, hi, step)).small().color(tone::weak(ui.visuals())));
                        let mut final_v = if num_changed { snap_to_step(v, lo, hi, step) } else { cur.unwrap_or(v) };
                        if let Some(bipolar) = gauge_geometry(lo, hi, step) {
                            let gw = ui.available_width().clamp(90.0, 190.0);
                            if let Some(next_v) = paint_range_gauge(ui, ("det_g", &s.key, self.target), RangeGaugeSpec { cur_val: final_v, lo, hi, step, bipolar, width: gw, editable: can_edit, edited: Some(final_v) != orig }) {
                                final_v = next_v;
                            }
                        }
                        chosen = Some(final_v);
                        if let Some(af) = self.resolve_af_frame_pair(doc, self.target, s) {
                            crate::pages::camera_panels::af_frame_canvas_ui(ui, &af, editable, self.target, actions);
                        }
                        });
                    } else if eff_scalar && s.values.len() >= 2 {
                        Self::with_muted_selection(ui, top_focused, |ui| {
                        if let Some(dl) = self.shoot_mode_dial_state(doc, s, self.target).filter(|d| d.menu_override_active) {
                            let dial_name = dl.setup_dial_setting.as_ref().map_or("Mode dial override".to_string(), |d| d.name.clone());
                            let dial_tab = dl.setup_dial_setting.as_ref().map_or("Setup".to_string(), |d| d.tab.clone());
                            let ov_lbl = dl.setup_dial_label.as_deref().unwrap_or("Menu");
                            ui.add(egui::Label::new(RichText::new(format!("{dial_name} is set to '{ov_lbl}' — exposure mode is controlled in software.")).small().color(tone::note(ui.visuals()))).wrap());
                            if let Some(ds) = dl.setup_dial_setting {
                                if ui.small_button(format!("{dial_name} in {dial_tab} ›")).clicked() {
                                    pending_go_to = Some(ds);
                                }
                            }
                            ui.add_space(4.0);
                        }
                        let hidden = s.hidden_unproved(self.allow_unobserved);
                        if hidden > 0 && self.expert_tech_details() {
                            ui.label(RichText::new(hidden_words(hidden)).small().color(tone::weak(ui.visuals())));
                        }
                        if is_ordered_scale(s)
                            && self.beside(s).is_empty()
                            && self.option_pages(s).is_empty()
                            && self.drill_pages(s).is_empty()
                        {
                            if let Some(v) = self.stepped_scale_ui(ui, self.target, s, (cur, orig), can_edit, foreign.is_some()) {
                                chosen = Some(v);
                            }
                        } else if let Some((v, _)) = self.option_choice_ui(ui, self.target, s, (cur, orig), can_edit, foreign.is_some()) {
                            chosen = Some(v);
                            if matches!(sub_kind, DetailSubKind::SubChoices | DetailSubKind::Orientations) {
                                self.detail_nav.detail_next_focus.set(Some((Focus::Detail, false)));
                            }
                        }
                        if chosen == cur {
                            let offered = self.offered_values(s, self.target);
                            if let Some(v) = crate::pages::camera_panels::touch_pad_area_ui(ui, s, &offered, cur, can_edit, self.schema.camera.ui.as_ref()) {
                                chosen = Some(v);
                            } else if let Some(v) = crate::pages::camera_panels::bracket_2d_matrix_ui(ui, &s.key, s.bracket_grid.as_ref(), &offered, cur, can_edit) {
                                chosen = Some(v);
                            }
                        }
                        });
                        if has_subs {
                            ui.add_space(6.0);
                            Self::with_pane_focus(ui, detail_focused && self.detail_nav.detail_pane_sub.get(), |ui| {
                                self.sub_choice_ui(ui, s, cur, editable, actions);
                            });
                        } else {
                            self.sub_choice_ui(ui, s, cur, editable, actions);
                        }
                    } else {
                        if top_focused {
                            self.detail_nav.detail_key_step.set(0);
                            self.detail_nav.detail_scroll_cursor.set(false);
                            self.detail_nav.detail_key_activate.set(false);
                        }
                        let arr_rec = (!eff_scalar && s.index.is_none() && s.text.is_none())
                            .then(|| doc.edited.sections.get(self.target).and_then(|sec| sec.get(s.id)))
                            .flatten()
                            .filter(|rec| rec.count > 1);
                        let arr_can_edit = editable && locked.is_none() && linked.iter().all(|l| self.shape_ok(l));
                        if let Some(rec) = arr_rec {
                            let is_pfz = self.schema.camera.ui.as_ref().is_some_and(|u| {
                                u.panels.iter().any(|p| p.kind == "preset_focus_zoom" && p.keys.contains(&s.key))
                            });
                            if is_pfz {
                                self.preset_focus_zoom_ui(ui, doc, s, rec, arr_can_edit, actions);
                            } else if matches!(rec.elem_size, 1 | 2 | 4 | 8) {
                                self.array_slots_ui(ui, doc, s, rec, (arr_can_edit, None), actions);
                            } else {
                                Self::with_muted_selection(ui, top_focused, |ui| {
                                    ui.label(RichText::new("Can't be changed here: only one value is known.").small().color(tone::weak(ui.visuals())));
                                });
                            }
                        } else {
                            Self::with_muted_selection(ui, top_focused, |ui| {
                                if let Some(dl) = self.shoot_mode_dial_state(doc, s, self.target).filter(|d| d.locked_by_dial) {
                                    ui.add(egui::Label::new(RichText::new("Controlled by the camera's physical Mode Dial (the camera applies the hardware dial position when a settings file is loaded).").small().color(tone::weak(ui.visuals()))).wrap());
                                    if let Some(ds) = dl.setup_dial_setting {
                                        let dial_name = ds.name.clone();
                                        let dial_tab = ds.tab.clone();
                                        let now = dl.setup_dial_label.as_deref().unwrap_or("Dial");
                                        ui.add(egui::Label::new(RichText::new(format!("Software override: {dial_name} is currently '{now}'. Switch it to menu control to choose modes in software.")).small().color(tone::note(ui.visuals()))).wrap());
                                        let sb = ui.small_button(format!("Open {dial_name} in {dial_tab} ›"));
                                        crate::window::widgets::record_detail_custom_widget(ui, in_custom_body, &sb);
                                        if sb.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_custom_body, sb.id) {
                                            pending_go_to = Some(ds);
                                        }
                                    }
                                } else {
                                    ui.label(RichText::new("Can't be changed here: only one value is known.").small().color(tone::weak(ui.visuals())));
                                }
                                if let Some(af) = self.resolve_af_frame_pair(doc, self.target, s) {
                                    crate::pages::camera_panels::af_frame_canvas_ui(ui, &af, false, self.target, actions);
                                }
                            });
                        }
                    }
                    // its other records follow it (`apply`)
                    let eff_cur = cur.and_then(|v| clamped_scale_floor(s, v).map(|(fv, _)| fv)).or(cur);
                    if chosen != cur && chosen != eff_cur {
                        if let Some(v) = chosen {
                            actions.push(Action::Set(self.target, s.slot(), v));
                            let sync_owner = self.schema.camera.ui.as_ref().and_then(|u| {
                                u.orientation_groups.iter().find(|og| {
                                    og.sync_vertical_when_off
                                        && og.entries.iter().any(|e| e.orientation == "horizontal" && e.keys.contains(&s.key))
                                }).and_then(|og| og.owner_row.as_deref())
                            });
                            if let Some(owner) = sync_owner {
                                if self.switch_vh_af_status(doc, self.target).is_some_and(|(_, _, sa)| !sa) {
                                    for (_, cols) in self.collect_orientation_rows(owner, self.target, false) {
                                        if cols[0].is_some_and(|h| h.key == s.key) {
                                            for vert in [&cols[1], &cols[2]].into_iter().flatten() {
                                                if self.locked_why(vert, self.target).is_none()
                                                    && doc.value(self.target, vert.slot()) != Some(v)
                                                {
                                                    actions.push(Action::Set(self.target, vert.slot(), v));
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Self::with_muted_selection(ui, top_focused, |ui| {
                        ui.add_space(8.0);
                        egui::Grid::new("value_info").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                            if changed {
                                ui.label(RichText::new("Original").color(tone::weak(ui.visuals())));
                                ui.label(Self::describe(s, orig));
                                ui.end_row();
                            }
                        });
                        // a fraction tile's part goes back with its other part (`revert_actions`)
                        if changed {
                            let rb = ui.add_enabled(editable, egui::Button::new(format!("Revert to {}", Self::describe(s, orig))))
                                .on_disabled_hover_text("View only: this file cannot be edited, so nothing is reverted.");
                            crate::window::widgets::record_detail_custom_widget(ui, in_custom_body, &rb);
                            if rb.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_custom_body, rb.id) {
                                actions.extend(self.revert_actions(std::slice::from_ref(s), self.target));
                            }
                        }
                        // where the plain Revert does not serve: a value a Save As kept put back to what the camera wrote, a copy put
                        // back in step with its setting (`put_back_choice`), its hover saying which (`put_back_hover`)
                        if let Some((words, fix)) = self.put_back_choice(linked, self.target) {
                            let hover = Self::put_back_hover(&words);
                            let pb = ui.add_enabled(editable, egui::Button::new(words)).on_hover_text(hover).on_disabled_hover_text("View only: this file cannot be edited, so nothing is changed.");
                            crate::window::widgets::record_detail_custom_widget(ui, in_custom_body, &pb);
                            if pb.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_custom_body, pb.id) {
                                actions.extend(fix);
                            }
                        }
                    });
                    if self.has_orientation_owner_row(s) {
                        let bot_focused = detail_focused && sub_kind == DetailSubKind::Orientations && self.detail_nav.detail_pane_sub.get();
                        Self::with_pane_focus(ui, bot_focused, |ui| {
                            ui.add_space(8.0);
                            self.focus_area_orientations_ui(ui, doc, s, editable, actions);
                        });
                    }
                    Self::with_muted_selection(ui, top_focused, |ui| {
                        self.hold_companion_detail_ui(ui, doc, s, editable, actions);
                    });
                    let in_dial_or_my_dial = self.schema.camera.ui.as_ref().is_some_and(|u| {
                        u.panels.iter().any(|p| {
                            (p.kind == "dial_wheel" && p.controls.iter().any(|c| c.key == s.key))
                                || (p.kind == "my_dial" && p.my_dial_sets.iter().any(|ms| ms.slots.iter().any(|sl| sl.key == s.key)))
                        })
                    });
                    if in_dial_or_my_dial
                        && s.copy_of.is_none()
                        && s.copies.is_empty()
                        && s.row_icons.iter().flatten().next().is_none()
                        && s.row_menus.len() >= 2
                    {
                        let joined = match s.row_menus.as_slice() {
                            [a, b] => format!("{a} and {b}"),
                            many => format!("{}, and {}", many[..many.len() - 1].join(", "), many[many.len() - 1]),
                        };
                        Self::with_muted_selection(ui, top_focused, |ui| {
                            ui.add_space(4.0);
                            ui.label(RichText::new(format!("Camera-wide setting: applies across {joined} modes.")).small().color(tone::weak(ui.visuals())));
                        });
                    }
                    if self.mode == Mode::Edit
                        && matches!(self.view, View::Tab(_) | View::All)
                        && (self.prefs.flat_list || self.only_changed || group_rows.is_none())
                        && self.has_rec_media_iq_link()
                    {
                        let iq_spec = self.schema.camera.ui.as_ref().and_then(|u| u.image_quality.as_ref());
                        let rm_head = iq_spec.and_then(|q| q.rec_media_heading.as_deref());
                        let iq_head = iq_spec.and_then(|q| q.heading.as_deref());
                        let cross_btn: Option<(String, String, PendingCrossJump)> = match s.row.first().map(String::as_str) {
                            r if rm_head.is_some() && r == rm_head => {
                                let is_in_iq_group = self.find_dual_slot_iq_lead().is_some_and(|l| self.group_here(l) == group);
                                if is_in_iq_group {
                                    self.find_stills_recording_media().zip(rm_head).map(|(lead, target)| {
                                        let (h, tip) = self.cross_jump_label_and_tip(lead, Some(target));
                                        (format!("{h} ›"), tip, PendingCrossJump(target.to_string()))
                                    })
                                } else {
                                    self.find_dual_slot_iq_lead().zip(iq_head).map(|(lead, target)| {
                                        let (h, tip) = self.cross_jump_label_and_tip(lead, Some(target));
                                        (format!("{h} ›"), tip, PendingCrossJump(target.to_string()))
                                    })
                                }
                            }
                            r if iq_head.is_some() && r == iq_head => {
                                self.find_stills_recording_media().zip(rm_head).map(|(lead, target)| {
                                    let (h, tip) = self.cross_jump_label_and_tip(lead, Some(target));
                                    (format!("{h} ›"), tip, PendingCrossJump(target.to_string()))
                                })
                            }
                            _ => None,
                        };
                        if let Some((btn_lbl, btn_tip, jump)) = cross_btn {
                            Self::with_muted_selection(ui, top_focused, |ui| {
                                ui.add_space(6.0);
                                let cb = ui.small_button(btn_lbl).on_hover_text(btn_tip);
                                crate::window::widgets::record_detail_custom_widget(ui, in_custom_body, &cb);
                                if cb.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_custom_body, cb.id) {
                                    self.pending_cross_jump = Some(jump);
                                }
                            });
                        }
                    }
                }
                }

                if let Some(doc) = &self.doc {
                    Self::with_muted_selection(ui, top_focused, |ui| {
                        ui.add_space(12.0);
                        self.detail_expert_footer_ui(ui, doc, linked, FooterState { cur, changed, mention_linked: true }, actions);
                    });
                }
                if in_custom_body {
                    self.detail_custom_focus_finisher(ui, entered_via_key);
                }
            });
        if let Some(ds) = pending_go_to {
            self.nav_record_before_change();
            self.go_to(&ds);
        }
    }

    fn resolve_detail_context_card(
        &self,
        tab: &str,
        group: &str,
        s: &Setting,
        group_rows: Option<&[Vec<Setting>]>,
    ) -> Option<DetailContextCard> {
        let group_rows = group_rows?;
        if self.mode != Mode::Edit || !matches!(self.view, View::All | View::Tab(_)) || self.prefs.flat_list || self.only_changed {
            return None;
        }
        if grid_2d_axis(s).is_some() || self.is_wb_kelvin_key(&s.key) {
            if self.doc.is_some() {
                let group_flat: Vec<Setting> = group_rows.iter().map(|r| r[0].clone()).collect();
                let opt = s.under_option.clone().or_else(|| {
                    menu_rows::beside_owner(group_flat.iter(), s).and_then(|own| {
                        menu_rows::sub_choices(own, group_flat.iter())
                            .into_iter()
                            .find(|(sub, _)| sub.key == s.key)
                            .map(|(_, opt)| opt)
                    })
                });
                if let Some(opt) = opt {
                    let vis: Vec<(Setting, String)> = menu_rows::beside_owner(group_flat.iter(), s)
                        .map(|own| menu_rows::sub_choices(own, group_flat.iter()))
                        .unwrap_or_else(|| {
                            group_flat
                                .iter()
                                .filter(|x| x.under_option.as_deref() == Some(opt.as_str()))
                                .map(|x| (x, opt.clone()))
                                .collect()
                        })
                        .into_iter()
                        .filter(|(_, o)| o == &opt)
                        .map(|(x, o)| (x.clone(), o))
                        .collect();
                    let has_gm = vis.iter().any(|(x, _)| grid_2d_axis(x) == Some("y"));
                    if has_gm {
                        return Some(DetailContextCard::WbFineTune { opt, vis, group_flat });
                    }
                }
            }
        }

        let sel_idx = group_rows.iter().position(|r| r[0].key == s.key);
        let lines = self.cached_view_lines(tab, group, group_rows);
        let def_names: Vec<String> = group_rows.iter().map(|r| self.def_of(&r[0]).name.clone()).collect();
        let rec_media_iq = self.cached_rec_media_iq();
        let match_iq_rm = sel_idx.is_none() && rec_media_iq.as_ref().is_some_and(|rm| rm.key == s.key);
        if sel_idx.is_none() && !match_iq_rm {
            return None;
        }
        let mut matched: Option<(usize, crate::pages::menu_view::CustomEntry)> = None;
        let mut li = 0usize;
        while li < lines.len() {
            if let Some(entry) = crate::pages::menu_view::detect_custom_entry(
                &lines,
                group_rows,
                &def_names,
                rec_media_iq.as_ref(),
                li,
                self.schema.camera.ui.as_ref(),
            ) {
                let end_li = entry.block.end_li().max(li + 1);
                let has_row = if let Some(si) = sel_idx {
                    (li..end_li).any(|k| matches!(lines.get(k), Some(Line::Row { index, .. }) if *index == si))
                        || entry.block.contains_row(si)
                } else {
                    match_iq_rm && matches!(entry.block, crate::pages::menu_view::CustomBlock::ImageQuality(_, _))
                };
                if has_row {
                    let exact_branch = self.item_line.is_none_or(|wl| (li..end_li).contains(&wl));
                    if matched.is_none() || exact_branch {
                        matched = Some((li, entry));
                    }
                    if exact_branch {
                        break;
                    }
                }
                li = end_li;
            } else {
                li += 1;
            }
        }
        let (_, entry) = matched?;
        if matches!(entry.block, crate::pages::menu_view::CustomBlock::PresetFocusZoom(_, _))
            && !s.scalar
            && s.index.is_none()
            && s.text.is_none()
        {
            return None;
        }
        Some(DetailContextCard::Custom { entry: Box::new(entry), lines, sel_idx })
    }

    /// Offered mutable-family slot labels (e.g. `PP*`) for a family owner row (`camera.families` `copy_reset`).
    pub(crate) fn pp_profile_options(&self, own: &Setting) -> Vec<String> {
        let Some(fam) = self.schema.camera.families.iter().find(|f| f.copy_reset && f.owner_row == own.row) else {
            return Vec::new();
        };
        let cols: std::collections::BTreeSet<String> = self
            .schema
            .settings
            .iter()
            .filter(|s| s.group.starts_with(&fam.prefix))
            .map(|s| fam.column_title(&s.group))
            .collect();
        self.offered_values(own, self.target)
            .into_iter()
            .filter(|(_, l)| {
                cols.contains(l.as_str())
                    || l.split_whitespace().next().is_some_and(|tok| cols.contains(tok))
            })
            .map(|(_, l)| l)
            .collect()
    }

    /// Load and cache the definition's factory sample `.DAT` (`camera.sample`) for Picture Profile Reset defaults.
    pub(crate) fn pp_sample_camset(&self) -> Option<camset::CamSet> {
        let doc = self.doc.as_ref()?;
        let name = self.schema.camera.sample.as_deref().filter(|n| camset_editor::schema::safe_file_part(n))?;
        let path = self.schema.origin.path()?.parent()?.join(name);
        let doc_sig = doc.edited.layout_signature();
        if let Some((cached_p, cached_cs)) = self.caches.sample_camset_cache.borrow().as_ref() {
            if cached_p == &path {
                return cached_cs.clone().filter(|cs| {
                    let sig = cs.layout_signature();
                    sig == doc_sig || self.schema.layout(&sig).is_some()
                });
            }
        }
        let parsed = std::fs::read(&path)
            .ok()
            .and_then(|bytes| camset::CamSet::read(&bytes, doc.edited.format()).ok());
        let out = parsed.clone().filter(|cs| {
            let sig = cs.layout_signature();
            sig == doc_sig || self.schema.layout(&sig).is_some()
        });
        *self.caches.sample_camset_cache.borrow_mut() = Some((path, parsed));
        out
    }

    /// Actions to copy unlocked scalar parameters from `src_opt` into `dst_opt` (`Picture Profile` `Copy`).
    pub(crate) fn pp_copy_actions(
        &self,
        group_rows: &[Vec<Setting>],
        own: &Setting,
        src_opt: &str,
        dst_opt: &str,
    ) -> Vec<Action> {
        let Some(doc) = &self.doc else { return Vec::new() };
        if src_opt == dst_opt {
            return Vec::new();
        }
        let src_rows = self.option_page_rows(group_rows, own, src_opt);
        let dst_rows = self.option_page_rows(group_rows, own, dst_opt);
        let mut by_id: std::collections::HashMap<u16, &Setting> = std::collections::HashMap::new();
        for r in &dst_rows {
            by_id.insert(self.def_of(&r[0]).id, &r[0]);
        }
        let mut out = Vec::new();
        for r in &src_rows {
            let s = &r[0];
            if !s.scalar {
                continue;
            }
            let Some(dst) = by_id.get(&self.def_of(s).id) else { continue };
            if !dst.scalar || self.locked_why(dst, self.target).is_some() || !self.shape_ok(dst) {
                continue;
            }
            let Some(sv) = doc.value(self.target, s.slot()) else { continue };
            if doc.value(self.target, dst.slot()) != Some(sv) {
                out.push(Action::Set(self.target, dst.slot(), sv));
            }
        }
        out
    }

    /// Actions to reset `opt` (`PP*`) back to factory defaults from the definition's sample `.DAT`.
    /// Returns `None` if no matching sample file exists, or `Some(vec![])` if already at defaults.
    pub(crate) fn pp_reset_actions(
        &self,
        group_rows: &[Vec<Setting>],
        own: &Setting,
        opt: &str,
    ) -> Option<Vec<Action>> {
        let doc = self.doc.as_ref()?;
        let sample = self.pp_sample_camset()?;
        let rows = self.option_page_rows(group_rows, own, opt);
        let mut out = Vec::new();
        for r in &rows {
            let s = &r[0];
            if !s.scalar || self.locked_why(s, self.target).is_some() || !self.shape_ok(s) {
                continue;
            }
            let sample_sec = if s.in_sets && self.target < sample.sections.len() { self.target } else { 0 };
            let slot = s.slot();
            let Some(def_v) = sample.sections.get(sample_sec).and_then(|sec| sec.get(slot.0)).and_then(|r| r.get(slot.1)) else { continue };
            if doc.value(self.target, s.slot()) != Some(def_v) {
                out.push(Action::Set(self.target, s.slot(), def_v));
            }
        }
        Some(out)
    }

    /// Render the trailing `Copy` and `Reset` camera rows at the bottom of a `Picture Profile` (`PP*`) page.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn pp_copy_reset_ui(
        &self,
        ui: &mut egui::Ui,
        group_rows: &[Vec<Setting>],
        own: &Setting,
        profile: &str,
        editable: bool,
        salt: (&str, &str),
        actions: &mut Vec<Action>,
    ) {
        let targets: Vec<String> = self.pp_profile_options(own).into_iter().filter(|p| p != profile).collect();
        let copy_id = egui::Id::unique(("pp_copy_dst", salt.0, salt.1, profile, self.target));
        let mut dst = ui.ctx()
            .data(|d| d.get_temp::<String>(copy_id))
            .filter(|t| targets.contains(t))
            .or_else(|| targets.first().cloned())
            .unwrap_or_default();
        let reset_plan = self.pp_reset_actions(group_rows, own, profile);
        egui::Grid::new(("pp_actions_grid", salt.0, salt.1, profile, self.target))
            .num_columns(2)
            .spacing([14.0, 6.0])
            .show(ui, |ui| {
                ui.label(RichText::new("Copy").strong());
                if targets.is_empty() {
                    ui.label(RichText::new("No other profiles available").small().color(tone::weak(ui.visuals())));
                } else {
                    ui.horizontal_wrapped(|ui| {
                        let copy_acts = self.pp_copy_actions(group_rows, own, profile, &dst);
                        let mut picked = dst.clone();
                        egui::ComboBox::from_id_salt(("pp_copy_cmb", salt.0, salt.1, profile, self.target))
                            .width(88.0)
                            .selected_text(dst.as_str())
                            .show_ui(ui, |ui| {
                                full_width_combo_menu(ui, |ui| {
                                    for t in &targets {
                                        ui.selectable_value(&mut picked, t.clone(), t.as_str());
                                    }
                                });
                            });
                        if picked != dst {
                            dst = picked.clone();
                            ui.ctx().data_mut(|d| d.insert_temp(copy_id, picked));
                        }
                        let btn = ui.add_enabled(editable && !copy_acts.is_empty(), egui::Button::new(format!("Copy {profile} → {dst}")).small())
                            .on_hover_text(format!("Copy all parameters of {profile} into {dst} in one undoable step"))
                            .on_disabled_hover_text(if !editable { "View only: cannot copy parameters" } else { "All parameters already match" });
                        if btn.clicked() {
                            actions.extend(copy_acts);
                        }
                    });
                }
                ui.end_row();

                ui.label(RichText::new("Reset").strong());
                match reset_plan {
                    Some(reset_acts) => {
                        let at_def = reset_acts.is_empty();
                        let btn = ui.add_enabled(editable && !at_def, egui::Button::new(format!("Reset {profile} to default")).small())
                            .on_hover_text(format!("Reset all parameters of {profile} to the camera's factory defaults in one undoable step"))
                            .on_disabled_hover_text(if !editable { "View only: cannot reset profile" } else { "Already at factory defaults" });
                        if btn.clicked() {
                            actions.extend(reset_acts);
                        }
                    }
                    None => {
                        egui::Frame::new().corner_radius(8.0).inner_margin(egui::Margin::symmetric(6, 1))
                            .fill(ui.visuals().widgets.inactive.bg_fill)
                            .show(ui, |ui| {
                                ui.label(RichText::new(menu_rows::CAMERA_ONLY).small().color(tone::weak(ui.visuals())));
                            })
                            .response
                            .on_hover_text("No matching factory sample file is available beside this definition to supply default values.");
                    }
                }
                ui.end_row();
            });
    }

}

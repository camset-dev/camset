use super::*;

fn join_oxford(names: &[&str]) -> String {
    match names {
        [] => "modes".to_string(),
        [a] => (*a).to_string(),
        [a, b] => format!("{a} and {b}"),
        [head @ .., last] => format!("{}, and {last}", head.join(", ")),
    }
}

impl App {
    pub(super) fn menu_collapsible_heading_inner_ui(
        &self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        summary: Option<(&str, bool)>,
        closed_override: Option<bool>,
        ctx: &mut MenuPanelCtx<'_>,
    ) -> bool {
        let HeadingSpec { label, depth, path, at } = heading;
        let id = menu_rows::fold_id(path, at);
        let (tab, gname, moved) = (ctx.tab, ctx.gname, ctx.moved);
        if let Some(spec) = ctx.summary_row {
            let chosen = self.item_head.as_ref() == Some(&id);
            let sum_plain = summary.map(|(t, _)| t).unwrap_or("Configure");
            let accent = summary.is_some_and(|(_, a)| a);
            let btn_font = egui::TextStyle::Button.resolve(ui.style());
            let btn_pad_x = ui.spacing().button_padding.x * 2.0;
            let mut lbl_rt = RichText::new(if spec.edited { format!("{EDIT_MARK} {label}") } else { label.to_string() }).strong();
            if ctx.foreign && !chosen {
                lbl_rt = lbl_rt.weak();
            } else if spec.edited {
                let c = if chosen { tone::chosen_text(ui.visuals()) } else { tone::edit(ui.visuals()) };
                lbl_rt = lbl_rt.color(c);
            }
            let val_text = format!("{sum_plain}  ›");
            let mut val_rt = RichText::new(&val_text);
            if ctx.foreign && !chosen {
                val_rt = val_rt.weak();
            } else if spec.edited {
                let c = if chosen { tone::chosen_text(ui.visuals()) } else { tone::edit(ui.visuals()) };
                val_rt = val_rt.color(c).strong();
            } else if accent && !chosen {
                val_rt = val_rt.color(ui.visuals().strong_text_color()).strong();
            } else if !chosen {
                val_rt = val_rt.color(tone::weak(ui.visuals()));
            }
            let r1_wrap = ui.allocate_ui_with_layout(
                egui::vec2(spec.col1_min_w, spec.row_h),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_width(spec.col1_min_w);
                    ui.set_max_width(spec.col1_cap);
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    if depth > 0 {
                        ui.add_space(crate::pages::menu_view::ROW_INDENT * depth as f32);
                    }
                    ui.selectable_label(chosen, lbl_rt)
                },
            );
            let r1 = r1_wrap.inner.on_hover_text(format!("{label}: {sum_plain} (select or press → to edit in the right pane)"));
            let room = ui.available_width() - btn_pad_x;
            let wide = ui.fonts_mut(|f| f.layout_no_wrap(val_text.clone(), btn_font, Color32::WHITE).size().x) > room + 0.5;
            let r2 = ui.add(egui::Button::selectable(chosen, val_rt));
            let r2 = if wide { r2.on_hover_text(val_text) } else { r2 };
            if r1.clicked() || r2.clicked() {
                *ctx.pick_head = Some(id.clone());
            }
            if chosen && moved {
                r1.scroll_to_me(None);
            }
            ui.end_row();
            return false;
        }
        if tab.starts_with("__detail_md:") {
            if let Some((text, accent)) = summary {
                let c = if accent { ui.visuals().strong_text_color() } else { tone::weak(ui.visuals()) };
                let mut rt = RichText::new(text).small().color(c);
                if accent {
                    rt = rt.strong();
                }
                ui.add(egui::Label::new(rt).wrap());
                ui.add_space(4.0);
            }
            return true;
        }
        let fold = &mut *ctx.fold;
        let closed = closed_override.unwrap_or_else(|| self.folded.contains(&Self::fold_key(tab, gname, &id)));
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
                let c = if accent { ui.visuals().strong_text_color() } else { tone::weak(ui.visuals()) };
                let mut rt = RichText::new(text).small().color(c);
                if accent {
                    rt = rt.strong();
                }
                let small_font = egui::TextStyle::Small.resolve(ui.style());
                let text_w = ui.fonts_mut(|f| f.layout_no_wrap(text.to_string(), small_font, Color32::WHITE).size().x);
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

    /// Shared collapsible heading renderer with optional right-aligned summary badge. Returns `true` when open.
    pub(crate) fn menu_collapsible_heading_with_summary_ui(
        &self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        summary: Option<(&str, bool)>,
        ctx: &mut MenuPanelCtx<'_>,
    ) -> bool {
        self.menu_collapsible_heading_inner_ui(ui, heading, summary, None, ctx)
    }

    /// Render any ungrouped lines (`extra_lines`: headings + non-control rows) below a specialized panel.
    pub(super) fn menu_extra_lines_ui(
        &mut self,
        ui: &mut egui::Ui,
        lines: &[Line],
        extra_lines: &[usize],
        base_depth: usize,
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let MenuPanelCtx { tab, gname, active_rows, current, foreign, fold, pick_item, .. } = &mut *ctx;
        let (current, foreign) = (*current, *foreign);
        let fold: &mut Option<Vec<String>> = fold;
        let pick_item: &mut Option<(String, String)> = pick_item;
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
                                let in_detail_ext = tab.starts_with("__detail");
                                let er = ui.selectable_label(selected, txt);
                                crate::window::widgets::record_detail_custom_widget(ui, in_detail_ext, &er);
                                if er.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail_ext, er.id) {
                                    *pick_item = Some((s.name.clone(), s.key.clone()));
                                    if !in_detail_ext {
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
                        Line::More | Line::Mode(_) => {}
                    }
                }
            });
    }

    /// Render a camera-style 2×6 tile grid for an `Fn Menu Settings` heading (`Upper 1..6` / `Lower 1..6`).
    pub(crate) fn menu_fn_menu_grid_ui(
        &mut self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        lines: &[Line],
        grid: &FnMenuGrid,
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let HeadingSpec { depth, path, at, .. } = heading;
        let fold_id = menu_rows::fold_id(path, at);
        let closed = self.fn_menu_grid_is_closed(ctx.tab, ctx.gname, &fold_id, grid);
        let summary = if grid.groups.len() >= 2 {
            format!("{} sets", grid.groups.len())
        } else {
            "12 slots".to_string()
        };
        if !self.menu_collapsible_heading_inner_ui(ui, heading, Some((&summary, false)), Some(closed), ctx) {
            return;
        }
        let (tab, gname, active_rows, current, moved, foreign) = (ctx.tab, ctx.gname, ctx.active_rows, ctx.current, ctx.moved, ctx.foreign);
        let tab_state_id = egui::Id::unique(("fn_grid_tab", tab, gname, &fold_id));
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
            Some(ItemStrip::FnMode { fold_id: f, idx }) if self.workspace_pane_focused(ui.ctx(), Focus::Items) && f == &fold_id => {
                Some((*idx).min(grid.groups.len().saturating_sub(1)))
            }
            _ => None,
        };

        let v = ui.visuals().clone();
        let in_detail = tab.starts_with("__detail");
        let indent = if in_detail { 0.0 } else { 14.0 * (depth + 1) as f32 };
        let inner_w = (ui.available_width() - indent).max(160.0);
        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 0, bottom: 0 })
            .show(ui, |ui| {
                ui.set_max_width(inner_w);
                if grid.groups.len() >= 2 {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Fn set:").small().color(tone::weak(&v)));
                        for (gi, g) in grid.groups.iter().enumerate() {
                            let r = crate::window::widgets::toolbar_toggle_button(ui, gi == active_idx, &g.short_label, None);
                            crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
                            if mode_strip_idx == Some(gi) {
                                ui.painter().rect_stroke(r.rect, 2.0_f32, egui::Stroke::new(1.5_f32, tone::focus(&v)), egui::StrokeKind::Inside);
                                if moved {
                                    r.scroll_to_me(None);
                                }
                            }
                            if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id) {
                                active_idx = gi;
                                ui.ctx().data_mut(|d| d.insert_temp(tab_state_id, active_idx));
                                if !in_detail {
                                    self.focus = Focus::Items;
                                    self.item_strip = Some(ItemStrip::FnMode { fold_id: fold_id.clone(), idx: gi });
                                    self.item_head = None;
                                }
                            }
                        }
                    });
                    ui.add_space(4.0);
                }
                let grp = &grid.groups[active_idx];
                let cols: usize = if inner_w >= 580.0 { 6 } else if inner_w >= 240.0 { 3 } else { 2 };
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(("fn_grid_cols", tab, gname, &fold_id)), cols));
                // Each tile has 6 px left/right inner margin (12 px total), up to 1.5 px border stroke on each side (3 px total),
                // and cols-1 horizontal grid gaps of 6 px, leaving 2 px rounding margin so the row never overflows `inner_w`.
                let outer_tile_w = ((inner_w - (cols.saturating_sub(1) as f32) * 6.0 - 2.0) / cols as f32).floor().max(48.0);
                let tile_w = (outer_tile_w - 15.0).max(34.0);
                let min_tile_h = if cols < 6 { 44.0 } else { 36.0 };
                for (r_idx, (row_tag, row_caption, slots)) in [
                    ("U", "Upper row (1–6)", &grp.upper),
                    ("L", "Lower row (1–6)", &grp.lower),
                ]
                .into_iter()
                .enumerate()
                {
                    if cols < 6 {
                        if r_idx > 0 {
                            ui.add_space(4.0);
                        }
                        ui.label(RichText::new(row_caption).small().color(tone::weak(&v)));
                    }
                    egui::Grid::new(("fn_menu_grid", tab, gname, &fold_id, active_idx, cols, r_idx))
                        .num_columns(cols)
                        .spacing([6.0, 6.0])
                        .show(ui, |ui| {
                            for (si, slot_opt) in slots.iter().enumerate() {
                                let slot_tag = format!("{row_tag}{}", si + 1);
                                match slot_opt {
                                    None => {
                                        egui::Frame::new()
                                            .fill(v.faint_bg_color)
                                            .stroke(v.widgets.noninteractive.bg_stroke)
                                            .corner_radius(2.0)
                                            .inner_margin(egui::Margin::symmetric(6, 5))
                                            .show(ui, |ui| {
                                                ui.set_width(tile_w);
                                                ui.set_max_width(tile_w);
                                                ui.set_min_height(min_tile_h);
                                                ui.label(RichText::new(slot_tag).small().color(tone::weak(&v)));
                                                ui.label(RichText::new("—").small().color(tone::weak(&v)));
                                            });
                                    }
                                    Some(row_idx) => {
                                        let row = &active_rows[*row_idx];
                                        let s = &row[0];
                                        let edited = row.iter().any(|l| self.changed(l));
                                        let selected = Some(*row_idx) == current;
                                        let pane_focused = if in_detail {
                                            self.workspace_pane_focused(ui.ctx(), Focus::Detail)
                                        } else {
                                            self.workspace_pane_focused(ui.ctx(), Focus::Items)
                                        };
                                        let val = self.row_value(s);
                                        let shown_val = if val.is_empty() { "—" } else { &val };
                                        let fill = if selected && pane_focused {
                                            tone::mix(tone::raised(&v), v.selection.bg_fill, 0.24)
                                        } else if selected {
                                            tone::muted_chosen(&v)
                                        } else {
                                            tone::raised(&v)
                                        };
                                        let stroke = if selected && pane_focused {
                                            egui::Stroke::new(1.5_f32, tone::focus(&v))
                                        } else if selected {
                                            egui::Stroke::new(1.0_f32, v.strong_text_color().gamma_multiply(0.45))
                                        } else if edited {
                                            egui::Stroke::new(1.0_f32, tone::edit(&v).gamma_multiply(0.8))
                                        } else {
                                            v.widgets.noninteractive.bg_stroke
                                        };
                                        let frame_resp = egui::Frame::new()
                                            .fill(fill)
                                            .stroke(stroke)
                                            .corner_radius(2.0)
                                            .inner_margin(egui::Margin::symmetric(6, 5))
                                            .show(ui, |ui| {
                                                ui.set_width(tile_w);
                                                ui.set_max_width(tile_w);
                                                ui.set_min_height(min_tile_h);
                                                ui.horizontal(|ui| {
                                                    let tag_col = if selected && pane_focused {
                                                        tone::focus(&v)
                                                    } else if selected {
                                                        v.strong_text_color()
                                                    } else {
                                                        tone::weak(&v)
                                                    };
                                                    ui.label(RichText::new(&slot_tag).small().strong().color(tag_col));
                                                    if edited {
                                                        ui.label(RichText::new(EDIT_MARK).small().color(tone::edit(&v)));
                                                    }
                                                });
                                                let mut val_txt = RichText::new(shown_val).small();
                                                if edited {
                                                    val_txt = val_txt.color(tone::edit(&v)).strong();
                                                } else if foreign && !selected {
                                                    val_txt = val_txt.weak();
                                                }
                                                ui.add(
                                                    egui::Label::new(val_txt)
                                                        .wrap()
                                                        .selectable(false),
                                                );
                                            })
                                            .response;
                                        let tile_id = ui.scope_id().with(("fn_tile", tab, gname, &fold_id, active_idx, row_tag, si));
                                        let resp = ui.interact(frame_resp.rect, tile_id, egui::Sense::click());
                                        let resp = crate::window::widgets::as_button(resp, &format!("{slot_tag}: {shown_val}"))
                                            .on_hover_text(format!("{}\nCurrent: {val}\nClick to choose function", s.name))
                                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                                        crate::window::widgets::record_detail_custom_widget(ui, in_detail, &resp);
                                        if resp.has_focus() {
                                            crate::window::widgets::paint_focus_ring(ui, &resp);
                                            resp.scroll_to_me(None);
                                        }
                                        let activated = resp.clicked()
                                            || crate::window::widgets::take_detail_custom_activate(ui, in_detail, resp.id)
                                            || (resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space)));
                                        if activated {
                                            *ctx.pick_item = Some((s.name.clone(), s.key.clone()));
                                            if !in_detail {
                                                self.focus = Focus::Items;
                                                self.item_strip = None;
                                                self.cross_col = si % cols;
                                            }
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
                        });
                }
                self.menu_extra_lines_ui(ui, lines, &grid.extra_lines, depth + 1, ctx);
            });
        ui.add_space(4.0);
    }

    /// Render the camera's 4×3 My Dial grid (`Front dial`, `Rear Dial L`, `Rear Dial R`, `Control Wheel` × `My Dial 1..3`).
    pub(crate) fn menu_my_dial_grid_ui(
        &mut self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        lines: &[Line],
        grid: &MyDialGrid,
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let HeadingSpec { depth, path, at, .. } = heading;
        let movie_menus = self.schema.camera.ui.as_ref().map(|u| u.movie_menus.as_slice()).unwrap_or(&[]);
        let menu_names: Vec<&str> = self.menus().iter().map(|m| m.name.as_str()).filter(|s| !s.is_empty()).collect();
        let primary_opt = self.schema.camera.mode_names().into_iter().find(|n| !movie_menus.iter().any(|mm| mm.eq_ignore_ascii_case(n)))
            .or_else(|| menu_names.iter().find(|n| !movie_menus.iter().any(|mm| mm.eq_ignore_ascii_case(n))).map(|s| (*s).to_string()));
        let head_summary = match (&primary_opt, movie_menus.first()) {
            (Some(p), Some(mv)) => format!("Shared across {p} & {mv}"),
            _ if menu_names.len() >= 2 => format!("Shared across {}", join_oxford(&menu_names)),
            _ => "Shared across modes".to_string(),
        };
        if !self.menu_collapsible_heading_with_summary_ui(ui, heading, Some((&head_summary, false)), ctx) {
            return;
        }
        let shared_note = format!(
            "Temporary dial assignments toggled by a custom key; shared across {}.",
            if menu_names.len() >= 2 { join_oxford(&menu_names) } else { "modes".to_string() }
        );
        let (tab, gname, active_rows, current, moved, foreign) = (ctx.tab, ctx.gname, ctx.active_rows, ctx.current, ctx.moved, ctx.foreign);
        let fold_id = menu_rows::fold_id(path, at);
        let v = ui.visuals().clone();
        let in_detail = tab.starts_with("__detail");
        let indent = if in_detail { 0.0 } else { 14.0 * (depth + 1) as f32 };
        let inner_w = (ui.available_width() - indent).max(200.0);
        let dial_w = (inner_w * 0.24).clamp(80.0, 140.0);
        let slot_w = ((inner_w - dial_w - 36.0) / 3.0).clamp(72.0, 180.0);
        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 0, bottom: 0 })
            .show(ui, |ui| {
                ui.set_max_width(inner_w);
                ui.label(RichText::new(shared_note).small().color(tone::weak(&v)));
                ui.add_space(4.0);
                egui::Grid::new(("my_dial_grid", tab, gname, &fold_id, self.target))
                    .num_columns(4)
                    .striped(true)
                    .spacing([10.0, 4.0])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Dial / Wheel").strong());
                        for si in 0..3 {
                            let h = grid.set_labels.get(si).map(String::as_str).unwrap_or(match si { 0 => "1", 1 => "2", _ => "3" });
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
                                crate::window::widgets::record_detail_custom_widget(ui, in_detail, &resp);
                                if resp.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, resp.id) {
                                    *ctx.pick_item = Some((s.name.clone(), s.key.clone()));
                                    if !in_detail {
                                        self.focus = Focus::Items;
                                        self.item_strip = None;
                                    }
                                }
                                if selected && moved {
                                    resp.scroll_to_me(None);
                                }
                            }
                            ui.end_row();
                        }
                    });
                self.menu_extra_lines_ui(ui, lines, &grid.extra_lines, depth + 1, ctx);
            });
        ui.add_space(4.0);
    }

    /// Render a camera-style `Dial/Wheel` card with `[✓] Separate M mode and other modes` checkbox and M / Other grid.
    pub(crate) fn menu_dial_wheel_panel_ui(
        &mut self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        lines: &[Line],
        panel: &DialWheelPanel,
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let HeadingSpec { depth, path, at, .. } = heading;
        let active_menu = self.menu_shown();
        let movie_menus = self.schema.camera.ui.as_ref().map(|u| u.movie_menus.as_slice()).unwrap_or(&[]);
        let active_is_movie = active_menu.as_deref().is_some_and(|m| movie_menus.iter().any(|mm| mm.eq_ignore_ascii_case(m)));
        let panel_is_movie = movie_menus.iter().any(|mm| mm.eq_ignore_ascii_case(&panel.mode_label));
        let matches_active = active_menu.as_deref().is_some_and(|_| active_is_movie == panel_is_movie);
        let movie_amp = if movie_menus.is_empty() { panel.mode_label.clone() } else { movie_menus.join(" & ") };
        let movie_slash = if movie_menus.is_empty() { panel.mode_label.clone() } else { movie_menus.join(" / ") };
        let non_movie_menu = self.menus().iter().map(|m| m.name.as_str()).find(|n| !n.is_empty() && !movie_menus.iter().any(|mm| mm.eq_ignore_ascii_case(n))).map(str::to_string);
        let primary_mode = self.schema.camera.mode_names().into_iter().find(|n| !movie_menus.iter().any(|mm| mm.eq_ignore_ascii_case(n)))
            .or_else(|| non_movie_menu.clone())
            .unwrap_or_else(|| if !panel_is_movie { panel.mode_label.clone() } else { "primary mode".to_string() });
        let summary_text = if panel_is_movie {
            if matches_active { format!("{movie_amp} (Active menu mode)") } else { movie_amp.clone() }
        } else if active_is_movie {
            match (&non_movie_menu, movie_menus.first()) {
                (Some(nm), Some(mv)) => format!("{primary_mode} only ({} lists both {nm} & {mv})", ctx.tab),
                _ => format!("{primary_mode} only ({} lists all modes)", ctx.tab),
            }
        } else {
            primary_mode.clone()
        };
        if !self.menu_collapsible_heading_with_summary_ui(ui, heading, Some((&summary_text, matches_active)), ctx) {
            return;
        }
        let (tab, gname, active_rows, current, moved, editable, foreign) = (ctx.tab, ctx.gname, ctx.active_rows, ctx.current, ctx.moved, ctx.editable, ctx.foreign);
        let fold_id = menu_rows::fold_id(path, at);
        let v = ui.visuals().clone();
        let in_detail = tab.starts_with("__detail");
        let indent = if in_detail { 0.0 } else { 14.0 * (depth + 1) as f32 };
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
                    if let Some((on_v, off_v)) = panel.separate_pair {
                        let cur_v = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
                        separated = cur_v == Some(on_v);
                        let mut chk = separated;
                        let can_toggle = editable && self.shape_ok(s) && self.locked_why(s, self.target).is_none();
                        let edited = active_rows[sep_ri].iter().any(|l| self.changed(l));
                        let sep_sel = ctx.current == Some(sep_ri);
                        ui.horizontal_wrapped(|ui| {
                            let sep_name = s.row.last().map(String::as_str).unwrap_or(s.name.as_str());
                            let lbl = if edited { format!("{EDIT_MARK} {sep_name}") } else { sep_name.to_string() };
                            let resp = egui::Frame::new()
                                .fill(if sep_sel { v.selection.bg_fill } else { egui::Color32::TRANSPARENT })
                                .corner_radius(2.0)
                                .inner_margin(egui::Margin::symmetric(4, 1))
                                .show(ui, |ui| {
                                    let rt = if sep_sel { RichText::new(lbl).color(tone::chosen_text(&v)).strong() } else { RichText::new(lbl) };
                                    ui.add_enabled(can_toggle, egui::Checkbox::new(&mut chk, rt))
                                        .on_hover_text("When checked, dials can be customized differently in M mode vs P/A/S modes.")
                                })
                                .inner;
                            crate::window::widgets::record_detail_custom_widget(ui, in_detail, &resp);
                            if sep_sel && ctx.moved {
                                resp.scroll_to_me(None);
                            }
                            if resp.changed() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, resp.id) {
                                if !resp.changed() {
                                    chk = !chk;
                                }
                                ctx.actions.push(Action::Set(self.target, s.slot(), if chk { on_v } else { off_v }));
                                *ctx.pick_item = Some((s.name.clone(), s.key.clone()));
                            }
                            if !separated {
                                ui.add(egui::Label::new(RichText::new("(Unchecked: Other modes follow M Mode)").small().color(tone::weak(&v))).extend());
                            }
                        });
                        ui.add_space(4.0);
                    }
                }
                if panel_is_movie && !panel.follow_custom_values.is_empty() {
                    ui.label(RichText::new("Inherited dial slots follow your primary mode's dial assignment until customized here.").small().color(tone::weak(&v)));
                }
                egui::Grid::new(("dial_wheel_grid", tab, gname, &fold_id, self.target))
                    .num_columns(num_cols)
                    .striped(true)
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Dial / Wheel").strong());
                        let m_col_hdr = format!("{movie_slash} M");
                        let dial_col_hdr = format!("{movie_slash} Dial");
                        if panel.has_other_col {
                            ui.label(RichText::new(if panel_is_movie { m_col_hdr.as_str() } else { "M Mode" }).strong());
                            ui.label(RichText::new("Other Modes (P / A / S)").strong());
                        } else {
                            ui.label(RichText::new(if panel_is_movie { dial_col_hdr.as_str() } else { "Assigned Function" }).strong());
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
                            let cur_v = app.doc.as_ref().and_then(|d| d.value(app.target, s.slot()));
                            let val_str = app.row_value(s);
                            let mut disp = val_str.clone();
                            if panel_is_movie && cur_v.is_some_and(|v| panel.follow_custom_values.contains(&v)) {
                                disp = format!("{val_str} (uses {primary_mode})");
                            }
                            let shown = if edited { format!("{EDIT_MARK} {disp}") } else { disp };
                            let mut vt = RichText::new(shown);
                            if edited {
                                vt = vt.color(tone::edit(&v)).strong();
                            } else if (foreign || muted) && !selected {
                                vt = vt.weak();
                            }
                            let hover = if muted {
                                format!("{}\nCurrent: {val_str}\nUnchecked: camera uses the primary dial mode setting. Click to view/edit anyway.", s.name)
                            } else {
                                format!("{}\nCurrent: {val_str}\nClick to choose function", s.name)
                            };
                            let resp = ui.horizontal(|ui| {
                                ui.set_max_width(col_w);
                                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                                ui.selectable_label(selected, vt).on_hover_text(hover)
                            }).inner;
                            crate::window::widgets::record_detail_custom_widget(ui, in_detail, &resp);
                            if resp.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, resp.id) {
                                *pick_item = Some((s.name.clone(), s.key.clone()));
                                if !in_detail {
                                    app.focus = Focus::Items;
                                    app.item_strip = None;
                                }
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
                            draw_cell(self, ui, dr.m_row_index, false, ctx.pick_item);
                            if panel.has_other_col {
                                draw_cell(self, ui, dr.other_row_index, !separated, ctx.pick_item);
                            }
                            ui.end_row();
                        }
                    });
                self.menu_extra_lines_ui(ui, lines, &panel.extra_lines, depth + 1, ctx);
            });
        ui.add_space(4.0);
    }

    /// Surface filter pills + width-bounded 2-column control list for Custom Key / Dial sections.
    pub(crate) fn menu_custom_key_panel_ui(
        &mut self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        lines: &[Line],
        panel: &CustomKeyPanel,
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let HeadingSpec { depth, path, at, .. } = heading;
        let summary = format!("{} controls", panel.controls.len());
        if !self.menu_collapsible_heading_with_summary_ui(ui, heading, Some((&summary, false)), ctx) {
            return;
        }
        let (tab, gname, active_rows, current, moved, foreign) = (ctx.tab, ctx.gname, ctx.active_rows, ctx.current, ctx.moved, ctx.foreign);
        let fold_id = menu_rows::fold_id(path, at);
        let surf_id = egui::Id::unique(("ck_surface", tab, gname, &fold_id));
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
            Some(ItemStrip::CustomKeySurface { fold_id: f, idx }) if self.workspace_pane_focused(ui.ctx(), Focus::Items) && f == &fold_id => {
                Some((*idx).min(populated.len()))
            }
            _ => None,
        };

        let v = ui.visuals().clone();
        let in_detail = tab.starts_with("__detail");
        let indent = if in_detail { 0.0 } else { 14.0 * (depth + 1) as f32 };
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
                        let r_all = crate::window::widgets::toolbar_toggle_button(ui, active_surf.is_none(), format!("All ({})", panel.controls.len()), None);
                        crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r_all);
                        if surf_strip_idx == Some(0) {
                            ui.painter().rect_stroke(r_all.rect, 2.0_f32, egui::Stroke::new(1.5_f32, tone::focus(&v)), egui::StrokeKind::Inside);
                            if moved {
                                r_all.scroll_to_me(None);
                            }
                        }
                        if r_all.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r_all.id) {
                            active_surf = None;
                            ui.ctx().data_mut(|d| d.insert_temp(surf_id, active_surf));
                            if !in_detail {
                                self.focus = Focus::Items;
                                self.item_strip = Some(ItemStrip::CustomKeySurface { fold_id: fold_id.clone(), idx: 0 });
                                self.item_head = None;
                            }
                        }
                        for (pi, &(sf, n)) in populated.iter().enumerate() {
                            let r = crate::window::widgets::toolbar_toggle_button(ui, active_surf == Some(sf), format!("{} ({n})", sf.label()), None);
                            crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
                            if surf_strip_idx == Some(1 + pi) {
                                ui.painter().rect_stroke(r.rect, 2.0_f32, egui::Stroke::new(1.5_f32, tone::focus(&v)), egui::StrokeKind::Inside);
                                if moved {
                                    r.scroll_to_me(None);
                                }
                            }
                            if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id) {
                                active_surf = Some(sf);
                                ui.ctx().data_mut(|d| d.insert_temp(surf_id, active_surf));
                                if !in_detail {
                                    self.focus = Focus::Items;
                                    self.item_strip = Some(ItemStrip::CustomKeySurface { fold_id: fold_id.clone(), idx: 1 + pi });
                                    self.item_head = None;
                                }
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
                            crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r1);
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
                            crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r2);
                            if r1.clicked()
                                || r2.clicked()
                                || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r1.id)
                                || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r2.id)
                            {
                                *ctx.pick_item = Some((s.name.clone(), s.key.clone()));
                                if !in_detail {
                                    self.focus = Focus::Items;
                                    self.item_strip = None;
                                }
                            }
                            if selected && moved {
                                r1.scroll_to_me(None);
                            }
                            ui.end_row();
                        }
                    });

                self.menu_extra_lines_ui(ui, lines, &panel.extra_lines, depth + 1, ctx);
            });
        ui.add_space(4.0);
    }

    /// Side-by-side matrix aligning custom button/dial assignments across modes (Option C inside Option A).
    pub(crate) fn menu_cross_mode_matrix_ui(
        &mut self,
        ui: &mut egui::Ui,
        matrix: &CrossModeMatrix,
        ctx: CrossModeCtx<'_>,
        pick_item: &mut Option<(String, String)>,
    ) {
        let CrossModeCtx { tab, gname, active_rows, current, moved, foreign } = ctx;
        let surf_id = egui::Id::unique(("ck_cross_surf", tab, gname));
        let diff_id = egui::Id::unique(("ck_cross_diff", tab, gname));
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
            Some(ItemStrip::CrossFilter { idx }) if self.workspace_pane_focused(ui.ctx(), Focus::Items) => Some(idx.min(filter_count - 1)),
            _ => None,
        };
        let v = ui.visuals().clone();
        ui.horizontal_wrapped(|ui| {
            if populated.len() >= 2 {
                ui.label(RichText::new("Surface:").small().color(tone::weak(&v)));
                let r_all = crate::window::widgets::toolbar_toggle_button(ui, active_surf.is_none(), format!("All ({})", matrix.rows.len()), None);
                if cross_strip_idx == Some(0) {
                    ui.painter().rect_stroke(r_all.rect, 2.0_f32, egui::Stroke::new(1.5_f32, tone::focus(&v)), egui::StrokeKind::Inside);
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
                    let r = crate::window::widgets::toolbar_toggle_button(ui, active_surf == Some(sf), format!("{} ({n})", sf.label()), None);
                    if cross_strip_idx == Some(1 + pi) {
                        ui.painter().rect_stroke(r.rect, 2.0_f32, egui::Stroke::new(1.5_f32, tone::focus(&v)), egui::StrokeKind::Inside);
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
                ui.painter().rect_stroke(cb.rect, 2.0_f32, egui::Stroke::new(1.5_f32, tone::focus(&v)), egui::StrokeKind::Inside);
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


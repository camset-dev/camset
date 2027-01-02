use super::*;

// ---------------------------------------------------------------------------
// 4. Zebra Custom 1 / 2 (0..109+ IRE band card + Std+Range / Lower Limit filter)
// ---------------------------------------------------------------------------

pub(crate) fn zebra_band_summary(
    is_lower_limit: bool,
    std_val: i64,
    range_val: i64,
    lower_val: i64,
    ire_max: i64,
) -> (String, f32, f32) {
    let scale = (ire_max + 1).max(1) as f32;
    if is_lower_limit {
        let lo = lower_val.clamp(0, ire_max);
        (format!("{lo}+ IRE ({lo}% – {ire_max}%+)"), lo as f32 / scale, 1.0)
    } else {
        let lo = (std_val - range_val).clamp(0, ire_max);
        let hi = (std_val + range_val).clamp(0, ire_max);
        (
            format!("{lo}% – {hi}% IRE ({std_val}% ± {range_val}%)"),
            lo as f32 / scale,
            ((hi + 1).min(ire_max + 1)) as f32 / scale,
        )
    }
}

pub(crate) fn paint_zebra_ire_card(
    ui: &mut egui::Ui,
    is_lower_limit: bool,
    std_val: i64,
    range_val: i64,
    lower_val: i64,
    ire_max: i64,
) {
    let (summary, t_lo, t_hi) = zebra_band_summary(is_lower_limit, std_val, range_val, lower_val, ire_max);
    let scale = (ire_max + 1).max(1) as f32;
    let v = ui.visuals().clone();
    egui::Frame::new()
        .fill(tone::boxed(&v))
        .stroke(v.widgets.noninteractive.bg_stroke)
        .corner_radius(2.0)
        .inner_margin(egui::Margin::symmetric(8, 5))
        .show(ui, |ui| {
            let max_w = ui.available_width().clamp(140.0, 280.0);
            ui.set_max_width(max_w);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("IRE Band:").small().color(tone::weak(&v)));
                ui.label(RichText::new(summary).small().strong());
            });
            ui.add_space(3.0);
            let bar_w = max_w.min(ui.available_width()).max(110.0);
            let (bar_rect, _) = ui.allocate_exact_size(egui::vec2(bar_w, 18.0), egui::Sense::hover());
            if ui.is_rect_visible(bar_rect) {
                let p = ui.painter_at(bar_rect);
                p.rect(bar_rect, 2.0, v.extreme_bg_color, egui::Stroke::new(1.0_f32, tone::weak(&v)), egui::StrokeKind::Inside);
                let x0 = bar_rect.left() + bar_rect.width() * t_lo.clamp(0.0, 1.0);
                let x1 = bar_rect.left() + bar_rect.width() * t_hi.clamp(t_lo, 1.0);
                let band = egui::Rect::from_min_max(egui::pos2(x0, bar_rect.top() + 1.0), egui::pos2(x1.max(x0 + 3.0), bar_rect.bottom() - 1.0));
                let fill_col = v.selection.bg_fill.gamma_multiply(0.55);
                p.rect_filled(band, 1.0, fill_col);
                let stripe_c = v.strong_text_color().gamma_multiply(0.7);
                let pb = ui.painter_at(band);
                let mut sx = band.left() - band.height();
                while sx < band.right() {
                    pb.line_segment(
                        [egui::pos2(sx, band.bottom()), egui::pos2(sx + band.height(), band.top())],
                        egui::Stroke::new(1.0_f32, stripe_c),
                    );
                    sx += 4.5;
                }
                p.rect_stroke(band, 1.0, egui::Stroke::new(1.0_f32, v.selection.stroke.color), egui::StrokeKind::Inside);
                for tick in [0, 50, 70, 100, ire_max] {
                    let tx = bar_rect.left() + bar_rect.width() * (tick as f32 / scale);
                    p.line_segment(
                        [egui::pos2(tx, bar_rect.bottom() - 4.0), egui::pos2(tx, bar_rect.bottom())],
                        egui::Stroke::new(1.0_f32, tone::weak(&v)),
                    );
                }
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(RichText::new("0%").small().color(tone::weak(&v)));
                ui.add_space((bar_w * 0.40 - 18.0).max(4.0));
                ui.label(RichText::new("50%").small().color(tone::weak(&v)));
                ui.add_space((bar_w * 0.14 - 16.0).max(4.0));
                ui.label(RichText::new("70%").small().color(tone::weak(&v)));
                ui.add_space((bar_w * 0.22 - 18.0).max(4.0));
                ui.label(RichText::new(format!("{ire_max}%+")).small().color(tone::weak(&v)));
            });
        });
}

pub(crate) struct ZebraCustomBlock {
    pub(crate) type_idx: usize,
    pub(crate) std_idx: Option<usize>,
    pub(crate) range_idx: Option<usize>,
    pub(crate) lower_idx: Option<usize>,
    pub(crate) lower_values: Vec<i64>,
    pub(crate) defaults: [i64; 3],
    pub(crate) ire_max: i64,
    pub(crate) extra_rows: Vec<usize>,
    pub(crate) expert_rows: Vec<usize>,
}

pub(crate) fn zebra_custom_block(
    lines: &[Line],
    rows: &[Vec<Setting>],
    start_li: usize,
    ui_spec: Option<&camset_editor::schema::CameraUi>,
) -> Option<(usize, ZebraCustomBlock)> {
    let Line::Heading { label, path, .. } = lines.get(start_li)? else {
        return None;
    };
    let panel = ui_spec?.panels.iter().find(|p| {
        p.kind == "zebra_custom"
            && p.heading.last().is_some_and(|h| h == label)
            && p.heading.first().is_none_or(|h0| path.first().is_none_or(|p0| h0 == p0))
    })?;
    let mode_key = panel.mode_key.as_deref()?;
    let end_li = heading_span(lines, start_li)?;
    let (mut type_idx, mut std_idx, mut range_idx, mut lower_idx) = (None, None, None, None);
    let mut extra_rows = Vec::new();
    let mut expert_rows = Vec::new();

    for line in lines.iter().take(end_li).skip(start_li + 1) {
        let Line::Row { index, .. } = line else { continue };
        let s = &rows[*index][0];
        if App::expert_only(s) {
            expert_rows.push(*index);
            continue;
        }
        if s.key == mode_key {
            type_idx = Some(*index);
        } else if panel.std_key.as_deref() == Some(s.key.as_str()) {
            std_idx = Some(*index);
        } else if panel.range_key.as_deref() == Some(s.key.as_str()) {
            range_idx = Some(*index);
        } else if panel.lower_key.as_deref() == Some(s.key.as_str()) {
            lower_idx = Some(*index);
        } else {
            extra_rows.push(*index);
        }
    }
    let defaults = if panel.defaults.len() == 3 {
        [panel.defaults[0], panel.defaults[1], panel.defaults[2]]
    } else {
        [70, 5, 100]
    };
    Some((
        end_li,
        ZebraCustomBlock {
            type_idx: type_idx?,
            std_idx,
            range_idx,
            lower_idx,
            lower_values: panel.lower_values.clone(),
            defaults,
            ire_max: panel.ire_max.unwrap_or(100),
            extra_rows,
            expert_rows,
        },
    ))
}

impl ZebraCustomBlock {
    pub(super) fn state(&self, app: &App, active_rows: &[Vec<Setting>]) -> (bool, i64, i64, i64) {
        let type_s = &active_rows[self.type_idx][0];
        let type_v = app.doc.as_ref().and_then(|d| d.value(app.target, type_s.slot()));
        let is_lower = type_v.is_some_and(|v| self.lower_values.contains(&v));
        let read = |opt: Option<usize>, def: i64| -> i64 {
            opt.and_then(|ri| {
                let s = &active_rows[ri][0];
                app.doc.as_ref().and_then(|d| d.value(app.target, s.slot()))
            }).unwrap_or(def)
        };
        (
            is_lower,
            read(self.std_idx, self.defaults[0]),
            read(self.range_idx, self.defaults[1]),
            read(self.lower_idx, self.defaults[2]),
        )
    }

    pub(crate) fn visible_rows(&self, app: &App, active_rows: &[Vec<Setting>]) -> Vec<usize> {
        let (is_lower, _, _, _) = self.state(app, active_rows);
        let mut out = vec![self.type_idx];
        let push_if = |out: &mut Vec<usize>, opt: Option<usize>, active: bool| {
            if let Some(ri) = opt {
                if active || active_rows[ri].iter().any(|l| app.changed(l)) {
                    out.push(ri);
                }
            }
        };
        push_if(&mut out, self.std_idx, !is_lower);
        push_if(&mut out, self.range_idx, !is_lower);
        push_if(&mut out, self.lower_idx, is_lower);
        out.extend(self.extra_rows.iter().copied());
        out
    }

    pub(crate) fn collapsed_summary(&self, app: &App, active_rows: &[Vec<Setting>]) -> Option<(String, bool)> {
        let (is_lower, sv, rv, lv) = self.state(app, active_rows);
        Some((zebra_band_summary(is_lower, sv, rv, lv, self.ire_max).0, false))
    }
}

impl App {
    fn find_zebra_panel(&self, owner_name: &str, option: &str) -> Option<&camset_editor::schema::UiPanelSpec> {
        self.schema.camera.ui.as_ref()?.panels.iter().find(|p| {
            p.kind == "zebra_custom"
                && p.heading.first().is_some_and(|h| h == owner_name)
                && (p.option_label.as_deref() == Some(option) || p.heading.last().is_some_and(|h| h == option))
        })
    }

    /// Detect inline/OptionPage zebra custom rows declaratively so inactive rows are skipped and the IRE card draws above them.
    pub(crate) fn zebra_inline_meta(&self, doc: &Doc, owner_name: &str, option: &str, sub_rows: &[Vec<Setting>]) -> Option<(bool, i64, i64, i64, i64)> {
        let panel = self.find_zebra_panel(owner_name, option)?;
        let mode_key = panel.mode_key.as_deref()?;
        let type_s = &sub_rows.iter().find(|r| r[0].key == mode_key)?[0];
        let type_v = doc.value(self.target, type_s.slot());
        let is_lower = type_v.is_some_and(|v| panel.lower_values.contains(&v));
        let defaults = if panel.defaults.len() == 3 {
            [panel.defaults[0], panel.defaults[1], panel.defaults[2]]
        } else {
            [70, 5, 100]
        };
        let read_k = |key_opt: Option<&str>, def: i64| -> i64 {
            key_opt
                .and_then(|k| sub_rows.iter().find(|r| r[0].key == k))
                .and_then(|r| doc.value(self.target, r[0].slot()))
                .unwrap_or(def)
        };
        Some((
            is_lower,
            read_k(panel.std_key.as_deref(), defaults[0]),
            read_k(panel.range_key.as_deref(), defaults[1]),
            read_k(panel.lower_key.as_deref(), defaults[2]),
            panel.ire_max.unwrap_or(100),
        ))
    }

    pub(crate) fn zebra_inline_skip(&self, doc: &Doc, owner_name: &str, option: &str, sub_rows: &[Vec<Setting>], row: &[Setting]) -> bool {
        let Some(panel) = self.find_zebra_panel(owner_name, option) else {
            return false;
        };
        let Some((is_lower, _, _, _, _)) = self.zebra_inline_meta(doc, owner_name, option, sub_rows) else {
            return false;
        };
        if row.iter().any(|l| self.changed(l)) {
            return false;
        }
        let k = row[0].key.as_str();
        (is_lower && (panel.std_key.as_deref() == Some(k) || panel.range_key.as_deref() == Some(k)))
            || (!is_lower && panel.lower_key.as_deref() == Some(k))
    }

    pub(crate) fn menu_zebra_custom_ui(
        &mut self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        block: &ZebraCustomBlock,
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let HeadingSpec { depth, path, at, .. } = heading;
        let sum = block.collapsed_summary(self, ctx.active_rows);
        let sum_ref = sum.as_ref().map(|(t, a)| (t.as_str(), *a));
        if !self.menu_collapsible_heading_with_summary_ui(ui, heading, sum_ref, ctx) {
            return;
        }
        let (tab, gname, active_rows, current, moved, foreign) = (ctx.tab, ctx.gname, ctx.active_rows, ctx.current, ctx.moved, ctx.foreign);
        let in_detail = tab.starts_with("__detail");
        let (is_lower, sv, rv, lv) = block.state(self, active_rows);
        let visible = block.visible_rows(self, active_rows);
        let indent = INDENT * (depth + 1) as f32;
        let fold_id = menu_rows::fold_id(path, at);
        let v = ui.visuals().clone();

        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 2, bottom: 4 })
            .show(ui, |ui| {
                paint_zebra_ire_card(ui, is_lower, sv, rv, lv, block.ire_max);
                ui.add_space(4.0);
                egui::Grid::new(("zebra_c_grid", tab, gname, &fold_id, self.target))
                    .striped(true)
                    .num_columns(2)
                    .spacing([14.0, 4.0])
                    .show(ui, |ui| {
                        for ri in visible {
                            let row = &active_rows[ri];
                            let s = &row[0];
                            let edited = row.iter().any(|l| self.changed(l));
                            let sel = current == Some(ri);
                            let short = s.name.split(" > ").last()
                                .unwrap_or_else(|| {
                                    let low = s.name.to_ascii_lowercase();
                                    if low.ends_with("lower limit") { "Lower Limit" }
                                    else if low.ends_with("standard") { "Standard" }
                                    else if low.ends_with("range") { "Range" }
                                    else if low.ends_with("type") { "Type" }
                                    else { s.name.as_str() }
                                });
                            let mut rt = RichText::new(if edited { format!("{EDIT_MARK} {short}") } else { short.to_string() }).small();
                            if edited {
                                rt = rt.color(tone::edit(&v)).strong();
                            }
                            let lr = ui.selectable_label(sel, rt).on_hover_text(&s.name);
                            if lr.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, lr.id) {
                                *ctx.pick_item = Some((s.name.clone(), s.key.clone()));
                                if !in_detail {
                                    self.focus = Focus::Items;
                                }
                            }
                            if sel && moved {
                                lr.scroll_to_me(None);
                            }
                            let enabled = self.draw_panel_choice_cell(ui, ("zb_c", ri, 0), ri, foreign, ctx);
                            if !enabled {
                                crate::window::widgets::record_detail_custom_widget(ui, in_detail, &lr);
                            }
                            ui.end_row();
                        }
                    });
                if self.expert_hidden_settings() && !block.expert_rows.is_empty() {
                    for &ri in &block.expert_rows {
                        ui.label(RichText::new(&active_rows[ri][0].name).small().weak());
                    }
                }
            });
    }
}

// ---------------------------------------------------------------------------
// 5. File/Folder Settings & File Settings (live card folder/filename preview)
// ---------------------------------------------------------------------------

#[cfg(test)]
pub(crate) fn stills_file_preview(
    prefix: &str,
    folder_label: &str,
    number_label: &str,
    spec: Option<&camset_editor::schema::UiFilePreviewSpec>,
) -> String {
    stills_file_preview_vals(prefix, None, folder_label, None, number_label, spec)
}

pub(crate) fn stills_file_preview_vals(
    prefix: &str,
    folder_val: Option<i64>,
    folder_label: &str,
    number_val: Option<i64>,
    number_label: &str,
    spec: Option<&camset_editor::schema::UiFilePreviewSpec>,
) -> String {
    let cleaned: String = prefix.trim().chars().filter(|&c| c != '\0').collect();
    let def_pfx = spec.and_then(|s| s.default_prefix.as_deref()).filter(|s| !s.is_empty()).unwrap_or("IMG");
    let pfx = if cleaned.is_empty() { def_pfx } else { cleaned.as_str() };
    let is_date = match (folder_val, spec) {
        (Some(v), Some(sp)) if !sp.date_folder_values.is_empty() => sp.date_folder_values.contains(&v),
        _ => folder_label.to_ascii_lowercase().contains("date"),
    };
    let folder = if is_date {
        spec.and_then(|s| s.date_folder.as_deref()).filter(|s| !s.is_empty()).unwrap_or("100DATE")
    } else {
        spec.and_then(|s| s.default_folder.as_deref()).filter(|s| !s.is_empty()).unwrap_or("100MEDIA")
    };
    let ext = spec.and_then(|s| s.sample_ext.as_deref()).unwrap_or("");
    let is_reset = match (number_val, spec) {
        (Some(v), Some(sp)) if !sp.reset_values.is_empty() => sp.reset_values.contains(&v),
        _ => number_label.eq_ignore_ascii_case("Reset"),
    };
    let num_tag = if is_reset {
        "Reset → 00001"
    } else {
        "Series"
    };
    let tmpl = spec.and_then(|s| s.still_template.as_deref()).filter(|t| !t.is_empty()).unwrap_or("DCIM/{folder}/{prefix}00001{ext}");
    let body = tmpl
        .replace("{folder}", folder)
        .replace("{prefix}", pfx)
        .replace("{ext}", ext);
    format!("{body}  ({num_tag})")
}

pub(crate) fn movie_file_preview(
    fmt_val: Option<i64>,
    fmt_label: &str,
    title: &str,
    cam_id: Option<&str>,
    reel: Option<i64>,
    cam_pos: Option<&str>,
    spec: Option<&camset_editor::schema::UiFilePreviewSpec>,
) -> String {
    let trimmed = title.trim();
    let def_pfx = spec.and_then(|s| s.default_prefix.as_deref()).filter(|s| !s.is_empty()).unwrap_or("C");
    let t = if trimmed.is_empty() { def_pfx } else { trimmed };
    let cid = cam_id.map(str::trim).filter(|s| !s.is_empty()).unwrap_or("A");
    let reel_str = format!("{:03}", reel.unwrap_or(1).clamp(1, 999));
    let pos = cam_pos.map(str::trim).filter(|s| !s.is_empty()).unwrap_or("C");
    let ext = spec.and_then(|s| s.sample_ext.as_deref()).unwrap_or("");
    let low = fmt_label.to_ascii_lowercase();
    let tmpl = spec.and_then(|s| {
        s.movie_formats.iter().find(|f| {
            let has_match = !f.match_values.is_empty() || f.match_token.is_some();
            if !has_match {
                return false;
            }
            (fmt_val.is_some_and(|v| f.match_values.contains(&v)))
                || f.match_token.as_deref().is_some_and(|tok| low.contains(&tok.to_ascii_lowercase()))
        }).or_else(|| {
            s.movie_formats.iter().find(|f| f.match_values.is_empty() && f.match_token.is_none())
        }).map(|f| f.template.as_str())
    }).unwrap_or("{default_prefix}0001{ext}");
    tmpl.replace("{cam_id}", cid)
        .replace("{reel:03}", &reel_str)
        .replace("{cam_pos}", pos)
        .replace("{title}", t)
        .replace("{default_prefix}", def_pfx)
        .replace("{ext}", ext)
}

#[derive(Clone, Debug)]
pub(crate) enum FilePreviewItem {
    Row(usize),
    NoRecord { label: String, depth: usize, at: i64 },
}

pub(crate) struct FilePreviewBlock {
    pub(crate) is_movie: bool,
    pub(crate) preview_spec: Option<camset_editor::schema::UiFilePreviewSpec>,
    pub(crate) items: Vec<FilePreviewItem>,
    pub(crate) prefix_idx: Option<usize>,
    pub(crate) folder_idx: Option<usize>,
    pub(crate) number_idx: Option<usize>,
    pub(crate) fmt_idx: Option<usize>,
    pub(crate) title_idx: Option<usize>,
    pub(crate) cam_id_idx: Option<usize>,
    pub(crate) reel_idx: Option<usize>,
    pub(crate) cam_pos_idx: Option<usize>,
    pub(crate) expert_rows: Vec<usize>,
}

pub(crate) fn file_preview_block(
    lines: &[Line],
    rows: &[Vec<Setting>],
    start_li: usize,
    ui_spec: Option<&camset_editor::schema::CameraUi>,
) -> Option<(usize, FilePreviewBlock)> {
    let Line::Heading { label, depth, .. } = lines.get(start_li)? else {
        return None;
    };
    if *depth != 0 {
        return None;
    }
    let preview_spec = ui_spec
        .and_then(|u| u.panels.iter().find(|p| p.kind == "file_preview" && p.heading.last().is_some_and(|h| h == label)))
        .and_then(|p| p.preview.clone())?;
    let is_movie = preview_spec.kind.as_deref() == Some("movie");
    let end_li = heading_span(lines, start_li)?;
    let mut items = Vec::new();
    let mut has_row = false;
    let mut expert_rows = Vec::new();
    let (mut prefix_idx, mut folder_idx, mut number_idx) = (None, None, None);
    let (mut fmt_idx, mut title_idx, mut cam_id_idx, mut reel_idx, mut cam_pos_idx) = (None, None, None, None, None);

    for line in lines.iter().take(end_li).skip(start_li + 1) {
        match line {
            Line::Row { index, .. } => {
                let s = &rows[*index][0];
                if App::expert_only(s) {
                    expert_rows.push(*index);
                    continue;
                }
                items.push(FilePreviewItem::Row(*index));
                has_row = true;
                let k = s.key.as_str();
                if preview_spec.prefix_key.as_deref() == Some(k) {
                    prefix_idx = Some(*index);
                } else if preview_spec.folder_form_key.as_deref() == Some(k) {
                    folder_idx = Some(*index);
                } else if preview_spec.number_key.as_deref() == Some(k) {
                    number_idx = Some(*index);
                } else if preview_spec.format_key.as_deref() == Some(k) {
                    fmt_idx = Some(*index);
                } else if preview_spec.title_key.as_deref() == Some(k) {
                    title_idx = Some(*index);
                } else if preview_spec.cam_id_key.as_deref() == Some(k) {
                    cam_id_idx = Some(*index);
                } else if preview_spec.reel_key.as_deref() == Some(k) {
                    reel_idx = Some(*index);
                } else if preview_spec.cam_pos_key.as_deref() == Some(k) {
                    cam_pos_idx = Some(*index);
                }
            }
            Line::NoRecord { label, depth, at } => {
                items.push(FilePreviewItem::NoRecord { label: label.clone(), depth: *depth, at: *at });
            }
            _ => continue,
        }
    }
    if !has_row {
        return None;
    }
    Some((
        end_li,
        FilePreviewBlock {
            is_movie,
            preview_spec: Some(preview_spec),
            items,
            prefix_idx,
            folder_idx,
            number_idx,
            fmt_idx,
            title_idx,
            cam_id_idx,
            reel_idx,
            cam_pos_idx,
            expert_rows,
        },
    ))
}

impl FilePreviewBlock {
    pub(crate) fn preview_text(&self, app: &App, active_rows: &[Vec<Setting>]) -> String {
        let lbl_of = |opt: Option<usize>, def: &str| -> String {
            opt.and_then(|ri| {
                let s = &active_rows[ri][0];
                app.doc.as_ref().and_then(|d| d.value(app.target, s.slot())).and_then(|v| s.label_for(v)).map(str::to_string)
            }).unwrap_or_else(|| def.to_string())
        };
        let txt_of = |opt: Option<usize>| -> String {
            opt.and_then(|ri| {
                let s = &active_rows[ri][0];
                app.doc.as_ref()?.edited.sections.get(app.target)?.get(s.id)?.text()
            }).unwrap_or_default()
        };
        if self.is_movie {
            let fmt_val = self.fmt_idx.and_then(|ri| {
                let s = &active_rows[ri][0];
                app.doc.as_ref().and_then(|d| d.value(app.target, s.slot()))
            });
            let fmt = lbl_of(self.fmt_idx, "Standard");
            let title = txt_of(self.title_idx);
            let cid = lbl_of(self.cam_id_idx, "A");
            let reel = self.reel_idx.and_then(|ri| {
                let s = &active_rows[ri][0];
                app.doc.as_ref().and_then(|d| d.value(app.target, s.slot()))
            });
            let cpos = lbl_of(self.cam_pos_idx, "C");
            movie_file_preview(fmt_val, &fmt, &title, Some(&cid), reel, Some(&cpos), self.preview_spec.as_ref())
        } else {
            let val_of = |opt: Option<usize>| -> Option<i64> {
                opt.and_then(|ri| {
                    let s = &active_rows[ri][0];
                    app.doc.as_ref().and_then(|d| d.value(app.target, s.slot()))
                })
            };
            let pfx = txt_of(self.prefix_idx);
            let folder_val = val_of(self.folder_idx);
            let num_val = val_of(self.number_idx);
            let folder = lbl_of(self.folder_idx, "Standard Form");
            let num = lbl_of(self.number_idx, "Series");
            stills_file_preview_vals(&pfx, folder_val, &folder, num_val, &num, self.preview_spec.as_ref())
        }
    }

    pub(crate) fn collapsed_summary(&self, app: &App, active_rows: &[Vec<Setting>]) -> Option<(String, bool)> {
        Some((self.preview_text(app, active_rows), false))
    }
}

impl App {
    pub(crate) fn menu_file_preview_ui(
        &mut self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        block: &FilePreviewBlock,
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let HeadingSpec { depth, path, at, .. } = heading;
        let sum = block.collapsed_summary(self, ctx.active_rows);
        let sum_ref = sum.as_ref().map(|(t, a)| (t.as_str(), *a));
        if !self.menu_collapsible_heading_with_summary_ui(ui, heading, sum_ref, ctx) {
            return;
        }
        let (tab, gname, active_rows, current, moved, foreign) = (ctx.tab, ctx.gname, ctx.active_rows, ctx.current, ctx.moved, ctx.foreign);
        let in_detail = tab.starts_with("__detail");
        let preview = block.preview_text(self, active_rows);
        let indent = INDENT * (depth + 1) as f32;
        let fold_id = menu_rows::fold_id(path, at);
        let v = ui.visuals().clone();

        egui::Frame::new()
            .outer_margin(egui::Margin { left: indent.round().clamp(0.0, 127.0) as i8, right: 0, top: 2, bottom: 4 })
            .show(ui, |ui| {
                egui::Frame::new()
                    .fill(tone::boxed(&v))
                    .stroke(v.widgets.noninteractive.bg_stroke)
                    .corner_radius(2.0)
                    .inner_margin(egui::Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        let mut job = egui::text::LayoutJob::default();
                        job.append(
                            "Preview:  ",
                            0.0,
                            egui::TextFormat::simple(egui::TextStyle::Small.resolve(ui.style()), tone::weak(&v)),
                        );
                        job.append(
                            &preview,
                            0.0,
                            egui::TextFormat::simple(
                                egui::FontId::new(egui::TextStyle::Body.resolve(ui.style()).size, egui::FontFamily::Monospace),
                                v.strong_text_color(),
                            ),
                        );
                        ui.add(egui::Label::new(job).wrap());
                    });
                ui.add_space(4.0);
                egui::Grid::new(("fp_grid", tab, gname, &fold_id, self.target))
                    .striped(true)
                    .num_columns(2)
                    .spacing([14.0, 4.0])
                    .show(ui, |ui| {
                        for item in &block.items {
                            match item {
                                FilePreviewItem::Row(ri) => {
                                    let ri = *ri;
                                    let row = &active_rows[ri];
                                    let s = &row[0];
                                    let edited = row.iter().any(|l| self.changed(l));
                                    let sel = current == Some(ri);
                                    let short = s.row.last().map(String::as_str).unwrap_or(s.name.as_str());
                                    let mut rt = RichText::new(if edited { format!("{EDIT_MARK} {short}") } else { short.to_string() }).small();
                                    if edited {
                                        rt = rt.color(tone::edit(&v)).strong();
                                    }
                                    let lr = ui.selectable_label(sel, rt).on_hover_text(&s.name);
                                    if lr.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, lr.id) {
                                        *ctx.pick_item = Some((s.name.clone(), s.key.clone()));
                                        if !in_detail {
                                            self.focus = Focus::Items;
                                        }
                                    }
                                    if sel && moved {
                                        lr.scroll_to_me(None);
                                    }
                                    let enabled = self.draw_panel_choice_cell(ui, ("fp_c", ri, 0), ri, foreign, ctx);
                                    if !enabled {
                                        crate::window::widgets::record_detail_custom_widget(ui, in_detail, &lr);
                                    }
                                    ui.end_row();
                                }
                                FilePreviewItem::NoRecord { label, depth, at } => {
                                    let selected_norec = self.item_no_record.as_ref().is_some_and(|(nl, nd, na)| nl == label && nd == depth && na == at);
                                    let txt = RichText::new(label)
                                        .small()
                                        .color(if selected_norec { tone::chosen_text(&v) } else { tone::weak(&v) });
                                    let lr = ui.selectable_label(selected_norec, txt).on_hover_text(menu_rows::NO_RECORD_HOVER);
                                    crate::window::widgets::record_detail_custom_widget(ui, in_detail, &lr);
                                    if lr.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, lr.id) {
                                        *ctx.pick_norec = Some((label.clone(), *depth, *at));
                                        if !in_detail {
                                            self.focus = Focus::Items;
                                        }
                                    }
                                    if selected_norec && moved {
                                        lr.scroll_to_me(None);
                                    }
                                    let chip = egui::Frame::new()
                                        .corner_radius(8.0)
                                        .inner_margin(egui::Margin::symmetric(6, 1))
                                        .fill(v.widgets.inactive.bg_fill)
                                        .show(ui, |ui| {
                                            ui.label(RichText::new(menu_rows::CAMERA_ONLY).small().color(tone::weak(&v)));
                                        })
                                        .response;
                                    chip.on_hover_text(menu_rows::NO_RECORD_HOVER);
                                    ui.end_row();
                                }
                            }
                        }
                    });
                if self.expert_hidden_settings() && !block.expert_rows.is_empty() {
                    for &ri in &block.expert_rows {
                        ui.label(RichText::new(&active_rows[ri][0].name).small().weak());
                    }
                }
            });
    }

    pub(crate) fn draw_panel_choice_cell(
        &mut self,
        ui: &mut egui::Ui,
        id_tag: (&str, usize, usize),
        row_idx: usize,
        dimmed: bool,
        ctx: &mut MenuPanelCtx<'_>,
    ) -> bool {
        self.draw_panel_choice_cell_styled(ui, id_tag, row_idx, dimmed, dimmed, ctx)
    }

    pub(super) fn draw_panel_choice_cell_styled(
        &mut self,
        ui: &mut egui::Ui,
        id_tag: (&str, usize, usize),
        row_idx: usize,
        disabled: bool,
        muted: bool,
        ctx: &mut MenuPanelCtx<'_>,
    ) -> bool {
        let MenuPanelCtx { tab, editable, active_rows, actions, pick_item, .. } = &mut *ctx;
        let in_detail = tab.starts_with("__detail");
        let editable = *editable;
        let actions: &mut Vec<Action> = actions;
        let pick_item: &mut Option<(String, String)> = pick_item;
        let row = &active_rows[row_idx];
        let s = &row[0];
        let v = ui.visuals().clone();
        let row_h = ui.spacing().interact_size.y;
        if let Some(rule) = &s.text {
            let rec = self.doc.as_ref().and_then(|d| d.edited.sections.get(self.target)?.get(s.id));
            let cur_text = rec.and_then(|r| r.text()).unwrap_or_default();
            let opened = self.doc.as_ref().map_or(0, |d| d.opened);
            let can = editable && !disabled && rec.is_some() && row.iter().all(|l| self.shape_ok(l)) && self.locked_why(s, self.target).is_none();
            let id = egui::Id::unique(("panel_txt", id_tag.0, s.key.as_str(), self.target, opened, cur_text.as_str()));
            let mut buf = ui.ctx().data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| cur_text.clone());
            ui.horizontal(|ui| {
                ui.set_min_height(row_h);
                ui.push_id((id_tag.0, id_tag.1, id_tag.2, &s.key), |ui| {
                    ui.add_enabled_ui(can, |ui| {
                        let te = ui.add(egui::TextEdit::singleline(&mut buf).desired_width(110.0).char_limit(rule.max_len));
                        crate::window::widgets::record_detail_custom_edit(ui, in_detail, &te);
                        if rule.uppercase {
                            buf = buf.to_uppercase();
                        }
                        if rule.check(&buf).is_ok() && buf != cur_text && (te.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                            actions.push(Action::SetText(self.target, s.id, buf.clone()));
                            if !in_detail {
                                *pick_item = Some((s.name.clone(), s.key.clone()));
                            }
                        }
                    });
                });
            });
            ui.ctx().data_mut(|d| d.insert_temp(id, buf));
            return can;
        }
        let cur = self.doc.as_ref().and_then(|d| d.value(self.target, s.slot()));
        let lock = self.locked_why(s, self.target);
        let can_edit = editable && !disabled && s.scalar && self.shape_ok(s) && lock.is_none();
        let panel_reason = if disabled && lock.is_none() {
            match id_tag.0 {
                "rf_ss_min" | "rf_ss_max" => Some("Enable Shutter Speed Range first."),
                "rf_iso" => Some("Enable ISO first."),
                "rf_iso_min" | "rf_iso_max" => Some("Enable ISO and set Flash ISO to AUTO to edit AUTO Min/Max."),
                _ => None,
            }
        } else {
            None
        };
        let lock_tip = lock.as_ref().map(|(w, h)| if h.is_empty() { w.as_str() } else { h.as_str() }).or(panel_reason);
        let edited = row.iter().any(|l| self.changed(l));
        if let (Some((lo, hi)), Some(cur_v)) = (self.edit_range_in(self.target, s), cur) {
            let step = s.step.unwrap_or(1).max(1);
            let mut next_v = cur_v.clamp(lo, hi);
            let mut edited_here = false;
            ui.horizontal(|ui| {
                ui.set_min_height(row_h);
                ui.push_id((id_tag.0, id_tag.1, id_tag.2, &s.key), |ui| {
                    ui.add_enabled_ui(can_edit, |ui| {
                        let mut r = ui.add(egui::DragValue::new(&mut next_v).range(lo..=hi).speed(0.5));
                        if let Some(tip) = lock_tip {
                            r = r.on_disabled_hover_text(tip).on_hover_text(tip);
                        }
                        edited_here |= r.changed();
                        crate::window::widgets::record_detail_custom_edit(ui, in_detail, &r);
                    });
                });
            });
            next_v = snap_to_step(next_v, lo, hi, step);
            if edited_here && next_v != cur_v {
                actions.push(Action::Set(self.target, s.slot(), next_v));
                if !in_detail {
                    *pick_item = Some((s.name.clone(), s.key.clone()));
                }
            }
            return can_edit;
        }
        let cur_lbl = Self::describe(s, cur);
        let grey_dim = self.grey(s, self.target, self.menu_shown().as_deref()).dim;
        if s.scalar && s.values.len() >= 2 {
            let offered = self.offered_values(s, self.target);
            let mut next = cur;
            let txt = if edited { format!("{EDIT_MARK} {cur_lbl}") } else { cur_lbl };
            let mut rt = RichText::new(txt).small();
            if edited {
                rt = rt.color(tone::edit(&v)).strong();
            } else if disabled || muted || grey_dim {
                rt = rt.weak();
            }
            ui.horizontal(|ui| {
                ui.set_min_height(row_h);
                ui.push_id((id_tag.0, id_tag.1, id_tag.2, &s.key), |ui| {
                    ui.add_enabled_ui(can_edit, |ui| {
                        let cb = egui::ComboBox::from_id_salt((id_tag.0, id_tag.1, id_tag.2, &s.key, self.target))
                            .selected_text(rt)
                            .show_ui(ui, |ui| {
                                full_width_combo_menu(ui, |ui| {
                                    for &(val, ref ol) in &offered {
                                        let opt_t = if self.show_raw { format!("{ol}  [{val}]") } else { ol.clone() };
                                        ui.selectable_value(&mut next, Some(val), opt_t);
                                    }
                                });
                            });
                        crate::window::widgets::record_detail_custom_combo(ui, in_detail, &cb.response);
                        if let Some(tip) = lock_tip {
                            cb.response.on_disabled_hover_text(tip).on_hover_text(tip);
                        }
                    });
                });
            });
            if next != cur {
                if let Some(val) = next {
                    actions.push(Action::Set(self.target, s.slot(), val));
                    if !in_detail {
                        *pick_item = Some((s.name.clone(), s.key.clone()));
                    }
                }
            }
            can_edit
        } else {
            let mut rt = RichText::new(cur_lbl).small();
            if disabled || muted || grey_dim {
                rt = rt.weak();
            }
            ui.horizontal(|ui| {
                ui.set_min_height(row_h);
                ui.label(rt);
            });
            false
        }
    }
}

// ---------------------------------------------------------------------------
// 6. Touch Pad > Operation Area (9-zone 4:3 LCD overlay picker)
// ---------------------------------------------------------------------------

fn decode_zone_mask_4x2(mask: u16) -> Option<(f32, f32, f32, f32)> {
    let (mut min_c, mut max_c, mut min_r, mut max_r) = (4u16, 0u16, 2u16, 0u16);
    let mut any = false;
    for r in 0..2u16 {
        for c in 0..4u16 {
            if (mask & (1u16 << (r * 4 + c))) != 0 {
                any = true;
                min_c = min_c.min(c);
                max_c = max_c.max(c);
                min_r = min_r.min(r);
                max_r = max_r.max(r);
            }
        }
    }
    any.then(|| (min_c as f32 / 4.0, (max_c + 1) as f32 / 4.0, min_r as f32 / 2.0, (max_r + 1) as f32 / 2.0))
}

pub(crate) fn touch_pad_area_ui(
    ui: &mut egui::Ui,
    s: &Setting,
    opts: &[(i64, String)],
    cur: Option<i64>,
    can_edit: bool,
    ui_spec: Option<&camset_editor::schema::CameraUi>,
) -> Option<i64> {
    let zones = ui_spec
        .and_then(|u| u.panels.iter().find(|p| p.kind == "touch_pad_zones" && p.keys.contains(&s.key)))
        .map(|p| p.zones.as_slice())
        .filter(|z| !z.is_empty())?;
    let rect_for = |val: i64| -> Option<(f32, f32, f32, f32)> {
        zones.iter().find(|z| z.value == val).and_then(|z| decode_zone_mask_4x2(z.mask))
    };
    if opts.is_empty() || !opts.iter().all(|(v, _)| rect_for(*v).is_some()) {
        return None;
    }
    let mut picked: Option<i64> = None;
    let cur_rect = cur.and_then(rect_for);
    let v = ui.visuals().clone();
    let frame_w = ui.available_width().clamp(160.0, 268.0);

    ui.add_space(6.0);
    egui::Frame::new()
        .fill(tone::boxed(&v))
        .stroke(v.widgets.noninteractive.bg_stroke)
        .corner_radius(2.0)
        .inner_margin(8.0)
        .show(ui, |ui| {
            ui.set_max_width(frame_w);
            ui.label(RichText::new("Active touch pad region on rear monitor").small().color(tone::weak(&v)));
            ui.add_space(4.0);
            let lcd_w = (frame_w - 16.0).clamp(120.0, 168.0);
            let lcd_h = (lcd_w * 0.75).round();
            let (rect, _) = ui.allocate_exact_size(egui::vec2(lcd_w, lcd_h), egui::Sense::hover());
            if ui.is_rect_visible(rect) {
                let p = ui.painter_at(rect);
                p.rect(rect, 3.0, v.extreme_bg_color, egui::Stroke::new(1.5_f32, tone::weak(&v)), egui::StrokeKind::Inside);
                let guide = egui::Stroke::new(1.0_f32, tone::weak(&v).gamma_multiply(0.35));
                for frac in [0.25_f32, 0.5, 0.75] {
                    let gx = rect.left() + rect.width() * frac;
                    p.line_segment([egui::pos2(gx, rect.top()), egui::pos2(gx, rect.bottom())], guide);
                }
                let cy = rect.center().y;
                p.line_segment([egui::pos2(rect.left(), cy), egui::pos2(rect.right(), cy)], guide);

                if let Some((x0, x1, y0, y1)) = cur_rect {
                    let zone = egui::Rect::from_min_max(
                        egui::pos2(rect.left() + rect.width() * x0 + 1.5, rect.top() + rect.height() * y0 + 1.5),
                        egui::pos2(rect.left() + rect.width() * x1 - 1.5, rect.top() + rect.height() * y1 - 1.5),
                    );
                    p.rect(
                        zone,
                        2.0,
                        v.selection.bg_fill.gamma_multiply(0.55),
                        egui::Stroke::new(1.5_f32, v.selection.stroke.color),
                        egui::StrokeKind::Inside,
                    );
                }
            }
            ui.add_space(4.0);
            let mut groups: Vec<(Option<&str>, Vec<&camset_editor::schema::UiZoneSpec>)> = Vec::new();
            for z in zones {
                let g = z.group.as_deref();
                if let Some((_, list)) = groups.iter_mut().find(|(eg, _)| *eg == g) {
                    list.push(z);
                } else {
                    groups.push((g, vec![z]));
                }
            }
            for (grp, list) in groups {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    if let Some(gl) = grp.filter(|g| *g != "whole" && !g.is_empty()) {
                        let mut ch = gl.chars();
                        let cap = match ch.next() {
                            Some(first) => format!("{}{}:", first.to_ascii_uppercase(), ch.as_str()),
                            None => String::new(),
                        };
                        ui.label(RichText::new(cap).small().color(tone::weak(&v)));
                    }
                    for z in list {
                        if let Some(&(val, ref full_lbl)) = opts.iter().find(|(ov, _)| *ov == z.value) {
                            let short = z.short_label.as_deref().filter(|t| !t.is_empty()).unwrap_or(full_lbl.as_str());
                            let on = Some(val) == cur;
                            if ui.add_enabled(can_edit, egui::Button::new(RichText::new(short).small()).selected(on)).on_hover_text(full_lbl).clicked() && !on {
                                picked = Some(val);
                            }
                        }
                    }
                });
            }
        });
    picked
}

// ---------------------------------------------------------------------------
// 7. 2-Axis Exposure Bracketing (EV Step × Shots) Matrix
// ---------------------------------------------------------------------------

#[cfg(test)]
pub(crate) fn parse_bracket_label(label: &str) -> Option<(String, String)> {
    let trimmed = label.trim();
    let body = trimmed.rsplit_once(": ").map_or(trimmed, |(_, r)| r).trim();
    let cleaned = if body.ends_with(')') {
        body.rfind(" (").map_or(body, |idx| body[..idx].trim())
    } else {
        body
    };
    let up = cleaned.to_ascii_uppercase();
    let ev_idx = up.find("EV")?;
    let ev_raw = cleaned[..ev_idx].trim();
    if ev_raw.is_empty() || !ev_raw.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return None;
    }
    let ev_step = format!("{ev_raw} EV");
    let rest = cleaned[ev_idx + 2..].trim();
    if rest.is_empty() {
        return None;
    }
    let count_digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if count_digits.is_empty() {
        return None;
    }
    let after_cnt = rest[count_digits.len()..].trim().to_ascii_lowercase();
    let col = if count_digits == "2" {
        if after_cnt.ends_with('+') || after_cnt.contains("plus") {
            "2+".to_string()
        } else if after_cnt.ends_with('-') || after_cnt.ends_with('−') || after_cnt.contains("minus") {
            "2−".to_string()
        } else {
            return None;
        }
    } else {
        count_digits
    };
    Some((ev_step, col))
}

pub(crate) fn bracket_2d_matrix_ui(
    ui: &mut egui::Ui,
    id_salt: &str,
    grid: Option<&camset_editor::schema::BracketGridSpec>,
    opts: &[(i64, String)],
    cur: Option<i64>,
    can_edit: bool,
) -> Option<i64> {
    let grid = grid?;
    if grid.rows.len() < 2 || grid.cols.len() < 2 || grid.cells.is_empty() {
        return None;
    }
    let label_by_val: std::collections::HashMap<i64, &str> = opts.iter().map(|(v, l)| (*v, l.as_str())).collect();
    let mut cells: std::collections::HashMap<(&str, &str), (i64, String)> = Default::default();
    for cell in &grid.cells {
        let lbl = label_by_val.get(&cell.value).copied().unwrap_or("").to_string();
        cells.insert((cell.row.as_str(), cell.col.as_str()), (cell.value, lbl));
    }
    let ev_steps = &grid.rows;
    let ordered_cols = &grid.cols;

    let mut chosen: Option<i64> = None;
    let v = ui.visuals().clone();
    let frame_w = ui.available_width().clamp(160.0, 290.0);

    ui.add_space(6.0);
    egui::Frame::new()
        .fill(tone::boxed(&v))
        .stroke(v.widgets.noninteractive.bg_stroke)
        .corner_radius(2.0)
        .inner_margin(6.0)
        .show(ui, |ui| {
            ui.set_max_width(frame_w);
            ui.label(RichText::new("EV step × frames grid").small().color(tone::weak(&v)));
            ui.add_space(3.0);
            egui::Grid::new(("brk_grid", id_salt))
                .striped(true)
                .spacing([4.0, 3.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Step").small().strong().color(tone::weak(&v)));
                    for col in ordered_cols {
                        ui.label(RichText::new(col).small().strong());
                    }
                    ui.end_row();
                    for ev in ev_steps {
                        ui.label(RichText::new(ev).small().strong());
                        for col in ordered_cols {
                            if let Some((val, full_lbl)) = cells.get(&(ev.as_str(), col.as_str())) {
                                let on = Some(*val) == cur;
                                let r = ui.add_enabled(
                                    can_edit,
                                    egui::Button::new(RichText::new(if on { "✔" } else { "·" }).small()).selected(on),
                                ).on_hover_text(full_lbl);
                                if r.clicked() && !on {
                                    chosen = Some(*val);
                                }
                            } else {
                                ui.label(RichText::new("").small());
                            }
                        }
                        ui.end_row();
                    }
                });
        });
    chosen
}

// ---------------------------------------------------------------------------
// 8. 2D AF Frame & Custom Box Canvas
// ---------------------------------------------------------------------------

pub(crate) struct AfFramePair {
    pub(crate) focus_is_x: bool,
    pub(crate) x_key: String,
    pub(crate) y_key: String,
    pub(crate) x_slot: Slot,
    pub(crate) y_slot: Slot,
    pub(crate) x: i64,
    pub(crate) y: i64,
    pub(crate) x_lo: i64,
    pub(crate) x_hi: i64,
    pub(crate) y_lo: i64,
    pub(crate) y_hi: i64,
    pub(crate) canvas_w: i64,
    pub(crate) canvas_h: i64,
    pub(crate) x_editable: bool,
    pub(crate) y_editable: bool,
    pub(crate) box_w: Option<i64>,
    pub(crate) box_h: Option<i64>,
}

impl App {
    pub(crate) fn resolve_af_frame_pair(&self, doc: &Doc, section: usize, s: &Setting) -> Option<AfFramePair> {
        if !kept_in(s, section) {
            return None;
        }
        let (focus_is_x, partner, cp_w_key, cp_h_key) = if let Some(ref fr) = s.frame {
            let p_idx = self.index_of_key(&fr.with)?;
            let cp = s.coord_pair.as_ref();
            (fr.axis == "x", &self.schema.settings[p_idx], cp.and_then(|c| c.width_key.as_deref()), cp.and_then(|c| c.height_key.as_deref()))
        } else {
            let cp = s.coord_pair.as_ref()?;
            let p_idx = self.index_of_key(&cp.with)?;
            (cp.axis == "x", &self.schema.settings[p_idx], cp.width_key.as_deref(), cp.height_key.as_deref())
        };

        let (x_s, y_s) = if focus_is_x { (s, partner) } else { (partner, s) };
        let (canvas_w, canvas_h) = x_s.coord_pair.as_ref().and_then(|c| c.canvas)
            .or_else(|| y_s.coord_pair.as_ref().and_then(|c| c.canvas))
            .or_else(|| x_s.range.zip(y_s.range).map(|((_, xh), (_, yh))| (xh + 1, yh + 1)))?;
        if canvas_w < 2 || canvas_h < 2 {
            return None;
        }
        let max_x = canvas_w - 1;
        let max_y = canvas_h - 1;
        let x_val = doc.value(section, x_s.slot())?;
        let y_val = doc.value(section, y_s.slot())?;
        if x_s.frame.is_none() && x_s.coord_pair.is_none() && (!(0..=max_x).contains(&x_val) || !(0..=max_y).contains(&y_val)) {
            return None;
        }

        let (x_lo, x_hi) = match self.edit_range_in(section, x_s) {
            Some((lo, hi)) if x_s.range.is_none() && x_s.frame.is_none() => (lo.max(0), hi.min(max_x)),
            Some(b) => b,
            None => (0, max_x),
        };
        let (y_lo, y_hi) = match self.edit_range_in(section, y_s) {
            Some((lo, hi)) if y_s.range.is_none() && y_s.frame.is_none() => (lo.max(0), hi.min(max_y)),
            Some(b) => b,
            None => (0, max_y),
        };
        let x_editable = self.edit_range_in(section, x_s).is_some()
            && self.shape_ok_in(x_s, section)
            && self.locked_why(x_s, section).is_none();
        let y_editable = self.edit_range_in(section, y_s).is_some()
            && self.shape_ok_in(y_s, section)
            && self.locked_why(y_s, section).is_none();

        let size_from_frame = |axis_s: &Setting| -> Option<i64> {
            let fr = axis_s.frame.as_ref()?;
            let size_k = fr.limits.iter().find_map(|l| l.size.as_deref())?;
            let si = self.index_of_key(size_k)?;
            doc.value(section, self.schema.settings[si].slot())
        };
        let (mut box_w, mut box_h) = (size_from_frame(x_s), size_from_frame(y_s));
        if box_w.is_none() {
            box_w = cp_w_key
                .or_else(|| x_s.coord_pair.as_ref().and_then(|c| c.width_key.as_deref()))
                .and_then(|k| self.index_of_key(k))
                .and_then(|si| doc.value(section, self.schema.settings[si].slot()))
                .filter(|&v| (1..=canvas_w).contains(&v));
        }
        if box_h.is_none() {
            box_h = cp_h_key
                .or_else(|| x_s.coord_pair.as_ref().and_then(|c| c.height_key.as_deref()))
                .and_then(|k| self.index_of_key(k))
                .and_then(|si| doc.value(section, self.schema.settings[si].slot()))
                .filter(|&v| (1..=canvas_h).contains(&v));
        }

        Some(AfFramePair {
            focus_is_x,
            x_key: x_s.key.clone(),
            y_key: y_s.key.clone(),
            x_slot: x_s.slot(),
            y_slot: y_s.slot(),
            x: x_val,
            y: y_val,
            x_lo,
            x_hi,
            y_lo,
            y_hi,
            canvas_w,
            canvas_h,
            x_editable,
            y_editable,
            box_w,
            box_h,
        })
    }
}

pub(crate) fn af_frame_canvas_ui(
    ui: &mut egui::Ui,
    pair: &AfFramePair,
    editable: bool,
    target: usize,
    actions: &mut Vec<Action>,
) {
    let v = ui.visuals().clone();
    let frame_w = ui.available_width().clamp(160.0, 268.0);
    let can_drag = editable && pair.x_editable && pair.y_editable;
    let cw = pair.canvas_w as f32;
    let ch = pair.canvas_h as f32;
    let max_x = (pair.canvas_w - 1).max(1);
    let max_y = (pair.canvas_h - 1).max(1);

    ui.add_space(6.0);
    egui::Frame::new()
        .fill(tone::boxed(&v))
        .stroke(v.widgets.noninteractive.bg_stroke)
        .corner_radius(2.0)
        .inner_margin(8.0)
        .show(ui, |ui| {
            ui.set_max_width(frame_w);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(RichText::new(format!("{}×{} Viewfinder Frame", pair.canvas_w, pair.canvas_h)).small().strong());
                ui.label(RichText::new(format!("(X: {}, Y: {})", pair.x, pair.y)).monospace().small().color(v.selection.stroke.color));
            });
            ui.add_space(4.0);
            let canvas_w = (frame_w - 16.0).clamp(132.0, 224.0);
            let canvas_h = (canvas_w * (ch / cw)).round();
            let sense = if can_drag { egui::Sense::click_and_drag() } else { egui::Sense::hover() };
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(canvas_w, canvas_h), sense);
            if ui.is_rect_visible(rect) {
                let p = ui.painter_at(rect);
                p.rect(rect, 3.0, egui::Color32::from_rgb(0x14, 0x16, 0x1B), egui::Stroke::new(1.5_f32, tone::weak(&v)), egui::StrokeKind::Inside);
                let guide = egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 36));
                for frac in [1.0 / 3.0, 2.0 / 3.0] {
                    let gx = rect.left() + rect.width() * frac;
                    let gy = rect.top() + rect.height() * frac;
                    p.line_segment([egui::pos2(gx, rect.top()), egui::pos2(gx, rect.bottom())], guide);
                    p.line_segment([egui::pos2(rect.left(), gy), egui::pos2(rect.right(), gy)], guide);
                }
                let to_px = |gx: f32, gy: f32| -> egui::Pos2 {
                    egui::pos2(
                        rect.left() + (gx / max_x as f32).clamp(0.0, 1.0) * rect.width(),
                        rect.top() + (gy / max_y as f32).clamp(0.0, 1.0) * rect.height(),
                    )
                };
                if pair.x_lo > 0 || pair.x_hi < max_x || pair.y_lo > 0 || pair.y_hi < max_y {
                    let lim_rect = egui::Rect::from_min_max(
                        to_px(pair.x_lo as f32, pair.y_lo as f32),
                        to_px(pair.x_hi as f32, pair.y_hi as f32),
                    );
                    draw_dashed_rect(&p, lim_rect, egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(0xAA, 0xCC, 0xFF, 110)));
                }
                let center_px = to_px(pair.x as f32, pair.y as f32);
                if let (Some(bw), Some(bh)) = (pair.box_w, pair.box_h) {
                    let pw = ((bw as f32) / cw) * rect.width();
                    let ph = ((bh as f32) / ch) * rect.height();
                    let box_r = egui::Rect::from_center_size(center_px, egui::vec2(pw.max(8.0), ph.max(8.0)));
                    p.rect(
                        box_r,
                        1.0,
                        v.selection.bg_fill.gamma_multiply(0.32),
                        egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(0x68, 0xE3, 0x9C)),
                        egui::StrokeKind::Inside,
                    );
                } else {
                    let reticle = egui::Rect::from_center_size(center_px, egui::vec2(12.0, 12.0));
                    p.rect_stroke(reticle, 1.5, egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(0x68, 0xE3, 0x9C)), egui::StrokeKind::Inside);
                }
                p.circle_filled(center_px, 2.5, egui::Color32::from_rgb(0xFF, 0xD2, 0x5A));
            }

            if can_drag && (resp.clicked() || resp.dragged()) {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let nx = (((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0) * max_x as f32).round() as i64;
                    let ny = (((pos.y - rect.top()) / rect.height()).clamp(0.0, 1.0) * max_y as f32).round() as i64;
                    let cx = nx.clamp(pair.x_lo, pair.x_hi);
                    let cy = ny.clamp(pair.y_lo, pair.y_hi);
                    if cx != pair.x {
                        actions.push(Action::Set(target, pair.x_slot, cx));
                    }
                    if cy != pair.y {
                        actions.push(Action::Set(target, pair.y_slot, cy));
                    }
                }
            }

            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let tx = (pair.canvas_w / 2).clamp(pair.x_lo, pair.x_hi);
                let ty = (pair.canvas_h / 2).clamp(pair.y_lo, pair.y_hi);
                if ui.add_enabled(can_drag && (pair.x != tx || pair.y != ty), egui::Button::new(format!("Center ({tx}, {ty})")).small()).clicked() {
                    if pair.x != tx {
                        actions.push(Action::Set(target, pair.x_slot, tx));
                    }
                    if pair.y != ty {
                        actions.push(Action::Set(target, pair.y_slot, ty));
                    }
                }
                if let (Some(bw), Some(bh)) = (pair.box_w, pair.box_h) {
                    ui.label(RichText::new(format!("Box: {bw}×{bh} px")).small().color(tone::weak(&v)));
                }
            });
            if !can_drag {
                ui.label(RichText::new("View-only AF position (limits locked on this mode/draft)").small().color(tone::weak(&v)));
            }
        });
}

// ---------------------------------------------------------------------------
// 9. Declarative Submenu Right-Pane Panel (`"kind": "submenu"`)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub(crate) struct SubmenuRow {
    pub(crate) row_idx: usize,
    pub(crate) label: String,
    pub(crate) depth: usize,
    pub(crate) subs: Vec<(usize, String)>,
}

#[derive(Clone, Debug)]
pub(crate) enum SubmenuItem {
    Section { label: String, depth: usize },
    Row(SubmenuRow),
    NoRecord { label: String, depth: usize, at: i64 },
    Nested { start_li: usize, label: String, depth: usize },
}

pub(crate) struct SubmenuBlock {
    pub(crate) master_idx: Option<usize>,
    pub(crate) master_toggle: Option<(i64, i64)>,
    pub(crate) sub_kind: Option<String>,
    pub(crate) lead_toggle: Option<(usize, i64, i64)>,
    pub(crate) min_max: Option<(usize, usize)>,
    pub(crate) items: Vec<SubmenuItem>,
    pub(crate) all_row_indices: Vec<usize>,
    pub(crate) expert_rows: Vec<usize>,
}

pub(crate) fn submenu_block(
    lines: &[Line],
    rows: &[Vec<Setting>],
    def_names: &[String],
    start_li: usize,
    ui_spec: Option<&camset_editor::schema::CameraUi>,
) -> Option<(usize, SubmenuBlock)> {
    let ui = ui_spec?;
    let (top_label, end_li, master_idx) = match lines.get(start_li)? {
        Line::Heading { label, depth: 0, .. } => {
            (label.as_str(), heading_span(lines, start_li)?, None)
        }
        Line::Row { index, depth: 0 } => {
            let _ = menu_rows::own_row_fold_id(lines, rows, start_li)?;
            let s0 = rows.get(*index)?.first()?;
            if s0.row.len() != 1 {
                return None;
            }
            let mut end = start_li + 1;
            while end < lines.len() {
                match &lines[end] {
                    Line::More | Line::Mode(_) => break,
                    l if l.depth() == 0 => break,
                    _ => end += 1,
                }
            }
            if end <= start_li + 1 {
                return None;
            }
            (s0.row[0].as_str(), end, Some(*index))
        }
        _ => return None,
    };

    let panel = ui.panels.iter().find(|p| {
        p.kind == "submenu" && p.heading.len() == 1 && p.heading[0] == top_label
    })?;

    let internal_keys: std::collections::HashSet<&str> =
        ui.screen_hidden_keys.iter().map(String::as_str).collect();
    let af_stored: std::collections::HashSet<&str> = ui
        .af_registration
        .as_ref()
        .map(|a| a.stored_data_keys.iter().map(String::as_str).collect())
        .unwrap_or_default();

    let mut row_idx_by_key: std::collections::HashMap<&str, usize> = Default::default();
    for (ri, r) in rows.iter().enumerate() {
        if let Some(s) = r.first() {
            row_idx_by_key.insert(s.key.as_str(), ri);
        }
    }

    let mut items: Vec<SubmenuItem> = Vec::new();
    let mut all_row_indices: Vec<usize> = Vec::new();
    let mut expert_rows: Vec<usize> = Vec::new();
    let mut has_visible_child = false;

    if let Some(mi) = master_idx {
        all_row_indices.push(mi);
    }

    let mut li = start_li + 1;
    while li < end_li {
        if lines[li].depth() >= 1 {
            if let Some(nested) = crate::pages::menu_view::detect_custom_entry(
                lines, rows, def_names, None, li, ui_spec,
            ) {
                let n_end = nested.block.end_li().max(li + 1);
                for sub_l in &lines[li..n_end.min(end_li)] {
                    if let Line::Row { index, .. } | Line::Screen { index, .. } = sub_l {
                        if !all_row_indices.contains(index) {
                            all_row_indices.push(*index);
                        }
                    }
                }
                for ri in 0..rows.len() {
                    if nested.block.contains_row(ri) && !all_row_indices.contains(&ri) {
                        all_row_indices.push(ri);
                    }
                }
                items.push(SubmenuItem::Nested {
                    start_li: li,
                    label: nested.label,
                    depth: nested.depth,
                });
                has_visible_child = true;
                li = n_end;
                continue;
            }
        }
        match &lines[li] {
            Line::Heading { label, depth, .. } => {
                items.push(SubmenuItem::Section {
                    label: label.clone(),
                    depth: *depth,
                });
            }
            Line::Row { index, depth } | Line::Screen { index, depth } => {
                let s = &rows[*index][0];
                if App::expert_only(s)
                    || internal_keys.contains(s.key.as_str())
                    || af_stored.contains(s.key.as_str())
                {
                    expert_rows.push(*index);
                } else {
                    let slot = panel.slots.iter().find(|sl| sl.key == s.key);
                    let lbl = slot
                        .map(|sl| sl.label.as_str())
                        .filter(|l| !l.is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| {
                            s.row
                                .last()
                                .cloned()
                                .unwrap_or_else(|| s.name.clone())
                        });
                    let mut subs: Vec<(usize, String)> = Vec::new();
                    for (sub_s, opt) in menu_rows::sub_choices(s, rows.iter().map(|r| &r[0])) {
                        if let Some(&sri) = row_idx_by_key.get(sub_s.key.as_str()) {
                            subs.push((sri, opt));
                            if !all_row_indices.contains(&sri) {
                                all_row_indices.push(sri);
                            }
                        }
                    }
                    if !all_row_indices.contains(index) {
                        all_row_indices.push(*index);
                    }
                    items.push(SubmenuItem::Row(SubmenuRow {
                        row_idx: *index,
                        label: lbl,
                        depth: *depth,
                        subs,
                    }));
                    has_visible_child = true;
                }
            }
            Line::NoRecord { label, depth, at } => {
                items.push(SubmenuItem::NoRecord {
                    label: label.clone(),
                    depth: *depth,
                    at: *at,
                });
                has_visible_child = true;
            }
            Line::More | Line::Mode(_) => break,
        }
        li += 1;
    }

    if !has_visible_child {
        return None;
    }

    let master_toggle = master_idx.and_then(|mi| {
        let ms = &rows[mi][0];
        let sl = panel.slots.iter().find(|sl| sl.key == ms.key)?;
        Some((sl.on_value?, sl.off_value?))
    });

    let mut lead_toggle = None;
    let mut min_idx = None;
    let mut max_idx = None;
    for sl in &panel.slots {
        let Some(&ri) = row_idx_by_key.get(sl.key.as_str()) else { continue };
        if !all_row_indices.contains(&ri) {
            continue;
        }
        match sl.role.as_deref() {
            Some("toggle") if lead_toggle.is_none() => {
                if let (Some(on_v), Some(off_v)) = (sl.on_value, sl.off_value) {
                    lead_toggle = Some((ri, on_v, off_v));
                }
            }
            Some("min") if min_idx.is_none() => min_idx = Some(ri),
            Some("max") if max_idx.is_none() => max_idx = Some(ri),
            _ => {}
        }
    }
    let min_max = min_idx.zip(max_idx);

    Some((
        end_li,
        SubmenuBlock {
            master_idx,
            master_toggle,
            sub_kind: panel.sub_kind.clone(),
            lead_toggle,
            min_max,
            items,
            all_row_indices,
            expert_rows,
        },
    ))
}

impl SubmenuBlock {
    pub(crate) fn collapsed_summary(
        &self,
        app: &App,
        active_rows: &[Vec<Setting>],
        lines: &[Line],
        def_names: &[String],
    ) -> (String, bool) {
        let val_of = |ri: usize| -> Option<i64> {
            let s = &active_rows[ri][0];
            app.doc.as_ref().and_then(|d| d.value(app.target, s.slot()))
        };
        let lbl_of = |ri: usize| -> String {
            let s = &active_rows[ri][0];
            if s.text.is_some() {
                return app
                    .doc
                    .as_ref()
                    .and_then(|d| d.edited.sections.get(app.target)?.get(s.id)?.text())
                    .filter(|t| !t.trim().is_empty())
                    .unwrap_or_else(|| "—".to_string());
            }
            App::describe(s, val_of(ri))
        };

        let child_row_indices: Vec<usize> = self
            .items
            .iter()
            .filter_map(|it| match it {
                SubmenuItem::Row(sr) => Some(sr.row_idx),
                _ => None,
            })
            .collect();

        if let Some(mi) = self.master_idx {
            let mlbl = lbl_of(mi);
            if let Some((on_v, off_v)) = self.master_toggle {
                let mv = val_of(mi);
                if mv == Some(off_v) {
                    return (mlbl, false);
                }
                let mut parts = vec![mlbl];
                for &cri in child_row_indices.iter().take(2) {
                    parts.push(lbl_of(cri));
                }
                return (parts.join(" · "), mv == Some(on_v));
            }
            return (mlbl, false);
        }

        if let Some((min_i, max_i)) = self.min_max {
            return (format!("{} – {}", lbl_of(min_i), lbl_of(max_i)), false);
        }

        if let Some((ti, on_v, off_v)) = self.lead_toggle {
            let tv = val_of(ti);
            let tlbl = lbl_of(ti);
            if tv == Some(off_v) {
                return (tlbl, false);
            }
            if let Some(&second) = child_row_indices.iter().find(|&&ri| ri != ti) {
                return (format!("{tlbl} · {}", lbl_of(second)), tv == Some(on_v));
            }
            return (tlbl, tv == Some(on_v));
        }

        if self.sub_kind.as_deref() == Some("fps_list") && child_row_indices.len() >= 2 {
            let vals: Vec<String> = child_row_indices.iter().map(|&ri| lbl_of(ri)).collect();
            if vals.iter().all(|v| v.to_ascii_lowercase().ends_with(" fps")) {
                let nums: Vec<&str> = vals
                    .iter()
                    .map(|v| v[..v.len().saturating_sub(4)].trim())
                    .collect();
                return (format!("{} fps", nums.join(" / ")), false);
            }
        }

        if child_row_indices.is_empty() {
            let ui_spec = app.schema.camera.ui.as_ref();
            let mut nested_parts: Vec<String> = Vec::new();
            for it in &self.items {
                if let SubmenuItem::Nested { start_li, label, .. } = it {
                    if let Some(entry) = crate::pages::menu_view::detect_custom_entry(
                        lines, active_rows, def_names, None, *start_li, ui_spec,
                    ) {
                        if let crate::pages::menu_view::CustomBlock::Disp(_, disp) = entry.block {
                            let on_cnt = disp.entries.iter().filter(|e| val_of(e.row_idx) == Some(e.on_val)).count();
                            nested_parts.push(format!("{label}: {on_cnt}/{}", disp.entries.len()));
                        } else {
                            nested_parts.push(label.clone());
                        }
                    }
                }
            }
            if !nested_parts.is_empty() {
                return (nested_parts.join(" · "), false);
            }
        }

        if child_row_indices.len() == 1 {
            return (lbl_of(child_row_indices[0]), false);
        }
        if child_row_indices.len() >= 2 {
            let vals: Vec<String> = child_row_indices.iter().map(|&ri| lbl_of(ri)).collect();
            if vals[0].chars().count() <= 16 && vals.iter().all(|v| v == &vals[0]) {
                return (format!("All {}", vals[0]), false);
            }
            if vals.len() == 2 {
                return (format!("{} · {}", vals[0], vals[1]), false);
            }
            return (format!("{} · {} …", vals[0], vals[1]), false);
        }

        ("Configure".to_string(), false)
    }
}

impl App {
    pub(crate) fn menu_submenu_ui(
        &mut self,
        ui: &mut egui::Ui,
        heading: HeadingSpec<'_>,
        block: &SubmenuBlock,
        lines: &[Line],
        ctx: &mut MenuPanelCtx<'_>,
    ) {
        let HeadingSpec { depth, path, at, label: top_label } = heading;
        let def_names: Vec<String> = if ctx.active_rows.iter().all(|r| r.is_empty()) {
            Vec::new()
        } else {
            ctx.active_rows.iter().map(|r| self.def_of(&r[0]).name.clone()).collect()
        };
        let (summary, active) = block.collapsed_summary(self, ctx.active_rows, lines, &def_names);
        if !self.menu_collapsible_heading_with_summary_ui(ui, heading, Some((&summary, active)), ctx) {
            return;
        }
        let in_detail = ctx.tab.starts_with("__detail");
        let fold_id = menu_rows::fold_id(path, at);
        let indent = if in_detail { 0.0 } else { INDENT * (depth + 1) as f32 };
        let v = ui.visuals().clone();
        let ui_spec_clone = self.schema.camera.ui.clone();

        let section_has_items = |from_idx: usize, sec_depth: usize| -> bool {
            for next in &block.items[(from_idx + 1)..] {
                match next {
                    SubmenuItem::Section { depth: d, .. } if *d <= sec_depth => return false,
                    SubmenuItem::Row(_) | SubmenuItem::NoRecord { .. } | SubmenuItem::Nested { .. } => return true,
                    SubmenuItem::Section { .. } => {}
                }
            }
            false
        };

        egui::Frame::new()
            .outer_margin(egui::Margin {
                left: indent.round().clamp(0.0, 127.0) as i8,
                right: 0,
                top: 2,
                bottom: 4,
            })
            .show(ui, |ui| {
                if let Some(mi) = block.master_idx {
                    egui::Grid::new(("submenu_master", ctx.tab, ctx.gname, &fold_id, self.target))
                        .num_columns(2)
                        .spacing([14.0, 4.0])
                        .show(ui, |ui| {
                            let s = &ctx.active_rows[mi][0];
                            let edited = ctx.active_rows[mi].iter().any(|l| self.changed(l));
                            let mut rt = RichText::new(if edited {
                                format!("{EDIT_MARK} {top_label}")
                            } else {
                                top_label.to_string()
                            })
                            .strong();
                            if edited {
                                rt = rt.color(tone::edit(&v));
                            }
                            let lr = ui
                                .selectable_label(ctx.current == Some(mi), rt)
                                .on_hover_text(&s.name);
                            if lr.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, lr.id) {
                                *ctx.pick_item = Some((s.name.clone(), s.key.clone()));
                                if !in_detail {
                                    self.focus = Focus::Items;
                                }
                            }
                            let enabled = self.draw_panel_choice_cell(ui, ("subm_m", mi, 0), mi, ctx.foreign, ctx);
                            if !enabled {
                                crate::window::widgets::record_detail_custom_widget(ui, in_detail, &lr);
                            }
                            ui.end_row();
                        });
                    ui.add_space(4.0);
                    ui.separator();
                    ui.add_space(2.0);
                }

                let base_depth = depth + 1;
                let mut idx = 0usize;
                while idx < block.items.len() {
                    match &block.items[idx] {
                        SubmenuItem::Section { label, depth: sdepth } => {
                            if section_has_items(idx, *sdepth) {
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.add_space(12.0 * sdepth.saturating_sub(base_depth) as f32);
                                    ui.label(RichText::new(label).small().strong().color(tone::weak(&v)));
                                });
                                ui.add_space(2.0);
                            }
                            idx += 1;
                        }
                        SubmenuItem::Nested { start_li, label, depth: ndepth } => {
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.add_space(12.0 * ndepth.saturating_sub(base_depth) as f32);
                                ui.label(RichText::new(label).small().strong().color(tone::weak(&v)));
                            });
                            if let Some(nested) = crate::pages::menu_view::detect_custom_entry(
                                lines,
                                ctx.active_rows,
                                &def_names,
                                None,
                                *start_li,
                                ui_spec_clone.as_ref(),
                            ) {
                                ui.push_id(("subm_nest", *start_li), |ui| {
                                    let _ = self.render_custom_entry_ui(ui, nested, lines, ctx);
                                });
                            }
                            idx += 1;
                        }
                        SubmenuItem::Row(_) | SubmenuItem::NoRecord { .. } => {
                            let run_start = idx;
                            while idx < block.items.len()
                                && matches!(block.items[idx], SubmenuItem::Row(_) | SubmenuItem::NoRecord { .. })
                            {
                                idx += 1;
                            }
                            let mut tpad_cards: Vec<usize> = Vec::new();
                            egui::Grid::new(("submenu_grid", ctx.tab, ctx.gname, &fold_id, self.target, run_start))
                                .striped(true)
                                .num_columns(2)
                                .spacing([14.0, 4.0])
                                .show(ui, |ui| {
                                    for (rel_off, item) in block.items[run_start..idx].iter().enumerate() {
                                        let item_pos = run_start + rel_off;
                                        match item {
                                            SubmenuItem::Row(sr) => {
                                                let ri = sr.row_idx;
                                                let row = &ctx.active_rows[ri];
                                                let s = &row[0];
                                                let edited = row.iter().any(|l| self.changed(l));
                                                let sel = ctx.current == Some(ri);
                                                let rel_pad = 12.0 * sr.depth.saturating_sub(base_depth) as f32;
                                                let mut rt = RichText::new(if edited {
                                                    format!("{EDIT_MARK} {}", sr.label)
                                                } else {
                                                    sr.label.clone()
                                                })
                                                .small();
                                                if edited {
                                                    rt = rt.color(tone::edit(&v)).strong();
                                                }
                                                let lr = ui
                                                    .push_id(("subm_lbl", item_pos), |ui| {
                                                        ui.horizontal(|ui| {
                                                            if rel_pad > 0.0 {
                                                                ui.add_space(rel_pad);
                                                            }
                                                            ui.selectable_label(sel, rt).on_hover_text(&s.name)
                                                        })
                                                        .inner
                                                    })
                                                    .inner;
                                                if lr.clicked()
                                                    || crate::window::widgets::take_detail_custom_activate(ui, in_detail, lr.id)
                                                {
                                                    *ctx.pick_item = Some((s.name.clone(), s.key.clone()));
                                                    if !in_detail {
                                                        self.focus = Focus::Items;
                                                    }
                                                }
                                                if sel && ctx.moved {
                                                    lr.scroll_to_me(None);
                                                }
                                                let enabled = self.draw_panel_choice_cell(
                                                    ui,
                                                    ("subm_c", ri, item_pos),
                                                    ri,
                                                    ctx.foreign,
                                                    ctx,
                                                );
                                                if !enabled {
                                                    crate::window::widgets::record_detail_custom_widget(ui, in_detail, &lr);
                                                }
                                                ui.end_row();

                                                if ui_spec_clone.as_ref().is_some_and(|u| {
                                                    u.panels.iter().any(|p| p.kind == "touch_pad_zones" && p.keys.contains(&s.key))
                                                }) {
                                                    tpad_cards.push(ri);
                                                }

                                                if !sr.subs.is_empty() {
                                                    let cur_opt_lbl = self
                                                        .doc
                                                        .as_ref()
                                                        .and_then(|d| d.value(self.target, s.slot()))
                                                        .and_then(|val| s.label_for(val))
                                                        .map(str::to_string);
                                                    for (sub_k, (sri, opt_name)) in sr.subs.iter().enumerate() {
                                                        let srow = &ctx.active_rows[*sri];
                                                        let ss = &srow[0];
                                                        let sub_ed = srow.iter().any(|l| self.changed(l));
                                                        let active_opt = cur_opt_lbl.as_deref() == Some(opt_name.as_str());
                                                        if !active_opt && !sub_ed && ctx.current != Some(*sri) {
                                                            continue;
                                                        }
                                                        let sub_lbl = self.setting_title(ss);
                                                        let mut srt = RichText::new(if sub_ed {
                                                            format!("↳ {EDIT_MARK} {sub_lbl}")
                                                        } else {
                                                            format!("↳ {sub_lbl}")
                                                        })
                                                        .small();
                                                        if sub_ed {
                                                            srt = srt.color(tone::edit(&v)).strong();
                                                        } else if !active_opt {
                                                            srt = srt.weak();
                                                        }
                                                        let sub_salt = item_pos * 64 + sub_k + 1;
                                                        let slr = ui
                                                            .push_id(("subm_slbl", sub_salt), |ui| {
                                                                ui.horizontal(|ui| {
                                                                    ui.add_space(rel_pad + 10.0);
                                                                    ui.selectable_label(ctx.current == Some(*sri), srt)
                                                                        .on_hover_text(&ss.name)
                                                                })
                                                                .inner
                                                            })
                                                            .inner;
                                                        if slr.clicked()
                                                            || crate::window::widgets::take_detail_custom_activate(
                                                                ui, in_detail, slr.id,
                                                            )
                                                        {
                                                            *ctx.pick_item = Some((ss.name.clone(), ss.key.clone()));
                                                            if !in_detail {
                                                                self.focus = Focus::Items;
                                                            }
                                                        }
                                                        let sub_en = self.draw_panel_choice_cell(
                                                            ui,
                                                            ("subm_sc", *sri, sub_salt),
                                                            *sri,
                                                            ctx.foreign,
                                                            ctx,
                                                        );
                                                        if !sub_en {
                                                            crate::window::widgets::record_detail_custom_widget(
                                                                ui, in_detail, &slr,
                                                            );
                                                        }
                                                        ui.end_row();
                                                    }
                                                }
                                            }
                                            SubmenuItem::NoRecord { label, depth: nd, at: na } => {
                                                let rel_pad = 12.0 * nd.saturating_sub(base_depth) as f32;
                                                let nr = ui.horizontal(|ui| {
                                                    if rel_pad > 0.0 {
                                                        ui.add_space(rel_pad);
                                                    }
                                                    ui.selectable_label(
                                                        false,
                                                        RichText::new(label).small().color(tone::weak(&v)),
                                                    )
                                                    .on_hover_text(menu_rows::NO_RECORD_HOVER)
                                                });
                                                crate::window::widgets::record_detail_custom_widget(ui, in_detail, &nr.inner);
                                                if nr.inner.clicked()
                                                    || crate::window::widgets::take_detail_custom_activate(
                                                        ui,
                                                        in_detail,
                                                        nr.inner.id,
                                                    )
                                                {
                                                    *ctx.pick_norec = Some((label.clone(), *nd, *na));
                                                }
                                                ui.label(
                                                    RichText::new(menu_rows::CAMERA_ONLY)
                                                        .small()
                                                        .color(tone::weak(&v)),
                                                );
                                                ui.end_row();
                                            }
                                            _ => {}
                                        }
                                    }
                                });
                            for tri in tpad_cards {
                                let ts = &ctx.active_rows[tri][0];
                                let opts = self.offered_values(ts, self.target);
                                let cur = self.doc.as_ref().and_then(|d| d.value(self.target, ts.slot()));
                                let can_edit = ctx.editable
                                    && !ctx.foreign
                                    && ts.scalar
                                    && self.shape_ok(ts)
                                    && self.locked_why(ts, self.target).is_none();
                                if let Some(picked) = touch_pad_area_ui(
                                    ui,
                                    ts,
                                    &opts,
                                    cur,
                                    can_edit,
                                    ui_spec_clone.as_ref(),
                                ) {
                                    ctx.actions.push(Action::Set(self.target, ts.slot(), picked));
                                }
                            }
                        }
                    }
                }

                if self.expert_hidden_settings() && !block.expert_rows.is_empty() {
                    ui.add_space(4.0);
                    for &ri in &block.expert_rows {
                        let s = &ctx.active_rows[ri][0];
                        let r = ui.selectable_label(
                            ctx.current == Some(ri),
                            RichText::new(&s.name).small().weak(),
                        );
                        crate::window::widgets::record_detail_custom_widget(ui, in_detail, &r);
                        if r.clicked() || crate::window::widgets::take_detail_custom_activate(ui, in_detail, r.id) {
                            *ctx.pick_item = Some((s.name.clone(), s.key.clone()));
                            if !in_detail {
                                self.focus = Focus::Items;
                            }
                        }
                    }
                }
            });
    }
}

//! Complete Photographer guide catalog for submenu headings, custom right-pane panels, and
//! camera-only (`Line::NoRecord`) rows, plus the shared non-focusable `Photographer guide (AI)` card widget.

use crate::*;

/// Structured Photographer guide entry rendered by both Desktop (`egui`) and Web JSON endpoints.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GuideEntry {
    pub(crate) affects: String,
    pub(crate) brief: String,
    pub(crate) detailed: String,
}

impl GuideEntry {
    fn new(affects: &str, brief: &str, detailed: &str) -> Self {
        Self {
            affects: affects.to_string(),
            brief: brief.to_string(),
            detailed: detailed.to_string(),
        }
    }

    pub(crate) fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "affects": self.affects,
            "brief": self.brief,
            "detailed": self.detailed,
        })
    }
}

/// Complete `GuideEntry` for any submenu heading or `CustomEntry` panel, reading `menu_guides.submenus`
/// from the loaded camera definition with a smart child-setting fallback so zero submenu headings
/// ever render without a Photographer guide box.
pub(crate) fn submenu_photographer_guide(
    menu_guides: &camset_editor::schema::MenuGuides,
    tab: &str,
    group: &str,
    label: &str,
    child_settings: &[&Setting],
) -> GuideEntry {
    if let Some(entry) = menu_guides.submenus.get(label) {
        return GuideEntry::new(&entry.affects, &entry.help, &entry.guide);
    }
    let affects = child_settings
        .iter()
        .find_map(|s| (!s.affects.trim().is_empty()).then(|| s.affects.trim().to_string()))
        .unwrap_or_else(|| {
            if !group.trim().is_empty() {
                group.trim().to_string()
            } else if !tab.trim().is_empty() {
                tab.trim().to_string()
            } else {
                "Camera menu".to_string()
            }
        });
    let mut names: Vec<String> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for s in child_settings {
        let nm = s.name.trim();
        if !nm.is_empty() && seen.insert(nm.to_ascii_lowercase()) {
            names.push(nm.to_string());
            if names.len() >= 5 {
                break;
            }
        }
    }
    let brief = if names.is_empty() {
        format!("Groups related {label} options under {tab} › {group}.")
    } else {
        format!("Groups {} settings including {}.", label, names.join(", "))
    };
    let mut tips: Vec<String> = Vec::new();
    for s in child_settings {
        let b = s.ai_brief().trim();
        if !b.is_empty() && !tips.iter().any(|t| t == b) {
            tips.push(format!("{}: {}", s.name.trim(), b));
            if tips.len() >= 2 {
                break;
            }
        }
    }
    let detailed = if tips.is_empty() {
        format!(
            "Expand {label} to inspect and edit the settings inside {tab} › {group}. Use Enter or Space to fold/expand in the middle pane, or arrow keys inside the right pane."
        )
    } else {
        tips.join(" ")
    };
    GuideEntry { affects, brief, detailed }
}

/// Complete `GuideEntry` for every camera-only (`Line::NoRecord`) menu row, read from `menu_guides.no_record`.
pub(crate) fn no_record_photographer_guide(
    menu_guides: &camset_editor::schema::MenuGuides,
    _tab: &str,
    group: &str,
    label: &str,
) -> GuideEntry {
    let n_lbl = menu_rows::norm(label);
    if let Some(entry) = menu_guides.no_record.get(&n_lbl) {
        return GuideEntry::new(&entry.affects, &entry.help, &entry.guide);
    }
    GuideEntry::new(
        if !group.trim().is_empty() { group.trim() } else { "Camera Body" },
        "Displayed in the camera's menu, but not stored as an editable record inside camera settings files.",
        "This row either opens a body-only status/pairing screen or executes an immediate action directly on the camera body.",
    )
}

impl App {
    /// Non-focusable top-right `▾ Guide: Brief | Detailed | Off` disclosure strip shared across
    /// normal settings, hybrid inspectors, submenu/custom panels, and camera-only rows.
    /// Keeps `SelectableLabel` / `Toggled` AccessKit metadata without trapping keyboard focus.
    pub(crate) fn detail_guide_tabs_bar_ui(&self, ui: &mut egui::Ui) -> Option<AiHelpMode> {
        let mut clicked_mode = None;
        let mode = self.prefs.clean_ai_help_mode();
        let last_id = egui::Id::new("camset_last_ai_help_mode");
        let last_expanded = if mode != AiHelpMode::Off {
            ui.ctx().data_mut(|d| d.insert_temp(last_id, mode));
            mode
        } else {
            ui.ctx().data(|d| d.get_temp::<AiHelpMode>(last_id)).unwrap_or(AiHelpMode::Brief)
        };
        let active_col = tone::focus(ui.visuals());
        let weak_col = tone::weak(ui.visuals());
        let strong_col = ui.visuals().strong_text_color();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            let fold_lbl = if mode == AiHelpMode::Off { "▸ Guide:" } else { "▾ Guide:" };
            let font = egui::TextStyle::Small.resolve(ui.style());
            let fg = ui.painter().layout_no_wrap(fold_lbl.to_string(), font.clone(), weak_col);
            let fpad = egui::vec2(3.0, 2.0);
            let (frect, fresp) = ui.allocate_exact_size(fg.size() + fpad * 2.0, egui::Sense::CLICK);
            fresp.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, ui.is_enabled(), mode != AiHelpMode::Off, "Guide")
            });
            if ui.is_rect_visible(frect) {
                if fresp.hovered() {
                    ui.painter().rect_filled(frect, 2.0, ui.visuals().widgets.hovered.weak_bg_fill);
                }
                let fpos = egui::pos2(frect.left() + fpad.x, frect.center().y - fg.size().y * 0.5);
                ui.painter().galley(fpos, fg, weak_col);
            }
            if fresp
                .on_hover_text("Collapse or expand Camset's AI-assisted Photographer guide")
                .clicked()
            {
                clicked_mode = Some(if mode == AiHelpMode::Off { last_expanded } else { AiHelpMode::Off });
            }
            for (m, tab_lbl, tip) in [
                (AiHelpMode::Brief, "Brief", "Show concise 1-sentence summary"),
                (AiHelpMode::Detailed, "Detailed", "Show summary plus full photographer tips"),
                (AiHelpMode::Off, "Off", "Hide AI photographer guide (keeps real camera help)"),
            ] {
                let is_on = mode == m;
                let text_col = if is_on { strong_col } else { weak_col };
                let galley = ui.painter().layout_no_wrap(tab_lbl.to_string(), font.clone(), text_col);
                let pad = egui::vec2(5.0, 2.0);
                let desired = galley.size() + pad * 2.0;
                let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::CLICK);
                resp.widget_info(|| {
                    egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, ui.is_enabled(), is_on, tab_lbl)
                });
                if ui.is_rect_visible(rect) {
                    if resp.hovered() {
                        ui.painter().rect_filled(rect, 2.0, ui.visuals().widgets.hovered.weak_bg_fill);
                    } else if is_on {
                        ui.painter().rect_filled(rect, 2.0, tone::muted_chosen(ui.visuals()));
                    }
                    let text_pos = egui::pos2(rect.left() + pad.x, rect.center().y - galley.size().y * 0.5);
                    ui.painter().galley(text_pos, galley, text_col);
                    if is_on {
                        ui.painter().hline(
                            rect.x_range(),
                            rect.bottom() - 1.0,
                            egui::Stroke::new(2.0_f32, active_col),
                        );
                    }
                }
                if resp.on_hover_text(tip).clicked() {
                    clicked_mode = Some(m);
                }
            }
        });
        clicked_mode
    }

    /// Top breadcrumb/title row with the non-focusable `▾ Guide: Brief | Detailed | Off` strip flush right.
    pub(crate) fn detail_header_top_row_ui(
        &self,
        ui: &mut egui::Ui,
        left_text: &str,
        left_color: egui::Color32,
        is_title: bool,
    ) -> Option<AiHelpMode> {
        let mut clicked_mode = None;
        let make_left = |ui: &mut egui::Ui, truncate: bool| {
            let rt = if is_title {
                RichText::new(left_text).strong().color(left_color)
            } else {
                RichText::new(left_text).small().color(left_color)
            };
            let lbl = if truncate { egui::Label::new(rt).truncate() } else { egui::Label::new(rt).wrap() };
            ui.add(lbl);
        };
        if ui.available_width() >= 300.0 {
            let row_w = ui.available_width();
            ui.horizontal(|ui| {
                ui.set_width(row_w);
                let left_max = (row_w - 178.0).max(60.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(left_max, ui.spacing().interact_size.y.max(18.0)),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_max_width(left_max);
                        make_left(ui, true);
                    },
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    clicked_mode = self.detail_guide_tabs_bar_ui(ui);
                });
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                make_left(ui, false);
                clicked_mode = self.detail_guide_tabs_bar_ui(ui);
            });
        }
        clicked_mode
    }

    /// Compact inline metadata badge for `Affects:` scope labels.
    pub(crate) fn affects_chip_ui(ui: &mut egui::Ui, affects: &str) {
        let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
        let weak_col = tone::weak(ui.visuals());
        egui::Frame::NONE
            .fill(ui.visuals().faint_bg_color)
            .stroke(stroke)
            .corner_radius(2.0)
            .inner_margin(egui::Margin::symmetric(5, 1))
            .show(ui, |ui| {
                ui.label(RichText::new(format!("Affects: {affects}")).small().color(weak_col));
            });
    }

    /// Deduplicated camera help + AI Photographer guide body:
    /// shows `cam_help` once when available (never repeating `brief`), or `brief` otherwise;
    /// appends `detailed` only in `AiHelpMode::Detailed`.
    pub(crate) fn photographer_guide_body_ui(
        &self,
        ui: &mut egui::Ui,
        cam_help: Option<&str>,
        brief: &str,
        detailed: &str,
        compact: bool,
        brief_hover: Option<&str>,
    ) {
        let mode = self.prefs.clean_ai_help_mode();
        let weak_col = tone::weak(ui.visuals());
        if let Some(ch) = cam_help {
            let lbl = if compact { RichText::new(ch).small() } else { RichText::new(ch) };
            ui.add(egui::Label::new(lbl).wrap())
                .on_hover_text(self.help_hover(true, &self.schema.help_src));
            if mode == AiHelpMode::Detailed && !detailed.is_empty() {
                ui.add_space(3.0);
                let tip_lbl = if compact { RichText::new(detailed).small().color(weak_col) } else { RichText::new(detailed).small() };
                ui.add(egui::Label::new(tip_lbl).wrap())
                    .on_hover_text("Extended photographer tip (Camset AI-assisted guide)");
            }
            return;
        }
        if mode == AiHelpMode::Off {
            return;
        }
        let lead = if !brief.is_empty() { brief } else { detailed };
        if !lead.is_empty() {
            let lbl = if compact { RichText::new(lead).small() } else { RichText::new(lead) };
            let r = ui.add(egui::Label::new(lbl).wrap());
            if let Some(h) = brief_hover {
                r.on_hover_text(h);
            }
        }
        if mode == AiHelpMode::Detailed && !detailed.is_empty() && !brief.is_empty() {
            ui.add_space(3.0);
            let tip_lbl = if compact { RichText::new(detailed).small().color(weak_col) } else { RichText::new(detailed).small() };
            ui.add(egui::Label::new(tip_lbl).wrap())
                .on_hover_text("Extended photographer tip (Camset AI-assisted guide)");
        }
    }
}

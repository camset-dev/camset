//! Small pieces of the window used everywhere: names for screen readers, a drawn area as a button, and the
//! camera tables' cells.

use crate::*;

/// A serial number or MAC address cell: the value, or a weak "not yet known" that says `why` on hover.
pub(crate) fn id_cell(ui: &mut egui::Ui, value: &str, why: &str) {
    if value.trim().is_empty() {
        ui.add(egui::Label::new(RichText::new("not yet known").small().color(tone::weak(ui.visuals()))).truncate()).on_hover_text(why);
    } else {
        ui.add(egui::Label::new(RichText::new(value).monospace().small()).truncate());
    }
}

/// How wide the name field of the camera tables is (`name_field`): room for about 22 characters, so the found-cameras
/// table, its longest Link cell included, fits the Connect and Settings windows at their default width
/// (`found_table_fits_its_windows`).
const NAME_FIELD_W: f32 = 160.0;

/// The person's own name for a camera, sized to its table column (or `NAME_FIELD_W` when unconstrained) and taking up
/// to 60 characters (a longer name scrolls inside it). Resizing the column resizes the box smoothly.
pub(crate) fn name_field(ui: &mut egui::Ui, salt: impl std::hash::Hash, name: &mut String, enabled: bool) -> egui::Response {
    let w = if ui.available_width().is_finite() { ui.available_width().clamp(60.0, 480.0) } else { NAME_FIELD_W };
    let field = egui::TextEdit::singleline(name).hint_text(RichText::new("e.g. Studio camera").color(tone::weak(ui.visuals()))).char_limit(60).desired_width(w).id_salt(salt);
    named(ui.add_sized([w, ui.spacing().interact_size.y], |ui: &mut egui::Ui| ui.add_enabled(enabled, field)), "Your name for this camera")
}

/// Name a control for screen readers (egui's accesskit) where egui gives it no name of its own: a text field, a
/// number field, a button that shows only a symbol. Its role and value stay as egui set them.
pub(crate) fn named(resp: egui::Response, name: &str) -> egui::Response {
    resp.ctx.accesskit_node_builder(resp.id, |node| node.set_label(name));
    resp
}

/// A drawn area that acts as a button (a welcome card, a Main page tile, a copy arrow, the minimap): a button named
/// `name` to screen readers.
pub(crate) fn as_button(resp: egui::Response, name: &str) -> egui::Response {
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, resp.enabled(), name));
    resp
}

/// Restore `WidgetType::Link` (`Role::Link`) on an `egui::Link` after `label_text_selection` overwrites its role.
pub(crate) fn as_link(resp: egui::Response, name: &str) -> egui::Response {
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Link, resp.enabled(), name));
    resp
}

/// Stepped spinner (~12.5 Hz) that avoids `egui::Spinner`'s unconditional 60–144 Hz `request_repaint()` loop
/// while waiting on slow camera or SDK subprocess transfers.
pub(crate) fn busy_spinner(ui: &mut egui::Ui) -> egui::Response {
    let size = ui.spacing().interact_size.y;
    busy_spinner_sized(ui, size, None)
}

/// Restore full popup width and justified row hit-boxes inside `egui::ComboBox::show_ui`
/// (egui 0.31's internal `ScrollArea::vertical()` shrinks horizontally to text width otherwise,
/// breaking mouse-wheel scrolling and clicks on the right side of the dropdown popup).
pub(crate) fn full_width_combo_menu<R>(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let w = ui.available_width();
    ui.set_min_width(w);
    ui.with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), add_contents).inner
}

/// Row height for an `egui_extras::TableBuilder` row holding framed interactive controls
/// (`ComboBox`, `Button`, `DragValue`, `TextEdit`), leaving room for hover expansion and strokes
/// so `.clip(true)` cells and outside edit rings never clip or overlap adjacent rows.
pub(crate) fn table_control_row_height(ui: &egui::Ui) -> f32 {
    let button_lh = ui.fonts(|f| f.row_height(&egui::TextStyle::Button.resolve(ui.style())));
    let stroke_pad = (ui.visuals().widgets.hovered.expansion + ui.visuals().widgets.hovered.bg_stroke.width).max(2.0);
    let btn_h = (button_lh.max(ui.spacing().icon_width) + 2.0 * ui.spacing().button_padding.y + 2.0 * stroke_pad).ceil();
    ui.spacing().interact_size.y.max(btn_h)
}

/// Sized variant of [`busy_spinner`] with optional tint override for compact status pills.
pub(crate) fn busy_spinner_sized(ui: &mut egui::Ui, size: f32, color: Option<egui::Color32>) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::new(egui::WidgetType::ProgressIndicator));
    if ui.is_rect_visible(rect) {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(80));
        let tint = color.unwrap_or_else(|| ui.visuals().strong_text_color());
        let step = (ui.input(|i| i.time) * 12.5).floor();
        let base_angle = (step / 12.5) * std::f64::consts::TAU;
        let radius = (rect.width().min(rect.height()) * 0.5) - 2.0;
        if radius > 0.5 {
            let center = rect.center();
            const N: usize = 16;
            const SPAN: f64 = std::f64::consts::TAU * 0.72;
            let pts: Vec<egui::Pos2> = (0..=N)
                .map(|idx| {
                    let t = idx as f64 / N as f64;
                    let a = base_angle + t * SPAN;
                    let (sin, cos) = a.sin_cos();
                    center + egui::vec2(cos as f32, sin as f32) * radius
                })
                .collect();
            let stroke_w = (radius * 0.28).clamp(1.5, 3.0);
            ui.painter().add(egui::Shape::line(pts, egui::Stroke::new(stroke_w, tint)));
        }
    }
    response
}

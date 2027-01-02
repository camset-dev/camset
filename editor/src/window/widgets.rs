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
pub(crate) fn name_field(ui: &mut egui::Ui, salt: impl std::hash::Hash + std::fmt::Debug, name: &mut String, enabled: bool) -> egui::Response {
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
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, resp.enabled(), name));
    resp
}

/// Restore `WidgetType::Link` (`Role::Link`) on an `egui::Link` after `label_text_selection` overwrites its role.
pub(crate) fn as_link(resp: egui::Response, name: &str) -> egui::Response {
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, resp.enabled(), name));
    resp
}

/// Stepped spinner (~12.5 Hz) that avoids `egui::Spinner`'s unconditional 60–144 Hz `request_repaint()` loop
/// while waiting on slow camera or SDK subprocess transfers.
pub(crate) fn busy_spinner(ui: &mut egui::Ui) -> egui::Response {
    let size = ui.spacing().interact_size.y;
    busy_spinner_sized(ui, size, None)
}

/// Always-on toolbar toggle (`Edit | Compare`, `Stills | Movie | S&Q`, `Editing: ...`, `All | Diffs | Same`):
/// renders a calm neutral pill with a crisp 2 px bottom accent underline when active (preserving AccessKit
/// `WidgetType::SelectableLabel` / `Toggled` state) so only the actually focused pane/popup glows bright accent.
pub(crate) fn toolbar_toggle_button(
    ui: &mut egui::Ui,
    active: bool,
    text: impl Into<egui::WidgetText>,
    min_size: Option<egui::Vec2>,
) -> egui::Response {
    let text = text.into();
    let label = text.text().to_string();
    let mut btn = egui::Button::new(text);
    if let Some(ms) = min_size {
        btn = btn.min_size(ms);
    }
    let prev_inactive = ui.visuals().widgets.inactive;
    if active {
        let v = ui.visuals();
        btn = btn
            .fill(tone::muted_chosen(v))
            .stroke(v.widgets.noninteractive.bg_stroke);
    } else {
        let iv = &mut ui.visuals_mut().widgets.inactive;
        iv.bg_fill = egui::Color32::TRANSPARENT;
        iv.weak_bg_fill = egui::Color32::TRANSPARENT;
        iv.bg_stroke = egui::Stroke::NONE;
    }
    let resp = ui.add(btn);
    if !active {
        ui.visuals_mut().widgets.inactive = prev_inactive;
    }
    if active && ui.is_rect_visible(resp.rect) {
        let stroke = egui::Stroke::new(2.0_f32, tone::focus(ui.visuals()));
        let line_y = resp.rect.bottom() - 1.0;
        let x0 = resp.rect.left() + 2.0;
        let x1 = resp.rect.right() - 2.0;
        if x1 > x0 {
            ui.painter().hline(x0..=x1, line_y, stroke);
        }
    }
    let roving_top = ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::unique("camset_top_bar_roving_active")).unwrap_or(false));
    if !roving_top && resp.has_focus() {
        paint_focus_ring(ui, &resp);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, resp.enabled(), active, label.clone()));
    resp
}

/// Frame-level tracking of open `egui::menu::menu_button`, `focused_submenu_button`, `context_menu`, and `ComboBox` popups.
/// Because `egui::menu::BarState` is hidden from `Memory::any_popup_open()`, we record open menus
/// during panel rendering and rotate them into `prev` at the start of the next frame so `shortcuts()`,
/// `bar_nav()`, `fold_keys()`, and `keyboard_nav()` never steal keys from an open menu/dropdown.
#[derive(Clone, Default)]
struct OpenMenusState {
    prev: Vec<(egui::Id, Option<egui::Id>)>,
    curr: Vec<(egui::Id, Option<egui::Id>)>,
    triggers: Vec<egui::Id>,
    prev_triggers: Vec<egui::Id>,
    combo_triggers: Vec<(egui::Id, egui::Id)>,
    prev_combo_triggers: Vec<(egui::Id, egui::Id)>,
    pending_open_trigger: Option<egui::Id>,
    pending_focus_restore: Option<egui::Id>,
    restored_menu_trigger: Option<egui::Id>,
    prev_submenus: Vec<(egui::Id, egui::Id)>,
    curr_submenus: Vec<(egui::Id, egui::Id)>,
    active_submenu_by_parent: Vec<(egui::Id, egui::Id)>,
    submenu_esc_pending: Option<egui::Id>,
    submenu_esc_consumed_this_frame: bool,
    last_pointer_pos: Option<egui::Pos2>,
    pointer_moved_this_frame: bool,
}

#[derive(Clone, Default)]
struct FocusRestoreEntry {
    prev_focus: Option<egui::Id>,
    initialized: bool,
}

fn open_menus_id() -> egui::Id {
    egui::Id::unique("camset_open_menus_state")
}

/// Take any menu/dropdown trigger `Id` that just regained focus via `Escape` this frame.
pub(crate) fn take_restored_menu_trigger(ctx: &egui::Context) -> Option<egui::Id> {
    ctx.data_mut(|d| {
        let mut st = d.get_temp::<OpenMenusState>(open_menus_id())?;
        let out = st.restored_menu_trigger.take();
        d.insert_temp(open_menus_id(), st);
        out
    })
}

fn ensure_popup_focus_guard(ctx: &egui::Context) {
    let key = egui::Id::unique("camset_popup_begin_guard_installed");
    let installed = ctx.data(|d| d.get_temp::<bool>(key).unwrap_or(false));
    if !installed {
        ctx.data_mut(|d| d.insert_temp(key, true));
        ctx.on_begin_pass(
            "camset_popup_focus_guard",
            std::sync::Arc::new(|ctx| {
                let pending = ctx.data_mut(|d| {
                    let v = d.get_temp::<egui::Id>(egui::Id::unique("camset_popup_guard_focus"));
                    d.remove::<egui::Id>(egui::Id::unique("camset_popup_guard_focus"));
                    v
                });
                if let Some(target_id) = pending {
                    ctx.memory_mut(|m| {
                        m.request_focus(target_id);
                    });
                }
            }),
        );
    }
}

/// True when a genuine pointer move (`> 0.5 pt`) occurred this frame.
pub(crate) fn pointer_moved_this_frame(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<OpenMenusState>(open_menus_id()).is_some_and(|st| st.pointer_moved_this_frame))
}

fn set_active_submenu(ctx: &egui::Context, parent_id: egui::Id, sub_id: egui::Id) {
    ctx.data_mut(|d| {
        let mut st = d.get_temp::<OpenMenusState>(open_menus_id()).unwrap_or_default();
        if let Some(slot) = st.active_submenu_by_parent.iter_mut().find(|(p, _)| *p == parent_id) {
            slot.1 = sub_id;
        } else {
            st.active_submenu_by_parent.push((parent_id, sub_id));
        }
        d.insert_temp(open_menus_id(), st);
    });
}

fn active_submenu_for_parent(ctx: &egui::Context, parent_id: egui::Id) -> Option<egui::Id> {
    ctx.data(|d| {
        d.get_temp::<OpenMenusState>(open_menus_id())
            .and_then(|st| st.active_submenu_by_parent.iter().find(|(p, _)| *p == parent_id).map(|(_, s)| *s))
    })
}

fn clear_active_submenu(ctx: &egui::Context, parent_id: egui::Id, sub_id: egui::Id) {
    ctx.data_mut(|d| {
        let mut st = d.get_temp::<OpenMenusState>(open_menus_id()).unwrap_or_default();
        st.active_submenu_by_parent.retain(|(p, s)| !(*p == parent_id && *s == sub_id));
        d.insert_temp(open_menus_id(), st);
    });
}

/// Register a top-bar or inline menu trigger `Id` so `ArrowDown` in `top_bar_keyboard_nav` can open it directly.
pub(crate) fn register_menu_trigger(ctx: &egui::Context, trigger_id: egui::Id) {
    ctx.data_mut(|d| {
        let mut st = d.get_temp::<OpenMenusState>(open_menus_id()).unwrap_or_default();
        if !st.triggers.contains(&trigger_id) {
            st.triggers.push(trigger_id);
        }
        d.insert_temp(open_menus_id(), st);
    });
}

/// Register a `ComboBox` trigger `Id` and its popup `Id` so `ArrowDown` / `Space` / `Enter` opens it directly.
pub(crate) fn register_combo_trigger(ctx: &egui::Context, trigger_id: egui::Id, popup_id: egui::Id) {
    ctx.data_mut(|d| {
        let mut st = d.get_temp::<OpenMenusState>(open_menus_id()).unwrap_or_default();
        if let Some(slot) = st.combo_triggers.iter_mut().find(|(t, _)| *t == trigger_id) {
            slot.1 = popup_id;
        } else {
            st.combo_triggers.push((trigger_id, popup_id));
        }
        d.insert_temp(open_menus_id(), st);
    });
}

/// Returns `true` when `id` belongs to a registered `focused_menu_button` or `ComboBox` trigger.
pub(crate) fn is_menu_trigger(ctx: &egui::Context, id: egui::Id) -> bool {
    ctx.data(|d| {
        d.get_temp::<OpenMenusState>(open_menus_id()).is_some_and(|st| {
            st.triggers.contains(&id)
                || st.prev_triggers.contains(&id)
                || st.combo_triggers.iter().any(|(t, _)| *t == id)
                || st.prev_combo_triggers.iter().any(|(t, _)| *t == id)
        })
    })
}

/// Request that `focused_menu_button` or `ComboBox` with `trigger_id` programmatically open its dropdown.
pub(crate) fn request_open_menu_trigger(ctx: &egui::Context, trigger_id: egui::Id) {
    let combo_popup = ctx.data(|d| {
        d.get_temp::<OpenMenusState>(open_menus_id()).and_then(|st| {
            st.combo_triggers
                .iter()
                .chain(st.prev_combo_triggers.iter())
                .find(|(t, _)| *t == trigger_id)
                .map(|(_, p)| *p)
        })
    });
    if let Some(pid) = combo_popup {
        egui::Popup::open_id(ctx, pid);
        ctx.request_repaint();
        return;
    }
    ctx.data_mut(|d| {
        let mut st = d.get_temp::<OpenMenusState>(open_menus_id()).unwrap_or_default();
        st.pending_open_trigger = Some(trigger_id);
        d.insert_temp(open_menus_id(), st);
    });
    ctx.request_repaint();
}

fn take_open_menu_trigger(ctx: &egui::Context, trigger_id: egui::Id) -> bool {
    ctx.data_mut(|d| {
        let mut st = d.get_temp::<OpenMenusState>(open_menus_id()).unwrap_or_default();
        let hit = st.pending_open_trigger == Some(trigger_id);
        if hit {
            st.pending_open_trigger = None;
            d.insert_temp(open_menus_id(), st);
        }
        hit
    })
}

/// Rotate open menu/popup state at the start of `App::update`, intercept `Escape` for nested submenus
/// before `egui::menu::MenuRoot` closes the parent menu, restore trigger focus on root-menu `Escape`,
/// and return `true` if ANY popup, context menu, or `popup_menu_scope` menu was open entering this frame.
pub(crate) fn begin_frame_menu_state(ctx: &egui::Context) -> bool {
    let any_egui_popup = egui::Popup::is_any_open(ctx);
    let (raw_pos, saw_move, esc_now) = ctx.input(|i| {
        let mut moved = false;
        for e in &i.events {
            if matches!(e, egui::Event::PointerMoved(_)) {
                moved = true;
            }
        }
        (i.pointer.hover_pos(), moved, i.key_pressed(egui::Key::Escape))
    });
    let mut had_open = any_egui_popup;
    let (prev_submenus, prev_menus, pending_restore) = ctx.data_mut(|d| {
        let mut st = d.get_temp::<OpenMenusState>(open_menus_id()).unwrap_or_default();
        if !st.curr.is_empty() || !st.curr_submenus.is_empty() {
            had_open = true;
        }
        st.pointer_moved_this_frame = saw_move
            && raw_pos.is_some_and(|p| st.last_pointer_pos.is_none_or(|prev| (p - prev).length_sq() > 0.25));
        st.last_pointer_pos = raw_pos;
        st.prev = std::mem::take(&mut st.curr);
        st.prev_submenus = std::mem::take(&mut st.curr_submenus);
        st.prev_triggers = std::mem::take(&mut st.triggers);
        st.prev_combo_triggers = std::mem::take(&mut st.combo_triggers);
        if st.prev.is_empty() {
            st.active_submenu_by_parent.clear();
        }
        st.submenu_esc_pending = None;
        st.submenu_esc_consumed_this_frame = false;
        let pending_restore = st.pending_focus_restore.take();
        let out = (st.prev_submenus.clone(), st.prev.clone(), pending_restore);
        d.insert_temp(open_menus_id(), st);
        out
    });
    if !esc_now {
        if let Some(tid) = pending_restore {
            ctx.memory_mut(|m| m.request_focus(tid));
        }
    }
    if esc_now {
        if let Some((sub_id, sub_trigger)) = prev_submenus.last().copied() {
            // Consume Escape before egui::menu::BarState::stationary_click_interaction closes the parent menu.
            let _ = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
            ctx.data_mut(|d| {
                let mut st = d.get_temp::<OpenMenusState>(open_menus_id()).unwrap_or_default();
                st.submenu_esc_pending = Some(sub_id);
                st.submenu_esc_consumed_this_frame = true;
                st.active_submenu_by_parent.retain(|(_, s)| *s != sub_id);
                d.insert_temp(open_menus_id(), st);
                d.remove::<egui::Id>(egui::Id::unique(("camset_submenu_open", sub_id)));
                d.remove_temp::<FocusRestoreEntry>(egui::Id::unique(("camset_popup_focus", sub_id)));
                d.insert_temp(egui::Id::unique("camset_popup_guard_focus"), sub_trigger);
            });
            ctx.memory_mut(|m| m.request_focus(sub_trigger));
            ctx.request_repaint();
        } else if let Some((menu_id, trigger_opt)) = prev_menus.last().copied() {
            let entry = ctx.data_mut(|d| d.remove_temp::<FocusRestoreEntry>(egui::Id::unique(("camset_popup_focus", menu_id))));
            let restore_id = trigger_opt.or_else(|| entry.and_then(|e| e.prev_focus));
            if let Some(tid) = restore_id {
                ctx.data_mut(|d| {
                    let mut st = d.get_temp::<OpenMenusState>(open_menus_id()).unwrap_or_default();
                    st.pending_focus_restore = Some(tid);
                    st.restored_menu_trigger = Some(tid);
                    d.insert_temp(open_menus_id(), st);
                });
                ctx.memory_mut(|m| m.request_focus(tid));
                ctx.request_repaint();
            } else {
                ctx.memory_mut(|m| {
                    if let Some(f) = m.focused() {
                        m.surrender_focus(f);
                    }
                });
            }
        }
    }
    had_open
}

/// Returns `true` if any `egui` popup, context menu, or tracked `popup_menu_scope` menu is open now
/// or was open entering this frame.
pub(crate) fn any_bar_or_popup_open(ctx: &egui::Context) -> bool {
    if egui::Popup::is_any_open(ctx) {
        return true;
    }
    ctx.data(|d| {
        d.get_temp::<OpenMenusState>(open_menus_id())
            .is_some_and(|st| !st.prev.is_empty() || !st.curr.is_empty() || !st.prev_submenus.is_empty() || !st.curr_submenus.is_empty())
    })
}

fn mark_menu_open(ctx: &egui::Context, menu_id: egui::Id, trigger_id: Option<egui::Id>) {
    ctx.data_mut(|d| {
        let mut st = d.get_temp::<OpenMenusState>(open_menus_id()).unwrap_or_default();
        if !st.curr.iter().any(|(id, _)| *id == menu_id) {
            st.curr.push((menu_id, trigger_id));
        }
        d.insert_temp(open_menus_id(), st);
    });
}

fn mark_submenu_open(ctx: &egui::Context, sub_id: egui::Id, trigger_id: egui::Id) {
    ctx.data_mut(|d| {
        let mut st = d.get_temp::<OpenMenusState>(open_menus_id()).unwrap_or_default();
        if !st.curr_submenus.iter().any(|(id, _)| *id == sub_id) {
            st.curr_submenus.push((sub_id, trigger_id));
        }
        d.insert_temp(open_menus_id(), st);
    });
}

fn submenu_esc_consumed(ctx: &egui::Context) -> bool {
    ctx.data(|d| {
        d.get_temp::<OpenMenusState>(open_menus_id())
            .is_some_and(|st| st.submenu_esc_consumed_this_frame || !st.prev_submenus.is_empty())
    })
}

fn take_submenu_esc(ctx: &egui::Context, sub_id: egui::Id) -> bool {
    ctx.data_mut(|d| {
        let mut st = d.get_temp::<OpenMenusState>(open_menus_id()).unwrap_or_default();
        let hit = st.submenu_esc_pending == Some(sub_id);
        if hit {
            st.submenu_esc_pending = None;
            d.insert_temp(open_menus_id(), st);
        }
        hit
    })
}

fn apply_sony_popup_visuals(ui: &mut egui::Ui) {
    let v = ui.visuals().clone();
    let focus_c = tone::focus(&v);
    let sel_bg = v.selection.bg_fill;
    let sel_fg = v.selection.stroke;
    let pv = ui.visuals_mut();
    pv.widgets.active.bg_fill = sel_bg;
    pv.widgets.active.weak_bg_fill = sel_bg;
    pv.widgets.active.bg_stroke = egui::Stroke::new(1.5_f32, focus_c);
    pv.widgets.active.fg_stroke = sel_fg;
    pv.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, focus_c);
}

/// Menu row button that highlights selected toggles with a crisp `"✓ "` prefix and muted fill so
/// Sony-orange focus clearly distinguishes the keyboard cursor when navigating tall option menus.
pub(crate) fn menu_check_row(ui: &mut egui::Ui, selected: bool, label: impl Into<String>) -> egui::Response {
    let label = label.into();
    let shown = if selected { format!("✓ {label}") } else { format!("   {label}") };
    let v = ui.visuals().clone();
    let mut btn = egui::Button::new(shown).min_size(egui::vec2(ui.available_width().max(120.0), 0.0));
    if selected {
        btn = btn.fill(tone::muted_chosen(&v)).stroke(v.widgets.noninteractive.bg_stroke);
    } else {
        btn = btn.fill(egui::Color32::TRANSPARENT).stroke(egui::Stroke::NONE);
    }
    let resp = ui.add(btn);
    if resp.has_focus() {
        paint_focus_ring(ui, &resp);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, resp.enabled(), selected, label.clone()));
    resp
}

type PopupNavTarget = (Vec<(egui::Id, egui::Rect)>, Option<usize>, Option<usize>, bool);

fn compute_popup_nav_target(
    ctx: &egui::Context,
    layer: egui::LayerId,
    seed_id: egui::Id,
    pending_first: bool,
) -> Option<PopupNavTarget> {
    if crate::typing(ctx) {
        return None;
    }
    let area_move_id = layer.id.with("move");
    let items: Vec<(egui::Id, egui::Rect)> = ctx.viewport(|vp| {
        vp.this_pass
            .widgets
            .get_layer(layer)
            .filter(|w| {
                w.enabled
                    && w.sense.is_focusable()
                    && w.sense.senses_click()
                    && (!w.sense.senses_drag() || w.rect.width() > 24.0)
                    && w.id != seed_id
                    && w.id != area_move_id
                    && w.rect.height() >= 4.0
            })
            .map(|w| (w.id, w.rect))
            .collect()
    });
    if items.is_empty() {
        return None;
    }
    let cur_focus = ctx.memory(|m| m.focused());
    let mut cur_idx = cur_focus.and_then(|fid| items.iter().position(|(id, _)| *id == fid));
    if pending_first && cur_idx.is_none() {
        cur_idx = Some(0);
    }
    let (down, up, home, end, tab_next, tab_prev, left, right) = ctx.input(|i| {
        let tab = i.key_pressed(egui::Key::Tab);
        let shift = i.modifiers.shift;
        (
            i.key_pressed(egui::Key::ArrowDown),
            i.key_pressed(egui::Key::ArrowUp),
            i.key_pressed(egui::Key::Home),
            i.key_pressed(egui::Key::End),
            tab && !shift,
            tab && shift,
            i.key_pressed(egui::Key::ArrowLeft),
            i.key_pressed(egui::Key::ArrowRight),
        )
    });
    let horiz = left || right;
    let horiz_target = cur_idx.and_then(|ci| {
        let cur_r = items[ci].1;
        if right {
            items
                .iter()
                .enumerate()
                .filter(|(_, (_, r))| r.left() >= cur_r.right() - 8.0)
                .min_by_key(|(_, (_, r))| ((r.center().y - cur_r.center().y).abs() * 10.0) as i64)
                .map(|(idx, _)| idx)
        } else if left {
            items
                .iter()
                .enumerate()
                .filter(|(_, (_, r))| r.right() <= cur_r.left() + 8.0)
                .min_by_key(|(_, (_, r))| ((r.center().y - cur_r.center().y).abs() * 10.0) as i64)
                .map(|(idx, _)| idx)
        } else {
            None
        }
    });
    let next_idx = if home {
        Some(0)
    } else if end {
        Some(items.len() - 1)
    } else if horiz_target.is_some() {
        horiz_target
    } else if down || tab_next {
        Some(match cur_idx {
            Some(i) => (i + 1) % items.len(),
            None => 0,
        })
    } else if up || tab_prev {
        Some(match cur_idx {
            Some(0) | None => items.len() - 1,
            Some(i) => i - 1,
        })
    } else if cur_idx.is_none() {
        Some(0)
    } else {
        None
    };
    let nav_key_pressed = down || up || home || end || tab_next || tab_prev || horiz;
    Some((items, cur_idx, next_idx, nav_key_pressed))
}

/// Compact O(N) `"From → Copy into"` menu body for bulk copy popovers (`Copy shown rows ▾`, `Copy group ▾`,
/// `Copy tab ▾`, `Copy section ▾`):
/// - When `<= 2` columns are shown, renders simple 1-click `A → B` / `B → A` buttons directly.
/// - When `3+` columns are shown, renders a side-by-side `From` | `Copy into` split picker (with `From`
///   defaulting to Column 1 / baseline, independent scrollbars, and `→ All other shown (K)`).
pub(crate) fn copy_pair_menu_ui(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug + Copy,
    cols: &[(String, bool)],
    special_pair_label: impl Fn(usize, usize) -> Option<String>,
) -> Option<(usize, Vec<usize>)> {
    let menu_id = ui.layer_id().id;
    let mut chosen: Option<(usize, Vec<usize>)> = None;
    if cols.len() <= 2 {
        ui.set_min_width(220.0);
        let mut focused_first = false;
        for (fi, (fnm, _)) in cols.iter().enumerate() {
            for (ti, (tnm, editable)) in cols.iter().enumerate() {
                if !*editable || fi == ti {
                    continue;
                }
                let lbl = special_pair_label(fi, ti).unwrap_or_else(|| format!("{fnm} → {tnm}"));
                let br = ui.button(lbl);
                if !focused_first {
                    focus_first_on_open(ui, menu_id, &br);
                    focused_first = true;
                }
                if br.clicked() {
                    chosen = Some((fi, vec![ti]));
                    ui.close();
                }
            }
        }
        return chosen;
    }

    let state_id = ui.make_persistent_id(("copy_pair_from", id_salt));
    let has_editable_target = |fi: usize| -> bool {
        cols.iter().enumerate().any(|(ti, (_, ed))| ti != fi && *ed)
    };
    let mut from_idx = ui
        .ctx()
        .data(|d| d.get_temp::<usize>(state_id))
        .unwrap_or(0)
        .min(cols.len() - 1);
    if !has_editable_target(from_idx) {
        if let Some(valid) = (0..cols.len()).find(|&i| has_editable_target(i)) {
            from_idx = valid;
        }
    }

    ui.set_min_width(376.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.vertical(|ui| {
            ui.set_min_width(172.0);
            ui.set_max_width(210.0);
            ui.label(egui::RichText::new("From").small().strong().color(tone::weak(ui.visuals())));
            ui.add_space(2.0);
            popup_scroll_area(ui, ("copy_from_scroll", id_salt), 250.0, |ui| {
                for (fi, (fnm, _)) in cols.iter().enumerate() {
                    let selected = fi == from_idx;
                    let enabled = has_editable_target(fi);
                    let shown = if selected { format!("● {fnm}") } else { format!("○ {fnm}") };
                    let v = ui.visuals().clone();
                    let mut btn = egui::Button::new(shown).min_size(egui::vec2(ui.available_width().max(150.0), 0.0));
                    if selected {
                        btn = btn.fill(tone::muted_chosen(&v)).stroke(v.widgets.noninteractive.bg_stroke);
                    } else {
                        btn = btn.fill(egui::Color32::TRANSPARENT).stroke(egui::Stroke::NONE);
                    }
                    let resp = ui.add_enabled(enabled, btn);
                    if resp.has_focus() {
                        paint_focus_ring(ui, &resp);
                    }
                    if resp.clicked() {
                        from_idx = fi;
                        ui.ctx().data_mut(|d| d.insert_temp(state_id, fi));
                    }
                }
            });
        });

        ui.separator();

        ui.vertical(|ui| {
            ui.set_min_width(184.0);
            ui.set_max_width(230.0);
            ui.label(egui::RichText::new("Copy into").small().strong().color(tone::weak(ui.visuals())));
            ui.add_space(2.0);
            let targets: Vec<usize> = cols
                .iter()
                .enumerate()
                .filter_map(|(ti, (_, ed))| (ti != from_idx && *ed).then_some(ti))
                .collect();
            popup_scroll_area(ui, ("copy_to_scroll", id_salt), 250.0, |ui| {
                for (t_pos, &ti) in targets.iter().enumerate() {
                    let lbl = special_pair_label(from_idx, ti).unwrap_or_else(|| format!("→ {}", cols[ti].0));
                    let br = ui.add(
                        egui::Button::new(lbl)
                            .fill(egui::Color32::TRANSPARENT)
                            .stroke(egui::Stroke::NONE)
                            .min_size(egui::vec2(ui.available_width().max(160.0), 0.0)),
                    );
                    if br.has_focus() {
                        paint_focus_ring(ui, &br);
                    }
                    if t_pos == 0 {
                        focus_first_on_open(ui, menu_id, &br);
                    }
                    if br.clicked() {
                        chosen = Some((from_idx, vec![ti]));
                        ui.close();
                    }
                }
                if targets.len() >= 2 {
                    ui.separator();
                    let all_lbl = format!("→ All other shown ({})", targets.len());
                    let tip = format!(
                        "Copy from {} into all {} editable destinations shown",
                        cols[from_idx].0,
                        targets.len()
                    );
                    let br = ui
                        .add(
                            egui::Button::new(egui::RichText::new(all_lbl).strong())
                                .fill(egui::Color32::TRANSPARENT)
                                .stroke(egui::Stroke::NONE)
                                .min_size(egui::vec2(ui.available_width().max(160.0), 0.0)),
                        )
                        .on_hover_text(tip);
                    if br.has_focus() {
                        paint_focus_ring(ui, &br);
                    }
                    if br.clicked() {
                        chosen = Some((from_idx, targets.clone()));
                        ui.close();
                    }
                }
            });
        });
    });
    ui.ctx().data_mut(|d| d.insert_temp(state_id, from_idx));
    chosen
}

/// Vertical `ScrollArea` for use inside `focused_menu_button` / `focused_submenu_button` / `focused_context_menu`:
/// synchronizes keyboard wrap-around (`ArrowDown` past bottom -> top, `ArrowUp` past top -> bottom, `Home`/`End`)
/// inside the `ScrollArea` scope before `ScrollArea::end` runs, with instant non-animated scrolling.
pub(crate) fn popup_scroll_area<R>(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    max_height: f32,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let layer = ui.layer_id();
    let popup_key_id = layer.id;
    let seed_id = egui::Id::unique(("camset_popup_seed", popup_key_id));
    let scroll_pending_key = egui::Id::unique(("camset_popup_scroll_pending", popup_key_id));
    egui::ScrollArea::vertical()
        .id_salt(id_salt)
        .max_height(max_height)
        .animated(false)
        .show(ui, |scroll_ui| {
            let out = add_contents(scroll_ui);
            let child_submenu_open = active_submenu_for_parent(scroll_ui.ctx(), layer.id).is_some();
            if !child_submenu_open {
                let pending_first = scroll_ui.ctx().data(|d| {
                    d.get_temp::<Option<egui::Id>>(egui::Id::unique("camset_popup_first_pending")).flatten() == Some(popup_key_id)
                });
                if let Some((items, cur_idx, next_idx, _)) = compute_popup_nav_target(scroll_ui.ctx(), layer, seed_id, pending_first) {
                    let target_idx = next_idx.or(cur_idx).unwrap_or(0);
                    let (target_id, target_rect) = items[target_idx];
                    let pending_target = scroll_ui.ctx().data(|d| d.get_temp::<(egui::Id, bool)>(scroll_pending_key));
                    let in_this_col = target_rect.center().x >= scroll_ui.min_rect().left() - 4.0
                        && target_rect.center().x <= scroll_ui.max_rect().right() + 24.0;
                    let should_scroll = in_this_col
                        && (next_idx.is_some() || pending_target.is_some_and(|(pid, _)| pid == target_id));
                    if should_scroll {
                        let col_items: Vec<usize> = items
                            .iter()
                            .enumerate()
                            .filter_map(|(idx, (_, r))| {
                                (r.center().x >= scroll_ui.min_rect().left() - 4.0
                                    && r.center().x <= scroll_ui.max_rect().right() + 24.0)
                                    .then_some(idx)
                            })
                            .collect();
                        let is_col_first = col_items.first() == Some(&target_idx);
                        let is_col_last = col_items.last() == Some(&target_idx);
                        if is_col_first {
                            let top_y = scroll_ui.min_rect().min.y.min(target_rect.min.y);
                            let top_rect = egui::Rect::from_min_max(egui::pos2(target_rect.min.x, top_y), target_rect.max);
                            scroll_ui.scroll_to_rect_animation(top_rect, Some(egui::Align::TOP), egui::style::ScrollAnimation::none());
                        } else if is_col_last {
                            let bot_y = scroll_ui.min_rect().max.y.max(target_rect.max.y);
                            let bot_rect = egui::Rect::from_min_max(target_rect.min, egui::pos2(target_rect.max.x, bot_y));
                            scroll_ui.scroll_to_rect_animation(bot_rect, Some(egui::Align::BOTTOM), egui::style::ScrollAnimation::none());
                        } else {
                            scroll_ui.scroll_to_rect_animation(target_rect, None, egui::style::ScrollAnimation::none());
                        }
                    }
                }
            }
            out
        })
        .inner
}

/// Scope run inside an open popup menu (`menu_button`, `context_menu`, or `ComboBox` popup):
/// traps `Tab`/`Arrow` focus on the popup's modal layer, applies Sony-orange active highlight,
/// auto-focuses the first control on frame 0, and restores trigger focus on close/`Escape` when keyboard-opened.
pub(crate) fn popup_menu_scope<R>(
    ui: &mut egui::Ui,
    menu_id: egui::Id,
    trigger_id: Option<egui::Id>,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    ensure_popup_focus_guard(ui.ctx());
    let layer = ui.layer_id();
    let esc_pressed = ui.input(|i| i.key_pressed(egui::Key::Escape)) && !submenu_esc_consumed(ui.ctx());
    if !esc_pressed {
        mark_menu_open(ui.ctx(), menu_id, trigger_id);
        ui.memory_mut(|m| m.set_modal_layer(layer));
    }
    let state_id = egui::Id::unique(("camset_popup_focus", menu_id));
    let locked_key = egui::Id::unique(("camset_popup_locked_focus", menu_id));
    let was_open = ui.ctx().data(|d| {
        d.get_temp::<OpenMenusState>(open_menus_id())
            .is_some_and(|st| st.prev.iter().any(|(id, _)| *id == menu_id))
    });
    if !was_open {
        let prev_focused = ui.ctx().memory(|m| m.focused());
        let prev_focus = trigger_id.or(prev_focused);
        ui.ctx().data_mut(|d| {
            d.insert_temp(state_id, FocusRestoreEntry { prev_focus, initialized: false });
            d.remove::<egui::Id>(locked_key);
        });
    }
    let entering_focus = ui.memory(|m| m.focused());
    let was_locked_entering = entering_focus.is_some()
        && ui.ctx().data(|d| d.get_temp::<egui::Id>(locked_key)) == entering_focus;
    let need_init = ui.ctx().data(|d| {
        d.get_temp::<FocusRestoreEntry>(state_id).is_some_and(|e| !e.initialized)
    });
    let popup_key_id = ui.layer_id().id;
    let seed_id = egui::Id::unique(("camset_popup_seed", popup_key_id));
    let top_rect = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width().max(1.0), 0.5));
    let focused_now = ui.memory(|m| m.focused());
    if focused_now.is_none() || focused_now == Some(seed_id) {
        let _ = ui.interact(top_rect, seed_id, egui::Sense::focusable_noninteractive());
    }
    let tries_id = egui::Id::unique(("camset_popup_first_tries", popup_key_id));
    if need_init {
        ui.memory_mut(|m| {
            m.request_focus(seed_id);
        });
        ui.ctx().data_mut(|d| {
            if let Some(mut e) = d.get_temp::<FocusRestoreEntry>(state_id) {
                e.initialized = true;
                d.insert_temp(state_id, e);
            }
            d.insert_temp::<Option<egui::Id>>(egui::Id::unique("camset_popup_first_pending"), Some(popup_key_id));
            d.insert_temp::<u8>(tries_id, 0);
        });
    }
    let prev_vis = ui.visuals().clone();
    apply_sony_popup_visuals(ui);
    let inner = add_contents(ui);
    *ui.visuals_mut() = prev_vis;
    if esc_pressed {
        ui.ctx().data_mut(|d| {
            if let Some(mut st) = d.get_temp::<OpenMenusState>(open_menus_id()) {
                st.curr.retain(|(id, _)| *id != menu_id);
                d.insert_temp(open_menus_id(), st);
            }
            d.remove::<egui::Id>(locked_key);
        });
        let _ = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        egui::Popup::close_all(ui.ctx());
        ui.close();
        let entry = ui.ctx().data_mut(|d| d.remove_temp::<FocusRestoreEntry>(state_id));
        let restore = trigger_id.or_else(|| entry.and_then(|e| e.prev_focus));
        if let Some(tid) = restore {
            ui.ctx().data_mut(|d| {
                let mut st = d.get_temp::<OpenMenusState>(open_menus_id()).unwrap_or_default();
                st.pending_focus_restore = Some(tid);
                st.restored_menu_trigger = Some(tid);
                d.insert_temp(open_menus_id(), st);
            });
            ui.ctx().memory_mut(|m| m.request_focus(tid));
            ui.ctx().request_repaint();
        } else {
            ui.ctx().memory_mut(|m| {
                if let Some(f) = m.focused() {
                    m.surrender_focus(f);
                }
            });
        }
        return inner;
    }

    // Deterministic modal keyboard trapping across all enabled focusable items on this popup layer:
    // prevents `egui`'s cross-layer 90°-cone `find_widget_in_direction` from jumping focus onto
    // background widgets across disabled menu gaps or past top/bottom menu edges, and scrolls
    // scrollable dropdowns (`ComboBox`, `View`, `Samples`) automatically.
    let child_submenu_open = active_submenu_for_parent(ui.ctx(), layer.id).is_some();
    let scroll_pending_key = egui::Id::unique(("camset_popup_scroll_pending", popup_key_id));
    if !child_submenu_open {
        let pending_first = ui.ctx().data(|d| {
            d.get_temp::<Option<egui::Id>>(egui::Id::unique("camset_popup_first_pending")).flatten() == Some(popup_key_id)
        });
        if let Some((items, cur_idx, next_idx, nav_key_pressed)) = compute_popup_nav_target(ui.ctx(), layer, seed_id, pending_first) {
            let mut cur_focus = ui.memory(|m| m.focused());
            if pending_first {
                ui.ctx().data_mut(|d| {
                    d.remove_temp::<Option<egui::Id>>(egui::Id::unique("camset_popup_first_pending"));
                    d.remove_temp::<u8>(tries_id);
                });
                if cur_focus.and_then(|fid| items.iter().position(|(id, _)| *id == fid)).is_none() {
                    cur_focus = Some(items[0].0);
                    ui.memory_mut(|m| m.request_focus(items[0].0));
                }
            }
            let target_idx = next_idx.or(cur_idx).unwrap_or(0);
            let (target_id, target_rect) = items[target_idx];
            if next_idx.is_some() {
                ui.ctx().data_mut(|d| d.insert_temp(scroll_pending_key, (target_id, target_idx == 0)));
            }
            let pending_scroll = ui.ctx().data(|d| d.get_temp::<(egui::Id, bool)>(scroll_pending_key));
            let want_scroll = next_idx.is_some()
                || pending_scroll.is_some_and(|(pid, _)| pid == target_id);
            if want_scroll {
                if target_idx == 0 || pending_scroll.is_some_and(|(pid, is_top)| pid == target_id && is_top) {
                    let top_y = ui.min_rect().min.y.min(target_rect.min.y);
                    let top_rect = egui::Rect::from_min_max(egui::pos2(target_rect.min.x, top_y), target_rect.max);
                    ui.scroll_to_rect_animation(top_rect, Some(egui::Align::TOP), egui::style::ScrollAnimation::none());
                } else if target_idx + 1 == items.len() {
                    let bot_y = ui.min_rect().max.y.max(target_rect.max.y);
                    let bot_rect = egui::Rect::from_min_max(target_rect.min, egui::pos2(target_rect.max.x, bot_y));
                    ui.scroll_to_rect_animation(bot_rect, Some(egui::Align::BOTTOM), egui::style::ScrollAnimation::none());
                } else {
                    ui.scroll_to_rect_animation(target_rect, None, egui::style::ScrollAnimation::none());
                }
                let clip = ui.clip_rect();
                if next_idx.is_none() && target_rect.top() >= clip.top() - 1.0 && target_rect.bottom() <= clip.bottom() + 1.0 {
                    ui.ctx().data_mut(|d| d.remove::<(egui::Id, bool)>(scroll_pending_key));
                } else {
                    ui.ctx().request_repaint();
                }
            }
            if nav_key_pressed && !was_locked_entering {
                ui.ctx().data_mut(|d| {
                    d.insert_temp(egui::Id::unique("camset_popup_guard_focus"), target_id);
                    d.remove::<egui::Id>(locked_key);
                });
                if let Some(f) = cur_focus {
                    ui.memory_mut(|m| m.surrender_focus(f));
                }
                ui.ctx().request_repaint();
            } else {
                if ui.memory(|m| m.focused()) != Some(target_id) {
                    ui.memory_mut(|m| m.request_focus(target_id));
                    ui.ctx().data_mut(|d| d.remove::<egui::Id>(locked_key));
                    ui.ctx().request_repaint();
                }
                let can_lock = ui.memory(|m| m.had_focus_last_frame(target_id) && m.has_focus(target_id));
                if can_lock {
                    ui.memory_mut(|m| {
                        m.set_focus_lock_filter(
                            target_id,
                            egui::EventFilter {
                                tab: true,
                                horizontal_arrows: true,
                                vertical_arrows: true,
                                escape: false,
                            },
                        );
                    });
                    ui.ctx().data_mut(|d| d.insert_temp(locked_key, target_id));
                } else {
                    ui.ctx().request_repaint();
                }
            }
        }
    }

    let still_pending = ui.ctx().data(|d| {
        d.get_temp::<Option<egui::Id>>(egui::Id::unique("camset_popup_first_pending")).flatten() == Some(popup_key_id)
    });
    if still_pending {
        let tries = ui.ctx().data(|d| d.get_temp::<u8>(tries_id).unwrap_or(0));
        if tries >= 2 {
            ui.ctx().data_mut(|d| {
                d.remove_temp::<Option<egui::Id>>(egui::Id::unique("camset_popup_first_pending"));
                d.remove_temp::<u8>(tries_id);
            });
        } else {
            ui.ctx().data_mut(|d| d.insert_temp::<u8>(tries_id, tries + 1));
            ui.ctx().request_repaint();
        }
    }
    inner
}

/// If a `popup_menu_scope` just opened this frame and still holds its seed focus, move focus directly
/// onto the first enabled control `resp` so it lights up in Sony orange on frame 0.
pub(crate) fn focus_first_on_open(ui: &egui::Ui, menu_id: egui::Id, resp: &egui::Response) {
    if !resp.enabled() {
        return;
    }
    let pending_id = egui::Id::unique("camset_popup_first_pending");
    let matches = ui.ctx().data(|d| d.get_temp::<Option<egui::Id>>(pending_id)).flatten() == Some(menu_id);
    if matches {
        ui.ctx().data_mut(|d| d.remove_temp::<Option<egui::Id>>(pending_id));
        resp.request_focus();
    }
}

/// Drop-in wrapper over `ui.menu_button` with modal layer focus trapping, Sony-orange focus visuals,
/// frame-0 initial focus, programmatic `ArrowDown` opening from the top bar, and `Escape` focus restoration.
pub(crate) fn focused_menu_button<R>(
    ui: &mut egui::Ui,
    title: impl Into<egui::WidgetText>,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<Option<R>> {
    let title = title.into();
    let menu_id = ui.scope_id().with(title.text());
    let trigger_id_key = egui::Id::unique(("camset_menu_trigger", menu_id));
    let saved_trigger = ui.ctx().data(|d| d.get_temp::<egui::Id>(trigger_id_key));
    let inner = ui.menu_button(title, |ui| {
        popup_menu_scope(ui, menu_id, saved_trigger, add_contents)
    });
    let tid = inner.response.id;
    ui.ctx().data_mut(|d| d.insert_temp(trigger_id_key, tid));
    register_menu_trigger(ui.ctx(), tid);
    if inner.inner.is_none() && take_open_menu_trigger(ui.ctx(), tid) {
        egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(&inner.response));
        ui.ctx().request_repaint();
    }
    let roving_top = ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::unique("camset_top_bar_roving_active")).unwrap_or(false));
    if !roving_top && inner.response.has_focus() {
        paint_focus_ring(ui, &inner.response);
    }
    inner
}

/// Keyboard-accessible nested submenu flyout inside a `focused_menu_button` (e.g. `Recent`, `Samples`):
/// opens on pointer hover or `ArrowRight` / `Enter` / `Space`, focuses the first enabled item, and closes
/// only the nested submenu on `ArrowLeft` / `Escape` (restoring focus to the trigger without closing parent).
pub(crate) fn focused_submenu_button<R>(
    ui: &mut egui::Ui,
    title: &str,
    add_contents: impl FnOnce(&mut egui::Ui, &mut bool) -> R,
) -> egui::InnerResponse<Option<R>> {
    let parent_id = ui.layer_id().id;
    let sub_id = ui.scope_id().with(("camset_submenu", title));
    let open_key = egui::Id::unique(("camset_submenu_open", sub_id));
    let was_open = ui.ctx().data(|d| d.get_temp::<egui::Id>(open_key)).is_some();
    if take_submenu_esc(ui.ctx(), sub_id) {
        ui.ctx().data_mut(|d| d.remove::<egui::Id>(open_key));
        clear_active_submenu(ui.ctx(), parent_id, sub_id);
    }
    let btn = egui::Button::new(format!("{title}  ▸")).min_size(egui::vec2(ui.available_width().max(100.0), 0.0));
    let resp = ui.add(btn);
    let enabled = ui.is_enabled();
    let tid = resp.id;
    let is_open_now = enabled
        && ui.ctx().data(|d| d.get_temp::<egui::Id>(open_key)).is_some()
        && active_submenu_for_parent(ui.ctx(), parent_id) == Some(sub_id);
    let mut want_open = is_open_now;
    let (press_right, press_left, press_act) = if resp.has_focus() {
        ui.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowRight),
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space),
            )
        })
    } else {
        (false, false, false)
    };
    let hover_open = pointer_moved_this_frame(ui.ctx()) && resp.hovered();
    if enabled && (hover_open || resp.clicked() || (resp.has_focus() && (press_right || press_act))) {
        want_open = true;
        set_active_submenu(ui.ctx(), parent_id, sub_id);
        if resp.has_focus() && (press_right || press_act) {
            ui.input_mut(|i| {
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight);
                i.consume_key(egui::Modifiers::NONE, egui::Key::Enter);
                i.consume_key(egui::Modifiers::NONE, egui::Key::Space);
            });
        }
    }
    if was_open && resp.has_focus() && press_left {
        want_open = false;
        clear_active_submenu(ui.ctx(), parent_id, sub_id);
        let _ = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft));
    }
    if !enabled {
        want_open = false;
        clear_active_submenu(ui.ctx(), parent_id, sub_id);
    }
    let mut inner: Option<R> = None;
    let mut close_all = false;
    let mut close_sub = false;
    if want_open {
        ui.ctx().data_mut(|d| d.insert_temp(open_key, tid));
        mark_submenu_open(ui.ctx(), sub_id, tid);
        let mut pos = resp.rect.right_top();
        pos.x += ui.spacing().menu_spacing;
        pos.y -= egui::Frame::menu(ui.style()).total_margin().top;
        let area_resp = egui::Area::new(sub_id.with("area"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ui.ctx(), |ui| {
                egui::Frame::menu(ui.style()).show(ui, |ui| {
                    let sub_layer = ui.layer_id();
                    ui.ctx().move_to_top(sub_layer);
                    let focus_in_sub = ui.ctx().data(|d| {
                        d.get_temp::<FocusRestoreEntry>(egui::Id::unique(("camset_popup_focus", sub_id))).is_some()
                    });
                    let left_pressed = focus_in_sub && ui.input(|i| i.key_pressed(egui::Key::ArrowLeft));
                    if left_pressed {
                        let _ = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft));
                        close_sub = true;
                        None
                    } else {
                        let mut cp = false;
                        let out = popup_menu_scope(ui, sub_id, Some(tid), |ui| add_contents(ui, &mut cp));
                        if ui.ctx().memory(|m| m.focused()).is_some() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            close_sub = true;
                        }
                        if cp || ui.ctx().data(|d| d.get_temp::<bool>(sub_id.with("close_parent")).unwrap_or(false)) {
                            close_all = true;
                        }
                        Some(out)
                    }
                }).inner
            });
        inner = area_resp.inner;
        let area_rect = area_resp.response.rect;
        if ui.input(|i| i.pointer.any_pressed()) {
            let click_pos = ui.input(|i| i.pointer.interact_pos());
            if click_pos.is_some_and(|p| !area_rect.contains(p) && !resp.rect.contains(p)) {
                close_sub = true;
            }
        }
    } else {
        clear_active_submenu(ui.ctx(), parent_id, sub_id);
        ui.ctx().data_mut(|d| {
            d.remove::<egui::Id>(open_key);
            d.remove_temp::<FocusRestoreEntry>(egui::Id::unique(("camset_popup_focus", sub_id)));
        });
    }
    if close_all {
        clear_active_submenu(ui.ctx(), parent_id, sub_id);
        ui.ctx().data_mut(|d| {
            d.remove::<egui::Id>(open_key);
            d.remove_temp::<bool>(sub_id.with("close_parent"));
        });
        ui.close();
    } else if close_sub {
        clear_active_submenu(ui.ctx(), parent_id, sub_id);
        ui.ctx().data_mut(|d| {
            d.remove::<egui::Id>(open_key);
            d.remove_temp::<FocusRestoreEntry>(egui::Id::unique(("camset_popup_focus", sub_id)));
        });
        ui.ctx().memory_mut(|m| m.request_focus(tid));
    }
    if resp.has_focus() {
        paint_focus_ring(ui, &resp);
    }
    egui::InnerResponse::new(inner, resp)
}

/// Drop-in wrapper over `response.context_menu` with modal layer focus trapping, Sony-orange focus visuals,
/// frame-0 initial focus, and `Escape` focus restoration back to the anchor widget.
pub(crate) fn focused_context_menu(
    response: &egui::Response,
    add_contents: impl FnOnce(&mut egui::Ui),
) -> Option<egui::InnerResponse<()>> {
    let menu_id = egui::Id::unique(("camset_ctx_menu", response.id));
    let anchor_id = response.id;
    response.context_menu(|ui| {
        popup_menu_scope(ui, menu_id, Some(anchor_id), add_contents);
    })
}

/// Interaction model for a widget registered inside a right-pane `CustomPanel`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DetailCustomWidgetKind {
    /// Standard interactive control (`ComboBox`, `Button`, `Checkbox`, `SelectableLabel`):
    /// receives `egui` focus so `Enter`/`Space` natively clicks/opens/toggles it.
    FocusDirect,
    /// `DragValue` or `TextEdit`: highlighted by the custom cursor without stealing `egui` focus
    /// during arrow traversal (preventing `typing(ctx)` traps); `Enter`/`Space` enters edit mode.
    EditOnActivate,
}

/// Entry tracked inside `camset_detail_custom_widgets` for deterministic row-grouped 2D navigation.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DetailCustomWidget {
    pub(crate) id: egui::Id,
    pub(crate) rect: egui::Rect,
    pub(crate) kind: DetailCustomWidgetKind,
    pub(crate) is_combo: bool,
}

const DETAIL_CUSTOM_WIDGETS_KEY: &str = "camset_detail_custom_widgets";
const DETAIL_CUSTOM_ACTIVATE_KEY: &str = "camset_detail_custom_activate_id";

/// Clear the list of interactive widgets rendered inside a right-pane `CustomPanel` for the current frame.
pub(crate) fn clear_detail_custom_widgets(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.insert_temp::<Vec<DetailCustomWidget>>(egui::Id::unique(DETAIL_CUSTOM_WIDGETS_KEY), Vec::new());
    });
}

fn push_detail_custom_widget(
    ui: &egui::Ui,
    in_detail: bool,
    resp: &egui::Response,
    kind: DetailCustomWidgetKind,
    is_combo: bool,
) {
    if !in_detail || !resp.enabled() {
        return;
    }
    ui.ctx().data_mut(|d| {
        let key = egui::Id::unique(DETAIL_CUSTOM_WIDGETS_KEY);
        let mut list = d.get_temp::<Vec<DetailCustomWidget>>(key).unwrap_or_default();
        list.push(DetailCustomWidget { id: resp.id, rect: resp.rect, kind, is_combo });
        d.insert_temp(key, list);
    });
}

/// Record an enabled standard interactive widget (`Button`, `Checkbox`, `SelectableLabel`) inside a right-pane `CustomPanel`.
pub(crate) fn record_detail_custom_widget(ui: &egui::Ui, in_detail: bool, resp: &egui::Response) {
    push_detail_custom_widget(ui, in_detail, resp, DetailCustomWidgetKind::FocusDirect, false);
}

/// Record an enabled `ComboBox` inside a right-pane `CustomPanel` so `Enter`/`Space` opens its popup immediately.
pub(crate) fn record_detail_custom_combo(ui: &egui::Ui, in_detail: bool, resp: &egui::Response) {
    push_detail_custom_widget(ui, in_detail, resp, DetailCustomWidgetKind::FocusDirect, true);
}

/// Record an enabled `DragValue` or `TextEdit` inside a right-pane `CustomPanel` without auto-focusing it on arrow traversal.
pub(crate) fn record_detail_custom_edit(ui: &egui::Ui, in_detail: bool, resp: &egui::Response) {
    push_detail_custom_widget(ui, in_detail, resp, DetailCustomWidgetKind::EditOnActivate, false);
}

/// Retrieve the widgets recorded during the last right-pane `CustomPanel` render pass.
pub(crate) fn detail_custom_widgets(ctx: &egui::Context) -> Vec<DetailCustomWidget> {
    ctx.data(|d| d.get_temp::<Vec<DetailCustomWidget>>(egui::Id::unique(DETAIL_CUSTOM_WIDGETS_KEY))).unwrap_or_default()
}

/// Store a one-shot activation request for a `CustomPanel` widget (when `Enter`/`Space` fired before `egui` focus settled).
pub(crate) fn set_detail_custom_activate(ctx: &egui::Context, id: Option<egui::Id>) {
    ctx.data_mut(|d| {
        let key = egui::Id::unique(DETAIL_CUSTOM_ACTIVATE_KEY);
        d.insert_temp::<Option<egui::Id>>(key, id);
    });
}

/// Peek the pending one-shot activation ID inside a right-pane `CustomPanel`.
pub(crate) fn peek_detail_custom_activate(ctx: &egui::Context) -> Option<egui::Id> {
    ctx.data(|d| d.get_temp::<Option<egui::Id>>(egui::Id::unique(DETAIL_CUSTOM_ACTIVATE_KEY))).flatten()
}

/// Consume the pending one-shot activation request if it matches `id`.
pub(crate) fn take_detail_custom_activate(ui: &egui::Ui, in_detail: bool, id: egui::Id) -> bool {
    if !in_detail {
        return false;
    }
    let key = egui::Id::unique(DETAIL_CUSTOM_ACTIVATE_KEY);
    ui.ctx().data_mut(|d| {
        if d.get_temp::<Option<egui::Id>>(key).flatten() == Some(id) {
            d.insert_temp::<Option<egui::Id>>(key, None);
            true
        } else {
            false
        }
    })
}

/// Group `CustomPanel` widgets into visual rows sorted top-to-bottom, left-to-right.
/// Only filters horizontally by `panel_rect` so offscreen scrolled widgets below the fold remain reachable via `ArrowDown`.
pub(crate) fn group_detail_custom_rows(
    widgets: &[DetailCustomWidget],
    panel_rect: Option<egui::Rect>,
) -> Vec<Vec<DetailCustomWidget>> {
    let mut dedup: Vec<DetailCustomWidget> = Vec::with_capacity(widgets.len());
    for &w in widgets {
        if !(w.rect.width() > 1.0 && w.rect.height() > 2.0) {
            continue;
        }
        if panel_rect.is_some_and(|pr| w.rect.right() <= pr.left() + 1.0 || w.rect.left() >= pr.right() - 1.0) {
            continue;
        }
        if let Some(pos) = dedup.iter().position(|existing| existing.id == w.id) {
            dedup[pos] = w;
        } else {
            dedup.push(w);
        }
    }
    let mut indexed: Vec<(usize, DetailCustomWidget)> = dedup.into_iter().enumerate().collect();
    indexed.sort_by(|(ia, a), (ib, b)| {
        a.rect.center().y.total_cmp(&b.rect.center().y).then_with(|| ia.cmp(ib))
    });
    let mut rows: Vec<(f32, f32, Vec<DetailCustomWidget>)> = Vec::new();
    for (_, w) in indexed {
        let cy = w.rect.center().y;
        let placed = if let Some((row_top, row_bot, items)) = rows.last_mut() {
            let row_h = (*row_bot - *row_top).max(1.0);
            let row_mid = 0.5 * (*row_top + *row_bot);
            let overlap = w.rect.bottom().min(*row_bot) - w.rect.top().max(*row_top);
            let min_h = w.rect.height().min(row_h);
            let same_row = overlap >= 0.4 * min_h || (cy - row_mid).abs() <= 0.45 * row_h.max(w.rect.height()).max(14.0);
            if same_row {
                *row_top = row_top.min(w.rect.top());
                *row_bot = row_bot.max(w.rect.bottom());
                items.push(w);
                true
            } else {
                false
            }
        } else {
            false
        };
        if !placed {
            rows.push((w.rect.top(), w.rect.bottom(), vec![w]));
        }
    }
    rows.into_iter()
        .map(|(_, _, mut items)| {
            items.sort_by(|a, b| a.rect.left().total_cmp(&b.rect.left()).then_with(|| a.rect.center().x.total_cmp(&b.rect.center().x)));
            items
        })
        .collect()
}

/// Paint a crisp focus outline around `rect`, clamped inside the active clip rect so no edge is chopped off.
pub(crate) fn paint_focus_ring_rect(ui: &egui::Ui, rect: egui::Rect) {
    let bounded = rect.intersect(ui.clip_rect().shrink(0.5));
    if bounded.width() > 1.0 && bounded.height() > 1.0 {
        ui.painter().rect_stroke(
            bounded,
            2.0_f32,
            egui::Stroke::new(1.5_f32, tone::focus(ui.visuals())),
            egui::StrokeKind::Inside,
        );
    }
}

/// Paint a crisp focus outline around a widget that currently holds egui focus.
pub(crate) fn paint_focus_ring(ui: &egui::Ui, resp: &egui::Response) {
    paint_focus_ring_rect(ui, resp.rect);
}

/// Modal window lifecycle helper: traps `Tab` / `Arrow` focus on the window's layer, focuses
/// `default_focus_id` on frame 0 (if provided), and restores the prior workspace focus on close.
pub(crate) fn modal_window_scope<R>(
    ui: &mut egui::Ui,
    modal_key: &'static str,
    default_focus_id: Option<egui::Id>,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let layer = ui.layer_id();
    ui.memory_mut(|m| m.set_modal_layer(layer));
    let state_id = egui::Id::unique(("camset_modal_open", modal_key));
    let prev_id = egui::Id::unique(("camset_modal_prev_focus", modal_key));
    let is_init = ui.ctx().data(|d| d.get_temp::<bool>(state_id)).unwrap_or(false);
    let seed_id = egui::Id::unique(("camset_modal_seed", modal_key));
    let top_rect = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width().max(1.0), 0.5));
    let focused_now = ui.memory(|m| m.focused());
    if default_focus_id.is_none() && (focused_now.is_none() || focused_now == Some(seed_id)) {
        let _ = ui.interact(top_rect, seed_id, egui::Sense::focusable_noninteractive());
    }
    if !is_init && !ui.is_sizing_pass() {
        let prev_focus = focused_now.filter(|&id| id != seed_id);
        ui.ctx().data_mut(|d| {
            d.insert_temp(state_id, true);
            d.insert_temp::<Option<egui::Id>>(prev_id, prev_focus);
        });
        if let Some(fid) = default_focus_id {
            ui.ctx().memory_mut(|m| m.request_focus(fid));
        } else {
            ui.ctx().memory_mut(|m| m.request_focus(seed_id));
        }
    }
    add_contents(ui)
}

/// Clear a modal's frame-0 open marker when closed so the next open re-focuses its initial control,
/// and restore focus to whatever widget held focus before the modal opened.
pub(crate) fn clear_modal_open_marker(ctx: &egui::Context, modal_key: &'static str) {
    let state_id = egui::Id::unique(("camset_modal_open", modal_key));
    let prev_id = egui::Id::unique(("camset_modal_prev_focus", modal_key));
    let prev = ctx.data_mut(|d| {
        d.remove_temp::<bool>(state_id);
        d.remove_temp::<Option<egui::Id>>(prev_id).flatten()
    });
    if let Some(pid) = prev {
        ctx.memory_mut(|m| m.request_focus(pid));
    }
}

/// `egui 0.31`'s `SidePanel` and `TopBottomPanel` register `__resize` with `Sense::drag()`,
/// so `Response::double_clicked()` never fires on splitters. Detect primary double-clicks
/// directly against the splitter response rect.
pub(crate) fn splitter_double_clicked(ctx: &egui::Context, resize_rect: egui::Rect) -> bool {
    let hit = resize_rect.expand(4.0);
    ctx.input(|i| {
        i.pointer.button_double_clicked(egui::PointerButton::Primary)
            && i.pointer.interact_pos().is_some_and(|p| hit.contains(p))
    })
}

/// Restore full popup width and justified row hit-boxes inside `egui::ComboBox::show_ui`
/// (egui 0.31's internal `ScrollArea::vertical()` shrinks horizontally to text width otherwise,
/// breaking mouse-wheel scrolling and clicks on the right side of the dropdown popup),
/// while trapping keyboard focus inside the popup and applying Sony-orange focus visuals.
pub(crate) fn full_width_combo_menu_for<R>(
    ui: &mut egui::Ui,
    trigger_id: Option<egui::Id>,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let w = ui.available_width();
    ui.set_min_width(w);
    let menu_id = ui.layer_id().id;
    let resolved_trigger = trigger_id
        .or_else(|| {
            ui.ctx().data(|d| {
                d.get_temp::<OpenMenusState>(open_menus_id()).and_then(|st| {
                    st.combo_triggers
                        .iter()
                        .chain(st.prev_combo_triggers.iter())
                        .find(|(_, p)| *p == menu_id)
                        .map(|(t, _)| *t)
                })
            })
        })
        .or_else(|| {
            ui.ctx().viewport(|vp| {
                vp.this_pass
                    .widgets
                    .layers()
                    .flat_map(|(_, ws)| ws.iter())
                    .find(|w| w.id.with("popup") == menu_id)
                    .map(|w| w.id)
            })
        });
    popup_menu_scope(ui, menu_id, resolved_trigger, |ui| {
        ui.with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), add_contents).inner
    })
}

pub(crate) fn full_width_combo_menu<R>(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    full_width_combo_menu_for(ui, None, add_contents)
}

/// Memory-backed popup anchored below `widget_response` (matching `egui 0.31`'s `popup_below_widget` on `egui 0.38`).
pub(crate) fn popup_below_widget<R>(
    _parent_ui: &egui::Ui,
    popup_id: egui::Id,
    widget_response: &egui::Response,
    close_behavior: egui::PopupCloseBehavior,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    egui::Popup::from_response(widget_response)
        .id(popup_id)
        .open_memory(None)
        .width(widget_response.rect.width())
        .layout(egui::Layout::top_down_justified(egui::Align::LEFT))
        .close_behavior(close_behavior)
        .show(|ui| {
            ui.set_min_width(ui.available_width());
            add_contents(ui)
        })
        .map(|r| r.inner)
}

/// Row height for an `egui_extras::TableBuilder` row holding framed interactive controls
/// (`ComboBox`, `Button`, `DragValue`, `TextEdit`), leaving room for hover expansion and strokes
/// so `.clip(true)` cells and outside edit rings never clip or overlap adjacent rows.
pub(crate) fn table_control_row_height(ui: &egui::Ui) -> f32 {
    let button_lh = ui.fonts_mut(|f| f.row_height(&egui::TextStyle::Button.resolve(ui.style())));
    let stroke_pad = (ui.visuals().widgets.hovered.expansion + ui.visuals().widgets.hovered.bg_stroke.width).max(2.0);
    let btn_h = (button_lh.max(ui.spacing().icon_width) + 2.0 * ui.spacing().button_padding.y + 2.0 * stroke_pad).ceil();
    ui.spacing().interact_size.y.max(btn_h)
}

/// Sized variant of [`busy_spinner`] with optional tint override for compact status pills.
pub(crate) fn busy_spinner_sized(ui: &mut egui::Ui, size: f32, color: Option<egui::Color32>) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::new(egui::Role::ProgressIndicator));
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
